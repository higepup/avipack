use std::path::{Path, PathBuf};

use avipack_core::config::Platform;
use avipack_core::derived::{DerivedData, TextureSetSource};
use avipack_i18n::FluentArgs;
use eframe::egui::{self, Align2, RichText, Sense, vec2};

use super::config::texture_menu::Subject;
use super::{View, config, file_dialog, file_name};
use crate::inputs::{MODEL_EXTENSIONS, Role, TEXTURE_EXTENSIONS, is_unity_project};
use crate::state::AppState;
use crate::theme::{self, Palette};
use crate::widgets::{self, Section};

/// The Inputs tab (doc/ui.md, user input section): model (required), textures, Unity project (one line, only when
/// the project is built for Unity), and "Read files again". Files can also be dropped anywhere on the window (see
/// `main.rs`).
#[derive(Default)]
pub struct InputSection;

/// What a button asked for; applied after drawing, when `state` is free again.
enum Action {
    Add(Role, Vec<PathBuf>),
    Remove(PathBuf),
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
                            if let Some(model) = derived.and_then(|d| d.model.as_ref()) {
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
            Some(Action::Derive) => state.start_derive(Some(ui.ctx().clone())),
            None => {}
        }
    }
}

fn pick_model(state: &AppState) -> Option<PathBuf> {
    file_dialog(state)
        .add_filter(state.i18n.tr("filter-models"), MODEL_EXTENSIONS)
        .pick_file()
}
