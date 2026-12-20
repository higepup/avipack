//! An in-memory Resonite for tests: it listens on one port while ResoniteLink is "on", answers the protocol
//! (so far `requestSessionData`; other requests fail as unsupported), and can stop answering, drop its
//! connections or start a new session. Clones share the same Resonite.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::Value;

use crate::protocol::{Response, SessionData};
use crate::socket::{Connector, Socket, SocketEvent, Wake};

struct Inner {
    port: u16,
    on: bool,
    session: SessionData,
    answering: bool,
    /// Resonite's error text for every request, when set.
    failing: Option<String>,
    /// Bumped to drop every open connection.
    generation: u64,
    open_sockets: usize,
    /// The `$type` of every request received, in order.
    requests: Vec<String>,
}

/// See the module docs.
#[derive(Clone)]
pub struct FakeResonite {
    inner: Arc<Mutex<Inner>>,
}

impl FakeResonite {
    /// A Resonite with ResoniteLink on at `port`, in the session `session`.
    pub fn new(port: u16, session: SessionData) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                port,
                on: true,
                session,
                answering: true,
                failing: None,
                generation: 0,
                open_sockets: 0,
                requests: Vec::new(),
            })),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A connector that opens connections to this Resonite.
    pub fn connector(&self) -> Box<dyn Connector> {
        Box::new(self.clone())
    }

    /// Switches ResoniteLink on or off; off drops the open connections and refuses new ones.
    pub fn set_on(&self, on: bool) {
        let mut i = self.lock();
        i.on = on;
        if !on {
            i.generation += 1;
        }
    }

    /// Whether requests are answered (off: they go unanswered, so they time out).
    pub fn set_answering(&self, answering: bool) {
        self.lock().answering = answering;
    }

    /// Every request fails with this text, or none does.
    pub fn set_failing(&self, error: Option<&str>) {
        self.lock().failing = error.map(str::to_owned);
    }

    /// The session the next answers describe.
    pub fn set_session(&self, session: SessionData) {
        self.lock().session = session;
    }

    /// Drops every open connection, as when the network or Resonite drops it.
    pub fn drop_connections(&self) {
        self.lock().generation += 1;
    }

    /// The `$type` of every request received so far.
    pub fn requests(&self) -> Vec<String> {
        self.lock().requests.clone()
    }

    /// How many connections are open (not yet dropped by the app).
    pub fn open_sockets(&self) -> usize {
        self.lock().open_sockets
    }

    /// The answer to one request's text, or none when it goes unanswered.
    fn answer(&self, text: &str) -> Option<String> {
        let mut i = self.lock();
        let request: Value = serde_json::from_str(text).ok()?;
        let kind = request.get("$type")?.as_str()?.to_owned();
        let id = request.get("messageId")?.as_str()?.to_owned();
        i.requests.push(kind.clone());
        if !i.answering {
            return None;
        }
        let response_kind = match kind.as_str() {
            "requestSessionData" => "sessionData",
            _ => "response",
        };
        let r = match (&i.failing, kind.as_str()) {
            (Some(e), _) => Response::failed(response_kind, &id, e),
            (None, "requestSessionData") => Response::ok(response_kind, &id, i.session.to_body()),
            (None, _) => Response::failed(
                response_kind,
                &id,
                &format!("the fake does not answer {kind}"),
            ),
        };
        Some(r.to_json())
    }
}

impl Connector for FakeResonite {
    fn open(&mut self, port: u16, wake: Wake) -> Box<dyn Socket> {
        let mut events = VecDeque::new();
        let (generation, open) = {
            let mut i = self.lock();
            let open = i.on && i.port == port;
            if open {
                i.open_sockets += 1;
                events.push_back(SocketEvent::Opened);
            } else {
                events.push_back(SocketEvent::Closed(Some("connection refused".into())));
            }
            (i.generation, open)
        };
        wake();
        Box::new(FakeSocket {
            fake: self.clone(),
            generation,
            open,
            events,
        })
    }
}

struct FakeSocket {
    fake: FakeResonite,
    generation: u64,
    open: bool,
    events: VecDeque<SocketEvent>,
}

impl FakeSocket {
    /// Closes it when the fake dropped its connections.
    fn check_dropped(&mut self) {
        if self.open && self.fake.lock().generation != self.generation {
            self.close();
            self.events
                .push_back(SocketEvent::Closed(Some("connection reset".into())));
        }
    }

    fn close(&mut self) {
        if self.open {
            self.open = false;
            self.fake.lock().open_sockets -= 1;
        }
    }
}

impl Socket for FakeSocket {
    fn send(&mut self, text: String) {
        self.check_dropped();
        if !self.open {
            return;
        }
        if let Some(answer) = self.fake.answer(&text) {
            self.events.push_back(SocketEvent::Text(answer));
        }
    }

    fn poll(&mut self) -> Option<SocketEvent> {
        self.check_dropped();
        self.events.pop_front()
    }
}

impl Drop for FakeSocket {
    fn drop(&mut self) {
        self.close();
    }
}
