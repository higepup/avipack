use avipack_i18n::FluentArgs;
use eframe::egui::{self, RichText};

use super::View;
use crate::state::AppState;
use crate::theme;
use crate::update::Phase;
use crate::widgets;

/// The found update (doc/distribution.md, updates): version, release notes, a link to the release page, and
/// "Install and restart". While it downloads it shows the progress with Cancel; a failure stays in the dialog so
/// it can be tried again. Escape or a click outside closes it, except while downloading.
#[derive(Default)]
pub struct UpdateDialog;

impl View for UpdateDialog {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        if !state.updates.dialog_open {
            return;
        }
        let Some(info) = state.updates.available.clone() else {
            state.updates.dialog_open = false;
            return;
        };
        let m = theme::metrics(ui.ctx());
        let p = theme::palette(ui);
        let downloading = matches!(state.updates.phase, Phase::Downloading | Phase::Restarting);
        let mut close = false;
        let mut install = false;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::unique("update-dialog"))
            .frame(
                egui::Frame::window(ui.style())
                    .corner_radius(0.0)
                    .stroke(egui::Stroke::new(1.0, p.line)),
            )
            .show(ui.ctx(), |ui| {
                ui.set_max_width(m.dialog_width);
                let mut args = FluentArgs::new();
                args.set("version", info.version.to_string());
                args.set(
                    "current",
                    avipack_core::update::current_version().to_string(),
                );
                ui.label(RichText::new(state.i18n.tr_args("update-title", &args)).strong());
                ui.label(RichText::new(state.i18n.tr_args("update-current", &args)).color(p.muted));
                ui.add_space(m.section_gap / 2.0);
                if info.title != info.tag {
                    ui.label(RichText::new(&info.title).strong());
                }
                egui::ScrollArea::vertical()
                    .id_salt("update-notes")
                    .max_height(m.drawer_height * 1.5)
                    .show(ui, |ui| {
                        if info.notes.trim().is_empty() {
                            ui.label(
                                RichText::new(state.i18n.tr("update-no-notes")).color(p.muted),
                            );
                        } else {
                            ui.label(info.notes.trim());
                        }
                    });
                if !info.page_url.is_empty() {
                    ui.hyperlink_to(state.i18n.tr("update-release-page"), &info.page_url);
                }
                ui.add_space(m.section_gap);
                match &state.updates.phase {
                    Phase::InstallFailed(msg) => {
                        ui.label(RichText::new(state.text(msg)).color(p.error));
                        ui.add_space(m.section_gap / 2.0);
                    }
                    Phase::Downloading => {
                        if let Some(job) = &state.updates.job {
                            let mut bar =
                                egui::ProgressBar::new(job.progress.fraction.unwrap_or(0.0))
                                    .text(state.text(&job.progress.step))
                                    .corner_radius(0.0)
                                    .desired_width(m.progress_width);
                            if job.progress.fraction.is_none() {
                                bar = bar.animate(true);
                            }
                            ui.add(bar);
                            ui.add_space(m.section_gap / 2.0);
                        }
                    }
                    Phase::Restarting => {
                        ui.label(RichText::new(state.i18n.tr("update-restarting")).color(p.muted));
                        ui.add_space(m.section_gap / 2.0);
                    }
                    _ => {}
                }
                ui.horizontal(|ui| {
                    if downloading {
                        let cancelling = state
                            .updates
                            .job
                            .as_ref()
                            .is_some_and(|j| j.is_cancelling());
                        let label = state.i18n.tr(if cancelling {
                            "job-cancelling"
                        } else {
                            "job-cancel"
                        });
                        let can = !cancelling && matches!(state.updates.phase, Phase::Downloading);
                        if widgets::button_enabled(ui, can, label).clicked() {
                            cancel = true;
                        }
                    } else {
                        let r = widgets::primary(
                            ui,
                            state.can_install_update(),
                            state.i18n.tr("update-install"),
                        );
                        let r = if state.job.is_some() {
                            r.on_disabled_hover_text(state.i18n.tr("update-wait-for-step"))
                        } else {
                            r.on_hover_text(state.i18n.tr("update-install-hint"))
                        };
                        if r.clicked() {
                            install = true;
                        }
                        if widgets::button(ui, state.i18n.tr("update-later")).clicked() {
                            close = true;
                        }
                    }
                });
            });
        if modal.should_close() && !downloading {
            close = true;
        }
        if cancel {
            state.updates.cancel();
        }
        if install {
            state.install_update(Some(ui.ctx().clone()));
        }
        if close {
            state.updates.dialog_open = false;
        }
    }
}
