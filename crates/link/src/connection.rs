//! The connection to Resonite as a state machine: disconnected, connecting, connected (with the session's data),
//! lost (tries again every [`RETRY_EVERY`] until it is back or the user disconnects).
//!
//! The app calls [`Connection::update`] once per frame with the time; the connection reads its socket, moves
//! the queue and retries. Each new connection asks `requestSessionData` first; its `uniqueSessionId` tells
//! whether a reconnect reached the same session as before ([`Event::Session`]).

use std::time::{Duration, Instant};

use crate::protocol::{Request, SessionData};
use crate::queue::{Completion, LinkError, Queue, RequestId};
use crate::socket::{Connector, Socket, SocketEvent, Wake};

/// How long after a lost connection (or a failed try) the next try starts.
pub const RETRY_EVERY: Duration = Duration::from_secs(3);
/// How long `requestSessionData` may take.
pub const SESSION_TIMEOUT: Duration = Duration::from_secs(10);

/// The session data of an open connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Session {
    /// Asked, not answered yet.
    Waiting,
    Known(SessionData),
    /// The question failed; the connection stays open.
    Unknown(LinkError),
}

/// Why the connection is not open while it should be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lost {
    /// It was open and dropped; the socket's reason when there was one.
    Dropped(Option<String>),
    /// It could not be opened (ResoniteLink off, another port, Resonite not running).
    NotReached(Option<String>),
}

/// Where the connection stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Disconnected,
    /// Opening the socket; `retry` after a lost connection or a failed try.
    Connecting {
        port: u16,
        retry: bool,
    },
    Connected {
        port: u16,
        session: Session,
    },
    /// Not open; tries again at `retry_at`.
    Lost {
        port: u16,
        why: Lost,
        retry_at: Instant,
    },
}

impl State {
    /// The port it is connected to or trying to reach.
    pub fn port(&self) -> Option<u16> {
        match self {
            State::Disconnected => None,
            State::Connecting { port, .. }
            | State::Connected { port, .. }
            | State::Lost { port, .. } => Some(*port),
        }
    }

    /// The session data, when connected and known.
    pub fn session(&self) -> Option<&SessionData> {
        match self {
            State::Connected {
                session: Session::Known(s),
                ..
            } => Some(s),
            _ => None,
        }
    }
}

/// What happened since the last [`Connection::take_events`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The session data of a new connection is known. `same_session`: the session is the one the previous
    /// connection had, so what was read from it (the picked avatar's ids) still holds.
    Session { same_session: bool },
    /// The open connection dropped.
    Dropped,
}

/// See the module docs.
pub struct Connection {
    connector: Box<dyn Connector>,
    wake: Wake,
    socket: Option<Box<dyn Socket>>,
    queue: Queue,
    state: State,
    session_request: Option<RequestId>,
    /// The `uniqueSessionId` of the last session data, kept across connections.
    last_session_id: Option<String>,
    events: Vec<Event>,
    /// Finished requests other than the session question, for the layers above.
    completions: Vec<Completion>,
}

impl Connection {
    /// A connection that opens its sockets through `connector`; `wake` runs after every socket event.
    pub fn new(connector: Box<dyn Connector>, wake: Wake) -> Self {
        Self {
            connector,
            wake,
            socket: None,
            queue: Queue::new(),
            state: State::Disconnected,
            session_request: None,
            last_session_id: None,
            events: Vec::new(),
            completions: Vec::new(),
        }
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// Connects to `ws://localhost:<port>`, closing any connection first.
    pub fn connect(&mut self, port: u16) {
        self.close();
        self.open(port, false);
    }

    /// Closes the connection and stops retrying.
    pub fn disconnect(&mut self) {
        self.close();
        self.state = State::Disconnected;
    }

    /// Queues a request; `None` while not connected.
    pub fn request(&mut self, request: Request) -> Option<RequestId> {
        matches!(self.state, State::Connected { .. }).then(|| self.queue.push(request))
    }

    /// Reads the socket, moves the queue, retries; call once per frame.
    pub fn update(&mut self, now: Instant) {
        while let Some(event) = self.socket.as_mut().and_then(|s| s.poll()) {
            match event {
                SocketEvent::Opened => {
                    if let State::Connecting { port, .. } = self.state {
                        self.state = State::Connected {
                            port,
                            session: Session::Waiting,
                        };
                        self.session_request = Some(
                            self.queue
                                .push_with_timeout(Request::RequestSessionData, SESSION_TIMEOUT),
                        );
                    }
                }
                SocketEvent::Text(text) => self.queue.receive(&text),
                SocketEvent::Closed(reason) => {
                    self.lost(reason, now);
                    break;
                }
            }
        }
        self.queue.check_timeouts(now);
        if let Some(socket) = self.socket.as_mut()
            && matches!(self.state, State::Connected { .. })
        {
            while let Some(text) = self.queue.next_to_send(now) {
                socket.send(text);
            }
        }
        while let Some(c) = self.queue.pop_completion() {
            if Some(c.id) == self.session_request {
                self.session_request = None;
                self.session_answered(
                    c.result.and_then(|r| {
                        SessionData::from_response(&r).map_err(LinkError::Unreadable)
                    }),
                );
            } else {
                self.completions.push(c);
            }
        }
        if let State::Lost { port, retry_at, .. } = self.state
            && now >= retry_at
        {
            self.open(port, true);
        }
    }

    /// When [`Self::update`] should run next without input: the next retry or the request in flight's
    /// timeout (socket events wake the app themselves).
    pub fn next_update(&self, now: Instant) -> Option<Duration> {
        let at = match self.state {
            State::Lost { retry_at, .. } => Some(retry_at),
            _ => self.queue.deadline(),
        }?;
        Some(at.saturating_duration_since(now))
    }

    /// The events since the last call.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// The finished requests since the last call (not the session question).
    pub fn take_completions(&mut self) -> Vec<Completion> {
        std::mem::take(&mut self.completions)
    }

    fn open(&mut self, port: u16, retry: bool) {
        self.socket = Some(self.connector.open(port, self.wake.clone()));
        self.state = State::Connecting { port, retry };
    }

    fn close(&mut self) {
        self.socket = None;
        self.session_request = None;
        self.queue.drop_all();
        // The session question is gone with the socket; the rest go to the layers above as dropped.
        while let Some(c) = self.queue.pop_completion() {
            self.completions.push(c);
        }
    }

    fn lost(&mut self, reason: Option<String>, now: Instant) {
        let Some(port) = self.state.port() else {
            return;
        };
        let was_open = matches!(self.state, State::Connected { .. });
        self.close();
        if was_open {
            self.events.push(Event::Dropped);
        }
        self.state = State::Lost {
            port,
            why: if was_open {
                Lost::Dropped(reason)
            } else {
                Lost::NotReached(reason)
            },
            retry_at: now + RETRY_EVERY,
        };
    }

    fn session_answered(&mut self, result: Result<SessionData, LinkError>) {
        let State::Connected { session, .. } = &mut self.state else {
            return;
        };
        match result {
            Ok(s) => {
                let same_session =
                    self.last_session_id.as_deref() == Some(s.unique_session_id.as_str());
                self.last_session_id = Some(s.unique_session_id.clone());
                *session = Session::Known(s);
                self.events.push(Event::Session { same_session });
            }
            Err(e) => *session = Session::Unknown(e),
        }
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakeResonite;
    use std::sync::Arc;

    fn session(id: &str) -> SessionData {
        SessionData {
            resonite_version: "2026.11.30.1384".into(),
            resonite_link_version: "0.13.1.0".into(),
            unique_session_id: id.into(),
        }
    }

    fn connection(fake: &FakeResonite) -> Connection {
        Connection::new(fake.connector(), Arc::new(|| {}))
    }

    /// Runs `update` a few times at `now` (the fake answers on the next poll).
    fn settle(c: &mut Connection, now: Instant) {
        for _ in 0..4 {
            c.update(now);
        }
    }

    #[test]
    fn connects_and_reads_the_session_data() {
        let fake = FakeResonite::new(4242, session("s1"));
        let mut c = connection(&fake);
        let now = Instant::now();
        assert_eq!(c.state(), &State::Disconnected);
        c.connect(4242);
        assert_eq!(
            c.state(),
            &State::Connecting {
                port: 4242,
                retry: false
            }
        );
        settle(&mut c, now);
        assert_eq!(c.state().session(), Some(&session("s1")));
        assert_eq!(
            c.take_events(),
            vec![Event::Session {
                same_session: false
            }]
        );
        assert_eq!(fake.requests(), vec!["requestSessionData"]);
        c.disconnect();
        assert_eq!(c.state(), &State::Disconnected);
        assert_eq!(fake.open_sockets(), 0);
    }

    #[test]
    fn a_wrong_port_is_not_reached_and_tried_again() {
        let fake = FakeResonite::new(4242, session("s1"));
        let mut c = connection(&fake);
        let now = Instant::now();
        c.connect(1111);
        settle(&mut c, now);
        let State::Lost {
            port,
            why,
            retry_at,
        } = c.state().clone()
        else {
            panic!("{:?}", c.state());
        };
        assert_eq!(port, 1111);
        assert!(matches!(why, Lost::NotReached(_)));
        assert_eq!(retry_at, now + RETRY_EVERY);
        assert_eq!(c.next_update(now), Some(RETRY_EVERY));
        c.update(now + RETRY_EVERY);
        assert_eq!(
            c.state(),
            &State::Connecting {
                port: 1111,
                retry: true
            }
        );
    }

    #[test]
    fn the_session_question_times_out() {
        let fake = FakeResonite::new(4242, session("s1"));
        fake.set_answering(false);
        let mut c = connection(&fake);
        let now = Instant::now();
        c.connect(4242);
        settle(&mut c, now);
        assert!(matches!(
            c.state(),
            State::Connected {
                session: Session::Waiting,
                ..
            }
        ));
        assert_eq!(c.next_update(now), Some(SESSION_TIMEOUT));
        settle(&mut c, now + SESSION_TIMEOUT);
        assert_eq!(
            c.state(),
            &State::Connected {
                port: 4242,
                session: Session::Unknown(LinkError::TimedOut)
            }
        );
        assert!(c.take_events().is_empty());
    }

    #[test]
    fn a_dropped_socket_is_lost_then_back_in_the_same_session() {
        let fake = FakeResonite::new(4242, session("s1"));
        let mut c = connection(&fake);
        let now = Instant::now();
        c.connect(4242);
        settle(&mut c, now);
        c.take_events();
        // a request in flight when the socket drops fails as dropped
        fake.set_answering(false);
        let r = c.request(Request::RequestSessionData).unwrap();
        settle(&mut c, now);
        fake.drop_connections();
        settle(&mut c, now);
        assert!(matches!(
            c.state(),
            State::Lost {
                why: Lost::Dropped(_),
                ..
            }
        ));
        assert_eq!(c.take_events(), vec![Event::Dropped]);
        assert_eq!(
            c.take_completions(),
            vec![Completion {
                id: r,
                result: Err(LinkError::Dropped)
            }]
        );
        assert_eq!(c.request(Request::RequestSessionData), None);
        // back after the retry, the same session
        fake.set_answering(true);
        settle(&mut c, now + RETRY_EVERY);
        assert_eq!(c.state().session(), Some(&session("s1")));
        assert_eq!(c.take_events(), vec![Event::Session { same_session: true }]);
    }

    #[test]
    fn a_new_session_after_a_drop_is_told_apart() {
        let fake = FakeResonite::new(4242, session("s1"));
        let mut c = connection(&fake);
        let now = Instant::now();
        c.connect(4242);
        settle(&mut c, now);
        c.take_events();
        // Resonite restarted: ResoniteLink off for a moment, then a new session
        fake.set_on(false);
        settle(&mut c, now);
        settle(&mut c, now + RETRY_EVERY);
        assert!(matches!(
            c.state(),
            State::Lost {
                why: Lost::NotReached(_),
                ..
            }
        ));
        fake.set_session(session("s2"));
        fake.set_on(true);
        settle(&mut c, now + RETRY_EVERY * 2);
        assert_eq!(c.state().session(), Some(&session("s2")));
        assert_eq!(
            c.take_events(),
            vec![
                Event::Dropped,
                Event::Session {
                    same_session: false
                }
            ]
        );
    }

    #[test]
    fn a_failed_session_answer_keeps_the_connection() {
        let fake = FakeResonite::new(4242, session("s1"));
        fake.set_failing(Some("not allowed"));
        let mut c = connection(&fake);
        let now = Instant::now();
        c.connect(4242);
        settle(&mut c, now);
        assert_eq!(
            c.state(),
            &State::Connected {
                port: 4242,
                session: Session::Unknown(LinkError::Failed(Some("not allowed".into())))
            }
        );
    }
}
