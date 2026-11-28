use eframe::egui;

use super::View;
use crate::state::AppState;

/// Switches the UI language at runtime.
#[derive(Default)]
pub struct LanguagePicker;

impl View for LanguagePicker {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        ui.label(state.i18n.tr("settings-language"));
        let current = state.i18n.language().to_owned();
        let current_name = state
            .languages
            .iter()
            .find(|l| l.id == current)
            .map_or_else(|| current.clone(), |l| l.name.clone());
        let mut selected = current.clone();
        egui::ComboBox::from_id_salt("language")
            .selected_text(current_name)
            .show_ui(ui, |ui| {
                for lang in &state.languages {
                    ui.selectable_value(&mut selected, lang.id.clone(), &lang.name);
                }
            });
        if selected != current {
            state.i18n.set_language(&selected);
        }
    }
}
