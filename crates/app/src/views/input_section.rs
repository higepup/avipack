use std::path::PathBuf;

use avipack_core::config::Platform;
use eframe::egui;

use super::{View, file_dialog, path_label};
use crate::inputs::{MODEL_EXTENSIONS, Role, TEXTURE_EXTENSIONS, is_unity_project};
use crate::state::AppState;

/// The project's inputs (doc/ui.md, user input section): model (required), textures, Unity project (only when the
/// project is built for Unity), and the button that derives from them. Files can also be dropped anywhere on the
/// window (see `main.rs`).
#[derive(Default)]
pub struct InputSection;

/// What a button asked for; applied after drawing, when `state` is free again.
enum Action {
    Add(Role, Vec<PathBuf>),
    Remove(PathBuf),
    Derive,
}

impl View for InputSection {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let Some(open) = &state.project else {
            ui.heading(state.i18n.tr("welcome-heading"));
            ui.label(state.i18n.tr("welcome-body"));
            ui.weak(state.i18n.tr("welcome-start"));
            return;
        };
        let busy = state.job.is_some();
        let inputs = &open.inputs;
        let gap = state.theme.metrics.section_gap;
        let palette = state.theme.palette(ui).clone();
        let mut action = None;

        ui.heading(state.i18n.tr("inputs-heading"));
        ui.weak(state.i18n.tr("inputs-drop-hint"));
        ui.add_space(gap);

        ui.add_enabled_ui(!busy, |ui| {
            // Model
            ui.horizontal(|ui| {
                ui.strong(state.i18n.tr("inputs-model"));
                ui.weak(state.i18n.tr("inputs-required"));
            });
            ui.horizontal(|ui| {
                match &inputs.model {
                    Some(p) => {
                        path_label(ui, state, p);
                        if ui.small_button(state.i18n.tr("inputs-remove")).clicked() {
                            action = Some(Action::Remove(p.clone()));
                        }
                    }
                    None => {
                        ui.colored_label(palette.error, state.i18n.tr("inputs-model-missing"));
                    }
                }
                if ui.button(state.i18n.tr("inputs-pick-model")).clicked()
                    && let Some(p) = file_dialog(state)
                        .add_filter(state.i18n.tr("filter-models"), MODEL_EXTENSIONS)
                        .pick_file()
                {
                    action = Some(Action::Add(Role::Model, vec![p]));
                }
            });
            ui.add_space(gap);

            // Textures
            ui.horizontal(|ui| {
                ui.strong(state.i18n.tr("inputs-textures"));
                ui.weak(state.i18n.tr("inputs-optional"));
            });
            ui.weak(state.i18n.tr("inputs-textures-hint"));
            for p in &inputs.textures {
                ui.horizontal(|ui| {
                    // Image files get a preview; folders and Painter projects don't.
                    if avipack_core::textures::ingest::format_of(p).is_some() {
                        crate::thumbnails::show(
                            ui,
                            &state.thumbnails,
                            p,
                            state.theme.metrics.thumbnail_size,
                            palette.error,
                            &state.i18n,
                        );
                    }
                    path_label(ui, state, p);
                    if ui.small_button(state.i18n.tr("inputs-remove")).clicked() {
                        action = Some(Action::Remove(p.clone()));
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui
                    .button(state.i18n.tr("inputs-pick-texture-files"))
                    .clicked()
                    && let Some(files) = file_dialog(state)
                        .add_filter(state.i18n.tr("filter-textures"), TEXTURE_EXTENSIONS)
                        .pick_files()
                {
                    action = Some(Action::Add(Role::Texture, files));
                }
                if ui
                    .button(state.i18n.tr("inputs-pick-texture-folder"))
                    .clicked()
                    && let Some(dir) = file_dialog(state).pick_folder()
                {
                    action = Some(Action::Add(Role::Texture, vec![dir]));
                }
            });
            // Unity project: only read for Unity; while Unity is off it is kept but not shown.
            if !open.targets().has(Platform::Unity) {
                return;
            }
            ui.add_space(gap);
            ui.horizontal(|ui| {
                ui.strong(state.i18n.tr("inputs-unity"));
                ui.weak(state.i18n.tr("inputs-optional"));
            });
            ui.weak(state.i18n.tr("inputs-unity-hint"));
            ui.horizontal(|ui| {
                if let Some(p) = &inputs.unity_project {
                    path_label(ui, state, p);
                    if p.exists() && !is_unity_project(p) {
                        ui.colored_label(
                            palette.warning,
                            state.i18n.tr("inputs-unity-not-project"),
                        );
                    }
                    if ui.small_button(state.i18n.tr("inputs-remove")).clicked() {
                        action = Some(Action::Remove(p.clone()));
                    }
                }
                if ui.button(state.i18n.tr("inputs-pick-unity")).clicked()
                    && let Some(dir) = file_dialog(state).pick_folder()
                {
                    action = Some(Action::Add(Role::UnityProject, vec![dir]));
                }
            });
        });

        ui.add_space(gap);
        ui.separator();
        ui.horizontal(|ui| {
            let derive = ui
                .add_enabled(
                    state.can_derive(),
                    egui::Button::new(state.i18n.tr("derive-run")),
                )
                .on_disabled_hover_text(state.i18n.tr("derive-needs-model"));
            if derive.clicked() {
                action = Some(Action::Derive);
            }
            if open.needs_derive && inputs.is_ready() && !busy {
                ui.colored_label(palette.warning, state.i18n.tr("derive-outdated"));
            }
        });

        match action {
            Some(Action::Add(role, paths)) => state.add_inputs(Some(role), paths),
            Some(Action::Remove(p)) => state.remove_input(&p),
            Some(Action::Derive) => state.start_derive(Some(ui.ctx().clone())),
            None => {}
        }
    }
}
