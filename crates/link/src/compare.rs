//! The comparison of the read avatar with the project (doc/resonite_link.md, matching and modules): the module
//! trait, the rows every module gives, counts, and the value equality every module shares.
//!
//! Both sides are core's keyed form (`avipack_core::resonite::expected`): the project's side is the tree the
//! chosen variant's package would contain, the world's side the picked avatar as read ([`LiveAvatar`]). Each
//! module looks at both and gives rows; modules never call each other and each owns its own fields.

use avipack_core::resonite::expected::{Key, KeyedSlot, KeyedTree, Ty, Typed, Val};

use crate::live::{LiveAvatar, Target};
use crate::write::{IdAlloc, Pick, Plan};

mod in_game;
mod matching;
pub use in_game::{AppValue, FieldMut, InGame, same};
pub use matching::{Aligned, Counterpart, GUESS_THRESHOLD, How, Link, Matching, Score, align};

/// What a row says about one thing a module compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RowKind {
    Same,
    Differs,
    OnlyInProject,
    OnlyInWorld,
    /// Both sides have it, but it can't be compared (a material the read could not follow, a value ResoniteLink
    /// shows as `empty`).
    NotComparable,
}

impl RowKind {
    pub const ALL: [RowKind; 5] = [
        RowKind::Same,
        RowKind::Differs,
        RowKind::OnlyInProject,
        RowKind::OnlyInWorld,
        RowKind::NotComparable,
    ];
}

/// What a field is called in the UI: a Fluent key (`link-field-active`), for numbered fields (material slots)
/// the number shown (from 1), and for fields named after something (a Resonite member, a bone) that name
/// (`$name` in the string).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldName {
    pub key: &'static str,
    pub n: Option<usize>,
    pub name: Option<String>,
}

impl FieldName {
    pub const fn new(key: &'static str) -> Self {
        Self {
            key,
            n: None,
            name: None,
        }
    }

    /// A numbered field; `index` counts from 0, the UI shows it from 1.
    pub const fn nth(key: &'static str, index: usize) -> Self {
        Self {
            key,
            n: Some(index + 1),
            name: None,
        }
    }

    /// A field named after something (`link-field-member` with `Elasticity`).
    pub fn named(key: &'static str, name: &str) -> Self {
        Self {
            key,
            n: None,
            name: Some(name.to_owned()),
        }
    }
}

/// A note on a row or a change: a Fluent key and, when it names something (a bone, a collider), that name
/// (`$name` in the string).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub key: &'static str,
    pub name: Option<String>,
}

impl Note {
    pub const fn new(key: &'static str) -> Self {
        Self { key, name: None }
    }

    pub fn named(key: &'static str, name: &str) -> Self {
        Self {
            key,
            name: Some(name.to_owned()),
        }
    }
}

/// A value as a row shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown {
    /// Shown as is (a name, a number, a type).
    Text(String),
    Yes,
    No,
    /// An empty slot or reference.
    Empty,
    /// The side has no such field.
    Missing,
    /// The read could not follow it.
    Unknown,
}

/// One field that differs inside a row: its key on the project's side and both values.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldDiff {
    pub field: FieldName,
    pub key: Option<Key>,
    pub project: Shown,
    pub world: Shown,
}

/// One row of a module: a thing (a mesh, a chain, a toggle) and how it compares.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub kind: RowKind,
    /// The thing's name in the UI (the mesh's slot name).
    pub subject: String,
    /// The slot path the row is about (both sides match by it).
    pub slot: String,
    /// For [`RowKind::Differs`]: every field that differs.
    pub fields: Vec<FieldDiff>,
    /// Fields that are driven in the world (by a toggle, the avatar standard, …): not compared, listed so the
    /// user knows why.
    pub driven: Vec<FieldName>,
    /// For [`RowKind::NotComparable`]: why, as a Fluent key.
    pub note: Option<&'static str>,
    /// What else the row says (a collider the world lacks, a rest pose that differs, what a sync would do).
    pub notes: Vec<Note>,
    /// How well the world's thing matched the project's (task 135); `None` for a row of one side only.
    pub score: Option<Score>,
}

impl Row {
    pub fn new(kind: RowKind, subject: &str, slot: &str) -> Self {
        Self {
            kind,
            subject: subject.to_owned(),
            slot: slot.to_owned(),
            fields: Vec::new(),
            driven: Vec::new(),
            note: None,
            notes: Vec::new(),
            score: None,
        }
    }
}

/// Rows per kind.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub same: usize,
    pub differs: usize,
    pub only_in_project: usize,
    pub only_in_world: usize,
    pub not_comparable: usize,
}

impl Counts {
    pub fn of(rows: &[Row]) -> Counts {
        let mut c = Counts::default();
        for r in rows {
            *c.get_mut(r.kind) += 1;
        }
        c
    }

    pub fn get(&self, kind: RowKind) -> usize {
        match kind {
            RowKind::Same => self.same,
            RowKind::Differs => self.differs,
            RowKind::OnlyInProject => self.only_in_project,
            RowKind::OnlyInWorld => self.only_in_world,
            RowKind::NotComparable => self.not_comparable,
        }
    }

    fn get_mut(&mut self, kind: RowKind) -> &mut usize {
        match kind {
            RowKind::Same => &mut self.same,
            RowKind::Differs => &mut self.differs,
            RowKind::OnlyInProject => &mut self.only_in_project,
            RowKind::OnlyInWorld => &mut self.only_in_world,
            RowKind::NotComparable => &mut self.not_comparable,
        }
    }

    /// True when nothing differs (same and not comparable only).
    pub fn all_same(&self) -> bool {
        self.differs == 0 && self.only_in_project == 0 && self.only_in_world == 0
    }
}

/// What a module gets: both sides of one comparison.
pub struct Context<'a> {
    /// The project's side for the chosen variant (`resonite::expected::expected`).
    pub project: &'a KeyedTree,
    /// The picked avatar as read (one read shared by every module), its slots re-keyed into the project's paths
    /// where they matched ([`align`]).
    pub world: &'a LiveAvatar,
    /// How the world's slots matched the project's (task 135): the scores rows carry.
    pub matching: &'a Matching,
}

impl<'a> Context<'a> {
    pub fn of(project: &'a KeyedTree, aligned: &'a Aligned) -> Self {
        Context {
            project,
            world: &aligned.world,
            matching: &aligned.matching,
        }
    }

    /// The world's component that is the project's component `k` (a collider a chain names), by what the module that
    /// owns it matched ([`Module::counterparts`]); without an alignment, the one at the same key.
    pub fn counterpart(&self, k: &Key) -> Option<Key> {
        match self.matching.components() {
            Some(m) => m.get(k).map(|(w, _)| w.clone()),
            None => {
                let there = self
                    .world
                    .tree
                    .slot(&k.slot)?
                    .components
                    .iter()
                    .any(|c| Some(&c.key) == k.component.as_ref());
                there.then(|| k.clone())
            }
        }
    }
}

/// One area of the comparison (and, from task 126 on, of the sync). Modules never call each other; each owns its
/// fields (doc/resonite_link.md, rules: "each module secluded").
pub trait Module: Sync {
    /// Stable id (`meshes`, `dynamic_bones`): the UI section and the Fluent key prefix (`link-module-meshes`).
    fn id(&self) -> &'static str;

    /// Whether this module owns the field at `key` of `tree` (either side's tree). No field is owned by two
    /// modules (a test runs every module over the writer's trees and a read); a sync only writes owned keys.
    fn owns(&self, key: &Key, tree: &KeyedTree) -> bool;

    /// The module's rows.
    fn compare(&self, cx: &Context<'_>) -> Vec<Row>;

    /// Whether the module can sync (task 126 on); a module that only compares says no.
    fn syncs(&self) -> bool {
        false
    }

    /// Plans a sync of the picked rows (the rows [`Module::compare`] gives for the same context): the operations
    /// on the module's own fields only, what the confirm lists, what the check expects (doc/resonite_link.md,
    /// the write path). Nothing is sent here.
    fn plan(&self, _cx: &Context<'_>, _pick: &Pick, _ids: &mut IdAlloc) -> Plan {
        Plan::default()
    }

    /// What a targeted re-read of `row` (one of [`Module::compare`]'s rows for `cx`) reads when a page starts
    /// showing it (task 136): the world ids behind it, from the read's ids. Empty for a row only in the project,
    /// and by default.
    fn ids_for(&self, _cx: &Context<'_>, _row: usize) -> Vec<Target> {
        Vec::new()
    }

    /// What the module knows about a slot that survives a rename, for the matcher ([`align`]): names of things
    /// the slot holds (a chain's bones, a mesh's materials). Compared between both sides as a set.
    fn evidence(&self, _slot: &KeyedSlot, _tree: &KeyedTree) -> Vec<String> {
        Vec::new()
    }

    /// The slots a manual link of a project row with a world row pins (project path, path in the aligned read):
    /// by default the rows' slots. `rows` are this module's rows for `cx`.
    fn pins(
        &self,
        _cx: &Context<'_>,
        rows: &[Row],
        project_row: usize,
        world_row: usize,
    ) -> Vec<(String, String)> {
        vec![(rows[project_row].slot.clone(), rows[world_row].slot.clone())]
    }

    /// For a module whose things are single components and not slots (a collider on a bone is one of several things
    /// on that slot): which component of the world is which of the project's, once the slots are matched. `hand`:
    /// the user's links ([`Module::component_pin`]), which come first. [`Context::counterpart`] gives them to
    /// every module, so a chain's list finds a collider that sits elsewhere in the world.
    fn counterparts(
        &self,
        _project: &KeyedTree,
        _world: &LiveAvatar,
        _matching: &Matching,
        _hand: &[(Key, Key)],
    ) -> Vec<Counterpart> {
        Vec::new()
    }

    /// The two components a manual link of these rows pins, for a module that matches components; the link then
    /// pins no slot.
    fn component_pin(
        &self,
        _cx: &Context<'_>,
        _project_row: usize,
        _world_row: usize,
    ) -> Option<(Key, Key)> {
        None
    }

    /// How well a project row would match a world row, in percent (the order of "Match with…").
    fn candidate(
        &self,
        cx: &Context<'_>,
        rows: &[Row],
        project_row: usize,
        world_row: usize,
    ) -> u8 {
        cx.matching
            .candidate(&rows[project_row].slot, &rows[world_row].slot)
    }
}

/// Every module, in the order the page shows them.
pub fn modules() -> Vec<&'static dyn Module> {
    vec![
        &crate::modules::meshes::Meshes,
        &crate::modules::dynamic_bones::DynamicBones,
        &crate::modules::colliders::Colliders,
    ]
}

/// The module with this id.
pub fn module(id: &str) -> Option<&'static dyn Module> {
    modules().into_iter().find(|m| m.id() == id)
}

/// One module's result.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleResult {
    pub id: &'static str,
    pub rows: Vec<Row>,
    pub counts: Counts,
    /// How well the module's things matched, in percent ([`module_score`]).
    pub score: Option<u8>,
}

/// How well a module's things matched (task 135): the mean of the matched rows' scores, where the things that
/// could have been one pair but were not (the fewer of "only in the project" and "only in the game") count 0.
/// `None` when there was nothing to match.
pub fn module_score(rows: &[Row]) -> Option<u8> {
    let matched: Vec<u32> = rows
        .iter()
        .filter_map(|r| r.score.map(|s| u32::from(s.percent)))
        .collect();
    let c = Counts::of(rows);
    let unmatched = c.only_in_project.min(c.only_in_world) as u32;
    let n = matched.len() as u32 + unmatched;
    (n > 0).then(|| (matched.iter().sum::<u32>() as f64 / n as f64).round() as u8)
}

/// The whole comparison: each module's rows, in the order given.
pub fn compare(cx: &Context<'_>, modules: &[&dyn Module]) -> Vec<ModuleResult> {
    modules
        .iter()
        .map(|m| {
            let rows = m.compare(cx);
            ModuleResult {
                id: m.id(),
                counts: Counts::of(&rows),
                score: module_score(&rows),
                rows,
            }
        })
        .collect()
}

/// [`compare`] with every module, after matching the read to the project ([`align`]) without manual links.
pub fn compare_all(project: &KeyedTree, world: &LiveAvatar) -> Vec<ModuleResult> {
    let aligned = align(project, world, &[], &modules());
    compare(&Context::of(project, &aligned), &modules())
}

/// The links a manual match of `project_row` with `world_row` of `module` makes (task 135): the slots the module
/// pins, the world's by their path as read.
pub fn links_for(
    module: &dyn Module,
    cx: &Context<'_>,
    project_row: usize,
    world_row: usize,
) -> Vec<Link> {
    let rows = module.compare(cx);
    if project_row >= rows.len() || world_row >= rows.len() {
        return Vec::new();
    }
    if let Some((p, w)) = module.component_pin(cx, project_row, world_row) {
        return p
            .component
            .zip(w.component)
            .map(|components| Link {
                project: p.slot,
                world: cx.matching.read_path(&w.slot),
                components: Some(components),
            })
            .into_iter()
            .collect();
    }
    module
        .pins(cx, &rows, project_row, world_row)
        .into_iter()
        .map(|(project, w)| Link {
            project,
            world: cx.matching.read_path(&w),
            components: None,
        })
        .collect()
}

/// The world's things a project row could be matched with by hand (task 135): every row of the module with a
/// world side (the row itself when it is matched), with how well each would match, best first.
pub fn candidates(
    module: &dyn Module,
    rows: &[Row],
    cx: &Context<'_>,
    project_row: usize,
) -> Vec<(usize, u8)> {
    if project_row >= rows.len() {
        return Vec::new();
    }
    let mut out: Vec<(usize, u8)> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.kind != RowKind::OnlyInProject)
        .map(|(i, _)| (i, module.candidate(cx, rows, project_row, i)))
        .collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    out
}

/// Float tolerance (relative above 1): Resonite sends floats as JSON numbers (f32 printed), the project has them
/// widened to f64.
pub const EPSILON: f64 = 1e-4;

/// Whether two values are the same for the comparison. References compare by their target's key (both sides
/// key by slot path, so a package avipack built lines up). Types must match where both are known (a `float4` is
/// not a `floatQ`); `empty` and curves are never the same (callers show them as not comparable). A rotation
/// (`floatQ`, also in an array) is the same as its negation, which turns the same way (task 134: a half turn, as
/// of a leg bone pointing down, has `w` near 0, and its sign is float noise).
pub fn same_value(a: &Typed, b: &Typed) -> bool {
    if let (Some(ta), Some(tb)) = (&a.ty, &b.ty)
        && (!ta.comparable() || !tb.comparable() || ta != tb)
    {
        return false;
    }
    let rotation = [&a.ty, &b.ty].into_iter().flatten().any(is_rotation);
    same_val(&a.value, &b.value, rotation)
}

/// `floatQ`, `floatQ?`, `floatQ[]`.
fn is_rotation(ty: &Ty) -> bool {
    match ty {
        Ty::FloatQ => true,
        Ty::Nullable(t) | Ty::Array(t) => is_rotation(t),
        _ => false,
    }
}

fn same_val(a: &Val, b: &Val, rotation: bool) -> bool {
    // relative past 1, so a float's largest value (an empty bounding box) printed by Resonite still matches
    let close = |p: &f64, q: &f64| (p - q).abs() <= EPSILON * p.abs().max(q.abs()).max(1.0);
    match (a, b) {
        (Val::Float(x), Val::Float(y)) => close(x, y),
        (Val::Floats(x), Val::Floats(y)) => {
            x.len() == y.len()
                && (x.iter().zip(y).all(|(p, q)| close(p, q))
                    || rotation && x.iter().zip(y).all(|(p, q)| close(p, &-q)))
        }
        (Val::Color(x, px), Val::Color(y, py)) => {
            px == py && x.iter().zip(y).all(|(p, q)| close(p, q))
        }
        // named parts in any order (ResoniteLink's JSON objects have none)
        (Val::Struct(x), Val::Struct(y)) => {
            x.len() == y.len()
                && x.iter().all(|(kx, vx)| {
                    y.iter()
                        .any(|(ky, vy)| kx == ky && same_val(vx, vy, rotation))
                })
        }
        _ => a == b,
    }
}

/// A value as a row shows it.
pub fn show(t: Option<&Typed>) -> Shown {
    match t.map(|t| &t.value) {
        None => Shown::Missing,
        Some(Val::Null) => Shown::Empty,
        Some(Val::Bool(true)) => Shown::Yes,
        Some(Val::Bool(false)) => Shown::No,
        Some(Val::Int(i)) => Shown::Text(i.to_string()),
        Some(Val::Float(f)) => Shown::Text(format!("{f:.4}")),
        Some(Val::Count(n)) => Shown::Text(n.to_string()),
        Some(Val::Text(s)) => Shown::Text(s.clone()),
        Some(Val::Ref(k)) => Shown::Text(k.to_string()),
        Some(Val::Dangling(_)) => Shown::Unknown,
        Some(v) => Shown::Text(format!("{v:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use avipack_core::resonite::expected::Ty;

    fn t(ty: Ty, value: Val) -> Typed {
        Typed {
            ty: Some(ty),
            value,
        }
    }

    #[test]
    fn floats_compare_within_epsilon_and_types_must_match() {
        let a = t(Ty::Float3, Val::Floats(vec![0.0, 1.0, 2.0]));
        let b = t(Ty::Float3, Val::Floats(vec![0.0, 1.00001, 2.0]));
        assert!(same_value(&a, &b));
        let c = t(Ty::Float3, Val::Floats(vec![0.0, 1.1, 2.0]));
        assert!(!same_value(&a, &c));
        let big = |x: f64| t(Ty::Float, Val::Float(x));
        assert!(same_value(
            &big(3.4028234663852886e38),
            &big(3.402823466385289e38)
        ));
        let bounds = |parts: [(&str, f64); 2]| {
            t(
                Ty::BoundingBox,
                Val::Struct(
                    parts
                        .iter()
                        .map(|(k, x)| (k.to_string(), Val::Float(*x)))
                        .collect(),
                ),
            )
        };
        assert!(same_value(
            &bounds([("Min", 0.0), ("Max", 1.0)]),
            &bounds([("Max", 1.0), ("Min", 0.0)])
        ));
        let q = t(Ty::FloatQ, Val::Floats(vec![0.0, 0.0, 0.0, 1.0]));
        let f4 = t(Ty::Float4, Val::Floats(vec![0.0, 0.0, 0.0, 1.0]));
        assert!(!same_value(&q, &f4));
        // a rotation and its negation turn the same way; four floats that are no rotation don't
        let half = |x: f64| t(Ty::FloatQ, Val::Floats(vec![x, 0.0, 1e-8, 0.0]));
        assert!(same_value(&half(1.0), &half(-1.0)));
        let neg4 = t(Ty::Float4, Val::Floats(vec![-0.0, -0.0, -0.0, -1.0]));
        assert!(!same_value(&f4, &neg4));
        let e = t(Ty::Empty, Val::Null);
        assert!(!same_value(&e, &e));
        // an untyped side compares by value
        let u = Typed {
            ty: None,
            value: Val::Bool(true),
        };
        assert!(same_value(&u, &t(Ty::Bool, Val::Bool(true))));
    }

    #[test]
    fn counts_say_all_same_without_differences() {
        let row = |kind| Row::new(kind, "", "");
        let c = Counts::of(&[row(RowKind::Same), row(RowKind::NotComparable)]);
        assert!(c.all_same());
        let c = Counts::of(&[row(RowKind::Same), row(RowKind::OnlyInWorld)]);
        assert!(!c.all_same());
        assert_eq!(c.get(RowKind::OnlyInWorld), 1);
    }

    #[test]
    fn values_show_as_the_row_shows_them() {
        assert_eq!(show(None), Shown::Missing);
        assert_eq!(show(Some(&t(Ty::Bool, Val::Bool(false)))), Shown::No);
        assert_eq!(show(Some(&t(Ty::Reference, Val::Null))), Shown::Empty);
        assert_eq!(
            show(Some(&t(Ty::Reference, Val::Dangling("Reso_1".into())))),
            Shown::Unknown
        );
    }
}
