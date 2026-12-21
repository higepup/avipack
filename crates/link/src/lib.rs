//! The live link to Resonite through ResoniteLink (doc/resonite_link.md), kept apart from the package code:
//! `avipack-core` never depends on this crate, and the app's UI for it lives in its own view folder.
//!
//! Layers, from the wire up:
//! - [`protocol`]: the JSON requests and responses
//! - [`queue`]: the sans-I/O request queue (message ids, one request at a time, matching, timeouts)
//! - [`socket`]: the WebSocket on its own thread, the only part with I/O, behind the [`socket::Connector`] trait
//! - [`connection`]: the state machine (disconnected / connecting / connected / lost and retrying)
//! - [`step`]: sans-I/O readers and the driver that runs one over the connection
//! - [`avatars`]: the avatars in the world, the picked one
//! - [`live`]: the picked avatar read into core's keyed form (`avipack_core::resonite::expected`), driven values
//!   marked ([`drives`])
//! - [`compare`]: the comparison with the project, rows per module; [`modules`]: one per area, each with its own
//!   compare and (dynamic bones, task 126) sync
//! - [`write`]: the write path every sync uses (plan, guard, one batch, read again and check)
//! - [`fake`]: an in-memory Resonite for tests

pub mod avatars;
pub mod compare;
pub mod connection;
pub mod drives;
pub mod fake;
pub mod live;
pub mod modules;
pub mod protocol;
pub mod queue;
pub mod socket;
pub mod step;
pub mod write;

pub use connection::{Connection, Event, Lost, Session, State};
pub use protocol::SessionData;
