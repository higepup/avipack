//! The Avipack desktop app: the eframe window.

use avipack_core::identity;
use avipack_i18n::{FALLBACK_LANGUAGE, Language, Localizer, available_languages};
use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(identity::window_title())
            .with_inner_size([960.0, 640.0])
            .with_min_inner_size([480.0, 320.0]),
        ..Default::default()
    };
    eframe::run_native(
        identity::IDENTIFIER,
        options,
        Box::new(|_cc| Ok(Box::new(AvipackApp::new()))),
    )
}

struct AvipackApp {
    i18n: Localizer,
    languages: Vec<Language>,
}

impl AvipackApp {
    fn new() -> Self {
        // The chosen language is stored with the app settings once storage exists (task 002).
        Self {
            i18n: Localizer::new(FALLBACK_LANGUAGE),
            languages: available_languages(),
        }
    }
}

impl eframe::App for AvipackApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(self.i18n.tr("settings-language"));
                let current = self
                    .languages
                    .iter()
                    .find(|l| l.id == self.i18n.language())
                    .map_or_else(|| self.i18n.language().to_owned(), |l| l.name.clone());
                let mut selected = self.i18n.language().to_owned();
                egui::ComboBox::from_id_salt("language")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for lang in &self.languages {
                            ui.selectable_value(&mut selected, lang.id.clone(), &lang.name);
                        }
                    });
                if selected != self.i18n.language() {
                    self.i18n.set_language(&selected);
                }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading(self.i18n.tr("welcome-heading"));
            ui.label(self.i18n.tr("welcome-body"));
        });
    }
}
