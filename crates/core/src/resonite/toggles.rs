//! Toggles and sliders of a package (task 023; doc/mapping.md, toggles and sliders), as in the reference package:
//!
//! ```text
//! Context menu      ContextMenuItemSource (the avatar's name) + ContextMenuSubmenu + RootContextMenuItem
//!   <group>         ContextMenuItemSource + ContextMenuSubmenu (a toggle's menu, `a/b` nests)
//!     <toggle>      ContextMenuItemSource + ValueField<bool> (the state) + ButtonToggle
//!     <slider>      ContextMenuItemSource + ValueField<float> + ButtonValueShift<float> (step, 0-1, wraps)
//! Toggle logic      per target: a driver and a ValueCopy from the state to the driver
//!                   mesh on / off: BooleanValueDriver<bool> on the mesh slot's Active
//!                   shape key: BooleanValueDriver<float> on a DynamicBlendShapeDriver value (by name)
//!                   slider: ValueCopy<float> straight to the DynamicBlendShapeDriver value
//! ```
//!
//! What gets built is worked out by [`resolve`] without the GLB, so the UI counts the menu items the same way
//! ([`menu_items`]). Only toggles built for Resonite ([`AvatarConfig::built_toggles`]); in a variant, actions on
//! removed meshes do nothing and actions on a mesh a clone replaces act on the clone; a toggle left with nothing
//! to do is not in the menu.

use std::collections::{BTreeMap, BTreeSet};

use super::bson::Value;
use super::record::SlotId;
use super::{Built, codes, color, warning};
use crate::config::{AvatarConfig, Platform, ToggleAction, Variant};
use crate::derived::{DerivedData, Severity, Subject, Warning};
use crate::targets::{ToggleRef, action_mesh};

/// One thing a menu item drives.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// The mesh slot's `Active`: `on` is whether it is shown while the toggle is on.
    Active { mesh: String, on: bool },
    /// A shape key, `off` / `on` its values.
    Key {
        mesh: String,
        key: String,
        off: f32,
        on: f32,
    },
    /// A shape key following a slider's value.
    SliderKey { mesh: String, key: String },
}

/// A menu item's kind and start state.
#[derive(Debug, Clone, PartialEq)]
pub enum ItemKind {
    Toggle { start: bool },
    Slider { start: f32, step: f32 },
}

/// One menu item.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub label: String,
    /// Submenu path, outermost first; empty = the top level.
    pub menu: Vec<String>,
    pub kind: ItemKind,
    pub targets: Vec<Target>,
}

/// What the meshes of a package look like, for [`resolve`].
pub trait Meshes {
    /// Whether the mesh (or clone) is in the package.
    fn has_mesh(&self, mesh: &str) -> bool;
    /// Whether the mesh has the shape key.
    fn has_key(&self, mesh: &str, key: &str) -> bool;
}

/// The menu items of the base avatar (`variant` none) or a variant, and what was left out (warnings).
pub fn resolve(
    config: &AvatarConfig,
    derived: &DerivedData,
    variant: Option<&Variant>,
    meshes: &dyn Meshes,
) -> (Vec<Item>, Vec<Warning>) {
    let mut items = Vec::new();
    let mut warnings = Vec::new();
    let mut driven_active = BTreeSet::new();
    let mut driven_keys = BTreeSet::new();
    for t in config.built_toggles(Platform::Resonite) {
        let start_on = config.starts_on(t, variant, Platform::Resonite);
        let label = toggle_label(&t);
        let toggle_warning = |code: &str, extra: &[(&str, &str)], severity: Severity| {
            let mut args = vec![("toggle", label.as_str())];
            args.extend_from_slice(extra);
            warning(severity, code, &args, None)
        };
        let mut targets = Vec::new();
        // a shape key target, checked: on the mesh, driven once
        let mut key_target = |targets: &mut Vec<Target>,
                              warnings: &mut Vec<Warning>,
                              mesh: String,
                              key: &str,
                              values: Option<(f32, f32)>| {
            if !meshes.has_key(&mesh, key) {
                let mut w = toggle_warning(
                    codes::KEY_MISSING,
                    &[("mesh", &mesh), ("key", key)],
                    Severity::Warning,
                );
                w.subject = Some(Subject::ShapeKey {
                    mesh: mesh.clone(),
                    key: key.to_owned(),
                });
                warnings.push(w);
                return;
            }
            if !driven_keys.insert((mesh.clone(), key.to_owned())) {
                warnings.push(toggle_warning(
                    codes::DRIVEN_TWICE,
                    &[("mesh", &mesh), ("target", key), ("kind", "key")],
                    Severity::Warning,
                ));
                return;
            }
            targets.push(match values {
                Some((off, on)) => Target::Key {
                    mesh,
                    key: key.to_owned(),
                    off,
                    on,
                },
                None => Target::SliderKey {
                    mesh,
                    key: key.to_owned(),
                },
            });
        };
        let kind = match t {
            ToggleRef::Toggle(toggle) => {
                if !toggle.exclusive_group.is_empty() {
                    warnings.push(toggle_warning(
                        codes::EXCLUSIVE_GROUP,
                        &[("group", &toggle.exclusive_group)],
                        Severity::Warning,
                    ));
                }
                for a in &toggle.actions {
                    if let ToggleAction::Material { mesh, .. } = a {
                        warnings.push(toggle_warning(
                            codes::MATERIAL_SWAP,
                            &[("mesh", mesh)],
                            Severity::Warning,
                        ));
                        continue;
                    }
                    for mesh in config.acted_on(action_mesh(a), variant) {
                        if !meshes.has_mesh(&mesh) {
                            continue;
                        }
                        match a {
                            ToggleAction::Mesh { on, .. } => {
                                if driven_active.insert(mesh.clone()) {
                                    targets.push(Target::Active { mesh, on: *on });
                                } else {
                                    let w = toggle_warning(
                                        codes::DRIVEN_TWICE,
                                        &[("mesh", &mesh), ("target", ""), ("kind", "mesh")],
                                        Severity::Warning,
                                    );
                                    warnings.push(w);
                                }
                            }
                            ToggleAction::ShapeKey {
                                key,
                                off_value,
                                on_value,
                                ..
                            } => key_target(
                                &mut targets,
                                &mut warnings,
                                mesh,
                                key,
                                Some((*off_value, *on_value)),
                            ),
                            ToggleAction::Material { .. } => {}
                        }
                    }
                }
                ItemKind::Toggle {
                    start: start_on.unwrap_or(false),
                }
            }
            ToggleRef::ShapeKey { mesh, key, toggle } => {
                for m in config.acted_on(mesh, variant) {
                    if meshes.has_mesh(&m) {
                        key_target(
                            &mut targets,
                            &mut warnings,
                            m,
                            key,
                            Some((toggle.off_value, toggle.on_value)),
                        );
                    }
                }
                ItemKind::Toggle {
                    start: start_on.unwrap_or(false),
                }
            }
            ToggleRef::Slider { mesh, key, slider } => {
                for m in config.acted_on(mesh, variant) {
                    if meshes.has_mesh(&m) {
                        key_target(&mut targets, &mut warnings, m, key, None);
                    }
                }
                ItemKind::Slider {
                    start: slider.default_value.clamp(0.0, 1.0),
                    step: if slider.resonite_step > 0.0 && slider.resonite_step <= 1.0 {
                        slider.resonite_step
                    } else {
                        0.1
                    },
                }
            }
        };
        if targets.is_empty() {
            continue;
        }
        items.push(Item {
            label,
            menu: menu_path(&t, derived),
            kind,
            targets,
        });
    }
    (items, warnings)
}

/// The label a menu item shows: the toggle's label, else (on a shape key) the key name without its
/// `_off` / `_on` / `_toggle` suffix.
fn toggle_label(t: &ToggleRef<'_>) -> String {
    let (label, key) = match t {
        ToggleRef::Toggle(t) => return t.label.clone(),
        ToggleRef::ShapeKey { key, toggle, .. } => (&toggle.label, *key),
        ToggleRef::Slider { key, slider, .. } => (&slider.label, *key),
    };
    if !label.trim().is_empty() {
        return label.clone();
    }
    let lower = key.to_lowercase();
    for suffix in ["_off", "_on", "_toggle"] {
        if lower.ends_with(suffix) && key.len() > suffix.len() {
            return key[..key.len() - suffix.len()].to_owned();
        }
    }
    key.to_owned()
}

/// The submenu path: the toggle's `menu` split at `/`, else (on a shape key) the key's Blender section.
fn menu_path(t: &ToggleRef<'_>, derived: &DerivedData) -> Vec<String> {
    let (menu, mesh, key) = match t {
        ToggleRef::Toggle(t) => (&t.menu, None, None),
        ToggleRef::ShapeKey {
            mesh, key, toggle, ..
        } => (&toggle.menu, Some(*mesh), Some(*key)),
        ToggleRef::Slider {
            mesh, key, slider, ..
        } => (&slider.menu, Some(*mesh), Some(*key)),
    };
    let menu = if menu.trim().is_empty() {
        let section = derived.model.as_ref().and_then(|m| {
            let mesh = m.meshes.iter().find(|x| Some(x.name.as_str()) == mesh)?;
            let k = mesh
                .shape_keys
                .iter()
                .find(|k| Some(k.name.as_str()) == key)?;
            k.section.clone()
        });
        section.unwrap_or_default()
    } else {
        menu.clone()
    };
    menu.split('/')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The meshes of a package as derived (for the UI): the exported meshes and clones minus what the variant (and
/// left-out toggles) remove; a clone has its source's shape keys.
pub struct DerivedMeshes<'a> {
    derived: &'a DerivedData,
    config: &'a AvatarConfig,
    removed: BTreeSet<String>,
}

impl<'a> DerivedMeshes<'a> {
    pub fn new(
        config: &'a AvatarConfig,
        derived: &'a DerivedData,
        variant: Option<&Variant>,
    ) -> Self {
        DerivedMeshes {
            derived,
            config,
            removed: config.removed_for(Platform::Resonite, variant),
        }
    }

    fn source(&self, mesh: &str) -> Option<&'a crate::derived::Mesh> {
        let name = self
            .config
            .clones
            .iter()
            .find(|c| c.name == mesh)
            .map_or(mesh, |c| c.source.as_str());
        let model = self.derived.model.as_ref()?;
        if self.config.excluded_meshes.iter().any(|m| m == name) {
            return None;
        }
        model.meshes.iter().find(|m| m.name == name)
    }
}

impl Meshes for DerivedMeshes<'_> {
    fn has_mesh(&self, mesh: &str) -> bool {
        !self.removed.contains(mesh) && self.source(mesh).is_some()
    }

    fn has_key(&self, mesh: &str, key: &str) -> bool {
        self.source(mesh)
            .is_some_and(|m| m.shape_keys.iter().any(|k| k.name == key && !k.separator))
    }
}

/// How many menu items (toggles and sliders, not counting submenus) the base avatar's or a variant's package
/// has.
pub fn menu_items(
    config: &AvatarConfig,
    derived: &DerivedData,
    variant: Option<&Variant>,
) -> usize {
    if !config.targets.has(Platform::Resonite) {
        return 0;
    }
    let meshes = DerivedMeshes::new(config, derived, variant);
    resolve(config, derived, variant, &meshes).0.len()
}

impl Meshes for Built {
    fn has_mesh(&self, mesh: &str) -> bool {
        self.meshes.iter().any(|m| m.name == mesh)
    }

    fn has_key(&self, mesh: &str, key: &str) -> bool {
        self.meshes
            .iter()
            .any(|m| m.name == mesh && m.blendshapes.iter().any(|k| k == key))
    }
}

const ROOT_COLOR: [f32; 4] = [0.37, 0.25, 0.9, 1.0];
const TOGGLE_COLOR: [f32; 4] = [0.2, 0.8, 0.3, 1.0];
const SLIDER_COLOR: [f32; 4] = [0.9, 0.6, 0.2, 1.0];

/// Adds the menu and the drivers of `items` to a built package; nothing when there are no items.
pub fn add(built: &mut Built, items: &[Item], menu_label: &str) {
    if items.is_empty() {
        return;
    }
    // one DynamicBlendShapeDriver per mesh with every key it drives, in first-use order
    let mut keys_per_mesh: Vec<(String, Vec<(String, f32)>)> = Vec::new();
    for it in items {
        for t in &it.targets {
            let (mesh, key, start) = match (t, &it.kind) {
                (Target::Key { mesh, key, off, on }, ItemKind::Toggle { start }) => {
                    (mesh, key, if *start { *on } else { *off })
                }
                (Target::SliderKey { mesh, key }, ItemKind::Slider { start, .. }) => {
                    (mesh, key, *start)
                }
                _ => continue,
            };
            match keys_per_mesh.iter_mut().find(|(m, _)| m == mesh) {
                Some((_, keys)) => keys.push((key.clone(), start)),
                None => keys_per_mesh.push((mesh.clone(), vec![(key.clone(), start)])),
            }
        }
    }
    // (mesh, key) -> the driver element's Value member
    let mut key_value: BTreeMap<(String, String), String> = BTreeMap::new();
    for (mesh, keys) in &keys_per_mesh {
        let Some(m) = built.meshes.iter().find(|m| &m.name == mesh) else {
            continue;
        };
        let weights = m.renderer.elements("BlendShapeWeights").to_vec();
        let (slot, renderer, shapes) = (m.slot, m.renderer.id.clone(), m.blendshapes.clone());
        let mut c = built
            .builder
            .tree
            .component(slot, "DynamicBlendShapeDriver");
        c.reference("Renderer", Some(&renderer));
        let elements = c.sync_list(
            "BlendShapes",
            keys.iter()
                .map(|(k, start)| {
                    let drive = shapes
                        .iter()
                        .position(|s| s == k)
                        .and_then(|i| weights.get(i))
                        .map(String::as_str);
                    vec![
                        ("BlendShapeName", Value::str(k.as_str())),
                        ("Value", Value::float(*start)),
                        ("_drive", Value::reference(drive)),
                    ]
                })
                .collect(),
        );
        c.reference("_lastRenderer", Some(&renderer));
        c.finish();
        for ((k, _), ids) in keys.iter().zip(elements) {
            if let Some((_, id)) = ids.into_iter().find(|(n, _)| n == "Value") {
                key_value.insert((mesh.clone(), k.clone()), id);
            }
        }
    }

    let tree = &mut built.builder.tree;
    let root = tree.root();
    let menu = tree.add_slot(root, "Context menu");
    let source = menu_source(tree, menu, menu_label, ROOT_COLOR);
    submenu(tree, menu);
    {
        let mut c = tree.component(menu, "RootContextMenuItem");
        c.value("OnlyForSide", Value::Null)
            .value("ExcludeOnTools", false)
            .value("ExcludePrimaryHand", false)
            .value("ExcludeSecondaryHand", false)
            .reference("Item", Some(&source));
        c.finish();
    }
    let logic = tree.add_slot(root, "Toggle logic");
    let mut groups: BTreeMap<Vec<String>, SlotId> = BTreeMap::new();
    for it in items {
        // the submenu slots, made on first use
        let mut parent = menu;
        for depth in 1..=it.menu.len() {
            let path = it.menu[..depth].to_vec();
            parent = match groups.get(&path) {
                Some(s) => *s,
                None => {
                    let s = tree.add_slot(parent, &it.menu[depth - 1]);
                    menu_source(tree, s, &it.menu[depth - 1], ROOT_COLOR);
                    submenu(tree, s);
                    groups.insert(path, s);
                    s
                }
            };
        }
        let slot = tree.add_slot(parent, &it.label);
        match &it.kind {
            ItemKind::Toggle { start } => {
                menu_source(tree, slot, &it.label, TOGGLE_COLOR);
                let state = {
                    let mut c = tree.component(slot, "ValueField<bool>");
                    c.value("Value", *start);
                    c.finish().member("Value").unwrap_or_default().to_owned()
                };
                {
                    let mut c = tree.component(slot, "ButtonToggle");
                    c.reference("TargetValue", Some(&state));
                    c.finish();
                }
                for t in &it.targets {
                    let driver_state = match t {
                        Target::Active { mesh, on } => {
                            let Some(m) = built.meshes.iter().find(|m| &m.name == mesh) else {
                                continue;
                            };
                            let active = tree.fields(m.slot).active.clone();
                            tree.set_active(m.slot, *start == *on);
                            let mut c = tree.component(logic, "BooleanValueDriver<bool>");
                            c.value("State", *start)
                                .reference("TargetField", Some(&active))
                                .value("FalseValue", !*on)
                                .value("TrueValue", *on);
                            c.finish().member("State").unwrap_or_default().to_owned()
                        }
                        Target::Key { mesh, key, off, on } => {
                            let Some(value) = key_value.get(&(mesh.clone(), key.clone())) else {
                                continue;
                            };
                            let mut c = tree.component(logic, "BooleanValueDriver<float>");
                            c.value("State", *start)
                                .reference("TargetField", Some(value))
                                .value("FalseValue", *off)
                                .value("TrueValue", *on);
                            c.finish().member("State").unwrap_or_default().to_owned()
                        }
                        Target::SliderKey { .. } => continue,
                    };
                    value_copy(tree, logic, "bool", &state, &driver_state);
                }
            }
            ItemKind::Slider { start, step } => {
                menu_source(tree, slot, &it.label, SLIDER_COLOR);
                let state = {
                    let mut c = tree.component(slot, "ValueField<float>");
                    c.value("Value", *start);
                    c.finish().member("Value").unwrap_or_default().to_owned()
                };
                {
                    let mut c = tree.component(slot, "ButtonValueShift<float>");
                    c.reference("TargetValue", Some(&state))
                        .value("Delta", *step)
                        .value("Min", 0.0f32)
                        .value("Max", 1.0f32)
                        .value("WrapAround", true)
                        .value("MaxIsExclusive", false);
                    c.finish();
                }
                for t in &it.targets {
                    if let Target::SliderKey { mesh, key } = t
                        && let Some(value) = key_value.get(&(mesh.clone(), key.clone()))
                    {
                        value_copy(tree, logic, "float", &state, value);
                    }
                }
            }
        }
    }
}

/// A `ContextMenuItemSource`; returns its ID.
fn menu_source(tree: &mut super::record::Tree, slot: SlotId, label: &str, c: [f32; 4]) -> String {
    let mut b = tree.component(slot, "ContextMenuItemSource");
    b.value("Label", label)
        .value("Color", color(c))
        .reference("Sprite", None)
        .value("ButtonEnabled", true)
        .value("AllowDrag", false)
        .value("CloseMenuOnPress", false)
        .delegate("Pressed")
        .delegate("Pressing")
        .delegate("Released");
    b.finish().id
}

/// A `ContextMenuSubmenu` listing the slot's children.
fn submenu(tree: &mut super::record::Tree, slot: SlotId) {
    let own = tree.fields(slot).id.clone();
    let mut c = tree.component(slot, "ContextMenuSubmenu");
    c.reference("ItemsRoot", Some(&own))
        .value("SearchWholeHierarchy", false)
        .value("DisableFlick", false)
        .value("SpeedOverride", Value::Null)
        .value("CounterClockwise", false)
        .value("KeepPosition", false)
        .value("Hidden", false);
    c.finish();
}

fn value_copy(tree: &mut super::record::Tree, slot: SlotId, ty: &str, source: &str, target: &str) {
    let mut c = tree.component(slot, &format!("ValueCopy<{ty}>"));
    c.reference("Source", Some(source))
        .reference("Target", Some(target))
        .value("WriteBack", false);
    c.finish();
}
