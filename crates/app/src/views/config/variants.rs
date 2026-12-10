//! Meshes & variants in one part (doc/ui.md, design): Base first, then the variants. The data model stays as it is
//! (doc/config.md, variants), the editor maps onto it:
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

use std::collections::{BTreeMap, BTreeSet};

use avipack_core::config::{
    AvatarConfig, Decimation, ListOrder, MeshClone, Platform, Toggle, ToggleAction, Variant,
};
use eframe::egui::{self, RichText};

use super::material_preview::{self, BaseColors};
use super::mesh_preview;
use super::{
    Ctx, Side, can_move, error_line, list_row, made_for, move_buttons, seg_choice, split,
    stale_list, unique_name,
};
use crate::views::wire_view;
use crate::widgets::{self, Section, Slider};

/// Lowest share of triangles the UI offers.
const MIN_RATIO: f32 = 0.01;
/// The share of triangles a mesh gets when it is first decimated.
const START_RATIO: f32 = 0.5;

/// What a mesh is in the Base.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BaseMode {
    Full,
    Decimated,
    Hidden,
    Off,
}

/// What a mesh is in a variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VariantMode {
    Unchanged,
    Decimated,
    Hidden,
    Removed,
}

const BASE_MODES: [(BaseMode, &str); 4] = [
    (BaseMode::Full, "mesh-full"),
    (BaseMode::Decimated, "mesh-decimated"),
    (BaseMode::Hidden, "mesh-hidden"),
    (BaseMode::Off, "mesh-off"),
];

const VARIANT_MODES: [(VariantMode, &str); 4] = [
    (VariantMode::Unchanged, "mesh-unchanged"),
    (VariantMode::Decimated, "mesh-decimated"),
    (VariantMode::Hidden, "mesh-hidden"),
    (VariantMode::Removed, "mesh-removed"),
];

// ---------------------------------------------------------------- mapping onto the config

/// The plain toggles (not cyclers) with a mesh action on `mesh`: their index and whether the action shows the mesh
/// while the toggle is on.
fn mesh_toggles(config: &AvatarConfig, mesh: &str) -> Vec<(usize, bool)> {
    config
        .toggles
        .iter()
        .enumerate()
        .filter(|(_, t)| !t.is_cycler())
        .filter_map(|(i, t)| {
            t.actions.iter().find_map(|a| match a {
                ToggleAction::Mesh { mesh: m, on } if m == mesh => Some((i, *on)),
                _ => None,
            })
        })
        .collect()
}

/// Toggle `i`'s start state in the Base (`variant` none) or a variant (its override, else the Base's).
fn toggle_start(config: &AvatarConfig, i: usize, variant: Option<usize>) -> bool {
    let t = &config.toggles[i];
    variant
        .and_then(|v| config.variants[v].toggle_defaults.get(&t.label))
        .copied()
        .unwrap_or(t.default_on)
}

/// Whether `mesh` starts hidden in the Base (`variant` none) or a variant (task 082): toggles show or hide it, and
/// every one of them hides it in its start state.
pub fn starts_hidden(config: &AvatarConfig, mesh: &str, variant: Option<usize>) -> bool {
    let toggles = mesh_toggles(config, mesh);
    !toggles.is_empty()
        && toggles
            .iter()
            .all(|&(i, on)| toggle_start(config, i, variant) != on)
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
        let label = unique_name(mesh, |n| config.toggles.iter().any(|t| t.label == n));
        config.toggles.push(Toggle {
            label,
            menu: String::new(),
            default_on: true,
            exclusive_group: String::new(),
            saved: true,
            unity: true,
            resonite: true,
            actions: vec![ToggleAction::Mesh {
                mesh: mesh.to_owned(),
                on: true,
            }],
            options: Vec::new(),
            start_option: 0,
        });
        toggles.push((config.toggles.len() - 1, true));
    }
    for (i, on) in toggles {
        let start = on != hidden;
        match variant {
            None => config.toggles[i].default_on = start,
            Some(v) => {
                let (label, base) = (
                    config.toggles[i].label.clone(),
                    config.toggles[i].default_on,
                );
                let overrides = &mut config.variants[v].toggle_defaults;
                if start == base {
                    overrides.remove(&label);
                } else {
                    overrides.insert(label, start);
                }
            }
        }
    }
}

/// The Base mode of a mesh and its share of triangles kept.
pub fn base_mode(config: &AvatarConfig, mesh: &str) -> (BaseMode, f32) {
    if config.excluded_meshes.iter().any(|m| m == mesh) {
        (BaseMode::Off, 1.0)
    } else if starts_hidden(config, mesh, None) {
        let ratio = config.decimation.get(mesh).map_or(1.0, |d| d.ratio);
        (BaseMode::Hidden, ratio)
    } else if let Some(d) = config.decimation.get(mesh) {
        (BaseMode::Decimated, d.ratio)
    } else {
        (BaseMode::Full, 1.0)
    }
}

pub fn set_base_mode(config: &mut AvatarConfig, mesh: &str, mode: BaseMode) {
    match mode {
        BaseMode::Full => {
            config.excluded_meshes.retain(|m| m != mesh);
            config.decimation.remove(mesh);
            set_starts_hidden(config, mesh, None, false);
        }
        BaseMode::Decimated => {
            config.excluded_meshes.retain(|m| m != mesh);
            config
                .decimation
                .entry(mesh.to_owned())
                .or_insert(Decimation { ratio: START_RATIO });
            set_starts_hidden(config, mesh, None, false);
        }
        BaseMode::Hidden => {
            config.excluded_meshes.retain(|m| m != mesh);
            config.decimation.remove(mesh);
            set_starts_hidden(config, mesh, None, true);
        }
        BaseMode::Off => {
            if !config.excluded_meshes.iter().any(|m| m == mesh) {
                config.excluded_meshes.push(mesh.to_owned());
            }
            config.decimation.remove(mesh);
        }
    }
}

/// The copy of `mesh` that `variant` shows in its place: a copy of it the variant keeps.
fn stand_in<'a>(config: &'a AvatarConfig, variant: &Variant, mesh: &str) -> Option<&'a MeshClone> {
    config
        .clones
        .iter()
        .find(|k| k.source == mesh && variant.keeps(&k.name))
}

/// The mode of a mesh in variant `index` and the share of triangles its copy keeps.
pub fn variant_mode(config: &AvatarConfig, index: usize, mesh: &str) -> (VariantMode, f32) {
    let v = &config.variants[index];
    if v.keeps(mesh) {
        if starts_hidden(config, mesh, Some(index)) {
            (VariantMode::Hidden, 1.0)
        } else {
            (VariantMode::Unchanged, 1.0)
        }
    } else if let Some(k) = stand_in(config, v, mesh) {
        (
            VariantMode::Decimated,
            k.decimation.as_ref().map_or(1.0, |d| d.ratio),
        )
    } else {
        (VariantMode::Removed, 1.0)
    }
}

pub fn set_variant_mode(config: &mut AvatarConfig, index: usize, mesh: &str, mode: VariantMode) {
    let copies: Vec<String> = config
        .clones
        .iter()
        .filter(|k| k.source == mesh)
        .map(|k| k.name.clone())
        .collect();
    match mode {
        VariantMode::Unchanged | VariantMode::Hidden | VariantMode::Removed => {
            let v = &mut config.variants[index];
            if mode != VariantMode::Removed {
                v.removed.remove(mesh);
            } else {
                v.removed.insert(mesh.to_owned());
            }
            // No copy stands in for it any more.
            v.removed.extend(copies);
            if mode != VariantMode::Removed {
                set_starts_hidden(config, mesh, Some(index), mode == VariantMode::Hidden);
            }
        }
        VariantMode::Decimated => {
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
            set_starts_hidden(config, mesh, Some(index), false);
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
/// toggle. Their names leave the variants' `removed` too.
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
    let meshes: u32 = c
        .mesh_names()
        .iter()
        .map(|m| match base_mode(config, m) {
            (BaseMode::Off, _) => 0,
            (_, ratio) => kept(c.triangles(m), ratio),
        })
        .sum();
    let copies: u32 = config
        .clones
        .iter()
        .filter(|k| config.clone_shown(k, None) && base_mode(config, &k.source).0 != BaseMode::Off)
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
        .map(|m| match base_mode(config, m) {
            (BaseMode::Off, _) => 0,
            (_, ratio) => kept(c.triangles(m), ratio),
        })
        .sum();
    let copies: u32 = config
        .clones
        .iter()
        .filter(|k| {
            config.clone_shown(k, Some(v)) && base_mode(config, &k.source).0 != BaseMode::Off
        })
        .map(|k| kept(c.triangles(&k.source), copy_ratio(k)))
        .sum();
    meshes + copies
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

/// Draws the mesh preview under a meshes table: the config and the shown mesh's name.
type DrawPreview<'a> = Box<dyn FnMut(&mut egui::Ui, &AvatarConfig, &str) + 'a>;

/// What a meshes table needs for the preview: the shown mesh (its name in inverse video), the name clicked, and
/// the preview to draw under the table on a narrow page.
struct MeshTable<'a> {
    shown: Option<&'a str>,
    clicked: Option<String>,
    preview: Option<DrawPreview<'a>>,
}

impl MeshTable<'_> {
    /// A mesh's name: a click shows it in the preview; the shown one is in inverse video.
    fn name(&mut self, ui: &mut egui::Ui, c: &Ctx, mesh: &str) -> egui::Response {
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
        r
    }

    /// The preview under the table, when the page is too narrow for the column.
    fn under(&mut self, ui: &mut egui::Ui, config: &AvatarConfig) {
        if let (Some(draw), Some(shown)) = (self.preview.as_mut(), self.shown) {
            draw(ui, config, shown);
        }
    }
}

/// The meshes the Base (`None`) or a variant shows: not off in the Base, and kept by the variant or standing in
/// for by a decimated copy (the copy is drawn as its mesh).
pub fn kept_meshes(c: &Ctx, config: &AvatarConfig, entry: Option<usize>) -> BTreeSet<String> {
    c.mesh_names()
        .into_iter()
        .filter(|m| base_mode(config, m).0 != BaseMode::Off)
        .filter(|m| entry.is_none_or(|i| variant_mode(config, i, m).0 != VariantMode::Removed))
        .collect()
}

/// The share of triangles each mesh the Base (`None`) or a variant shows keeps there, for the meshes it decimates
/// (task 079): the Base's decimation, or in a variant the decimated copy standing in for the mesh (made from the
/// full mesh).
pub fn shown_ratios(c: &Ctx, config: &AvatarConfig, entry: Option<usize>) -> BTreeMap<String, f32> {
    kept_meshes(c, config, entry)
        .into_iter()
        .filter_map(|m| {
            let ratio = match entry.map(|i| variant_mode(config, i, &m)) {
                Some((VariantMode::Decimated, r)) => r,
                _ => base_mode(config, &m).1,
            };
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
    preview: mesh_preview::Preview,
    /// The base colour textures for the textured preview, made again when the derived data or the choices change.
    bases: crate::views::wire_view::BaseColorCache,
}

impl State {
    #[cfg(test)]
    pub fn preview_triangles(&self) -> usize {
        self.preview.mesh_triangles()
    }

    /// The base colour texture each material uses now (as the Textures page shows them).
    fn bases(&mut self, c: &Ctx, config: &AvatarConfig) -> std::sync::Arc<BaseColors> {
        self.bases.get(c.revision, c.derived, Some(config))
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
        // A wide page has the preview as a column on its right (as the Textures page); a narrow one has it under
        // the meshes table.
        let shown = self.shown(c);
        let config_cell = std::cell::RefCell::new(config);
        wire_view::with_column(
            ui,
            c.metrics.section_gap,
            shown.is_some(),
            self,
            |s, ui, under| {
                s.content(
                    ui,
                    c,
                    &mut config_cell.borrow_mut(),
                    shown.as_deref(),
                    under,
                )
            },
            |s, ui, outer| {
                let shown = shown.as_deref().expect("a column only with a mesh");
                let config = config_cell.borrow();
                let bases = s.bases(c, &config);
                preview_ui(
                    &mut s.preview,
                    ui,
                    c,
                    &config,
                    s.selected,
                    shown,
                    &bases,
                    outer,
                );
            },
        );
    }

    /// The list and the Base or the variant; `preview_under` puts the preview under the meshes table.
    fn content(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        config: &mut AvatarConfig,
        shown: Option<&str>,
        preview_under: bool,
    ) {
        // The variants in the user's order, after the Base (display only, doc/config.md, list order).
        let order = ListOrder::resolve(&config.list_order.variants, config.variants.len());
        let mut pick = None;
        let mut add = false;
        let mut move_down = None;
        let bases = preview_under.then(|| self.bases(c, config));
        let selected = self.selected;
        let mut table = MeshTable {
            shown,
            clicked: None,
            preview: bases.as_ref().map(|bases| {
                let preview = &mut self.preview;
                let draw = move |ui: &mut egui::Ui, config: &AvatarConfig, shown: &str| {
                    let size = material_preview::under_table_size(ui, c);
                    preview_ui(preview, ui, c, config, selected, shown, bases, size);
                };
                Box::new(draw) as Box<dyn FnMut(&mut egui::Ui, &AvatarConfig, &str) + '_>
            }),
        };
        split(ui, c, |ui, side| match side {
            Side::List => {
                let note = format!("{} ▵", grouped(base_triangles(c, config)));
                if list_row(
                    ui,
                    "base",
                    &c.tr("variant-base"),
                    &note,
                    self.selected.is_none(),
                )
                .clicked()
                {
                    pick = Some(None);
                }
                for &i in &order {
                    let v = &config.variants[i];
                    let note = format!("{} ▵", grouped(variant_triangles(c, config, v)));
                    if list_row(ui, ("variant", i), &v.name, &note, self.selected == Some(i))
                        .clicked()
                    {
                        pick = Some(Some(i));
                    }
                }
                add = widgets::link(ui, true, c.tr("config-variant-add")).clicked();
                if order.len() > 1 {
                    widgets::rule(ui);
                    move_down = move_buttons(ui, c, can_move(&order, self.selected));
                }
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
        drop(table);
        if let Some(m) = clicked {
            self.picked = Some(m);
        }
        if let (Some(down), Some(i)) = (move_down, self.selected) {
            let len = config.variants.len();
            ListOrder::shift(&mut config.list_order.variants, len, i, down);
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
        .tip(c.tr("config-meshes-base-hint"))
        .show(ui, |ui| {
            let mut total = (0, 0);
            egui::Grid::new("base-meshes")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    header(ui, c, "config-in-avatar");
                    for mesh in &model.meshes {
                        let (mut mode, mut ratio) = base_mode(config, &mesh.name);
                        ui.horizontal(|ui| {
                            let r = table.name(ui, c, &mesh.name);
                            if mesh.hidden {
                                r.on_hover_text(c.tr("config-mesh-hidden-hint"));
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
                                    .on_hover_text(hint);
                            }
                        });
                        num(ui, c, mesh.triangles, true);
                        if seg_choice(ui, c, &mut mode, &BASE_MODES) {
                            set_base_mode(config, &mesh.name, mode);
                        }
                        if mode == BaseMode::Decimated {
                            if ratio_slider(ui, c, &mut ratio).changed() {
                                config
                                    .decimation
                                    .insert(mesh.name.clone(), Decimation { ratio });
                            }
                        } else {
                            ui.label("");
                        }
                        let after = if mode == BaseMode::Off {
                            None
                        } else {
                            Some(kept(mesh.triangles, ratio))
                        };
                        after_cell(ui, c, after, mesh.triangles);
                        total.0 += mesh.triangles;
                        total.1 += after.unwrap_or(0);
                        ui.end_row();
                    }
                    total_row(ui, c, total);
                });
            table.under(ui, config);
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
fn header(ui: &mut egui::Ui, c: &Ctx, mode_key: &str) {
    c.label(ui, "config-mesh");
    c.label(ui, "config-triangles");
    c.label(ui, mode_key);
    ui.label("");
    c.label(ui, "config-triangles-after");
    ui.end_row();
}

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
    ui.label("");
    ui.label("");
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.label(RichText::new(grouped(after)).strong());
    });
    ui.end_row();
}

fn ratio_slider(ui: &mut egui::Ui, c: &Ctx, ratio: &mut f32) -> egui::Response {
    Slider::new(ratio, MIN_RATIO..=1.0)
        .label(c.tr("config-keep"))
        .show(ui)
        .on_hover_text(c.tr("config-ratio-hint"))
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
                                false,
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
            .tip(c.tr("config-meshes-variant-hint"))
            .show(ui, |ui| {
                let mut total = (0, 0);
                egui::Grid::new("variant-meshes")
                    .spacing(c.metrics.grid_spacing)
                    .show(ui, |ui| {
                        header(ui, c, "config-in-variant");
                        for mesh in &model.meshes {
                            let base = base_mode(config, &mesh.name);
                            if base.0 == BaseMode::Off {
                                continue;
                            }
                            let tris = kept(mesh.triangles, base.1);
                            let (mut mode, mut ratio) = variant_mode(config, index, &mesh.name);
                            table.name(ui, c, &mesh.name);
                            num(ui, c, tris, true);
                            if seg_choice(ui, c, &mut mode, &VARIANT_MODES) {
                                set_variant_mode(config, index, &mesh.name, mode);
                            }
                            if mode == VariantMode::Decimated {
                                if ratio_slider(ui, c, &mut ratio).changed() {
                                    set_variant_ratio(config, index, &mesh.name, ratio);
                                }
                            } else {
                                ui.label("");
                            }
                            // A copy is made from the undecimated mesh.
                            let after = match mode {
                                VariantMode::Unchanged | VariantMode::Hidden => Some(tris),
                                VariantMode::Decimated => Some(kept(mesh.triangles, ratio)),
                                VariantMode::Removed => None,
                            };
                            after_cell(ui, c, after, mesh.triangles);
                            total.0 += tris;
                            total.1 += after.unwrap_or(0);
                            ui.end_row();
                        }
                        total_row(ui, c, total);
                    });
                table.under(ui, config);
            });
    }
    c.gap(ui);
    let variant = &mut config.variants[index];
    Section::new(c.tr("config-variant-toggles"))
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
            for t in toggles.iter().filter(|t| !t.off) {
                // Built for none of the variant's platforms: its start state there is the base's.
                let built = Platform::ALL
                    .into_iter()
                    .zip(t.built)
                    .any(|(p, b)| b && variant.wants(p) && c.targets.has(p));
                override_row(ui, c, &mut variant.toggle_defaults, &t.id);
                if !built {
                    c.muted(ui, c.tr("config-variant-toggle-not-built"));
                }
                ui.end_row();
            }
            for t in &stale {
                override_row(ui, c, &mut variant.toggle_defaults, t);
                ui.colored_label(c.palette.warning, c.tr("config-variant-toggle-gone"));
                ui.end_row();
            }
        });
}

fn override_row(ui: &mut egui::Ui, c: &Ctx, map: &mut BTreeMap<String, bool>, name: &str) {
    let mut o = match map.get(name) {
        None => Override::Base,
        Some(true) => Override::On,
        Some(false) => Override::Off,
    };
    ui.label(name);
    ui.push_id(name, |ui| {
        if seg_choice(ui, c, &mut o, &TOGGLE_CHOICES) {
            match o {
                Override::Base => map.remove(name),
                Override::On => map.insert(name.to_owned(), true),
                Override::Off => map.insert(name.to_owned(), false),
            };
        }
    });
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

    #[test]
    fn base_modes_map_onto_decimation_and_excluded_meshes() {
        let mut c = config();
        assert_eq!(base_mode(&c, "Body"), (BaseMode::Full, 1.0));
        set_base_mode(&mut c, "Body", BaseMode::Decimated);
        assert_eq!(c.decimation["Body"].ratio, START_RATIO);
        assert_eq!(base_mode(&c, "Body"), (BaseMode::Decimated, START_RATIO));
        set_base_mode(&mut c, "Body", BaseMode::Off);
        assert_eq!(c.excluded_meshes, ["Body"]);
        assert!(c.decimation.is_empty());
        assert_eq!(base_mode(&c, "Body").0, BaseMode::Off);
        set_base_mode(&mut c, "Body", BaseMode::Full);
        assert!(c.excluded_meshes.is_empty() && c.decimation.is_empty());
    }

    /// Task 082: Hidden is the start state of the mesh's toggles; a mesh without one gets one.
    #[test]
    fn hidden_in_the_base_sets_the_toggles_start_state() {
        let mut c = config();
        // no toggle yet: Hidden makes one, named after the mesh, starting off
        set_base_mode(&mut c, "Body", BaseMode::Hidden);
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
        assert_eq!(base_mode(&c, "Body"), (BaseMode::Hidden, 1.0));
        // Full starts it shown again; the toggle stays
        set_base_mode(&mut c, "Body", BaseMode::Full);
        assert!(c.toggles[0].default_on);
        assert_eq!(base_mode(&c, "Body").0, BaseMode::Full);
        // Hidden drops the decimation, Decimated starts it shown
        set_base_mode(&mut c, "Body", BaseMode::Decimated);
        set_base_mode(&mut c, "Body", BaseMode::Hidden);
        assert!(c.decimation.is_empty() && !c.toggles[0].default_on);
        set_base_mode(&mut c, "Body", BaseMode::Decimated);
        assert!(c.toggles[0].default_on);
        // a toggle that shows the mesh while off: Hidden starts it on
        c.toggles[0].actions = vec![ToggleAction::Mesh {
            mesh: "Body".into(),
            on: false,
        }];
        c.toggles[0].default_on = false;
        assert_eq!(base_mode(&c, "Body").0, BaseMode::Decimated);
        set_base_mode(&mut c, "Body", BaseMode::Hidden);
        assert!(c.toggles[0].default_on);
        assert_eq!(c.toggles.len(), 1);
        // no toggle needed to show a mesh
        set_base_mode(&mut c, "Hair", BaseMode::Full);
        assert_eq!(c.toggles.len(), 1);
    }

    #[test]
    fn hidden_in_a_variant_is_its_toggle_override() {
        let mut c = config();
        set_variant_mode(&mut c, 0, "Body", VariantMode::Hidden);
        // the new toggle is on in the Base, off in this variant
        assert!(c.toggles[0].default_on);
        assert!(!c.variants[0].toggle_defaults["Body"]);
        assert_eq!(variant_mode(&c, 0, "Body").0, VariantMode::Hidden);
        assert_eq!(variant_mode(&c, 1, "Body").0, VariantMode::Unchanged);
        assert_eq!(base_mode(&c, "Body").0, BaseMode::Full);
        // Unchanged drops the override, as it equals the Base
        set_variant_mode(&mut c, 0, "Body", VariantMode::Unchanged);
        assert!(c.variants[0].toggle_defaults.is_empty());
        // hidden in the Base: the variant shows it Hidden until it is set Unchanged (an override on) or Decimated
        set_base_mode(&mut c, "Body", BaseMode::Hidden);
        assert_eq!(variant_mode(&c, 1, "Body").0, VariantMode::Hidden);
        set_variant_mode(&mut c, 1, "Body", VariantMode::Unchanged);
        assert!(c.variants[1].toggle_defaults["Body"]);
        set_variant_mode(&mut c, 0, "Body", VariantMode::Decimated);
        assert!(c.variants[0].toggle_defaults["Body"]);
        assert_eq!(variant_mode(&c, 0, "Body").0, VariantMode::Decimated);
        // Removed leaves the start states alone
        set_variant_mode(&mut c, 1, "Body", VariantMode::Removed);
        assert!(c.variants[1].toggle_defaults["Body"]);
    }

    #[test]
    fn a_decimated_mesh_in_a_variant_is_a_copy_shown_instead() {
        let mut c = config();
        set_variant_mode(&mut c, 0, "Body", VariantMode::Decimated);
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
        assert_eq!(
            variant_mode(&c, 0, "Body"),
            (VariantMode::Decimated, START_RATIO)
        );
        assert_eq!(variant_mode(&c, 1, "Body").0, VariantMode::Unchanged);

        set_variant_ratio(&mut c, 0, "Body", 0.3);
        assert_eq!(c.clones[0].decimation, Some(Decimation { ratio: 0.3 }));
        assert_eq!(variant_mode(&c, 0, "Body"), (VariantMode::Decimated, 0.3));

        // A variant added later removes the copy too.
        c.variants.push(new_variant(&c, "Third".into()));
        assert!(!c.variants[2].keeps("Body_Light"));

        // Removed: the mesh and its copy are gone from the variant; nothing uses the copy, so it is deleted.
        set_variant_mode(&mut c, 0, "Body", VariantMode::Removed);
        assert_eq!(variant_mode(&c, 0, "Body").0, VariantMode::Removed);
        assert!(c.clones.is_empty());
        assert!(c.variants.iter().all(|v| !v.removed.contains("Body_Light")));
        assert_eq!(c.variants[0].removed.iter().collect::<Vec<_>>(), ["Body"]);

        // Unchanged again.
        set_variant_mode(&mut c, 0, "Body", VariantMode::Unchanged);
        assert!(c.variants[0].removed.is_empty());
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
        assert_eq!(variant_mode(&c, 1, "Body"), (VariantMode::Decimated, 0.25));
        assert_eq!(variant_mode(&c, 0, "Body").0, VariantMode::Unchanged);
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
        set_variant_mode(&mut c, 0, "Body", VariantMode::Decimated);
        set_variant_mode(&mut c, 1, "Body", VariantMode::Decimated);
        assert_eq!(c.clones.len(), 2);
        assert_eq!(c.clones[1].name, "Body_No hair");
        // Each variant shows its own copy.
        assert!(c.variants[0].keeps("Body_Light") && !c.variants[0].keeps("Body_No hair"));
        assert!(c.variants[1].keeps("Body_No hair") && !c.variants[1].keeps("Body_Light"));
        set_variant_mode(&mut c, 0, "Body", VariantMode::Unchanged);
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
            exclusive_group: String::new(),
            options: Vec::new(),
            start_option: 0,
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
