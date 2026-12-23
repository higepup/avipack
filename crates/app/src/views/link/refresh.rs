//! Fresh values where a page shows them (task 136; doc/resonite_link/read.md, the targeted re-read): when a page
//! starts showing an item with in-game values, the ids behind it are read again ([`super::world::World::reread`]).
//! ResoniteLink cannot tell the app about changes, so this is a read when shown, never polling.
//!
//! What counts as showing: the item was drawn this frame and not the frame before (the app calls
//! [`Refresher::frame`] once a frame, before the pages draw). Items: a chain the Bones page has open
//! ([`Item::Chain`], by its Resonite root bones), a collider it has open ([`Item::Collider`]), the meshes table of the compared variant ([`Item::Meshes`]), the
//! count lines of the In-world avatar page ([`Item::All`]). Within [`WINDOW`] of the last read of an item (a full
//! read counts for every item) it is not read again.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant, SystemTime};

use super::compare::Comparison;
use super::world::{Reread, World};

/// A second showing of an item this soon after its last read uses that read's values.
pub const WINDOW: Duration = Duration::from_secs(2);
/// The "reading…" marker shows only once a re-read takes this long, so a quick one does not flash.
pub const MARKER_DELAY: Duration = Duration::from_millis(300);

/// Something a page shows in-game values of.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Item {
    /// The chain open on the Bones page: the root bones of its Resonite chains.
    Chain(Vec<String>),
    /// The collider open on the Bones page, by its name (task 167).
    Collider(String),
    /// The meshes table of the compared variant (Meshes & variants).
    Meshes,
    /// The In-world avatar page's count lines: every module's items.
    All,
}

/// What an item's marker says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Marker {
    /// Its re-read is under way (for at least [`MARKER_DELAY`]).
    Reading,
    /// Its last re-read failed; the values shown are older (Resonite's words).
    Failed(String),
}

#[derive(Default)]
pub struct Refresher {
    /// The items drawn last frame and this frame.
    before: HashSet<Item>,
    now: HashSet<Item>,
    /// When each item was last re-read (asked for).
    last: HashMap<Item, Instant>,
    /// The full read the window counts from: its time, and when it came in here.
    full: Option<(SystemTime, Instant)>,
    failed: HashMap<Item, String>,
    /// The world's generation the state is of (another avatar, a new connection: forgotten).
    generation: u64,
    /// The window (tests set a longer or shorter one); [`WINDOW`] when `None`.
    pub window: Option<Duration>,
}

impl Refresher {
    /// A new frame: what was drawn becomes what was drawn before.
    pub fn frame(&mut self) {
        self.before = std::mem::take(&mut self.now);
    }

    /// After the world moved along: a new full read counts for every item; ended re-reads clear or set their
    /// failure.
    pub fn after_world(&mut self, world: &mut World) {
        if world.generation != self.generation {
            self.generation = world.generation;
            self.last.clear();
            self.failed.clear();
        }
        let full_at = world.live.as_ref().map(|l| l.full_at);
        if full_at != self.full.map(|f| f.0) {
            self.full = full_at.map(|t| (t, Instant::now()));
            self.failed.clear();
        }
        for (item, outcome) in world.take_reread() {
            match outcome {
                Reread::Failed(e) => {
                    self.failed.insert(item, e);
                }
                Reread::Done | Reread::Full => {
                    self.failed.remove(&item);
                }
            }
        }
    }

    /// The page draws `item` now: on a new showing it is read again, unless it was read within the window or
    /// something else is under way (a full read, a sync). True when a re-read was asked for.
    pub fn show(&mut self, item: Item, world: &mut World, compare: &Comparison) -> bool {
        let new = !self.before.contains(&item) && !self.now.contains(&item);
        self.now.insert(item.clone());
        if !new
            || world.reading()
            || world.rereading(&item)
            || compare.sync.active()
            || compare.send_waiting()
            || compare.building()
        {
            return false;
        }
        let window = self.window.unwrap_or(WINDOW);
        let recent = |t: Option<Instant>| t.is_some_and(|t| t.elapsed() < window);
        if recent(self.last.get(&item).copied()) || recent(self.full.map(|f| f.1)) {
            return false;
        }
        let targets = compare.targets(&item, world);
        if targets.is_empty() {
            return false;
        }
        self.last.insert(item.clone(), Instant::now());
        world.reread(item, targets);
        true
    }

    /// What `item`'s marker says now.
    pub fn marker(&self, item: &Item, world: &World) -> Option<Marker> {
        if world.rereading(item) {
            let long = self
                .last
                .get(item)
                .is_some_and(|t| t.elapsed() >= MARKER_DELAY);
            return long.then_some(Marker::Reading);
        }
        self.failed.get(item).cloned().map(Marker::Failed)
    }
}
