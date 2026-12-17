//! The Resonite avatar standard (task 087; doc/resonite_avatar.md, avatar standard): the avatar's parts as dynamic
//! variables `Avatar/<name>` in an `Avatar` space on the root, so other systems find them by name.
//!
//! ```text
//! <avatar>                      DynamicVariableSpace "Avatar"; Avatar/Root (Slot), Avatar/Name (DynamicField on
//!                               the root's name)
//!   Assets/Materials/<material> Avatar/Material.<material> (IAssetProvider<Material>)
//!   Model/<mesh>                Avatar/Renderer.<mesh>; per material slot a DynamicReferenceVariableDriver on
//!                               the renderer's Materials element (reads Avatar/Material.<material>)
//!   Model/<armature>/<bone>     Avatar/Bone.<bone>, Avatar/BodyNode.<node> (humanoid bones)
//!   Context menu                Avatar/Menu
//!   Systems                     Avatar/Systems: where the standard's systems are installed
//! ```
//!
//! [`entries`] is the one list of what is written, for the writer ([`add`]) and the Avatar Standards tab alike;
//! [`Found::of`] makes its input from the config and the derived data (the UI), [`add`] from the built package.

use std::collections::{BTreeMap, BTreeSet};

use super::Built;
use super::record::SlotId;
use crate::config::{AvatarConfig, AvatarStandard, ToggleAction};
use crate::derived::DerivedData;
use crate::unity::meta::map_humanoid;

/// The standard's space.
pub const SPACE: &str = "Avatar";

/// The slot the standard's systems are installed under.
pub const SYSTEMS_SLOT: &str = "Systems";

/// What an entry belongs to; each context has its own switch ([`AvatarStandard`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Context {
    Avatar,
    Materials,
    Renderers,
    Bones,
    BodyNodes,
    Menu,
}

impl Context {
    pub const ALL: [Context; 6] = [
        Context::Avatar,
        Context::Materials,
        Context::Renderers,
        Context::Bones,
        Context::BodyNodes,
        Context::Menu,
    ];

    /// Whether the context's switch is on (the master switch aside).
    pub fn on(self, s: &AvatarStandard) -> bool {
        match self {
            Context::Avatar => s.avatar,
            Context::Materials => s.materials,
            Context::Renderers => s.renderers,
            Context::Bones => s.bones,
            Context::BodyNodes => s.body_nodes,
            Context::Menu => s.menu,
        }
    }

    /// The context's switch.
    pub fn switch(self, s: &mut AvatarStandard) -> &mut bool {
        match self {
            Context::Avatar => &mut s.avatar,
            Context::Materials => &mut s.materials,
            Context::Renderers => &mut s.renderers,
            Context::Bones => &mut s.bones,
            Context::BodyNodes => &mut s.body_nodes,
            Context::Menu => &mut s.menu,
        }
    }
}

/// The variable's type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Slot,
    Text,
    Material,
    Renderer,
}

impl Kind {
    /// The Resonite type as the standard names it (shown in the overview).
    pub fn type_name(self) -> &'static str {
        match self {
            Kind::Slot => "Slot",
            Kind::Text => "string",
            Kind::Material => "IAssetProvider<Material>",
            Kind::Renderer => "SkinnedMeshRenderer",
        }
    }

    /// The `DynamicReferenceVariable<T>` type of a reference kind (none for text).
    fn variable_type(self) -> Option<String> {
        let t = match self {
            Kind::Slot => "[FrooxEngine]FrooxEngine.Slot",
            Kind::Material => MATERIAL,
            Kind::Renderer => "[FrooxEngine]FrooxEngine.SkinnedMeshRenderer",
            Kind::Text => return None,
        };
        Some(format!("DynamicReferenceVariable<{t}>"))
    }
}

const MATERIAL: &str = "[FrooxEngine]FrooxEngine.IAssetProvider<[FrooxEngine]FrooxEngine.Material>";

/// What an entry stands for.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    Root,
    Name,
    Systems,
    /// A material by name; none for a submesh without one (the placeholder material).
    Material(Option<String>),
    Renderer(String),
    Bone(String),
    /// A humanoid bone: its `BodyNode` name and the bone.
    BodyNode {
        node: String,
        bone: String,
    },
    Menu,
}

/// One variable of the standard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub context: Context,
    pub key: Key,
    pub kind: Kind,
    /// The name the standard gives it, without `Avatar/` (what [`AvatarStandard::off`] and
    /// [`AvatarStandard::names`] are keyed by).
    pub default_name: String,
    /// The name written: the user's, else the default.
    pub name: String,
    /// Whether it is written: the standard, its context and the entry itself are on.
    pub on: bool,
}

impl Entry {
    /// The full variable name, `Avatar/<name>`.
    pub fn variable(&self) -> String {
        format!("{SPACE}/{}", self.name)
    }
}

/// What the avatar has for the standard.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found {
    /// Materials, each once (none: a submesh without material).
    pub materials: Vec<Option<String>>,
    pub meshes: Vec<String>,
    pub bones: Vec<String>,
    /// `(BodyNode name, bone)` per mapped humanoid bone.
    pub body_nodes: Vec<(String, String)>,
    /// Whether the package has a context menu.
    pub menu: bool,
}

impl Found {
    /// What the base package of `config` gets, from the derived data (the Avatar Standards tab): the meshes that
    /// are not Off and their copies, their materials and the ones toggles swap in, the bones, the humanoid map,
    /// a menu when there are menu items.
    pub fn of(config: &AvatarConfig, derived: &DerivedData) -> Found {
        let Some(model) = derived.model.as_ref() else {
            return Found::default();
        };
        let mut found = Found::default();
        let mut materials = Vec::new();
        let mut add_material = |m: Option<String>| {
            if !materials.contains(&m) {
                materials.push(m);
            }
        };
        for mesh in &model.meshes {
            if config.mesh_excluded(&mesh.name) {
                continue;
            }
            found.meshes.push(mesh.name.clone());
            mesh.material_slots
                .iter()
                .cloned()
                .for_each(&mut add_material);
        }
        for c in &config.clones {
            if !config.mesh_excluded(&c.name) && found.meshes.contains(&c.source) {
                found.meshes.push(c.name.clone());
            }
        }
        for t in &config.toggles {
            for a in &t.actions {
                if let ToggleAction::Material { material, .. } = a {
                    add_material(Some(material.clone()));
                }
            }
        }
        found.materials = materials;
        if let Some(a) = &model.armature {
            found.bones = a.bones.iter().map(|b| b.name.clone()).collect();
            if let Some(map) = map_humanoid(a).0 {
                found.body_nodes = map
                    .iter()
                    .map(|(h, bone)| (super::avatar::body_node(h), bone.to_owned()))
                    .collect();
            }
        }
        found.menu = super::toggles::menu_items(config, derived, None) > 0;
        found
    }

    /// What a built package has (before [`add`]).
    fn of_built(built: &Built, derived: &DerivedData) -> Found {
        let tree = &built.builder.tree;
        let menu = tree
            .children(tree.root())
            .iter()
            .any(|s| tree.name(*s) == super::toggles::MENU_SLOT);
        let body_nodes = derived
            .model
            .as_ref()
            .and_then(|m| m.armature.as_ref())
            .and_then(|a| map_humanoid(a).0)
            .map(|map| {
                map.iter()
                    .filter(|(_, bone)| built.bones.contains_key(*bone))
                    .map(|(h, bone)| (super::avatar::body_node(h), bone.to_owned()))
                    .collect()
            })
            .unwrap_or_default();
        Found {
            materials: built.materials.keys().cloned().collect(),
            meshes: built.meshes.iter().map(|m| m.name.clone()).collect(),
            bones: built.bones.keys().cloned().collect(),
            body_nodes,
            menu,
        }
    }
}

/// A name as a dynamic variable takes it: letters, digits, spaces, `-`, `.` and `_` stay, anything else becomes
/// `_` (the standard's rule for bone names); trimmed, never empty.
pub fn clean(name: &str) -> String {
    let s: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '.' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() { "_".to_owned() } else { s }
}

/// Every variable of the standard for `found`, by context in [`Context::ALL`] order, with the user's switches
/// and names applied. Default names are made unique (`_2`, `_3`, ...) where two parts clean to the same name.
pub fn entries(s: &AvatarStandard, found: &Found) -> Vec<Entry> {
    let mut raw: Vec<(Context, Key, Kind, String)> = vec![
        (Context::Avatar, Key::Root, Kind::Slot, "Root".into()),
        (Context::Avatar, Key::Name, Kind::Text, "Name".into()),
        (Context::Avatar, Key::Systems, Kind::Slot, "Systems".into()),
    ];
    for m in &found.materials {
        let name = format!("Material.{}", clean(m.as_deref().unwrap_or("Default")));
        raw.push((
            Context::Materials,
            Key::Material(m.clone()),
            Kind::Material,
            name,
        ));
    }
    for m in &found.meshes {
        raw.push((
            Context::Renderers,
            Key::Renderer(m.clone()),
            Kind::Renderer,
            format!("Renderer.{}", clean(m)),
        ));
    }
    for b in &found.bones {
        raw.push((
            Context::Bones,
            Key::Bone(b.clone()),
            Kind::Slot,
            format!("Bone.{}", clean(b)),
        ));
    }
    for (node, bone) in &found.body_nodes {
        raw.push((
            Context::BodyNodes,
            Key::BodyNode {
                node: node.clone(),
                bone: bone.clone(),
            },
            Kind::Slot,
            format!("BodyNode.{node}"),
        ));
    }
    if found.menu {
        raw.push((Context::Menu, Key::Menu, Kind::Slot, "Menu".into()));
    }
    let mut taken = BTreeSet::new();
    raw.into_iter()
        .map(|(context, key, kind, base)| {
            let mut default_name = base.clone();
            let mut n = 2;
            while !taken.insert(default_name.clone()) {
                default_name = format!("{base}_{n}");
                n += 1;
            }
            let name = s
                .names
                .get(&default_name)
                .filter(|n| !n.trim().is_empty())
                .map_or_else(|| default_name.clone(), |n| clean(n));
            let on = s.enabled && context.on(s) && !s.off.contains(&default_name);
            Entry {
                context,
                key,
                kind,
                default_name,
                name,
                on,
            }
        })
        .collect()
}

/// Adds the standard's space, variables and material drivers to a built package (after the toggles and the avatar
/// setup). `swapped` are the `(mesh, material slot)` a toggle or cycler drives already: they get no driver (one
/// driver per value). Nothing when no entry is on.
pub fn add(
    built: &mut Built,
    config: &AvatarConfig,
    derived: &DerivedData,
    swapped: &BTreeSet<(String, usize)>,
) {
    let found = Found::of_built(built, derived);
    let list: Vec<Entry> = entries(&config.resonite.standard, &found)
        .into_iter()
        .filter(|e| e.on)
        .collect();
    if list.is_empty() {
        return;
    }
    let tree = &mut built.builder.tree;
    let root = tree.root();
    {
        let mut c = tree.component(root, "DynamicVariableSpace");
        c.value("SpaceName", SPACE)
            .value("OnlyDirectBinding", false);
        c.finish();
    }
    let material_vars: BTreeMap<Option<String>, String> = list
        .iter()
        .filter_map(|e| match &e.key {
            Key::Material(m) => Some((m.clone(), e.variable())),
            _ => None,
        })
        .collect();
    for e in &list {
        let (slot, target): (SlotId, String) = match &e.key {
            Key::Root => (root, tree.fields(root).id.clone()),
            Key::Name => {
                let name = tree.fields(root).name.clone();
                let mut c = tree.component(root, "DynamicField<string>");
                c.value("VariableName", e.variable())
                    .reference("TargetField", Some(&name))
                    .value("OverrideOnLink", false);
                c.finish();
                continue;
            }
            Key::Systems => {
                let s = tree.add_slot(root, SYSTEMS_SLOT);
                (s, tree.fields(s).id.clone())
            }
            Key::Material(m) => {
                let (Some(slot), Some(id)) = (built.material_slots.get(m), built.materials.get(m))
                else {
                    continue;
                };
                (*slot, id.clone())
            }
            Key::Renderer(mesh) => {
                let Some(m) = built.meshes.iter().find(|x| &x.name == mesh) else {
                    continue;
                };
                (m.slot, m.renderer.id.clone())
            }
            Key::Bone(bone) | Key::BodyNode { bone, .. } => {
                let Some(s) = built.bones.get(bone) else {
                    continue;
                };
                (*s, tree.fields(*s).id.clone())
            }
            Key::Menu => {
                let Some(s) = tree
                    .children(root)
                    .into_iter()
                    .find(|s| tree.name(*s) == super::toggles::MENU_SLOT)
                else {
                    continue;
                };
                (s, tree.fields(s).id.clone())
            }
        };
        let Some(ty) = e.kind.variable_type() else {
            continue;
        };
        let mut c = tree.component(slot, &ty);
        c.value("VariableName", e.variable())
            .reference("Reference", Some(&target))
            .value("OverrideOnLink", false);
        c.finish();
    }
    // the renderers' material slots follow the material variables
    let driver = format!("DynamicReferenceVariableDriver<{MATERIAL}>");
    for m in &built.meshes {
        let elements = m.renderer.elements("Materials").to_vec();
        for (i, (material, element)) in m.materials.iter().zip(&elements).enumerate() {
            if swapped.contains(&(m.name.clone(), i)) {
                continue;
            }
            let (Some(var), Some(id)) =
                (material_vars.get(material), built.materials.get(material))
            else {
                continue;
            };
            let mut c = tree.component(m.slot, &driver);
            c.value("VariableName", var.as_str())
                .reference("Target", Some(element))
                .reference("DefaultTarget", Some(id));
            c.finish();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found() -> Found {
        Found {
            materials: vec![None, Some("Skin".into()), Some("Skin!".into())],
            meshes: vec!["Body".into()],
            bones: vec!["Hips".into(), "Hand&L".into()],
            body_nodes: vec![("Hips".into(), "Hips".into())],
            menu: false,
        }
    }

    #[test]
    fn names_follow_the_standard_and_stay_unique() {
        let e = entries(&AvatarStandard::default(), &found());
        let names: Vec<&str> = e.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Root",
                "Name",
                "Systems",
                "Material.Default",
                "Material.Skin",
                "Material.Skin_",
                "Renderer.Body",
                "Bone.Hips",
                "Bone.Hand_L",
                "BodyNode.Hips",
            ]
        );
        assert_eq!(e[4].variable(), "Avatar/Material.Skin");
        assert!(e.iter().all(|e| e.on));
    }

    #[test]
    fn clashing_names_get_a_number() {
        let f = Found {
            materials: vec![Some("A/B".into()), Some("A?B".into())],
            ..Found::default()
        };
        let e = entries(&AvatarStandard::default(), &f);
        assert_eq!(e[3].name, "Material.A_B");
        assert_eq!(e[4].name, "Material.A_B_2");
    }

    #[test]
    fn switches_and_names_apply() {
        let mut s = AvatarStandard {
            bones: false,
            ..AvatarStandard::default()
        };
        s.off.insert("Root".into());
        s.names
            .insert("Material.Skin".into(), "Material.Fur/1".into());
        let e = entries(&s, &found());
        let get = |n: &str| e.iter().find(|e| e.default_name == n).unwrap();
        assert!(!get("Root").on);
        assert!(get("Name").on);
        assert!(!get("Bone.Hips").on);
        assert!(get("BodyNode.Hips").on);
        assert_eq!(get("Material.Skin").name, "Material.Fur_1");
        s.enabled = false;
        assert!(entries(&s, &found()).iter().all(|e| !e.on));
    }
}
