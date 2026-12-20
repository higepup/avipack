//! Which members drive what they point at, from Resonite's own definitions (decided 2026-12-20: asked, not a
//! fixed table). A drive looks like any other reference in component data; what tells it apart is the member's
//! definition type: `FieldDrive<>`, `RefDrive<>` and `DriveRef<>` drive, `SyncRef<>`, `AssetRef<>`, `RelayRef<>`
//! do not. One `getComponentDefinition` per component type (and one `getSyncObjectDefinition` per sync object type
//! inside it, such as a dynamic bone chain's bones), cached for the connection: a second read asks nothing.

use std::collections::{BTreeSet, HashMap};

use serde_json::Value;

/// Definition types that drive what they reference.
const DRIVE_TYPES: &[&str] = &["FieldDrive", "RefDrive", "DriveRef"];

/// A member's definition, as far as drives go.
#[derive(Clone, Debug, PartialEq, Eq)]
enum MemberDef {
    /// Drives what it references.
    Drive,
    /// A list, array or dictionary; its elements' definition.
    Elements(Box<MemberDef>),
    /// A sync object, by its type.
    SyncObject(String),
    /// Anything else.
    Other,
}

/// The base name of a type: no assembly, namespace, declaring type or generic part
/// (`[FrooxEngine]FrooxEngine.FieldDrive<>` -> `FieldDrive`).
fn base_name(full: &str) -> &str {
    let s = full.split('<').next().unwrap_or(full);
    let s = s.rsplit_once(']').map_or(s, |(_, r)| r);
    let s = s.rsplit_once('.').map_or(s, |(_, r)| r);
    s.rsplit_once('+').map_or(s, |(_, r)| r)
}

/// A type reference's full name: `type` with its `<>` placeholders filled by `genericArguments`.
fn type_ref_name(r: &Value) -> String {
    let name = r["type"].as_str().unwrap_or("");
    let args: Vec<String> = r["genericArguments"]
        .as_array()
        .into_iter()
        .flatten()
        .map(type_ref_name)
        .collect();
    match (name.find('<'), name.rfind('>')) {
        (Some(open), Some(close)) if !args.is_empty() && open < close => {
            format!(
                "{}<{}>{}",
                &name[..open],
                args.join(","),
                &name[close + 1..]
            )
        }
        _ => name.to_owned(),
    }
}

fn member_def(d: &Value) -> MemberDef {
    let ty = d.get("type").map(type_ref_name).unwrap_or_default();
    if DRIVE_TYPES.contains(&base_name(&ty)) {
        return MemberDef::Drive;
    }
    match d["$type"].as_str().unwrap_or("") {
        "list" | "array" | "dictionary" => match d.get("elementDefinition") {
            Some(e) if !e.is_null() => MemberDef::Elements(Box::new(member_def(e))),
            _ => MemberDef::Other,
        },
        "syncObject" if !ty.is_empty() => MemberDef::SyncObject(ty),
        _ => MemberDef::Other,
    }
}

/// The members of a definition answer (`definition.members`).
fn members(definition: &Value) -> Vec<(String, MemberDef)> {
    definition["members"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, d)| (name.clone(), member_def(d)))
        .collect()
}

/// The cache of definitions, for one connection. `None` for a type Resonite gave no definition of.
#[derive(Clone, Debug, Default)]
pub struct Definitions {
    components: HashMap<String, Option<Vec<(String, MemberDef)>>>,
    sync_objects: HashMap<String, Option<Vec<(String, MemberDef)>>>,
}

impl Definitions {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the component type was asked already (answered or not).
    pub fn has_component(&self, component_type: &str) -> bool {
        self.components.contains_key(component_type)
    }

    /// Whether the sync object type was asked already.
    pub fn has_sync_object(&self, sync_object_type: &str) -> bool {
        self.sync_objects.contains_key(sync_object_type)
    }

    /// How many types are cached.
    pub fn len(&self) -> usize {
        self.components.len() + self.sync_objects.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Keeps a component definition (`None`: Resonite gave none); returns the sync object types it holds that
    /// are not known yet.
    pub fn add_component(
        &mut self,
        component_type: &str,
        definition: Option<&Value>,
    ) -> Vec<String> {
        let m = definition.map(members);
        let missing = self.missing_in(m.as_deref());
        self.components.insert(component_type.to_owned(), m);
        missing
    }

    /// Keeps a sync object definition; returns the sync object types it holds that are not known yet.
    pub fn add_sync_object(
        &mut self,
        sync_object_type: &str,
        definition: Option<&Value>,
    ) -> Vec<String> {
        let m = definition.map(members);
        let missing = self.missing_in(m.as_deref());
        self.sync_objects.insert(sync_object_type.to_owned(), m);
        missing
    }

    fn missing_in(&self, members: Option<&[(String, MemberDef)]>) -> Vec<String> {
        fn sync_types(d: &MemberDef, out: &mut BTreeSet<String>) {
            match d {
                MemberDef::SyncObject(t) => {
                    out.insert(t.clone());
                }
                MemberDef::Elements(e) => sync_types(e, out),
                _ => {}
            }
        }
        let mut out = BTreeSet::new();
        for (_, d) in members.into_iter().flatten() {
            sync_types(d, &mut out);
        }
        out.into_iter()
            .filter(|t| !self.sync_objects.contains_key(t))
            .collect()
    }

    /// The drive members of a component type as paths (`TargetField`, `Bones[*]._posDrive`; `[*]` is every
    /// element), or `None` when no definition is known.
    pub fn drive_paths(&self, component_type: &str) -> Option<Vec<String>> {
        let members = self.components.get(component_type)?.as_ref()?;
        let mut out = Vec::new();
        for (name, d) in members {
            self.paths(name, d, 0, &mut out);
        }
        Some(out)
    }

    fn paths(&self, path: &str, d: &MemberDef, depth: usize, out: &mut Vec<String>) {
        // sync objects can hold themselves; avatars never nest this deep
        if depth > 8 {
            return;
        }
        match d {
            MemberDef::Drive => out.push(path.to_owned()),
            MemberDef::Elements(e) => self.paths(&format!("{path}[*]"), e, depth + 1, out),
            MemberDef::SyncObject(t) => {
                for (name, d) in self
                    .sync_objects
                    .get(t)
                    .and_then(Option::as_ref)
                    .into_iter()
                    .flatten()
                {
                    self.paths(&format!("{path}.{name}"), d, depth + 1, out);
                }
            }
            MemberDef::Other => {}
        }
    }
}

/// Whether a member path matches a drive path (`Bones[3]._posDrive` matches `Bones[*]._posDrive`; `[*]` stands for
/// one list index or dictionary key).
pub fn matches_path(path: &str, pattern: &str) -> bool {
    let mut p = pattern;
    let mut s = path;
    while let Some(star) = p.find("[*]") {
        let (head, tail) = (&p[..star], &p[star + 3..]);
        let Some(rest) = s.strip_prefix(head).and_then(|r| r.strip_prefix('[')) else {
            return false;
        };
        let Some(close) = rest.find(']') else {
            return false;
        };
        if close == 0 {
            return false;
        }
        s = &rest[close + 1..];
        p = tail;
    }
    s == p
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn r(t: &str) -> Value {
        json!({"type": t, "isGenericParameter": false, "genericArguments": null})
    }

    #[test]
    fn drives_come_from_the_definition_types() {
        let mut d = Definitions::new();
        let chain = json!({"members": {
            "Damping": {"$type": "field", "type": r("[FrooxEngine]FrooxEngine.Sync<>")},
            "Bones": {"$type": "list", "type": r("[FrooxEngine]FrooxEngine.SyncList<>"),
                "elementDefinition": {"$type": "syncObject", "type": r("[FrooxEngine]FrooxEngine.DynamicBoneChain+Bone")}},
            "Grabber": {"$type": "reference", "type": {"type": "[FrooxEngine]FrooxEngine.SyncRef<>",
                "genericArguments": [r("[FrooxEngine]FrooxEngine.Grabber")]}},
        }});
        let missing = d.add_component("[FrooxEngine]FrooxEngine.DynamicBoneChain", Some(&chain));
        assert_eq!(missing, ["[FrooxEngine]FrooxEngine.DynamicBoneChain+Bone"]);
        // before the bone is known, the chain drives nothing it can name
        assert_eq!(
            d.drive_paths("[FrooxEngine]FrooxEngine.DynamicBoneChain"),
            Some(vec![])
        );
        let bone = json!({"members": {
            "_posDrive": {"$type": "reference", "type": {"type": "[FrooxEngine]FrooxEngine.FieldDrive<>",
                "genericArguments": [r("[FrooxEngine]Elements.Core.float3")]}},
            "_rotDrive": {"$type": "reference", "type": r("[FrooxEngine]FrooxEngine.FieldDrive<>")},
            "BoneSlot": {"$type": "reference", "type": r("[FrooxEngine]FrooxEngine.SyncRef<>")},
        }});
        assert!(
            d.add_sync_object(
                "[FrooxEngine]FrooxEngine.DynamicBoneChain+Bone",
                Some(&bone)
            )
            .is_empty()
        );
        let mut paths = d
            .drive_paths("[FrooxEngine]FrooxEngine.DynamicBoneChain")
            .unwrap();
        paths.sort();
        assert_eq!(paths, ["Bones[*]._posDrive", "Bones[*]._rotDrive"]);
        let multi = json!({"members": {
            "Drives": {"$type": "list", "type": r("[FrooxEngine]FrooxEngine.SyncList<>"),
                "elementDefinition": {"$type": "reference", "type": r("[FrooxEngine]FrooxEngine.RefDrive<>")}},
            "Target": {"$type": "reference", "type": r("[FrooxEngine]FrooxEngine.DriveRef<>")},
        }});
        d.add_component("M", Some(&multi));
        let mut paths = d.drive_paths("M").unwrap();
        paths.sort();
        assert_eq!(paths, ["Drives[*]", "Target"]);
        d.add_component("Unknown", None);
        assert!(d.has_component("Unknown"));
        assert_eq!(d.drive_paths("Unknown"), None);
        assert_eq!(d.drive_paths("Never asked"), None);
    }

    #[test]
    fn type_names() {
        assert_eq!(
            base_name("[FrooxEngine]FrooxEngine.FieldDrive<>"),
            "FieldDrive"
        );
        assert_eq!(
            base_name("[FrooxEngine]FrooxEngine.DynamicBoneChain+Bone"),
            "Bone"
        );
        assert_eq!(
            type_ref_name(
                &json!({"type": "[FrooxEngine]FrooxEngine.SyncRefDictionary<,>",
                "genericArguments": [r("A"), {"type": "B<>", "genericArguments": [r("C")]}]})
            ),
            "[FrooxEngine]FrooxEngine.SyncRefDictionary<A,B<C>>"
        );
    }

    #[test]
    fn paths_match_elements() {
        assert!(matches_path("Bones[3]._posDrive", "Bones[*]._posDrive"));
        assert!(matches_path("Bones[Hips]", "Bones[*]"));
        assert!(!matches_path("Bones[]._posDrive", "Bones[*]._posDrive"));
        assert!(matches_path("TargetField", "TargetField"));
        assert!(!matches_path("TargetFieldX", "TargetField"));
    }
}
