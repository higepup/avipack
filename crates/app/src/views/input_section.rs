use std::path::{Path, PathBuf};

use avipack_core::config::Platform;
use avipack_core::derived::{AttachMode, DerivedData, TextureSetSource};
use avipack_core::model::additional;
use avipack_i18n::FluentArgs;
use eframe::egui::{self, Align2, RichText, Sense, Vec2, vec2};

use super::config::texture_menu::Subject;
use super::wire_view::{self, Layer, Scene, WireView};
use super::{View, config, file_dialog, file_name};
use crate::inputs::{
    AdditionalInput, MODEL_EXTENSIONS, Role, TEXTURE_EXTENSIONS, is_unity_project,
};
use crate::state::{AppState, Placement};
use crate::theme::{self, Palette};
use crate::widgets::{self, Dropdown, MenuEntry, Section, SegItem, Slider};

/// The Inputs tab (doc/ui.md, user input section): model (required), additional models (task 043), textures,
/// Unity project (one line, only when the project is built for Unity), and "Read files again". Files can also be dropped anywhere on the window (see
/// `main.rs`). With additional models, their placement preview (task 050) is a column on the right of a wide page,
/// else under the Additional models box.
#[derive(Default)]
pub struct InputSection {
    /// The additional model the placement preview shows (its name was clicked or its settings changed); none = the
    /// first.
    picked: Option<PathBuf>,
    placement: WireView,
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
fn name(ui: &mut egui::Ui, state: &AppState, p: &Palette, path: &Path) {
    ui.label(file_name(path))
        .on_hover_text(path.display().to_string());
    if !path.exists() {
        ui.colored_label(p.error, state.i18n.tr("inputs-missing"))
            .on_hover_text(state.i18n.tr("inputs-missing-hint"));
    }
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
        let preview = |view: &mut WireView, ui: &mut egui::Ui, outer: Vec2| {
            if let Some(picked) = &picked {
                placement_box(
                    ui,
                    view,
                    state,
                    placement.as_ref(),
                    picked,
                    outer,
                    &read_clicked,
                );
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
                        .tag(tr("inputs-required"), true)
                        .tip(tr("inputs-drop-hint"))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| match &inputs.model {
                                Some(path) => {
                                    icon(ui, &p, "3D");
                                    name(ui, state, &p, path);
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
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if widgets::close_button(ui, &remove).clicked() {
                                                action = Some(Action::Remove(path.clone()));
                                            }
                                            if widgets::button(ui, tr("inputs-change-model"))
                                                .clicked()
                                                && let Some(p) = pick_model(state)
                                            {
                                                action = Some(Action::Add(Role::Model, vec![p]));
                                            }
                                        },
                                    );
                                }
                                None => {
                                    ui.label(
                                        RichText::new(tr("inputs-model-missing")).color(p.error),
                                    );
                                    if widgets::button(ui, tr("inputs-pick-model")).clicked()
                                        && let Some(p) = pick_model(state)
                                    {
                                        action = Some(Action::Add(Role::Model, vec![p]));
                                    }
                                }
                            });
                        });
                    ui.add_space(gap);

                    // Additional models (task 043)
                    Section::new(tr("inputs-additional"))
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
                            if widgets::button(ui, tr("inputs-pick-additional")).clicked()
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
                        .tag(tr("inputs-optional"), false)
                        .tip(tr("inputs-textures-hint"))
                        .show(ui, |ui| {
                            for path in &inputs.textures {
                                ui.horizontal(|ui| {
                                    let subject = texture_subject(derived, path);
                                    let image =
                                        avipack_core::textures::ingest::format_of(path).is_some();
                                    if image {
                                        let r = crate::thumbnails::show_sense(
                                            ui,
                                            &state.thumbnails,
                                            path,
                                            theme::metrics(ui.ctx()).thumbnail_size,
                                            &p,
                                            &state.i18n,
                                            egui::Sense::click(),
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
                                        None => name(ui, state, &p, path),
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
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if widgets::close_button(ui, &remove).clicked() {
                                                action = Some(Action::Remove(path.clone()));
                                            }
                                        },
                                    );
                                });
                            }
                            ui.horizontal(|ui| {
                                if widgets::button(ui, tr("inputs-pick-texture-files")).clicked()
                                    && let Some(files) = file_dialog(state)
                                        .add_filter(tr("filter-textures"), TEXTURE_EXTENSIONS)
                                        .pick_files()
                                {
                                    action = Some(Action::Add(Role::Texture, files));
                                }
                                if widgets::button(ui, tr("inputs-pick-texture-folder")).clicked()
                                    && let Some(dir) = file_dialog(state).pick_folder()
                                {
                                    action = Some(Action::Add(Role::Texture, vec![dir]));
                                }
                            });
                        });

                    // Unity project: only read for Unity; while Unity is off it is kept but not shown.
                    if open.targets().has(Platform::Unity) {
                        ui.add_space(gap);
                        Section::new(tr("inputs-unity"))
                            .tag(tr("inputs-optional"), false)
                            .tip(tr("inputs-unity-hint"))
                            .inline()
                            .show(ui, |ui| {
                                if let Some(path) = &inputs.unity_project {
                                    name(ui, state, &p, path);
                                    if path.exists() && !is_unity_project(path) {
                                        ui.colored_label(p.warning, tr("inputs-unity-not-project"));
                                    }
                                }
                                let pick = if inputs.unity_project.is_some() {
                                    "inputs-change-unity"
                                } else {
                                    "inputs-pick-unity"
                                };
                                if widgets::button(ui, tr(pick)).clicked()
                                    && let Some(dir) = file_dialog(state).pick_folder()
                                {
                                    action = Some(Action::Add(Role::UnityProject, vec![dir]));
                                }
                                if let Some(path) = &inputs.unity_project {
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
                        let r = widgets::primary(ui, state.can_derive(), label);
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
    ui.horizontal(|ui| {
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
        // like the model's row: Change… then ✕ on the right (task 045)
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if widgets::close_button(ui, remove).clicked() {
                action = Some(Action::Remove(add.path.clone()));
            }
            if widgets::button(ui, tr("inputs-change-additional")).clicked()
                && let Some(new) = pick_model(state)
            {
                action = Some(Action::Change(add.path.clone(), new));
            }
        });
    });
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

/// The placement preview of the additional model at `picked` (task 050), in a box of its own `outer` size: the
/// main model faint, the other additional models dimmer, `picked` in the accent colour, each moved by its offset.
/// Its placeholders say when the files are to be read first, with the button; `clicked` is set when it is used.
fn placement_box(
    ui: &mut egui::Ui,
    view: &mut WireView,
    state: &AppState,
    placement: Option<&std::sync::Arc<Placement>>,
    picked: &Path,
    outer: Vec2,
    clicked: &std::cell::Cell<bool>,
) {
    let Some(open) = &state.project else {
        return;
    };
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
    wire_view::boxed(
        ui,
        &m,
        title,
        state.i18n.tr("inputs-placement-hint"),
        outer,
        |ui, size| {
            let main = placement.and_then(|w| {
                let main = w.main.as_ref()?;
                Some((w, main, main.bounds()?))
            });
            let Some((wires, main, main_bounds)) = main else {
                if view.placeholder(
                    ui,
                    &p,
                    &m,
                    size,
                    &state.i18n.tr("inputs-placement-missing"),
                    Some(&mut |ui| super::read_files_button(ui, &state.i18n, read)),
                ) {
                    clicked.set(true);
                }
                return;
            };
            let offset_of = |path: &Path| {
                open.inputs
                    .additional
                    .iter()
                    .find(|a| a.path == path)
                    .map_or([0.0; 3], |a| a.settings.offset)
            };
            let shown = wires
                .additional
                .iter()
                .find(|(path, _)| path == picked)
                .and_then(|(_, w)| w.bounds().map(|b| (w, b)));
            let Some((shown, shown_bounds)) = shown else {
                let text = tr_args("inputs-placement-not-read", &[("model", model.clone())]);
                if view.placeholder(
                    ui,
                    &p,
                    &m,
                    size,
                    &text,
                    Some(&mut |ui| super::read_files_button(ui, &state.i18n, read)),
                ) {
                    clicked.set(true);
                }
                return;
            };
            let offset = offset_of(picked);
            let mut layers = vec![Layer {
                wire: main,
                color: p.muted.gamma_multiply(wire_view::CONTEXT_ALPHA * 1.5),
                offset: [0.0; 3],
            }];
            layers.extend(
                wires
                    .additional
                    .iter()
                    .filter(|(path, _)| path != picked)
                    .map(|(path, wire)| Layer {
                        wire,
                        color: p.muted.gamma_multiply(0.5),
                        offset: offset_of(path),
                    }),
            );
            layers.push(Layer {
                wire: shown,
                color: p.accent,
                offset,
            });
            let subject = picked.display().to_string();
            let label = tr_args("inputs-placement-label", &[("model", model.clone())]);
            let hint = state.i18n.tr("inputs-placement-hint");
            let scene = Scene {
                subject: &subject,
                content: std::sync::Arc::as_ptr(wires) as usize as u64,
                frame: wire_view::union(main_bounds, wire_view::moved(shown_bounds, offset)),
                layers: &layers,
                surfaces: &[],
                label: &label,
                hint: &hint,
            };
            view.show(ui, &p, &m, size, &scene, |v| {
                wire_view::describe(tr_args, v)
            });
        },
    );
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
