use eframe::egui::{self, Sense, Stroke, TextStyle, WidgetInfo, accesskit::Role, vec2};

use super::View;
use super::setup_nav::badge_count;
use crate::state::{AppState, ProjectTab};
use crate::theme;
use crate::widgets;

/// The open project's tabs: Inputs, Avatar setup, Validation, Build; the current one in inverse video. Avatar setup
/// carries a badge with the warnings that can be fixed there.
#[derive(Default)]
pub struct ProjectTabs;

impl View for ProjectTabs {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let p = theme::palette(ui);
        let mut pick = None;
        ui.spacing_mut().item_spacing.x = 4.0;
        for tab in ProjectTab::ALL {
            let current = state.tab == tab;
            let text = state.i18n.tr(tab.key());
            let galley = ui.painter().layout_no_wrap(
                text.clone(),
                TextStyle::Body.resolve(ui.style()),
                egui::Color32::PLACEHOLDER,
            );
            let size = vec2(galley.size().x + 20.0, galley.size().y + 6.0);
            let (rect, r) = ui.allocate_exact_size(size, Sense::click());
            r.widget_info(|| WidgetInfo::selected(Role::Tab, true, current, &text));
            let fg = if current {
                ui.painter().rect_filled(rect, 0.0, p.accent);
                p.on_accent
            } else if r.hovered() {
                p.text
            } else {
                p.muted
            };
            ui.painter()
                .galley(rect.center() - galley.size() / 2.0, galley, fg);
            if r.has_focus() {
                ui.painter().rect_stroke(
                    rect,
                    0.0,
                    Stroke::new(1.0, p.accent),
                    egui::StrokeKind::Inside,
                );
            }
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
