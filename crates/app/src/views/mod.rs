//! Self-contained pieces of UI. A view draws into whatever `Ui` the layout gives it, reads and changes
//! [`AppState`], takes its strings from Fluent and its look from the theme (no colour or size literals).
//!
//! Adding a view: a module here, a [`ViewId`] variant (also in [`ViewId::ALL`]), a field in [`Views`],
//! then place it in `layout.rs`.

mod config;
mod input_section;
mod job_question;
mod job_status;
mod project_list;
mod settings;
mod targets;
mod toolbar;
mod warnings;

use eframe::egui;

pub use targets::platform_key;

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
    Toolbar,
    ProjectList,
    Targets,
    Inputs,
    Config,
    Warnings,
    JobStatus,
    JobQuestion,
    Settings,
}

impl ViewId {
    #[allow(dead_code)] // used by the layout test
    pub const ALL: &[ViewId] = &[
        ViewId::Toolbar,
        ViewId::ProjectList,
        ViewId::Targets,
        ViewId::Inputs,
        ViewId::Config,
        ViewId::Warnings,
        ViewId::JobStatus,
        ViewId::JobQuestion,
        ViewId::Settings,
    ];
}

#[derive(Default)]
pub struct Views {
    toolbar: toolbar::Toolbar,
    project_list: project_list::ProjectList,
    targets: targets::TargetsView,
    inputs: input_section::InputSection,
    pub config: config::ConfigView,
    warnings: warnings::Warnings,
    job_status: job_status::JobStatus,
    job_question: job_question::JobQuestion,
    settings: settings::SettingsView,
}

impl Views {
    pub fn get_mut(&mut self, id: ViewId) -> &mut dyn View {
        match id {
            ViewId::Toolbar => &mut self.toolbar,
            ViewId::ProjectList => &mut self.project_list,
            ViewId::Targets => &mut self.targets,
            ViewId::Inputs => &mut self.inputs,
            ViewId::Config => &mut self.config,
            ViewId::Warnings => &mut self.warnings,
            ViewId::JobStatus => &mut self.job_status,
            ViewId::JobQuestion => &mut self.job_question,
            ViewId::Settings => &mut self.settings,
        }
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

/// A path as one line: the file name, with the full path on hover, and a note when it no longer exists.
fn path_label(ui: &mut egui::Ui, state: &AppState, path: &std::path::Path) -> egui::Response {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let missing = !path.exists();
    let response = ui.label(name).on_hover_text(path.display().to_string());
    if missing {
        ui.colored_label(
            state.theme.palette(ui).error,
            state.i18n.tr("inputs-missing"),
        )
        .on_hover_text(state.i18n.tr("inputs-missing-hint"));
    }
    response
}
