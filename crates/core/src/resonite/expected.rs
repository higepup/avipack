//! The project's side of the live comparison (doc/resonite_link.md, the project's side): the slot tree a package
//! would contain ([`super::package_tree`]) as a flat, keyed form, every value with its Resonite type.
//!
//! Keys follow doc/resonite_link.md "matching": the slot path below the avatar root (names joined by `/`, a
//! repeated sibling name numbered `Name[1]`, `Name[2]`, …), the component's type and its index among that type on
//! the slot, the member's path inside the component (`Solver.spine.Initiated`, list elements `Materials[1]`,
//! dictionary entries `Bones[Hips]`, sync list elements `Bones[0].RadiusModifier`). References are kept as the
//! key of what they point at, never as the package's IDs, so they compare with a live avatar's.

use std::collections::BTreeMap;
use std::fmt;

use super::bson::{Doc, Value};
use super::glb;
use super::record::{SlotId, Tree};
use super::{Sources, package_tree};
use crate::config::AvatarConfig;

/// A component on a slot: its full type (`[FrooxEngine]FrooxEngine.SkinnedMeshRenderer`) and its index among the
/// components of that type on the slot.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ComponentKey {
    pub ty: String,
    pub index: usize,
}

impl ComponentKey {
    /// The type without its assembly and namespace (`SkinnedMeshRenderer`, `ValueField<bool>`).
    pub fn short_type(&self) -> &str {
        short_type(&self.ty)
    }
}

/// Where a value lives: a slot, a component on it, a member of either. A slot's own fields (`Name`, `Active`,
/// `Position`, `Rotation`, `Scale`, `Tag`, `OrderOffset`) have no component. An empty `member` is the slot or the
/// component itself (what a reference to it holds).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key {
    /// The slot path below the avatar root; empty for the root.
    pub slot: String,
    pub component: Option<ComponentKey>,
    pub member: String,
}

impl fmt::Display for Key {
    /// `Model/Body#SkinnedMeshRenderer[0].Materials[1]`, for messages and tests.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.slot)?;
        if let Some(c) = &self.component {
            write!(f, "#{}[{}]", c.short_type(), c.index)?;
        }
        if !self.member.is_empty() {
            write!(f, ".{}", self.member)?;
        }
        Ok(())
    }
}

/// A Resonite value type: what ResoniteLink's `$type` names (doc/resonite_link.md, the project's side).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Ty {
    Bool,
    Int,
    Long,
    Float,
    Float2,
    Float3,
    Float4,
    FloatQ,
    ColorX,
    Int2,
    Int3,
    Int4,
    String,
    Uri,
    /// An enum and its type (`enumType`: `BlendMode`, `TextureWrapMode`).
    Enum(String),
    /// A reference (to a slot, component or member); a delegate too, as ResoniteLink shows it.
    Reference,
    /// A list member; its value is the element count, the elements are their own entries.
    List,
    /// A dictionary member keyed by an enum (`BipedRig.Bones`); its value is the entry count, the entries are
    /// their own entries.
    Dictionary,
    /// `BoundingBox` (`Min` / `Max`).
    BoundingBox,
    /// `T?`: a nullable value.
    Nullable(Box<Ty>),
    /// `T[]`: an array value (`float3[]`).
    Array(Box<Ty>),
    /// A member ResoniteLink shows without a value (an output Resonite computes: `VisemeAnalyzer.aa`); not
    /// comparable.
    Empty,
    /// An animation curve (`VRIK`'s `StretchCurve`); ResoniteLink does not show it, so not comparable.
    Curve,
}

impl Ty {
    /// The `$type` ResoniteLink writes for a value of this type (an enum's `enumType` is [`Ty::enum_type`]).
    pub fn name(&self) -> String {
        match self {
            Ty::Bool => "bool".into(),
            Ty::Int => "int".into(),
            Ty::Long => "long".into(),
            Ty::Float => "float".into(),
            Ty::Float2 => "float2".into(),
            Ty::Float3 => "float3".into(),
            Ty::Float4 => "float4".into(),
            Ty::FloatQ => "floatQ".into(),
            Ty::ColorX => "colorX".into(),
            Ty::Int2 => "int2".into(),
            Ty::Int3 => "int3".into(),
            Ty::Int4 => "int4".into(),
            Ty::String => "string".into(),
            Ty::Uri => "Uri".into(),
            Ty::Enum(_) => "enum".into(),
            Ty::Reference => "reference".into(),
            Ty::List => "list".into(),
            Ty::Dictionary => "dictionary<enum>".into(),
            Ty::BoundingBox => "BoundingBox".into(),
            Ty::Nullable(t) => format!("{}?", t.name()),
            Ty::Array(t) => format!("{}[]", t.name()),
            Ty::Empty => "empty".into(),
            Ty::Curve => "curve".into(),
        }
    }

    /// The enum's type name, also of a nullable enum.
    pub fn enum_type(&self) -> Option<&str> {
        match self {
            Ty::Enum(t) => Some(t),
            Ty::Nullable(t) => t.enum_type(),
            _ => None,
        }
    }

    /// False for what ResoniteLink can't show ([`Ty::Empty`], [`Ty::Curve`]): such an entry is not compared.
    pub fn comparable(&self) -> bool {
        !matches!(self, Ty::Empty | Ty::Curve)
    }

    /// A type as the table below writes it: `float3`, `int?`, `enum BlendMode`, `enum? ColorProfile`,
    /// `floatQ[]`, `empty`, `curve`.
    fn parse(spec: &str) -> Option<Ty> {
        if let Some(e) = spec.strip_prefix("enum? ") {
            return Some(Ty::Nullable(Box::new(Ty::Enum(e.to_owned()))));
        }
        if let Some(e) = spec.strip_prefix("enum ") {
            return Some(Ty::Enum(e.to_owned()));
        }
        if let Some(b) = spec.strip_suffix('?') {
            return Some(Ty::Nullable(Box::new(Ty::parse(b)?)));
        }
        if let Some(b) = spec.strip_suffix("[]") {
            return Some(Ty::Array(Box::new(Ty::parse(b)?)));
        }
        Some(match spec {
            "bool" => Ty::Bool,
            "int" => Ty::Int,
            "long" => Ty::Long,
            "float" => Ty::Float,
            "float2" => Ty::Float2,
            "float3" => Ty::Float3,
            "float4" => Ty::Float4,
            "floatQ" => Ty::FloatQ,
            "colorX" => Ty::ColorX,
            "string" => Ty::String,
            "Uri" => Ty::Uri,
            "reference" => Ty::Reference,
            "empty" => Ty::Empty,
            "curve" => Ty::Curve,
            _ => return None,
        })
    }
}

/// A value, with references turned into the key of their target.
#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    /// `float2` / `float3` / `float4` / `floatQ` (`x, y, z, w`).
    Floats(Vec<f64>),
    Ints(Vec<i64>),
    /// `colorX`: `r, g, b, a` and the profile (`sRGB`, `Linear`).
    Color([f64; 4], String),
    /// A string, URL or enum value.
    Text(String),
    /// A reference to something in the same tree.
    Ref(Key),
    /// A reference whose target is not in the tree (the writer never makes one; kept as the raw ID).
    Dangling(String),
    /// The number of elements of a list or entries of a dictionary.
    Count(usize),
    /// A value made of named parts (`BoundingBox`, a delegate).
    Struct(Vec<(String, Val)>),
}

/// A value and its type. `ty` is `None` only when neither the value's shape nor the known members decide it
/// (a test keeps the writer's own trees free of these).
#[derive(Debug, Clone, PartialEq)]
pub struct Typed {
    pub ty: Option<Ty>,
    pub value: Val,
}

/// A component and its members by path, in the order written.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyedComponent {
    pub key: ComponentKey,
    pub members: Vec<(String, Typed)>,
}

impl KeyedComponent {
    pub fn member(&self, path: &str) -> Option<&Typed> {
        self.members.iter().find(|(p, _)| p == path).map(|(_, t)| t)
    }
}

/// A slot: its path, own fields and components.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyedSlot {
    /// The path below the avatar root; empty for the root.
    pub path: String,
    pub name: String,
    /// The parent's path; `None` for the root.
    pub parent: Option<String>,
    /// `Name`, `Active`, `Position`, `Rotation`, `Scale`, `Tag`, `OrderOffset`.
    pub fields: Vec<(String, Typed)>,
    pub components: Vec<KeyedComponent>,
}

impl KeyedSlot {
    pub fn field(&self, name: &str) -> Option<&Typed> {
        self.fields.iter().find(|(n, _)| n == name).map(|(_, t)| t)
    }

    /// `Active` as a bool (true when missing).
    pub fn active(&self) -> bool {
        !matches!(
            self.field("Active"),
            Some(Typed {
                value: Val::Bool(false),
                ..
            })
        )
    }

    /// The components whose short type is `short` (`SkinnedMeshRenderer`), in order.
    pub fn components_of<'a>(
        &'a self,
        short: &'a str,
    ) -> impl Iterator<Item = &'a KeyedComponent> + 'a {
        self.components
            .iter()
            .filter(move |c| c.key.short_type() == short)
    }
}

/// A slot tree in keyed form: every slot, parent before child, the root first.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyedTree {
    /// The root slot's name (the avatar's; not part of any path).
    pub root_name: String,
    pub slots: Vec<KeyedSlot>,
    /// The project's dynamic bone collider spheres by the collider they belong to, in the order written. Empty for a
    /// tree that is not the writer's (a live avatar: its spheres carry no such name).
    pub colliders: Vec<KeyedSphere>,
}

/// One sphere of a project's collider: which one, and where it is in the tree.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyedSphere {
    /// The collider's name in the config.
    pub collider: String,
    /// Which of the collider's spheres, of how many.
    pub sphere: usize,
    pub of: usize,
    /// The path of the collider's bone.
    pub bone: String,
    /// The `DynamicBoneSphereCollider`: on the bone itself, or on a slot of its own below it.
    pub key: Key,
}

impl KeyedTree {
    pub fn slot(&self, path: &str) -> Option<&KeyedSlot> {
        self.slots.iter().find(|s| s.path == path)
    }

    /// The direct children of the slot at `path`, in order.
    pub fn children<'a>(&'a self, path: &'a str) -> impl Iterator<Item = &'a KeyedSlot> + 'a {
        self.slots
            .iter()
            .filter(move |s| s.parent.as_deref() == Some(path))
    }

    /// Every value with its key: each slot's fields, then each component's members.
    pub fn entries(&self) -> Vec<(Key, &Typed)> {
        let mut out = Vec::new();
        for s in &self.slots {
            for (n, t) in &s.fields {
                out.push((
                    Key {
                        slot: s.path.clone(),
                        component: None,
                        member: n.clone(),
                    },
                    t,
                ));
            }
            for c in &s.components {
                for (m, t) in &c.members {
                    out.push((
                        Key {
                            slot: s.path.clone(),
                            component: Some(c.key.clone()),
                            member: m.clone(),
                        },
                        t,
                    ));
                }
            }
        }
        out
    }

    /// The value at `key`.
    pub fn get(&self, key: &Key) -> Option<&Typed> {
        let s = self.slot(&key.slot)?;
        match &key.component {
            None => s.field(&key.member),
            Some(ck) => s
                .components
                .iter()
                .find(|c| c.key == *ck)?
                .member(&key.member),
        }
    }
}

/// The keyed tree of the package `variant` would get (its name; `None` for the base avatar), nothing written.
/// None when Resonite is not a target or the variant is not built for Resonite.
pub fn expected(
    model: &glb::Model,
    config: &AvatarConfig,
    variant: Option<&str>,
    sources: Sources<'_>,
) -> Option<KeyedTree> {
    package_tree(model, config, variant, sources).map(|b| {
        let (mut tree, ids) = keyed_with_ids(&b.builder.tree);
        tree.colliders = b
            .colliders
            .iter()
            .filter_map(|c| {
                Some(KeyedSphere {
                    collider: c.collider.clone(),
                    sphere: c.sphere,
                    of: c.of,
                    bone: ids.get(&b.builder.tree.fields(c.bone).id)?.slot.clone(),
                    key: ids.get(&c.component)?.clone(),
                })
            })
            .collect();
        tree
    })
}

/// `[FrooxEngine]FrooxEngine.ValueField<bool>` -> `ValueField<bool>`.
pub fn short_type(full: &str) -> &str {
    let base = full.split('<').next().unwrap_or(full);
    let start = base.rfind(['.', ']']).map_or(0, |i| i + 1);
    &full[start..]
}

/// A slot name as a path part: `\`, `/` and `[` escaped with `\`.
fn path_part(name: &str) -> String {
    let mut s = String::with_capacity(name.len());
    for c in name.chars() {
        if matches!(c, '\\' | '/' | '[') {
            s.push('\\');
        }
        s.push(c);
    }
    s
}

/// The paths of `children` (in order) below `parent`: a repeated name gets `[n]`, the first keeps it plain.
pub fn child_paths<'a>(parent: &str, names: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    names
        .into_iter()
        .map(|n| {
            let count = seen.entry(n).or_insert(0);
            let part = if *count == 0 {
                path_part(n)
            } else {
                format!("{}[{count}]", path_part(n))
            };
            *count += 1;
            if parent.is_empty() {
                part
            } else {
                format!("{parent}/{part}")
            }
        })
        .collect()
}

/// The tree in keyed form.
pub fn keyed(tree: &Tree) -> KeyedTree {
    keyed_with_ids(tree).0
}

/// The tree in keyed form, and what each of its IDs is.
fn keyed_with_ids(tree: &Tree) -> (KeyedTree, BTreeMap<String, Key>) {
    // slot paths, parent first
    let mut order: Vec<(SlotId, String, Option<String>)> = vec![(tree.root(), String::new(), None)];
    let mut i = 0;
    while i < order.len() {
        let (slot, path) = (order[i].0, order[i].1.clone());
        let children = tree.children(slot);
        let paths = child_paths(&path, children.iter().map(|c| tree.name(*c)));
        for (c, p) in children.into_iter().zip(paths) {
            order.push((c, p, Some(path.clone())));
        }
        i += 1;
    }
    // every ID -> the key of what holds it, for references
    let mut ids: BTreeMap<String, Key> = BTreeMap::new();
    let mut component_keys: Vec<Vec<ComponentKey>> = Vec::with_capacity(order.len());
    for (slot, path, _) in &order {
        let f = tree.fields(*slot);
        let at = |member: &str| Key {
            slot: path.clone(),
            component: None,
            member: member.to_owned(),
        };
        ids.insert(f.id.clone(), at(""));
        for (id, n) in [
            (&f.name, "Name"),
            (&f.active, "Active"),
            (&f.position, "Position"),
            (&f.rotation, "Rotation"),
            (&f.scale, "Scale"),
            (&f.tag, "Tag"),
            (&f.order_offset, "OrderOffset"),
        ] {
            ids.insert(id.clone(), at(n));
        }
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        let mut keys = Vec::new();
        for (ty, data) in tree.components(*slot) {
            let n = counts.entry(ty).or_insert(0);
            let ck = ComponentKey {
                ty: ty.to_owned(),
                index: *n,
            };
            *n += 1;
            let key = |member: String| Key {
                slot: path.clone(),
                component: Some(ck.clone()),
                member,
            };
            if let Some(Value::String(id)) = data.get("ID") {
                ids.insert(id.clone(), key(String::new()));
            }
            walk_ids(data, "", &mut |id, member| {
                ids.entry(id.to_owned()).or_insert_with(|| key(member));
            });
            keys.push(ck);
        }
        component_keys.push(keys);
    }
    let slots = order
        .iter()
        .zip(component_keys)
        .map(|((slot, path, parent), keys)| {
            let (position, rotation, scale) = tree.transform(*slot);
            let f64s = |v: &[f32]| v.iter().map(|x| f64::from(*x)).collect::<Vec<_>>();
            let t = |ty: Ty, value: Val| Typed {
                ty: Some(ty),
                value,
            };
            let fields = vec![
                (
                    "Name".to_owned(),
                    t(Ty::String, Val::Text(tree.name(*slot).to_owned())),
                ),
                (
                    "Active".to_owned(),
                    t(Ty::Bool, Val::Bool(tree.active(*slot))),
                ),
                (
                    "Position".to_owned(),
                    t(Ty::Float3, Val::Floats(f64s(&position))),
                ),
                (
                    "Rotation".to_owned(),
                    t(Ty::FloatQ, Val::Floats(f64s(&rotation))),
                ),
                ("Scale".to_owned(), t(Ty::Float3, Val::Floats(f64s(&scale)))),
                ("Tag".to_owned(), t(Ty::String, Val::Null)),
                ("OrderOffset".to_owned(), t(Ty::Long, Val::Int(0))),
            ];
            let components = tree
                .components(*slot)
                .zip(keys)
                .map(|((_, data), key)| {
                    let mut members = Vec::new();
                    let short = short_type(&key.ty).to_owned();
                    for (name, v) in &data.0 {
                        if is_id_key(name) {
                            continue;
                        }
                        member(&short, name, v, &ids, &mut members);
                    }
                    KeyedComponent { key, members }
                })
                .collect();
            KeyedSlot {
                path: path.clone(),
                name: tree.name(*slot).to_owned(),
                parent: parent.clone(),
                fields,
                components,
            }
        })
        .collect();
    let keyed = KeyedTree {
        root_name: tree.name(tree.root()).to_owned(),
        slots,
        colliders: Vec::new(),
    };
    (keyed, ids)
}

fn is_id_key(k: &str) -> bool {
    k == "ID" || k == "persistent-ID" || k.ends_with("-ID")
}

/// Calls `f(id, member path)` for every ID inside a component's data (members, elements, sync objects,
/// non-persistent members), with the paths [`member`] gives them.
fn walk_ids(doc: &Doc, path: &str, f: &mut dyn FnMut(&str, String)) {
    let join = |name: &str| {
        if path.is_empty() {
            name.to_owned()
        } else {
            format!("{path}.{name}")
        }
    };
    for (k, v) in &doc.0 {
        if k == "ID" || k == "persistent-ID" {
            continue;
        }
        if let Some(name) = k.strip_suffix("-ID") {
            if let Value::String(id) = v {
                f(id, join(name));
            }
            continue;
        }
        if let Value::Document(d) = v {
            member_ids(d, &join(k), f);
        }
    }
}

fn member_ids(d: &Doc, path: &str, f: &mut dyn FnMut(&str, String)) {
    if let Some(Value::String(id)) = d.get("ID") {
        f(id, path.to_owned());
    }
    match d.get("Data") {
        Some(Value::Array(items)) => {
            for (i, item) in items.iter().enumerate() {
                if let Value::Document(e) = item
                    && e.get("ID").is_some()
                {
                    member_ids(e, &format!("{path}[{i}]"), f);
                }
            }
        }
        Some(Value::Document(entries)) if is_dictionary(entries) => {
            for (k, e) in &entries.0 {
                if let Value::Document(e) = e {
                    member_ids(e, &format!("{path}[{k}]"), f);
                }
            }
        }
        Some(_) => {}
        // a sync object: its members
        None => walk_ids(d, path, f),
    }
}

/// A `Data` document whose every entry is a member (`{"ID", …}`): a dictionary, not a value like a
/// `BoundingBox`.
fn is_dictionary(d: &Doc) -> bool {
    !d.0.is_empty()
        && d.0
            .iter()
            .all(|(_, v)| matches!(v, Value::Document(e) if e.get("ID").is_some()))
}

fn is_list(items: &[Value]) -> bool {
    items.is_empty()
        || items
            .iter()
            .all(|v| matches!(v, Value::Document(e) if e.get("ID").is_some()))
}

/// Adds the member `path` (a `{"ID", "Data"}`, a sync object, a list or a dictionary) of a `component` (short
/// type) to `out`.
fn member(
    component: &str,
    path: &str,
    v: &Value,
    ids: &BTreeMap<String, Key>,
    out: &mut Vec<(String, Typed)>,
) {
    let Value::Document(d) = v else {
        // not a member shape; kept as a value
        out.push((path.to_owned(), typed(component, path, v, ids)));
        return;
    };
    match d.get("Data") {
        Some(Value::Array(items)) if is_list(items) => {
            out.push((
                path.to_owned(),
                Typed {
                    ty: Some(Ty::List),
                    value: Val::Count(items.len()),
                },
            ));
            for (i, item) in items.iter().enumerate() {
                member(component, &format!("{path}[{i}]"), item, ids, out);
            }
        }
        Some(Value::Document(entries)) if is_dictionary(entries) => {
            out.push((
                path.to_owned(),
                Typed {
                    ty: Some(Ty::Dictionary),
                    value: Val::Count(entries.0.len()),
                },
            ));
            for (k, e) in &entries.0 {
                member(component, &format!("{path}[{k}]"), e, ids, out);
            }
        }
        Some(data) => out.push((path.to_owned(), typed(component, path, data, ids))),
        None => {
            // a sync object
            for (k, e) in &d.0 {
                if is_id_key(k) {
                    continue;
                }
                member(component, &format!("{path}.{k}"), e, ids, out);
            }
        }
    }
}

/// The member name a path ends with: `Solver.spine.Rotation` -> `Rotation`, `Materials[1]` -> `Materials`.
fn last_name(path: &str) -> &str {
    let tail = path.rsplit('.').next().unwrap_or(path);
    tail.split('[').next().unwrap_or(tail)
}

fn typed(component: &str, path: &str, v: &Value, ids: &BTreeMap<String, Key>) -> Typed {
    let value = val(v, ids);
    let ty = known(component, path, &value).or_else(|| by_shape(component, &value));
    Typed { ty, value }
}

fn val(v: &Value, ids: &BTreeMap<String, Key>) -> Val {
    match v {
        Value::Null => Val::Null,
        Value::Bool(b) => Val::Bool(*b),
        Value::Int32(i) => Val::Int(i64::from(*i)),
        Value::Int64(i) => Val::Int(*i),
        Value::Double(f) => Val::Float(*f),
        Value::String(s) => match ids.get(s) {
            Some(k) => Val::Ref(k.clone()),
            None if is_builder_id(s) => Val::Dangling(s.clone()),
            None => Val::Text(s.clone()),
        },
        Value::Array(items) => {
            if let [r, g, b, a, Value::String(p)] = items.as_slice()
                && let (Value::Double(r), Value::Double(g), Value::Double(b), Value::Double(a)) =
                    (r, g, b, a)
            {
                return Val::Color([*r, *g, *b, *a], p.clone());
            }
            if items.iter().all(|x| matches!(x, Value::Double(_))) {
                return Val::Floats(
                    items
                        .iter()
                        .map(|x| match x {
                            Value::Double(f) => *f,
                            _ => 0.0,
                        })
                        .collect(),
                );
            }
            if items
                .iter()
                .all(|x| matches!(x, Value::Int32(_) | Value::Int64(_)))
            {
                return Val::Ints(
                    items
                        .iter()
                        .map(|x| match x {
                            Value::Int32(i) => i64::from(*i),
                            Value::Int64(i) => *i,
                            _ => 0,
                        })
                        .collect(),
                );
            }
            Val::Struct(
                items
                    .iter()
                    .enumerate()
                    .map(|(i, x)| (i.to_string(), val(x, ids)))
                    .collect(),
            )
        }
        Value::Document(d) => {
            Val::Struct(d.0.iter().map(|(k, x)| (k.clone(), val(x, ids))).collect())
        }
    }
}

/// `%08x-0000-0000-0000-000000000000`: an ID the tree's writer made.
fn is_builder_id(s: &str) -> bool {
    s.len() == 36 && s.ends_with("-0000-0000-0000-000000000000")
}

/// The generic argument of a type (`ValueField<float4>` -> `float4`), when it has one.
fn generic_argument(short: &str) -> Option<&str> {
    short.split_once('<')?.1.strip_suffix('>')
}

/// The type from the value's shape alone (and the component's generic argument for a four-float value), when
/// that decides it.
fn by_shape(component: &str, v: &Val) -> Option<Ty> {
    Some(match v {
        Val::Bool(_) => Ty::Bool,
        Val::Int(_) => Ty::Int,
        Val::Float(_) => Ty::Float,
        Val::Floats(f) => match f.len() {
            2 => Ty::Float2,
            3 => Ty::Float3,
            4 if generic_argument(component) == Some("float4") => Ty::Float4,
            4 => Ty::FloatQ,
            _ => return None,
        },
        Val::Ints(i) => match i.len() {
            2 => Ty::Int2,
            3 => Ty::Int3,
            4 => Ty::Int4,
            _ => return None,
        },
        Val::Color(..) => Ty::ColorX,
        Val::Ref(_) | Val::Dangling(_) => Ty::Reference,
        // a null the table does not name is a reference with no target
        Val::Null => Ty::Reference,
        Val::Text(s) if is_url(s) => Ty::Uri,
        Val::Text(_) if generic_argument(component) == Some("string") => Ty::String,
        Val::Struct(parts) => match parts.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>()[..] {
            ["Min", "Max"] => Ty::BoundingBox,
            // a delegate
            ["Target"] => Ty::Reference,
            _ => return None,
        },
        Val::Text(_) | Val::Count(_) => return None,
    })
}

fn is_url(s: &str) -> bool {
    [
        "@packdb:", "packdb:", "resdb:", "local:", "http://", "https://",
    ]
    .iter()
    .any(|p| s.starts_with(p))
}

/// The type [`TYPES`] gives the member, when it names it and the value fits that type.
fn known(component: &str, path: &str, v: &Val) -> Option<Ty> {
    let generic: String = {
        // `Eyes[1].Side` -> `Eyes[].Side`
        let mut out = String::with_capacity(path.len());
        let mut skip = false;
        for c in path.chars() {
            match c {
                '[' => {
                    skip = true;
                    out.push('[');
                }
                ']' => {
                    skip = false;
                    out.push(']');
                }
                _ if skip => {}
                _ => out.push(c),
            }
        }
        out
    };
    let name = last_name(path);
    let find = |c: &str, m: &str| TYPES.iter().find(|(tc, tm, _)| *tc == c && *tm == m);
    let row = find(component, &generic)
        .or_else(|| find(component, name))
        .or_else(|| find("*", &generic))
        .or_else(|| find("*", name))?;
    let ty = Ty::parse(row.2)?;
    fits(&ty, v).then_some(ty)
}

/// Whether `v` can be a value of `ty` (a null fits any type: no value, no target).
fn fits(ty: &Ty, v: &Val) -> bool {
    match (ty, v) {
        (_, Val::Null) | (Ty::Empty, _) => true,
        (Ty::Nullable(t), v) => fits(t, v),
        (Ty::Enum(_) | Ty::String, Val::Text(_)) => true,
        (Ty::Float4 | Ty::FloatQ, Val::Floats(f)) => f.len() == 4,
        (Ty::Float3, Val::Floats(f)) => f.len() == 3,
        (Ty::Float, Val::Float(_)) | (Ty::Bool, Val::Bool(_)) | (Ty::Int, Val::Int(_)) => true,
        (Ty::Reference, Val::Ref(_) | Val::Dangling(_) | Val::Struct(_)) => true,
        (Ty::Array(_) | Ty::Curve, Val::Struct(_)) => true,
        _ => false,
    }
}

/// The writer's members whose type the value's shape leaves open or gets wrong: a string that is an enum (with
/// its enum type), a `float?`, an `empty` output, a curve. `(component, member, type)`: the component's short type
/// or `*` for any; the member's path with list indices left out (`Eyes[].Side`) or its last name. Taken from a
/// ResoniteLink read of an avatar (ResoniteLink 0.13.1, Resonite 2026.11.30) for the members the writer's trees
/// have; kept complete for those by `every_value_has_a_type` (crates/core/tests): a new member that fails it is
/// added here.
const TYPES: &[(&str, &str, &str)] = &[
    ("*", "ActiveUserFilter", "enum ActiveUserHandling"),
    ("*", "AlphaHandling", "enum AlphaHandling"),
    ("*", "AnchorPoint", "enum Point"),
    ("*", "AnisotropicLevel", "int?"),
    ("*", "ArmLength", "float?"),
    ("*", "AssignMode", "enum Mode"),
    ("*", "AudioTypeGroup", "enum AudioTypeGroup"),
    ("*", "BlendMode", "enum BlendMode"),
    ("*", "BlendShapeName", "string"),
    ("*", "BoundsComputeMethod", "enum SkinnedBounds"),
    ("*", "CH", "empty"),
    ("*", "Chirality", "enum Chirality"),
    ("*", "ColorMask", "enum ColorMask"),
    ("*", "CombinedEyeClose", "empty"),
    ("*", "CombinedEyeFrown", "empty"),
    ("*", "CombinedEyeInnerBrowVertical", "empty"),
    ("*", "CombinedEyeOuterBrowVertical", "empty"),
    ("*", "CombinedEyePupilSizeMillimeters", "empty"),
    ("*", "CombinedEyeSqueeze", "empty"),
    ("*", "CombinedEyeWiden", "empty"),
    ("*", "Context", "enum RenderingContext"),
    ("*", "CoordinateCompensation", "floatQ"),
    ("*", "Culling", "enum Culling"),
    ("*", "CurrentAverageVelocity", "empty"),
    ("*", "CurrentGaitIndex", "empty"),
    ("*", "CurrentOnGround", "empty"),
    ("*", "CurrentStretchRatio", "empty"),
    ("*", "CustomCanGrabCheck", "reference"),
    ("*", "DD", "empty"),
    ("*", "Default", "enum DefaultSpace"),
    ("*", "DistanceSpace", "enum AudioDistanceSpace"),
    ("*", "E", "empty"),
    ("*", "FF", "empty"),
    ("*", "FacetAnchorPoint", "enum FacetAnchorPoint"),
    ("*", "FeetBackwardsOffset", "float?"),
    ("*", "FeetCollisionListMode", "enum ListFilterMode"),
    ("*", "FeetSeparation", "float?"),
    ("*", "FilterMode", "enum? TextureFilterMode"),
    ("*", "FootBackOffset", "float?"),
    ("*", "FootFrontOffset", "float?"),
    ("*", "FootHeight", "float?"),
    ("*", "ForceRootHeight", "float?"),
    ("*", "ForwardAxis", "float3?"),
    ("*", "Global", "bool?"),
    ("*", "GrabPriorityWhenGrabbed", "int?"),
    ("*", "GrabVibration", "enum VibratePreset"),
    ("*", "HandCollisionVibration", "enum VibratePreset"),
    ("*", "HandOffset", "float?"),
    ("*", "HandPalmDistance", "float?"),
    ("*", "HeelHeight", "curve"),
    ("*", "IKRotation", "floatQ"),
    ("*", "IsTracking", "empty"),
    ("*", "Label", "string"),
    ("*", "LaughterProbability", "empty"),
    ("*", "LeftEyeClose", "empty"),
    ("*", "LeftEyeFrown", "empty"),
    ("*", "LeftEyeInnerBrowVertical", "empty"),
    ("*", "LeftEyeOuterBrowVertical", "empty"),
    ("*", "LeftEyePupilSizeMillimeters", "empty"),
    ("*", "LeftEyeSqueeze", "empty"),
    ("*", "LeftEyeTargetPoint", "empty"),
    ("*", "LeftEyeWiden", "empty"),
    ("*", "LeftHandRotationOffset", "floatQ"),
    ("*", "MaskMode", "enum MaskTextureMode"),
    ("*", "MaxScale", "float"),
    ("*", "MaxSize", "int?"),
    ("*", "Method", "enum VolumeMeterMethod"),
    ("*", "MinSize", "int?"),
    ("*", "MipMapFilter", "enum Filtering"),
    ("*", "MotionVectorMode", "enum MotionVectorMode"),
    ("*", "Node", "enum BodyNode"),
    ("*", "OnPostUpdate", "reference"),
    ("*", "OnPreUpdate", "reference"),
    ("*", "OnlyForSide", "enum? Chirality"),
    ("*", "OriginalRotation", "floatQ"),
    ("*", "Outline", "enum OutlineStyle"),
    ("*", "OverrideState", "bool?"),
    ("*", "PP", "empty"),
    ("*", "PoseFilter", "reference"),
    ("*", "PositionClampMode", "enum ClampMode"),
    ("*", "PositionNode", "enum UserNode"),
    ("*", "PositionOverride", "float3?"),
    ("*", "PreferredAnalyzer", "enum VisemeAnalyzerEngine"),
    ("*", "PreferredFormat", "enum? TextureCompression"),
    ("*", "PreferredProfile", "enum? ColorProfile"),
    ("*", "Profile", "enum ColorProfile"),
    ("*", "RR", "empty"),
    ("*", "RightEyeClose", "empty"),
    ("*", "RightEyeFrown", "empty"),
    ("*", "RightEyeInnerBrowVertical", "empty"),
    ("*", "RightEyeOuterBrowVertical", "empty"),
    ("*", "RightEyePupilSizeMillimeters", "empty"),
    ("*", "RightEyeSqueeze", "empty"),
    ("*", "RightEyeTargetPoint", "empty"),
    ("*", "RightEyeWiden", "empty"),
    ("*", "RightHandRotationOffset", "floatQ"),
    ("*", "RollOffMode", "enum AudioRolloffCurve"),
    ("*", "RolloffMode", "enum AudioRolloffCurve"),
    ("*", "RotationNode", "enum UserNode"),
    ("*", "RotationOverride", "floatQ?"),
    ("*", "SS", "empty"),
    ("*", "ScaleOverride", "float3?"),
    ("*", "Shading", "enum Shading"),
    ("*", "ShadowCastMode", "enum ShadowCastMode"),
    ("*", "ShoulderHeight", "float?"),
    ("*", "ShoulderOffset", "float?"),
    (
        "*",
        "ShoulderRotationModeSetting",
        "enum ShoulderRotationMode",
    ),
    ("*", "ShoulderSeparation", "float?"),
    ("ArmHapticPointMapper", "Side", "enum Chirality"),
    ("EyeLinearDriver", "Eyes[].Side", "enum EyeSide"),
    ("EyeRotationDriver", "Eyes[].Side", "enum EyeSide"),
    ("HandPoser", "Side", "enum Chirality"),
    ("LegHapticPointMapper", "Side", "enum Chirality"),
    ("*", "Sidedness", "enum Sidedness"),
    ("*", "Silence", "empty"),
    ("*", "SourceIsActive", "empty"),
    ("*", "SourceIsSimulated", "empty"),
    ("*", "SourceIsTracking", "empty"),
    ("*", "Space", "enum LocomotionMetricsSpace"),
    ("*", "SpaceName", "string"),
    ("*", "SpeedOverride", "float?"),
    ("*", "StepHeight", "curve"),
    ("*", "StepInterpolation", "enum InterpolationMode"),
    ("*", "StretchCurve", "curve"),
    ("*", "TH", "empty"),
    ("*", "TargetPoint", "empty"),
    ("*", "Type", "enum ColliderType"),
    ("*", "VariableName", "string"),
    ("*", "VertexColorInterpolationSpace", "enum ColorProfile"),
    ("*", "WrapModeU", "enum TextureWrapMode"),
    ("*", "WrapModeV", "enum TextureWrapMode"),
    ("*", "ZTest", "enum ZTest"),
    ("*", "ZWrite", "enum ZWrite"),
    ("*", "_leftFootRelativeToRoot", "floatQ"),
    ("*", "_rightFootRelativeToRoot", "floatQ"),
    ("*", "_userId", "string"),
    ("*", "aa", "empty"),
    ("*", "defaultLocalPositions", "float3[]"),
    ("*", "defaultLocalRotations", "floatQ[]"),
    ("*", "footRelativeToRoot", "floatQ"),
    ("*", "ih", "empty"),
    ("*", "kk", "empty"),
    ("*", "nn", "empty"),
    ("*", "oh", "empty"),
    ("*", "ou", "empty"),
    ("VolumeMeter", "Volume", "empty"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resonite::bson::Value;

    fn small_tree() -> Tree {
        let mut t = Tree::new("Avatar");
        let model = t.add_slot(t.root(), "Model");
        let body = t.add_slot(model, "Body");
        let _ = t.add_slot(model, "Body");
        t.set_active(body, false);
        let mesh = t
            .component(body, "StaticMesh")
            .value("URL", "@packdb:///abc")
            .value("Readable", false)
            .finish();
        let mat = {
            let mut c = t.component(body, "PBS_Metallic");
            c.value("AlbedoColor", crate::resonite::color([1.0, 0.5, 0.25, 1.0]))
                .value("BlendMode", "Opaque")
                .value("TextureScale", Value::floats(&[1.0, 1.0]));
            c.finish()
        };
        t.component(body, "SkinnedMeshRenderer")
            .reference("Mesh", Some(&mesh.id))
            .list("Materials", vec![Value::str(mat.id.as_str())])
            .list("BlendShapeWeights", Vec::new())
            .value("ProxyBoundsSource", Value::Null)
            .finish();
        let slot_ref = t.fields(model).id.clone();
        t.component(body, "ValueField<float4>")
            .value("Value", Value::floats(&[1.0, 2.0, 3.0, 4.0]))
            .finish();
        t.component(body, "ValueField<floatQ>")
            .value("Rotation", Value::floats(&[0.0, 0.0, 0.0, 1.0]))
            .reference("Target", Some(&slot_ref))
            .finish();
        t
    }

    #[test]
    fn paths_number_repeated_names() {
        let k = keyed(&small_tree());
        let paths: Vec<&str> = k.slots.iter().map(|s| s.path.as_str()).collect();
        assert_eq!(paths, ["", "Model", "Model/Body", "Model/Body[1]"]);
        assert_eq!(k.root_name, "Avatar");
        assert_eq!(
            k.slot("Model/Body").unwrap().parent.as_deref(),
            Some("Model")
        );
        assert!(!k.slot("Model/Body").unwrap().active());
        assert_eq!(child_paths("", ["a/b", "x[1]"]), ["a\\/b", "x\\[1]"]);
    }

    /// Task 127: a slot a picker coloured is keyed by the name Resonite stores, tag included (its `/` escaped).
    #[test]
    fn a_coloured_slot_is_keyed_by_its_stored_name() {
        let mut t = Tree::new("Avatar");
        let name = crate::config::colored_name("Vars", Some("#00ff00"));
        let _ = t.add_slot(t.root(), &name);
        let k = keyed(&t);
        let s = k
            .slot("<color=#00ff00>Vars<\\/color>")
            .expect("keyed by the stored name");
        assert_eq!(
            s.field("Name").map(|f| &f.value),
            Some(&Val::Text("<color=#00ff00>Vars</color>".into()))
        );
    }

    #[test]
    fn references_are_keys_and_values_typed() {
        let k = keyed(&small_tree());
        let body = k.slot("Model/Body").unwrap();
        let r = body.components_of("SkinnedMeshRenderer").next().unwrap();
        let mesh_key = Key {
            slot: "Model/Body".into(),
            component: Some(ComponentKey {
                ty: "[FrooxEngine]FrooxEngine.StaticMesh".into(),
                index: 0,
            }),
            member: String::new(),
        };
        assert_eq!(
            r.member("Mesh"),
            Some(&Typed {
                ty: Some(Ty::Reference),
                value: Val::Ref(mesh_key)
            })
        );
        assert_eq!(r.member("Materials").unwrap().value, Val::Count(1));
        assert_eq!(r.member("Materials").unwrap().ty, Some(Ty::List));
        let Val::Ref(m) = &r.member("Materials[0]").unwrap().value else {
            panic!("not a reference")
        };
        assert_eq!(m.to_string(), "Model/Body#PBS_Metallic[0]");
        assert_eq!(r.member("BlendShapeWeights").unwrap().value, Val::Count(0));
        assert_eq!(
            r.member("ProxyBoundsSource").unwrap().ty,
            Some(Ty::Reference)
        );
        let mat = body.components_of("PBS_Metallic").next().unwrap();
        assert_eq!(mat.member("AlbedoColor").unwrap().ty, Some(Ty::ColorX));
        assert_eq!(
            mat.member("BlendMode").unwrap().ty,
            Some(Ty::Enum("BlendMode".into()))
        );
        assert_eq!(mat.member("TextureScale").unwrap().ty, Some(Ty::Float2));
        assert_eq!(mat.member("Enabled").unwrap().ty, Some(Ty::Bool));
        assert_eq!(mat.member("UpdateOrder").unwrap().ty, Some(Ty::Int));
        let sm = body.components_of("StaticMesh").next().unwrap();
        assert_eq!(sm.member("URL").unwrap().ty, Some(Ty::Uri));
        let f4 = body.components_of("ValueField<float4>").next().unwrap();
        assert_eq!(f4.member("Value").unwrap().ty, Some(Ty::Float4));
        let q = body.components_of("ValueField<floatQ>").next().unwrap();
        assert_eq!(q.member("Rotation").unwrap().ty, Some(Ty::FloatQ));
        let Val::Ref(slot) = &q.member("Target").unwrap().value else {
            panic!("not a reference")
        };
        assert_eq!(slot.to_string(), "Model");
        assert_eq!(body.field("Rotation").unwrap().ty, Some(Ty::FloatQ));
    }

    #[test]
    fn list_element_ids_resolve_to_their_path() {
        let mut t = Tree::new("A");
        let s = t.add_slot(t.root(), "S");
        let ids = t
            .component(s, "SkinnedMeshRenderer")
            .list(
                "BlendShapeWeights",
                vec![Value::float(0.0), Value::float(1.0)],
            )
            .finish();
        let target = ids.elements("BlendShapeWeights")[1].clone();
        t.component(s, "ValueDriver<float>")
            .reference("Target", Some(&target))
            .finish();
        let k = keyed(&t);
        let d = k
            .slot("S")
            .unwrap()
            .components_of("ValueDriver<float>")
            .next()
            .unwrap();
        let Val::Ref(key) = &d.member("Target").unwrap().value else {
            panic!("not a reference")
        };
        assert_eq!(
            key.to_string(),
            "S#SkinnedMeshRenderer[0].BlendShapeWeights[1]"
        );
        assert_eq!(k.get(key).unwrap().value, Val::Float(1.0));
    }

    #[test]
    fn type_names_are_resonitelinks() {
        assert_eq!(Ty::Float3.name(), "float3");
        assert_eq!(Ty::ColorX.name(), "colorX");
        assert_eq!(Ty::Nullable(Box::new(Ty::Int)).name(), "int?");
        assert_eq!(
            short_type("[FrooxEngine]FrooxEngine.ValueField<bool>"),
            "ValueField<bool>"
        );
        assert_eq!(
            short_type("[FrooxEngine]FrooxEngine.CommonAvatar.AvatarGroup"),
            "AvatarGroup"
        );
    }
}
