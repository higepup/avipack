use crate::widgets::HintExt as _;
use std::collections::HashSet;

use avipack_core::derived::{Severity, Subject};
use avipack_i18n::FluentArgs;
use eframe::egui::{
    self, Rect, RichText, Sense, UiBuilder,
    text::{LayoutJob, TextFormat},
    vec2,
};

use super::{View, status_line};
use crate::state::AppState;
use crate::theme;
use crate::widgets;

/// The messages drawer at the bottom (doc/ui/shell.md, design: warnings): one bar with a filter switch per kind (errors,
/// warnings, notes: the dot and the count; a kind switched off is hidden from the list) and the last status
/// message; opened, the list. It lists the warnings and errors of the last derive, and what the default rules
/// pointed out when they filled the config. Their text comes from Fluent: each warning's `code` is the key.
/// Warnings that only matter for a platform the project is not built for are left out
/// (`avipack_core::targets::warning_platform`), and so are those about a mesh that is Off in Meshes & variants, its
/// shape keys or a material only such meshes use (`AvatarConfig::warning_excluded`, task 072).
///
/// A row is one line (`▸`, kind, subject, the text cut off, `copy` on the right); clicking it or its `▸` opens it,
/// the whole text wrapped over as many lines as it needs. `copy` puts the whole message on the clipboard.
///
/// The list scrolls on its own and only draws the rows in view; the translated rows are kept until the data
/// or the language changes (see [`AppState::revision`]).
#[derive(Default)]
pub struct Messages {
    rows: Vec<Row>,
    /// `(revision, language, meshes that are Off)` the rows were made for.
    made_for: Option<(u64, String, Vec<String>)>,
    /// Rows (indexes into `rows`) shown whole, over several lines.
    expanded: HashSet<usize>,
    /// The row copied last, which says "copied" until another one is.
    copied: Option<usize>,
}

/// One translated warning.
struct Row {
    severity: Severity,
    text: String,
    subject: String,
    /// Its text asks the user to read the inputs again: the row has the button ([`READ_AGAIN`]).
    read_again: bool,
}

/// Warnings whose text tells the user to read the inputs again; their rows have a "Read files again" button.
const READ_AGAIN: &[&str] = &[
    "warn-blender-file-open",
    "warn-export-mesh-not-found",
    "warn-painter-skipped",
    "warn-painter-original-open",
];

/// The kinds in the bar's order, with the key of their name.
const KINDS: [(Severity, &str); 3] = [
    (Severity::Error, "messages-filter-errors"),
    (Severity::Warning, "messages-filter-warnings"),
    (Severity::Info, "messages-filter-notes"),
];

impl Messages {
    fn refresh(&mut self, state: &AppState) {
        let excluded = state
            .project
            .as_ref()
            .and_then(|p| p.config.as_ref())
            .map(|c| c.excluded_meshes.clone())
            .unwrap_or_default();
        let key = (state.revision, state.i18n.language().to_owned(), excluded);
        if self.made_for.as_ref() == Some(&key) {
            return;
        }
        self.rows.clear();
        self.expanded.clear();
        self.copied = None;
        if let Some(open) = &state.project
            && let Some(derived) = &open.derived
        {
            let targets = open.targets();
            let config = open.config.as_ref();
            // What the last build pointed out (export, textures, the writers) first.
            // Then what was read, then what the default rules guessed when they filled the config.
            for w in open
                .last_build
                .iter()
                .flat_map(|b| &b.warnings)
                .chain(&derived.warnings)
                .chain(&open.rule_warnings)
                .filter(|w| targets.shows_warning(w))
                // about what only meshes that are Off have (task 072): hidden with it
                .filter(|w| !config.is_some_and(|c| c.warning_excluded(derived, w)))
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
                    read_again: READ_AGAIN.contains(&w.code.as_str()),
                });
            }
        }
        self.made_for = Some(key);
    }

    /// The bar: the heading, one filter switch per kind, the status message, Show / Hide.
    fn bar(&self, ui: &mut egui::Ui, state: &mut AppState) {
        let p = theme::palette(ui);
        ui.horizontal(|ui| {
            ui.label(RichText::new(state.i18n.tr("warnings-heading")).strong());
            for (severity, key) in KINDS {
                let count = self.rows.iter().filter(|r| r.severity == severity).count();
                let kind = state.i18n.tr(key);
                let mut args = FluentArgs::new();
                args.set("kind", kind.clone());
                args.set("count", count);
                let hover_key = if state.messages_filter.shows(severity) {
                    "messages-filter-shown"
                } else {
                    "messages-filter-hidden"
                };
                let hover = state.i18n.tr_args(hover_key, &args);
                let on = state.messages_filter.shows_mut(severity);
                let color = severity_color(&p, severity);
                widgets::filter_chip(ui, on, color, count, &kind, &hover);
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
    }
}

fn severity_color(p: &theme::Palette, severity: Severity) -> egui::Color32 {
    match severity {
        Severity::Info => p.info,
        Severity::Warning => p.warning,
        Severity::Error => p.error,
    }
}

/// The text a row's `copy` puts on the clipboard: kind, subject and the whole message.
fn copy_text(state: &AppState, severity: &str, row: &Row) -> String {
    let mut args = FluentArgs::new();
    args.set("severity", severity.to_owned());
    args.set("text", row.text.clone());
    if row.subject.is_empty() {
        state.i18n.tr_args("messages-copy-text", &args)
    } else {
        args.set("subject", row.subject.clone());
        state.i18n.tr_args("messages-copy-text-subject", &args)
    }
}

impl View for Messages {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        if state.project.is_none() {
            return;
        }
        self.refresh(state);
        self.bar(ui, state);
        if !state.messages_open {
            return;
        }
        let p = theme::palette(ui);
        let derived = state
            .project
            .as_ref()
            .is_some_and(|open| open.derived.is_some());
        if !derived {
            ui.weak(state.i18n.tr("warnings-not-derived"));
            return;
        }
        if self.rows.is_empty() {
            ui.colored_label(p.success, state.i18n.tr("warnings-none"));
            return;
        }
        let filter = state.messages_filter;
        let shown: Vec<usize> = (0..self.rows.len())
            .filter(|&i| filter.shows(self.rows[i].severity))
            .collect();
        if shown.is_empty() {
            let mut args = FluentArgs::new();
            args.set("count", self.rows.len());
            ui.weak(state.i18n.tr_args("messages-all-hidden", &args));
            return;
        }

        let metrics = theme::metrics(ui.ctx());
        let row_height = metrics.row_height;
        let spacing = ui.spacing().item_spacing;
        let labels = [
            state.i18n.tr("severity-info"),
            state.i18n.tr("severity-warning"),
            state.i18n.tr("severity-error"),
        ];
        let label = |s: Severity| match s {
            Severity::Info => &labels[0],
            Severity::Warning => &labels[1],
            Severity::Error => &labels[2],
        };
        let expand = state.i18n.tr("messages-expand");
        let collapse = state.i18n.tr("messages-collapse");
        let copy = state.i18n.tr("messages-copy");
        let copied = state.i18n.tr("messages-copied");
        let copy_hint = state.i18n.tr("messages-copy-hint");
        let read = super::ReadFiles::of(state);
        let read_label = state.i18n.tr(if read.before {
            "derive-run-again"
        } else {
            "derive-run"
        });
        let font = egui::TextStyle::Body.resolve(ui.style());
        // Space above an opened row's text, so its first line sits where the one-line text does.
        let pad = ((row_height - ui.text_style_height(&egui::TextStyle::Body)) / 2.0).max(0.0);

        // Rows are one line, except the opened ones: the whole text wrapped in the room between the kind and
        // `copy`. Their heights are worked out first, so the scroll area draws only the rows in view.
        let scroll = &ui.spacing().scroll;
        let width = ui.available_width() - scroll.bar_width - scroll.bar_outer_margin;
        let copy_width = [&copy, &copied]
            .iter()
            .map(|t| {
                ui.painter()
                    .layout_no_wrap((*t).clone(), font.clone(), p.text)
                    .size()
                    .x
            })
            .fold(0.0, f32::max)
            + 4.0;
        // the read button's room, when a shown row has one
        let read_width = if shown.iter().any(|&i| self.rows[i].read_again) {
            ui.painter()
                .layout_no_wrap(read_label.clone(), font.clone(), p.text)
                .size()
                .x
                + 4.0 * 4.0
                + spacing.x
        } else {
            0.0
        };
        let text_width =
            (width - 14.0 - metrics.severity_width - copy_width - read_width - 4.0 * spacing.x)
                .max(40.0);
        let wrapped = |ui: &egui::Ui, row: &Row| {
            let mut job = LayoutJob::default();
            if !row.subject.is_empty() {
                job.append(&row.subject, 0.0, TextFormat::simple(font.clone(), p.muted));
                job.append(" ", 0.0, TextFormat::simple(font.clone(), p.text));
            }
            job.append(&row.text, 0.0, TextFormat::simple(font.clone(), p.text));
            job.wrap.max_width = text_width;
            ui.painter().layout_job(job)
        };
        let heights: Vec<f32> = shown
            .iter()
            .map(|&i| {
                if self.expanded.contains(&i) {
                    (wrapped(ui, &self.rows[i]).size().y + 2.0 * pad).max(row_height)
                } else {
                    row_height
                }
            })
            .collect();
        let total = heights.iter().sum::<f32>() + spacing.y * heights.len() as f32;

        let mut toggled = None;
        let mut copy_row = None;
        let mut read_clicked = false;
        egui::ScrollArea::vertical()
            .id_salt("warnings-list")
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                ui.set_height(total);
                let origin = ui.max_rect().min;
                let mut y = 0.0;
                for (&i, &height) in shown.iter().zip(&heights) {
                    let top = y;
                    y += height + spacing.y;
                    if top + height < viewport.min.y || top > viewport.max.y {
                        continue;
                    }
                    let rect = Rect::from_min_size(origin + vec2(0.0, top), vec2(width, height));
                    let row = &self.rows[i];
                    let open = self.expanded.contains(&i);
                    let builder = UiBuilder::new()
                        .id_salt(("message", i))
                        .max_rect(rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Min));
                    ui.scope_builder(builder, |ui| {
                        // Clicking anywhere on the row opens or closes it; the controls on it are added later,
                        // so they get their own clicks.
                        let background =
                            ui.interact(rect, ui.scope_id().with("row"), Sense::click());
                        if background.hovered() {
                            ui.painter().rect_filled(rect, 0.0, p.field);
                        }
                        let hint = if open { &collapse } else { &expand };
                        if widgets::chevron(ui, open, hint).clicked() || background.clicked() {
                            toggled = Some(i);
                        }
                        ui.add_sized(
                            [metrics.severity_width, row_height],
                            egui::Label::new(
                                RichText::new(label(row.severity))
                                    .color(severity_color(&p, row.severity)),
                            )
                            .selectable(false),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                            let text = if self.copied == Some(i) {
                                &copied
                            } else {
                                &copy
                            };
                            let r = widgets::ghost(ui, text).on_hover_hint(&copy_hint);
                            if r.clicked() {
                                copy_row = Some(i);
                            }
                            if row.read_again && super::read_files_button(ui, &state.i18n, read) {
                                read_clicked = true;
                            }
                            let rest = egui::Layout::left_to_right(if open {
                                egui::Align::Min
                            } else {
                                egui::Align::Center
                            });
                            ui.with_layout(rest, |ui| {
                                if open {
                                    ui.vertical(|ui| {
                                        ui.add_space(pad);
                                        ui.add(
                                            egui::Label::new(wrapped(ui, row)).selectable(false),
                                        );
                                    });
                                    return;
                                }
                                if !row.subject.is_empty() {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&row.subject).color(p.muted),
                                        )
                                        .selectable(false),
                                    );
                                }
                                ui.add(egui::Label::new(&row.text).truncate().selectable(false));
                            });
                        });
                    });
                }
            });
        if read_clicked {
            state.start_derive(Some(ui.ctx().clone()));
        }
        if let Some(i) = copy_row {
            let row = &self.rows[i];
            ui.ctx()
                .copy_text(copy_text(state, label(row.severity), row));
            self.copied = Some(i);
        } else if let Some(i) = toggled
            && !self.expanded.remove(&i)
        {
            self.expanded.insert(i);
        }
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
