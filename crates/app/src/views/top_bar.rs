use crate::widgets::HintExt as _;
use avipack_core::config::Platform;
use avipack_core::identity;
use avipack_i18n::FluentArgs;
use eframe::egui::{self, RichText};

use super::{View, ViewId, platform_key};
use crate::state::{AppState, Dialog};
use crate::theme;
use crate::widgets::{self, MenuEntry};
use crate::window_frame;

/// The top bar, in place of the window's title bar ([`window_frame`]): the app's name, the project menu (rename, reset
/// the setup, move or show the project folder, close, delete), the platforms the project is made for ("Make for",
/// doc/ui/shell.md: platforms), a found update and Settings. In a narrow window it leaves texts out ([`Fit`]), so the
/// window buttons and some empty space to drag by always stay.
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

/// Empty space the bar always keeps, to drag the window by.
const DRAG_SPACE: f32 = 48.0;
/// The project menu's field is cut to this before the bar leaves out other texts, and in the end to the second.
const PROJECT_WIDTH: f32 = 160.0;
const PROJECT_MIN_WIDTH: f32 = 56.0;

/// What of the bar is shown at the window's width.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fit {
    app_name: bool,
    /// "Make for" and its ⓘ (the chips say the same on hover).
    make_for: bool,
    /// Settings and the update with their text, else only the icon.
    settings_text: bool,
    update_text: bool,
    /// The project menu's field is no wider than this.
    project_width: f32,
}

impl Fit {
    fn new(ui: &egui::Ui, state: &AppState, update: Option<&str>, room: f32) -> Self {
        let font = egui::TextStyle::Body.resolve(ui.style());
        let gap = ui.spacing().item_spacing.x;
        let text = |t: &str| {
            let galley =
                ui.painter()
                    .layout_no_wrap(t.to_owned(), font.clone(), egui::Color32::WHITE);
            galley.size().x + 4.0 + gap
        };
        let tr = |k: &str| text(&state.i18n.tr(k));
        let icon = widgets::ICON_WIDTH + gap;
        let app_name = text(identity::DISPLAY_NAME);
        let make_for = tr("targets-heading") + icon;
        let project = state
            .project
            .as_ref()
            .map(|open| text(&format!("[ {} ▾ ]", open.project.info().name)));
        let chips: f32 = Platform::ALL
            .iter()
            .map(|p| text("● ") + tr(platform_key(*p)))
            .sum::<f32>()
            + gap;
        let mut fit = Self {
            app_name: true,
            make_for: true,
            settings_text: true,
            update_text: true,
            project_width: f32::INFINITY,
        };
        // the room left for the project menu's field
        let left = |fit: &Self| {
            let mut used = DRAG_SPACE + icon;
            if fit.app_name {
                used += app_name;
            }
            if fit.settings_text {
                used += tr("settings-open");
            }
            if let Some(update) = update {
                used += if fit.update_text { text(update) } else { icon };
            }
            if project.is_some() {
                used += chips + if fit.make_for { make_for } else { 0.0 };
            }
            room - used
        };
        let need = project.unwrap_or(0.0).min(PROJECT_WIDTH);
        for leave_out in [
            |fit: &mut Self| fit.settings_text = false,
            |fit: &mut Self| fit.make_for = false,
            |fit: &mut Self| fit.update_text = false,
            |fit: &mut Self| fit.app_name = false,
        ] {
            if left(&fit) >= need {
                break;
            }
            leave_out(&mut fit);
        }
        if left(&fit) < project.unwrap_or(0.0) {
            fit.project_width = left(&fit).max(PROJECT_MIN_WIDTH);
        }
        fit
    }
}

impl View for TopBar {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let [left, right] = window_frame::bar_insets(ui.ctx());
        let update = state.updates.available.as_ref().map(|info| {
            let mut args = FluentArgs::new();
            args.set("version", info.version.to_string());
            state.i18n.tr_args("update-available", &args)
        });
        let room = ui.available_width() - left - right;
        let fit = Fit::new(ui, state, update.as_deref(), room);
        let bar = ui.max_rect();
        ui.add_space(left);
        if fit.app_name {
            ui.label(RichText::new(identity::DISPLAY_NAME).strong());
        }
        let mut held = Vec::new();
        if state.project.is_some() {
            let start = ui.cursor().left();
            project_menu(ui, state, fit.project_width);
            ui.separator();
            targets(ui, state, fit.make_for);
            let end = ui.min_rect().right();
            held.push(egui::Rect::from_x_y_ranges(start..=end, bar.y_range()));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(right);
            let open = state.open_windows.contains(&ViewId::Settings);
            let text = state.i18n.tr("settings-open");
            let mut start;
            let settings = if fit.settings_text {
                widgets::ghost_icon(ui, widgets::Icon::Gear, &text)
            } else {
                widgets::icon_link(ui, widgets::Icon::Gear, &text).on_hover_hint(&text)
            };
            start = settings.rect.left();
            if settings.clicked() {
                if open {
                    state.open_windows.remove(&ViewId::Settings);
                } else {
                    state.open_windows.insert(ViewId::Settings);
                }
            }
            // A newer release that was found (doc/distribution.md, updates): opens the release notes.
            if let Some(update) = &update {
                let hint = state.i18n.tr("update-available-hint");
                let r = if fit.update_text {
                    widgets::button(ui, update).on_hover_hint(hint)
                } else {
                    widgets::icon_link(ui, widgets::Icon::Take, update)
                        .on_hover_hint(format!("{update}\n{hint}"))
                };
                start = r.rect.left();
                if r.clicked() {
                    state.updates.dialog_open = true;
                }
            }
            held.push(egui::Rect::from_x_y_ranges(
                start..=f32::INFINITY,
                bar.y_range(),
            ));
        });
        window_frame::set_held(ui.ctx(), held);
    }
}

fn project_menu(ui: &mut egui::Ui, state: &mut AppState, max_width: f32) {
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
    let mut hint = state.i18n.tr("project-menu-hint");
    if max_width.is_finite() {
        // the field may cut the name
        hint = format!("{name}\n{hint}");
    }
    ui.add_enabled_ui(!busy, |ui| {
        widgets::Dropdown::new("project-menu", name)
            .width(0.0)
            .max_width(max_width)
            .hover(&hint)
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
fn targets(ui: &mut egui::Ui, state: &mut AppState, heading: bool) {
    let Some(open) = &state.project else {
        return;
    };
    let targets = open.targets();
    let editable = state.job.is_none() && open.config_error.is_none();
    let p = theme::palette(ui);
    if heading {
        ui.label(RichText::new(state.i18n.tr("targets-heading")).color(p.muted));
    }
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
    if heading {
        widgets::tip(ui, state.i18n.tr("targets-hint"));
    }
    if let Some((platform, on)) = change {
        state.set_target(platform, on);
    }
}
