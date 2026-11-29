use avipack_core::config::Platform;
use avipack_i18n::FluentArgs;
use eframe::egui::{self, RichText};

use super::{View, platform_key};
use crate::state::AppState;
use crate::theme;
use crate::widgets::{self, Section};

/// The Build tab: what will be written and where. Writing the packages comes with the Unity and Resonite writers
/// (tasks 019, 023); until then this is a placeholder that lists the files.
#[derive(Default)]
pub struct Build;

impl View for Build {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let Some(open) = &state.project else {
            return;
        };
        let p = theme::palette(ui);
        let tr = |k: &str| state.i18n.tr(k);
        let Some(config) = &open.config else {
            ui.label(RichText::new(tr("config-not-derived")).color(p.muted));
            return;
        };
        let folder = state
            .storage
            .as_ref()
            .and_then(|s| s.default_output_dir(&config.name));
        Section::new(tr("build-output"))
            .tip(tr("build-output-hint"))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("build-folder")).color(p.muted));
                    match &folder {
                        Some(f) => ui.label(f.display().to_string()),
                        None => ui.label(RichText::new(tr("build-folder-none")).color(p.muted)),
                    };
                });
            });
        ui.add_space(theme::metrics(ui.ctx()).section_gap);
        Section::new(tr("build-files")).show(ui, |ui| {
            let name = if config.name.trim().is_empty() {
                open.project.info().name.clone()
            } else {
                config.name.clone()
            };
            for platform in config.targets.platforms() {
                let mut files = Vec::new();
                match platform {
                    Platform::Unity => files.push(format!("{name}.unitypackage")),
                    Platform::Resonite => {
                        files.push(format!("{name}.resonitepackage"));
                        for v in config.variants_for(Platform::Resonite) {
                            files.push(format!("{name} {}.resonitepackage", v.name));
                        }
                    }
                }
                ui.horizontal(|ui| {
                    widgets::heading(ui, tr(platform_key(platform)));
                    ui.label(files.join(", "));
                });
            }
            let mut args = FluentArgs::new();
            args.set("variants", config.variants.len());
            ui.label(RichText::new(state.i18n.tr_args("build-variants", &args)).color(p.muted));
        });
        ui.add_space(theme::metrics(ui.ctx()).section_gap);
        ui.horizontal(|ui| {
            widgets::primary(ui, false, tr("build-run")).on_hover_text(tr("build-not-yet"));
            ui.label(RichText::new(tr("build-not-yet")).color(p.muted));
        });
    }
}
