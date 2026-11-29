use eframe::egui;

use super::View;
use crate::state::AppState;

/// The question a running job waits on (e.g. the notice before Substance 3D Painter opens), as a modal dialog
/// over the window. Closing it with Escape or a click outside counts as "no".
#[derive(Default)]
pub struct JobQuestion;

impl View for JobQuestion {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let Some(q) = state.job.as_ref().and_then(|j| j.question.clone()) else {
            return;
        };
        let mut answer = None;
        let modal = egui::Modal::new(egui::Id::unique("job-question")).show(ui.ctx(), |ui| {
            ui.set_max_width(crate::theme::metrics(ui.ctx()).dialog_width);
            ui.label(egui::RichText::new(state.text(&q.title)).strong());
            ui.add_space(state.theme.metrics.section_gap / 2.0);
            ui.label(state.text(&q.text));
            ui.add_space(state.theme.metrics.section_gap);
            ui.horizontal(|ui| {
                if crate::widgets::primary(ui, true, state.text(&q.yes)).clicked() {
                    answer = Some(true);
                }
                if crate::widgets::button(ui, state.text(&q.no)).clicked() {
                    answer = Some(false);
                }
            });
        });
        if modal.should_close() && answer.is_none() {
            answer = Some(false);
        }
        if let Some(a) = answer {
            state.answer_job(a);
        }
    }
}
