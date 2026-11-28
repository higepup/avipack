use eframe::egui;

use super::View;
use crate::state::AppState;

/// Placeholder start screen until the input view exists (task 024).
#[derive(Default)]
pub struct Welcome;

impl View for Welcome {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        ui.heading(state.i18n.tr("welcome-heading"));
        ui.label(state.i18n.tr("welcome-body"));
    }
}
