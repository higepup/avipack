//! What the live link knows of the user's world (doc/resonite_link.md): the avatar list, the picked avatar and
//! its last read. Requests go through the connection's queue one at a time, driven each frame; the socket does
//! the waiting on its own thread, and building the read avatar runs on a thread of its own, so the window never
//! waits for Resonite. A page that starts showing an item asks for a targeted re-read of it (task 136,
//! [`World::reread`]): one batch of reads, put into the last read by id ([`LiveAvatar::patched`]).

use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime};

use avipack_link::avatars::{
    AvatarFinder, AvatarList, FoundAvatar, PickState, Picked, check_picked,
};
use avipack_link::drives::Definitions;
use avipack_link::live::{
    AvatarReader, LiveAvatar, PatchError, PatchReader, ReadError, Structure, Summary, Target,
};
use avipack_link::queue::Completion;
use avipack_link::step::{Driver, Reader};
use avipack_link::write::{BatchOutcome, BatchSender, Op as WriteOp};
use avipack_link::{Connection, Event};
use eframe::egui;

use super::refresh::Item;

/// What is being read right now.
enum Op {
    List(Box<AvatarFinder>),
    Read(Box<AvatarReader>, Instant),
    /// The read is in; the avatar is being built.
    Build(Receiver<LiveAvatar>, Instant),
    /// A sync's one batch (task 126); the avatar is read again after it.
    Write(Box<BatchSender>),
    /// A targeted re-read of what a page started showing (task 136).
    Patch(Box<PatchReader>, Item, Instant),
}

/// How a targeted re-read ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Reread {
    /// Its values are in the read.
    Done,
    /// It asked for a full read (an id gone, the avatar changed), or one was asked for anyway.
    Full,
    /// It failed: the old values stay (Resonite's words, a timeout, the connection dropped).
    Failed(String),
}

/// The last read of the picked avatar.
pub struct LiveRead {
    pub avatar: LiveAvatar,
    pub summary: Summary,
    /// From the first request to the built value.
    pub took: Duration,
    /// When it came in; a targeted re-read makes a new one ([`World::reread`]).
    pub at: SystemTime,
    /// When the full read it is made from came in (kept by a targeted re-read).
    pub full_at: SystemTime,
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
    /// Targeted re-reads asked for (task 136), one item each, read one after another.
    rereads: VecDeque<(Item, Vec<Target>)>,
    /// How the targeted re-reads ended, until [`World::take_reread`].
    reread_done: Vec<(Item, Reread)>,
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

    /// Re-reads `targets` (the ids behind `item`) as soon as nothing else is read, and puts them into the last
    /// read (task 136). A full read asked for meanwhile covers it.
    pub fn reread(&mut self, item: Item, targets: Vec<Target>) {
        if self.live.is_none() || targets.is_empty() {
            return;
        }
        self.rereads.retain(|(i, _)| *i != item);
        self.rereads.push_back((item, targets));
    }

    /// Whether a targeted re-read of `item` is asked for or under way.
    pub fn rereading(&self, item: &Item) -> bool {
        matches!(&self.op, Some((Op::Patch(_, i, _), _)) if i == item)
            || self.rereads.iter().any(|(i, _)| i == item)
    }

    /// Whether any targeted re-read is asked for or under way.
    pub fn rereading_any(&self) -> bool {
        !self.rereads.is_empty() || matches!(self.op, Some((Op::Patch(..), _)))
    }

    /// How the targeted re-reads ended since the last call.
    pub fn take_reread(&mut self) -> Vec<(Item, Reread)> {
        std::mem::take(&mut self.reread_done)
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
        self.rereads.clear();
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
                // the full read covers every targeted one
                for (item, _) in self.rereads.drain(..) {
                    self.reread_done.push((item, Reread::Full));
                }
                if let Some(p) = &self.picked {
                    let reader = AvatarReader::new(
                        &p.slot_id,
                        self.structure.clone(),
                        std::mem::take(&mut self.definitions),
                    );
                    self.op = Some((Op::Read(Box::new(reader), Instant::now()), Driver::new()));
                }
            } else if self.live.is_some()
                && let Some((item, targets)) = self.rereads.pop_front()
            {
                self.op = Some((
                    Op::Patch(Box::new(PatchReader::new(targets)), item, Instant::now()),
                    Driver::new(),
                ));
            }
        }
        let Some((op, driver)) = self.op.as_mut() else {
            return;
        };
        let reader: &mut dyn Reader = match op {
            Op::List(f) => f.as_mut(),
            Op::Read(r, _) => r.as_mut(),
            Op::Write(w) => w.as_mut(),
            Op::Patch(p, ..) => p.as_mut(),
            Op::Build(rx, started) => {
                match rx.try_recv() {
                    Ok(avatar) => {
                        let summary = Summary::of(&avatar);
                        let at = SystemTime::now();
                        self.live = Some(LiveRead {
                            avatar,
                            summary,
                            took: started.elapsed(),
                            at,
                            full_at: at,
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
            Op::Patch(reader, item, started) => {
                let outcome = self.patched(*reader, started);
                self.reread_done.push((item, outcome));
            }
            Op::Build(..) => {}
        }
    }

    /// Puts a targeted re-read into the last read; a gone id or a read it no longer fits asks for a full read.
    fn patched(&mut self, reader: PatchReader, started: Instant) -> Reread {
        let result = reader
            .into_result()
            .unwrap_or_else(|| Err(PatchError::Failed("no answer".into())));
        let Some(live) = self.live.as_mut() else {
            return Reread::Full;
        };
        match result.and_then(|patches| live.avatar.patched(&patches)) {
            Ok(avatar) => {
                live.summary = Summary::of(&avatar);
                live.avatar = avatar;
                live.took = started.elapsed();
                live.at = SystemTime::now().max(live.at + Duration::from_nanos(1));
                Reread::Done
            }
            Err(PatchError::Failed(e)) => Reread::Failed(e),
            Err(PatchError::Gone | PatchError::Changed) => {
                self.refresh_read();
                Reread::Full
            }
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
