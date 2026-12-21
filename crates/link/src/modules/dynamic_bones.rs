//! Dynamic bones (task 126; doc/resonite_link/compare_sync.md, modules; doc/mapping.md, physbones -> resonite dynamic bones):
//! the first module that syncs. Compares the avatar's `DynamicBoneChain`s with the project's and writes the
//! differences after the user confirms.
//!
//! Owns every `DynamicBoneChain` (its values, `Bones` with each entry's rest pose, radius modifier, collide and
//! drives, its `StaticColliders` list) and the `Position` / `Rotation` of the bones a chain lists (a bone a
//! removed chain lets go is put back at its rest pose). Not the collider components (the colliders module): a
//! collider the project's chain names and the world lacks is noted on the row and left out.
//!
//! Matching: a chain is its host slot and its first bone, so the chains `resonitePerChild` puts on each child and
//! two single-bone chains on one parent line up whatever order the components are in. Rows: same, differs (each
//! value with project / world, per bone radius, collide and whether the chain moves it, the collider list), only
//! in the project, only in the world. A rest pose that differs is a note (it comes from the model: import only).
//!
//! Sync (the user's decisions, 2026-12-21, in plan/126):
//! - values the world drives (the user's own ProtoFlux) are left alone
//! - a chain whose bone list changed is replaced: removed and added again in the same batch
//! - "Sync all" writes every row that differs and adds every chain only in the project; it never removes a chain
//!   only in the world, except one the project's added chains take over (after switching to one chain per child:
//!   the old chain on the root), which it replaces, listed in the confirm. A chain only in the world is otherwise
//!   removed only when its row is picked
//! - a chain is added with every value the package writes (enum values in an update of the new chain right after,
//!   so a refused enum type leaves the chain in), its bones' rest pose from the world (the replaced chain's entry,
//!   else the bone as it stands when nothing drives it, else the project's)
//! - a bone a removed chain let go that no chain moves after the sync goes back to its rest pose from the
//!   project's model
//! - a chain is not added on bones something else in the world moves (another chain, the user's drive)

use std::collections::{BTreeMap, BTreeSet};

use avipack_core::resonite::expected::{Key, KeyedComponent, KeyedSlot, KeyedTree, Typed, Val};

use crate::compare::{
    Context, FieldDiff, FieldName, Module, Note, Row, RowKind, Shown, same_value, show,
};
use crate::live::{LiveAvatar, Target};
use crate::write::{
    Change, ChangeKind, Expect, IdAlloc, Ids, Members, Op, Pick, Plan, W, members_of,
};

pub const CHAIN: &str = "DynamicBoneChain";

/// The chain values compared and written (core's `DynamicBoneSettings`, by Resonite member name). The writer's
/// other members (`UseLocalUserSpace`, `GrabPriority`, the spaces, the vibration enums, ...) are its fixed choices:
/// written when a chain is added, never compared.
pub const VALUES: &[&str] = &[
    "Inertia",
    "InertiaForce",
    "Damping",
    "Elasticity",
    "Stiffness",
    "SimulateTerminalBones",
    "BaseBoneRadius",
    "DynamicPlayerCollision",
    "CollideWithOwnBody",
    "CollideWithHead",
    "CollideWithBody",
    "CollideWithLeftHand",
    "CollideWithRightHand",
    "Gravity",
    "UseUserGravityDirection",
    "LocalForce",
    "GlobalStretch",
    "MaxStretchRatio",
    "StretchRestoreSpeed",
    "IsGrabbable",
    "AllowSteal",
    "IgnoreGrabOnFirstBone",
    "GrabRadiusTolerance",
    "GrabReleaseDistance",
    "GrabSlipping",
    "GrabTerminalBones",
];

/// Members Resonite sets while it runs: never written (`live::RUN_TIME_MEMBERS` leaves them out of the read).
const RUN_TIME: &[&str] = &["CurrentStretchRatio", "_activeGrabber"];

/// The members of one `Bones` entry the package writes.
const ENTRY: &[&str] = &[
    "BoneSlot",
    "OrigPosition",
    "OrigRotation",
    "RadiusModifier",
    "GrabOverride",
    "Collide",
    "_posDrive",
    "_rotDrive",
];

// Fluent keys of the row and change notes (locales/en/link.ftl).
pub const NOTE_REPLACE: &str = "link-db-replace";
pub const NOTE_REST_POSE: &str = "link-db-rest-pose";
pub const NOTE_COLLIDER_MISSING: &str = "link-db-collider-missing";
pub const NOTE_BONE_MISSING: &str = "link-db-bone-missing";
pub const NOTE_REPLACES: &str = "link-db-replaces";
pub const NOTE_REPLACED_BY_PROJECT: &str = "link-db-replaced-by-project";
pub const NOTE_SHARED: &str = "link-db-shared";
pub const NOTE_DRIVEN_ELSEWHERE: &str = "link-db-driven-elsewhere";
pub const NOTE_NOT_IN_WORLD: &str = "link-db-not-in-world";

pub struct DynamicBones;

/// One `Bones` entry as read.
#[derive(Debug, Clone, PartialEq)]
struct Bone {
    /// The bone's slot path.
    slot: Option<String>,
    orig_pos: Option<Vec<f64>>,
    orig_rot: Option<Vec<f64>>,
    radius: Option<f64>,
    collide: Option<bool>,
    pos_drive: Option<Key>,
    rot_drive: Option<Key>,
}

fn field_key(slot: &str, field: &str) -> Key {
    Key {
        slot: slot.to_owned(),
        component: None,
        member: field.to_owned(),
    }
}

fn slot_key(slot: &str) -> Key {
    field_key(slot, "")
}

impl Bone {
    /// Whether the entry's drives point at its bone's own `Position` / `Rotation` (a chain moves a bone only
    /// through them).
    fn moves(&self) -> bool {
        self.slot.as_ref().is_some_and(|s| {
            self.pos_drive.as_ref() == Some(&field_key(s, "Position"))
                && self.rot_drive.as_ref() == Some(&field_key(s, "Rotation"))
        })
    }
}

/// A chain as read from either side.
#[derive(Debug, Clone)]
struct Chain<'a> {
    host: &'a KeyedSlot,
    comp: &'a KeyedComponent,
    bones: Vec<Bone>,
    /// `StaticColliders`: each a collider component's key, `None` for an empty entry or one not followed.
    colliders: Vec<Option<Key>>,
}

impl<'a> Chain<'a> {
    fn read(host: &'a KeyedSlot, comp: &'a KeyedComponent) -> Self {
        let m = |p: &str| comp.member(p).map(|t| &t.value);
        let count = |p: &str| match m(p) {
            Some(Val::Count(n)) => *n,
            _ => 0,
        };
        let floats = |p: &str| match m(p) {
            Some(Val::Floats(v)) => Some(v.clone()),
            _ => None,
        };
        let reference = |p: &str| match m(p) {
            Some(Val::Ref(k)) => Some(k.clone()),
            _ => None,
        };
        let bones = (0..count("Bones"))
            .map(|i| {
                let e = |n: &str| format!("Bones[{i}].{n}");
                Bone {
                    slot: reference(&e("BoneSlot"))
                        .filter(|k| k.component.is_none() && k.member.is_empty())
                        .map(|k| k.slot),
                    orig_pos: floats(&e("OrigPosition")),
                    orig_rot: floats(&e("OrigRotation")),
                    radius: match m(&e("RadiusModifier")) {
                        Some(Val::Float(f)) => Some(*f),
                        _ => None,
                    },
                    collide: match m(&e("Collide")) {
                        Some(Val::Bool(b)) => Some(*b),
                        _ => None,
                    },
                    pos_drive: reference(&e("_posDrive")),
                    rot_drive: reference(&e("_rotDrive")),
                }
            })
            .collect();
        let colliders = (0..count("StaticColliders"))
            .map(|i| reference(&format!("StaticColliders[{i}]")))
            .collect();
        Chain {
            host,
            comp,
            bones,
            colliders,
        }
    }

    /// The component's key (what a reference to the chain holds).
    fn key(&self) -> Key {
        self.member_key("")
    }

    fn member_key(&self, member: &str) -> Key {
        Key {
            slot: self.host.path.clone(),
            component: Some(self.comp.key.clone()),
            member: member.to_owned(),
        }
    }

    fn first_bone(&self) -> Option<&str> {
        self.bones.first().and_then(|b| b.slot.as_deref())
    }

    fn bone_paths(&self) -> Vec<String> {
        self.bones.iter().filter_map(|b| b.slot.clone()).collect()
    }

    fn value(&self, name: &str) -> Option<&'a Typed> {
        self.comp.member(name)
    }

    /// The chain's name in the UI: its root bone (the host; a chain on a root without child bones sits on the
    /// root's parent with the root as its only bone).
    fn subject(&self, tree: &KeyedTree) -> String {
        match (self.bones.len(), self.first_bone()) {
            (1, Some(b)) => slot_name(tree, b),
            _ => self.host.name.clone(),
        }
    }
}

/// The name of the slot at `path` (its last name when the tree does not have it).
fn slot_name(tree: &KeyedTree, path: &str) -> String {
    tree.slot(path).map_or_else(
        || path.rsplit('/').next().unwrap_or(path).to_owned(),
        |s| s.name.clone(),
    )
}

/// Every chain of a tree, in tree order.
fn chains(tree: &KeyedTree) -> Vec<Chain<'_>> {
    tree.slots
        .iter()
        .flat_map(|s| s.components_of(CHAIN).map(move |c| Chain::read(s, c)))
        .collect()
}

/// Whether the world has the collider a key names (by path and component, as the package places it).
fn world_has(world: &KeyedTree, k: &Key) -> bool {
    world.slot(&k.slot).is_some_and(|s| {
        s.components
            .iter()
            .any(|c| Some(&c.key) == k.component.as_ref())
    })
}

/// Two float lists equal within the comparison's tolerance; `rotation`: also the negation.
fn close(a: &[f64], b: &[f64], rotation: bool) -> bool {
    let near = |p: &f64, q: &f64| (p - q).abs() <= 1e-4 * p.abs().max(q.abs()).max(1.0);
    a.len() == b.len()
        && (a.iter().zip(b).all(|(p, q)| near(p, q))
            || (rotation && a.iter().zip(b).all(|(p, q)| near(p, &-q))))
}

/// Names for a list of bones or colliders: the first few, then how many more.
fn names(tree: &KeyedTree, paths: &[String]) -> Shown {
    if paths.is_empty() {
        return Shown::Empty;
    }
    let mut n: Vec<String> = paths.iter().take(4).map(|p| slot_name(tree, p)).collect();
    if paths.len() > 4 {
        n.push(format!("… ({})", paths.len()));
    }
    Shown::Text(n.join(", "))
}

/// One row with both sides' chains and what the sync needs to know.
struct Pair<'a> {
    row: Row,
    project: Option<Chain<'a>>,
    world: Option<Chain<'a>>,
    /// The bone list changed: replaced, not edited.
    replace: bool,
    /// The project's colliders the world has (keys).
    colliders: Vec<Key>,
    /// The project's bones (and host) the world lacks.
    missing: Vec<String>,
    /// For a chain only in the world: the rows only in the project that take over its bones.
    taken_by: Vec<usize>,
}

/// How well a project chain's slots (its host and bones) matched the world's (task 135); `None` when one did not.
fn chain_score(cx: &Context<'_>, p: &Chain<'_>) -> Option<crate::compare::Score> {
    cx.matching.score_of(
        std::iter::once(p.host.path.as_str())
            .chain(p.bones.iter().filter_map(|b| b.slot.as_deref())),
    )
}

/// Whether chain `a` lies in `b`'s place: they share a bone and one's root is in the other (the old chain on the
/// root against the chains on each child, after switching `resonitePerChild`, and back).
fn takes_over(a: &Chain<'_>, b: &Chain<'_>) -> bool {
    let (ab, bb) = (a.bone_paths(), b.bone_paths());
    let shared = ab.iter().any(|x| bb.contains(x));
    let inside = |host: &str, bones: &[String], other: &str| {
        other == host || bones.iter().any(|x| x == other)
    };
    shared && (inside(&b.host.path, &bb, &a.host.path) || inside(&a.host.path, &ab, &b.host.path))
}

impl DynamicBones {
    fn pairs<'a>(&self, cx: &Context<'a>) -> Vec<Pair<'a>> {
        let project = cx.project;
        let live = cx.world;
        let world = &live.tree;
        let mut worlds: Vec<Option<Chain<'a>>> = chains(world).into_iter().map(Some).collect();
        let mut pairs = Vec::new();
        for p in chains(project) {
            let found = worlds.iter().position(|w| {
                w.as_ref()
                    .is_some_and(|w| w.host.path == p.host.path && w.first_bone() == p.first_bone())
            });
            let subject = p.subject(project);
            let mut missing: Vec<String> = std::iter::once(p.host.path.clone())
                .chain(p.bone_paths())
                .filter(|b| world.slot(b).is_none())
                .collect();
            missing.dedup();
            let (colliders, lacking): (Vec<Key>, Vec<Key>) = p
                .colliders
                .iter()
                .flatten()
                .cloned()
                .partition(|k| world_has(world, k));
            let mut row;
            let mut replace = false;
            match found.and_then(|i| worlds[i].take()) {
                Some(w) => {
                    row = Row::new(RowKind::Same, &subject, &p.host.path);
                    row.score = chain_score(cx, &p);
                    replace = self.compare_pair(live, project, &p, &w, &colliders, &mut row);
                    if !row.fields.is_empty() {
                        row.kind = RowKind::Differs;
                    }
                    pairs.push(Pair {
                        row,
                        project: Some(p),
                        world: Some(w),
                        replace,
                        colliders,
                        missing,
                        taken_by: Vec::new(),
                    });
                    let pair = pairs.last_mut().unwrap();
                    for k in &lacking {
                        pair.row.notes.push(Note::named(
                            NOTE_COLLIDER_MISSING,
                            &slot_name(project, &k.slot),
                        ));
                    }
                    if replace {
                        pair.row.notes.push(Note::new(NOTE_REPLACE));
                    }
                    continue;
                }
                None => row = Row::new(RowKind::OnlyInProject, &subject, &p.host.path),
            }
            for b in &missing {
                row.notes
                    .push(Note::named(NOTE_BONE_MISSING, &slot_name(project, b)));
            }
            for k in &lacking {
                row.notes.push(Note::named(
                    NOTE_COLLIDER_MISSING,
                    &slot_name(project, &k.slot),
                ));
            }
            pairs.push(Pair {
                row,
                project: Some(p),
                world: None,
                replace,
                colliders,
                missing,
                taken_by: Vec::new(),
            });
        }
        for w in worlds.into_iter().flatten() {
            let row = Row::new(RowKind::OnlyInWorld, &w.subject(world), &w.host.path);
            pairs.push(Pair {
                row,
                project: None,
                world: Some(w),
                replace: false,
                colliders: Vec::new(),
                missing: Vec::new(),
                taken_by: Vec::new(),
            });
        }
        // chains only in the world that chains only in the project take over
        for wi in 0..pairs.len() {
            if pairs[wi].row.kind != RowKind::OnlyInWorld {
                continue;
            }
            let mut taken = Vec::new();
            for pi in 0..pairs.len() {
                if pairs[pi].row.kind != RowKind::OnlyInProject {
                    continue;
                }
                if let (Some(w), Some(p)) = (&pairs[wi].world, &pairs[pi].project)
                    && takes_over(p, w)
                {
                    taken.push(pi);
                }
            }
            if !taken.is_empty() {
                let wsubject = pairs[wi].row.subject.clone();
                pairs[wi]
                    .row
                    .notes
                    .push(Note::new(NOTE_REPLACED_BY_PROJECT));
                for pi in &taken {
                    pairs[*pi]
                        .row
                        .notes
                        .push(Note::named(NOTE_REPLACES, &wsubject));
                }
                pairs[wi].taken_by = taken;
            }
        }
        pairs
    }

    /// Fills the row of a matched chain; true when its bone list changed.
    fn compare_pair(
        &self,
        live: &LiveAvatar,
        project: &KeyedTree,
        p: &Chain<'_>,
        w: &Chain<'_>,
        colliders: &[Key],
        row: &mut Row,
    ) -> bool {
        for name in VALUES {
            let field = FieldName::named("link-field-member", name);
            let (pv, wv) = (p.value(name), w.value(name));
            if pv.is_none() {
                continue;
            }
            if live.is_driven(&w.member_key(name)) {
                row.driven.push(field);
            } else if !matches!((pv, wv), (Some(a), Some(b)) if same_value(a, b)) {
                row.fields.push(FieldDiff {
                    field,
                    key: Some(p.member_key(name)),
                    project: show(pv),
                    world: show(wv),
                });
            }
        }
        let (pb, wb) = (p.bone_paths(), w.bone_paths());
        let replace = pb != wb || p.bones.len() != w.bones.len();
        if replace {
            row.fields.push(FieldDiff {
                field: FieldName::new("link-field-db-bones"),
                key: Some(p.member_key("Bones")),
                project: names(project, &pb),
                world: names(&live.tree, &wb),
            });
        } else {
            for (i, (a, b)) in p.bones.iter().zip(&w.bones).enumerate() {
                let bone = slot_name(project, a.slot.as_deref().unwrap_or_default());
                let key = |n: &str| Some(p.member_key(&format!("Bones[{i}].{n}")));
                let num =
                    |v: Option<f64>| v.map_or(Shown::Missing, |f| Shown::Text(format!("{f:.4}")));
                let yes = |v: Option<bool>| match v {
                    Some(true) => Shown::Yes,
                    Some(false) => Shown::No,
                    None => Shown::Missing,
                };
                if !matches!((a.radius, b.radius), (Some(x), Some(y)) if close(&[x], &[y], false)) {
                    row.fields.push(FieldDiff {
                        field: FieldName::named("link-field-db-bone-radius", &bone),
                        key: key("RadiusModifier"),
                        project: num(a.radius),
                        world: num(b.radius),
                    });
                }
                if a.collide != b.collide {
                    row.fields.push(FieldDiff {
                        field: FieldName::named("link-field-db-bone-collide", &bone),
                        key: key("Collide"),
                        project: yes(a.collide),
                        world: yes(b.collide),
                    });
                }
                if !b.moves() {
                    row.fields.push(FieldDiff {
                        field: FieldName::named("link-field-db-bone-moves", &bone),
                        key: key("_posDrive"),
                        project: Shown::Yes,
                        world: Shown::No,
                    });
                }
                let same_pose = matches!((&a.orig_pos, &b.orig_pos), (Some(x), Some(y)) if close(x, y, false))
                    && matches!((&a.orig_rot, &b.orig_rot), (Some(x), Some(y)) if close(x, y, true));
                if !same_pose {
                    row.notes.push(Note::named(NOTE_REST_POSE, &bone));
                }
            }
        }
        // the colliders the world has that the project names, against what the chain names (order does not
        // matter to the chain; an empty entry names none)
        let want: BTreeSet<&Key> = colliders.iter().collect();
        let now: BTreeSet<&Key> = w.colliders.iter().flatten().collect();
        if want != now {
            let paths =
                |ks: &mut dyn Iterator<Item = &Key>| ks.map(|k| k.slot.clone()).collect::<Vec<_>>();
            row.fields.push(FieldDiff {
                field: FieldName::new("link-field-db-colliders"),
                key: Some(p.member_key("StaticColliders")),
                project: names(project, &paths(&mut colliders.iter())),
                world: names(&live.tree, &paths(&mut w.colliders.iter().flatten())),
            });
        }
        replace
    }
}

/// A rest pose: position and rotation.
type Pose = (Vec<f64>, Vec<f64>);

/// What the planning of one sync knows.
struct Ctx<'a, 'b> {
    project: &'a KeyedTree,
    live: &'a LiveAvatar,
    ids: Ids<'a>,
    pairs: &'b [Pair<'a>],
    /// Bone path -> the pair whose world chain lists it.
    moved_by: BTreeMap<String, usize>,
    /// Pairs whose world chain this sync removes.
    removed: BTreeSet<usize>,
}

/// A planned add or update: its operations' members and what to expect.
struct Written {
    members: Members,
    /// An added chain's enum values (written right after the add).
    enums: Members,
    expects: Vec<Expect>,
}

fn is_enum(t: &Typed) -> bool {
    t.ty.as_ref().is_some_and(|ty| ty.enum_type().is_some())
}

/// Expectations for every plain value in `members` (nested sync objects by path).
fn expect_values(component: &str, path: &str, members: &Members, out: &mut Vec<Expect>) {
    for (k, w) in members {
        let p = if path.is_empty() {
            k.clone()
        } else {
            format!("{path}.{k}")
        };
        match w {
            W::Object(m) => expect_values(component, &p, m, out),
            W::List(_) => {}
            w => out.push(Expect::Value {
                component: component.to_owned(),
                path: p,
                value: w.clone(),
            }),
        }
    }
}

impl Ctx<'_, '_> {
    fn id(&self, key: &Key) -> Result<String, Note> {
        self.ids
            .id(key)
            .map(str::to_owned)
            .ok_or_else(|| Note::named(NOTE_NOT_IN_WORLD, &slot_name(self.project, &key.slot)))
    }

    fn bone_name(&self, path: &str) -> String {
        slot_name(self.project, path)
    }

    /// The members of a new chain for the project's `p` (replacing `replaced`, a pair index, if any).
    fn add(&self, pi: usize, replaced: Option<usize>, new_id: &str) -> Result<Written, Note> {
        let pair = &self.pairs[pi];
        let p = pair.project.as_ref().expect("a project chain");
        if let Some(b) = pair.missing.first() {
            return Err(Note::named(NOTE_BONE_MISSING, &self.bone_name(b)));
        }
        let target = |k: &Key| self.ids.id(k).map(str::to_owned);
        let mut members = members_of(
            p.comp,
            |path, t| !RUN_TIME.contains(&path) && !is_enum(t),
            target,
        );
        let enums = members_of(p.comp, |_, t| is_enum(t), target);
        let mut expects = Vec::new();
        expect_values(new_id, "", &members, &mut expects);
        expect_values(new_id, "", &enums, &mut expects);
        let mut entries = Vec::new();
        for (i, b) in p.bones.iter().enumerate() {
            let Some(bone) = b.slot.clone() else {
                continue;
            };
            // another chain in the world moves this bone, and stays
            if let Some(&other) = self.moved_by.get(&bone)
                && !self.removed.contains(&other)
                && Some(other) != replaced
            {
                return Err(Note::named(NOTE_SHARED, &self.pairs[other].row.subject));
            }
            let pos_key = field_key(&bone, "Position");
            let rot_key = field_key(&bone, "Rotation");
            let driven = self.live.is_driven(&pos_key) || self.live.is_driven(&rot_key);
            if driven && !self.moved_by.contains_key(&bone) {
                return Err(Note::named(NOTE_DRIVEN_ELSEWHERE, &self.bone_name(&bone)));
            }
            // the rest pose from the world: the entry of the chain moving it now (removed in this sync), else the
            // bone as it stands when nothing drives it, else the project's
            let old = self
                .moved_by
                .get(&bone)
                .and_then(|w| self.pairs[*w].world.as_ref())
                .and_then(|w| w.bones.iter().find(|e| e.slot.as_deref() == Some(&bone)))
                .and_then(|e| Some((e.orig_pos.clone()?, e.orig_rot.clone()?)));
            let standing = (!driven)
                .then(|| self.live.tree.slot(&bone))
                .flatten()
                .and_then(|s| match (s.field("Position"), s.field("Rotation")) {
                    (
                        Some(Typed {
                            value: Val::Floats(p),
                            ..
                        }),
                        Some(Typed {
                            value: Val::Floats(r),
                            ..
                        }),
                    ) => Some((p.clone(), r.clone())),
                    _ => None,
                });
            let (pos, rot) = old
                .or(standing)
                .or_else(|| Some((b.orig_pos.clone()?, b.orig_rot.clone()?)))
                .unwrap_or_else(|| (vec![0.0; 3], vec![0.0, 0.0, 0.0, 1.0]));
            let mut e = Members::new();
            e.insert("BoneSlot".into(), W::Ref(Some(self.id(&slot_key(&bone))?)));
            e.insert("OrigPosition".into(), W::float3(&pos));
            e.insert("OrigRotation".into(), W::float_q(&rot));
            e.insert("RadiusModifier".into(), W::float(b.radius.unwrap_or(1.0)));
            e.insert("GrabOverride".into(), W::Ref(None));
            e.insert("Collide".into(), W::bool(b.collide.unwrap_or(true)));
            e.insert("_posDrive".into(), W::Ref(Some(self.id(&pos_key)?)));
            e.insert("_rotDrive".into(), W::Ref(Some(self.id(&rot_key)?)));
            debug_assert!(e.keys().all(|k| ENTRY.contains(&k.as_str())));
            expect_values(new_id, &format!("Bones[{i}]"), &e, &mut expects);
            entries.push((None, W::Object(e)));
        }
        expects.push(Expect::Len {
            component: new_id.into(),
            path: "Bones".into(),
            len: entries.len(),
        });
        members.insert("Bones".into(), W::List(entries));
        let cols: Vec<(Option<String>, W)> = pair
            .colliders
            .iter()
            .filter_map(|k| self.ids.id(k))
            .map(|id| (None, W::Ref(Some(id.to_owned()))))
            .collect();
        if !cols.is_empty() {
            for (i, (_, w)) in cols.iter().enumerate() {
                expects.push(Expect::Value {
                    component: new_id.into(),
                    path: format!("StaticColliders[{i}]"),
                    value: w.clone(),
                });
            }
            expects.push(Expect::Len {
                component: new_id.into(),
                path: "StaticColliders".into(),
                len: cols.len(),
            });
            members.insert("StaticColliders".into(), W::List(cols));
        }
        expects.push(Expect::Present {
            component: new_id.into(),
        });
        Ok(Written {
            members,
            enums,
            expects,
        })
    }

    /// The update of a matched chain whose bone list is the same.
    fn update(&self, pi: usize) -> Result<Option<(String, Written)>, Note> {
        let pair = &self.pairs[pi];
        let (p, w) = (
            pair.project.as_ref().expect("project"),
            pair.world.as_ref().expect("world"),
        );
        let cid = self.id(&w.key())?;
        let mut members = Members::new();
        let mut expects = Vec::new();
        let differs = |field: &str| {
            pair.row.fields.iter().any(|f| {
                f.field.name.as_deref() == Some(field) && f.field.key == "link-field-member"
            })
        };
        for name in VALUES {
            if differs(name)
                && let Some(t) = p.value(name)
            {
                members.insert((*name).to_owned(), W::Value(t.clone()));
            }
        }
        let bones_touched = pair.row.fields.iter().any(|f| {
            matches!(
                f.field.key,
                "link-field-db-bone-radius"
                    | "link-field-db-bone-collide"
                    | "link-field-db-bone-moves"
            )
        });
        if bones_touched {
            // every entry by its id with its bone (an entry sent without it was once cleared) and the project's
            // radius modifier and collide; the drives only where they don't move the bone
            let mut entries = Vec::new();
            for (i, (pb, wb)) in p.bones.iter().zip(&w.bones).enumerate() {
                let Some(bone) = wb.slot.clone() else {
                    continue;
                };
                let eid = self.id(&w.member_key(&format!("Bones[{i}]")))?;
                let mut e = Members::new();
                e.insert("BoneSlot".into(), W::Ref(Some(self.id(&slot_key(&bone))?)));
                e.insert("RadiusModifier".into(), W::float(pb.radius.unwrap_or(1.0)));
                e.insert("Collide".into(), W::bool(pb.collide.unwrap_or(true)));
                if !wb.moves() {
                    for (which, field) in [("_posDrive", "Position"), ("_rotDrive", "Rotation")] {
                        let k = field_key(&bone, field);
                        let own = match which {
                            "_posDrive" => wb.pos_drive.as_ref(),
                            _ => wb.rot_drive.as_ref(),
                        };
                        if own != Some(&k) && self.live.is_driven(&k) {
                            return Err(Note::named(NOTE_DRIVEN_ELSEWHERE, &self.bone_name(&bone)));
                        }
                        e.insert(which.into(), W::Ref(Some(self.id(&k)?)));
                    }
                }
                expect_values(&cid, &format!("Bones[{i}]"), &e, &mut expects);
                entries.push((Some(eid), W::Object(e)));
            }
            members.insert("Bones".into(), W::List(entries));
        }
        if pair
            .row
            .fields
            .iter()
            .any(|f| f.field.key == "link-field-db-colliders")
        {
            let ids: Vec<String> = (0..w.colliders.len())
                .map(|i| self.id(&w.member_key(&format!("StaticColliders[{i}]"))))
                .collect::<Result<_, _>>()?;
            let targets: Vec<Option<String>> = pair
                .colliders
                .iter()
                .map(|k| self.ids.id(k).map(str::to_owned))
                .collect();
            let list = reshape(&ids, targets);
            // a list written to none keeps one empty entry
            let len = list.len().max(usize::from(!w.colliders.is_empty()));
            for (i, (_, t)) in list.iter().enumerate() {
                expects.push(Expect::Value {
                    component: cid.clone(),
                    path: format!("StaticColliders[{i}]"),
                    value: t.clone(),
                });
            }
            expects.push(Expect::Len {
                component: cid.clone(),
                path: "StaticColliders".into(),
                len,
            });
            members.insert("StaticColliders".into(), W::List(list));
        }
        expect_values(
            &cid,
            "",
            &members
                .iter()
                .filter(|(k, _)| VALUES.contains(&k.as_str()))
                .map(|(k, w)| (k.clone(), w.clone()))
                .collect(),
            &mut expects,
        );
        if members.is_empty() {
            return Ok(None);
        }
        Ok(Some((
            cid,
            Written {
                members,
                enums: Members::new(),
                expects,
            },
        )))
    }
}

/// `StaticColliders` written over the world's list in place (lists are walked by place; doc/resonite_link.md,
/// writing lists): `n` new over `m` now sends the new ones with the ids of the last `n` (the first `m - n` go),
/// or all `m` ids and the rest without (added); a list can't be emptied, so none leaves one empty entry.
pub fn reshape(world_ids: &[String], targets: Vec<Option<String>>) -> Vec<(Option<String>, W)> {
    let (n, m) = (targets.len(), world_ids.len());
    if n == 0 {
        return world_ids
            .last()
            .map(|id| vec![(Some(id.clone()), W::Ref(None))])
            .unwrap_or_default();
    }
    let ids: Vec<Option<String>> = if n <= m {
        world_ids[m - n..].iter().cloned().map(Some).collect()
    } else {
        world_ids
            .iter()
            .cloned()
            .map(Some)
            .chain(std::iter::repeat_n(None, n - m))
            .collect()
    };
    ids.into_iter()
        .zip(targets)
        .map(|(id, t)| (id, W::Ref(t)))
        .collect()
}

impl Module for DynamicBones {
    fn id(&self) -> &'static str {
        "dynamic_bones"
    }

    fn owns(&self, key: &Key, tree: &KeyedTree) -> bool {
        match &key.component {
            Some(ck) => ck.short_type() == CHAIN,
            None => {
                matches!(key.member.as_str(), "Position" | "Rotation")
                    && chains(tree)
                        .iter()
                        .any(|c| c.bones.iter().any(|b| b.slot.as_deref() == Some(&key.slot)))
            }
        }
    }

    fn compare(&self, cx: &Context<'_>) -> Vec<Row> {
        self.pairs(cx).into_iter().map(|p| p.row).collect()
    }

    /// A chain's `DynamicBoneChain` and the bone slots it lists (task 136), as the read has them.
    fn ids_for(&self, cx: &Context<'_>, row: usize) -> Vec<Target> {
        let pairs = self.pairs(cx);
        let Some(w) = pairs.get(row).and_then(|p| p.world.as_ref()) else {
            return Vec::new();
        };
        let ids = Ids::of(cx.world);
        let mut out: Vec<Target> = ids
            .id(&w.key())
            .map(|i| Target::Component(i.to_owned()))
            .into_iter()
            .collect();
        out.extend(
            w.bone_paths()
                .iter()
                .filter_map(|b| ids.id(&slot_key(b)))
                .map(|i| Target::Slot(i.to_owned())),
        );
        out
    }

    /// A chain host's bone names (task 135): they survive a renamed path.
    fn evidence(&self, slot: &KeyedSlot, tree: &KeyedTree) -> Vec<String> {
        slot.components_of(CHAIN)
            .flat_map(|c| Chain::read(slot, c).bone_paths())
            .map(|b| slot_name(tree, &b))
            .collect()
    }

    /// A chain linked by hand pins its host and its bones, in order.
    fn pins(
        &self,
        cx: &Context<'_>,
        _rows: &[Row],
        project_row: usize,
        world_row: usize,
    ) -> Vec<(String, String)> {
        let pairs = self.pairs(cx);
        let (Some(p), Some(w)) = (
            pairs.get(project_row).and_then(|x| x.project.as_ref()),
            pairs.get(world_row).and_then(|x| x.world.as_ref()),
        ) else {
            return Vec::new();
        };
        std::iter::once((p.host.path.clone(), w.host.path.clone()))
            .chain(p.bone_paths().into_iter().zip(w.bone_paths()))
            .collect()
    }

    fn syncs(&self) -> bool {
        true
    }

    fn plan(&self, cx: &Context<'_>, pick: &Pick, ids: &mut IdAlloc) -> Plan {
        let pairs = self.pairs(cx);
        let mut picked: BTreeSet<usize> = match pick {
            Pick::All => pairs
                .iter()
                .enumerate()
                .filter(|(_, p)| matches!(p.row.kind, RowKind::Differs | RowKind::OnlyInProject))
                .map(|(i, _)| i)
                .collect(),
            Pick::Rows(rows) => rows.iter().copied().filter(|i| *i < pairs.len()).collect(),
        };
        // "Sync all": a chain only in the world that the project's added chains take over is replaced
        let taken_over: BTreeSet<usize> = match pick {
            Pick::All => pairs
                .iter()
                .enumerate()
                .filter(|(_, p)| {
                    !p.taken_by.is_empty() && p.taken_by.iter().any(|t| picked.contains(t))
                })
                .map(|(i, _)| i)
                .collect(),
            Pick::Rows(_) => BTreeSet::new(),
        };
        picked.extend(taken_over.iter().copied());
        let mut moved_by = BTreeMap::new();
        for (i, p) in pairs.iter().enumerate() {
            if let Some(w) = &p.world {
                for b in w.bone_paths() {
                    moved_by.insert(b, i);
                }
            }
        }
        let removed: BTreeSet<usize> = pairs
            .iter()
            .enumerate()
            .filter(|(i, p)| {
                picked.contains(i)
                    && (p.row.kind == RowKind::OnlyInWorld || (p.replace && p.missing.is_empty()))
            })
            .map(|(i, _)| i)
            .collect();
        let ctx = Ctx {
            project: cx.project,
            live: cx.world,
            ids: Ids::of(cx.world),
            pairs: &pairs,
            moved_by,
            removed,
        };
        let mut plan = Plan::default();
        // bones some chain moves after the sync (not reset), and the entries removed chains let go
        let mut kept: BTreeSet<String> = BTreeSet::new();
        let mut released: Vec<(String, Option<Pose>)> = Vec::new();
        let world_bones =
            |p: &Pair<'_>| p.world.as_ref().map(|w| w.bone_paths()).unwrap_or_default();
        for (i, pair) in pairs.iter().enumerate() {
            if !picked.contains(&i) || pair.row.kind == RowKind::Same {
                kept.extend(world_bones(pair));
                continue;
            }
            let subject = pair.row.subject.clone();
            let slot = pair.row.slot.clone();
            let result: Result<(), Note> = (|| {
                match pair.row.kind {
                    RowKind::OnlyInWorld => {
                        let w = pair.world.as_ref().expect("world");
                        let cid = ctx.id(&w.key())?;
                        let mut change =
                            crate::write::Change::new(ChangeKind::Remove, &subject, &slot);
                        if taken_over.contains(&i) {
                            change.notes.push(Note::new(NOTE_REPLACED_BY_PROJECT));
                        }
                        let c = plan.change(change);
                        plan.push(c, Op::RemoveComponent { id: cid.clone() });
                        plan.expect(c, Expect::Gone { component: cid });
                        released.extend(w.bones.iter().filter_map(|b| {
                            Some((b.slot.clone()?, b.orig_pos.clone().zip(b.orig_rot.clone())))
                        }));
                    }
                    RowKind::OnlyInProject => {
                        let p = pair.project.as_ref().expect("project");
                        let new_id = ids.new_id();
                        let written = ctx.add(i, None, &new_id)?;
                        let host = ctx.id(&slot_key(&p.host.path))?;
                        let mut change = Change::new(ChangeKind::Add, &subject, &slot);
                        change.score = chain_score(cx, p);
                        change.notes = pair
                            .row
                            .notes
                            .iter()
                            .filter(|n| n.key == NOTE_COLLIDER_MISSING || n.key == NOTE_REPLACES)
                            .cloned()
                            .collect();
                        let c = plan.change(change);
                        add_ops(&mut plan, c, host, new_id, p, written);
                        kept.extend(p.bone_paths());
                    }
                    RowKind::Differs if pair.replace => {
                        let (p, w) = (
                            pair.project.as_ref().expect("p"),
                            pair.world.as_ref().expect("w"),
                        );
                        let old = ctx.id(&w.key())?;
                        let new_id = ids.new_id();
                        let written = ctx.add(i, Some(i), &new_id)?;
                        let host = ctx.id(&slot_key(&p.host.path))?;
                        let mut change = Change::new(ChangeKind::Replace, &subject, &slot);
                        change.score = pair.row.score;
                        change.fields = pair
                            .row
                            .fields
                            .iter()
                            .filter(|f| f.field.key == "link-field-db-bones")
                            .cloned()
                            .collect();
                        change.notes = pair
                            .row
                            .notes
                            .iter()
                            .filter(|n| n.key == NOTE_COLLIDER_MISSING)
                            .cloned()
                            .collect();
                        let c = plan.change(change);
                        plan.push(c, Op::RemoveComponent { id: old.clone() });
                        plan.expect(c, Expect::Gone { component: old });
                        add_ops(&mut plan, c, host, new_id, p, written);
                        released.extend(w.bones.iter().filter_map(|b| {
                            Some((b.slot.clone()?, b.orig_pos.clone().zip(b.orig_rot.clone())))
                        }));
                        kept.extend(p.bone_paths());
                    }
                    RowKind::Differs => {
                        if let Some((cid, written)) = ctx.update(i)? {
                            let mut change = Change::new(ChangeKind::Set, &subject, &slot);
                            change.fields = pair.row.fields.clone();
                            change.score = pair.row.score;
                            let c = plan.change(change);
                            plan.push(
                                c,
                                Op::UpdateComponent {
                                    id: cid,
                                    members: written.members,
                                },
                            );
                            for e in written.expects {
                                plan.expect(c, e);
                            }
                        }
                        kept.extend(world_bones(pair));
                    }
                    RowKind::Same | RowKind::NotComparable => {}
                }
                Ok(())
            })();
            if let Err(note) = result {
                kept.extend(world_bones(pair));
                plan.skipped.push(crate::write::Skipped {
                    row: i,
                    subject,
                    note,
                });
            }
        }
        // bones a removed chain let go that no chain moves after the sync: back to the project's rest pose
        let mut reset = BTreeSet::new();
        for (bone, entry) in released {
            if kept.contains(&bone) || !reset.insert(bone.clone()) {
                continue;
            }
            let model = cx.project.slot(&bone).and_then(|s| {
                match (s.field("Position"), s.field("Rotation")) {
                    (
                        Some(Typed {
                            value: Val::Floats(p),
                            ..
                        }),
                        Some(Typed {
                            value: Val::Floats(r),
                            ..
                        }),
                    ) => Some((p.clone(), r.clone())),
                    _ => None,
                }
            });
            let Some((position, rotation)) = model.or(entry) else {
                continue;
            };
            let Some(sid) = ctx.ids.id(&slot_key(&bone)) else {
                continue;
            };
            let mut change = Change::new(ChangeKind::RestPose, &ctx.bone_name(&bone), &bone);
            change.score = cx.matching.score(&bone);
            let c = plan.change(change);
            plan.expect(
                c,
                Expect::SlotPose {
                    slot: sid.to_owned(),
                    position: position.clone(),
                    rotation: rotation.clone(),
                },
            );
            plan.push(
                c,
                Op::UpdateSlot {
                    id: sid.to_owned(),
                    position,
                    rotation,
                },
            );
        }
        plan.order();
        plan
    }
}

/// The add of a chain and, right after it, its enum values.
fn add_ops(
    plan: &mut Plan,
    c: usize,
    host: String,
    new_id: String,
    p: &Chain<'_>,
    written: Written,
) {
    plan.push(
        c,
        Op::AddComponent {
            slot: host,
            id: new_id.clone(),
            component_type: p.comp.key.ty.clone(),
            members: written.members,
        },
    );
    if !written.enums.is_empty() {
        plan.push(
            c,
            Op::UpdateComponent {
                id: new_id,
                members: written.enums,
            },
        );
    }
    for e in written.expects {
        plan.expect(c, e);
    }
}

mod values;
pub use values::{
    AppValue, FIELDS, FieldMut, InGame, InGameBone, InGameChain, ProjectOnly, in_game, same,
};

#[cfg(test)]
mod tests;
