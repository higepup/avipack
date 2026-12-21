use std::path::{Path, PathBuf};

use avipack_core::config::Platform;
use avipack_core::derived::{AttachMode, DerivedData, TextureSetSource};
use avipack_core::model::additional;
use avipack_i18n::FluentArgs;
use eframe::egui::{self, Align2, RichText, Sense, Vec2, vec2};

use super::config::texture_menu::Subject;
use super::wire_view::{self, BaseColors, Layer, Look, Scene, SurfaceLayer, WireView};
use super::{View, config, file_dialog, file_name};
use crate::inputs::{
    AdditionalInput, MODEL_EXTENSIONS, Role, TEXTURE_EXTENSIONS, is_unity_project,
};
use crate::state::{AppState, PlacedModel, Placement};
use crate::theme::{self, Palette};
use crate::widgets::{self, Dropdown, MenuEntry, Section, SegItem, Slider};

/// The Inputs tab (doc/ui/inputs.md, user input section): model (required), additional models (task 043), textures,
/// Unity project (one line, only when the project is built for Unity), and "Read files again". Files can also be dropped anywhere on the window (see
/// `main.rs`). With additional models, their placement preview (task 050) is a column on the right of a wide page,
/// else under the Additional models box.
#[derive(Default)]
pub struct InputSection {
    /// The model files whose collection list is open (task 071).
    collections_open: std::collections::BTreeSet<PathBuf>,
    /// The additional model the placement preview shows (its name was clicked or its settings changed); none = the
    /// first.
    picked: Option<PathBuf>,
    placement: Placer,
    /// The base colour texture of each material, for the Texture look (task 054): made again when the derived
    /// data (revision) or the texture choices change.
    bases: wire_view::BaseColorCache,
}

/// The placement preview's view and how it draws the models (task 054; kept while the app runs).
#[derive(Default)]
struct Placer {
    view: WireView,
    look: Look,
}

impl InputSection {
    /// The base colour texture each material uses now: the texture assignment with the user's choices (as the
    /// Textures page shows it) when there is a config, else the derive's automatic one. Empty before the first
    /// derive.
    fn base_colors(&mut self, state: &AppState) -> std::sync::Arc<BaseColors> {
        let open = state.project.as_ref();
        self.bases.get(
            state.revision,
            open.and_then(|o| o.derived.as_ref()),
            open.and_then(|o| o.config.as_ref()),
        )
    }
}

/// What a button asked for; applied after drawing, when `state` is free again.
enum Action {
    Add(Role, Vec<PathBuf>),
    Remove(PathBuf),
    /// An additional model's file replaced by another one (task 045).
    Change(PathBuf, PathBuf),
    Mode(PathBuf, AttachMode),
    Bone(PathBuf, Option<String>),
    /// Moves an additional model (task 050, metres).
    Offset(PathBuf, [f32; 3]),
    /// Shows an additional model in the placement preview.
    Pick(PathBuf),
    Derive,
    /// Reads these inputs again on their own (task 060).
    ReadAgain(Vec<PathBuf>),
    /// Picks or leaves out a model file's collection (task 071).
    Collection(PathBuf, String, bool),
    /// Opens or closes a model file's collection list.
    ToggleCollections(PathBuf),
}

impl Action {
    /// The additional model the action is about, which the placement preview then shows.
    fn additional(&self) -> Option<&Path> {
        match self {
            Action::Change(_, p)
            | Action::Mode(p, _)
            | Action::Bone(p, _)
            | Action::Offset(p, _)
            | Action::Pick(p) => Some(p),
            _ => None,
        }
    }
}

/// An offset slider covers this many centimetres each way when dragged; a typed value may go to [`OFFSET_MAX`].
const OFFSET_DRAG: f32 = 50.0;
const OFFSET_MAX: f32 = 1000.0;
/// The width of one offset slider.
const OFFSET_WIDTH: f32 = 110.0;

/// A small box with a short type mark (`3D`, `SP`, `DIR`) in front of a file.
fn icon(ui: &mut egui::Ui, p: &Palette, text: &str) {
    let size = theme::metrics(ui.ctx()).thumbnail_size;
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    ui.painter()
        .rect_filled(rect, 0.0, p.accent.gamma_multiply(0.2));
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        egui::FontId::monospace(9.0),
        p.accent,
    );
}

/// The file's name, its full path on hover, and a note when it no longer exists.
fn name(ui: &mut egui::Ui, state: &AppState, p: &Palette, path: &Path) -> egui::Response {
    let r = ui
        .add(egui::Label::new(file_name(path)).sense(Sense::click()))
        .on_hover_text(path.display().to_string());
    missing(ui, state, p, path);
    r
}

/// A note when the input no longer exists.
fn missing(ui: &mut egui::Ui, state: &AppState, p: &Palette, path: &Path) {
    if !path.exists() {
        ui.colored_label(p.error, state.i18n.tr("inputs-missing"))
            .on_hover_text(state.i18n.tr("inputs-missing-hint"));
    }
}

/// The `[ Read again ]` button of an input's row (task 060), shown once the input was read: reads `paths` again
/// on their own, even unchanged, while the other inputs keep what was read before.
fn read_again_button(ui: &mut egui::Ui, state: &AppState, paths: &[PathBuf]) -> bool {
    if !state.can_read_again(paths) {
        return false;
    }
    widgets::button_icon(
        ui,
        widgets::Icon::Refresh,
        state.i18n.tr("inputs-read-again"),
    )
    .on_hover_text(state.i18n.tr("inputs-read-again-hint"))
    .clicked()
}

/// The right-click menu of an input's row (task 060): "Read again", greyed out until the input was read. True when
/// picked.
fn read_again_menu(state: &AppState, target: &egui::Response, paths: &[PathBuf]) -> bool {
    let mut picked = false;
    target.context_menu(|ui| {
        let p = theme::palette(ui);
        let first = state.i18n.tr("inputs-read-again-first");
        let disabled = (!state.can_read_again(paths)).then_some(first.as_str());
        let text = state.i18n.tr("inputs-read-again");
        let hint = state.i18n.tr("inputs-read-again-hint");
        if widgets::menu_row(ui, &p, &text, None, false, disabled)
            .on_hover_text(hint)
            .clicked()
        {
            picked = true;
            ui.close();
        }
    });
    picked
}

/// An input's row with its right-click menu (task 060). The menu's target lies under the row's own widgets (the
/// row's place from the last frame, sensed before them), so their clicks and menus stay theirs; a right-click
/// anywhere else on the row opens it.
fn input_row<R>(
    ui: &mut egui::Ui,
    state: &AppState,
    paths: &[PathBuf],
    picked: &mut bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let id = ui.make_persistent_id(("input-row", paths.first()));
    let last: Option<egui::Rect> = ui.data(|d| d.get_temp(id));
    let under = last.map(|r| ui.interact(r, id, Sense::click()));
    let inner = ui.horizontal(add);
    ui.data_mut(|d| d.insert_temp(id, inner.response.rect));
    if let Some(r) = under
        && read_again_menu(state, &r, paths)
    {
        *picked = true;
    }
    inner.inner
}

/// The line "Collections: 3 of 5" under a model's row (task 071), only for a `.blend` with two or more collections
/// holding meshes or armatures; clicked, it opens the tree with a checkbox per collection. The tree is the last read's
/// (`last`, kept while the inputs changed since); the checkboxes show the picks the inputs have now.
fn collections_ui(
    ui: &mut egui::Ui,
    state: &AppState,
    p: &Palette,
    last: Option<&DerivedData>,
    path: &Path,
    open: bool,
) -> Option<Action> {
    use avipack_core::model::collections;
    let inputs = &state.project.as_ref()?.inputs;
    let tree = crate::state::collection_tree(inputs, last?, path)?;
    if !collections::offered(tree) {
        return None;
    }
    let picks = inputs.picks(path);
    let read = collections::read(tree, picks);
    let mut action = None;
    let indent = theme::metrics(ui.ctx()).thumbnail_size;
    ui.horizontal(|ui| {
        ui.add_space(indent);
        let mut args = FluentArgs::new();
        args.set("picked", read.values().filter(|r| **r).count());
        args.set("total", tree.len());
        let arrow = if open { "▾" } else { "▸" };
        let text = format!(
            "{} {arrow}",
            state.i18n.tr_args("inputs-collections", &args)
        );
        if widgets::ghost(ui, text).clicked() {
            action = Some(Action::ToggleCollections(path.to_owned()));
        }
        widgets::tip(ui, state.i18n.tr("inputs-collections-hint"));
    });
    if !open {
        return action;
    }
    let depth = |c: &avipack_core::derived::ModelCollection| {
        let mut d = 0;
        let mut parent = c.parent.as_ref();
        while let Some(name) = parent {
            d += 1;
            parent = tree
                .iter()
                .find(|x| &x.name == name)
                .and_then(|x| x.parent.as_ref());
        }
        d
    };
    for c in tree {
        ui.horizontal(|ui| {
            ui.add_space(indent * (2 + depth(c)) as f32);
            let parent_read = c
                .parent
                .as_ref()
                .is_none_or(|p| read.get(p).copied().unwrap_or(true));
            let mut on = collections::own_pick(c, picks);
            let r = ui.push_id(("collection", path, &c.name), |ui| {
                widgets::checkbox_enabled(ui, parent_read, &mut on, &c.name)
            });
            let r = if parent_read {
                r.inner
            } else {
                r.inner
                    .on_disabled_hover_text(state.i18n.tr("inputs-collections-parent-off"))
            };
            if on != collections::own_pick(c, picks) {
                action = Some(Action::Collection(path.to_owned(), c.name.clone(), on));
            }
            let mut args = FluentArgs::new();
            args.set("meshes", c.meshes);
            args.set("armatures", c.armatures);
            let holds = state.i18n.tr_args("inputs-collections-holds", &args);
            if !holds.is_empty() {
                ui.label(RichText::new(holds).color(p.muted));
            }
            if c.excluded {
                ui.label(
                    RichText::new(state.i18n.tr("inputs-collections-excluded")).color(p.muted),
                );
            }
            r
        });
    }
    action
}

/// What a texture input's menu offers: an image is a file; a `.spp` its texture sets; a folder the sets and loose
/// files read from it. `None` before the inputs were read.
fn texture_subject(derived: Option<&DerivedData>, path: &Path) -> Option<Subject> {
    let d = derived?;
    if avipack_core::textures::ingest::format_of(path).is_some() {
        return Some(Subject::File {
            path: path.display().to_string(),
            material: None,
            slot: None,
        });
    }
    let inside = |p: &str| Path::new(p).starts_with(path);
    let sets: Vec<String> = d
        .texture_sets
        .iter()
        .filter(|s| match &s.source {
            TextureSetSource::Painter { spp, .. } => Path::new(spp) == path,
            TextureSetSource::Files => s.maps.iter().any(|m| inside(&m.image.path)),
        })
        .map(|s| s.name.clone())
        .collect();
    let files: Vec<String> = d
        .texture_files
        .iter()
        .filter(|f| inside(&f.image.path))
        .map(|f| f.image.path.clone())
        .collect();
    (!sets.is_empty() || !files.is_empty()).then_some(Subject::Group { sets, files })
}

/// What was read from a texture input: a Painter project's texture sets.
fn texture_meta(state: &AppState, derived: Option<&DerivedData>, path: &Path) -> Option<String> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if ext != "spp" {
        return None;
    }
    let d = derived?;
    let count = d
        .texture_sets
        .iter()
        .filter(|s| matches!(&s.source, TextureSetSource::Painter { spp, .. } if Path::new(spp) == path))
        .count();
    let mut args = FluentArgs::new();
    args.set("count", count);
    Some(state.i18n.tr_args("inputs-spp-read", &args))
}

impl View for InputSection {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let placement = state.placement_wireframes();
        let Some(open) = &state.project else {
            return;
        };
        let busy = state.job.is_some();
        let inputs = &open.inputs;
        let p = theme::palette(ui);
        let gap = theme::metrics(ui.ctx()).section_gap;
        let derived = open.derived.as_ref().filter(|_| !open.needs_derive);
        let tr = |k: &str| state.i18n.tr(k);
        let mut action = None;
        let remove = tr("inputs-remove");
        // The texture menus edit a copy of the config (made while one is open), saved after drawing.
        let mut menu_config = None;
        let picked = self
            .picked
            .clone()
            .filter(|p| inputs.additional.iter().any(|a| &a.path == p))
            .or_else(|| inputs.additional.first().map(|a| a.path.clone()));
        // a "Read files again" button in the preview's placeholder
        let read_clicked = std::cell::Cell::new(false);
        // the base colours only for the Texture look
        let bases = (picked.is_some() && self.placement.look == Look::Texture)
            .then(|| self.base_colors(state));
        let preview = |view: &mut Placer, ui: &mut egui::Ui, outer: Vec2| {
            if let Some(picked) = &picked {
                let shown = Shown {
                    placement: placement.as_ref(),
                    picked,
                    bases: bases.as_deref(),
                };
                placement_box(ui, view, state, &shown, outer, &read_clicked);
            }
        };

        wire_view::with_column(
            ui,
            gap,
            picked.is_some(),
            &mut self.placement,
            |view, ui, under| {
                ui.add_enabled_ui(!busy, |ui| {
                    // Model
                    Section::new(tr("inputs-model"))
                        .icon(crate::widgets::Icon::Mesh)
                        .tag(tr("inputs-required"), true)
                        .tip(tr("inputs-drop-hint"))
                        .show(ui, |ui| {
                            let paths: Vec<PathBuf> = inputs.model.iter().cloned().collect();
                            let mut again = false;
                            input_row(ui, state, &paths, &mut again, |ui| match &inputs.model {
                                Some(path) => {
                                    icon(ui, &p, "3D");
                                    let r = name(ui, state, &p, path);
                                    if read_again_menu(state, &r, &paths) {
                                        action = Some(Action::ReadAgain(paths.clone()));
                                    }
                                    // the model alone, without the additional models merged in
                                    if let Some(model) = derived
                                        .and_then(|d| d.main_model.as_ref().or(d.model.as_ref()))
                                    {
                                        let mut args = FluentArgs::new();
                                        args.set("meshes", model.meshes.len());
                                        args.set(
                                            "bones",
                                            model.armature.as_ref().map_or(0, |a| a.bones.len()),
                                        );
                                        ui.label(
                                            RichText::new(
                                                state.i18n.tr_args("inputs-model-read", &args),
                                            )
                                            .color(p.success),
                                        );
                                    } else {
                                        ui.label(
                                            RichText::new(tr("inputs-not-read")).color(p.muted),
                                        );
                                    }
                                    // next to what was read; ✕ at the right edge
                                    if read_again_button(ui, state, &paths) {
                                        action = Some(Action::ReadAgain(paths.clone()));
                                    }
                                    if widgets::button_icon(
                                        ui,
                                        widgets::Icon::File,
                                        tr("inputs-change-model"),
                                    )
                                    .clicked()
                                        && let Some(p) = pick_model(state)
                                    {
                                        action = Some(Action::Add(Role::Model, vec![p]));
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if widgets::close_button(ui, &remove).clicked() {
                                                action = Some(Action::Remove(path.clone()));
                                            }
                                        },
                                    );
                                }
                                None => {
                                    ui.label(
                                        RichText::new(tr("inputs-model-missing")).color(p.error),
                                    );
                                    if widgets::button_icon(
                                        ui,
                                        widgets::Icon::File,
                                        tr("inputs-pick-model"),
                                    )
                                    .clicked()
                                        && let Some(p) = pick_model(state)
                                    {
                                        action = Some(Action::Add(Role::Model, vec![p]));
                                    }
                                }
                            });
                            if again {
                                action = Some(Action::ReadAgain(paths.clone()));
                            }
                            if let Some(path) = &inputs.model
                                && let Some(a) = collections_ui(
                                    ui,
                                    state,
                                    &p,
                                    open.derived.as_ref(),
                                    path,
                                    self.collections_open.contains(path),
                                )
                            {
                                action = Some(a);
                            }
                        });
                    ui.add_space(gap);

                    // Additional models (task 043)
                    Section::new(tr("inputs-additional"))
                        .icon(crate::widgets::Icon::Mesh)
                        .tag(tr("inputs-optional"), false)
                        .tip(tr("inputs-additional-hint"))
                        .show(ui, |ui| {
                            let several = inputs.additional.len() > 1;
                            for (i, add) in inputs.additional.iter().enumerate() {
                                if i > 0 {
                                    // room between the models, and a line (task 050)
                                    ui.add_space(gap / 2.0);
                                    widgets::rule(ui);
                                    ui.add_space(gap / 2.0);
                                }
                                let last = open.derived.as_ref();
                                let shown = several && picked.as_ref() == Some(&add.path);
                                let row = Row {
                                    index: i,
                                    shown,
                                    remove: &remove,
                                    collections_open: self.collections_open.contains(&add.path),
                                };
                                if let Some(a) =
                                    additional_row(ui, state, &p, (derived, last), add, &row)
                                {
                                    action = Some(a);
                                }
                            }
                            if !inputs.additional.is_empty() {
                                ui.add_space(gap);
                            }
                            if under && picked.is_some() {
                                preview(
                                    view,
                                    ui,
                                    wire_view::inline_size(ui, &theme::metrics(ui.ctx())),
                                );
                                ui.add_space(gap);
                            }
                            if widgets::button_icon(
                                ui,
                                widgets::Icon::File,
                                tr("inputs-pick-additional"),
                            )
                            .clicked()
                                && let Some(files) = file_dialog(state)
                                    .add_filter(tr("filter-models"), MODEL_EXTENSIONS)
                                    .pick_files()
                            {
                                action = Some(Action::Add(Role::AdditionalModel, files));
                            }
                        });
                    ui.add_space(gap);

                    // Textures
                    Section::new(tr("inputs-textures"))
                        .icon(crate::widgets::Icon::Image)
                        .tag(tr("inputs-optional"), false)
                        .tip(tr("inputs-textures-hint"))
                        .show(ui, |ui| {
                            for path in &inputs.textures {
                                let paths = vec![path.clone()];
                                let mut again = false;
                                input_row(ui, state, &paths, &mut again, |ui| {
                                    let subject = texture_subject(derived, path);
                                    let image =
                                        avipack_core::textures::ingest::format_of(path).is_some();
                                    if image {
                                        let r = crate::thumbnails::show_target(
                                            ui,
                                            &state.thumbnails,
                                            path,
                                            theme::metrics(ui.ctx()).thumbnail_size,
                                            &p,
                                            &state.i18n,
                                            || {
                                                config::texture_role_label(
                                                    &state.i18n,
                                                    derived,
                                                    &path.display().to_string(),
                                                )
                                            },
                                        );
                                        if let Some(s) = &subject {
                                            config::input_texture_menu(
                                                ui,
                                                state,
                                                &r,
                                                s,
                                                &mut menu_config,
                                            );
                                        }
                                    } else if path.is_dir() {
                                        icon(ui, &p, "DIR");
                                    } else {
                                        icon(ui, &p, "SP");
                                    }
                                    match &subject {
                                        // The name is the menu's target too (the only one of a `.spp` or folder).
                                        Some(s) => {
                                            let r = ui
                                                .add(
                                                    egui::Label::new(file_name(path))
                                                        .sense(egui::Sense::click()),
                                                )
                                                .on_hover_text(path.display().to_string());
                                            config::input_texture_menu(
                                                ui,
                                                state,
                                                &r,
                                                s,
                                                &mut menu_config,
                                            );
                                            if !path.exists() {
                                                ui.colored_label(
                                                    p.error,
                                                    state.i18n.tr("inputs-missing"),
                                                )
                                                .on_hover_text(
                                                    state.i18n.tr("inputs-missing-hint"),
                                                );
                                            }
                                        }
                                        None => {
                                            let r = name(ui, state, &p, path);
                                            if read_again_menu(state, &r, &paths) {
                                                action = Some(Action::ReadAgain(paths.clone()));
                                            }
                                        }
                                    }
                                    match texture_meta(state, derived, path) {
                                        Some(m) => {
                                            ui.label(RichText::new(m).color(p.success));
                                        }
                                        None => {
                                            let k = if image {
                                                "inputs-texture-image"
                                            } else if path.is_dir() {
                                                "inputs-texture-folder"
                                            } else {
                                                "inputs-not-read"
                                            };
                                            ui.label(RichText::new(tr(k)).color(p.muted));
                                        }
                                    }
                                    if read_again_button(ui, state, &paths) {
                                        action = Some(Action::ReadAgain(paths.clone()));
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if widgets::close_button(ui, &remove).clicked() {
                                                action = Some(Action::Remove(path.clone()));
                                            }
                                        },
                                    );
                                });
                                if again {
                                    action = Some(Action::ReadAgain(paths));
                                }
                            }
                            ui.horizontal(|ui| {
                                if widgets::button_icon(
                                    ui,
                                    widgets::Icon::Image,
                                    tr("inputs-pick-texture-files"),
                                )
                                .clicked()
                                    && let Some(files) = file_dialog(state)
                                        .add_filter(tr("filter-textures"), TEXTURE_EXTENSIONS)
                                        .pick_files()
                                {
                                    action = Some(Action::Add(Role::Texture, files));
                                }
                                if widgets::button_icon(
                                    ui,
                                    widgets::Icon::Folder,
                                    tr("inputs-pick-texture-folder"),
                                )
                                .clicked()
                                    && let Some(dir) = file_dialog(state).pick_folder()
                                {
                                    action = Some(Action::Add(Role::Texture, vec![dir]));
                                }
                                // every texture input at once (task 060)
                                if inputs.textures.len() > 1
                                    && state.can_read_again(&inputs.textures)
                                {
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if widgets::button_icon(
                                                ui,
                                                widgets::Icon::Refresh,
                                                tr("inputs-read-textures-again"),
                                            )
                                            .on_hover_text(tr("inputs-read-again-hint"))
                                            .clicked()
                                            {
                                                action = Some(Action::ReadAgain(
                                                    inputs.textures.clone(),
                                                ));
                                            }
                                        },
                                    );
                                }
                            });
                        });

                    // Unity project: only read for Unity; while Unity is off it is kept but not shown.
                    if open.targets().has(Platform::Unity) {
                        ui.add_space(gap);
                        Section::new(tr("inputs-unity"))
                            .icon(crate::widgets::Icon::Folder)
                            .tag(tr("inputs-optional"), false)
                            .tip(tr("inputs-unity-hint"))
                            .inline()
                            .show(ui, |ui| {
                                let paths: Vec<PathBuf> =
                                    inputs.unity_project.iter().cloned().collect();
                                if let Some(path) = &inputs.unity_project {
                                    let r = name(ui, state, &p, path);
                                    if read_again_menu(state, &r, &paths) {
                                        action = Some(Action::ReadAgain(paths.clone()));
                                    }
                                    if path.exists() && !is_unity_project(path) {
                                        ui.colored_label(p.warning, tr("inputs-unity-not-project"));
                                    }
                                }
                                let pick = if inputs.unity_project.is_some() {
                                    "inputs-change-unity"
                                } else {
                                    "inputs-pick-unity"
                                };
                                if widgets::button_icon(ui, widgets::Icon::Folder, tr(pick))
                                    .clicked()
                                    && let Some(dir) = file_dialog(state).pick_folder()
                                {
                                    action = Some(Action::Add(Role::UnityProject, vec![dir]));
                                }
                                if let Some(path) = &inputs.unity_project {
                                    if read_again_button(ui, state, &paths) {
                                        action = Some(Action::ReadAgain(paths.clone()));
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if widgets::close_button(ui, &remove).clicked() {
                                                action = Some(Action::Remove(path.clone()));
                                            }
                                        },
                                    );
                                }
                            });
                    }
                });

                ui.add_space(gap * 2.0);
                let row = egui::vec2(ui.available_width(), theme::metrics(ui.ctx()).row_height);
                ui.allocate_ui_with_layout(
                    row,
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        let label = if open.derived.is_some() {
                            tr("derive-run-again")
                        } else {
                            tr("derive-run")
                        };
                        let r = widgets::primary_icon(
                            ui,
                            state.can_derive(),
                            widgets::Icon::Refresh,
                            label,
                        );
                        let r = if inputs.is_ready() {
                            r
                        } else {
                            r.on_hover_text(tr("derive-needs-model"))
                        };
                        if r.clicked() {
                            action = Some(Action::Derive);
                        }
                        if open.needs_derive && inputs.is_ready() && !busy {
                            ui.colored_label(p.warning, tr("derive-outdated"));
                        }
                    },
                );
            },
            preview,
        );

        if let Some(cfg) = menu_config {
            state.set_config(cfg);
        }
        if read_clicked.get() {
            action = Some(Action::Derive);
        }
        if let Some(p) = action.as_ref().and_then(Action::additional) {
            self.picked = Some(p.to_owned());
        }
        match action {
            Some(Action::Add(role, paths)) => state.add_inputs(Some(role), paths),
            Some(Action::Remove(p)) => state.remove_input(&p),
            Some(Action::Change(old, new)) => state.change_additional(&old, new),
            Some(Action::Mode(p, mode)) => state.set_additional_mode(&p, mode),
            Some(Action::Bone(p, bone)) => state.set_additional_bone(&p, bone),
            Some(Action::Offset(p, offset)) => state.set_additional_offset(&p, offset),
            Some(Action::Pick(_)) => {}
            Some(Action::Derive) => state.start_derive(Some(ui.ctx().clone())),
            Some(Action::ReadAgain(paths)) => state.read_again(paths, Some(ui.ctx().clone())),
            Some(Action::Collection(p, name, picked)) => {
                state.set_collection_pick(&p, &name, picked);
            }
            Some(Action::ToggleCollections(p)) if !self.collections_open.remove(&p) => {
                self.collections_open.insert(p);
            }
            Some(Action::ToggleCollections(_)) => {}
            None => {}
        }
    }
}

/// Where an additional model's row is: its index, whether the placement preview shows it (marked only when there
/// are several), the close button's label.
struct Row<'a> {
    index: usize,
    shown: bool,
    remove: &'a str,
    /// Its collection list is open (task 071).
    collections_open: bool,
}

/// One additional model: its file and what was read, then how it is attached ("Follows the armature" |
/// "Attached to a bone") and, when attached to a bone, which one (Automatic = the head), then its offset (task
/// 050). Clicking its name shows it in the placement preview.
fn additional_row(
    ui: &mut egui::Ui,
    state: &AppState,
    p: &Palette,
    // what was read (none while the inputs changed since) and the last derived data, whose main model's bones
    // stay right while the inputs change
    (derived, last): (Option<&DerivedData>, Option<&DerivedData>),
    add: &AdditionalInput,
    row: &Row<'_>,
) -> Option<Action> {
    let (index, remove) = (row.index, row.remove);
    let tr = |k: &str| state.i18n.tr(k);
    let mut action = None;
    let read = derived.and_then(|d| {
        d.additional_models
            .iter()
            .find(|m| Path::new(&m.path) == add.path)
    });
    let paths = vec![add.path.clone()];
    let mut again = false;
    input_row(ui, state, &paths, &mut again, |ui| {
        icon(ui, p, "3D");
        let text = RichText::new(file_name(&add.path));
        let text = if row.shown {
            text.color(p.accent).strong()
        } else {
            text
        };
        let r = ui
            .add(egui::Label::new(text).sense(Sense::click()))
            .on_hover_text(format!(
                "{}\n{}",
                add.path.display(),
                tr("inputs-additional-show")
            ));
        if r.clicked() {
            action = Some(Action::Pick(add.path.clone()));
        }
        if read_again_menu(state, &r, &paths) {
            action = Some(Action::ReadAgain(paths.clone()));
        }
        if !add.path.exists() {
            ui.colored_label(p.error, tr("inputs-missing"))
                .on_hover_text(tr("inputs-missing-hint"));
        }
        match read {
            Some(m) => {
                let mut args = FluentArgs::new();
                args.set("meshes", m.meshes.len());
                args.set("bones", m.added_bones.len());
                // shared bones: matched by name or through the humanoid rig (task 044)
                args.set("matched", m.bones.len().saturating_sub(m.added_bones.len()));
                ui.label(
                    RichText::new(state.i18n.tr_args("inputs-additional-read", &args))
                        .color(p.success),
                );
                if !m.humanoid_bones.is_empty() {
                    let mut args = FluentArgs::new();
                    args.set("count", m.humanoid_bones.len());
                    let pairs: Vec<String> = m
                        .humanoid_bones
                        .iter()
                        .map(|(a, b)| format!("{a} → {b}"))
                        .collect();
                    ui.label(
                        RichText::new(state.i18n.tr_args("inputs-additional-humanoid", &args))
                            .color(p.muted),
                    )
                    .on_hover_text(format!(
                        "{}\n{}",
                        tr("inputs-additional-humanoid-hint"),
                        pairs.join("\n")
                    ));
                }
                let renamed: Vec<String> = m
                    .meshes
                    .iter()
                    .chain(&m.materials)
                    .chain(m.bones.iter().filter(|(a, _)| {
                        // matched, not renamed (tasks 044, 055)
                        !m.humanoid_bones.contains_key(*a) && !m.placed_bones.contains_key(*a)
                    }))
                    .filter(|(a, b)| a != b)
                    .map(|(a, b)| format!("{a} → {b}"))
                    .collect();
                if !renamed.is_empty() {
                    let mut args = FluentArgs::new();
                    args.set("count", renamed.len());
                    ui.label(
                        RichText::new(state.i18n.tr_args("inputs-additional-renamed", &args))
                            .color(p.warning),
                    )
                    .on_hover_text(format!(
                        "{}\n{}",
                        tr("inputs-additional-renamed-hint"),
                        renamed.join("\n")
                    ));
                }
            }
            None => {
                ui.label(RichText::new(tr("inputs-not-read")).color(p.muted));
            }
        }
        // like the model's row: Read again and Change… next to what was read, ✕ on the right (task 045)
        if read_again_button(ui, state, &paths) {
            action = Some(Action::ReadAgain(paths.clone()));
        }
        if widgets::button_icon(ui, widgets::Icon::File, tr("inputs-change-additional")).clicked()
            && let Some(new) = pick_model(state)
        {
            action = Some(Action::Change(add.path.clone(), new));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::close_button(ui, remove).clicked() {
                action = Some(Action::Remove(add.path.clone()));
            }
        });
    });
    if again {
        action = Some(Action::ReadAgain(paths));
    }
    if let Some(a) = collections_ui(ui, state, p, last, &add.path, row.collections_open) {
        action = Some(a);
    }
    ui.horizontal(|ui| {
        ui.add_space(theme::metrics(ui.ctx()).thumbnail_size);
        let mut mode = add.settings.mode;
        let items = [
            SegItem::new(AttachMode::ArmatureLinked, tr("inputs-additional-linked")),
            SegItem::new(AttachMode::Parented, tr("inputs-additional-parented")),
        ];
        if widgets::seg(ui, &mut mode, &items) {
            action = Some(Action::Mode(add.path.clone(), mode));
        }
        if mode == AttachMode::Parented {
            ui.label(tr("inputs-additional-bone"));
            // the main model's bones (an additional model never attaches to another one's)
            let main = last.and_then(|d| d.main_model.as_ref().or(d.model.as_ref()));
            let armature = main.and_then(|m| m.armature.as_ref());
            let automatic = armature.and_then(additional::default_bone);
            let auto_text = match &automatic {
                Some(b) => {
                    let mut args = FluentArgs::new();
                    args.set("bone", b.clone());
                    state.i18n.tr_args("inputs-additional-bone-auto", &args)
                }
                None => tr("inputs-additional-bone-auto-none"),
            };
            let mut entries = vec![MenuEntry::item(None, auto_text.clone())];
            if let Some(a) = armature {
                entries.extend(
                    a.bones
                        .iter()
                        .filter(|b| !a.added_bones.contains_key(&b.name))
                        .map(|b| MenuEntry::item(Some(b.name.clone()), b.name.clone())),
                );
            }
            let mut bone = add.settings.bone.clone();
            let unknown = bone
                .as_ref()
                .is_some_and(|b| armature.is_some_and(|a| !a.bones.iter().any(|x| &x.name == b)));
            let shown = bone.clone().unwrap_or(auto_text);
            let hover = tr("inputs-additional-bone-unknown");
            let mut dropdown = Dropdown::new(("additional-bone", index), shown)
                .warn(unknown)
                .search_hint(tr("config-search"));
            if unknown {
                dropdown = dropdown.hover(&hover);
            }
            if dropdown.show(ui, &mut bone, &entries) {
                action = Some(Action::Bone(add.path.clone(), bone));
            }
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(theme::metrics(ui.ctx()).thumbnail_size);
        ui.label(tr("inputs-additional-offset"));
        widgets::tip(ui, tr("inputs-additional-offset-hint"));
        // centimetres on screen, metres in the settings
        let mut offset = add.settings.offset;
        let mut changed = false;
        for (i, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
            let mut cm = offset[i] * 100.0;
            let r = ui.push_id(("offset", index, i), |ui| {
                Slider::new(&mut cm, -OFFSET_DRAG..=OFFSET_DRAG)
                    .clamp(-OFFSET_MAX..=OFFSET_MAX)
                    .label(axis)
                    .decimals(1)
                    .width(OFFSET_WIDTH)
                    .show(ui)
            });
            if r.inner.changed() {
                offset[i] = cm / 100.0;
                changed = true;
            }
        }
        if offset != [0.0; 3] && widgets::ghost(ui, tr("inputs-additional-offset-reset")).clicked()
        {
            offset = [0.0; 3];
            changed = true;
        }
        if changed {
            action = Some(Action::Offset(add.path.clone(), offset));
        }
    });
    action
}

/// What the placement preview shows: the models' wireframes, the picked additional model and, for the Texture look,
/// each material's base colour texture.
struct Shown<'a> {
    placement: Option<&'a std::sync::Arc<Placement>>,
    picked: &'a Path,
    bases: Option<&'a BaseColors>,
}

/// The placement preview of the additional model `shown.picked` (task 050), in a box of its own `outer` size: the
/// main model faint, the other additional models dimmer, the picked one in the accent colour, each moved by its
/// offset. Solid fills the faces (the main model and the others in the text colour, the picked one in the accent
/// colour), Texture with each material's base colour texture (task 054). Its placeholders say when the files are to
/// be read first, with the button; `clicked` is set when it is used.
fn placement_box(
    ui: &mut egui::Ui,
    placer: &mut Placer,
    state: &AppState,
    shown: &Shown<'_>,
    outer: Vec2,
    clicked: &std::cell::Cell<bool>,
) {
    let Some(open) = &state.project else {
        return;
    };
    let picked = shown.picked;
    let read = super::ReadFiles::of(state);
    let p = theme::palette(ui);
    let m = theme::metrics(ui.ctx());
    let model = file_name(picked);
    let tr_args = |k: &str, args: &[(&str, String)]| {
        let mut a = FluentArgs::new();
        for (n, v) in args {
            a.set(*n, v.clone());
        }
        state.i18n.tr_args(k, &a)
    };
    let title = tr_args("inputs-placement", &[("model", model.clone())]);
    let thumbs = &state.thumbnails;
    wire_view::boxed(
        ui,
        &m,
        title,
        state.i18n.tr("inputs-placement-hint"),
        outer,
        |ui, size| {
            let look = &mut placer.look;
            let size = wire_view::switch_row(ui, &p, size, |ui| {
                wire_view::look_switch(ui, &state.i18n, look);
                match shown.bases {
                    Some(b) if *look == Look::Texture && b.is_empty() => {
                        Some(state.i18n.tr("inputs-placement-no-textures"))
                    }
                    Some(b) if *look == Look::Texture => {
                        wire_view::textures_note(ui, &state.i18n, thumbs, b.values())
                    }
                    _ => None,
                }
            });
            let look = placer.look;
            let view = &mut placer.view;
            let mut placeholder = |ui: &mut egui::Ui, text: &str| {
                if view.placeholder(
                    ui,
                    &p,
                    &m,
                    size,
                    text,
                    Some(&mut |ui| super::read_files_button(ui, &state.i18n, read)),
                ) {
                    clicked.set(true);
                }
            };
            // the meshes that are Off are not in the wires (doc/ui/previews.md, previews leave Off meshes out): a model
            // can have none left
            let main = shown
                .placement
                .and_then(|w| w.main.as_ref().map(|main| (w, main)));
            let Some((wires, main)) = main else {
                placeholder(ui, &state.i18n.tr("inputs-placement-missing"));
                return;
            };
            let main_bounds = main.wire.bounds();
            let offset_of = |path: &Path| {
                open.inputs
                    .additional
                    .iter()
                    .find(|a| a.path == path)
                    .map_or([0.0; 3], |a| a.settings.offset)
            };
            let Some(picked_model) = wires
                .additional
                .iter()
                .find(|(path, _)| path == picked)
                .map(|(_, w)| w)
            else {
                let text = tr_args("inputs-placement-not-read", &[("model", model.clone())]);
                placeholder(ui, &text);
                return;
            };
            let Some(picked_bounds) = picked_model.wire.bounds() else {
                let text = tr_args("inputs-placement-off", &[("model", model.clone())]);
                placeholder(ui, &text);
                return;
            };
            // a file from before the faces were written has none to fill
            if look.filled()
                && ((main.surfaces.is_empty() && main_bounds.is_some())
                    || picked_model.surfaces.is_empty())
            {
                placeholder(ui, &state.i18n.tr("preview-no-surface"));
                return;
            }
            let offset = offset_of(picked);
            let others = || {
                wires
                    .additional
                    .iter()
                    .filter(|(path, _)| path != picked)
                    .map(|(path, w)| (w, offset_of(path)))
            };
            let mut layers = Vec::new();
            let mut surfaces = Vec::new();
            if look.filled() {
                // the faces hide the edges: faces only, all sorted together
                let bases = shown.bases.filter(|_| look == Look::Texture);
                let mut add = |placed, plain, offset| {
                    surfaces.extend(faces(ui, thumbs, bases, placed, plain, offset));
                };
                add(main, p.text, [0.0; 3]);
                for (w, o) in others() {
                    add(w, p.text, o);
                }
                add(picked_model, p.accent, offset);
            } else {
                layers.push(Layer {
                    wire: &main.wire,
                    color: p.muted.gamma_multiply(wire_view::CONTEXT_ALPHA * 1.5),
                    offset: [0.0; 3],
                });
                layers.extend(others().map(|(w, offset)| Layer {
                    wire: &w.wire,
                    color: p.muted.gamma_multiply(0.5),
                    offset,
                }));
                layers.push(Layer {
                    wire: &picked_model.wire,
                    color: p.accent,
                    offset,
                });
            }
            let subject = picked.display().to_string();
            let label = tr_args("inputs-placement-label", &[("model", model.clone())]);
            let hint = state.i18n.tr("inputs-placement-hint");
            let scene = Scene {
                subject: &subject,
                // the wires change with the meshes that are Off
                content: {
                    use std::hash::{Hash, Hasher};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    (std::sync::Arc::as_ptr(wires) as usize).hash(&mut h);
                    open.config
                        .as_ref()
                        .map(|c| &c.excluded_meshes)
                        .hash(&mut h);
                    h.finish()
                },
                frame: {
                    let moved = wire_view::moved(picked_bounds, offset);
                    main_bounds.map_or(moved, |b| wire_view::union(b, moved))
                },
                // the model (else this one where it was read): changing the offset does not move the view
                focus: Some(main_bounds.unwrap_or(picked_bounds)),
                layers: &layers,
                surfaces: &surfaces,
                label: &label,
                hint: &hint,
            };
            view.show(ui, &p, &m, size, &scene, |v| {
                wire_view::describe(tr_args, v)
            });
        },
    );
}

/// The faces of `placed`, each material with its base colour texture from `bases` when it is loaded (white shows it
/// as it is), else plain in `plain`; moved by `offset`.
fn faces<'a>(
    ui: &egui::Ui,
    thumbs: &crate::thumbnails::Thumbnails,
    bases: Option<&BaseColors>,
    placed: &'a PlacedModel,
    plain: egui::Color32,
    offset: [f32; 3],
) -> Vec<SurfaceLayer<'a>> {
    placed
        .surfaces
        .iter()
        .map(|(name, surface)| {
            let texture = bases
                .and_then(|b| b.get(name))
                .and_then(|base| wire_view::texture(ui, thumbs, base));
            SurfaceLayer {
                surface,
                texture,
                tint: if texture.is_some() {
                    egui::Color32::WHITE
                } else {
                    plain
                },
                offset,
            }
        })
        .collect()
}

/// One model file from the file dialog. UI tests queue the "picked" file in `AppState::test_picks` instead (a
/// native dialog can't be driven there, so none opens).
fn pick_model(state: &AppState) -> Option<PathBuf> {
    #[cfg(test)]
    {
        state.test_picks.lock().ok()?.pop_front()
    }
    #[cfg(not(test))]
    {
        file_dialog(state)
            .add_filter(state.i18n.tr("filter-models"), MODEL_EXTENSIONS)
            .pick_file()
    }
}
