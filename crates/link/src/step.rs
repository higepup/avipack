//! The readers of the live link (the avatar list, the avatar read) are sans-I/O: each hands out one request at
//! a time ([`Step::Send`]) and takes its answer ([`Reader::complete`]). A [`Driver`] runs one over the
//! [`Connection`], so the app and the tests move it the same way, frame by frame.

use crate::connection::Connection;
use crate::protocol::{Request, Response};
use crate::queue::{Completion, LinkError, RequestId};

/// What a reader asks for next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Send this request and pass its answer to [`Reader::complete`].
    Send(Request),
    /// A request is out.
    Waiting,
    /// Finished; the reader holds its result.
    Done,
}

/// A sans-I/O reader.
pub trait Reader {
    fn next_step(&mut self) -> Step;
    fn complete(&mut self, answer: Result<Response, LinkError>);
}

/// Runs a reader over the connection: sends what it asks for, hands it the answer of its own request.
#[derive(Debug, Default)]
pub struct Driver {
    out: Option<RequestId>,
    /// Requests sent so far.
    pub sent: usize,
}

impl Driver {
    pub fn new() -> Self {
        Self::default()
    }

    /// Moves `reader` along: hands it its answer from `completions` (taking it out of the list) and sends its
    /// next request. True when the reader is done. While the connection is not open, the request fails as
    /// dropped.
    pub fn pump(
        &mut self,
        reader: &mut dyn Reader,
        connection: &mut Connection,
        completions: &mut Vec<Completion>,
    ) -> bool {
        if let Some(id) = self.out
            && let Some(i) = completions.iter().position(|c| c.id == id)
        {
            self.out = None;
            reader.complete(completions.remove(i).result);
        }
        loop {
            if self.out.is_some() {
                return false;
            }
            match reader.next_step() {
                Step::Send(request) => match connection.request(request) {
                    Some(id) => {
                        self.sent += 1;
                        self.out = Some(id);
                    }
                    None => reader.complete(Err(LinkError::Dropped)),
                },
                Step::Waiting => return false,
                Step::Done => return true,
            }
        }
    }
}

/// Runs `reader` to the end over an open connection (tests): updates the connection until the reader is done.
#[cfg(test)]
pub fn run(reader: &mut dyn Reader, connection: &mut Connection) -> usize {
    let mut driver = Driver::new();
    for _ in 0..100_000 {
        connection.update(std::time::Instant::now());
        let mut completions = connection.take_completions();
        if driver.pump(reader, connection, &mut completions) {
            return driver.sent;
        }
    }
    panic!("the reader never finished");
}
