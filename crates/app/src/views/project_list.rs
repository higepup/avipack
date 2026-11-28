use eframe::egui;

use super::View;
use crate::state::AppState;

/// Create a project, and the list of projects to open.
#[derive(Default)]
pub struct ProjectList {
    new_name: String,
}

impl View for ProjectList {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        ui.heading(state.i18n.tr("projects-heading"));
        if state.storage.is_none() {
            ui.colored_label(
                state.theme.palette(ui).error,
                state.i18n.tr("projects-no-storage"),
            );
            return;
        }
        let busy = state.job.is_some();

        ui.label(state.i18n.tr("project-new-name"));
        let edit = ui.add(
            egui::TextEdit::singleline(&mut self.new_name)
                .hint_text(state.i18n.tr("project-default-name"))
                .desired_width(f32::INFINITY),
        );
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let create = ui.add_enabled(!busy, egui::Button::new(state.i18n.tr("project-create")));
        if !busy && (create.clicked() || enter) {
            state.create_project(&self.new_name);
            self.new_name.clear();
        }

        ui.separator();
        if state.projects.is_empty() {
            ui.weak(state.i18n.tr("projects-empty"));
            return;
        }
        let current = state.project.as_ref().map(|p| p.project.id().clone());
        let mut open = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for p in &state.projects {
                let selected = current.as_ref() == Some(&p.id);
                let item =
                    ui.add_enabled(!busy, egui::Button::selectable(selected, p.name.clone()));
                if item.clicked() && !selected {
                    open = Some(p.id.clone());
                }
            }
        });
        if let Some(id) = open {
            state.open_project(&id);
        }
    }
}
