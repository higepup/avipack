//! The data tree of a package's main asset (doc/resonite_package.md, main asset): slots, components and their
//! members, every one with its own ID.
//!
//! IDs are numbered `%08x-0000-0000-0000-000000000000` from 0 as Resonite's export does. Each slot and member
//! gets its ID when it is created, so other parts of the tree can refer to it before the tree is written (a
//! renderer's `Bones` refer to the bone slots, task 023's drivers to members). Components are built in code, with
//! every member the type has, in the type's member order, as in the reference package (no templates: see
//! doc/resonite_package.md, writer).

use super::bson::{Doc, Value};

/// The Resonite version whose format the tree follows (the reference package's).
pub const RESONITE_VERSION: &str = "2026.11.26.1331";

/// `FeatureFlags` as the reference writes them.
const FEATURE_FLAGS: &[&str] = &[
    "ColorManagement",
    "ResetGUID",
    "ProtoFlux",
    "TEXTURE_QUALITY",
    "TypeManagement",
    "ALIGNER_FILTERING",
    "PhotonDust",
    "Awwdio",
    "NetCore",
    "RESONITE_LINK",
];

/// Types written with a version above 0 (`TypeVersions`), as in the reference package.
const TYPE_VERSIONS: &[(&str, i32)] = &[("[FrooxEngine]FrooxEngine.XiexeToonMaterial", 2)];

/// A slot of the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SlotId(usize);

/// IDs of a slot's own members.
#[derive(Debug, Clone)]
pub struct SlotFields {
    pub id: String,
    pub components: String,
    pub name: String,
    pub tag: String,
    pub active: String,
    pub persistent: String,
    pub position: String,
    pub rotation: String,
    pub scale: String,
    pub order_offset: String,
    /// The ID of the slot's parent sync member (`ParentReference`).
    pub parent: String,
}

#[derive(Debug, Clone)]
struct Slot {
    fields: SlotFields,
    name: String,
    active: bool,
    position: [f32; 3],
    rotation: [f32; 4],
    scale: [f32; 3],
    components: Vec<Component>,
    children: Vec<usize>,
}

/// A component as written.
#[derive(Debug, Clone)]
struct Component {
    ty: usize,
    data: Doc,
}

/// What a finished component's members are called by ID.
#[derive(Debug, Clone, Default)]
pub struct ComponentIds {
    /// The component's own ID (what references to the component hold).
    pub id: String,
    /// Member name -> the member's ID.
    pub members: Vec<(String, String)>,
    /// List member name -> its elements' IDs.
    pub elements: Vec<(String, Vec<String>)>,
}

impl ComponentIds {
    pub fn member(&self, name: &str) -> Option<&str> {
        self.members
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, id)| id.as_str())
    }

    pub fn elements(&self, name: &str) -> &[String] {
        self.elements
            .iter()
            .find(|(n, _)| n == name)
            .map_or(&[], |(_, ids)| ids.as_slice())
    }
}

/// The whole tree.
#[derive(Debug, Clone)]
pub struct Tree {
    next: u32,
    types: Vec<String>,
    slots: Vec<Slot>,
}

impl Tree {
    /// A tree with its root slot.
    pub fn new(root_name: &str) -> Self {
        let mut t = Tree {
            next: 0,
            types: Vec::new(),
            slots: Vec::new(),
        };
        t.new_slot(root_name);
        t
    }

    pub fn root(&self) -> SlotId {
        SlotId(0)
    }

    /// A fresh ID.
    pub fn id(&mut self) -> String {
        let id = format!("{:08x}-0000-0000-0000-000000000000", self.next);
        self.next += 1;
        id
    }

    fn new_slot(&mut self, name: &str) -> usize {
        let fields = SlotFields {
            id: self.id(),
            components: self.id(),
            name: self.id(),
            tag: self.id(),
            active: self.id(),
            persistent: self.id(),
            position: self.id(),
            rotation: self.id(),
            scale: self.id(),
            order_offset: self.id(),
            parent: self.id(),
        };
        self.slots.push(Slot {
            fields,
            name: name.to_owned(),
            active: true,
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            components: Vec::new(),
            children: Vec::new(),
        });
        self.slots.len() - 1
    }

    /// A child slot at the identity transform.
    pub fn add_slot(&mut self, parent: SlotId, name: &str) -> SlotId {
        let i = self.new_slot(name);
        self.slots[parent.0].children.push(i);
        SlotId(i)
    }

    pub fn fields(&self, slot: SlotId) -> &SlotFields {
        &self.slots[slot.0].fields
    }

    pub fn set_transform(
        &mut self,
        slot: SlotId,
        position: [f32; 3],
        rotation: [f32; 4],
        scale: [f32; 3],
    ) {
        let s = &mut self.slots[slot.0];
        (s.position, s.rotation, s.scale) = (position, rotation, scale);
    }

    pub fn set_active(&mut self, slot: SlotId, active: bool) {
        self.slots[slot.0].active = active;
    }

    pub fn active(&self, slot: SlotId) -> bool {
        self.slots[slot.0].active
    }

    /// The slot's local position, rotation and scale.
    pub fn transform(&self, slot: SlotId) -> ([f32; 3], [f32; 4], [f32; 3]) {
        let s = &self.slots[slot.0];
        (s.position, s.rotation, s.scale)
    }

    /// The slot's name.
    pub fn name(&self, slot: SlotId) -> &str {
        &self.slots[slot.0].name
    }

    /// The slot's children, in order.
    pub fn children(&self, slot: SlotId) -> Vec<SlotId> {
        self.slots[slot.0]
            .children
            .iter()
            .map(|c| SlotId(*c))
            .collect()
    }

    /// The full type names used so far (`Types`).
    pub fn types(&self) -> &[String] {
        &self.types
    }

    /// Starts a component of `type_name` (short, `StaticMesh`, or a full `[Assembly]Namespace.Type`) on `slot`.
    pub fn component(&mut self, slot: SlotId, type_name: &str) -> ComponentBuilder<'_> {
        let full = if type_name.starts_with('[') {
            type_name.to_owned()
        } else {
            format!("[FrooxEngine]FrooxEngine.{type_name}")
        };
        let ty = match self.types.iter().position(|t| *t == full) {
            Some(i) => i,
            None => {
                self.types.push(full);
                self.types.len() - 1
            }
        };
        let id = self.id();
        let mut data = Doc::new();
        data.push("ID", id.as_str());
        data.push("persistent-ID", self.id());
        let mut b = ComponentBuilder {
            tree: self,
            slot,
            ty,
            data,
            ids: ComponentIds {
                id,
                ..Default::default()
            },
        };
        b.value("UpdateOrder", 0);
        b.value("Enabled", true);
        b
    }

    /// A `{"ID", "Data"}` member, its ID returned.
    fn member(&mut self, data: Value) -> (String, Value) {
        let id = self.id();
        let doc = Doc::new().with("ID", id.as_str()).with("Data", data);
        (id, Value::Document(doc))
    }

    /// The top-level document of the main asset.
    pub fn to_doc(&self) -> Doc {
        let mut flags = Doc::new();
        for f in FEATURE_FLAGS {
            flags.push(*f, 0);
        }
        Doc::new()
            .with("VersionNumber", RESONITE_VERSION)
            .with("FeatureFlags", flags)
            .with(
                "Types",
                Value::Array(self.types.iter().map(|t| Value::str(t.as_str())).collect()),
            )
            .with("TypeVersions", {
                let mut v = Doc::new();
                for (ty, version) in TYPE_VERSIONS {
                    if self.types.iter().any(|t| t == ty) {
                        v.push(*ty, *version);
                    }
                }
                v
            })
            .with("Object", self.slot_doc(0))
            .with("Assets", Value::Array(Vec::new()))
    }

    fn slot_doc(&self, i: usize) -> Doc {
        let s = &self.slots[i];
        let f = &s.fields;
        let m = |id: &str, v: Value| Value::Document(Doc::new().with("ID", id).with("Data", v));
        let comps: Vec<Value> = s
            .components
            .iter()
            .map(|c| {
                Value::Document(
                    Doc::new()
                        .with("Type", c.ty as i32)
                        .with("Data", c.data.clone()),
                )
            })
            .collect();
        Doc::new()
            .with("ID", f.id.as_str())
            .with("Components", m(&f.components, Value::Array(comps)))
            .with("Name", m(&f.name, Value::str(s.name.as_str())))
            .with("Tag", m(&f.tag, Value::Null))
            .with("Active", m(&f.active, Value::Bool(s.active)))
            .with("Persistent-ID", f.persistent.as_str())
            .with("Position", m(&f.position, Value::floats(&s.position)))
            .with("Rotation", m(&f.rotation, Value::floats(&s.rotation)))
            .with("Scale", m(&f.scale, Value::floats(&s.scale)))
            .with("OrderOffset", m(&f.order_offset, Value::Int64(0)))
            .with("ParentReference", f.parent.as_str())
            .with(
                "Children",
                Value::Array(
                    s.children
                        .iter()
                        .map(|c| Value::Document(self.slot_doc(*c)))
                        .collect(),
                ),
            )
    }
}

/// Adds members to a component in order; [`ComponentBuilder::finish`] puts it on its slot.
pub struct ComponentBuilder<'a> {
    tree: &'a mut Tree,
    slot: SlotId,
    ty: usize,
    data: Doc,
    ids: ComponentIds,
}

impl ComponentBuilder<'_> {
    /// A value member (`{"ID", "Data": v}`).
    pub fn value(&mut self, name: &str, v: impl Into<Value>) -> &mut Self {
        let (id, doc) = self.tree.member(v.into());
        self.data.push(name, doc);
        self.ids.members.push((name.to_owned(), id));
        self
    }

    /// A reference member: the target's ID or null.
    pub fn reference(&mut self, name: &str, target: Option<&str>) -> &mut Self {
        self.value(name, Value::reference(target))
    }

    /// A list member, each element its own `{"ID", "Data"}`.
    pub fn list(&mut self, name: &str, items: Vec<Value>) -> &mut Self {
        let mut ids = Vec::with_capacity(items.len());
        let elements: Vec<Value> = items
            .into_iter()
            .map(|v| {
                let (id, doc) = self.tree.member(v);
                ids.push(id);
                doc
            })
            .collect();
        self.value(name, Value::Array(elements));
        self.ids.elements.push((name.to_owned(), ids));
        self
    }

    /// A non-persistent member: only `"<name>-ID"`.
    pub fn non_persistent(&mut self, name: &str) -> &mut Self {
        let id = self.tree.id();
        self.data.push(format!("{name}-ID"), id.as_str());
        self.ids.members.push((name.to_owned(), id));
        self
    }

    /// A list of sync objects (`DynamicBlendShapeDriver.BlendShapes`, `DynamicBoneChain.Bones`): every element
    /// gets its own ID and its members their `{"ID", "Data"}`. Returns per element the member name -> ID pairs.
    pub fn sync_list(
        &mut self,
        name: &str,
        items: Vec<Vec<(&str, Value)>>,
    ) -> Vec<Vec<(String, String)>> {
        let list_id = self.tree.id();
        let mut out = Vec::with_capacity(items.len());
        let mut elements = Vec::with_capacity(items.len());
        for members in items {
            let (doc, ids) = self.sync_doc(members);
            elements.push(Value::Document(doc));
            out.push(ids);
        }
        self.data.push(
            name,
            Doc::new()
                .with("ID", list_id.as_str())
                .with("Data", Value::Array(elements)),
        );
        self.ids.members.push((name.to_owned(), list_id));
        out
    }

    /// A nested sync object (`DynamicBoneChain.GravitySpace`): its own ID, then its members.
    pub fn sync_object(&mut self, name: &str, members: Vec<(&str, Value)>) -> &mut Self {
        let (doc, _) = self.sync_doc(members);
        let id = doc.get("ID").and_then(|v| match v {
            Value::String(s) => Some(s.clone()),
            _ => None,
        });
        self.data.push(name, doc);
        if let Some(id) = id {
            self.ids.members.push((name.to_owned(), id));
        }
        self
    }

    fn sync_doc(&mut self, members: Vec<(&str, Value)>) -> (Doc, Vec<(String, String)>) {
        let mut doc = Doc::new();
        doc.push("ID", self.tree.id());
        let mut ids = Vec::with_capacity(members.len());
        for (n, v) in members {
            let (id, m) = self.tree.member(v);
            doc.push(n, m);
            ids.push((n.to_owned(), id));
        }
        (doc, ids)
    }

    /// A (sync) delegate without a target: `{"ID", "Data": {"Target": null}}`.
    pub fn delegate(&mut self, name: &str) -> &mut Self {
        self.value(name, Doc::new().with("Target", Value::Null))
    }

    /// A fresh ID from the tree (for nested sync objects a caller assembles itself).
    pub fn new_id(&mut self) -> String {
        self.tree.id()
    }

    /// A member written as given (nested sync objects, lists of sync objects).
    pub fn raw(&mut self, name: &str, value: Value) -> &mut Self {
        self.data.push(name, value);
        self
    }

    pub fn finish(&mut self) -> ComponentIds {
        let data = std::mem::take(&mut self.data);
        self.tree.slots[self.slot.0]
            .components
            .push(Component { ty: self.ty, data });
        std::mem::take(&mut self.ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_count_up_from_the_root() {
        let mut t = Tree::new("Root");
        assert_eq!(
            t.fields(t.root()).id,
            "00000000-0000-0000-0000-000000000000"
        );
        let child = t.add_slot(t.root(), "Child");
        assert_eq!(t.fields(child).id, "0000000b-0000-0000-0000-000000000000");
        let ids = t
            .component(child, "StaticMesh")
            .value("URL", Value::Null)
            .finish();
        assert_eq!(
            ids.member("URL"),
            Some("0000001a-0000-0000-0000-000000000000")
        );
        let doc = t.to_doc();
        assert_eq!(
            doc.keys().collect::<Vec<_>>(),
            [
                "VersionNumber",
                "FeatureFlags",
                "Types",
                "TypeVersions",
                "Object",
                "Assets"
            ]
        );
    }
}
