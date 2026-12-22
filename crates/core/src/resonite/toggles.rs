//! Toggles and sliders of a package (task 023; doc/mapping.md, toggles and sliders), as in the reference package:
//!
//! ```text
//! Context menu      ContextMenuItemSource (`menu.top`'s label and colour, else the avatar's name) +
//!                   ContextMenuSubmenu + RootContextMenuItem
//!   <group>         ContextMenuItemSource + ContextMenuSubmenu (a toggle's menu, `a/b` nests; colour and order
//!                   from `menu.submenus`; a menu with more buttons than `resonite.menuPageSize` is split into
//!                   pages "<menu> (1/n)")
//!     Back          first in every submenu: ContextMenuItemSource + ContextMenuSubmenu on the menu it came from
//!     <toggle>      ContextMenuItemSource + ButtonToggle on the state, and BooleanValueDriver<colorX> +
//!                   ValueCopy<bool>: the item is green while on, red while off
//!     <exclusive>   the same with ButtonValueSet<int> instead of ButtonToggle (sets the group to its index; one per group)
//!     <slider>      ContextMenuItemSource + ButtonValueShift<float> on the state (step, 0-1, wraps)
//!     <cycler>      ContextMenuItemSource + ButtonValueShift<int> on the option (1, wraps), and
//!                   ValueMultiplexer<string> on the label ("<label>: <option>") + ValueCopy<int>
//! Toggles           the slot picked for the toggle logic (`resonite.assets.toggles`, task 147); empty itself
//!   <menu>          a folder per submenu, empty: no pages, no Back
//!     <item>        what serves this item only: its state (ValueField<bool / float / int>), and per target a
//!                   driver and a ValueCopy from the state to the driver
//!                   mesh on / off: BooleanValueDriver<bool> on the mesh slot's Active
//!                   shape key: BooleanValueDriver<float> on a DynamicBlendShapeDriver value (by name)
//!                   material swap: AssetMultiplexer<Material> (own, swap) on the renderer's Materials element,
//!                   its Index from a BooleanValueDriver<int>
//!                   slider: ValueCopy<float> straight to the DynamicBlendShapeDriver value
//!                   cycler: per field a multiplexer with the value of each option, its Index copied from
//!                   the option (ValueCopy<int>): ValueMultiplexer<bool> on Active, ValueMultiplexer<float> on a
//!                   DynamicBlendShapeDriver value, AssetMultiplexer<Material> on a Materials element
//!                   takeover: see [`takeover_layer`]
//!                   in an exclusive group: a ValueEqualityDriver<int> (group == index) on its state and a
//!                   BooleanValueDriver<int> on its ButtonValueSet's SetValue (index, -1 while on: a second
//!                   press turns it off). In several: a ButtonValueSet and a ValueEqualityDriver per group, joined
//!                   by [`all_of`], the BooleanValueDriver<int> on the first group's ButtonValueSet only
//!     <group>       an exclusive group, in the deepest folder all its items share: only ValueField<int> (index of
//!                   the item that is on, -1 none)
//! ```
//!
//! What gets built is worked out by [`resolve`] without the GLB, so the UI counts the menu items the same way
//! ([`menu_items`]). Only toggles built for Resonite ([`AvatarConfig::built_toggles`]); in a variant, actions on
//! removed meshes do nothing and actions on a mesh a clone replaces act on the clone; a toggle left with nothing
//! to do is not in the menu.

use std::collections::{BTreeMap, BTreeSet};

use super::bson::Value;
use super::record::SlotId;
use super::{Built, assets, codes, color, warning};
use crate::config::{AvatarConfig, MenuConfig, Platform, SlotPick, ToggleAction, Variant};
use crate::derived::{DerivedData, Severity, Subject, Warning};
use crate::targets::{CyclerField, Take, ToggleRef, action_mesh};

/// The context menu's slot under the root.
pub const MENU_SLOT: &str = "Context menu";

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
    /// Material slot `slot` shows `material` while the toggle is on, its own material while off.
    Material {
        mesh: String,
        slot: usize,
        material: String,
    },
    /// A cycler's mesh: shown or not per option; `None` keeps the mesh's start state.
    CyclerActive {
        mesh: String,
        shown: Vec<Option<bool>>,
    },
    /// A cycler's shape key: its value per option.
    CyclerKey {
        mesh: String,
        key: String,
        values: Vec<f32>,
    },
    /// A cycler's material slot: the material per option; `None` is the slot's own.
    CyclerMaterial {
        mesh: String,
        slot: usize,
        materials: Vec<Option<String>>,
    },
    /// A takeover's toggle (by label), forced on or off while the takeover is on.
    TakeToggle { toggle: String, on: bool },
    /// A takeover's mesh, shown or hidden while the takeover is on.
    TakeActive { mesh: String, shown: bool },
    /// A takeover's shape key, at `value` while the takeover is on.
    TakeKey {
        mesh: String,
        key: String,
        value: f32,
    },
    /// A takeover's material slot, showing `material` while the takeover is on.
    TakeMaterial {
        mesh: String,
        slot: usize,
        material: String,
    },
}

/// A menu item's kind and start state.
#[derive(Debug, Clone, PartialEq)]
pub enum ItemKind {
    Toggle {
        start: bool,
    },
    Slider {
        start: f32,
        step: f32,
    },
    /// A cycler: its options' names and the one it starts with.
    Cycler {
        start: usize,
        options: Vec<String>,
    },
    /// A takeover: its start state and its place in the takeovers' order (0 the highest, wins over the others).
    Takeover {
        start: bool,
        rank: usize,
    },
}

/// One menu item.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub label: String,
    /// Submenu path, outermost first; empty = the top level.
    pub menu: Vec<String>,
    pub kind: ItemKind,
    pub targets: Vec<Target>,
    /// Exclusive groups: turning this item on turns off every other item that shares one.
    pub groups: Vec<String>,
}

/// What the meshes of a package look like, for [`resolve`].
pub trait Meshes {
    /// Whether the mesh (or clone) is in the package.
    fn has_mesh(&self, mesh: &str) -> bool;
    /// Whether the mesh has the shape key.
    fn has_key(&self, mesh: &str, key: &str) -> bool;
    /// How many material slots the mesh has.
    fn material_slots(&self, mesh: &str) -> usize;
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
    let mut driven_materials = BTreeSet::new();
    let model_materials: BTreeSet<&str> = derived
        .model
        .as_ref()
        .map(|m| m.materials.iter().map(|x| x.name.as_str()).collect())
        .unwrap_or_default();
    let rank = config.takeover_rank();
    for t in config.built_toggles(Platform::Resonite) {
        let start_on = config.starts_on(t, variant, Platform::Resonite);
        let label = toggle_label(&t);
        let toggle_warning = |code: &str, extra: &[(&str, &str)], severity: Severity| {
            let mut args = vec![("toggle", label.as_str())];
            args.extend_from_slice(extra);
            warning(severity, code, &args, None)
        };
        let mut targets = Vec::new();
        // whether a shape key may be driven: on the mesh, not driven yet (warnings when not)
        let mut key_free = |warnings: &mut Vec<Warning>, mesh: &str, key: &str| -> bool {
            if !meshes.has_key(mesh, key) {
                let mut w = toggle_warning(
                    codes::KEY_MISSING,
                    &[("mesh", mesh), ("key", key)],
                    Severity::Warning,
                );
                w.subject = Some(Subject::ShapeKey {
                    mesh: mesh.to_owned(),
                    key: key.to_owned(),
                });
                warnings.push(w);
                return false;
            }
            if !driven_keys.insert((mesh.to_owned(), key.to_owned())) {
                warnings.push(toggle_warning(
                    codes::DRIVEN_TWICE,
                    &[("mesh", mesh), ("target", key), ("kind", "key")],
                    Severity::Warning,
                ));
                return false;
            }
            true
        };
        // a toggle's (off / on values) or a slider's (`None`) shape key target, checked
        let mut key_target = |targets: &mut Vec<Target>,
                              warnings: &mut Vec<Warning>,
                              mesh: String,
                              key: &str,
                              values: Option<(f32, f32)>| {
            if !key_free(warnings, &mesh, key) {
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
        let mut groups = Vec::new();
        let kind = match t {
            ToggleRef::Toggle(toggle) => {
                groups = toggle
                    .exclusive_groups()
                    .into_iter()
                    .map(str::to_owned)
                    .collect();
                for a in &toggle.actions {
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
                            ToggleAction::Material { slot, material, .. } => {
                                let slot_no = slot.to_string();
                                let slot = *slot as usize;
                                if slot >= meshes.material_slots(&mesh)
                                    || !model_materials.contains(material.as_str())
                                {
                                    warnings.push(toggle_warning(
                                        codes::MATERIAL_SWAP,
                                        &[
                                            ("mesh", &mesh),
                                            ("slot", &slot_no),
                                            ("material", material),
                                        ],
                                        Severity::Warning,
                                    ));
                                } else if !driven_materials.insert((mesh.clone(), slot)) {
                                    warnings.push(toggle_warning(
                                        codes::DRIVEN_TWICE,
                                        &[
                                            ("mesh", &mesh),
                                            ("target", &slot_no),
                                            ("kind", "material"),
                                        ],
                                        Severity::Warning,
                                    ));
                                } else {
                                    targets.push(Target::Material {
                                        mesh,
                                        slot,
                                        material: material.clone(),
                                    });
                                }
                            }
                        }
                    }
                }
                ItemKind::Toggle {
                    start: start_on.unwrap_or(false),
                }
            }
            ToggleRef::Cycler(t) => {
                for f in config.cycler_fields(t, variant) {
                    match f {
                        CyclerField::Mesh { mesh, shown } => {
                            if !meshes.has_mesh(&mesh) {
                                continue;
                            }
                            if driven_active.insert(mesh.clone()) {
                                targets.push(Target::CyclerActive { mesh, shown });
                            } else {
                                warnings.push(toggle_warning(
                                    codes::DRIVEN_TWICE,
                                    &[("mesh", &mesh), ("target", ""), ("kind", "mesh")],
                                    Severity::Warning,
                                ));
                            }
                        }
                        CyclerField::Key { mesh, key, values } => {
                            if !meshes.has_mesh(&mesh) {
                                continue;
                            }
                            if key_free(&mut warnings, &mesh, &key) {
                                targets.push(Target::CyclerKey { mesh, key, values });
                            }
                        }
                        CyclerField::Material {
                            mesh,
                            slot,
                            mut materials,
                        } => {
                            if !meshes.has_mesh(&mesh) {
                                continue;
                            }
                            let slot_no = slot.to_string();
                            let slot = slot as usize;
                            if slot >= meshes.material_slots(&mesh) {
                                for m in materials.iter().flatten() {
                                    warnings.push(toggle_warning(
                                        codes::MATERIAL_SWAP,
                                        &[("mesh", &mesh), ("slot", &slot_no), ("material", m)],
                                        Severity::Warning,
                                    ));
                                }
                                continue;
                            }
                            // a material the model doesn't have: that option keeps the slot's own
                            for m in &mut materials {
                                if let Some(name) = m
                                    && !model_materials.contains(name.as_str())
                                {
                                    warnings.push(toggle_warning(
                                        codes::MATERIAL_SWAP,
                                        &[("mesh", &mesh), ("slot", &slot_no), ("material", name)],
                                        Severity::Warning,
                                    ));
                                    *m = None;
                                }
                            }
                            if materials.iter().all(Option::is_none) {
                                continue;
                            }
                            if driven_materials.insert((mesh.clone(), slot)) {
                                targets.push(Target::CyclerMaterial {
                                    mesh,
                                    slot,
                                    materials,
                                });
                            } else {
                                warnings.push(toggle_warning(
                                    codes::DRIVEN_TWICE,
                                    &[("mesh", &mesh), ("target", &slot_no), ("kind", "material")],
                                    Severity::Warning,
                                ));
                            }
                        }
                    }
                }
                ItemKind::Cycler {
                    start: t.start(),
                    options: t.options.iter().map(|o| o.name.clone()).collect(),
                }
            }
            // a takeover claims nothing: it sits in front of whatever drives the field (doc/mapping.md, takeovers)
            ToggleRef::Takeover(tk) => {
                for take in config.takes(tk, variant) {
                    match take {
                        Take::Toggle { toggle, on } => {
                            targets.push(Target::TakeToggle { toggle, on })
                        }
                        Take::Mesh { mesh, shown } => {
                            if meshes.has_mesh(&mesh) {
                                targets.push(Target::TakeActive { mesh, shown });
                            }
                        }
                        Take::Key { mesh, key, value } => {
                            if !meshes.has_mesh(&mesh) {
                                continue;
                            }
                            if meshes.has_key(&mesh, &key) {
                                targets.push(Target::TakeKey { mesh, key, value });
                            } else {
                                let mut w = toggle_warning(
                                    codes::KEY_MISSING,
                                    &[("mesh", &mesh), ("key", &key)],
                                    Severity::Warning,
                                );
                                w.subject = Some(Subject::ShapeKey { mesh, key });
                                warnings.push(w);
                            }
                        }
                        Take::Material {
                            mesh,
                            slot,
                            material: Some(material),
                        } => {
                            if !meshes.has_mesh(&mesh) {
                                continue;
                            }
                            let slot_no = slot.to_string();
                            let slot = slot as usize;
                            if slot >= meshes.material_slots(&mesh)
                                || !model_materials.contains(material.as_str())
                            {
                                warnings.push(toggle_warning(
                                    codes::MATERIAL_SWAP,
                                    &[("mesh", &mesh), ("slot", &slot_no), ("material", &material)],
                                    Severity::Warning,
                                ));
                            } else {
                                targets.push(Target::TakeMaterial {
                                    mesh,
                                    slot,
                                    material,
                                });
                            }
                        }
                        Take::Material { material: None, .. } => {}
                    }
                }
                ItemKind::Takeover {
                    start: start_on.unwrap_or(false),
                    rank: rank
                        .iter()
                        .position(|x| std::ptr::eq(*x, tk))
                        .unwrap_or(usize::MAX),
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
            menu: crate::menu::toggle_menu(&t, derived),
            kind,
            targets,
            groups,
        });
    }
    // a takeover's toggle that is not in the menu has nothing to force; a takeover left with nothing is not either
    let toggle_items: BTreeSet<String> = items
        .iter()
        .filter(|it| matches!(it.kind, ItemKind::Toggle { .. }))
        .map(|it| it.label.clone())
        .collect();
    for it in &mut items {
        if matches!(it.kind, ItemKind::Takeover { .. }) {
            it.targets.retain(
                |t| !matches!(t, Target::TakeToggle { toggle, .. } if !toggle_items.contains(toggle)),
            );
        }
    }
    items.retain(|it| !it.targets.is_empty());
    (items, warnings)
}

/// The label a menu item shows: the toggle's label, else (a slider without one) the key name.
pub fn toggle_label(t: &ToggleRef<'_>) -> String {
    match t {
        ToggleRef::Toggle(t) | ToggleRef::Cycler(t) | ToggleRef::Takeover(t) => t.label.clone(),
        ToggleRef::Slider { key, slider, .. } if slider.label.trim().is_empty() => {
            (*key).to_owned()
        }
        ToggleRef::Slider { slider, .. } => slider.label.clone(),
    }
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

    fn material_slots(&self, mesh: &str) -> usize {
        self.source(mesh).map_or(0, |m| m.material_slots.len())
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

    fn material_slots(&self, mesh: &str) -> usize {
        self.meshes
            .iter()
            .find(|m| m.name == mesh)
            .map_or(0, |m| m.materials.len())
    }
}

const ROOT_COLOR: [f32; 4] = [0.37, 0.25, 0.9, 1.0];
const SLIDER_COLOR: [f32; 4] = [0.9, 0.6, 0.2, 1.0];
/// A cycler's item colour (it has no on / off state).
const CYCLER_COLOR: [f32; 4] = [0.2, 0.6, 0.9, 1.0];
/// A toggle's item colour while it is off / on.
const OFF_COLOR: [f32; 4] = [0.8, 0.2, 0.2, 1.0];
const ON_COLOR: [f32; 4] = [0.2, 0.8, 0.3, 1.0];
/// The back button's colour and label (as on the user's own avatar menus).
const BACK_COLOR: [f32; 4] = [1.0, 0.5, 0.0, 1.0];
pub const BACK_LABEL: &str = "Back";

/// A menu entry: an item (index into the items) or a submenu (its button's label and colour, its entries).
enum Entry {
    Item(usize),
    Menu(String, [f32; 4], Vec<Entry>),
}

/// A menu colour from the config (`#rrggbb`), else `default`.
fn menu_color(color: &str, default: [f32; 4]) -> [f32; 4] {
    crate::config::parse_rgb(color).map_or(default, |[r, g, b]| {
        [
            f32::from(r) / 255.0,
            f32::from(g) / 255.0,
            f32::from(b) / 255.0,
            1.0,
        ]
    })
}

/// The menu tree of `items`. In every menu the submenus `menu.submenus` lists come first, in its order, then the
/// other submenus and the items in first-use order; a submenu takes its colour from its entry there.
fn menu_tree(items: &[Item], menu: &MenuConfig) -> Vec<Entry> {
    /// A menu while it is built: its own path, its entries (submenus by their index in `menus`).
    enum Raw {
        Item(usize),
        Menu(usize),
    }
    let mut menus: Vec<(Vec<String>, Vec<Raw>)> = vec![(Vec::new(), Vec::new())];
    for (i, it) in items.iter().enumerate() {
        let mut at = 0;
        for n in 1..=it.menu.len() {
            let path = &it.menu[..n];
            at = match menus.iter().position(|(p, _)| p.as_slice() == path) {
                Some(m) => m,
                None => {
                    menus.push((path.to_vec(), Vec::new()));
                    let m = menus.len() - 1;
                    menus[at].1.push(Raw::Menu(m));
                    m
                }
            };
        }
        menus[at].1.push(Raw::Item(i));
    }
    fn build(menus: &mut Vec<(Vec<String>, Vec<Raw>)>, at: usize, menu: &MenuConfig) -> Vec<Entry> {
        let raw = std::mem::take(&mut menus[at].1);
        let paths: Vec<Vec<String>> = raw
            .iter()
            .map(|r| match r {
                Raw::Menu(m) => menus[*m].0.clone(),
                Raw::Item(_) => Vec::new(),
            })
            .collect();
        // items sort with the unlisted submenus (an empty path is never listed)
        let order = crate::menu::submenu_order(menu, &paths);
        order
            .into_iter()
            .map(|k| match raw[k] {
                Raw::Item(i) => Entry::Item(i),
                Raw::Menu(m) => {
                    let path = menus[m].0.clone();
                    let color = crate::menu::submenu(menu, &path)
                        .map_or(ROOT_COLOR, |(_, s)| menu_color(&s.color, ROOT_COLOR));
                    let name = path.last().cloned().unwrap_or_default();
                    Entry::Menu(name, color, build(menus, m, menu))
                }
            })
            .collect()
    }
    build(&mut menus, 0, menu)
}

/// Splits a list that doesn't fit `fits` buttons into pages "<label> (k/n)" (in the menu's colour), each a
/// submenu of `page` entries (its back button takes the rest of the page), again as long as the pages don't fit.
fn paged(
    entries: Vec<Entry>,
    label: &str,
    color: [f32; 4],
    fits: usize,
    page: usize,
) -> Vec<Entry> {
    if entries.len() <= fits {
        return entries;
    }
    let mut pages: Vec<Vec<Entry>> = Vec::new();
    for e in entries {
        match pages.last_mut() {
            Some(p) if p.len() < page => p.push(e),
            _ => pages.push(vec![e]),
        }
    }
    let n = pages.len();
    let pages = pages
        .into_iter()
        .enumerate()
        .map(|(k, p)| Entry::Menu(format!("{label} ({}/{n})", k + 1), color, p))
        .collect();
    paged(pages, label, color, fits, page)
}

/// What [`emit`] lays out the menu with.
struct MenuLayout<'a> {
    /// Most buttons per menu, the back button included.
    size: usize,
    items: &'a [Item],
    /// Item index -> its slot, filled by [`emit`].
    slots: BTreeMap<usize, SlotId>,
}

/// Makes the menu slots under `parent`: a back button to `back` first (in a submenu), then submenus and item
/// slots in order; records each item's slot.
#[allow(clippy::too_many_arguments)]
fn emit(
    tree: &mut super::record::Tree,
    parent: SlotId,
    entries: Vec<Entry>,
    label: &str,
    color: [f32; 4],
    back: Option<SlotId>,
    layout: &mut MenuLayout<'_>,
) {
    let size = layout.size;
    if let Some(back) = back {
        let s = tree.add_slot(parent, BACK_LABEL);
        menu_source(tree, s, BACK_LABEL, BACK_COLOR);
        let target = tree.fields(back).id.clone();
        submenu_of(tree, s, &target);
    }
    let fits = if back.is_some() { size - 1 } else { size };
    for e in paged(entries, label, color, fits, size - 1) {
        match e {
            Entry::Item(i) => {
                let s = tree.add_slot(parent, &layout.items[i].label);
                layout.slots.insert(i, s);
            }
            Entry::Menu(name, color, children) => {
                let s = tree.add_slot(parent, &name);
                menu_source(tree, s, &name, color);
                submenu(tree, s);
                emit(tree, s, children, &name, color, Some(parent), layout);
            }
        }
    }
}

/// The slots of the toggle logic: what serves one item is on the item's slot, what a group's items share on the
/// group's. Found by index and group, never by name (labels can be equal).
struct LogicSlots {
    /// Item index -> its slot, in the folder of its own menu (whatever its group).
    items: BTreeMap<usize, SlotId>,
    /// Exclusive group -> its slot, in the deepest folder all its items share.
    groups: BTreeMap<String, SlotId>,
}

/// Makes the slots of the toggle logic under `base`: the folders and items as first used, then the groups.
fn logic_slots(tree: &mut super::record::Tree, base: SlotId, items: &[Item]) -> LogicSlots {
    // menu path -> its folder; the top level is `base` itself
    let mut folders: BTreeMap<&[String], SlotId> = BTreeMap::from([(&[][..], base)]);
    let mut slots = LogicSlots {
        items: BTreeMap::new(),
        groups: BTreeMap::new(),
    };
    // each group's shared menu path, in first-use order
    let mut groups: Vec<(&str, &[String])> = Vec::new();
    for (i, it) in items.iter().enumerate() {
        let mut at = base;
        for n in 1..=it.menu.len() {
            at = *folders
                .entry(&it.menu[..n])
                .or_insert_with(|| tree.add_item(at, &it.menu[n - 1]));
        }
        slots.items.insert(i, tree.add_item(at, &it.label));
        for g in &it.groups {
            match groups.iter_mut().find(|(name, _)| name == g) {
                Some((_, path)) => {
                    let shared = path.iter().zip(&it.menu).take_while(|(a, b)| a == b);
                    *path = &path[..shared.count()];
                }
                None => groups.push((g, &it.menu)),
            }
        }
    }
    for (g, path) in groups {
        let slot = tree.add_item(folders[path], g);
        slots.groups.insert(g.to_owned(), slot);
    }
    slots
}

/// What the menu looks like: the top menu's name and colour, the submenus' colours and order
/// (doc/mapping.md, menus); and where the logic behind it goes.
pub struct MenuStyle<'a> {
    /// The top menu's button label ([`crate::menu::top_label`]).
    pub label: String,
    pub menu: &'a MenuConfig,
    /// Most buttons one menu shows, its back button included (`resonite.menuPageSize`).
    pub page_size: usize,
    /// The slot picked for the toggle logic (`resonite.assets.toggles`).
    pub logic: &'a SlotPick,
}

impl<'a> MenuStyle<'a> {
    pub fn of(config: &'a AvatarConfig) -> Self {
        MenuStyle {
            label: crate::menu::top_label(config),
            menu: &config.menu,
            page_size: config.resonite.page_size(),
            logic: &config.resonite.assets.toggles,
        }
    }
}

/// The Resonite warning about menu icons, when the menu of `items` would show one: icons are not built yet (no
/// sprite type in the reference package, doc/mapping.md, menus).
pub fn icon_warning(items: &[Item], style: &MenuStyle<'_>) -> Option<Warning> {
    if items.is_empty() {
        return None;
    }
    let mut menus = Vec::new();
    if !style.menu.top.icon.trim().is_empty() {
        menus.push(style.label.clone());
    }
    for s in &style.menu.submenus {
        let path = crate::menu::split_path(&s.path);
        if !s.icon.trim().is_empty()
            && !path.is_empty()
            && items.iter().any(|it| it.menu.starts_with(&path))
        {
            menus.push(path.join("/"));
        }
    }
    if menus.is_empty() {
        return None;
    }
    Some(warning(
        Severity::Info,
        codes::MENU_ICON,
        &[("menus", &menus.join(", "))],
        None,
    ))
}

/// Adds the menu and the drivers of `items` to a built package; nothing when there are no items. Every material
/// a swap shows must be in `built.materials`.
pub fn add(built: &mut Built, items: &[Item], style: &MenuStyle<'_>) {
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
                (Target::CyclerKey { mesh, key, values }, ItemKind::Cycler { start, .. }) => {
                    (mesh, key, values.get(*start).copied().unwrap_or_default())
                }
                _ => continue,
            };
            match keys_per_mesh.iter_mut().find(|(m, _)| m == mesh) {
                Some((_, keys)) => keys.push((key.clone(), start)),
                None => keys_per_mesh.push((mesh.clone(), vec![(key.clone(), start)])),
            }
        }
    }
    // a key only takeovers take gets a driver entry too, starting at the weight the renderer has
    for it in items {
        for t in &it.targets {
            let Target::TakeKey { mesh, key, .. } = t else {
                continue;
            };
            if keys_per_mesh
                .iter()
                .any(|(m, keys)| m == mesh && keys.iter().any(|(k, _)| k == key))
            {
                continue;
            }
            let start = built
                .meshes
                .iter()
                .find(|m| &m.name == mesh)
                .and_then(|m| {
                    let i = m.blendshapes.iter().position(|s| s == key)?;
                    let w = m.renderer.elements("BlendShapeWeights").get(i)?;
                    match built.builder.tree.value(w)? {
                        Value::Double(v) => Some(*v as f32),
                        _ => None,
                    }
                })
                .unwrap_or_default();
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
        // the renderer's weight starts where the driver puts it, so the package shows the start state as it is
        for (k, start) in keys {
            if let Some(w) = shapes
                .iter()
                .position(|s| s == k)
                .and_then(|i| weights.get(i))
            {
                built.builder.tree.set_value(w, Value::float(*start));
            }
        }
        for ((k, _), ids) in keys.iter().zip(elements) {
            if let Some((_, id)) = ids.into_iter().find(|(n, _)| n == "Value") {
                key_value.insert((mesh.clone(), k.clone()), id);
            }
        }
    }

    let tree = &mut built.builder.tree;
    let root = tree.root();
    let menu = tree.add_slot(root, MENU_SLOT);
    let top_color = menu_color(&style.menu.top.color, ROOT_COLOR);
    let source = menu_source(tree, menu, &style.label, top_color);
    let menu_color = source.member("Color").map(str::to_owned);
    let source = source.id;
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
    let (base, w) = assets::slot(tree, &built.bones, assets::Kind::Toggles, style.logic);
    built.warnings.extend(w);
    let logic_slots = logic_slots(tree, base, items);
    let mut layout = MenuLayout {
        size: style.page_size.max(3),
        items,
        slots: BTreeMap::new(),
    };
    emit(
        tree,
        menu,
        menu_tree(items, style.menu),
        &style.label,
        top_color,
        None,
        &mut layout,
    );
    let item_slots = layout.slots;

    // exclusive groups in first-use order, each with its members (a member's index is its place there)
    let mut members: Vec<(&str, Vec<usize>)> = Vec::new();
    for (i, it) in items.iter().enumerate() {
        for g in &it.groups {
            match members.iter_mut().find(|(name, _)| name == g) {
                Some((_, m)) => m.push(i),
                None => members.push((g, vec![i])),
            }
        }
    }
    // item -> per group it is in the group's index field and its own index there
    let mut item_groups: BTreeMap<usize, Vec<(String, i32)>> = BTreeMap::new();
    for (g, members) in &members {
        let on = members
            .iter()
            .position(|i| matches!(items[*i].kind, ItemKind::Toggle { start: true }))
            .map_or(-1, |at| at as i32);
        let field = value_field(tree, logic_slots.groups[*g], "int", on);
        for (at, i) in members.iter().enumerate() {
            let own = item_groups.entry(*i).or_default();
            own.push((field.clone(), at as i32));
        }
    }

    // every item's state, first on its logic slot
    let states: BTreeMap<usize, String> = items
        .iter()
        .enumerate()
        .map(|(i, it)| {
            let (ty, v) = match it.kind {
                ItemKind::Toggle { start } | ItemKind::Takeover { start, .. } => {
                    ("bool", Value::from(start))
                }
                ItemKind::Slider { start, .. } => ("float", Value::float(start)),
                ItemKind::Cycler { start, .. } => ("int", Value::from(start as i32)),
            };
            (i, value_field(tree, logic_slots.items[&i], ty, v))
        })
        .collect();

    let layer = takeover_layer(built, items, &item_slots, &logic_slots, &states, &key_value);
    let tree = &mut built.builder.tree;
    let redirect = |id: &str| -> String {
        layer
            .redirect
            .get(id)
            .cloned()
            .unwrap_or_else(|| id.to_owned())
    };

    for (i, it) in items.iter().enumerate() {
        // the button's slot and the logic's
        let slot = item_slots[&i];
        let logic = logic_slots.items[&i];
        let state = states[&i].as_str();
        match &it.kind {
            ItemKind::Takeover { .. } => {}
            ItemKind::Toggle { start } => {
                // the targets follow the toggle's state, or the state a takeover forces while it is on
                let forced = layer.forced.get(it.label.as_str());
                let target_start = forced.map_or(*start, |f| f.start);
                let item_color = menu_source(
                    tree,
                    slot,
                    &it.label,
                    if *start { ON_COLOR } else { OFF_COLOR },
                )
                .member("Color")
                .unwrap_or_default()
                .to_owned();
                let groups = item_groups.remove(&i).unwrap_or_default();
                // a press points every group at the item; while it is on, the first group at none instead, which is
                // enough to turn it off
                let mut set_value = None;
                for (n, (field, index)) in groups.iter().enumerate() {
                    let mut c = tree.component(slot, "ButtonValueSet<int>");
                    c.reference("TargetValue", Some(field))
                        .value("SetValue", if *start && n == 0 { -1 } else { *index });
                    let ids = c.finish();
                    if n == 0 {
                        set_value = ids.member("SetValue").map(str::to_owned);
                    }
                }
                if groups.is_empty() {
                    let mut c = tree.component(slot, "ButtonToggle");
                    c.reference("TargetValue", Some(state));
                    c.finish();
                }
                // green while on, red while off
                let color_state = {
                    let mut c = tree.component(slot, "BooleanValueDriver<colorX>");
                    c.value("State", *start)
                        .reference("TargetField", Some(&item_color))
                        .value("FalseValue", color(OFF_COLOR))
                        .value("TrueValue", color(ON_COLOR));
                    c.finish().member("State").unwrap_or_default().to_owned()
                };
                value_copy(tree, slot, "bool", state, &color_state);
                if let (Some((_, index)), Some(set_value)) = (groups.first(), &set_value) {
                    // on while every group points at it: each group's comparison drives one input of the chain
                    let inputs = all_of(tree, logic, state, groups.len(), *start);
                    for ((field, index), input) in groups.iter().zip(&inputs) {
                        let mut c = tree.component(logic, "ValueEqualityDriver<int>");
                        c.reference("TargetValue", Some(field))
                            .value("Reference", *index)
                            .reference("Target", Some(input))
                            .value("Invert", false)
                            .value("UseApproximateComparison", true);
                        c.finish();
                    }
                    let set_state = {
                        let mut c = tree.component(logic, "BooleanValueDriver<int>");
                        c.value("State", *start)
                            .reference("TargetField", Some(set_value))
                            .value("FalseValue", *index)
                            .value("TrueValue", -1);
                        c.finish().member("State").unwrap_or_default().to_owned()
                    };
                    value_copy(tree, logic, "bool", state, &set_state);
                }
                if let Some(f) = forced {
                    value_copy(tree, logic, "bool", state, &f.own);
                }
                let start = &target_start;
                let follows = forced.map_or(state, |f| f.effective.as_str());
                for t in &it.targets {
                    let driver_state = match t {
                        Target::Active { mesh, on } => {
                            let Some(m) = built.meshes.iter().find(|m| &m.name == mesh) else {
                                continue;
                            };
                            let active = redirect(&tree.fields(m.slot).active);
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
                            let value = redirect(value);
                            let mut c = tree.component(logic, "BooleanValueDriver<float>");
                            c.value("State", *start)
                                .reference("TargetField", Some(&value))
                                .value("FalseValue", *off)
                                .value("TrueValue", *on);
                            c.finish().member("State").unwrap_or_default().to_owned()
                        }
                        Target::Material {
                            mesh,
                            slot: index,
                            material,
                        } => {
                            let Some(m) = built.meshes.iter().find(|m| &m.name == mesh) else {
                                continue;
                            };
                            let (Some(element), Some(own), Some(swap)) = (
                                m.renderer.elements("Materials").get(*index),
                                m.materials.get(*index).and_then(|n| built.materials.get(n)),
                                built.materials.get(&Some(material.clone())),
                            ) else {
                                continue;
                            };
                            let element = redirect(element);
                            let index_member = {
                                let mut c = tree.component(
                                    logic,
                                    "AssetMultiplexer<[FrooxEngine]FrooxEngine.Material>",
                                );
                                c.reference("Target", Some(&element))
                                    .value("Index", i32::from(*start))
                                    .list(
                                        "Assets",
                                        vec![
                                            Value::reference(Some(own)),
                                            Value::reference(Some(swap)),
                                        ],
                                    );
                                c.finish().member("Index").unwrap_or_default().to_owned()
                            };
                            let mut c = tree.component(logic, "BooleanValueDriver<int>");
                            c.value("State", *start)
                                .reference("TargetField", Some(&index_member))
                                .value("FalseValue", 0)
                                .value("TrueValue", 1);
                            c.finish().member("State").unwrap_or_default().to_owned()
                        }
                        _ => continue,
                    };
                    value_copy(tree, logic, "bool", follows, &driver_state);
                }
            }
            ItemKind::Slider { step, .. } => {
                menu_source(tree, slot, &it.label, SLIDER_COLOR);
                {
                    let mut c = tree.component(slot, "ButtonValueShift<float>");
                    c.reference("TargetValue", Some(state))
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
                        value_copy(tree, logic, "float", state, &redirect(value));
                    }
                }
            }
            ItemKind::Cycler { start, options } => {
                let start = *start;
                let texts: Vec<String> =
                    options.iter().map(|o| cycler_text(&it.label, o)).collect();
                let label = menu_source(
                    tree,
                    slot,
                    texts.get(start).map_or(it.label.as_str(), String::as_str),
                    CYCLER_COLOR,
                )
                .member("Label")
                .unwrap_or_default()
                .to_owned();
                {
                    let mut c = tree.component(slot, "ButtonValueShift<int>");
                    c.reference("TargetValue", Some(state))
                        .value("Delta", 1)
                        .value("Min", 0)
                        .value("Max", options.len().saturating_sub(1) as i32)
                        .value("WrapAround", true)
                        .value("MaxIsExclusive", false);
                    c.finish();
                }
                // the label names the current option
                let index = multiplexer(
                    tree,
                    slot,
                    "ValueMultiplexer<string>",
                    &label,
                    start,
                    texts.into_iter().map(Value::str).collect(),
                );
                value_copy(tree, slot, "int", state, &index);
                for t in &it.targets {
                    let index = match t {
                        Target::CyclerActive { mesh, shown } => {
                            let Some(m) = built.meshes.iter().find(|m| &m.name == mesh) else {
                                continue;
                            };
                            let active = redirect(&tree.fields(m.slot).active);
                            // left unset (the options don't agree, `CyclerField`): the mesh's start state
                            let own = tree.active(m.slot);
                            let values: Vec<bool> =
                                shown.iter().map(|s| s.unwrap_or(own)).collect();
                            tree.set_active(m.slot, values.get(start).copied().unwrap_or(own));
                            multiplexer(
                                tree,
                                logic,
                                "ValueMultiplexer<bool>",
                                &active,
                                start,
                                values.into_iter().map(Value::from).collect(),
                            )
                        }
                        Target::CyclerKey { mesh, key, values } => {
                            let Some(value) = key_value.get(&(mesh.clone(), key.clone())) else {
                                continue;
                            };
                            multiplexer(
                                tree,
                                logic,
                                "ValueMultiplexer<float>",
                                &redirect(value),
                                start,
                                values.iter().map(|v| Value::float(*v)).collect(),
                            )
                        }
                        Target::CyclerMaterial {
                            mesh,
                            slot: index,
                            materials,
                        } => {
                            let Some(m) = built.meshes.iter().find(|m| &m.name == mesh) else {
                                continue;
                            };
                            let (Some(element), Some(own)) = (
                                m.renderer.elements("Materials").get(*index),
                                m.materials.get(*index).and_then(|n| built.materials.get(n)),
                            ) else {
                                continue;
                            };
                            // one asset per option (the slot's own where the option shows none)
                            let assets: Vec<Value> = materials
                                .iter()
                                .map(|name| {
                                    let id = name
                                        .as_ref()
                                        .and_then(|n| built.materials.get(&Some(n.clone())))
                                        .unwrap_or(own);
                                    Value::reference(Some(id))
                                })
                                .collect();
                            multiplexer(
                                tree,
                                logic,
                                "AssetMultiplexer<[FrooxEngine]FrooxEngine.Material>",
                                &redirect(element),
                                start,
                                assets,
                            )
                        }
                        _ => continue,
                    };
                    value_copy(tree, logic, "int", state, &index);
                }
            }
        }
    }
    // a takeover that starts on shows its value from the start
    for start in layer.starts {
        match start {
            LayerStart::Active(slot, v) => tree.set_active(slot, v),
            LayerStart::Value(ids, v) => {
                for id in ids {
                    tree.set_value(&id, v.clone());
                }
            }
        }
    }
    built.menu_color = menu_color;
    built.menu = Some(menu);
}

/// A toggle a takeover forces: its targets follow `effective` (a `ValueField<bool>` the takeovers' multiplexers
/// drive) instead of its state, and its state is copied into `own` (the innermost multiplexer's first value).
struct Forced {
    own: String,
    effective: String,
    /// What the targets show at the start (a takeover that starts on forces them).
    start: bool,
}

/// A start value a takeover that starts on puts on a field.
enum LayerStart {
    Active(SlotId, bool),
    /// The members (the field, a shape key's renderer weight) and the value.
    Value(Vec<String>, Value),
}

/// What [`takeover_layer`] built.
#[derive(Default)]
struct Layer {
    /// A field a takeover takes -> the member its own driver drives instead (the innermost multiplexer's first
    /// value).
    redirect: BTreeMap<String, String>,
    /// Toggles a takeover forces, by label.
    forced: BTreeMap<String, Forced>,
    starts: Vec<LayerStart>,
}

/// A field a takeover takes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Field {
    Active(String),
    Key(String, String),
    Material(String, usize),
    Toggle(String),
}

/// The takeovers (doc/mapping.md, takeovers): each takeover item's menu button and state, and in front of every
/// field one takes a chain of multiplexers, one per takeover, the highest in the order outermost: each drives the
/// next one's first value with its own value while its takeover is off and with the takeover's value while on.
/// The innermost first value is what the field's own driver (toggle, slider, cycler) drives, or its start value
/// when nothing else drives it, so the field keeps one driver and its own state is never written. Each takeover's
/// part of a chain is on its own logic slot, a forced toggle's effective state on the toggle's.
fn takeover_layer(
    built: &mut Built,
    items: &[Item],
    item_slots: &BTreeMap<usize, SlotId>,
    logic_slots: &LogicSlots,
    states: &BTreeMap<usize, String>,
    key_value: &BTreeMap<(String, String), String>,
) -> Layer {
    let mut layer = Layer::default();
    let tree = &mut built.builder.tree;
    // the takeovers' buttons: a state flipped by a ButtonToggle, green while on, red while off
    let mut starts: BTreeMap<usize, bool> = BTreeMap::new();
    for (i, it) in items.iter().enumerate() {
        let ItemKind::Takeover { start, .. } = it.kind else {
            continue;
        };
        let slot = item_slots[&i];
        let item_color = menu_source(
            tree,
            slot,
            &it.label,
            if start { ON_COLOR } else { OFF_COLOR },
        )
        .member("Color")
        .unwrap_or_default()
        .to_owned();
        let state = states[&i].as_str();
        {
            let mut c = tree.component(slot, "ButtonToggle");
            c.reference("TargetValue", Some(state));
            c.finish();
        }
        let color_state = {
            let mut c = tree.component(slot, "BooleanValueDriver<colorX>");
            c.value("State", start)
                .reference("TargetField", Some(&item_color))
                .value("FalseValue", color(OFF_COLOR))
                .value("TrueValue", color(ON_COLOR));
            c.finish().member("State").unwrap_or_default().to_owned()
        };
        value_copy(tree, slot, "bool", state, &color_state);
        starts.insert(i, start);
    }
    // per field: (rank, item, value while on)
    let mut fields: BTreeMap<Field, Vec<(usize, usize, Value)>> = BTreeMap::new();
    for (i, it) in items.iter().enumerate() {
        let ItemKind::Takeover { rank, .. } = it.kind else {
            continue;
        };
        for t in &it.targets {
            let (field, value) = match t {
                Target::TakeToggle { toggle, on } => {
                    (Field::Toggle(toggle.clone()), Value::from(*on))
                }
                Target::TakeActive { mesh, shown } => {
                    (Field::Active(mesh.clone()), Value::from(*shown))
                }
                Target::TakeKey { mesh, key, value } => {
                    (Field::Key(mesh.clone(), key.clone()), Value::float(*value))
                }
                Target::TakeMaterial {
                    mesh,
                    slot,
                    material,
                } => {
                    let Some(id) = built.materials.get(&Some(material.clone())) else {
                        continue;
                    };
                    (
                        Field::Material(mesh.clone(), *slot),
                        Value::reference(Some(id)),
                    )
                }
                _ => continue,
            };
            fields.entry(field).or_default().push((rank, i, value));
        }
    }
    for (field, mut takes) in fields {
        takes.sort_by_key(|(rank, i, _)| (*rank, *i));
        // the real field, the multiplexer type, the field's own value now, its start members
        let (real, ty, own, start_ids, slot) = match &field {
            Field::Active(mesh) => {
                let Some(m) = built.meshes.iter().find(|m| &m.name == mesh) else {
                    continue;
                };
                let active = tree.fields(m.slot).active.clone();
                (
                    active,
                    "ValueMultiplexer<bool>",
                    Value::from(tree.active(m.slot)),
                    Vec::new(),
                    Some(m.slot),
                )
            }
            Field::Key(mesh, key) => {
                let (Some(value), Some(m)) = (
                    key_value.get(&(mesh.clone(), key.clone())),
                    built.meshes.iter().find(|m| &m.name == mesh),
                ) else {
                    continue;
                };
                let weight = m
                    .blendshapes
                    .iter()
                    .position(|s| s == key)
                    .and_then(|i| m.renderer.elements("BlendShapeWeights").get(i))
                    .cloned();
                let own = tree.value(value).cloned().unwrap_or(Value::float(0.0));
                let mut ids = vec![value.clone()];
                ids.extend(weight);
                (value.clone(), "ValueMultiplexer<float>", own, ids, None)
            }
            Field::Material(mesh, slot) => {
                let Some(m) = built.meshes.iter().find(|m| &m.name == mesh) else {
                    continue;
                };
                let (Some(element), Some(own)) = (
                    m.renderer.elements("Materials").get(*slot),
                    m.materials.get(*slot).and_then(|n| built.materials.get(n)),
                ) else {
                    continue;
                };
                (
                    element.clone(),
                    "AssetMultiplexer<[FrooxEngine]FrooxEngine.Material>",
                    Value::reference(Some(own)),
                    vec![element.clone()],
                    None,
                )
            }
            Field::Toggle(label) => {
                let Some((i, start)) = items.iter().enumerate().find_map(|(i, it)| match it.kind {
                    ItemKind::Toggle { start } if it.label == *label => Some((i, start)),
                    _ => None,
                }) else {
                    continue;
                };
                let id = value_field(tree, logic_slots.items[&i], "bool", start);
                (
                    id,
                    "ValueMultiplexer<bool>",
                    Value::from(start),
                    Vec::new(),
                    None,
                )
            }
        };
        // what the field shows at the start: the highest takeover that starts on, else its own value
        let start = takes
            .iter()
            .find(|(_, i, _)| starts.get(i) == Some(&true))
            .map(|(_, _, v)| v.clone());
        let mut target = real.clone();
        for (_, i, value) in &takes {
            let (state, on, logic) = (&states[i], &starts[i], logic_slots.items[i]);
            let (index, first) = {
                let mut c = tree.component(logic, ty);
                c.reference("Target", Some(&target))
                    .value("Index", i32::from(*on));
                if ty.starts_with("AssetMultiplexer") {
                    c.list("Assets", vec![own.clone(), value.clone()]);
                } else {
                    c.list("Values", vec![own.clone(), value.clone()])
                        .value("AllowWriteBack", false);
                }
                let ids = c.finish();
                (
                    ids.member("Index").unwrap_or_default().to_owned(),
                    ids.elements(if ty.starts_with("AssetMultiplexer") {
                        "Assets"
                    } else {
                        "Values"
                    })
                    .first()
                    .cloned()
                    .unwrap_or_default(),
                )
            };
            let driver = {
                let mut c = tree.component(logic, "BooleanValueDriver<int>");
                c.value("State", *on)
                    .reference("TargetField", Some(&index))
                    .value("FalseValue", 0)
                    .value("TrueValue", 1);
                c.finish().member("State").unwrap_or_default().to_owned()
            };
            value_copy(tree, logic, "bool", state, &driver);
            target = first;
        }
        match &field {
            Field::Toggle(label) => {
                let start = match (&start, &own) {
                    (Some(Value::Bool(v)), _) | (None, Value::Bool(v)) => *v,
                    _ => false,
                };
                tree.set_value(&real, start);
                layer.forced.insert(
                    label.clone(),
                    Forced {
                        own: target,
                        effective: real,
                        start,
                    },
                );
            }
            _ => {
                if let Some(v) = start {
                    match (slot, &v) {
                        (Some(slot), Value::Bool(on)) => {
                            layer.starts.push(LayerStart::Active(slot, *on));
                        }
                        _ => layer.starts.push(LayerStart::Value(start_ids, v)),
                    }
                }
                layer.redirect.insert(real, target);
            }
        }
    }
    layer
}

/// The label a cycler's menu item shows while `option` is the current one.
pub fn cycler_text(label: &str, option: &str) -> String {
    format!("{label}: {option}")
}

/// A `ValueMultiplexer<T>` (`Values`) or `AssetMultiplexer<T>` (`Assets`) driving `target` with the value at
/// `start`; returns its `Index` member (a cycler copies its option into it).
fn multiplexer(
    tree: &mut super::record::Tree,
    slot: SlotId,
    ty: &str,
    target: &str,
    start: usize,
    values: Vec<Value>,
) -> String {
    let mut c = tree.component(slot, ty);
    c.reference("Target", Some(target))
        .value("Index", start as i32);
    if ty.starts_with("AssetMultiplexer") {
        c.list("Assets", values);
    } else {
        c.list("Values", values).value("AllowWriteBack", false);
    }
    c.finish().member("Index").unwrap_or_default().to_owned()
}

/// A `ContextMenuItemSource`.
fn menu_source(
    tree: &mut super::record::Tree,
    slot: SlotId,
    label: &str,
    c: [f32; 4],
) -> super::record::ComponentIds {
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
    b.finish()
}

/// A `ContextMenuSubmenu` listing the slot's children.
fn submenu(tree: &mut super::record::Tree, slot: SlotId) {
    let own = tree.fields(slot).id.clone();
    submenu_of(tree, slot, &own);
}

/// A `ContextMenuSubmenu` listing the children of the slot `items_root` (a slot ID).
fn submenu_of(tree: &mut super::record::Tree, slot: SlotId, items_root: &str) {
    let mut c = tree.component(slot, "ContextMenuSubmenu");
    c.reference("ItemsRoot", Some(items_root))
        .value("SearchWholeHierarchy", false)
        .value("DisableFlick", false)
        .value("SpeedOverride", Value::Null)
        .value("CounterClockwise", false)
        .value("KeepPosition", false)
        .value("Hidden", false);
    c.finish();
}

/// Drives the bool `target` with "all of `n` inputs"; returns the members that take the inputs. One input is the
/// target itself; each further one adds a `BooleanValueDriver<bool>`: `State` takes an input, `TrueValue` the rest,
/// `FalseValue` is false. `on`: whether all of them are true at the start.
fn all_of(
    tree: &mut super::record::Tree,
    slot: SlotId,
    target: &str,
    n: usize,
    on: bool,
) -> Vec<String> {
    let mut inputs = Vec::new();
    let mut rest = target.to_owned();
    for _ in 1..n {
        let mut c = tree.component(slot, "BooleanValueDriver<bool>");
        c.value("State", on)
            .reference("TargetField", Some(&rest))
            .value("FalseValue", false)
            .value("TrueValue", on);
        let ids = c.finish();
        inputs.push(ids.member("State").unwrap_or_default().to_owned());
        rest = ids.member("TrueValue").unwrap_or_default().to_owned();
    }
    inputs.push(rest);
    inputs
}

/// A `ValueField<T>` holding `v`; returns its `Value` member.
fn value_field(
    tree: &mut super::record::Tree,
    slot: SlotId,
    ty: &str,
    v: impl Into<Value>,
) -> String {
    let mut c = tree.component(slot, &format!("ValueField<{ty}>"));
    c.value("Value", v);
    c.finish().member("Value").unwrap_or_default().to_owned()
}

fn value_copy(tree: &mut super::record::Tree, slot: SlotId, ty: &str, source: &str, target: &str) {
    let mut c = tree.component(slot, &format!("ValueCopy<{ty}>"));
    c.reference("Source", Some(source))
        .reference("Target", Some(target))
        .value("WriteBack", false);
    c.finish();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(label: &str, menu: &[&str]) -> Item {
        Item {
            label: label.to_owned(),
            menu: menu.iter().map(|s| (*s).to_owned()).collect(),
            kind: ItemKind::Toggle { start: false },
            targets: vec![],
            groups: Vec::new(),
        }
    }

    /// (name, children) of a paged list, items as their index
    fn shape(entries: &[Entry]) -> Vec<String> {
        entries
            .iter()
            .map(|e| match e {
                Entry::Item(i) => i.to_string(),
                Entry::Menu(n, _, c) => format!("{n}[{}]", shape(c).join(",")),
            })
            .collect()
    }

    fn tree(items: &[Item]) -> Vec<Entry> {
        menu_tree(items, &MenuConfig::default())
    }

    fn sub(path: &str, color: &str) -> crate::config::Submenu {
        crate::config::Submenu {
            path: path.to_owned(),
            icon: String::new(),
            color: color.to_owned(),
        }
    }

    #[test]
    fn menus_nest_in_first_use_order() {
        let items = [
            item("a", &["X"]),
            item("b", &[]),
            item("c", &["X", "Y"]),
            item("d", &["X"]),
        ];
        assert_eq!(shape(&tree(&items)), ["X[0,Y[2],3]", "1"]);
    }

    #[test]
    fn listed_submenus_come_first_in_their_order_with_their_colour() {
        let items = [
            item("a", &["appearance", "hair"]),
            item("b", &[]),
            item("c", &["clothes"]),
            item("d", &["appearance", "accessories"]),
            item("e", &["appearance"]),
        ];
        let menu = MenuConfig {
            submenus: vec![
                sub("clothes", "#ff0000"),
                sub("unused", ""),
                sub(" appearance / accessories ", "00ff00"),
            ],
            ..MenuConfig::default()
        };
        let t = menu_tree(&items, &menu);
        // listed first (clothes), then the rest in first-use order; inside appearance the listed accessories
        // first, then hair and the item; the unused submenu builds nothing
        assert_eq!(
            shape(&t),
            ["clothes[2]", "appearance[accessories[3],hair[0],4]", "1"]
        );
        let Entry::Menu(_, red, _) = &t[0] else {
            panic!()
        };
        assert_eq!(*red, [1.0, 0.0, 0.0, 1.0]);
        let Entry::Menu(_, default, children) = &t[1] else {
            panic!()
        };
        assert_eq!(*default, ROOT_COLOR);
        assert!(
            matches!(&children[0], Entry::Menu(n, c, _) if n == "accessories" && *c == [0.0, 1.0, 0.0, 1.0])
        );
    }

    #[test]
    fn pages_keep_the_menu_colour() {
        let items: Vec<Item> = (0..10).map(|i| item(&i.to_string(), &[])).collect();
        let red = [1.0, 0.0, 0.0, 1.0];
        let pages = paged(tree(&items), "A", red, 8, 7);
        assert!(
            pages
                .iter()
                .all(|p| matches!(p, Entry::Menu(_, c, _) if *c == red))
        );
    }

    #[test]
    fn long_menus_are_split_into_pages() {
        // 8 buttons per menu: the top level shows 8, a page 7 and its back button
        let items: Vec<Item> = (0..20).map(|i| item(&i.to_string(), &[])).collect();
        let pages = paged(tree(&items), "Avatar", ROOT_COLOR, 8, 7);
        assert_eq!(
            shape(&pages),
            [
                "Avatar (1/3)[0,1,2,3,4,5,6]",
                "Avatar (2/3)[7,8,9,10,11,12,13]",
                "Avatar (3/3)[14,15,16,17,18,19]"
            ]
        );
        assert_eq!(paged(tree(&items[..8]), "A", ROOT_COLOR, 8, 7).len(), 8);
        // inside a submenu only 7 fit next to the back button
        assert_eq!(paged(tree(&items[..8]), "A", ROOT_COLOR, 7, 7).len(), 2);
        // more pages than fit: the pages are paged again
        let many: Vec<Item> = (0..80).map(|i| item(&i.to_string(), &[])).collect();
        let top = paged(tree(&many), "A", ROOT_COLOR, 8, 7);
        assert_eq!(top.len(), 2);
        assert!(matches!(&top[0], Entry::Menu(n, _, c) if n == "A (1/2)" && c.len() == 7));
    }
}
