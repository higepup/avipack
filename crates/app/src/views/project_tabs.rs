use eframe::egui;

use super::View;
use super::setup_nav::badge_count;
use crate::state::{AppState, ProjectTab};
use crate::widgets;

/// A tab's icon.
fn icon(tab: ProjectTab) -> widgets::Icon {
    match tab {
        ProjectTab::Inputs => widgets::Icon::File,
        ProjectTab::Setup => widgets::Icon::Setup,
        ProjectTab::Validation => widgets::Icon::Check,
        ProjectTab::Build => widgets::Icon::Package,
    }
}

/// The open project's tabs: Inputs, Avatar setup, Validation, Build; the current one in inverse video. Avatar setup
/// carries a badge with the warnings that can be fixed there.
#[derive(Default)]
pub struct ProjectTabs;

impl View for ProjectTabs {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let mut pick = None;
        ui.spacing_mut().item_spacing.x = 4.0;
        for tab in ProjectTab::ALL {
            let current = state.tab == tab;
            let r = widgets::tab_icon(ui, &state.i18n.tr(tab.key()), Some(icon(tab)), current);
            if r.clicked() {
                pick = Some(tab);
            }
            if tab == ProjectTab::Setup {
                let count = badge_count(state, None);
                if count > 0 {
                    widgets::badge(ui, count, &state.i18n.tr("setup-badge-hint"));
                }
            }
        }
        if let Some(t) = pick {
            state.tab = t;
        }
    }
}
