//! A keyed tree (core's `resonite::expected`, e.g. the writer's own tree) as the slot JSON ResoniteLink would send
//! for it, so the fake can hold exactly what a package would bring into the world. The inverse of the live read's
//! conversion: members by path become nested sync objects, lists and dictionaries again, references point at the
//! ids handed out here (`Fake_<n>`), slot fields become `name`, `isActive`, ….

use std::collections::HashMap;

use avipack_core::resonite::expected::{Key, KeyedTree, Ty, Typed, Val};
use serde_json::{Map, Value, json};

use super::empty_world;

/// The slot fields: the keyed tree's name and ResoniteLink's.
const SLOT_FIELDS: &[(&str, &str)] = &[
    ("Name", "name"),
    ("Active", "isActive"),
    ("Position", "position"),
    ("Rotation", "rotation"),
    ("Scale", "scale"),
    ("Tag", "tag"),
    ("OrderOffset", "orderOffset"),
];

/// A world holding `avatar` (from [`avatar_slot`]) as the only child of `Root`.
pub fn world_with(avatar: Value) -> Value {
    let mut world = empty_world();
    world["children"].as_array_mut().unwrap().push(avatar);
    world
}

/// `tree` as one slot with its children and component data, its root under `Root`.
pub fn avatar_slot(tree: &KeyedTree) -> Value {
    let mut ids = Ids::default();
    for s in &tree.slots {
        ids.of(&key(&s.path, ""));
        for (f, _) in &s.fields {
            ids.of(&key(&s.path, f));
        }
        for c in &s.components {
            ids.of(&Key {
                slot: s.path.clone(),
                component: Some(c.key.clone()),
                member: String::new(),
            });
            for (m, _) in &c.members {
                ids.of(&Key {
                    slot: s.path.clone(),
                    component: Some(c.key.clone()),
                    member: m.clone(),
                });
            }
        }
    }
    let mut slots: HashMap<&str, Value> = HashMap::new();
    for s in &tree.slots {
        let id = ids.of(&key(&s.path, ""));
        let mut v = json!({
            "id": id,
            "isReferenceOnly": false,
            "isPersistent": {"id": ids.fresh(), "value": true},
            "components": [],
            "children": [],
        });
        v["parent"] = match &s.parent {
            Some(p) => json!({"id": ids.fresh(), "targetId": ids.of(&key(p, "")),
                "targetType": "[FrooxEngine]FrooxEngine.Slot"}),
            None => json!({"id": ids.fresh(), "targetId": "Root",
                "targetType": "[FrooxEngine]FrooxEngine.Slot"}),
        };
        for (keyed, live) in SLOT_FIELDS {
            let value = match s.field(keyed) {
                Some(t) => plain(&t.value),
                None if *keyed == "Name" => Value::String(if s.parent.is_none() {
                    tree.root_name.clone()
                } else {
                    s.name.clone()
                }),
                None => continue,
            };
            v[*live] = json!({"id": ids.of(&key(&s.path, keyed)), "value": value});
        }
        let components: Vec<Value> = s
            .components
            .iter()
            .map(|c| {
                let at = |member: &str| Key {
                    slot: s.path.clone(),
                    component: Some(c.key.clone()),
                    member: member.to_owned(),
                };
                let mut members = Map::new();
                members.insert(
                    "persistent".into(),
                    json!({"$type": "bool", "id": ids.fresh(), "value": true}),
                );
                for (path, t) in &c.members {
                    if t.ty == Some(Ty::Curve) {
                        continue;
                    }
                    let leaf = member(t, ids.of(&at(path)), &mut ids);
                    insert(&mut members, &steps(path), leaf, &mut ids);
                }
                json!({
                    "id": ids.of(&at("")),
                    "isReferenceOnly": false,
                    "componentType": c.key.ty,
                    "members": members,
                })
            })
            .collect();
        v["components"] = Value::Array(components);
        slots.insert(s.path.as_str(), v);
    }
    // children into their parents, deepest first (a parent comes before its children in the tree)
    for s in tree.slots.iter().rev() {
        if let Some(p) = &s.parent {
            let child = slots.remove(s.path.as_str()).unwrap();
            let parent = slots.get_mut(p.as_str()).unwrap();
            let children = parent["children"].as_array_mut().unwrap();
            children.insert(0, child);
        }
    }
    slots.remove("").unwrap_or_else(|| json!({}))
}

/// The key of a slot (empty `member`) or one of its fields.
fn key(slot: &str, member: &str) -> Key {
    Key {
        slot: slot.to_owned(),
        component: None,
        member: member.to_owned(),
    }
}

#[derive(Default)]
struct Ids {
    next: usize,
    map: HashMap<Key, String>,
}

impl Ids {
    fn fresh(&mut self) -> String {
        self.next += 1;
        format!("Fake_{:X}", self.next)
    }

    fn of(&mut self, k: &Key) -> String {
        if let Some(id) = self.map.get(k) {
            return id.clone();
        }
        let id = self.fresh();
        self.map.insert(k.clone(), id.clone());
        id
    }
}

/// One step of a member path: a member's name, or an element (`[3]`, `[Hips]`).
#[derive(Debug, PartialEq)]
enum Step {
    Name(String),
    Element(String),
}

/// `Bones[0].RadiusModifier` -> `Bones`, `[0]`, `RadiusModifier`.
fn steps(path: &str) -> Vec<Step> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = path.chars();
    while let Some(c) = chars.next() {
        match c {
            '.' => {
                if !cur.is_empty() {
                    out.push(Step::Name(std::mem::take(&mut cur)));
                }
            }
            '[' => {
                if !cur.is_empty() {
                    out.push(Step::Name(std::mem::take(&mut cur)));
                }
                let inner: String = chars.by_ref().take_while(|c| *c != ']').collect();
                out.push(Step::Element(inner));
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(Step::Name(cur));
    }
    out
}

/// A plain value as ResoniteLink writes it.
fn plain(v: &Val) -> Value {
    match v {
        Val::Null => Value::Null,
        Val::Bool(b) => json!(b),
        Val::Int(i) => json!(i),
        Val::Float(f) => json!(f),
        Val::Floats(f) => axes(f.iter().map(|x| json!(x))),
        Val::Ints(i) => axes(i.iter().map(|x| json!(x))),
        Val::Color(c, profile) => {
            json!({"r": c[0], "g": c[1], "b": c[2], "a": c[3], "profile": profile})
        }
        Val::Text(s) => json!(s),
        Val::Count(n) => json!(n),
        Val::Struct(parts)
            if parts
                .iter()
                .enumerate()
                .all(|(i, (k, _))| *k == i.to_string()) =>
        {
            Value::Array(parts.iter().map(|(_, x)| plain(x)).collect())
        }
        Val::Struct(parts) => Value::Object(
            parts
                .iter()
                .map(|(k, x)| {
                    let mut name = k.clone();
                    if let Some(c) = name.get_mut(0..1) {
                        c.make_ascii_lowercase();
                    }
                    (name, plain(x))
                })
                .collect(),
        ),
        Val::Ref(_) | Val::Dangling(_) => Value::Null,
    }
}

fn axes(values: impl Iterator<Item = Value>) -> Value {
    Value::Object(
        ["x", "y", "z", "w"]
            .iter()
            .map(|k| k.to_string())
            .zip(values)
            .collect(),
    )
}

/// The target type a reference to `key` would carry. Only assets outside the avatar are followed by it, and a
/// tree from the writer holds none, so a plain slot or component type is enough.
fn target_type(key: &Key) -> String {
    match &key.component {
        Some(c) => c.ty.clone(),
        None => "[FrooxEngine]FrooxEngine.Slot".into(),
    }
}

/// One member's own JSON (a list or dictionary without its elements, which come as their own entries).
fn member(t: &Typed, id: String, ids: &mut Ids) -> Value {
    match (&t.ty, &t.value) {
        (Some(Ty::List), _) => json!({"$type": "list", "id": id, "elements": []}),
        (Some(Ty::Dictionary), _) => json!({"$type": "dictionary<enum>", "id": id, "elements": {}}),
        (Some(Ty::Empty), _) => json!({"$type": "empty", "id": id}),
        (_, Val::Ref(k)) => json!({"$type": "reference", "id": id, "targetId": ids.of(k),
            "targetType": target_type(k)}),
        (_, Val::Dangling(target)) => json!({"$type": "reference", "id": id, "targetId": target,
            "targetType": "[FrooxEngine]FrooxEngine.IWorldElement"}),
        (Some(Ty::Reference), Val::Null) => {
            json!({"$type": "reference", "id": id, "targetId": null,
            "targetType": "[FrooxEngine]FrooxEngine.IWorldElement"})
        }
        (ty, v) => {
            let mut m = json!({"id": id, "value": plain(v)});
            if let Some(ty) = ty {
                m["$type"] = json!(ty.name());
                if let Some(e) = ty.enum_type() {
                    m["enumType"] = json!(e);
                }
            }
            m
        }
    }
}

/// Puts `leaf` at `steps` below `members`, making the sync objects, lists and dictionaries on the way.
fn insert(members: &mut Map<String, Value>, steps: &[Step], leaf: Value, ids: &mut Ids) {
    let Some((Step::Name(name), rest)) = steps.split_first() else {
        return;
    };
    if rest.is_empty() {
        // a list or dictionary may already hold elements put there before its own entry
        match members.get_mut(name) {
            Some(existing) if leaf.get("elements").is_some() => {
                for (k, v) in leaf.as_object().unwrap() {
                    if k != "elements" {
                        existing[k] = v.clone();
                    }
                }
            }
            _ => {
                members.insert(name.clone(), leaf);
            }
        }
        return;
    }
    match &rest[0] {
        Step::Name(_) => {
            let obj = members.entry(name.clone()).or_insert_with(
                || json!({"$type": "syncObject", "id": ids.fresh(), "members": {}}),
            );
            insert(obj["members"].as_object_mut().unwrap(), rest, leaf, ids);
        }
        Step::Element(index) => {
            let container = members.entry(name.clone()).or_insert_with(|| {
                if index.parse::<usize>().is_ok() {
                    json!({"$type": "list", "id": ids.fresh(), "elements": []})
                } else {
                    json!({"$type": "dictionary<enum>", "id": ids.fresh(), "elements": {}})
                }
            });
            let after = &rest[1..];
            let element_leaf = |ids: &mut Ids| -> Value {
                if after.is_empty() {
                    leaf.clone()
                } else {
                    json!({"$type": "syncObject", "id": ids.fresh(), "members": {}})
                }
            };
            let slot: &mut Value = match &mut container["elements"] {
                Value::Array(items) => {
                    let i: usize = index.parse().unwrap_or(0);
                    while items.len() <= i {
                        items.push(Value::Null);
                    }
                    if items[i].is_null() || after.is_empty() {
                        items[i] = element_leaf(ids);
                    }
                    &mut items[i]
                }
                Value::Object(entries) => {
                    if !entries.contains_key(index) || after.is_empty() {
                        entries.insert(index.clone(), element_leaf(ids));
                    }
                    entries.get_mut(index).unwrap()
                }
                _ => return,
            };
            // the element is a sync object: its members by the rest of the path
            if matches!(after.first(), Some(Step::Name(_))) {
                insert(slot["members"].as_object_mut().unwrap(), after, leaf, ids);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn member_paths_split_into_steps() {
        assert_eq!(
            steps("Bones[0].RadiusModifier"),
            [
                Step::Name("Bones".into()),
                Step::Element("0".into()),
                Step::Name("RadiusModifier".into())
            ]
        );
        assert_eq!(
            steps("Solver.spine.Initiated"),
            [
                Step::Name("Solver".into()),
                Step::Name("spine".into()),
                Step::Name("Initiated".into())
            ]
        );
        assert_eq!(
            steps("Bones[Hips]"),
            [Step::Name("Bones".into()), Step::Element("Hips".into())]
        );
    }
}
