use std::path::{Path, PathBuf};

use avipack_core::config::Platform;
use avipack_core::derived::{AttachMode, DerivedData, TextureSetSource};
use avipack_core::model::additional;
use avipack_i18n::FluentArgs;
use eframe::egui::{self, Align2, RichText, Sense, vec2};

use super::config::texture_menu::Subject;
use super::{View, config, file_dialog, file_name};
use crate::inputs::{
    AdditionalInput, MODEL_EXTENSIONS, Role, TEXTURE_EXTENSIONS, is_unity_project,
};
use crate::state::AppState;
use crate::theme::{self, Palette};
use crate::widgets::{self, Dropdown, MenuEntry, Section, SegItem};

/// The Inputs tab (doc/ui.md, user input section): model (required), additional models (task 043), textures,
/// Unity project (one line, only when the project is built for Unity), and "Read files again". Files can also be dropped anywhere on the window (see
/// `main.rs`).
#[derive(Default)]
pub struct InputSection;

/// What a button asked for; applied after drawing, when `state` is free again.
enum Action {
    Add(Role, Vec<PathBuf>),
    Remove(PathBuf),
    /// An additional model's file replaced by another one (task 045).
    Change(PathBuf, PathBuf),
    Mode(PathBuf, AttachMode),
    Bone(PathBuf, Option<String>),
    Derive,
}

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
                            if let Some(model) =
                                derived.and_then(|d| d.main_model.as_ref().or(d.model.as_ref()))
                            {
                                let mut args = FluentArgs::new();
                                args.set("meshes", model.meshes.len());
                                args.set(
                                    "bones",
                                    model.armature.as_ref().map_or(0, |a| a.bones.len()),
                                );
                                ui.label(
                                    RichText::new(state.i18n.tr_args("inputs-model-read", &args))
                                        .color(p.success),
                                );
                            } else {
                                ui.label(RichText::new(tr("inputs-not-read")).color(p.muted));
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if widgets::close_button(ui, &remove).clicked() {
                                        action = Some(Action::Remove(path.clone()));
                                    }
                                    if widgets::button(ui, tr("inputs-change-model")).clicked()
                                        && let Some(p) = pick_model(state)
                                    {
                                        action = Some(Action::Add(Role::Model, vec![p]));
                                    }
                                },
                            );
                        }
                        None => {
                            ui.label(RichText::new(tr("inputs-model-missing")).color(p.error));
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
                    for (i, add) in inputs.additional.iter().enumerate() {
                        let last = open.derived.as_ref();
                        if let Some(a) =
                            additional_row(ui, state, &p, (derived, last), i, add, &remove)
                        {
                            action = Some(a);
                        }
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
                            let image = avipack_core::textures::ingest::format_of(path).is_some();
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
                                    config::input_texture_menu(ui, state, &r, s, &mut menu_config);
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
                                    config::input_texture_menu(ui, state, &r, s, &mut menu_config);
                                    if !path.exists() {
                                        ui.colored_label(p.error, state.i18n.tr("inputs-missing"))
                                            .on_hover_text(state.i18n.tr("inputs-missing-hint"));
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

        if let Some(cfg) = menu_config {
            state.set_config(cfg);
        }
        match action {
            Some(Action::Add(role, paths)) => state.add_inputs(Some(role), paths),
            Some(Action::Remove(p)) => state.remove_input(&p),
            Some(Action::Change(old, new)) => state.change_additional(&old, new),
            Some(Action::Mode(p, mode)) => state.set_additional_mode(&p, mode),
            Some(Action::Bone(p, bone)) => state.set_additional_bone(&p, bone),
            Some(Action::Derive) => state.start_derive(Some(ui.ctx().clone())),
            None => {}
        }
    }
}

/// One additional model: its file and what was read, then how it is attached ("Follows the armature" |
/// "Attached to a bone") and, when attached to a bone, which one (Automatic = the head).
fn additional_row(
    ui: &mut egui::Ui,
    state: &AppState,
    p: &Palette,
    // what was read (none while the inputs changed since) and the last derived data, whose main model's bones
    // stay right while the inputs change
    (derived, last): (Option<&DerivedData>, Option<&DerivedData>),
    index: usize,
    add: &AdditionalInput,
    remove: &str,
) -> Option<Action> {
    let tr = |k: &str| state.i18n.tr(k);
    let mut action = None;
    let read = derived.and_then(|d| {
        d.additional_models
            .iter()
            .find(|m| Path::new(&m.path) == add.path)
    });
    ui.horizontal(|ui| {
        icon(ui, p, "3D");
        name(ui, state, p, &add.path);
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
                    .chain(
                        m.bones
                            .iter()
                            .filter(|(a, _)| !m.humanoid_bones.contains_key(*a)),
                    )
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
    action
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
