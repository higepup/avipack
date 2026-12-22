use crate::widgets::HintExt as _;
use std::path::PathBuf;

use avipack_i18n::FluentArgs;
use eframe::egui::{self, RichText};

use super::{View, file_dialog};
use crate::state::AppState;
use crate::theme;
use crate::update::Phase;
use crate::widgets::{self, Dropdown, MenuEntry};

/// App settings: language, Blender / Painter paths, whether Painter may open, update check. Every change is saved right away.
#[derive(Default)]
pub struct SettingsView;

/// Which tool path a row edits.
#[derive(Clone, Copy)]
enum Tool {
    Blender,
    Painter,
}

impl View for SettingsView {
    fn title(&self, state: &AppState) -> String {
        state.i18n.tr("settings-heading")
    }

    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        if state.storage.is_none() {
            ui.colored_label(
                state.theme.palette(ui).error,
                state.i18n.tr("settings-not-saved"),
            );
        }
        egui::Grid::new("settings")
            .num_columns(2)
            .spacing(state.theme.metrics.grid_spacing)
            .show(ui, |ui| {
                ui.label(state.i18n.tr("settings-language"));
                language_picker(ui, state);
                ui.end_row();

                ui.label(state.i18n.tr("settings-blender"));
                tool_path(ui, state, Tool::Blender);
                ui.end_row();

                ui.label(state.i18n.tr("settings-painter"));
                tool_path(ui, state, Tool::Painter);
                ui.end_row();

                ui.label(String::new());
                ui.vertical(|ui| {
                    let mut never = state.settings.never_launch_painter;
                    if widgets::checkbox(ui, &mut never, state.i18n.tr("settings-painter-never"))
                        .on_hover_hint(state.i18n.tr("settings-painter-never-hint"))
                        .changed()
                    {
                        state.settings.never_launch_painter = never;
                        state.save_settings();
                    }
                    let mut ask = state.settings.ask_before_painter;
                    if widgets::checkbox_enabled(
                        ui,
                        !never,
                        &mut ask,
                        state.i18n.tr("settings-painter-ask"),
                    )
                    .changed()
                    {
                        state.settings.ask_before_painter = ask;
                        state.save_settings();
                    }
                });
                ui.end_row();

                ui.label(state.i18n.tr("settings-updates"));
                updates(ui, state);
                ui.end_row();
            });
        ui.weak(state.i18n.tr("settings-tools-hint"));
    }
}

/// "Check on start", "Check now", this version and what the last check found (doc/distribution.md, updates). A
/// check that failed only because no updates are published for this build is a muted note, not an error.
fn updates(ui: &mut egui::Ui, state: &mut AppState) {
    let p = crate::theme::palette(ui);
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            let mut check = state.settings.check_updates_on_start;
            if widgets::checkbox(ui, &mut check, state.i18n.tr("settings-updates-on-start"))
                .changed()
            {
                state.settings.check_updates_on_start = check;
                state.save_settings();
            }
            let busy = state.updates.busy();
            if widgets::button_enabled(ui, !busy, state.i18n.tr("settings-updates-check")).clicked()
            {
                state.updates.check(Some(ui.ctx().clone()));
            }
        });
        let mut args = FluentArgs::new();
        args.set(
            "version",
            avipack_core::update::current_version().to_string(),
        );
        let version = state.i18n.tr_args("settings-updates-version", &args);
        // What the last check said, on its own line under the version (wrapped: long in some languages).
        let note = match &state.updates.phase {
            Phase::Checking => Some((state.i18n.tr("settings-updates-checking"), p.muted)),
            Phase::UpToDate => Some((state.i18n.tr("settings-updates-newest"), p.success)),
            Phase::Unavailable(m) => Some((state.text(m), p.muted)),
            Phase::CheckFailed(m) => Some((state.text(m), p.error)),
            _ => None,
        };
        let width = theme::metrics(ui.ctx()).dialog_width;
        ui.horizontal(|ui| {
            ui.label(RichText::new(version).color(p.muted));
            if let Some(info) = &state.updates.available {
                let mut args = FluentArgs::new();
                args.set("version", info.version.to_string());
                if widgets::button(ui, state.i18n.tr_args("settings-updates-found", &args))
                    .clicked()
                {
                    state.updates.dialog_open = true;
                }
            }
        });
        if let Some((text, color)) = note {
            ui.scope(|ui| {
                ui.set_max_width(width);
                ui.add(egui::Label::new(RichText::new(text).color(color)).wrap());
            });
        }
    });
}

fn language_picker(ui: &mut egui::Ui, state: &mut AppState) {
    let current = state.i18n.language().to_owned();
    let current_name = state
        .languages
        .iter()
        .find(|l| l.id == current)
        .map_or_else(|| current.clone(), |l| l.name.clone());
    let mut selected = current.clone();
    let entries: Vec<MenuEntry<String>> = state
        .languages
        .iter()
        .map(|l| MenuEntry::item(l.id.clone(), l.name.clone()))
        .collect();
    Dropdown::new("language", current_name).show(ui, &mut selected, &entries);
    if selected != current {
        state.set_language(&selected);
    }
}

fn tool_path(ui: &mut egui::Ui, state: &mut AppState, tool: Tool) {
    let current = match tool {
        Tool::Blender => state.settings.blender_path.clone(),
        Tool::Painter => state.settings.painter_path.clone(),
    };
    let mut changed: Option<Option<PathBuf>> = None;
    ui.horizontal(|ui| {
        match &current {
            Some(p) => {
                ui.label(p.display().to_string());
                if !p.is_file() {
                    ui.colored_label(
                        state.theme.palette(ui).error,
                        state.i18n.tr("settings-tool-not-found"),
                    );
                }
            }
            None => {
                ui.weak(state.i18n.tr("settings-tool-auto"));
            }
        }
        if widgets::button_icon(
            ui,
            widgets::Icon::File,
            state.i18n.tr("settings-tool-browse"),
        )
        .clicked()
            && let Some(p) = file_dialog(state).pick_file()
        {
            changed = Some(Some(p));
        }
        if current.is_some() && widgets::button(ui, state.i18n.tr("settings-tool-reset")).clicked()
        {
            changed = Some(None);
        }
    });
    if let Some(value) = changed {
        match tool {
            Tool::Blender => state.settings.blender_path = value,
            Tool::Painter => state.settings.painter_path = value,
        }
        state.save_settings();
    }
}
