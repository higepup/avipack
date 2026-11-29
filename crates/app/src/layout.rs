//! Where each view goes. Rearranging the screen means editing [`Layout::default`] only; views do not
//! know where they are placed.

use eframe::egui;

use crate::state::AppState;
use crate::views::{ViewId, Views};

/// A screen region. Bars lay their views out in a row, side panels and the centre in a column. Side panels and
/// the centre scroll on their own; the bottom panel gives its views a fixed, resizable height and they scroll
/// their own lists (so a long list never grows the page).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    TopBar,
    BottomBar,
    Left,
    Right,
    /// A resizable panel under the centre, between the side panels.
    Bottom,
    Center,
    /// Floating windows, one per view, shown while the view is in [`AppState::open_windows`].
    Window,
    /// Drawn last, over everything (modal dialogs that show themselves when needed).
    Overlay,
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
                    vec![ViewId::Targets, ViewId::Inputs, ViewId::Config],
                ),
                (Region::Bottom, vec![ViewId::Warnings]),
                (Region::BottomBar, vec![ViewId::JobStatus]),
                (Region::Window, vec![ViewId::Settings]),
                (Region::Overlay, vec![ViewId::JobQuestion]),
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
        let height = state.theme.metrics.bottom_panel_height;
        // egui needs the outer panels before the central one; the bottom panel sits between the side panels.
        for region in [
            Region::TopBar,
            Region::BottomBar,
            Region::Left,
            Region::Right,
            Region::Bottom,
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
                Region::Bottom => egui::Panel::bottom(salt)
                    .default_size(height)
                    .resizable(true),
                Region::Center | Region::Window | Region::Overlay => unreachable!(),
            };
            panel.show(ui, |ui| match region {
                Region::TopBar | Region::BottomBar => draw(ui, true, &ids, views, state),
                Region::Bottom => draw(ui, false, &ids, views, state),
                _ => {
                    egui::ScrollArea::vertical()
                        .id_salt(region_salt(region))
                        .show(ui, |ui| draw(ui, false, &ids, views, state));
                }
            });
        }
        let ids = self.views_in(Region::Center);
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(region_salt(Region::Center))
                .show(ui, |ui| draw(ui, false, &ids, views, state));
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
        for id in self.views_in(Region::Overlay) {
            views.get_mut(id).ui(ui, state);
        }
    }
}

fn region_salt(region: Region) -> String {
    format!("{region:?}-scroll")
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
