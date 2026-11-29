use eframe::egui;

use super::View;
use crate::state::AppState;
use crate::theme;
use crate::widgets;

/// The running step with its progress and a Cancel button. Shown only while a step runs (doc/ui.md, design).
#[derive(Default)]
pub struct JobStatus;

impl View for JobStatus {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let Some(job) = &state.job else {
            return;
        };
        ui.label(state.text(&job.title));
        let mut bar = egui::ProgressBar::new(job.progress.fraction.unwrap_or(0.0))
            .text(state.text(&job.progress.step))
            .corner_radius(0.0);
        if job.progress.fraction.is_none() {
            bar = bar.animate(true);
        }
        ui.add(bar.desired_width(theme::metrics(ui.ctx()).progress_width));
        let cancelling = job.is_cancelling();
        let label = if cancelling {
            state.i18n.tr("job-cancelling")
        } else {
            state.i18n.tr("job-cancel")
        };
        if widgets::button_enabled(ui, !cancelling, label).clicked() {
            state.cancel_job();
        }
    }
}
