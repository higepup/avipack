//! The request queue, sans-I/O: it gives each request a message id, lets one request at a time go out, matches
//! answers by `sourceMessageId`, fails a request that is not answered in time, and fails everything when the
//! socket drops. The caller moves the text to and from the socket and passes the time in.
//!
//! One request at a time: Resonite answers in order anyway, a large read is not slowed by others queued behind
//! it, and an answer that comes after its request timed out is recognised by its id and dropped.

use std::collections::VecDeque;
use std::fmt;
use std::time::{Duration, Instant};

use crate::protocol::{Request, Response};

/// How long a request may wait for its answer.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// A request handed to the queue; its [`Completion`] carries the same id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RequestId(u64);

impl RequestId {
    /// The `messageId` sent for this request.
    pub fn message_id(self) -> String {
        format!("avipack-{}", self.0)
    }
}

/// Why a request got no usable answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkError {
    /// Resonite answered with `success: false`; its own text.
    Failed(Option<String>),
    /// No answer in time.
    TimedOut,
    /// The connection dropped before the answer came.
    Dropped,
    /// The answer carried the request's id but could not be read.
    Unreadable(String),
}

impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LinkError::Failed(Some(e)) => write!(f, "Resonite answered: {e}"),
            LinkError::Failed(None) => f.write_str("Resonite answered with an error"),
            LinkError::TimedOut => f.write_str("Resonite did not answer in time"),
            LinkError::Dropped => f.write_str("the connection dropped"),
            LinkError::Unreadable(e) => write!(f, "Resonite's answer could not be read: {e}"),
        }
    }
}

impl std::error::Error for LinkError {}

impl LinkError {
    /// Resonite's "not found" answers (`Slot with ID '…' not found.`, `Component with ID '…' not found.`): the
    /// thing asked for is gone, which the readers handle apart from other failures.
    pub fn is_not_found(&self) -> bool {
        matches!(self, LinkError::Failed(Some(text)) if text.trim_end().ends_with("not found."))
    }
}

/// A finished request.
#[derive(Clone, Debug, PartialEq)]
pub struct Completion {
    pub id: RequestId,
    pub result: Result<Response, LinkError>,
}

struct Waiting {
    id: RequestId,
    request: Request,
    timeout: Duration,
}

struct InFlight {
    id: RequestId,
    message_id: String,
    deadline: Instant,
}

/// See the module docs.
pub struct Queue {
    next: u64,
    waiting: VecDeque<Waiting>,
    in_flight: Option<InFlight>,
    done: VecDeque<Completion>,
    /// Answers that matched no request in flight (late after a timeout, or unknown).
    ignored: usize,
}

impl Default for Queue {
    fn default() -> Self {
        Self::new()
    }
}

impl Queue {
    pub fn new() -> Self {
        Self {
            next: 1,
            waiting: VecDeque::new(),
            in_flight: None,
            done: VecDeque::new(),
            ignored: 0,
        }
    }

    /// Queues a request with the default timeout.
    pub fn push(&mut self, request: Request) -> RequestId {
        self.push_with_timeout(request, DEFAULT_TIMEOUT)
    }

    /// Queues a request that fails when its answer has not come `timeout` after it was sent.
    pub fn push_with_timeout(&mut self, request: Request, timeout: Duration) -> RequestId {
        let id = RequestId(self.next);
        self.next += 1;
        self.waiting.push_back(Waiting {
            id,
            request,
            timeout,
        });
        id
    }

    /// The next request's text to send, when none is in flight; it is in flight from `now`.
    pub fn next_to_send(&mut self, now: Instant) -> Option<String> {
        if self.in_flight.is_some() {
            return None;
        }
        let w = self.waiting.pop_front()?;
        let message_id = w.id.message_id();
        let text = w.request.to_json(&message_id);
        self.in_flight = Some(InFlight {
            id: w.id,
            message_id,
            deadline: now + w.timeout,
        });
        Some(text)
    }

    /// Takes a text that came from the socket: the answer of the request in flight, or ignored.
    pub fn receive(&mut self, text: &str) {
        let parsed = Response::parse(text);
        let source = match &parsed {
            Ok(r) => r.source_message_id.clone(),
            // A broken answer still names its request when its id can be found.
            Err(_) => serde_json::from_str::<serde_json::Value>(text)
                .ok()
                .and_then(|v| v.get("sourceMessageId")?.as_str().map(str::to_owned)),
        };
        let matches =
            matches!((&self.in_flight, &source), (Some(f), Some(s)) if f.message_id == *s);
        if !matches {
            self.ignored += 1;
            return;
        }
        let f = self.in_flight.take().expect("matched");
        let result = match parsed {
            Ok(r) if r.success => Ok(r),
            Ok(r) => Err(LinkError::Failed(r.error_info)),
            Err(e) => Err(LinkError::Unreadable(e)),
        };
        self.done.push_back(Completion { id: f.id, result });
    }

    /// Fails the request in flight when its time is up.
    pub fn check_timeouts(&mut self, now: Instant) {
        if self.in_flight.as_ref().is_some_and(|f| now >= f.deadline) {
            let f = self.in_flight.take().expect("checked");
            self.done.push_back(Completion {
                id: f.id,
                result: Err(LinkError::TimedOut),
            });
        }
    }

    /// The socket dropped: the request in flight and every waiting one fail.
    pub fn drop_all(&mut self) {
        let ids = self
            .in_flight
            .take()
            .map(|f| f.id)
            .into_iter()
            .chain(self.waiting.drain(..).map(|w| w.id))
            .collect::<Vec<_>>();
        for id in ids {
            self.done.push_back(Completion {
                id,
                result: Err(LinkError::Dropped),
            });
        }
    }

    /// The next finished request.
    pub fn pop_completion(&mut self) -> Option<Completion> {
        self.done.pop_front()
    }

    /// When the request in flight times out.
    pub fn deadline(&self) -> Option<Instant> {
        self.in_flight.as_ref().map(|f| f.deadline)
    }

    /// Whether nothing is in flight or waiting.
    pub fn is_idle(&self) -> bool {
        self.in_flight.is_none() && self.waiting.is_empty()
    }

    /// How many answers matched no request in flight.
    pub fn ignored(&self) -> usize {
        self.ignored
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::SessionData;

    fn answer(id: RequestId) -> String {
        let s = SessionData {
            resonite_version: "r".into(),
            resonite_link_version: "l".into(),
            unique_session_id: "u".into(),
        };
        Response::ok("sessionData", &id.message_id(), s.to_body()).to_json()
    }

    #[test]
    fn one_request_at_a_time_matched_by_id() {
        let now = Instant::now();
        let mut q = Queue::new();
        let a = q.push(Request::RequestSessionData);
        let b = q.push(Request::RequestSessionData);
        assert_ne!(a.message_id(), b.message_id());
        let text = q.next_to_send(now).unwrap();
        assert!(text.contains(&a.message_id()));
        assert_eq!(q.next_to_send(now), None, "b waits for a's answer");
        // an answer for another id is ignored
        q.receive(&answer(b));
        assert_eq!(q.ignored(), 1);
        assert_eq!(q.pop_completion(), None);
        q.receive(&answer(a));
        let c = q.pop_completion().unwrap();
        assert_eq!(c.id, a);
        assert_eq!(c.result.unwrap().kind, "sessionData");
        assert!(q.next_to_send(now).unwrap().contains(&b.message_id()));
        assert!(!q.is_idle());
    }

    #[test]
    fn a_failed_answer_keeps_resonites_text() {
        let now = Instant::now();
        let mut q = Queue::new();
        let a = q.push(Request::RequestSessionData);
        q.next_to_send(now);
        q.receive(&Response::failed("sessionData", &a.message_id(), "nope").to_json());
        assert_eq!(
            q.pop_completion().unwrap().result,
            Err(LinkError::Failed(Some("nope".into())))
        );
    }

    #[test]
    fn a_broken_answer_with_the_id_fails_the_request() {
        let now = Instant::now();
        let mut q = Queue::new();
        let a = q.push(Request::RequestSessionData);
        q.next_to_send(now);
        q.receive(&format!(
            r#"{{"sourceMessageId":"{}","success":true}}"#,
            a.message_id()
        ));
        assert!(matches!(
            q.pop_completion().unwrap().result,
            Err(LinkError::Unreadable(_))
        ));
        q.receive("garbage");
        assert_eq!(q.ignored(), 1);
    }

    #[test]
    fn a_request_times_out_and_its_late_answer_is_dropped() {
        let now = Instant::now();
        let mut q = Queue::new();
        let a = q.push_with_timeout(Request::RequestSessionData, Duration::from_secs(2));
        q.next_to_send(now);
        assert_eq!(q.deadline(), Some(now + Duration::from_secs(2)));
        q.check_timeouts(now + Duration::from_secs(1));
        assert_eq!(q.pop_completion(), None);
        q.check_timeouts(now + Duration::from_secs(2));
        let c = q.pop_completion().unwrap();
        assert_eq!((c.id, c.result), (a, Err(LinkError::TimedOut)));
        q.receive(&answer(a));
        assert_eq!(q.pop_completion(), None);
        assert_eq!(q.ignored(), 1);
        assert!(q.is_idle());
    }

    #[test]
    fn a_drop_fails_what_is_in_flight_and_waiting() {
        let now = Instant::now();
        let mut q = Queue::new();
        let a = q.push(Request::RequestSessionData);
        let b = q.push(Request::RequestSessionData);
        q.next_to_send(now);
        q.drop_all();
        let done: Vec<_> = std::iter::from_fn(|| q.pop_completion()).collect();
        assert_eq!(
            done,
            vec![
                Completion {
                    id: a,
                    result: Err(LinkError::Dropped)
                },
                Completion {
                    id: b,
                    result: Err(LinkError::Dropped)
                },
            ]
        );
        assert!(q.is_idle());
        // ids keep counting, so an answer meant for the old socket never matches a new request
        let c = q.push(Request::RequestSessionData);
        assert_ne!(c, a);
        assert_ne!(c, b);
    }
}
