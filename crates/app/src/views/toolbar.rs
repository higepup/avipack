use eframe::egui;

use super::{View, ViewId};
use crate::state::AppState;

/// The open project's name and the buttons that apply to the whole app.
#[derive(Default)]
pub struct Toolbar;

impl View for Toolbar {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        match &state.project {
            Some(open) => {
                ui.strong(open.project.info().name.clone());
                let busy = state.job.is_some();
                if ui
                    .add_enabled(!busy, egui::Button::new(state.i18n.tr("project-close")))
                    .clicked()
                {
                    state.close_project();
                }
            }
            None => {
                ui.label(state.i18n.tr("project-none-open"));
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut open = state.open_windows.contains(&ViewId::Settings);
            if ui
                .toggle_value(&mut open, state.i18n.tr("settings-open"))
                .changed()
            {
                if open {
                    state.open_windows.insert(ViewId::Settings);
                } else {
                    state.open_windows.remove(&ViewId::Settings);
                }
            }
        });
    }
}
