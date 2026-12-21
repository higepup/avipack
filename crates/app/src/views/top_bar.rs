use avipack_core::config::Platform;
use avipack_core::identity;
use avipack_i18n::FluentArgs;
use eframe::egui::{self, RichText};

use super::{View, ViewId, platform_key};
use crate::state::{AppState, Dialog};
use crate::theme;
use crate::widgets::{self, MenuEntry};

/// The top bar: the app's name, the project menu (rename, reset the setup, move or show the project folder, close,
/// delete), the platforms the
/// project is made for ("Make for", doc/ui/shell.md: platforms), a found update and Settings.
#[derive(Default)]
pub struct TopBar;

/// What the project menu offers.
#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuAction {
    None,
    Rename,
    Reset,
    Close,
    Delete,
    MoveToModel,
    MoveElsewhere,
    ShowFolder,
}

impl View for TopBar {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        ui.label(RichText::new(identity::DISPLAY_NAME).strong());
        if state.project.is_some() {
            project_menu(ui, state);
            ui.separator();
            targets(ui, state);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let open = state.open_windows.contains(&ViewId::Settings);
            if widgets::ghost_icon(ui, widgets::Icon::Gear, state.i18n.tr("settings-open"))
                .clicked()
            {
                if open {
                    state.open_windows.remove(&ViewId::Settings);
                } else {
                    state.open_windows.insert(ViewId::Settings);
                }
            }
            // A newer release that was found (doc/distribution.md, updates): opens the release notes.
            if let Some(info) = &state.updates.available {
                let mut args = FluentArgs::new();
                args.set("version", info.version.to_string());
                if widgets::button(ui, state.i18n.tr_args("update-available", &args))
                    .on_hover_text(state.i18n.tr("update-available-hint"))
                    .clicked()
                {
                    state.updates.dialog_open = true;
                }
            }
        });
    }
}

fn project_menu(ui: &mut egui::Ui, state: &mut AppState) {
    let Some(open) = &state.project else {
        return;
    };
    let busy = state.job.is_some();
    let tr = |k: &str| state.i18n.tr(k);
    let has_model = open.inputs.model.is_some();
    let next_to_model = state.is_next_to_model();
    let folder = open.project.dir().to_path_buf();
    let entries = vec![
        MenuEntry::item(MenuAction::Rename, tr("project-rename")),
        MenuEntry::item(MenuAction::Reset, tr("project-reset"))
            .disabled(open.derived.is_none().then(|| tr("project-reset-not-read"))),
        // the project folder (doc/storage.md, project folder): next to the model, or a folder the user picks
        MenuEntry::item(MenuAction::MoveToModel, tr("project-move-to-model")).disabled(
            if !has_model {
                Some(tr("project-move-no-model"))
            } else if next_to_model {
                Some(tr("project-move-already"))
            } else {
                None
            },
        ),
        MenuEntry::item(MenuAction::MoveElsewhere, tr("project-move-elsewhere")),
        MenuEntry::item(MenuAction::ShowFolder, tr("project-show-folder"))
            .note(Some(super::file_name(&folder))),
        MenuEntry::item(MenuAction::Close, tr("project-close")),
        MenuEntry::item(MenuAction::Delete, tr("project-delete")),
    ];
    let mut action = MenuAction::None;
    let name = open.project.info().name.clone();
    ui.add_enabled_ui(!busy, |ui| {
        widgets::Dropdown::new("project-menu", name)
            .width(0.0)
            .hover(&state.i18n.tr("project-menu-hint"))
            .show(ui, &mut action, &entries);
    });
    match action {
        MenuAction::None => {}
        MenuAction::Rename => {
            state.dialog = Some(Dialog::Rename(String::new()));
        }
        MenuAction::Reset => state.dialog = Some(Dialog::Reset),
        MenuAction::Close => state.close_project(),
        MenuAction::Delete => state.dialog = Some(Dialog::Delete),
        MenuAction::MoveToModel => {
            if let Some(dir) = state.model_folder() {
                state.dialog = Some(Dialog::Move(dir));
            }
        }
        MenuAction::MoveElsewhere => {
            let start = folder.parent().map(std::path::Path::to_path_buf);
            if let Some(dir) = super::pick_path(state, |d| match start {
                Some(s) if s.is_dir() => d.set_directory(s).pick_folder(),
                _ => d.pick_folder(),
            }) {
                state.dialog = Some(Dialog::Move(dir));
            }
        }
        MenuAction::ShowFolder => super::open_folder(&folder),
    }
}

/// "Make for": one chip per platform, at least one on (doc/config/targets_variants.md, targets).
fn targets(ui: &mut egui::Ui, state: &mut AppState) {
    let Some(open) = &state.project else {
        return;
    };
    let targets = open.targets();
    let editable = state.job.is_none() && open.config_error.is_none();
    let p = theme::palette(ui);
    ui.label(RichText::new(state.i18n.tr("targets-heading")).color(p.muted));
    let mut change = None;
    for platform in Platform::ALL {
        let mut on = targets.has(platform);
        // The last platform that is on can't be turned off.
        let last = on && targets.platforms().count() == 1;
        let hint = state.i18n.tr(if last {
            "targets-last-one"
        } else {
            "targets-hint"
        });
        let r = widgets::chip(
            ui,
            &mut on,
            &state.i18n.tr(platform_key(platform)),
            editable && !last,
            &hint,
        );
        if r.changed() {
            change = Some((platform, on));
        }
    }
    widgets::tip(ui, state.i18n.tr("targets-hint"));
    if let Some((platform, on)) = change {
        state.set_target(platform, on);
    }
}
