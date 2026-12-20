//! What the live link knows of the user's world (doc/resonite_link.md): the avatar list and the picked avatar.
//! Everything here runs through the connection's request queue one request at a time, driven each frame; the
//! socket does the waiting on its own thread, so the window never waits for Resonite.

use avipack_link::avatars::{
    AvatarFinder, AvatarList, FoundAvatar, PickState, Picked, check_picked,
};
use avipack_link::queue::Completion;
use avipack_link::step::{Driver, Reader};
use avipack_link::{Connection, Event};

/// What is being read right now.
enum Op {
    List(AvatarFinder),
}

impl Op {
    fn reader(&mut self) -> &mut dyn Reader {
        match self {
            Op::List(f) => f,
        }
    }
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
    op: Option<(Op, Driver)>,
    /// A refresh of the list asked for while something else was being read.
    list_wanted: bool,
}

impl World {
    /// Whether the list is being read.
    pub fn listing(&self) -> bool {
        matches!(self.op, Some((Op::List(_), _)))
    }

    /// Whether anything is being read.
    pub fn busy(&self) -> bool {
        self.op.is_some()
    }

    /// Reads the list again (as soon as nothing else is read).
    pub fn refresh_list(&mut self) {
        self.list_wanted = true;
    }

    /// Picks an avatar of the list.
    pub fn pick(&mut self, avatar: &FoundAvatar, session_id: &str) {
        self.picked = Some(Picked {
            slot_id: avatar.slot_id.clone(),
            name: avatar.name.clone(),
            session_id: session_id.to_owned(),
        });
        self.gone = None;
    }

    /// The picked avatar is no longer there: say so and drop it.
    fn lose_picked(&mut self) {
        if let Some(p) = self.picked.take() {
            self.gone = Some(p.name);
        }
    }

    /// Takes the connection's events: a new session forgets the list and the picked avatar; every new
    /// connection reads the list again.
    pub fn on_events(&mut self, events: &[Event]) {
        for e in events {
            if let Event::Session { same_session } = e {
                if !same_session {
                    self.lose_picked();
                    self.list = None;
                }
                self.list_error = None;
                self.refresh_list();
            }
        }
    }

    /// Forgets everything (the user disconnected).
    pub fn clear(&mut self) {
        *self = World::default();
    }

    /// Moves the reading along; call every frame after the connection's update.
    pub fn update(&mut self, connection: &mut Connection, mut completions: Vec<Completion>) {
        let session = connection
            .state()
            .session()
            .map(|s| s.unique_session_id.clone());
        if self.op.is_none() && self.list_wanted && session.is_some() {
            self.list_wanted = false;
            self.op = Some((Op::List(AvatarFinder::new()), Driver::new()));
        }
        let Some((op, driver)) = self.op.as_mut() else {
            return;
        };
        if !driver.pump(op.reader(), connection, &mut completions) {
            return;
        }
        let Some((op, _)) = self.op.take() else {
            return;
        };
        match op {
            Op::List(finder) => {
                let Some((result, _root)) = finder.into_parts() else {
                    return;
                };
                match result {
                    Ok(list) => {
                        if let Some(p) = &self.picked {
                            let session = session.unwrap_or_default();
                            if check_picked(&list, p, &session) == PickState::Gone {
                                self.lose_picked();
                            }
                        }
                        self.list = Some(list);
                        self.list_error = None;
                    }
                    Err(e) => self.list_error = Some(e.to_string()),
                }
            }
        }
    }
}
