//! Self-contained pieces of UI. A view draws into whatever `Ui` the layout gives it, reads and changes
//! [`AppState`], takes its strings from Fluent and its look from the theme and [`crate::widgets`] (no colour or
//! size literals).
//!
//! Adding a view: a module here, a [`ViewId`] variant (also in [`ViewId::ALL`]), a field in [`Views`],
//! then place it in `layout.rs`.

pub(crate) mod build;
mod config;
mod dialogs;
mod input_section;
mod job_question;
mod job_status;
mod messages;
mod project_tabs;
mod results;
mod settings;
mod setup_nav;
mod start;
mod top_bar;
mod update_dialog;
mod validation;
pub(crate) mod wire_view;

use avipack_core::config::Platform;
use eframe::egui;

use crate::state::AppState;

pub trait View {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState);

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
    Validation,
    Build,
    Messages,
    JobStatus,
    JobQuestion,
    Dialogs,
    UpdateDialog,
    Settings,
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
        ViewId::Validation,
        ViewId::Build,
        ViewId::Messages,
        ViewId::JobStatus,
        ViewId::JobQuestion,
        ViewId::Dialogs,
        ViewId::UpdateDialog,
        ViewId::Settings,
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
    validation: validation::Validation,
    build: build::Build,
    messages: messages::Messages,
    job_status: job_status::JobStatus,
    job_question: job_question::JobQuestion,
    dialogs: dialogs::Dialogs,
    update_dialog: update_dialog::UpdateDialog,
    settings: settings::SettingsView,
}

impl Views {
    pub fn get_mut(&mut self, id: ViewId) -> &mut dyn View {
        match id {
            ViewId::TopBar => &mut self.top_bar,
            ViewId::ProjectTabs => &mut self.project_tabs,
            ViewId::Start => &mut self.start,
            ViewId::Inputs => &mut self.inputs,
            ViewId::SetupNav => &mut self.setup_nav,
            ViewId::Config => &mut self.config,
            ViewId::Validation => &mut self.validation,
            ViewId::Build => &mut self.build,
            ViewId::Messages => &mut self.messages,
            ViewId::JobStatus => &mut self.job_status,
            ViewId::JobQuestion => &mut self.job_question,
            ViewId::Dialogs => &mut self.dialogs,
            ViewId::UpdateDialog => &mut self.update_dialog,
            ViewId::Settings => &mut self.settings,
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

/// The file name of a path (the whole path when it has none).
fn file_name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Shows the status message when it is a warning or an error (info is not shown: doc/ui.md, no "done" text),
/// with a button that dismisses it.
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
        .on_hover_text(&text);
    if crate::widgets::close_button(ui, &state.i18n.tr("status-dismiss")).clicked() {
        state.status = None;
    }
}
