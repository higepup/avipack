use crate::widgets::HintExt as _;
use std::path::PathBuf;

use avipack_core::storage::PlaceRefusal;
use avipack_i18n::FluentArgs;
use eframe::egui::{self, RichText};

use super::View;
use crate::state::{AppState, Dialog};
use crate::theme;
use crate::widgets;

/// The project menu's dialogs, modal over the window: rename the project, reset the avatar setup, delete the
/// project, move the project folder (and the questions about it: an old project, a folder it can't go into, inputs
/// that are not found). Escape or a click outside cancels.
#[derive(Default)]
pub struct Dialogs;

/// What the dialog's buttons asked for.
enum Answer {
    Cancel,
    Rename(String),
    Reset,
    Delete,
    Replace,
    /// Move the project folder into this folder.
    Move(PathBuf),
    /// Pick a folder for the project folder (then asked to confirm).
    PickFolder,
    /// "Not now" to the offer to move an old project.
    Later,
    /// Pick a folder to look for missing inputs in.
    Locate,
}

impl View for Dialogs {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let Some(dialog) = state.dialog.clone() else {
            return;
        };
        let Some(open) = &state.project else {
            state.dialog = None;
            return;
        };
        let name = open.project.info().name.clone();
        let m = theme::metrics(ui.ctx());
        let p = theme::palette(ui);
        let tr = |k: &str| state.i18n.tr(k);
        let mut answer = None;
        let mut typed = None;
        let modal = egui::Modal::new(egui::Id::unique("project-dialog"))
            .frame(
                egui::Frame::window(ui.style())
                    .corner_radius(0.0)
                    .stroke(egui::Stroke::new(1.0, p.line)),
            )
            .show(ui.ctx(), |ui| {
                ui.set_max_width(m.dialog_width);
                match dialog {
                    Dialog::Rename(mut text) => {
                        ui.label(RichText::new(tr("dialog-rename-title")).strong());
                        widgets::gap(ui);
                        let l = ui.label(tr("dialog-rename-name"));
                        let r = widgets::text_field(ui, &mut text, &name, m.field_width, false)
                            .labelled_by(l.id);
                        if !r.has_focus() && !r.lost_focus() && text.is_empty() {
                            r.request_focus();
                        }
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        widgets::gap(ui);
                        ui.horizontal(|ui| {
                            let ok = !text.trim().is_empty();
                            if widgets::primary(ui, ok, tr("dialog-rename-ok")).clicked()
                                || (enter && ok)
                            {
                                answer = Some(Answer::Rename(text.clone()));
                            }
                            if widgets::button(ui, tr("dialog-cancel")).clicked() {
                                answer = Some(Answer::Cancel);
                            }
                        });
                        typed = Some(text);
                    }
                    Dialog::Reset => {
                        ui.label(RichText::new(tr("config-reset-confirm")).strong());
                        widgets::half_gap(ui);
                        ui.label(tr("config-reset-hint"));
                        widgets::gap(ui);
                        ui.horizontal(|ui| {
                            if widgets::primary(ui, true, tr("config-reset-yes")).clicked() {
                                answer = Some(Answer::Reset);
                            }
                            if widgets::button(ui, tr("config-reset-no")).clicked() {
                                answer = Some(Answer::Cancel);
                            }
                        });
                    }
                    Dialog::Replace(files) => {
                        let mut args = FluentArgs::new();
                        args.set("count", files.len());
                        ui.label(
                            RichText::new(state.i18n.tr_args("build-replace-title", &args))
                                .strong(),
                        );
                        widgets::half_gap(ui);
                        for f in files.iter().take(8) {
                            ui.label(RichText::new(f.display().to_string()).color(p.muted));
                        }
                        if files.len() > 8 {
                            let mut args = FluentArgs::new();
                            args.set("count", files.len() - 8);
                            ui.label(
                                RichText::new(state.i18n.tr_args("build-replace-more", &args))
                                    .color(p.muted),
                            );
                        }
                        widgets::gap(ui);
                        ui.horizontal(|ui| {
                            if widgets::primary(ui, true, tr("build-replace-ok")).clicked() {
                                answer = Some(Answer::Replace);
                            }
                            if widgets::button(ui, tr("dialog-cancel")).clicked() {
                                answer = Some(Answer::Cancel);
                            }
                        });
                    }
                    Dialog::Delete => {
                        let mut args = FluentArgs::new();
                        args.set("name", name.clone());
                        ui.label(
                            RichText::new(state.i18n.tr_args("dialog-delete-title", &args))
                                .strong(),
                        );
                        widgets::half_gap(ui);
                        ui.label(tr("dialog-delete-text"));
                        if !open.project.in_app_folders() {
                            let mut args = FluentArgs::new();
                            args.set("folder", open.project.dir().display().to_string());
                            ui.label(state.i18n.tr_args("dialog-delete-folder", &args));
                        }
                        widgets::gap(ui);
                        ui.horizontal(|ui| {
                            if widgets::primary_icon(
                                ui,
                                true,
                                widgets::Icon::Delete,
                                tr("dialog-delete-ok"),
                            )
                            .clicked()
                            {
                                answer = Some(Answer::Delete);
                            }
                            if widgets::button(ui, tr("dialog-cancel")).clicked() {
                                answer = Some(Answer::Cancel);
                            }
                        });
                    }
                    Dialog::Move(dir) => {
                        ui.label(RichText::new(tr("dialog-move-title")).strong());
                        widgets::half_gap(ui);
                        let mut args = FluentArgs::new();
                        args.set("name", name.clone());
                        args.set("folder", dir.display().to_string());
                        ui.label(state.i18n.tr_args("dialog-move-text", &args));
                        widgets::gap(ui);
                        ui.horizontal(|ui| {
                            if widgets::primary(ui, true, tr("dialog-move-ok")).clicked() {
                                answer = Some(Answer::Move(dir.clone()));
                            }
                            if widgets::button(ui, tr("dialog-cancel")).clicked() {
                                answer = Some(Answer::Cancel);
                            }
                        });
                    }
                    Dialog::MoveOld => {
                        ui.label(RichText::new(tr("dialog-old-title")).strong());
                        widgets::half_gap(ui);
                        let mut args = FluentArgs::new();
                        args.set("name", name.clone());
                        ui.label(state.i18n.tr_args("dialog-old-text", &args));
                        widgets::gap(ui);
                        ui.horizontal(|ui| {
                            if let Some(dir) = state.model_folder()
                                && widgets::primary(ui, true, tr("dialog-old-model"))
                                    .on_hover_hint(dir.display().to_string())
                                    .clicked()
                            {
                                answer = Some(Answer::Move(dir));
                            }
                            if widgets::button(ui, tr("dialog-pick-folder")).clicked() {
                                answer = Some(Answer::PickFolder);
                            }
                            if widgets::button(ui, tr("dialog-not-now")).clicked() {
                                answer = Some(Answer::Later);
                            }
                        });
                    }
                    Dialog::Refused(refusal) => {
                        ui.label(RichText::new(tr("dialog-refused-title")).strong());
                        widgets::half_gap(ui);
                        let mut args = FluentArgs::new();
                        let (key, suggestion) = match &refusal {
                            PlaceRefusal::ReadOnly(f) => {
                                args.set("folder", f.display().to_string());
                                ("dialog-refused-read-only", None)
                            }
                            PlaceRefusal::InputFolder(f) => {
                                args.set("folder", f.display().to_string());
                                ("dialog-refused-input", None)
                            }
                            PlaceRefusal::UnityProject {
                                project,
                                folder,
                                suggestion,
                            } => {
                                args.set("folder", *folder);
                                args.set("unity", project.display().to_string());
                                // in a Unity project that lies in another one, only a place outside both works
                                let key = if suggestion == project {
                                    "dialog-refused-unity"
                                } else {
                                    "dialog-refused-unity-outside"
                                };
                                (key, Some(suggestion.clone()))
                            }
                        };
                        ui.label(state.i18n.tr_args(key, &args));
                        widgets::gap(ui);
                        ui.horizontal(|ui| {
                            if let Some(dir) = suggestion {
                                let mut args = FluentArgs::new();
                                args.set("folder", super::file_name(&dir));
                                if widgets::primary(
                                    ui,
                                    true,
                                    state.i18n.tr_args("dialog-refused-use", &args),
                                )
                                .on_hover_hint(dir.display().to_string())
                                .clicked()
                                {
                                    answer = Some(Answer::Move(dir));
                                }
                            }
                            if widgets::button(ui, tr("dialog-pick-folder")).clicked() {
                                answer = Some(Answer::PickFolder);
                            }
                            if widgets::button(ui, tr("dialog-not-now")).clicked() {
                                answer = Some(Answer::Later);
                            }
                        });
                    }
                    Dialog::Missing(files) => {
                        let mut args = FluentArgs::new();
                        args.set("count", files.len());
                        ui.label(
                            RichText::new(state.i18n.tr_args("dialog-missing-title", &args))
                                .strong(),
                        );
                        widgets::half_gap(ui);
                        ui.label(tr("dialog-missing-text"));
                        widgets::half_gap(ui);
                        for f in files.iter().take(8) {
                            ui.label(RichText::new(f.display().to_string()).color(p.muted));
                        }
                        if files.len() > 8 {
                            let mut args = FluentArgs::new();
                            args.set("count", files.len() - 8);
                            ui.label(
                                RichText::new(state.i18n.tr_args("build-replace-more", &args))
                                    .color(p.muted),
                            );
                        }
                        widgets::gap(ui);
                        ui.horizontal(|ui| {
                            if widgets::primary(ui, true, tr("dialog-missing-locate")).clicked() {
                                answer = Some(Answer::Locate);
                            }
                            if widgets::button(ui, tr("dialog-not-now")).clicked() {
                                answer = Some(Answer::Cancel);
                            }
                        });
                    }
                }
            });
        if modal.should_close() && answer.is_none() {
            answer = Some(Answer::Cancel);
        }
        match answer {
            None => {
                if let Some(t) = typed {
                    state.dialog = Some(Dialog::Rename(t));
                }
            }
            Some(a) => {
                state.dialog = None;
                match a {
                    Answer::Cancel => {}
                    Answer::Rename(n) => state.rename_project(&n),
                    Answer::Reset => state.fill_config_from_defaults(),
                    Answer::Delete => state.delete_project(),
                    Answer::Replace => state.start_build(Some(ui.ctx().clone()), true),
                    Answer::Move(dir) => state.move_project_to(&dir),
                    Answer::PickFolder => {
                        if let Some(dir) = super::pick_path(state, |d| d.pick_folder()) {
                            state.dialog = Some(Dialog::Move(dir));
                        }
                    }
                    Answer::Later => state.decline_move(),
                    Answer::Locate => {
                        if let Some(dir) = super::pick_path(state, |d| d.pick_folder()) {
                            state.locate_inputs(&dir);
                        }
                    }
                }
            }
        }
    }
}
