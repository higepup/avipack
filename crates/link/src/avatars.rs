//! The avatars in the world, and the picked one (task 122, read only).
//!
//! The read (doc/resonite_link.md "reading"): `getSlot("Root", depth 0, no component data)`, then each child of
//! `Root` on its own with `depth -1` and no component data (components still come with id and type), one at a
//! time. A deep read of the whole of `Root` was 83.5 MB in one answer in a busy world (avideck); per child the
//! largest answer is the largest child.
//!
//! Avatars: the outermost slot with an `AvatarRoot` or `BipedRig` component, depth first in child order; its
//! subtree is not searched further. Below a `UserRoot` slot (a user; the slot's name holds the user name) an
//! avatar is worn by that user, elsewhere it is standing in the world. A `BipedRig` without `AvatarRoot` is a
//! humanoid model that was imported but not set up as an avatar (Resonite's model import adds `BipedRig`, the
//! Avatar Creator adds `AvatarRoot`); it is listed, marked "not set up", and can be picked like any other
//! (decided 2026-12-20: it blocks nothing; only what needs the avatar setup shows as missing).

use crate::protocol::{ROOT, Request, Response, Slot, is_type};
use crate::queue::LinkError;
use crate::step::{Reader, Step};

pub const AVATAR_ROOT: &str = "AvatarRoot";
pub const BIPED_RIG: &str = "BipedRig";
pub const USER_ROOT: &str = "UserRoot";
/// Renderers counted as meshes in the picker.
pub const RENDERERS: &[&str] = &["SkinnedMeshRenderer", "MeshRenderer"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// Standing (lying) in the world, outside every user slot.
    InWorld,
    /// Worn: below the user slot `user_slot_id`; `user` is the name taken from that slot's name.
    Worn { user_slot_id: String, user: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundAvatar {
    /// ResoniteLink id, valid for this session only (never stored in the project).
    pub slot_id: String,
    pub name: String,
    pub place: Place,
    /// Slot names from below `Root` down to the avatar, its own name last ("where it is").
    pub path: Vec<String>,
    pub active: bool,
    pub has_avatar_root: bool,
    pub has_biped_rig: bool,
    /// `SkinnedMeshRenderer` + `MeshRenderer` components in the avatar's subtree.
    pub meshes: usize,
}

impl FoundAvatar {
    /// Set up as an avatar (has `AvatarRoot`); `false` for an imported model with only a `BipedRig`.
    pub fn is_set_up(&self) -> bool {
        self.has_avatar_root
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AvatarList {
    /// Worn avatars first (user order, then child order), then those in the world in walk order.
    pub avatars: Vec<FoundAvatar>,
    /// Children of `Root` with a `UserRoot`.
    pub users: usize,
    /// Children of `Root` that could not be read (removed between the `Root` read and theirs).
    pub not_read: usize,
}

fn has(slot: &Slot, short: &str) -> bool {
    slot.components
        .iter()
        .any(|c| is_type(&c.component_type, short))
}

fn count_meshes(slot: &Slot) -> usize {
    slot.components
        .iter()
        .filter(|c| RENDERERS.iter().any(|r| is_type(&c.component_type, r)))
        .count()
        + slot.children.iter().map(count_meshes).sum::<usize>()
}

/// The user name in a user slot's name. Resonite names it `User <noparse=N><name> (<tag>)` (avideck's
/// recording; N looks like the name's length); anything else is returned trimmed as it is.
pub fn user_name(slot_name: &str) -> String {
    let mut s = slot_name.trim();
    s = s.strip_prefix("User ").unwrap_or(s);
    if let Some(rest) = s.strip_prefix("<noparse=")
        && let Some((count, after)) = rest.split_once('>')
        && count.chars().all(|c| c.is_ascii_digit())
    {
        s = after;
        // the name is exactly N characters when N fits; the rest is the " (<tag>)" part
        if let Ok(n) = count.parse::<usize>() {
            if let Some((i, _)) = s.char_indices().nth(n) {
                let (name, tail) = s.split_at(i);
                if tail.trim_start().starts_with('(') || tail.trim().is_empty() {
                    return name.to_owned();
                }
            } else {
                return s.to_owned();
            }
        }
    }
    match s.rfind(" (") {
        Some(i) if s.ends_with(')') => s[..i].to_owned(),
        _ => s.to_owned(),
    }
}

/// Sorts a read `Root` (children read in full, components as references are enough) into the list.
pub fn classify(root: &Slot) -> AvatarList {
    let mut list = AvatarList::default();
    let mut worn = Vec::new();
    let mut in_world = Vec::new();
    for child in &root.children {
        if child.is_reference_only {
            list.not_read += 1;
            continue;
        }
        if has(child, USER_ROOT) {
            list.users += 1;
            let place = Place::Worn {
                user_slot_id: child.id.clone(),
                user: user_name(child.name()),
            };
            let mut path = vec![child.name().to_owned()];
            for c in &child.children {
                walk(c, &place, &mut path, &mut worn, &mut list.not_read);
            }
        } else {
            walk(
                child,
                &Place::InWorld,
                &mut Vec::new(),
                &mut in_world,
                &mut list.not_read,
            );
        }
    }
    list.avatars = worn;
    list.avatars.extend(in_world);
    list
}

fn walk(
    slot: &Slot,
    place: &Place,
    path: &mut Vec<String>,
    out: &mut Vec<FoundAvatar>,
    not_read: &mut usize,
) {
    if slot.is_reference_only {
        *not_read += 1;
        return;
    }
    path.push(slot.name().to_owned());
    let (root, rig) = (has(slot, AVATAR_ROOT), has(slot, BIPED_RIG));
    if root || rig {
        out.push(FoundAvatar {
            slot_id: slot.id.clone(),
            name: slot.name().to_owned(),
            place: place.clone(),
            path: path.clone(),
            active: slot.active(),
            has_avatar_root: root,
            has_biped_rig: rig,
            meshes: count_meshes(slot),
        });
    } else {
        for c in &slot.children {
            walk(c, place, path, out, not_read);
        }
    }
    path.pop();
}

// ------------------------------------------------------------------ the read, sans-I/O

/// Why a refresh of the list failed: the request and its error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindError {
    pub request: Request,
    pub error: LinkError,
}

impl std::fmt::Display for FindError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.error.fmt(f)
    }
}

enum State {
    Due(Request),
    Outstanding(Request),
    Done(Result<AvatarList, FindError>),
}

/// One refresh of the list: `Root` at depth 0, then each child of `Root` (depth -1, no component data).
pub struct AvatarFinder {
    state: State,
    root: Option<Slot>,
    next_child: usize,
    /// Bytes of all answers.
    pub bytes: usize,
}

impl Default for AvatarFinder {
    fn default() -> Self {
        Self::new()
    }
}

impl AvatarFinder {
    pub fn new() -> Self {
        Self {
            state: State::Due(Request::get_slot(ROOT, 0, false)),
            root: None,
            next_child: 0,
            bytes: 0,
        }
    }

    pub fn result(&self) -> Option<&Result<AvatarList, FindError>> {
        match &self.state {
            State::Done(r) => Some(r),
            _ => None,
        }
    }

    /// The result and the world structure it came from (every slot of the world, components as id + type): the
    /// read of task 123 uses it to place outside assets on their slots without reading `Root` again.
    pub fn into_parts(self) -> Option<(Result<AvatarList, FindError>, Option<Slot>)> {
        match self.state {
            State::Done(r) => Some((r, self.root)),
            _ => None,
        }
    }

    fn advance(&mut self) {
        let root = self.root.as_ref().expect("root read");
        while let Some(child) = root.children.get(self.next_child) {
            if !child.id.is_empty() {
                self.state = State::Due(Request::get_slot(&child.id, -1, false));
                return;
            }
            self.next_child += 1;
        }
        self.state = State::Done(Ok(classify(root)));
    }
}

impl Reader for AvatarFinder {
    fn next_step(&mut self) -> Step {
        match &self.state {
            State::Due(r) => {
                let r = r.clone();
                self.state = State::Outstanding(r.clone());
                Step::Send(r)
            }
            State::Outstanding(_) => Step::Waiting,
            State::Done(_) => Step::Done,
        }
    }

    /// A child that is gone by the time it is read stays a reference (counted in `not_read`); any other
    /// failure fails the refresh (no partial list).
    fn complete(&mut self, completion: Result<Response, LinkError>) {
        let State::Outstanding(request) = &self.state else {
            return;
        };
        let request = request.clone();
        if let Ok(a) = &completion {
            self.bytes += a.bytes;
        }
        let read = completion.and_then(|mut a| a.take_slot().map_err(LinkError::Unreadable));
        match (&mut self.root, read) {
            (None, Ok(root)) => self.root = Some(root),
            (Some(root), Ok(child)) => {
                root.children[self.next_child] = child;
                self.next_child += 1;
            }
            (Some(_), Err(e)) if e.is_not_found() => self.next_child += 1,
            (_, Err(error)) => {
                self.state = State::Done(Err(FindError { request, error }));
                return;
            }
        }
        self.advance();
    }
}

// ------------------------------------------------------------------ the picked avatar

/// The picked avatar, for this session only (the app never writes an id onto the avatar).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picked {
    pub slot_id: String,
    /// The name when picked, to say which avatar is gone.
    pub name: String,
    /// `uniqueSessionId` of the connection it was picked on; another session means it is gone.
    pub session_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickState<'a> {
    /// Still in the list (maybe renamed or moved: the id is what counts).
    Present(&'a FoundAvatar),
    /// Not in the list, or the session changed: say so, show the picker.
    Gone,
}

pub fn check_picked<'a>(list: &'a AvatarList, picked: &Picked, session_id: &str) -> PickState<'a> {
    if picked.session_id != session_id {
        return PickState::Gone;
    }
    list.avatars
        .iter()
        .find(|a| a.slot_id == picked.slot_id)
        .map_or(PickState::Gone, PickState::Present)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::connection::Connection;
    use crate::fake::{FakeResonite, fixture_world};
    use crate::protocol::SessionData;
    use crate::step::run;
    use std::sync::Arc;

    /// A connection to the fake with the fixture world, open and past the session question.
    pub(crate) fn connected() -> (FakeResonite, Connection) {
        let fake = FakeResonite::new(
            4242,
            SessionData {
                resonite_version: "2026.11.30.1384".into(),
                resonite_link_version: "0.13.1.0".into(),
                unique_session_id: "S-1".into(),
            },
        );
        fake.set_world(fixture_world());
        let mut c = Connection::new(fake.connector(), Arc::new(|| {}));
        c.connect(4242);
        for _ in 0..4 {
            c.update(std::time::Instant::now());
        }
        assert!(c.state().session().is_some());
        (fake, c)
    }

    pub(crate) fn find(c: &mut Connection) -> (AvatarList, usize, Option<Slot>) {
        let mut finder = AvatarFinder::new();
        let sent = run(&mut finder, c);
        let (list, root) = finder.into_parts().unwrap();
        (list.unwrap(), sent, root)
    }

    #[test]
    fn user_names_come_out_of_the_slot_name() {
        assert_eq!(user_name("User <noparse=8>TestHost (ID2B00)"), "TestHost");
        assert_eq!(
            user_name("User <noparse=10>Some (one) (ID2B00)"),
            "Some (one)"
        );
        assert_eq!(user_name("User Visitor (ID2C00)"), "Visitor");
        assert_eq!(user_name("some-user-slot"), "some-user-slot");
        assert_eq!(user_name("User <noparse=3>Bob"), "Bob");
    }

    #[test]
    fn standing_and_worn_avatars_are_found_other_slots_skipped() {
        let (fake, mut c) = connected();
        let (list, sent, _) = find(&mut c);
        // Root, then its 8 children one by one
        assert_eq!(sent, 9);
        let names: Vec<_> = list
            .avatars
            .iter()
            .map(|a| {
                (
                    a.name.as_str(),
                    a.path.join("/"),
                    a.has_avatar_root,
                    a.has_biped_rig,
                )
            })
            .collect();
        assert_eq!(
            names,
            [
                (
                    "Avipack Humanoid.glb",
                    "User <noparse=8>TestHost (ID2B00)/Avipack Humanoid.glb".to_owned(),
                    true,
                    true
                ),
                (
                    "Avipack Humanoid",
                    "Avipack Humanoid".to_owned(),
                    true,
                    true
                ),
                (
                    "Avipack Humanoid.glb",
                    "Props/Shelf/Avipack Humanoid.glb".to_owned(),
                    false,
                    true
                ),
            ]
        );
        assert_eq!(
            list.avatars[0].place,
            Place::Worn {
                user_slot_id: fake.slot_id("User <noparse=8>TestHost (ID2B00)").unwrap(),
                user: "TestHost".into()
            }
        );
        assert_eq!(list.avatars[1].place, Place::InWorld);
        assert!(list.avatars[1].is_set_up());
        assert!(!list.avatars[2].is_set_up());
        assert_eq!(list.users, 2);
        assert_eq!(list.not_read, 0);
        // meshes: the creator's avatar has body + 2 eyes + the voice range sphere; ours the same four
        assert_eq!(list.avatars[0].meshes, 4);
        assert_eq!(list.avatars[1].meshes, 4);
        // "Test Avatar" (a package without avatar setup) and the Assets slot are not avatars
        assert!(list.avatars.iter().all(|a| a.name != "Test Avatar"));
    }

    #[test]
    fn the_world_is_read_in_parts() {
        let (fake, mut c) = connected();
        find(&mut c);
        let log = fake.request_log();
        assert_eq!(log[0], Request::RequestSessionData);
        assert_eq!(log[1], Request::get_slot(ROOT, 0, false));
        assert_eq!(log.len(), 10);
        assert!(log[2..].iter().all(|r| matches!(r,
            Request::GetSlot { depth: -1, include_component_data: false, slot_id } if slot_id != ROOT)));
    }

    #[test]
    fn a_child_removed_mid_read_is_skipped() {
        let (fake, mut c) = connected();
        fake.set_gone(&fake.slot_id("Test Avatar").unwrap());
        let (list, _, _) = find(&mut c);
        assert_eq!(list.not_read, 1);
        assert_eq!(list.avatars.len(), 3);
    }

    #[test]
    fn a_failed_root_read_fails_the_refresh() {
        let (fake, mut c) = connected();
        fake.set_gone(ROOT);
        let mut finder = AvatarFinder::new();
        run(&mut finder, &mut c);
        let err = finder.result().unwrap().clone().unwrap_err();
        assert!(err.error.is_not_found());
        // a dropped connection fails it too
        let mut finder = AvatarFinder::new();
        c.disconnect();
        run(&mut finder, &mut c);
        assert_eq!(
            finder.result().unwrap().clone().unwrap_err().error,
            LinkError::Dropped
        );
    }

    #[test]
    fn the_picked_avatar_disappearing_shows_the_picker() {
        let (fake, mut c) = connected();
        let (list, _, _) = find(&mut c);
        let a = &list.avatars[1];
        let picked = Picked {
            slot_id: a.slot_id.clone(),
            name: a.name.clone(),
            session_id: "S-1".into(),
        };
        assert!(matches!(
            check_picked(&list, &picked, "S-1"),
            PickState::Present(_)
        ));
        assert_eq!(check_picked(&list, &picked, "S-2"), PickState::Gone);
        assert!(fake.remove_slot(&picked.slot_id));
        let (list, _, _) = find(&mut c);
        assert_eq!(check_picked(&list, &picked, "S-1"), PickState::Gone);
    }
}
