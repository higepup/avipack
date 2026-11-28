//! Where each view goes. Rearranging the screen means editing [`Layout::default`] only; views do not
//! know where they are placed.

use eframe::egui;

use crate::state::AppState;
use crate::views::{ViewId, Views};

/// A screen region. Bars lay their views out in a row, side panels and the centre in a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    TopBar,
    BottomBar,
    Left,
    Right,
    Center,
    /// Floating windows, one per view, shown while the view is in [`AppState::open_windows`].
    Window,
}

#[derive(Clone, Debug)]
pub struct Layout {
    /// Views per region, in drawing order. A region with no views is not shown.
    pub regions: Vec<(Region, Vec<ViewId>)>,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            regions: vec![
                (Region::TopBar, vec![ViewId::Toolbar]),
                (Region::Left, vec![ViewId::ProjectList]),
                (
                    Region::Center,
                    vec![ViewId::Inputs, ViewId::Config, ViewId::Warnings],
                ),
                (Region::BottomBar, vec![ViewId::JobStatus]),
                (Region::Window, vec![ViewId::Settings]),
            ],
        }
    }
}

impl Layout {
    fn views_in(&self, region: Region) -> Vec<ViewId> {
        self.regions
            .iter()
            .filter(|(r, _)| *r == region)
            .flat_map(|(_, v)| v.iter().copied())
            .collect()
    }

    pub fn show(&self, ui: &mut egui::Ui, views: &mut Views, state: &mut AppState) {
        let width = state.theme.metrics.side_panel_width;
        // egui needs the outer panels before the central one.
        for region in [
            Region::TopBar,
            Region::BottomBar,
            Region::Left,
            Region::Right,
        ] {
            let ids = self.views_in(region);
            if ids.is_empty() {
                continue;
            }
            let salt = format!("{region:?}");
            let panel = match region {
                Region::TopBar => egui::Panel::top(salt),
                Region::BottomBar => egui::Panel::bottom(salt),
                Region::Left => egui::Panel::left(salt).default_size(width).resizable(true),
                Region::Right => egui::Panel::right(salt).default_size(width).resizable(true),
                Region::Center | Region::Window => unreachable!(),
            };
            let row = matches!(region, Region::TopBar | Region::BottomBar);
            panel.show(ui, |ui| draw(ui, row, &ids, views, state));
        }
        let ids = self.views_in(Region::Center);
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| draw(ui, false, &ids, views, state));
        });
        for id in self.views_in(Region::Window) {
            let mut open = state.open_windows.contains(&id);
            if !open {
                continue;
            }
            let view = views.get_mut(id);
            egui::Window::new(view.title(state))
                .id(egui::Id::unique(("window", id)))
                .open(&mut open)
                .collapsible(false)
                .show(ui.ctx(), |ui| view.ui(ui, state));
            if !open {
                state.open_windows.remove(&id);
            }
        }
    }
}

fn draw(ui: &mut egui::Ui, row: bool, ids: &[ViewId], views: &mut Views, state: &mut AppState) {
    let each = |ui: &mut egui::Ui| {
        for id in ids {
            views.get_mut(*id).ui(ui, state);
        }
    };
    if row {
        ui.horizontal(each);
    } else {
        ui.vertical(each);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_view_is_placed_once() {
        let layout = Layout::default();
        let placed: Vec<ViewId> = layout
            .regions
            .iter()
            .flat_map(|(_, v)| v.iter().copied())
            .collect();
        for id in ViewId::ALL {
            assert_eq!(placed.iter().filter(|p| *p == id).count(), 1, "{id:?}");
        }
    }
}
