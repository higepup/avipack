//! Dynamic bone colliders (task 167; doc/resonite_link/colliders.md; doc/mapping.md, colliders): compares the avatar's
//! `DynamicBoneSphereCollider`s with the project's and writes the differences after the user confirms.
//!
//! Owns every `DynamicBoneSphereCollider` (all its members) and the `Position` / `Rotation` / `Scale` of a slot that is
//! there only for one ([`own_slot`]). Not the chains' `StaticColliders` lists (dynamic bones), and no other collider:
//! the body's, grab areas and the like have other component types, which this module never looks at.
//!
//! One row per sphere: Resonite's dynamic bones know no other shape, so a capsule of the project is a row of spheres
//! (`KeyedTree::colliders` says which sphere is which collider's). A sphere is compared by what it does, not by where
//! it is kept: its bone, its centre in the bone's axes and its radius there ([`Place`]), so one the user moved onto a
//! slot of its own, or into a slot in between, still compares.
//!
//! Matching ([`match_spheres`]): by hand; the slot of its own the shared matcher paired; else on the same bone by
//! size and place. The pairs go to every module through `Context::counterpart`: a chain's list finds its
//! colliders without this module being asked.
//!
//! Sync: radius, on / off and the place are written where the sphere is. Only where the place can't be
//! written (the sphere is on the bone itself, on another bone, or its slot holds other things) it is replaced: the
//! component's id changes, and the lists that named it name nothing. This module does not write those lists; the
//! row and the confirm name each chain that needs a Send of its own ([`NOTE_CHAIN_SEND`]).

use std::collections::{BTreeSet, HashMap, HashSet};

use avipack_core::resonite::expected::{
    Key, KeyedComponent, KeyedSlot, KeyedSphere, KeyedTree, Typed, Val,
};

use crate::compare::{
    Context, Counterpart, EPSILON, FieldDiff, FieldName, How, Matching, Module, Note, Row, RowKind,
    Score, Shown, same_value, show,
};
use crate::live::{LiveAvatar, Target};
use crate::write::{
    Change, ChangeKind, Expect, IdAlloc, Ids, Members, Op, Pick, Plan, Skipped, W, members_of,
};

mod values;
pub use values::{InGameSphere, ProjectOnlySphere, WorldOnlySphere, in_game};

pub const SPHERE: &str = "DynamicBoneSphereCollider";
const CHAIN: &str = "DynamicBoneChain";

/// The lowest likeness two spheres on one bone are taken for the same at, when one of them has no name (it is on the
/// bone itself), and when both have one and the names say otherwise.
const ACCEPT: f64 = 0.6;
const ACCEPT_RENAMED: f64 = 0.85;

// Fluent keys of the fields and notes (locales/en/link.ftl).
pub const FIELD_RADIUS: &str = "link-field-collider-radius";
pub const FIELD_OFFSET: &str = "link-field-collider-offset";
pub const FIELD_BONE: &str = "link-field-collider-bone";
pub const FIELD_ENABLED: &str = "link-field-collider-enabled";
pub const NOTE_SCALE: &str = "link-collider-scale";
pub const NOTE_REPLACE: &str = "link-collider-replace";
pub const NOTE_CHAIN_SEND: &str = "link-collider-chain-send";
pub const NOTE_CHAIN_LOSES: &str = "link-collider-chain-loses";
pub const NOTE_BONE_MISSING: &str = "link-db-bone-missing";
pub const NOTE_DRIVEN: &str = "link-collider-driven";
pub const NOTE_NO_BONE: &str = "link-collider-no-bone";
pub const NOTE_OFF: &str = "link-collider-off";
pub const NOTE_SLOT_OFF: &str = "link-collider-slot-off";
pub const NOTE_NOT_IN_WORLD: &str = "link-db-not-in-world";

pub struct Colliders;

fn field_key(slot: &str, field: &str) -> Key {
    Key {
        slot: slot.to_owned(),
        component: None,
        member: field.to_owned(),
    }
}

fn floats<const N: usize>(slot: &KeyedSlot, field: &str) -> Option<[f64; N]> {
    match slot.field(field).map(|t| &t.value) {
        Some(Val::Floats(v)) => v.as_slice().try_into().ok(),
        _ => None,
    }
}

fn reference(c: &KeyedComponent, member: &str) -> Option<Key> {
    match c.member(member).map(|t| &t.value) {
        Some(Val::Ref(k)) => Some(k.clone()),
        _ => None,
    }
}

fn slot_name(tree: &KeyedTree, path: &str) -> String {
    tree.slot(path).map_or_else(
        || path.rsplit('/').next().unwrap_or(path).to_owned(),
        |s| s.name.clone(),
    )
}

/// The slots that are bones: what a skinned mesh or a dynamic bone chain lists, a chain's own slot, and the bones the
/// project's colliders are on.
fn bones(trees: &[&KeyedTree]) -> HashSet<String> {
    let mut out = HashSet::new();
    for tree in trees {
        out.extend(tree.colliders.iter().map(|c| c.bone.clone()));
        for s in &tree.slots {
            for c in &s.components {
                let short = c.key.short_type();
                if short == CHAIN {
                    out.insert(s.path.clone());
                } else if short != "SkinnedMeshRenderer" {
                    continue;
                }
                out.extend(c.members.iter().filter_map(|(m, t)| match &t.value {
                    Val::Ref(k)
                        if m.starts_with("Bones[")
                            && (short != CHAIN || m.ends_with(".BoneSlot"))
                            && k.component.is_none()
                            && k.member.is_empty() =>
                    {
                        Some(k.slot.clone())
                    }
                    _ => None,
                }));
            }
        }
    }
    out
}

/// Whether the slot is there only for one collider: nothing else on it, nothing below it, and no bone.
fn own_slot(tree: &KeyedTree, slot: &KeyedSlot, bones: &HashSet<String>) -> bool {
    !slot.path.is_empty()
        && slot.components.len() == 1
        && slot.components[0].key.short_type() == SPHERE
        && !bones.contains(&slot.path)
        && tree.children(&slot.path).next().is_none()
}

/// A slot's transform below its parent.
#[derive(Debug, Clone, Copy)]
struct Transform {
    position: [f64; 3],
    rotation: [f64; 4],
    scale: [f64; 3],
}

/// `v` turned by the quaternion `q` (x, y, z, w).
fn turn(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let u = [q[0], q[1], q[2]];
    let t = cross(u, v).map(|x| 2.0 * x);
    let c = cross(u, t);
    std::array::from_fn(|i| v[i] + q[3] * t[i] + c[i])
}

impl Transform {
    fn of(slot: &KeyedSlot) -> Option<Self> {
        Some(Self {
            position: floats(slot, "Position")?,
            rotation: floats(slot, "Rotation").unwrap_or([0.0, 0.0, 0.0, 1.0]),
            scale: floats(slot, "Scale").unwrap_or([1.0; 3]),
        })
    }

    /// A point of the slot in its parent.
    fn out(&self, p: [f64; 3]) -> [f64; 3] {
        let r = turn(self.rotation, std::array::from_fn(|i| p[i] * self.scale[i]));
        std::array::from_fn(|i| r[i] + self.position[i])
    }

    /// A point of the parent in the slot.
    fn inside(&self, p: [f64; 3]) -> [f64; 3] {
        let [x, y, z, w] = self.rotation;
        let r = turn(
            [-x, -y, -z, w],
            std::array::from_fn(|i| p[i] - self.position[i]),
        );
        std::array::from_fn(|i| r[i] / self.scale[i])
    }

    /// The scale when it is the same on every axis; a sphere under an uneven one has no single radius.
    fn even_scale(&self) -> Option<f64> {
        let [x, y, z] = self.scale;
        (x > 1e-6 && (x - y).abs() <= EPSILON * x && (x - z).abs() <= EPSILON * x).then_some(x)
    }
}

/// Where a sphere is: the nearest bone at or above its slot, its centre in that bone's axes and the scale between.
/// The bone's own scale and everything above it are left out on both sides (both have the same bones), so the values
/// are the config's: metres in the bone's axes, as the package writes them.
#[derive(Debug, Clone)]
struct Place {
    /// `None`: no bone above it.
    bone: Option<String>,
    offset: [f64; 3],
    /// What the component's radius is multiplied with; `None` when a slot between is stretched unevenly.
    scale: Option<f64>,
    /// The slots between the bone and the sphere's own, the bone's child first.
    between: Vec<Transform>,
    /// The paths from the sphere's slot up to the bone, the bone left out.
    slots: Vec<String>,
}

impl Place {
    fn of(tree: &KeyedTree, slot: &KeyedSlot, bones: &HashSet<String>) -> Self {
        let mut place = Place {
            bone: None,
            offset: [0.0; 3],
            scale: Some(1.0),
            between: Vec::new(),
            slots: Vec::new(),
        };
        let mut at = slot;
        loop {
            if bones.contains(&at.path) {
                place.bone = Some(at.path.clone());
                break;
            }
            // the parent by the read, not by the path: a matched slot has the project's path
            let Some(parent) = at.parent.as_deref().and_then(|p| tree.slot(p)) else {
                break;
            };
            match Transform::of(at) {
                Some(t) => {
                    place.offset = t.out(place.offset);
                    place.scale = place.scale.zip(t.even_scale()).map(|(a, b)| a * b);
                    if at.path != slot.path {
                        place.between.insert(0, t);
                    }
                }
                None => place.scale = None,
            }
            place.slots.push(at.path.clone());
            at = parent;
        }
        place
    }

    /// The `Position` the sphere's slot needs for its centre to be at `offset` from the bone.
    fn local(&self, offset: [f64; 3]) -> [f64; 3] {
        self.between.iter().fold(offset, |p, t| t.inside(p))
    }
}

/// A sphere of the project.
#[derive(Clone)]
struct Wanted<'a> {
    at: &'a KeyedSphere,
    comp: &'a KeyedComponent,
    radius: f64,
    offset: [f64; 3],
}

/// The sphere's name in the UI: its collider's, numbered when that has several.
fn label(s: &KeyedSphere) -> String {
    if s.of > 1 {
        format!("{} {}", s.collider, s.sphere + 1)
    } else {
        s.collider.clone()
    }
}

fn radius_of(c: &KeyedComponent) -> Option<f64> {
    match c.member("Radius").map(|t| &t.value) {
        Some(Val::Float(f)) => Some(*f),
        Some(Val::Int(i)) => Some(*i as f64),
        _ => None,
    }
}

fn wanted(project: &KeyedTree) -> Vec<Wanted<'_>> {
    project
        .colliders
        .iter()
        .filter_map(|at| {
            let slot = project.slot(&at.key.slot)?;
            let comp = slot
                .components
                .iter()
                .find(|c| Some(&c.key) == at.key.component.as_ref())?;
            Some(Wanted {
                at,
                comp,
                radius: radius_of(comp)?,
                offset: if at.key.slot == at.bone {
                    [0.0; 3]
                } else {
                    floats(slot, "Position")?
                },
            })
        })
        .collect()
}

/// A sphere of the world.
#[derive(Clone)]
struct Found<'a> {
    slot: &'a KeyedSlot,
    comp: &'a KeyedComponent,
    place: Place,
    /// Its slot is there only for it.
    own: bool,
}

impl Found<'_> {
    fn key(&self, member: &str) -> Key {
        Key {
            slot: self.slot.path.clone(),
            component: Some(self.comp.key.clone()),
            member: member.to_owned(),
        }
    }

    /// The radius in the bone's axes.
    fn radius(&self) -> Option<f64> {
        Some(radius_of(self.comp)? * self.place.scale?)
    }

    fn name(&self) -> String {
        self.slot.name.clone()
    }

    /// Whether something in the world sets one of these fields of a slot between the bone and the sphere.
    fn slot_driven(&self, live: &LiveAvatar, fields: &[&str]) -> bool {
        self.place
            .slots
            .iter()
            .any(|s| fields.iter().any(|f| live.is_driven(&field_key(s, f))))
    }

    fn radius_driven(&self, live: &LiveAvatar) -> bool {
        live.is_driven(&self.key("Radius")) || self.slot_driven(live, &["Scale"])
    }

    fn offset_driven(&self, live: &LiveAvatar) -> bool {
        self.slot_driven(live, &["Position", "Rotation", "Scale"])
    }

    fn enabled_driven(&self, live: &LiveAvatar) -> bool {
        live.is_driven(&self.key("Enabled"))
    }
}

fn found<'a>(world: &'a KeyedTree, bones: &HashSet<String>) -> Vec<Found<'a>> {
    world
        .slots
        .iter()
        .flat_map(|slot| slot.components_of(SPHERE).map(move |comp| (slot, comp)))
        .map(|(slot, comp)| Found {
            slot,
            comp,
            place: Place::of(world, slot, bones),
            own: own_slot(world, slot, bones),
        })
        .collect()
}

fn close(a: &[f64; 3], b: &[f64; 3]) -> bool {
    a.iter()
        .zip(b)
        .all(|(p, q)| (p - q).abs() <= EPSILON * p.abs().max(q.abs()).max(1.0))
}

/// How alike two spheres are, 0-1: 0.3 for the same bone, 0.4 by their size, 0.3 by how near their centres are.
fn likeness(p: &Wanted<'_>, w: &Found<'_>) -> f64 {
    let same_bone = w.place.bone.as_deref() == Some(p.at.bone.as_str());
    let Some(r) = w.radius() else {
        return if same_bone { 0.3 } else { 0.0 };
    };
    let big = p.radius.max(r).max(1e-6);
    let size = 1.0 - (p.radius - r).abs() / big;
    let near = if same_bone {
        let d: f64 = (0..3)
            .map(|i| (p.offset[i] - w.place.offset[i]).powi(2))
            .sum();
        1.0 - (d.sqrt() / (p.radius + r).max(1e-6)).min(1.0)
    } else {
        0.0
    };
    (if same_bone { 0.3 } else { 0.0 }) + 0.4 * size + 0.3 * near
}

fn guess(s: f64) -> Score {
    Score {
        percent: ((s * 100.0).round() as u8).min(99),
        how: How::Guessed,
    }
}

/// Which sphere of the world is which of the project's (indices), with how sure that is.
fn match_spheres(
    wanted: &[Wanted<'_>],
    found: &[Found<'_>],
    matching: &Matching,
    hand: &[(Key, Key)],
) -> Vec<(usize, usize, Score)> {
    let mut out: Vec<(usize, usize, Score)> = Vec::new();
    let (mut free_p, mut free_w) = (vec![true; wanted.len()], vec![true; found.len()]);
    let mut take = |p: usize, w: usize, s: Score, free_p: &mut [bool], free_w: &mut [bool]| {
        free_p[p] = false;
        free_w[w] = false;
        out.push((p, w, s));
    };
    // by hand
    for (pk, wk) in hand {
        let p = wanted.iter().position(|p| p.at.key == *pk);
        let w = found.iter().position(|w| w.key("") == *wk);
        if let (Some(p), Some(w)) = (p, w)
            && free_p[p]
            && free_w[w]
        {
            take(p, w, Score::BY_HAND, &mut free_p, &mut free_w);
        }
    }
    // a slot of its own that the shared matcher paired (by path, by name, by its evidence)
    for (i, p) in wanted.iter().enumerate() {
        if !free_p[i] || p.at.key.slot == p.at.bone {
            continue;
        }
        if let Some(w) = found
            .iter()
            .enumerate()
            .position(|(j, w)| free_w[j] && w.key("") == p.at.key)
        {
            let score = matching.score(&p.at.key.slot).unwrap_or(Score::EXACT);
            take(i, w, score, &mut free_p, &mut free_w);
        }
    }
    // on the same bone, the most alike first: spheres on the bone itself have no name, and one that got an offset
    // (or lost it) is kept elsewhere
    let mut cands: Vec<(f64, usize, usize)> = Vec::new();
    for (i, p) in wanted.iter().enumerate().filter(|(i, _)| free_p[*i]) {
        for (j, w) in found.iter().enumerate().filter(|(j, _)| free_w[*j]) {
            if w.place.bone.as_deref() != Some(p.at.bone.as_str()) {
                continue;
            }
            let on_bone = |slot: &str| slot == p.at.bone;
            let least = match (on_bone(&p.at.key.slot), on_bone(&w.slot.path)) {
                (true, true) => 0.0,
                (false, false) => ACCEPT_RENAMED,
                _ => ACCEPT,
            };
            let s = likeness(p, w);
            if s >= least {
                cands.push((s, i, j));
            }
        }
    }
    // a tie goes to the order both sides list them in
    cands.sort_by(|a, b| b.0.total_cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    for (s, i, j) in cands {
        if !free_p[i] || !free_w[j] {
            continue;
        }
        let (p, w) = (&wanted[i], &found[j]);
        // the component at the same place, or one that does exactly the same, is no guess
        let sure = w.key("") == p.at.key
            || w.radius().is_some_and(|r| (r - p.radius).abs() <= EPSILON)
                && close(&w.place.offset, &p.offset);
        let own = if sure { Score::EXACT } else { guess(s) };
        let score = Score::combine(matching.score(&p.at.bone).into_iter().chain([own]));
        take(i, j, score.unwrap_or(own), &mut free_p, &mut free_w);
    }
    out
}

/// A chain as far as its collider list goes (read only: the list is dynamic bones').
struct ChainList {
    /// The chain's name, its root bone (as the dynamic bones rows name it).
    root: String,
    host: String,
    first: Option<String>,
    colliders: BTreeSet<Key>,
}

fn chain_lists(tree: &KeyedTree) -> Vec<ChainList> {
    let count = |c: &KeyedComponent, m: &str| match c.member(m).map(|t| &t.value) {
        Some(Val::Count(n)) => *n,
        _ => 0,
    };
    tree.slots
        .iter()
        .flat_map(|s| s.components_of(CHAIN).map(move |c| (s, c)))
        .map(|(s, c)| {
            let first = reference(c, "Bones[0].BoneSlot").map(|k| k.slot);
            ChainList {
                root: match (count(c, "Bones"), &first) {
                    (1, Some(b)) => slot_name(tree, b),
                    _ => s.name.clone(),
                },
                host: s.path.clone(),
                first,
                colliders: (0..count(c, "StaticColliders"))
                    .filter_map(|i| reference(c, &format!("StaticColliders[{i}]")))
                    .collect(),
            }
        })
        .collect()
}

/// Both sides' chains, for the notes about their lists.
struct Lists {
    project: Vec<ChainList>,
    world: Vec<ChainList>,
}

impl Lists {
    /// The project's chains that name the sphere.
    fn users(&self, p: &Wanted<'_>) -> Vec<&ChainList> {
        self.project
            .iter()
            .filter(|c| c.colliders.contains(&p.at.key))
            .collect()
    }

    fn in_world(&self, c: &ChainList) -> Option<&ChainList> {
        self.world
            .iter()
            .find(|w| w.host == c.host && w.first == c.first)
    }

    /// The world's chains that name `w`, by root; those that are one of `but` left out.
    fn world_users(&self, w: &Key, but: &[&ChainList]) -> Vec<String> {
        self.world
            .iter()
            .filter(|c| c.colliders.contains(w))
            .filter(|c| !but.iter().any(|b| b.host == c.host && b.first == c.first))
            .map(|c| c.root.clone())
            .collect()
    }
}

fn named(key: &'static str, roots: impl IntoIterator<Item = String>) -> Vec<Note> {
    let mut seen = BTreeSet::new();
    roots
        .into_iter()
        .filter(|r| seen.insert(r.clone()))
        .map(|r| Note::named(key, &r))
        .collect()
}

/// One row with both sides' spheres.
struct Pair<'a> {
    row: Row,
    project: Option<Wanted<'a>>,
    world: Option<Found<'a>>,
    /// Its place can't be written where it is: removed and added again.
    replace: bool,
}

fn xyz(v: &[f64; 3]) -> Shown {
    Shown::Text(format!("{:.4}, {:.4}, {:.4}", v[0], v[1], v[2]))
}

fn metres(r: Option<f64>) -> Shown {
    r.map_or(Shown::Missing, |r| Shown::Text(format!("{r:.4}")))
}

fn pairs<'a>(cx: &Context<'a>) -> (Vec<Pair<'a>>, Lists) {
    let world = &cx.world.tree;
    let bones = bones(&[cx.project, world]);
    let wanted = wanted(cx.project);
    let found = found(world, &bones);
    let matched: HashMap<usize, (usize, Score)> = match cx.matching.components() {
        Some(m) => wanted
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let (k, s) = m.get(&p.at.key)?;
                Some((i, (found.iter().position(|w| w.key("") == *k)?, *s)))
            })
            .collect(),
        None => match_spheres(&wanted, &found, cx.matching, &[])
            .into_iter()
            .map(|(p, w, s)| (p, (w, s)))
            .collect(),
    };
    let lists = Lists {
        project: chain_lists(cx.project),
        world: chain_lists(world),
    };
    let mut taken = vec![false; found.len()];
    let mut out = Vec::new();
    for (i, p) in wanted.into_iter().enumerate() {
        let name = label(p.at);
        let Some(&(j, score)) = matched.get(&i) else {
            let mut row = Row::new(RowKind::OnlyInProject, &name, &p.at.key.slot);
            if world.slot(&p.at.bone).is_none() {
                row.notes.push(Note::named(
                    NOTE_BONE_MISSING,
                    &slot_name(cx.project, &p.at.bone),
                ));
            }
            out.push(Pair {
                row,
                project: Some(p),
                world: None,
                replace: false,
            });
            continue;
        };
        taken[j] = true;
        let w = found[j].clone();
        let mut row = Row::new(RowKind::Same, &name, &p.at.key.slot);
        row.score = Some(score);
        let replace = compare_pair(cx, &p, &w, &mut row);
        if !w.slot.active() {
            row.notes.push(Note::new(NOTE_SLOT_OFF));
        }
        // a chain that names it in the project and not in the world: a Send of the chain writes its list
        let users = lists.users(&p);
        let lacking = users.iter().filter(|c| {
            lists
                .in_world(c)
                .is_some_and(|x| !x.colliders.contains(&w.key("")))
        });
        row.notes
            .extend(named(NOTE_CHAIN_SEND, lacking.map(|c| c.root.clone())));
        out.push(Pair {
            row,
            project: Some(p),
            world: Some(w),
            replace,
        });
    }
    for (j, w) in found.into_iter().enumerate() {
        if !taken[j] {
            out.push(Pair {
                row: Row::new(RowKind::OnlyInWorld, &w.name(), &w.slot.path),
                project: None,
                world: Some(w),
                replace: false,
            });
        }
    }
    (out, lists)
}

/// Fills the row of a matched sphere; true when a sync has to replace it.
fn compare_pair(cx: &Context<'_>, p: &Wanted<'_>, w: &Found<'_>, row: &mut Row) -> bool {
    let live = cx.world;
    if w.place.scale.is_none() {
        row.kind = RowKind::NotComparable;
        row.note = Some(NOTE_SCALE);
        return false;
    }
    let project_key = |member: &str| {
        Some(Key {
            member: member.to_owned(),
            ..p.at.key.clone()
        })
    };
    let other_bone = w.place.bone.as_deref() != Some(p.at.bone.as_str());
    if other_bone {
        row.fields.push(FieldDiff {
            field: FieldName::new(FIELD_BONE),
            key: None,
            project: Shown::Text(slot_name(cx.project, &p.at.bone)),
            world: w
                .place
                .bone
                .as_deref()
                .map_or(Shown::Empty, |b| Shown::Text(slot_name(&live.tree, b))),
        });
    }
    let radius = FieldName::new(FIELD_RADIUS);
    let r = w.radius();
    if w.radius_driven(live) {
        row.driven.push(radius);
    } else if r.is_none_or(|r| (r - p.radius).abs() > EPSILON * r.abs().max(1.0)) {
        row.fields.push(FieldDiff {
            field: radius,
            key: project_key("Radius"),
            project: metres(Some(p.radius)),
            world: metres(r),
        });
    }
    let offset = FieldName::new(FIELD_OFFSET);
    let mut moved = false;
    if w.offset_driven(live) {
        row.driven.push(offset);
    } else if !other_bone && !close(&w.place.offset, &p.offset) {
        moved = true;
        row.fields.push(FieldDiff {
            field: offset,
            key: (p.at.key.slot != p.at.bone).then(|| field_key(&p.at.key.slot, "Position")),
            project: xyz(&p.offset),
            world: xyz(&w.place.offset),
        });
    }
    let enabled = FieldName::new(FIELD_ENABLED);
    let (pe, we) = (p.comp.member("Enabled"), w.comp.member("Enabled"));
    if w.enabled_driven(live) {
        row.driven.push(enabled);
    } else if pe.is_some() && !matches!((pe, we), (Some(a), Some(b)) if same_value(a, b)) {
        row.fields.push(FieldDiff {
            field: enabled,
            key: project_key("Enabled"),
            project: show(pe),
            world: show(we),
        });
    }
    if !row.fields.is_empty() {
        row.kind = RowKind::Differs;
    }
    let replace = other_bone || (moved && !w.own);
    if replace {
        row.notes.push(Note::new(NOTE_REPLACE));
    }
    replace
}

/// What planning a sync needs.
struct Planner<'a, 'b> {
    cx: &'b Context<'a>,
    ids: Ids<'a>,
    lists: Lists,
    plan: Plan,
}

impl Planner<'_, '_> {
    fn id(&self, key: &Key) -> Result<String, Note> {
        self.ids
            .id(key)
            .map(str::to_owned)
            .ok_or_else(|| Note::named(NOTE_NOT_IN_WORLD, &slot_name(self.cx.project, &key.slot)))
    }

    /// The slot in the world that is the sphere's own but has lost its component: used again.
    fn empty_slot(&self, p: &Wanted<'_>) -> Option<(&KeyedSlot, f64)> {
        let world = self.cx.world;
        let s = world.tree.slot(&p.at.key.slot)?;
        let free = s.parent.as_deref() == Some(p.at.bone.as_str())
            && s.components.is_empty()
            && world.tree.children(&s.path).next().is_none()
            && !["Position", "Rotation", "Scale"]
                .iter()
                .any(|f| world.is_driven(&field_key(&s.path, f)));
        if !free {
            return None;
        }
        Some((s, Transform::of(s)?.even_scale()?))
    }

    /// Adds the project's sphere to change `c`: on its bone, or on a slot of its own at its offset.
    fn add(&mut self, c: usize, p: &Wanted<'_>, ids: &mut IdAlloc) -> Result<(), Note> {
        let host = self
            .ids
            .id(&field_key(&p.at.bone, ""))
            .map(str::to_owned)
            .ok_or_else(|| {
                Note::named(NOTE_BONE_MISSING, &slot_name(self.cx.project, &p.at.bone))
            })?;
        let mut radius = p.radius;
        let position = p.offset.to_vec();
        let slot = if p.at.key.slot == p.at.bone {
            host
        } else if let Some((id, rotation, scale)) = self.empty_slot(p).and_then(|(s, scale)| {
            let id = self.ids.id(&field_key(&s.path, ""))?;
            Some((id.to_owned(), floats::<4>(s, "Rotation")?.to_vec(), scale))
        }) {
            radius /= scale;
            self.pose(c, &id, position, rotation);
            id
        } else {
            let id = ids.new_id();
            self.plan.push(
                c,
                Op::AddSlot {
                    parent: host,
                    id: id.clone(),
                    name: slot_name(self.cx.project, &p.at.key.slot),
                    position: position.clone(),
                },
            );
            self.plan.expect(
                c,
                Expect::SlotPose {
                    slot: id.clone(),
                    position,
                    rotation: vec![0.0, 0.0, 0.0, 1.0],
                },
            );
            id
        };
        let id = ids.new_id();
        let mut members = members_of(p.comp, |_, _| true, |_| None);
        members.insert("Radius".into(), W::float(radius));
        self.plan.expect(
            c,
            Expect::Present {
                component: id.clone(),
            },
        );
        self.expect_values(c, &id, &members);
        self.plan.push(
            c,
            Op::AddComponent {
                slot,
                id,
                component_type: p.comp.key.ty.clone(),
                members,
            },
        );
        Ok(())
    }

    fn expect_values(&mut self, c: usize, component: &str, members: &Members) {
        for (path, value) in members {
            self.plan.expect(
                c,
                Expect::Value {
                    component: component.to_owned(),
                    path: path.clone(),
                    value: value.clone(),
                },
            );
        }
    }

    fn pose(&mut self, c: usize, slot: &str, position: Vec<f64>, rotation: Vec<f64>) {
        self.plan.expect(
            c,
            Expect::SlotPose {
                slot: slot.to_owned(),
                position: position.clone(),
                rotation: rotation.clone(),
            },
        );
        self.plan.push(
            c,
            Op::UpdateSlot {
                id: slot.to_owned(),
                position,
                rotation,
            },
        );
    }

    /// Removes the world's sphere, and its slot when that was there only for it.
    fn remove(&mut self, c: usize, w: &Found<'_>) -> Result<(), Note> {
        let id = self.id(&w.key(""))?;
        let slot = if w.own && !w.offset_driven(self.cx.world) {
            Some(self.id(&field_key(&w.slot.path, ""))?)
        } else {
            None
        };
        self.plan.push(c, Op::RemoveComponent { id: id.clone() });
        self.plan.expect(c, Expect::Gone { component: id });
        if let Some(id) = slot {
            self.plan.push(c, Op::RemoveSlot { id });
        }
        Ok(())
    }

    fn row(&mut self, pair: &Pair<'_>, ids: &mut IdAlloc) -> Result<(), Note> {
        let row = &pair.row;
        let change = |kind| {
            let mut c = Change::new(kind, &row.subject, &row.slot);
            c.score = row.score;
            c
        };
        match (row.kind, &pair.project, &pair.world) {
            (RowKind::OnlyInWorld, _, Some(w)) => {
                let mut ch = change(ChangeKind::Remove);
                ch.notes = named(NOTE_CHAIN_LOSES, self.lists.world_users(&w.key(""), &[]));
                let c = self.plan.change(ch);
                self.remove(c, w)
            }
            (RowKind::OnlyInProject, Some(p), _) => {
                let mut ch = change(ChangeKind::Add);
                ch.score = self.cx.matching.score(&p.at.bone);
                ch.notes = self.send_after(p);
                let c = self.plan.change(ch);
                self.add(c, p, ids)
            }
            (RowKind::Differs, Some(p), Some(w)) if pair.replace => {
                // removing it would take the user's own drive with it
                if !row.driven.is_empty() {
                    return Err(Note::new(NOTE_DRIVEN));
                }
                let mut ch = change(ChangeKind::Replace);
                ch.fields = row.fields.clone();
                ch.notes = self.send_after(p);
                let users = self.lists.users(p);
                ch.notes.extend(named(
                    NOTE_CHAIN_LOSES,
                    self.lists.world_users(&w.key(""), &users),
                ));
                let c = self.plan.change(ch);
                self.remove(c, w)?;
                self.add(c, p, ids)
            }
            (RowKind::Differs, Some(p), Some(w)) => {
                let mut ch = change(ChangeKind::Set);
                ch.fields = row.fields.clone();
                let c = self.plan.change(ch);
                self.set(c, row, p, w)
            }
            _ => Ok(()),
        }
    }

    /// The chains whose lists need a Send of their own once the sphere is added.
    fn send_after(&self, p: &Wanted<'_>) -> Vec<Note> {
        named(
            NOTE_CHAIN_SEND,
            self.lists.users(p).into_iter().map(|c| c.root.clone()),
        )
    }

    /// Writes what differs where the sphere is.
    fn set(&mut self, c: usize, row: &Row, p: &Wanted<'_>, w: &Found<'_>) -> Result<(), Note> {
        let differs = |key: &str| row.fields.iter().any(|f| f.field.key == key);
        let mut members = Members::new();
        if differs(FIELD_RADIUS) {
            // the world's own scale stays: the radius is written so that it comes out right under it
            members.insert(
                "Radius".into(),
                W::float(p.radius / w.place.scale.unwrap_or(1.0)),
            );
        }
        if differs(FIELD_ENABLED)
            && let Some(t) = p.comp.member("Enabled")
        {
            members.insert("Enabled".into(), W::Value(t.clone()));
        }
        if !members.is_empty() {
            let id = self.id(&w.key(""))?;
            self.expect_values(c, &id, &members);
            self.plan.push(c, Op::UpdateComponent { id, members });
        }
        if differs(FIELD_OFFSET) {
            let id = self.id(&field_key(&w.slot.path, ""))?;
            let rotation = floats::<4>(w.slot, "Rotation").unwrap_or([0.0, 0.0, 0.0, 1.0]);
            self.pose(c, &id, w.place.local(p.offset).to_vec(), rotation.to_vec());
        }
        Ok(())
    }
}

impl Module for Colliders {
    fn id(&self) -> &'static str {
        "colliders"
    }

    fn owns(&self, key: &Key, tree: &KeyedTree) -> bool {
        match &key.component {
            Some(ck) => ck.short_type() == SPHERE,
            None => {
                matches!(key.member.as_str(), "Position" | "Rotation" | "Scale")
                    && tree.slot(&key.slot).is_some_and(|s| {
                        s.components_of(SPHERE).next().is_some()
                            && own_slot(tree, s, &bones(&[tree]))
                    })
            }
        }
    }

    fn compare(&self, cx: &Context<'_>) -> Vec<Row> {
        pairs(cx).0.into_iter().map(|p| p.row).collect()
    }

    /// The sphere's component and the slots between it and its bone.
    fn ids_for(&self, cx: &Context<'_>, row: usize) -> Vec<Target> {
        let (pairs, _) = pairs(cx);
        let Some(w) = pairs.get(row).and_then(|p| p.world.as_ref()) else {
            return Vec::new();
        };
        let ids = Ids::of(cx.world);
        let slots = w
            .place
            .slots
            .iter()
            .filter_map(|s| ids.id(&field_key(s, "")));
        ids.id(&w.key(""))
            .map(|i| Target::Component(i.to_owned()))
            .into_iter()
            .chain(slots.map(|i| Target::Slot(i.to_owned())))
            .collect()
    }

    /// What survives a renamed slot: the bone, the shape and the size. Only for a slot of its own: a bone's match is
    /// not this module's business.
    fn evidence(&self, slot: &KeyedSlot, tree: &KeyedTree) -> Vec<String> {
        let Some(c) = slot.components_of(SPHERE).next() else {
            return Vec::new();
        };
        let bones = bones(&[tree]);
        if !own_slot(tree, slot, &bones) {
            return Vec::new();
        }
        let place = Place::of(tree, slot, &bones);
        let mut out = vec!["collider:sphere".to_owned()];
        if let Some(b) = &place.bone {
            out.push(format!("collider-bone:{}", slot_name(tree, b)));
        }
        if let Some((r, s)) = radius_of(c).zip(place.scale) {
            out.push(format!("collider-size:{:.3}", r * s));
        }
        out
    }

    fn counterparts(
        &self,
        project: &KeyedTree,
        world: &LiveAvatar,
        matching: &Matching,
        hand: &[(Key, Key)],
    ) -> Vec<Counterpart> {
        let bones = bones(&[project, &world.tree]);
        let (wanted, found) = (wanted(project), found(&world.tree, &bones));
        match_spheres(&wanted, &found, matching, hand)
            .into_iter()
            .map(|(p, w, score)| Counterpart {
                project: wanted[p].at.key.clone(),
                world: found[w].key(""),
                score,
            })
            .collect()
    }

    fn component_pin(
        &self,
        cx: &Context<'_>,
        project_row: usize,
        world_row: usize,
    ) -> Option<(Key, Key)> {
        let (pairs, _) = pairs(cx);
        let p = pairs.get(project_row)?.project.as_ref()?;
        let w = pairs.get(world_row)?.world.as_ref()?;
        Some((p.at.key.clone(), w.key("")))
    }

    fn candidate(
        &self,
        cx: &Context<'_>,
        rows: &[Row],
        project_row: usize,
        world_row: usize,
    ) -> u8 {
        if project_row == world_row
            && let Some(s) = rows[project_row].score
        {
            return s.percent;
        }
        let (pairs, _) = pairs(cx);
        let p = pairs.get(project_row).and_then(|p| p.project.as_ref());
        let w = pairs.get(world_row).and_then(|p| p.world.as_ref());
        p.zip(w).map_or(0, |(p, w)| guess(likeness(p, w)).percent)
    }

    fn syncs(&self) -> bool {
        true
    }

    fn plan(&self, cx: &Context<'_>, pick: &Pick, ids: &mut IdAlloc) -> Plan {
        let (pairs, lists) = pairs(cx);
        let mut planner = Planner {
            cx,
            ids: Ids::of(cx.world),
            lists,
            plan: Plan::default(),
        };
        for (i, pair) in pairs.iter().enumerate() {
            let picked = match pick {
                Pick::All => matches!(pair.row.kind, RowKind::Differs | RowKind::OnlyInProject),
                Pick::Rows(rows) => rows.contains(&i),
            };
            if !picked {
                continue;
            }
            let before = planner.plan.clone();
            if let Err(note) = planner.row(pair, ids) {
                // nothing of a change that can't be made whole
                planner.plan = before;
                planner.plan.skipped.push(Skipped {
                    row: i,
                    subject: pair.row.subject.clone(),
                    note,
                });
            }
        }
        let mut plan = planner.plan;
        plan.order();
        plan
    }
}

/// A plain float as read.
fn typed(value: Val) -> Typed {
    Typed { ty: None, value }
}

#[cfg(test)]
mod tests;
