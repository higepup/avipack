use avipack_core::derived::Severity;
use eframe::egui;

use super::View;
use crate::state::AppState;

/// The running step with its progress and a Cancel button; otherwise the last status message.
#[derive(Default)]
pub struct JobStatus;

impl View for JobStatus {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        if let Some(job) = &state.job {
            ui.label(state.text(&job.title));
            let mut bar = egui::ProgressBar::new(job.progress.fraction.unwrap_or(0.0))
                .text(state.text(&job.progress.step));
            if job.progress.fraction.is_none() {
                bar = bar.animate(true);
            }
            ui.add(bar.desired_width(state.theme.metrics.progress_width));
            let cancelling = job.is_cancelling();
            let label = if cancelling {
                state.i18n.tr("job-cancelling")
            } else {
                state.i18n.tr("job-cancel")
            };
            if ui
                .add_enabled(!cancelling, egui::Button::new(label))
                .clicked()
            {
                state.cancel_job();
            }
            return;
        }
        if let Some(status) = &state.status {
            let palette = state.theme.palette(ui);
            let color = match status.severity {
                Severity::Info => ui.visuals().text_color(),
                Severity::Warning => palette.warning,
                Severity::Error => palette.error,
            };
            ui.colored_label(color, state.text(&status.message));
            if ui.small_button(state.i18n.tr("status-dismiss")).clicked() {
                state.status = None;
            }
        } else {
            ui.weak(state.i18n.tr("status-ready"));
        }
    }
}
