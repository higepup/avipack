use avipack_core::derived::{Severity, Subject};
use avipack_i18n::FluentArgs;
use eframe::egui::{self, RichText, Sense, vec2};

use super::{View, status_line};
use crate::state::AppState;
use crate::theme;
use crate::widgets;

/// The messages drawer at the bottom (doc/ui.md, design: warnings): one bar with the counts per kind (errors,
/// warnings, notes) and the last status message; opened, the list. It lists the warnings and errors of the last
/// derive, and what the default rules pointed out when they filled the config. Their text comes from Fluent: each warning's `code` is the key. Warnings that only matter for a platform
/// the project is not built for are left out (`avipack_core::targets::warning_platform`).
///
/// The list scrolls on its own and only draws the rows in view; the translated rows are kept until the data
/// or the language changes (see [`AppState::revision`]).
#[derive(Default)]
pub struct Messages {
    rows: Vec<Row>,
    /// `(revision, language)` the rows were made for.
    made_for: Option<(u64, String)>,
}

/// One translated warning.
struct Row {
    severity: Severity,
    text: String,
    subject: String,
}

impl Messages {
    fn refresh(&mut self, state: &AppState) {
        let key = (state.revision, state.i18n.language().to_owned());
        if self.made_for.as_ref() == Some(&key) {
            return;
        }
        self.rows.clear();
        if let Some(open) = &state.project
            && let Some(derived) = &open.derived
        {
            let targets = open.targets();
            // Then what was read, then what the default rules guessed when they filled the config.
            // What the last build pointed out (export, textures, the writers) first.
            for w in open
                .last_build
                .iter()
                .flat_map(|b| &b.warnings)
                .chain(&derived.warnings)
                .chain(&open.rule_warnings)
                .filter(|w| targets.shows_warning(w))
            {
                let mut args = FluentArgs::new();
                for (k, v) in &w.args {
                    args.set(k.as_str(), v.clone());
                }
                self.rows.push(Row {
                    severity: w.severity,
                    // `code` is a Fluent key from the derived data; a missing key shows the key itself.
                    text: state.i18n.tr_args(&w.code, &args),
                    subject: w
                        .subject
                        .as_ref()
                        .map(|s| subject_text(state, s))
                        .unwrap_or_default(),
                });
            }
        }
        self.made_for = Some(key);
    }
}

impl View for Messages {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let Some(open) = &state.project else {
            return;
        };
        let derived = open.derived.is_some();
        self.refresh(state);
        let p = theme::palette(ui);
        let count = |s: Severity| self.rows.iter().filter(|r| r.severity == s).count();
        let counts = [
            (Severity::Error, p.error, "severity-error"),
            (Severity::Warning, p.warning, "severity-warning"),
            (Severity::Info, p.info, "severity-info"),
        ];
        ui.horizontal(|ui| {
            ui.label(RichText::new(state.i18n.tr("warnings-heading")).strong());
            for (s, color, key) in counts {
                let (rect, r) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                ui.painter().circle_filled(rect.center(), 4.0, color);
                let n = count(s);
                r.on_hover_text(state.i18n.tr(key));
                ui.label(n.to_string());
            }
            status_line(ui, state);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let key = if state.messages_open {
                    "warnings-hide"
                } else {
                    "warnings-show"
                };
                if widgets::ghost(ui, state.i18n.tr(key)).clicked() {
                    state.messages_open = !state.messages_open;
                }
            });
        });
        if !state.messages_open {
            return;
        }
        if !derived {
            ui.weak(state.i18n.tr("warnings-not-derived"));
            return;
        }
        if self.rows.is_empty() {
            ui.colored_label(p.success, state.i18n.tr("warnings-none"));
            return;
        }
        let severity_width = theme::metrics(ui.ctx()).severity_width;
        let labels = [
            state.i18n.tr("severity-info"),
            state.i18n.tr("severity-warning"),
            state.i18n.tr("severity-error"),
        ];
        let row_height = ui.text_style_height(&egui::TextStyle::Body);
        egui::ScrollArea::vertical()
            .id_salt("warnings-list")
            .auto_shrink([false, false])
            .show_rows(ui, row_height, self.rows.len(), |ui, range| {
                for row in &self.rows[range] {
                    let (color, label) = match row.severity {
                        Severity::Info => (p.info, &labels[0]),
                        Severity::Warning => (p.warning, &labels[1]),
                        Severity::Error => (p.error, &labels[2]),
                    };
                    // One line per warning (show_rows needs equal heights); the whole text on hover.
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [severity_width, row_height],
                            egui::Label::new(egui::RichText::new(label).color(color)),
                        );
                        if !row.subject.is_empty() {
                            ui.add(egui::Label::new(
                                egui::RichText::new(&row.subject).color(p.muted),
                            ));
                        }
                        ui.add(egui::Label::new(&row.text).truncate())
                            .on_hover_text(&row.text);
                    });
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
