use avipack_core::derived::{Severity, Subject};
use avipack_i18n::FluentArgs;
use eframe::egui;

use super::View;
use crate::state::AppState;

/// The warnings and errors of the last derive, and what the default rules pointed out when they filled the
/// config. Their text comes from Fluent: each warning's `code` is the key.
#[derive(Default)]
pub struct Warnings;

impl View for Warnings {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let Some(open) = &state.project else {
            return;
        };
        ui.add_space(state.theme.metrics.section_gap);
        ui.heading(state.i18n.tr("warnings-heading"));
        let Some(derived) = &open.derived else {
            ui.weak(state.i18n.tr("warnings-not-derived"));
            return;
        };
        let palette = state.theme.palette(ui).clone();
        if derived.warnings.is_empty() && open.rule_warnings.is_empty() {
            ui.colored_label(palette.success, state.i18n.tr("warnings-none"));
            return;
        }
        egui::Grid::new("warnings").striped(true).show(ui, |ui| {
            // What was read, then what the default rules guessed when they filled the config.
            for w in derived.warnings.iter().chain(&open.rule_warnings) {
                let (color, label) = match w.severity {
                    Severity::Info => (palette.muted, state.i18n.tr("severity-info")),
                    Severity::Warning => (palette.warning, state.i18n.tr("severity-warning")),
                    Severity::Error => (palette.error, state.i18n.tr("severity-error")),
                };
                ui.colored_label(color, label);
                let mut args = FluentArgs::new();
                for (k, v) in &w.args {
                    args.set(k.as_str(), v.clone());
                }
                // `code` is a Fluent key from the derived data; a missing key shows the key itself.
                ui.label(state.i18n.tr_args(&w.code, &args));
                match &w.subject {
                    Some(s) => ui.weak(subject_text(state, s)),
                    None => ui.label(String::new()),
                };
                ui.end_row();
            }
        });
    }
}

/// What a warning is about, e.g. "Mesh: Body".
fn subject_text(state: &AppState, subject: &Subject) -> String {
    let mut args = FluentArgs::new();
    let key = match subject {
        Subject::Mesh { name } => {
            args.set("name", name.clone());
            "subject-mesh"
        }
        Subject::Material { name } => {
            args.set("name", name.clone());
            "subject-material"
        }
        Subject::ShapeKey { mesh, key } => {
            args.set("mesh", mesh.clone());
            args.set("name", key.clone());
            "subject-shape-key"
        }
        Subject::Bone { name } => {
            args.set("name", name.clone());
            "subject-bone"
        }
        Subject::TextureSet { name } => {
            args.set("name", name.clone());
            "subject-texture-set"
        }
        Subject::Texture { path } => {
            args.set("name", path.clone());
            "subject-texture"
        }
    };
    state.i18n.tr_args(key, &args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subject_keys_are_translated() {
        let state = AppState::with_storage(None);
        let n = || "x".to_owned();
        for s in [
            Subject::Mesh { name: n() },
            Subject::Material { name: n() },
            Subject::ShapeKey {
                mesh: n(),
                key: n(),
            },
            Subject::Bone { name: n() },
            Subject::TextureSet { name: n() },
            Subject::Texture { path: n() },
        ] {
            let text = subject_text(&state, &s);
            assert!(
                !text.starts_with("subject-"),
                "{text} missing from locales/en"
            );
        }
    }
}
