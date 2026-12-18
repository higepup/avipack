use avipack_i18n::FluentArgs;
use eframe::egui::{self, RichText};

use super::View;
use crate::state::{AppState, Dialog};
use crate::theme;
use crate::widgets;

/// The project menu's dialogs, modal over the window: rename the project, reset the avatar setup, delete the
/// project. Escape or a click outside cancels.
#[derive(Default)]
pub struct Dialogs;

/// What the dialog's buttons asked for.
enum Answer {
    Cancel,
    Rename(String),
    Reset,
    Delete,
    Replace,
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
                        ui.add_space(m.section_gap);
                        let l = ui.label(tr("dialog-rename-name"));
                        let r = widgets::text_field(ui, &mut text, &name, m.field_width, false)
                            .labelled_by(l.id);
                        if !r.has_focus() && !r.lost_focus() && text.is_empty() {
                            r.request_focus();
                        }
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        ui.add_space(m.section_gap);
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
                        ui.add_space(m.section_gap / 2.0);
                        ui.label(tr("config-reset-hint"));
                        ui.add_space(m.section_gap);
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
                        ui.add_space(m.section_gap / 2.0);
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
                        ui.add_space(m.section_gap);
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
                        ui.add_space(m.section_gap / 2.0);
                        ui.label(tr("dialog-delete-text"));
                        if let Some(f) = open.project.file() {
                            let mut args = FluentArgs::new();
                            args.set("file", f.display().to_string());
                            ui.label(state.i18n.tr_args("dialog-delete-file-kept", &args));
                        }
                        ui.add_space(m.section_gap);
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
                }
            }
        }
    }
}
