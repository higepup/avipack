//! Self-contained pieces of UI. A view draws into whatever `Ui` the layout gives it, reads and changes
//! [`AppState`], takes its strings from Fluent and its look from the theme and [`crate::widgets`] (no colour or
//! size literals).
//!
//! Adding a view: a module here, a [`ViewId`] variant (also in [`ViewId::ALL`]), a field in [`Views`],
//! then place it in `layout.rs`.

pub(crate) mod build;
mod config;
pub(crate) use config::marks;
#[cfg(test)]
pub(crate) use config::{ColliderHandle, Handle};
mod dialogs;
mod input_section;
mod job_question;
mod job_status;
mod lightbox;
pub(crate) mod link;
mod messages;
pub(crate) mod page;
mod project_tabs;
mod results;
mod settings;
pub(crate) mod setup_nav;
mod start;
mod top_bar;
mod update_dialog;
mod validation;
pub(crate) mod wire_view;

use crate::widgets;
use crate::widgets::HintExt as _;
use avipack_core::config::{AvatarConfig, Platform};
use avipack_i18n::Localizer;
use eframe::egui;

use crate::state::AppState;

/// A number that changes whenever the open project, its derived data or config, or the language does: what a view keeps
/// between frames (made-up lists, the sizes of a list's rows: [`widgets::Rows`]) is made for one. It compares the
/// config itself, so it can't miss an edit.
#[derive(Default)]
pub(crate) struct Version {
    of: Option<(u64, String, AvatarConfig)>,
    number: u64,
}

impl Version {
    /// The number for `config` now.
    pub fn of(&mut self, state: &AppState, config: &AvatarConfig) -> u64 {
        let language = state.i18n.language();
        let same = self.of.as_ref().is_some_and(|(revision, l, c)| {
            *revision == state.revision && l == language && c == config
        });
        if !same {
            self.of = Some((state.revision, language.to_owned(), config.clone()));
            self.number += 1;
        }
        self.number
    }
}

pub trait View {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState);

    /// Whether the view scrolls its own content now ([`page`]: a page with a preview, which stays put); the layout
    /// then gives it the whole region instead of a scroll area.
    fn scrolls_itself(&self, _state: &AppState) -> bool {
        false
    }

    /// Title when the view is placed in a window.
    fn title(&self, _state: &AppState) -> String {
        String::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ViewId {
    TopBar,
    ProjectTabs,
    Start,
    Inputs,
    SetupNav,
    Config,
    Statistics,
    Build,
    Messages,
    JobStatus,
    JobQuestion,
    Dialogs,
    UpdateDialog,
    Lightbox,
    Settings,
    /// The live link to Resonite (doc/resonite_link.md).
    Link,
}

impl ViewId {
    #[allow(dead_code)] // used by the layout test
    pub const ALL: &[ViewId] = &[
        ViewId::TopBar,
        ViewId::ProjectTabs,
        ViewId::Start,
        ViewId::Inputs,
        ViewId::SetupNav,
        ViewId::Config,
        ViewId::Statistics,
        ViewId::Build,
        ViewId::Messages,
        ViewId::JobStatus,
        ViewId::JobQuestion,
        ViewId::Dialogs,
        ViewId::UpdateDialog,
        ViewId::Lightbox,
        ViewId::Settings,
        ViewId::Link,
    ];
}

#[derive(Default)]
pub struct Views {
    top_bar: top_bar::TopBar,
    project_tabs: project_tabs::ProjectTabs,
    start: start::Start,
    inputs: input_section::InputSection,
    setup_nav: setup_nav::SetupNav,
    pub config: config::ConfigView,
    validation: validation::Statistics,
    build: build::Build,
    messages: messages::Messages,
    job_status: job_status::JobStatus,
    job_question: job_question::JobQuestion,
    dialogs: dialogs::Dialogs,
    update_dialog: update_dialog::UpdateDialog,
    lightbox: lightbox::Lightbox,
    settings: settings::SettingsView,
    pub link: link::LinkView,
}

impl Views {
    /// Draws a view. The config editors get the live link's hook (task 132: the in-game values on the module
    /// pages); every other view draws itself.
    pub fn show(&mut self, id: ViewId, ui: &mut egui::Ui, state: &mut AppState) {
        match id {
            ViewId::Config => self.config.show(ui, state, Some(&self.link.inline())),
            _ => self.get_mut(id).ui(ui, state),
        }
    }

    pub fn get(&self, id: ViewId) -> &dyn View {
        match id {
            ViewId::TopBar => &self.top_bar,
            ViewId::ProjectTabs => &self.project_tabs,
            ViewId::Start => &self.start,
            ViewId::Inputs => &self.inputs,
            ViewId::SetupNav => &self.setup_nav,
            ViewId::Config => &self.config,
            ViewId::Statistics => &self.validation,
            ViewId::Build => &self.build,
            ViewId::Messages => &self.messages,
            ViewId::JobStatus => &self.job_status,
            ViewId::JobQuestion => &self.job_question,
            ViewId::Dialogs => &self.dialogs,
            ViewId::UpdateDialog => &self.update_dialog,
            ViewId::Lightbox => &self.lightbox,
            ViewId::Settings => &self.settings,
            ViewId::Link => &self.link,
        }
    }
    pub fn get_mut(&mut self, id: ViewId) -> &mut dyn View {
        match id {
            ViewId::TopBar => &mut self.top_bar,
            ViewId::ProjectTabs => &mut self.project_tabs,
            ViewId::Start => &mut self.start,
            ViewId::Inputs => &mut self.inputs,
            ViewId::SetupNav => &mut self.setup_nav,
            ViewId::Config => &mut self.config,
            ViewId::Statistics => &mut self.validation,
            ViewId::Build => &mut self.build,
            ViewId::Messages => &mut self.messages,
            ViewId::JobStatus => &mut self.job_status,
            ViewId::JobQuestion => &mut self.job_question,
            ViewId::Dialogs => &mut self.dialogs,
            ViewId::UpdateDialog => &mut self.update_dialog,
            ViewId::Lightbox => &mut self.lightbox,
            ViewId::Settings => &mut self.settings,
            ViewId::Link => &mut self.link,
        }
    }
}

/// The Fluent key of a platform's name.
pub fn platform_key(platform: Platform) -> &'static str {
    match platform {
        Platform::Unity => "platform-unity",
        Platform::Resonite => "platform-resonite",
    }
}

/// A native file dialog starting in the last used folder.
fn file_dialog(state: &AppState) -> rfd::FileDialog {
    let dialog = rfd::FileDialog::new();
    match &state.settings.last_folder {
        Some(dir) if dir.is_dir() => dialog.set_directory(dir),
        _ => dialog,
    }
}

/// Opens a folder in the system's file manager (not in tests).
#[cfg_attr(test, allow(unused_variables, unreachable_code))]
pub(crate) fn open_folder(dir: &std::path::Path) {
    #[cfg(test)]
    return;
    #[cfg(target_os = "windows")]
    let cmd = "explorer";
    #[cfg(target_os = "macos")]
    let cmd = "open";
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let cmd = "xdg-open";
    let _ = std::process::Command::new(cmd).arg(dir).spawn();
}

/// A path from a native file dialog. UI tests queue the "picked" path in `AppState::test_picks` instead (a native
/// dialog can't be driven there, so none opens).
#[cfg_attr(test, allow(unused_variables))]
fn pick_path(
    state: &AppState,
    dialog: impl FnOnce(rfd::FileDialog) -> Option<std::path::PathBuf>,
) -> Option<std::path::PathBuf> {
    #[cfg(test)]
    {
        state.test_picks.lock().ok()?.pop_front()
    }
    #[cfg(not(test))]
    {
        dialog(file_dialog(state))
    }
}

/// The file name of a path (the whole path when it has none).
fn file_name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Shows the status message when it is a warning or an error (info is not shown: doc/ui/shell.md, no "done" text),
/// with a button that dismisses it.
/// The "Read files" button (`derive-run`, or `derive-run-again` once read) wherever a message asks the user to read
/// the inputs (again): the preview placeholders, the Build tab, the drawer's rows. Disabled while they can't be
/// read (a job running, no model). Returns whether it was clicked; the caller starts the derive
/// ([`AppState::start_derive`]) when `state` is free.
pub(crate) fn read_files_button(ui: &mut egui::Ui, i18n: &Localizer, read: ReadFiles) -> bool {
    let key = if read.before {
        "derive-run-again"
    } else {
        "derive-run"
    };
    widgets::button_enabled(ui, read.can, i18n.tr(key)).clicked()
}

/// Whether the inputs can be read now, and whether they were read before (for the button's words).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ReadFiles {
    pub can: bool,
    pub before: bool,
}

impl ReadFiles {
    pub fn of(state: &AppState) -> Self {
        Self {
            can: state.can_derive(),
            before: state.project.as_ref().is_some_and(|o| o.derived.is_some()),
        }
    }
}

/// "Read the inputs first: …" with the button that reads them, for a page that shows nothing before the first read
/// (Avatar setup, Statistics, Build). Starts reading when it is clicked.
pub(crate) fn not_read(ui: &mut egui::Ui, state: &mut AppState) {
    let read = ReadFiles::of(state);
    let p = crate::theme::palette(ui);
    let mut clicked = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new(state.i18n.tr("config-not-derived")).color(p.muted));
        clicked = read_files_button(ui, &state.i18n, read);
    });
    if clicked {
        state.start_derive(Some(ui.ctx().clone()));
    }
}

fn status_line(ui: &mut egui::Ui, state: &mut AppState) {
    use avipack_core::derived::Severity;
    let Some(status) = &state.status else {
        return;
    };
    let p = crate::theme::palette(ui);
    let color = match status.severity {
        Severity::Info => return,
        Severity::Warning => p.warning,
        Severity::Error => p.error,
    };
    let text = state.text(&status.message);
    ui.add(egui::Label::new(egui::RichText::new(&text).color(color)).truncate())
        .on_hover_hint(&text);
    if crate::widgets::close_button(ui, &state.i18n.tr("status-dismiss")).clicked() {
        state.status = None;
    }
}
