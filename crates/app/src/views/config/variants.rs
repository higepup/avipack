//! Meshes & variants in one part (doc/ui/meshes.md, design): Base first, then the variants. The data model stays as it is
//! (doc/config/targets_variants.md, variants), the editor maps onto it:
//! - Base: each mesh is Full, Decimated (the mesh's own `decimation`), Hidden (in the avatar, starting off) or Off
//!   (`excludedMeshes`: not part of the avatar at all)
//! - a variant: each mesh is Unchanged, Decimated (the variant removes the mesh and keeps a decimated mesh copy of it,
//!   which is shown in its place), Hidden or Removed (`removed`). The editor makes, names and removes those copies
//!   itself: every other variant removes a copy it doesn't use, and a copy no variant uses any more is deleted
//! - Hidden (task 082) is the start state of the toggles that show or hide the mesh ([`starts_hidden`],
//!   [`set_starts_hidden`]): the Base's `defaultOn`, a variant's `toggleDefaults`. Full, Unchanged and Decimated start
//!   it shown
//!
//! Plus each variant's name, platforms and toggle start states.
//!
//! Beside them the mesh preview (task 062, [`super::mesh_preview`]): the mesh whose name was clicked, or what the
//! Base or the variant keeps.

use crate::widgets::HintExt as _;
use std::collections::{BTreeMap, BTreeSet};

use avipack_core::config::{
    AvatarConfig, Decimation, ListOrder, MeshClone, Platform, ToggleAction, Variant,
};
use eframe::egui::{self, RichText};

use super::in_game::InGame;
use super::marks::Place;
use super::material_preview::BaseColors;
use super::mesh_preview;
use super::{
    Ctx, Side, error_line, list_row, made_for, move_keys, seg_choice, split, stale_list,
    unique_name,
};
use super::{list_edit, quick_toggle, sort};
use crate::views::page;
use crate::widgets::{self, Rows, Section, Slider};

/// Lowest share of triangles the UI offers.
const MIN_RATIO: f32 = 0.01;
/// The share of triangles a mesh gets when it is first decimated.
const START_RATIO: f32 = 0.5;

/// A mesh's row in the Base or a variant (task 083): three switches, the last two only count while it is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshState {
    /// In the avatar (Base: not `excludedMeshes`) or the variant (kept, or a decimated copy stands in).
    pub on: bool,
    /// Decimated, with the share of triangles kept (Base: the mesh's `decimation`; a variant: its copy's).
    pub decimated: Option<f32>,
    /// Starts hidden: the start state of the toggles that show or hide it (task 082).
    pub hidden: bool,
}

impl MeshState {
    /// The share of triangles kept (1 when not decimated).
    pub fn ratio(&self) -> f32 {
        self.decimated.unwrap_or(1.0)
    }
}

const BASE_ON: [(bool, &str); 2] = [(true, "mesh-on"), (false, "mesh-off")];
const VARIANT_ON: [(bool, &str); 2] = [(true, "mesh-on"), (false, "mesh-removed")];
const BASE_DECIMATED: [(bool, &str); 2] = [(false, "mesh-full"), (true, "mesh-decimated")];
const VARIANT_DECIMATED: [(bool, &str); 2] = [(false, "mesh-unchanged"), (true, "mesh-decimated")];
const START_HIDDEN: [(bool, &str); 2] = [(false, "mesh-visible"), (true, "mesh-hidden")];

// ---------------------------------------------------------------- mapping onto the config

/// The plain toggles (not cyclers) with a mesh action on `mesh`: their index and whether the action shows the mesh
/// while the toggle is on.
fn mesh_toggles(config: &AvatarConfig, mesh: &str) -> Vec<(usize, bool)> {
    config
        .toggles
        .iter()
        .enumerate()
        .filter(|(_, t)| t.is_plain())
        .filter_map(|(i, t)| {
            t.actions.iter().find_map(|a| match a {
                ToggleAction::Mesh { mesh: m, on } if m == mesh => Some((i, *on)),
                _ => None,
            })
        })
        .collect()
}

/// Whether `mesh` starts hidden in the Base (`variant` none) or a variant (task 082): toggles show or hide it, and
/// every one of them hides it in its start state.
pub fn starts_hidden(config: &AvatarConfig, mesh: &str, variant: Option<usize>) -> bool {
    let toggles = mesh_toggles(config, mesh);
    if toggles.is_empty() {
        return false;
    }
    let starts = config.starts(variant.map(|v| &config.variants[v]), None);
    toggles.iter().all(|&(i, on)| starts[i] != on)
}

/// Sets the start states of the toggles that show or hide `mesh` so it starts hidden or shown, in the Base
/// (`defaultOn`) or a variant (`toggleDefaults`; an override equal to the Base's start state is dropped). A mesh no
/// toggle acts on gets one when it is to start hidden: named after the mesh, showing it while on, on in the Base.
pub fn set_starts_hidden(
    config: &mut AvatarConfig,
    mesh: &str,
    variant: Option<usize>,
    hidden: bool,
) {
    let mut toggles = mesh_toggles(config, mesh);
    if toggles.is_empty() {
        if !hidden {
            return;
        }
        config
            .toggles
            .push(super::quick_toggle::new_mesh_toggle(config, mesh));
        toggles.push((config.toggles.len() - 1, true));
    }
    for (i, on) in toggles {
        let start = on != hidden;
        match variant {
            None => config.set_starts_on(i, start),
            Some(v) => config.set_variant_starts_on(v, i, start),
        }
    }
}

/// A mesh's row in the Base. While Off, Decimated and Hidden are what they will be when it is on again.
pub fn base_state(config: &AvatarConfig, mesh: &str) -> MeshState {
    MeshState {
        on: !config.excluded_meshes.iter().any(|m| m == mesh),
        decimated: config.decimation.get(mesh).map(|d| d.ratio),
        hidden: starts_hidden(config, mesh, None),
    }
}

/// On / Off in the Base. Off keeps the mesh's decimation and start state (greyed, not processed).
pub fn set_base_on(config: &mut AvatarConfig, mesh: &str, on: bool) {
    config.excluded_meshes.retain(|m| m != mesh);
    if !on {
        config.excluded_meshes.push(mesh.to_owned());
    }
}

/// Full / Decimated in the Base: the mesh's `decimation`, starting at [`START_RATIO`].
pub fn set_base_decimated(config: &mut AvatarConfig, mesh: &str, decimated: bool) {
    if decimated {
        config
            .decimation
            .entry(mesh.to_owned())
            .or_insert(Decimation { ratio: START_RATIO });
    } else {
        config.decimation.remove(mesh);
    }
}

/// The copy of `mesh` that `variant` shows in its place: a copy of it the variant keeps.
fn stand_in<'a>(config: &'a AvatarConfig, variant: &Variant, mesh: &str) -> Option<&'a MeshClone> {
    config
        .clones
        .iter()
        .find(|k| k.source == mesh && variant.keeps(&k.name))
}

/// A mesh's row in variant `index`: on when the variant keeps it or a decimated copy stands in for it.
pub fn variant_state(config: &AvatarConfig, index: usize, mesh: &str) -> MeshState {
    let v = &config.variants[index];
    let copy = (!v.keeps(mesh))
        .then(|| stand_in(config, v, mesh))
        .flatten();
    MeshState {
        on: v.keeps(mesh) || copy.is_some(),
        decimated: copy.map(|k| k.decimation.as_ref().map_or(1.0, |d| d.ratio)),
        hidden: starts_hidden(config, mesh, Some(index)),
    }
}

/// The copies of `mesh`.
fn copies_of(config: &AvatarConfig, mesh: &str) -> Vec<String> {
    config
        .clones
        .iter()
        .filter(|k| k.source == mesh)
        .map(|k| k.name.clone())
        .collect()
}

/// On / Removed in variant `index`. On shows the mesh as the Base has it; Removed drops it and its copy. The start
/// state is left alone.
pub fn set_variant_on(config: &mut AvatarConfig, index: usize, mesh: &str, on: bool) {
    let copies = copies_of(config, mesh);
    let v = &mut config.variants[index];
    if on {
        v.removed.remove(mesh);
    } else {
        v.removed.insert(mesh.to_owned());
    }
    // No copy stands in for it any more.
    v.removed.extend(copies);
    remove_unused_copies(config);
}

/// Unchanged / Decimated in variant `index`: Decimated removes the mesh and shows a decimated copy of it instead
/// (made and named here), Unchanged shows the mesh again.
pub fn set_variant_decimated(config: &mut AvatarConfig, index: usize, mesh: &str, decimated: bool) {
    if !decimated {
        set_variant_on(config, index, mesh, true);
        return;
    }
    config.variants[index].removed.insert(mesh.to_owned());
    if stand_in(config, &config.variants[index], mesh).is_none() {
        let base = format!("{mesh}_{}", config.variants[index].name.trim());
        let name = unique_name(&base, |n| {
            n == mesh
                || config.clones.iter().any(|k| k.name == n)
                || config.excluded_meshes.iter().any(|m| m == n)
                || config.decimation.contains_key(n)
        });
        config.clones.push(MeshClone {
            name: name.clone(),
            source: mesh.to_owned(),
            decimation: Some(Decimation { ratio: START_RATIO }),
            enabled: false,
        });
        for (i, v) in config.variants.iter_mut().enumerate() {
            if i == index {
                v.removed.remove(&name);
            } else {
                v.removed.insert(name.clone());
            }
        }
    }
    remove_unused_copies(config);
}

/// Sets the share of triangles the copy standing in for `mesh` in variant `index` keeps.
pub fn set_variant_ratio(config: &mut AvatarConfig, index: usize, mesh: &str, ratio: f32) {
    let v = config.variants[index].clone();
    if let Some(k) = config
        .clones
        .iter_mut()
        .find(|k| k.source == mesh && v.keeps(&k.name))
    {
        k.decimation = Some(Decimation { ratio });
    }
}

/// Deletes the mesh copies nothing uses: not shown in the Base, removed from every variant, and named by no
/// toggle. Their names leave the variants' `removed` and the first person settings too.
pub fn remove_unused_copies(config: &mut AvatarConfig) {
    let used_by_toggle = |name: &str, config: &AvatarConfig| {
        config.toggles.iter().any(|t| {
            t.actions.iter().any(|a| match a {
                ToggleAction::Mesh { mesh, .. } => mesh == name,
                _ => false,
            }) || t.options.iter().flat_map(|o| &o.actions).any(|a| {
                matches!(a, avipack_core::config::CyclerAction::Mesh { mesh, .. } if mesh == name)
            })
        })
    };
    let unused: Vec<String> = config
        .clones
        .iter()
        .filter(|k| {
            !k.enabled
                && !config.variants.iter().any(|v| v.keeps(&k.name))
                && !used_by_toggle(&k.name, config)
        })
        .map(|k| k.name.clone())
        .collect();
    if unused.is_empty() {
        return;
    }
    config.clones.retain(|k| !unused.contains(&k.name));
    config
        .resonite
        .first_person
        .retain(|n, _| !unused.contains(n));
    for v in &mut config.variants {
        for n in &unused {
            v.removed.remove(n);
        }
    }
}

/// Makes variant `index` a Quest variant: Unity only, every mesh it keeps decimated to Quest's triangle target
/// (`avipack_core::quest::apply_preset`, copies named as this editor names them). Without a model only the flag.
pub fn set_quest(
    config: &mut AvatarConfig,
    model: Option<&avipack_core::derived::ModelData>,
    index: usize,
) {
    match model {
        Some(m) => avipack_core::quest::apply_preset(config, m, index),
        None => config.variants[index].quest = true,
    }
    remove_unused_copies(config);
}

/// A new variant: removes every copy that is off in the Base (so no other variant's copy sits hidden in it).
pub fn new_variant(config: &AvatarConfig, name: String) -> Variant {
    Variant {
        name,
        removed: config
            .clones
            .iter()
            .filter(|k| !k.enabled)
            .map(|k| k.name.clone())
            .collect(),
        toggle_defaults: BTreeMap::new(),
        unity: true,
        resonite: true,
        quest: false,
    }
}

/// Triangles of the Base: exported meshes after their decimation, and copies shown in the Base.
pub fn base_triangles(c: &Ctx, config: &AvatarConfig) -> u32 {
    let meshes: u32 = c.mesh_names().iter().map(|m| base_kept(c, config, m)).sum();
    let copies: u32 = config
        .clones
        .iter()
        .filter(|k| config.clone_shown(k, None) && base_state(config, &k.source).on)
        .map(|k| kept(c.triangles(&k.source), copy_ratio(k)))
        .sum();
    meshes + copies
}

/// Triangles of a variant: the meshes it keeps (after the Base's decimation) and the copies it shows.
pub fn variant_triangles(c: &Ctx, config: &AvatarConfig, v: &Variant) -> u32 {
    let meshes: u32 = c
        .mesh_names()
        .iter()
        .filter(|m| v.keeps(m))
        .map(|m| base_kept(c, config, m))
        .sum();
    let copies: u32 = config
        .clones
        .iter()
        .filter(|k| config.clone_shown(k, Some(v)) && base_state(config, &k.source).on)
        .map(|k| kept(c.triangles(&k.source), copy_ratio(k)))
        .sum();
    meshes + copies
}

/// A mesh's triangles in the Base: none while Off, else after its decimation.
fn base_kept(c: &Ctx, config: &AvatarConfig, mesh: &str) -> u32 {
    let state = base_state(config, mesh);
    if state.on {
        kept(c.triangles(mesh), state.ratio())
    } else {
        0
    }
}

fn copy_ratio(k: &MeshClone) -> f32 {
    k.decimation.as_ref().map_or(1.0, |d| d.ratio)
}

/// Triangles left of `tris` at `ratio`.
pub fn kept(tris: u32, ratio: f32) -> u32 {
    (tris as f32 * ratio).round() as u32
}

/// A number with thin groups of three digits (`68 412`).
pub fn grouped(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

// ---------------------------------------------------------------- editor

/// The mesh preview of `shown` for the Base (`selected` none) or a variant, in a box of `outer` size.
#[allow(clippy::too_many_arguments)]
fn preview_ui(
    preview: &mut mesh_preview::Preview,
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &AvatarConfig,
    selected: Option<usize>,
    shown: &str,
    bases: &BaseColors,
    outer: egui::Vec2,
) {
    let entry = match selected {
        None => c.tr("variant-base"),
        Some(i) => config.variants[i].name.clone(),
    };
    let kept = kept_meshes(c, config, selected);
    let ratios = shown_ratios(c, config, selected);
    let subject = mesh_preview::Subject {
        mesh: shown,
        entry: &entry,
        kept: &kept,
        ratios: &ratios,
    };
    preview.ui(ui, c, &subject, bases, outer);
}

/// What a meshes table needs for the preview: the shown mesh (its name in inverse video) and the name clicked.
struct MeshTable<'a> {
    shown: Option<&'a str>,
    clicked: Option<String>,
    /// "Add toggle" picked in a name's right-click menu (task 095): the mesh.
    add_toggle: Option<String>,
}

/// The toggle icon after a mesh's name (task 096), when toggles show or hide the mesh
/// ([`quick_toggle::toggles_of_mesh`]): a click opens the Toggles page with the toggle picked. With several, the
/// click opens a menu of them first. The hover names them.
fn toggle_link(ui: &mut egui::Ui, c: &Ctx, config: &AvatarConfig, mesh: &str) {
    let toggles = quick_toggle::toggles_of_mesh(config, mesh);
    let icon = |i: usize| {
        if config.toggles[i].is_cycler() {
            widgets::Icon::Cycler
        } else {
            widgets::Icon::Toggle
        }
    };
    match toggles.as_slice() {
        [] => {}
        [i] => {
            let hint = c.tr_args(
                "config-mesh-toggle-open",
                &[("toggle", config.toggles[*i].label.clone())],
            );
            if widgets::icon_link(ui, icon(*i), &hint)
                .on_hover_hint(&hint)
                .clicked()
            {
                c.open_toggle.set(Some(*i));
            }
        }
        many => {
            let names: Vec<&str> = many
                .iter()
                .map(|&i| config.toggles[i].label.as_str())
                .collect();
            let hint = c.tr_args(
                "config-mesh-toggles-open",
                &[
                    ("toggles", names.join(", ")),
                    ("count", many.len().to_string()),
                ],
            );
            let r = widgets::icon_link(ui, widgets::Icon::Toggle, &hint).on_hover_hint(&hint);
            list_edit::click_menu(&r, |menu| {
                for &i in many {
                    if menu.command(icon(i), &config.toggles[i].label, "", None) {
                        c.open_toggle.set(Some(i));
                    }
                }
            });
        }
    }
}

impl MeshTable<'_> {
    /// A mesh's name: a click shows it in the preview; the shown one is in inverse video. A right-click (or
    /// Shift+F10) opens its menu: "Add toggle" (task 095). After it, when toggles show or hide the mesh, a toggle
    /// icon that opens the Toggles page with the toggle picked ([`toggle_link`], task 096).
    fn name(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        config: &AvatarConfig,
        mesh: &str,
    ) -> egui::Response {
        let text = if self.shown == Some(mesh) {
            RichText::new(mesh)
                .color(c.palette.on_accent)
                .background_color(c.palette.accent)
        } else {
            RichText::new(mesh)
        };
        let r = ui.add(egui::Label::new(text).sense(egui::Sense::click()));
        if r.clicked() {
            self.clicked = Some(mesh.to_owned());
        }
        let target = quick_toggle::Target::Mesh(mesh.to_owned());
        let mut add = false;
        list_edit::row_menu(ui, &r, false, |menu| {
            add = quick_toggle::menu_row(menu, c, config, &target);
        });
        if add {
            self.add_toggle = Some(mesh.to_owned());
        }
        toggle_link(ui, c, config, mesh);
        r
    }

    /// Makes the toggle "Add toggle" was picked for this frame.
    fn add_toggle(&mut self, config: &mut AvatarConfig) {
        if let Some(mesh) = self.add_toggle.take() {
            quick_toggle::add(config, &quick_toggle::Target::Mesh(mesh));
        }
    }
}

/// The meshes the Base (`None`) or a variant shows: not off in the Base, and kept by the variant or standing in
/// for by a decimated copy (the copy is drawn as its mesh).
pub fn kept_meshes(c: &Ctx, config: &AvatarConfig, entry: Option<usize>) -> BTreeSet<String> {
    c.mesh_names()
        .into_iter()
        .filter(|m| base_state(config, m).on)
        .filter(|m| entry.is_none_or(|i| variant_state(config, i, m).on))
        .collect()
}

/// The share of triangles each mesh the Base (`None`) or a variant shows keeps there, for the meshes it decimates
/// (task 079): the Base's decimation, or in a variant the decimated copy standing in for the mesh (made from the
/// full mesh).
pub fn shown_ratios(c: &Ctx, config: &AvatarConfig, entry: Option<usize>) -> BTreeMap<String, f32> {
    kept_meshes(c, config, entry)
        .into_iter()
        .filter_map(|m| {
            let ratio = entry
                .and_then(|i| variant_state(config, i, &m).decimated)
                .unwrap_or_else(|| base_state(config, &m).ratio());
            (ratio < 1.0).then_some((m, ratio))
        })
        .collect()
}

/// Which entry of the list is shown (`None` the Base, else a variant), the mesh picked for the preview and the
/// preview.
#[derive(Default)]
pub struct State {
    selected: Option<usize>,
    /// The mesh whose name was clicked (task 062); none = the first.
    picked: Option<String>,
    /// The picked row was moved: scroll it into view when next drawn.
    reveal: bool,
    preview: mesh_preview::Preview,
    /// The base colour textures for the textured preview, made again when the derived data or the choices change.
    bases: crate::views::wire_view::BaseColorCache,
}

impl State {
    /// Shows the Base with a mesh a badge goes to.
    pub fn reveal_mark(&mut self, mesh: &str) {
        self.selected = None;
        self.picked = Some(mesh.to_owned());
    }

    #[cfg(test)]
    pub fn preview_triangles(&self) -> usize {
        self.preview.mesh_triangles()
    }

    #[cfg(test)]
    pub fn preview_kept_triangles(&self) -> usize {
        self.preview.kept_triangles()
    }

    /// The base colour texture each material uses now (as the Textures page shows them).
    fn bases(&mut self, c: &Ctx, config: &AvatarConfig) -> std::sync::Arc<BaseColors> {
        self.bases.get(c.revision, c.derived, Some(config), None)
    }

    /// The mesh the preview shows: the one picked, else the first.
    fn shown(&self, c: &Ctx) -> Option<String> {
        let names = c.mesh_names();
        self.picked
            .clone()
            .filter(|m| names.contains(m))
            .or_else(|| names.into_iter().next())
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
        if self.selected.is_some_and(|i| i >= config.variants.len()) {
            self.selected = None;
        }
        let Some(shown) = self.shown(c) else {
            page::scroll(ui, "variants", |ui| self.content(ui, c, config, None));
            return;
        };
        let config = std::cell::RefCell::new(config);
        page::with_preview(
            ui,
            "variants",
            self,
            |s, ui| s.content(ui, c, &mut config.borrow_mut(), Some(&shown)),
            |s, ui, outer| {
                let config = config.borrow();
                let bases = s.bases(c, &config);
                preview_ui(
                    &mut s.preview,
                    ui,
                    c,
                    &config,
                    s.selected,
                    &shown,
                    &bases,
                    outer,
                );
            },
        );
    }

    /// The list and the Base or the variant (`shown`: the mesh in the preview).
    fn content(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        config: &mut AvatarConfig,
        shown: Option<&str>,
    ) {
        // The variants in the user's order, after the Base (display only, doc/config/basics.md, list order).
        let order = ListOrder::resolve(&config.list_order.variants, config.variants.len());
        let mut pick = None;
        let mut add = false;
        let reveal = std::mem::take(&mut self.reveal);
        let mut table = MeshTable {
            shown,
            clicked: None,
            add_toggle: None,
        };
        split(ui, c, |ui, side| match side {
            Side::List => {
                let note = format!("{} ▵", grouped(base_triangles(c, config)));
                // the Base's table with the marked meshes is not shown while a variant is picked
                let marked = |p: &&Place| matches!(p, Place::Mesh(_));
                let inside = match self.selected {
                    Some(_) => c.marks.places(c.tab).filter(marked).count(),
                    None => 0,
                };
                let base = ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    c.mark_inside(ui, inside);
                    let name = c.tr("variant-base");
                    list_row(ui, "base", &name, &note, self.selected.is_none())
                });
                if base.inner.clicked() {
                    pick = Some(None);
                }
                for &i in &order {
                    let v = &config.variants[i];
                    let note = format!("{} ▵", grouped(variant_triangles(c, config, v)));
                    let current = self.selected == Some(i);
                    let r = list_row(ui, ("variant", i), &v.name, &note, current);
                    if reveal && current {
                        r.scroll_to_me(None);
                    }
                    if r.clicked() {
                        pick = Some(Some(i));
                    }
                }
                add = widgets::link(ui, true, c.tr("config-variant-add")).clicked();
            }
            Side::Detail => match self.selected {
                None => base_ui(ui, c, config, &mut table),
                Some(i) => {
                    if variant_ui(ui, c, config, i, &mut table) {
                        config.variants.remove(i);
                        ListOrder::removed(&mut config.list_order.variants, i);
                        remove_unused_copies(config);
                        self.selected = None;
                    }
                }
            },
        });
        let clicked = table.clicked.take();
        table.add_toggle(config);
        drop(table);
        if let Some(m) = clicked {
            self.picked = Some(m);
        }
        // the Base stays first: it is not in the order, and nothing moves while it is picked
        if let Some(i) = self.selected
            && let Some(down) = move_keys(ui)
        {
            let len = config.variants.len();
            self.reveal = ListOrder::shift(&mut config.list_order.variants, len, i, down);
        }
        if let Some(p) = pick {
            self.selected = p;
        }
        if add {
            let name = unique_name(&c.tr("config-variant-default-name"), |n| {
                config.variants.iter().any(|v| v.name == n)
            });
            let v = new_variant(config, name);
            config.variants.push(v);
            self.selected = Some(config.variants.len() - 1);
        }
    }
}

fn base_ui(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig, table: &mut MeshTable<'_>) {
    Section::new(c.tr("variant-base"))
        .icon(crate::widgets::Icon::Avatar)
        .tip(c.tr("variant-base-hint"))
        .show(ui, |ui| {
            egui::Grid::new("base")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    c.label(ui, "config-built-for");
                    let mut t = config.targets;
                    let (mut unity, mut resonite) =
                        (t.has(Platform::Unity), t.has(Platform::Resonite));
                    let last = |on: bool| {
                        (on && t.platforms().count() == 1).then(|| c.tr("targets-last-one"))
                    };
                    let mut parts = vec![
                        widgets::SegToggle {
                            on: &mut unity,
                            text: c.tr(super::platform_key(Platform::Unity)),
                            disabled: last(t.has(Platform::Unity)),
                        },
                        widgets::SegToggle {
                            on: &mut resonite,
                            text: c.tr(super::platform_key(Platform::Resonite)),
                            disabled: last(t.has(Platform::Resonite)),
                        },
                    ];
                    if widgets::seg_toggles(ui, &mut parts) {
                        t.set(Platform::Unity, unity);
                        t.set(Platform::Resonite, resonite);
                        config.targets = t;
                    }
                    ui.end_row();
                });
        });
    c.gap(ui);
    let Some(model) = c.model() else {
        c.muted(ui, c.tr("config-no-model"));
        return;
    };
    Section::new(c.tr("config-meshes-heading"))
        .icon(crate::widgets::Icon::Mesh)
        .tip(c.tr("config-meshes-base-hint"))
        .show(ui, |ui| {
            let mut total = (0, 0);
            egui::Grid::new("base-meshes")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    header(ui, c, "base-meshes", "config-in-avatar");
                    let mut meshes: Vec<_> = model.meshes.iter().collect();
                    sort::apply(
                        sort::get(ui.ctx(), "base-meshes"),
                        &mut meshes,
                        |m, col| match col {
                            0 => sort::Key::Text(m.name.clone()),
                            _ => sort::Key::Num(m.triangles as f64),
                        },
                    );
                    let mut rows = Rows::grid(ui, "base-rows", c.version, meshes.len(), 7);
                    for mesh in meshes {
                        let state = base_state(config, &mesh.name);
                        let after = state.on.then(|| kept(mesh.triangles, state.ratio()));
                        total.0 += mesh.triangles;
                        total.1 += after.unwrap_or(0);
                        let place = Place::Mesh(mesh.name.clone());
                        rows.row_kept(ui, &mesh.name, c.jumps_to(&place), |ui| {
                            let game: Game<'_> = c.in_game.map(|h| (h, None));
                            ui.horizontal(|ui| {
                                c.mark(ui, &place);
                                let r = table.name(ui, c, config, &mesh.name);
                                if let Some(h) = c.in_game {
                                    h.mesh_marker(ui, c.i18n, None, &mesh.name);
                                }
                                if mesh.hidden {
                                    r.on_hover_hint(c.tr("config-mesh-hidden-hint"));
                                }
                                // a mesh of an additional model says which file (task 043)
                                if let Some((model, renamed)) = c.mesh_source(&mesh.name) {
                                    let note =
                                        c.tr_args("config-mesh-from", &[("model", model.clone())]);
                                    let hint = c.tr_args(
                                        "config-mesh-from-hint",
                                        &[
                                            ("model", model),
                                            ("renamed", renamed.unwrap_or_else(|| "none".into())),
                                        ],
                                    );
                                    ui.label(RichText::new(note).color(c.palette.muted))
                                        .on_hover_hint(hint);
                                }
                            });
                            num(ui, c, mesh.triangles, true);
                            let edit = switches(
                                ui,
                                c,
                                state,
                                (&BASE_ON, &BASE_DECIMATED),
                                (game, &mesh.name),
                            );
                            match edit {
                                Some(Switch::On(on)) => set_base_on(config, &mesh.name, on),
                                Some(Switch::Decimated(d)) => {
                                    set_base_decimated(config, &mesh.name, d)
                                }
                                Some(Switch::Ratio(ratio)) => {
                                    config
                                        .decimation
                                        .insert(mesh.name.clone(), Decimation { ratio });
                                }
                                Some(Switch::Hidden(h)) => {
                                    set_starts_hidden(config, &mesh.name, None, h)
                                }
                                None => {}
                            }
                            after_cell(ui, c, after, mesh.triangles);
                        });
                    }
                    rows.end(ui);
                    total_row(ui, c, total);
                });
            if let Some(h) = c.in_game {
                h.meshes_summary(ui, c.i18n, None);
                h.meshes_only_in_game(ui, c.i18n, None);
            }
        });
    // Names in the config the model no longer has.
    let names = c.mesh_names();
    let stale: Vec<String> = config
        .excluded_meshes
        .iter()
        .chain(config.decimation.keys())
        .filter(|m| !names.contains(m))
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if let Some(m) = stale_list(ui, c, "config-meshes-stale", &stale) {
        config.excluded_meshes.retain(|x| x != &m);
        config.decimation.remove(&m);
    }
}

/// The header row of a meshes table.
/// The mesh's name and its triangles are sorted by a click on their header (task 098; `table` is the grid's id).
fn header(ui: &mut egui::Ui, c: &Ctx, table: &str, mode_key: &str) {
    sort::header(ui, c, table, 0, "config-mesh");
    sort::header(ui, c, table, 1, "config-triangles");
    c.label(ui, mode_key);
    c.label(ui, "config-mesh-detail");
    ui.label("");
    c.label(ui, "config-mesh-start");
    c.label(ui, "config-triangles-after");
    ui.end_row();
}

/// What a row's switches changed.
enum Switch {
    On(bool),
    Decimated(bool),
    Ratio(f32),
    Hidden(bool),
}

/// A row's switches (task 083), four grid cells: On / Off, Full / Decimated, the keep slider while decimated,
/// Visible / Hidden. While off the last three are greyed out and can't be changed. With the live link's hook the
/// in-game state follows On / Off and Visible / Hidden (task 132).
fn switches(
    ui: &mut egui::Ui,
    c: &Ctx,
    state: MeshState,
    (on_choices, decimated_choices): (Choices<'_>, Choices<'_>),
    (game, mesh): (Game<'_>, &str),
) -> Option<Switch> {
    let mut out = None;
    let mut on = state.on;
    ui.horizontal(|ui| {
        if seg_choice(ui, c, &mut on, on_choices) {
            out = Some(Switch::On(on));
        }
        if let Some((hook, variant)) = game {
            hook.mesh_on(ui, c.i18n, variant, mesh, state.on);
        }
    });
    ui.add_enabled_ui(state.on, |ui| {
        let mut decimated = state.decimated.is_some();
        if seg_choice(ui, c, &mut decimated, decimated_choices) {
            out = Some(Switch::Decimated(decimated));
        }
    });
    match state.decimated {
        Some(mut ratio) if state.on => {
            if ratio_slider(ui, c, &mut ratio).changed() {
                out = Some(Switch::Ratio(ratio));
            }
        }
        _ => {
            ui.label("");
        }
    }
    ui.horizontal(|ui| {
        ui.add_enabled_ui(state.on, |ui| {
            let mut hidden = state.hidden;
            if seg_choice(ui, c, &mut hidden, &START_HIDDEN) {
                out = Some(Switch::Hidden(hidden));
            }
        });
        if let Some((hook, variant)) = game
            && state.on
        {
            hook.mesh_visible(ui, c.i18n, variant, mesh, state.hidden);
        }
    });
    out
}

/// The live link's hook for one meshes table (task 132): the in-game state of each mesh, read only; with the
/// variant whose table it is (`None`: the Base). Only the compared variant's table shows it.
type Game<'a> = Option<(&'a dyn InGame, Option<&'a str>)>;

/// A switch's choices: its value and the Fluent key of its words.
type Choices<'a> = &'a [(bool, &'a str)];

fn num(ui: &mut egui::Ui, c: &Ctx, n: u32, muted: bool) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let t = RichText::new(grouped(n));
        ui.label(if muted { t.color(c.palette.muted) } else { t });
    });
}

/// Triangles after: the count, and the mesh's original count in brackets when decimation changes it
/// (`34 206 (68 412)`, task 079).
fn after_cell(ui: &mut egui::Ui, c: &Ctx, after: Option<u32>, original: u32) {
    match after {
        Some(n) if n != original => {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format!("({})", grouped(original))).color(c.palette.muted));
                ui.label(grouped(n));
            });
        }
        Some(n) => num(ui, c, n, false),
        None => {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new("—").color(c.palette.disabled));
            });
        }
    }
}

fn total_row(ui: &mut egui::Ui, c: &Ctx, (before, after): (u32, u32)) {
    ui.label(RichText::new(c.tr("config-total")).strong());
    num(ui, c, before, true);
    for _ in 0..4 {
        ui.label("");
    }
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.label(RichText::new(grouped(after)).strong());
    });
    ui.end_row();
}

fn ratio_slider(ui: &mut egui::Ui, c: &Ctx, ratio: &mut f32) -> egui::Response {
    Slider::new(ratio, MIN_RATIO..=1.0)
        .label(c.tr("config-keep"))
        .show(ui)
        .on_hover_hint(c.tr("config-ratio-hint"))
}

/// One variant. Returns true when it is to be deleted.
fn variant_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    index: usize,
    table: &mut MeshTable<'_>,
) -> bool {
    let names: Vec<String> = config.variants.iter().map(|v| v.name.clone()).collect();
    let toggles = toggle_rows(config);
    let mut quest_changed = None;
    let delete = {
        let variant = &mut config.variants[index];
        let r = Section::new(variant.name.clone())
            .icon(crate::widgets::Icon::Avatar)
            .tip(c.tr("config-variants-hint"))
            .action(c.tr("config-delete"))
            .show(ui, |ui| {
                egui::Grid::new("variant")
                    .spacing(c.metrics.grid_spacing)
                    .show(ui, |ui| {
                        let l = c.label(ui, "config-variant-name");
                        ui.vertical(|ui| {
                            widgets::text_field(
                                ui,
                                &mut variant.name,
                                "",
                                c.metrics.field_width,
                                false,
                            )
                            .labelled_by(l.id);
                            if variant.name.trim().is_empty()
                                || names.iter().filter(|n| **n == variant.name).count() > 1
                            {
                                error_line(ui, c, "config-variant-name-taken");
                            }
                        });
                        ui.end_row();
                        c.label(ui, "config-built-for");
                        ui.vertical(|ui| {
                            let quest_only =
                                variant.quest.then(|| c.tr("config-variant-quest-resonite"));
                            made_for(
                                ui,
                                c,
                                &mut variant.unity,
                                &mut variant.resonite,
                                [None, quest_only],
                            );
                            if !c.targets.platforms().any(|p| variant.wants(p)) {
                                ui.colored_label(
                                    c.palette.warning,
                                    c.tr("config-variant-no-target"),
                                );
                            }
                        });
                        ui.end_row();
                        if c.unity() {
                            let l = c.label(ui, "config-variant-quest");
                            ui.horizontal(|ui| {
                                let mut quest = variant.quest;
                                if widgets::checkbox(
                                    ui,
                                    &mut quest,
                                    c.tr("config-variant-quest-check"),
                                )
                                .labelled_by(l.id)
                                .changed()
                                {
                                    quest_changed = Some(quest);
                                }
                                widgets::tip(ui, c.tr("config-variant-quest-hint"));
                            });
                            ui.end_row();
                        }
                    });
            });
        r.action_clicked
    };
    match quest_changed {
        Some(true) => set_quest(config, c.model(), index),
        Some(false) => config.variants[index].quest = false,
        None => {}
    }
    c.gap(ui);
    if let Some(model) = c.model() {
        Section::new(c.tr("config-meshes-heading"))
            .icon(crate::widgets::Icon::Mesh)
            .tip(c.tr("config-meshes-variant-hint"))
            .show(ui, |ui| {
                let mut total = (0, 0);
                let vname = config.variants[index].name.clone();
                egui::Grid::new("variant-meshes")
                    .spacing(c.metrics.grid_spacing)
                    .show(ui, |ui| {
                        header(ui, c, "variant-meshes", "config-in-variant");
                        let mut meshes: Vec<_> = model.meshes.iter().collect();
                        sort::apply(
                            sort::get(ui.ctx(), "variant-meshes"),
                            &mut meshes,
                            |m, col| match col {
                                0 => sort::Key::Text(m.name.clone()),
                                _ => sort::Key::Num(kept(
                                    m.triangles,
                                    base_state(config, &m.name).ratio(),
                                ) as f64),
                            },
                        );
                        meshes.retain(|m| base_state(config, &m.name).on);
                        let mut rows =
                            Rows::grid(ui, ("variant-rows", index), c.version, meshes.len(), 7);
                        for mesh in meshes {
                            let base = base_state(config, &mesh.name);
                            let tris = kept(mesh.triangles, base.ratio());
                            let state = variant_state(config, index, &mesh.name);
                            // A copy is made from the undecimated mesh.
                            let after = match (state.on, state.decimated) {
                                (false, _) => None,
                                (true, Some(r)) => Some(kept(mesh.triangles, r)),
                                (true, None) => Some(tris),
                            };
                            total.0 += tris;
                            total.1 += after.unwrap_or(0);
                            rows.row(ui, &mesh.name, |ui| {
                                let game: Game<'_> = c.in_game.map(|h| (h, Some(vname.as_str())));
                                ui.horizontal(|ui| {
                                    table.name(ui, c, config, &mesh.name);
                                    if let Some(h) = c.in_game {
                                        h.mesh_marker(ui, c.i18n, Some(&vname), &mesh.name);
                                    }
                                });
                                num(ui, c, tris, true);
                                let name = &mesh.name;
                                match switches(
                                    ui,
                                    c,
                                    state,
                                    (&VARIANT_ON, &VARIANT_DECIMATED),
                                    (game, name),
                                ) {
                                    Some(Switch::On(on)) => set_variant_on(config, index, name, on),
                                    Some(Switch::Decimated(d)) => {
                                        set_variant_decimated(config, index, name, d)
                                    }
                                    Some(Switch::Ratio(r)) => {
                                        set_variant_ratio(config, index, name, r)
                                    }
                                    Some(Switch::Hidden(h)) => {
                                        set_starts_hidden(config, name, Some(index), h)
                                    }
                                    None => {}
                                }
                                after_cell(ui, c, after, mesh.triangles);
                            });
                        }
                        rows.end(ui);
                        total_row(ui, c, total);
                    });
                if let Some(h) = c.in_game {
                    h.meshes_summary(ui, c.i18n, Some(&vname));
                    h.meshes_only_in_game(ui, c.i18n, Some(&vname));
                }
            });
    }
    c.gap(ui);
    let variant = &mut config.variants[index];
    Section::new(c.tr("config-variant-toggles"))
        .icon(crate::widgets::Icon::Toggle)
        .tip(c.tr("config-variant-toggles-hint"))
        .show(ui, |ui| toggle_overrides(ui, c, variant, &toggles));
    delete
}

/// An override: keep the base state, or force on / off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Override {
    Base,
    On,
    Off,
}

const TOGGLE_CHOICES: [(Override, &str); 3] = [
    (Override::Base, "override-base"),
    (Override::Off, "override-off"),
    (Override::On, "override-on"),
];

/// A toggle a variant can set the start state of.
struct ToggleRow {
    /// Toggle label, or `<mesh>/<key>` for a shape key toggle.
    id: String,
    /// Built for Unity / Resonite (the project's targets and the toggle's own choice).
    built: [bool; 2],
    /// Only acts on meshes that are Off (task 072): not listed, its start states kept.
    off: bool,
    /// The toggles it turns off (exclusive groups).
    turns_off: Vec<String>,
}

/// The toggles a variant can set: toggles (in the toggles editor's order), then shape key toggles (sliders have
/// a start value, not a state).
fn toggle_rows(config: &AvatarConfig) -> Vec<ToggleRow> {
    let mut all = config.all_toggles();
    // `all_toggles` starts with `toggles` in stored order.
    let n = config.toggles.len().min(all.len());
    let shown = ListOrder::resolve(&config.list_order.toggles, n);
    let head: Vec<_> = shown.iter().map(|i| all[*i]).collect();
    all.splice(..n, head);
    all.into_iter()
        .filter(|t| t.default_on().is_some())
        .map(|t| ToggleRow {
            id: t.id(),
            built: Platform::ALL.map(|p| config.builds(t, p)),
            off: config.toggle_excluded(t),
            turns_off: t
                .toggle()
                .and_then(|t| config.toggles.iter().position(|x| std::ptr::eq(x, t)))
                .map(|i| config.excluded_by(i))
                .unwrap_or_default()
                .into_iter()
                .map(|i| config.toggles[i].label.clone())
                .collect(),
        })
        .collect()
}

fn toggle_overrides(ui: &mut egui::Ui, c: &Ctx, variant: &mut Variant, toggles: &[ToggleRow]) {
    // nothing to show: no toggle that is not hidden, no start state but those of hidden ones
    let hidden = |id: &str| toggles.iter().any(|r| r.off && r.id == id);
    if toggles.iter().all(|t| t.off) && variant.toggle_defaults.keys().all(|k| hidden(k)) {
        c.muted(ui, c.tr("config-variant-no-toggles"));
        return;
    }
    let stale: Vec<String> = variant
        .toggle_defaults
        .keys()
        .filter(|t| !toggles.iter().any(|r| r.id == **t))
        .cloned()
        .collect();
    egui::Grid::new("toggles")
        .spacing(c.metrics.grid_spacing)
        .show(ui, |ui| {
            let shown = toggles.iter().filter(|t| !t.off);
            let count = shown.clone().count() + stale.len();
            let mut rows = Rows::grid(ui, "toggle-rows", c.version, count, 3);
            for t in shown {
                rows.row(ui, &t.id, |ui| {
                    // Built for none of the variant's platforms: its start state there is the base's.
                    let built = Platform::ALL
                        .into_iter()
                        .zip(t.built)
                        .any(|(p, b)| b && variant.wants(p) && c.targets.has(p));
                    if override_row(ui, c, &mut variant.toggle_defaults, &t.id)
                        && variant.toggle_defaults.get(&t.id) == Some(&true)
                    {
                        // on here: the others of its exclusive group are not
                        variant
                            .toggle_defaults
                            .retain(|l, on| !(*on && t.turns_off.contains(l)));
                    }
                    if !built {
                        c.muted(ui, c.tr("config-variant-toggle-not-built"));
                    }
                });
            }
            for t in &stale {
                rows.row(ui, ("gone", t), |ui| {
                    override_row(ui, c, &mut variant.toggle_defaults, t);
                    ui.colored_label(c.palette.warning, c.tr("config-variant-toggle-gone"));
                });
            }
            rows.end(ui);
        });
}

/// A toggle's start state in a variant. Returns whether it was changed.
fn override_row(ui: &mut egui::Ui, c: &Ctx, map: &mut BTreeMap<String, bool>, name: &str) -> bool {
    let mut o = match map.get(name) {
        None => Override::Base,
        Some(true) => Override::On,
        Some(false) => Override::Off,
    };
    ui.label(name);
    ui.push_id(name, |ui| {
        let changed = seg_choice(ui, c, &mut o, &TOGGLE_CHOICES);
        if changed {
            match o {
                Override::Base => map.remove(name),
                Override::On => map.insert(name.to_owned(), true),
                Override::Off => map.insert(name.to_owned(), false),
            };
        }
        changed
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> AvatarConfig {
        let mut c = AvatarConfig::default();
        c.variants.push(new_variant(&c, "Light".into()));
        c.variants.push(new_variant(&c, "No hair".into()));
        c
    }

    fn state(on: bool, decimated: Option<f32>, hidden: bool) -> MeshState {
        MeshState {
            on,
            decimated,
            hidden,
        }
    }

    /// Task 083: the three switches map onto `excludedMeshes`, `decimation` and the toggles' start states on
    /// their own; Off keeps the other two.
    #[test]
    fn base_switches_map_onto_the_config_independently() {
        let mut c = config();
        assert_eq!(base_state(&c, "Body"), state(true, None, false));
        set_base_decimated(&mut c, "Body", true);
        assert_eq!(c.decimation["Body"].ratio, START_RATIO);
        set_starts_hidden(&mut c, "Body", None, true);
        // Hidden and Decimated together
        assert_eq!(base_state(&c, "Body"), state(true, Some(START_RATIO), true));
        // Off keeps both, for when it is on again
        set_base_on(&mut c, "Body", false);
        assert_eq!(c.excluded_meshes, ["Body"]);
        assert_eq!(
            base_state(&c, "Body"),
            state(false, Some(START_RATIO), true)
        );
        set_base_on(&mut c, "Body", false);
        assert_eq!(c.excluded_meshes, ["Body"]);
        set_base_on(&mut c, "Body", true);
        assert!(c.excluded_meshes.is_empty());
        assert_eq!(base_state(&c, "Body"), state(true, Some(START_RATIO), true));
        // Full drops the decimation and leaves the start state
        set_base_decimated(&mut c, "Body", false);
        assert!(c.decimation.is_empty());
        assert_eq!(base_state(&c, "Body"), state(true, None, true));
    }

    /// Task 082: Hidden is the start state of the mesh's toggles; a mesh without one gets one.
    #[test]
    fn hidden_in_the_base_sets_the_toggles_start_state() {
        let mut c = config();
        // no toggle yet: Hidden makes one, named after the mesh, starting off
        set_starts_hidden(&mut c, "Body", None, true);
        assert_eq!(c.toggles.len(), 1);
        let t = &c.toggles[0];
        assert_eq!(t.label, "Body");
        assert!(!t.default_on);
        assert_eq!(
            t.actions,
            [ToggleAction::Mesh {
                mesh: "Body".into(),
                on: true
            }]
        );
        assert!(base_state(&c, "Body").hidden);
        // Visible starts it shown again; the toggle stays
        set_starts_hidden(&mut c, "Body", None, false);
        assert!(c.toggles[0].default_on);
        assert!(!base_state(&c, "Body").hidden);
        // a toggle that shows the mesh while off: Hidden starts it on
        c.toggles[0].actions = vec![ToggleAction::Mesh {
            mesh: "Body".into(),
            on: false,
        }];
        c.toggles[0].default_on = false;
        assert!(!base_state(&c, "Body").hidden);
        set_starts_hidden(&mut c, "Body", None, true);
        assert!(c.toggles[0].default_on);
        assert_eq!(c.toggles.len(), 1);
        // no toggle needed to show a mesh
        set_starts_hidden(&mut c, "Hair", None, false);
        assert_eq!(c.toggles.len(), 1);
    }

    #[test]
    fn hidden_in_a_variant_is_its_toggle_override() {
        let mut c = config();
        set_starts_hidden(&mut c, "Body", Some(0), true);
        // the new toggle is on in the Base, off in this variant
        assert!(c.toggles[0].default_on);
        assert!(!c.variants[0].toggle_defaults["Body"]);
        assert_eq!(variant_state(&c, 0, "Body"), state(true, None, true));
        assert_eq!(variant_state(&c, 1, "Body"), state(true, None, false));
        assert!(!base_state(&c, "Body").hidden);
        // Visible drops the override, as it equals the Base
        set_starts_hidden(&mut c, "Body", Some(0), false);
        assert!(c.variants[0].toggle_defaults.is_empty());
        // hidden in the Base: the variant shows it Hidden until set Visible (an override on)
        set_starts_hidden(&mut c, "Body", None, true);
        assert!(variant_state(&c, 1, "Body").hidden);
        set_starts_hidden(&mut c, "Body", Some(1), false);
        assert!(c.variants[1].toggle_defaults["Body"]);
        // Decimated and Removed leave the start state alone: Hidden + Decimated in a variant
        set_variant_decimated(&mut c, 0, "Body", true);
        assert_eq!(
            variant_state(&c, 0, "Body"),
            state(true, Some(START_RATIO), true)
        );
        set_variant_on(&mut c, 1, "Body", false);
        assert!(c.variants[1].toggle_defaults["Body"]);
        assert_eq!(variant_state(&c, 1, "Body"), state(false, None, false));
        set_variant_on(&mut c, 1, "Body", true);
        assert_eq!(variant_state(&c, 1, "Body"), state(true, None, false));
    }

    #[test]
    fn a_decimated_mesh_in_a_variant_is_a_copy_shown_instead() {
        let mut c = config();
        set_variant_decimated(&mut c, 0, "Body", true);
        // The copy: decimated, off in the Base, removed by the other variant, kept by this one.
        assert_eq!(c.clones.len(), 1);
        let k = c.clones[0].clone();
        assert_eq!((k.name.as_str(), k.source.as_str()), ("Body_Light", "Body"));
        assert_eq!(k.decimation, Some(Decimation { ratio: START_RATIO }));
        assert!(!k.enabled);
        assert!(!c.variants[0].keeps("Body") && c.variants[0].keeps("Body_Light"));
        assert!(c.clone_shown(&k, Some(&c.variants[0])));
        assert!(!c.variants[1].keeps("Body_Light"));
        assert!(!c.clone_shown(&k, None));
        assert_eq!(variant_state(&c, 0, "Body").decimated, Some(START_RATIO));
        assert_eq!(variant_state(&c, 1, "Body"), state(true, None, false));

        set_variant_ratio(&mut c, 0, "Body", 0.3);
        assert_eq!(c.clones[0].decimation, Some(Decimation { ratio: 0.3 }));
        assert_eq!(variant_state(&c, 0, "Body").decimated, Some(0.3));

        // A variant added later removes the copy too.
        c.variants.push(new_variant(&c, "Third".into()));
        assert!(!c.variants[2].keeps("Body_Light"));

        // Removed: the mesh and its copy are gone from the variant; nothing uses the copy, so it is deleted.
        set_variant_on(&mut c, 0, "Body", false);
        assert!(!variant_state(&c, 0, "Body").on);
        assert!(c.clones.is_empty());
        assert!(c.variants.iter().all(|v| !v.removed.contains("Body_Light")));
        assert_eq!(c.variants[0].removed.iter().collect::<Vec<_>>(), ["Body"]);

        // On again: Unchanged.
        set_variant_on(&mut c, 0, "Body", true);
        assert!(c.variants[0].removed.is_empty());
        assert_eq!(variant_state(&c, 0, "Body"), state(true, None, false));
    }

    #[test]
    fn a_quest_variant_gets_decimated_copies_the_editor_shows() {
        use avipack_core::derived::{Mesh, ModelData, ModelKind};
        let mesh = |name: &str, triangles| Mesh {
            name: name.into(),
            parent: None,
            hidden: false,
            material_slots: vec![],
            shape_keys: vec![],
            uv_layers: vec![],
            vertices: 0,
            triangles,
        };
        let model = ModelData {
            glb: None,
            kind: ModelKind::Blend,
            armature: None,
            meshes: vec![mesh("Body", 40_000)],
            materials: vec![],
            skipped_objects: vec![],
            collections: Vec::new(),
        };
        let mut c = config();
        set_quest(&mut c, Some(&model), 1);
        assert!(c.variants[1].quest);
        assert!(!c.variants[1].wants(Platform::Resonite));
        // the preset's copy reads as Decimated in the editor, at a quarter of Body
        assert_eq!(variant_state(&c, 1, "Body").decimated, Some(0.25));
        assert_eq!(variant_state(&c, 0, "Body"), state(true, None, false));
        assert!(!c.variants[0].keeps("Body_No hair"));
        // turning it off keeps the copies (the user may still want them)
        c.variants[1].quest = false;
        assert_eq!(c.clones.len(), 1);
        // without a model only the flag
        let mut c = config();
        set_quest(&mut c, None, 0);
        assert!(c.variants[0].quest && c.clones.is_empty());
    }

    #[test]
    fn copies_others_use_are_kept() {
        let mut c = config();
        set_variant_decimated(&mut c, 0, "Body", true);
        set_variant_decimated(&mut c, 1, "Body", true);
        assert_eq!(c.clones.len(), 2);
        assert_eq!(c.clones[1].name, "Body_No hair");
        // Each variant shows its own copy.
        assert!(c.variants[0].keeps("Body_Light") && !c.variants[0].keeps("Body_No hair"));
        assert!(c.variants[1].keeps("Body_No hair") && !c.variants[1].keeps("Body_Light"));
        set_variant_decimated(&mut c, 0, "Body", false);
        assert_eq!(c.clones.len(), 1);
        assert_eq!(c.clones[0].name, "Body_No hair");
        // A copy a toggle shows is never deleted.
        c.clones.push(MeshClone {
            name: "Spare".into(),
            source: "Hair".into(),
            decimation: None,
            enabled: false,
        });
        for v in &mut c.variants {
            v.removed.insert("Spare".into());
        }
        c.toggles.push(avipack_core::config::Toggle {
            label: "Spare".into(),
            menu: String::new(),
            default_on: false,
            exclusive_groups: Vec::new(),
            options: Vec::new(),
            start_option: 0,
            takeover: None,
            saved: true,
            unity: true,
            resonite: true,
            actions: vec![ToggleAction::Mesh {
                mesh: "Spare".into(),
                on: true,
            }],
        });
        remove_unused_copies(&mut c);
        assert!(c.clones.iter().any(|k| k.name == "Spare"));
    }

    #[test]
    fn numbers_are_grouped() {
        assert_eq!(grouped(68412), "68 412");
        assert_eq!(grouped(412), "412");
        assert_eq!(grouped(1234567), "1 234 567");
        assert_eq!(kept(1000, 0.35), 350);
    }
}
