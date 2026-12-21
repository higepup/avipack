//! What the live link knows of the user's world (doc/resonite_link.md): the avatar list, the picked avatar and
//! its last read. Requests go through the connection's queue one at a time, driven each frame; the socket does
//! the waiting on its own thread, and building the read avatar runs on a thread of its own, so the window never
//! waits for Resonite.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime};

use avipack_link::avatars::{
    AvatarFinder, AvatarList, FoundAvatar, PickState, Picked, check_picked,
};
use avipack_link::drives::Definitions;
use avipack_link::live::{AvatarReader, LiveAvatar, ReadError, Structure, Summary};
use avipack_link::queue::Completion;
use avipack_link::step::{Driver, Reader};
use avipack_link::write::{BatchOutcome, BatchSender, Op as WriteOp};
use avipack_link::{Connection, Event};
use eframe::egui;

/// What is being read right now.
enum Op {
    List(Box<AvatarFinder>),
    Read(Box<AvatarReader>, Instant),
    /// The read is in; the avatar is being built.
    Build(Receiver<LiveAvatar>, Instant),
    /// A sync's one batch (task 126); the avatar is read again after it.
    Write(Box<BatchSender>),
}

/// The last read of the picked avatar.
pub struct LiveRead {
    pub avatar: LiveAvatar,
    pub summary: Summary,
    /// From the first request to the built value.
    pub took: Duration,
    pub at: SystemTime,
}

#[derive(Default)]
pub struct World {
    /// The last avatar list read.
    pub list: Option<AvatarList>,
    /// Why the last refresh of the list failed.
    pub list_error: Option<String>,
    /// The picked avatar, for this session only.
    pub picked: Option<Picked>,
    /// The name of the picked avatar when it went away (no longer in the world, or a new session); shown until
    /// another is picked.
    pub gone: Option<String>,
    /// The picked avatar's last read.
    pub live: Option<LiveRead>,
    /// Why the last read failed.
    pub read_error: Option<String>,
    /// Counts up with every pick and every connection (task 135: the manual links are kept until it changes).
    pub generation: u64,
    /// Where the world's components are, from the last list (outside assets are read by slot with it).
    structure: Structure,
    /// The definitions Resonite gave on this connection (a reader holds them while it reads).
    definitions: Definitions,
    op: Option<(Op, Driver)>,
    /// A refresh of the list asked for while something else was being read.
    list_wanted: bool,
    /// A read of the picked avatar asked for.
    read_wanted: bool,
    /// A sync's batch to send, as soon as nothing else is read.
    write_wanted: Option<Vec<WriteOp>>,
    /// The answer to the last batch sent, until the sync takes it.
    written: Option<BatchOutcome>,
}

impl World {
    /// Whether the list is being read.
    pub fn listing(&self) -> bool {
        matches!(self.op, Some((Op::List(_), _)))
    }

    /// Whether the picked avatar is being read (or about to be).
    pub fn reading(&self) -> bool {
        matches!(self.op, Some((Op::Read(..) | Op::Build(..), _))) || self.read_wanted
    }

    /// Whether anything is being read or written.
    pub fn busy(&self) -> bool {
        self.op.is_some() || self.read_wanted || self.list_wanted || self.write_wanted.is_some()
    }

    /// Sends a sync's batch (the guard has passed it) as soon as nothing else is read; the picked avatar is read
    /// again after it.
    pub fn send(&mut self, ops: Vec<WriteOp>) {
        self.written = None;
        self.write_wanted = Some(ops);
    }

    /// The answer to the last batch, once (the read after it follows).
    pub fn take_written(&mut self) -> Option<BatchOutcome> {
        self.written.take()
    }

    /// Reads the list again (as soon as nothing else is read).
    pub fn refresh_list(&mut self) {
        self.list_wanted = true;
    }

    /// Reads the picked avatar again.
    pub fn refresh_read(&mut self) {
        if self.picked.is_some() {
            self.read_wanted = true;
        }
    }

    /// Picks an avatar of the list and reads it.
    pub fn pick(&mut self, avatar: &FoundAvatar, session_id: &str) {
        self.generation += 1;
        self.picked = Some(Picked {
            slot_id: avatar.slot_id.clone(),
            name: avatar.name.clone(),
            session_id: session_id.to_owned(),
        });
        self.gone = None;
        self.live = None;
        self.read_error = None;
        self.read_wanted = true;
    }

    /// The picked avatar as the last list has it.
    pub fn picked_in_list(&self) -> Option<&FoundAvatar> {
        let p = self.picked.as_ref()?;
        self.list
            .as_ref()?
            .avatars
            .iter()
            .find(|a| a.slot_id == p.slot_id)
    }

    /// The picked avatar is no longer there: say so and drop it.
    fn lose_picked(&mut self) {
        if let Some(p) = self.picked.take() {
            self.gone = Some(p.name);
        }
        self.live = None;
        self.read_error = None;
        self.read_wanted = false;
        self.write_wanted = None;
    }

    /// Takes the connection's events: every new connection reads the list again and asks definitions anew; a
    /// new session also forgets the list and the picked avatar.
    pub fn on_events(&mut self, events: &[Event]) {
        for e in events {
            if let Event::Session { same_session } = e {
                self.generation += 1;
                if !same_session {
                    self.lose_picked();
                    self.list = None;
                    self.structure = Structure::default();
                }
                self.definitions = Definitions::new();
                self.list_error = None;
                self.refresh_list();
            }
        }
    }

    /// Forgets everything (the user disconnected).
    pub fn clear(&mut self) {
        let generation = self.generation + 1;
        *self = World::default();
        self.generation = generation;
    }

    /// Moves the reading along; call every frame after the connection's update.
    pub fn update(
        &mut self,
        ctx: &egui::Context,
        connection: &mut Connection,
        mut completions: Vec<Completion>,
    ) {
        let session = connection
            .state()
            .session()
            .map(|s| s.unique_session_id.clone());
        if self.op.is_none() && session.is_some() {
            if let Some(ops) = self.write_wanted.take() {
                self.op = Some((Op::Write(Box::new(BatchSender::new(ops))), Driver::new()));
            } else if self.list_wanted {
                self.list_wanted = false;
                self.op = Some((Op::List(Box::default()), Driver::new()));
            } else if self.read_wanted {
                self.read_wanted = false;
                if let Some(p) = &self.picked {
                    let reader = AvatarReader::new(
                        &p.slot_id,
                        self.structure.clone(),
                        std::mem::take(&mut self.definitions),
                    );
                    self.op = Some((Op::Read(Box::new(reader), Instant::now()), Driver::new()));
                }
            }
        }
        let Some((op, driver)) = self.op.as_mut() else {
            return;
        };
        let reader: &mut dyn Reader = match op {
            Op::List(f) => f.as_mut(),
            Op::Read(r, _) => r.as_mut(),
            Op::Write(w) => w.as_mut(),
            Op::Build(rx, started) => {
                match rx.try_recv() {
                    Ok(avatar) => {
                        let summary = Summary::of(&avatar);
                        self.live = Some(LiveRead {
                            avatar,
                            summary,
                            took: started.elapsed(),
                            at: SystemTime::now(),
                        });
                        self.read_error = None;
                        self.op = None;
                    }
                    Err(TryRecvError::Empty) => {}
                    Err(TryRecvError::Disconnected) => {
                        self.read_error = Some("the read avatar could not be built".into());
                        self.op = None;
                    }
                }
                return;
            }
        };
        if !driver.pump(reader, connection, &mut completions) {
            return;
        }
        let Some((op, _)) = self.op.take() else {
            return;
        };
        match op {
            Op::List(finder) => self.listed(*finder, session.as_deref()),
            Op::Read(reader, started) => self.read(ctx, *reader, started),
            Op::Write(sender) => {
                self.written = sender.into_outcome();
                self.read_wanted = self.picked.is_some();
            }
            Op::Build(..) => {}
        }
    }

    fn listed(&mut self, finder: AvatarFinder, session: Option<&str>) {
        let Some((result, root)) = finder.into_parts() else {
            return;
        };
        match result {
            Ok(list) => {
                if let Some(p) = &self.picked
                    && check_picked(&list, p, session.unwrap_or_default()) == PickState::Gone
                {
                    self.lose_picked();
                }
                self.list = Some(list);
                self.list_error = None;
                if let Some(root) = &root {
                    self.structure = Structure::of(root);
                }
            }
            Err(e) => self.list_error = Some(e.to_string()),
        }
    }

    fn read(&mut self, ctx: &egui::Context, reader: AvatarReader, started: Instant) {
        let (result, definitions) = reader.into_parts();
        self.definitions = definitions;
        match result {
            Some(Ok(collected)) => {
                let (tx, rx) = mpsc::channel();
                let ctx = ctx.clone();
                let spawned = std::thread::Builder::new()
                    .name("resonite-link-read".into())
                    .spawn(move || {
                        tx.send(collected.build()).ok();
                        ctx.request_repaint();
                    });
                match spawned {
                    Ok(_) => self.op = Some((Op::Build(rx, started), Driver::new())),
                    Err(e) => self.read_error = Some(e.to_string()),
                }
            }
            Some(Err(ReadError::Gone)) => {
                self.lose_picked();
                self.refresh_list();
            }
            Some(Err(e)) => self.read_error = Some(e.to_string()),
            None => {}
        }
    }
}
