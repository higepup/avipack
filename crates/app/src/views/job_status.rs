use eframe::egui;

use super::View;
use crate::jobs::Message;
use crate::state::AppState;
use crate::theme;
use crate::widgets;

/// The running step with its progress and a Cancel button. Shown only while a step runs (doc/ui/shell.md, design): the
/// job's title, which file of how many it is at (when it goes through files), and a bar with what it is doing (the
/// current file) that takes the rest of the line, Cancel at the right.
#[derive(Default)]
pub struct JobStatus;

impl View for JobStatus {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let Some(job) = &state.job else {
            return;
        };
        ui.label(state.text(&job.title));
        if let Some((n, total)) = job.progress.count {
            let count = state.text(
                &Message::new("job-count")
                    .arg("n", n.to_string())
                    .arg("total", total.to_string()),
            );
            ui.label(egui::RichText::new(count).strong());
        }
        let cancelling = job.is_cancelling();
        let label = if cancelling {
            state.i18n.tr("job-cancelling")
        } else {
            state.i18n.tr("job-cancel")
        };
        let mut bar = egui::ProgressBar::new(job.progress.fraction.unwrap_or(0.0))
            .text(state.text(&job.progress.step))
            .corner_radius(0.0);
        if job.progress.fraction.is_none() {
            bar = bar.animate(true);
        }
        let min_width = theme::metrics(ui.ctx()).progress_width;
        let cancel = ui
            .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let cancel = widgets::button_enabled(ui, !cancelling, label);
                ui.add(bar.desired_width(ui.available_width().max(min_width)));
                cancel
            })
            .inner;
        if cancel.clicked() {
            state.cancel_job();
        }
    }
}
