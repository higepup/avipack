//! Where each view goes. Rearranging the screen means editing [`Layout::default`] only; views do not
//! know where they are placed.
//!
//! The screens (doc/ui/shell.md, design): without a project the start screen; with one the top bar, the tab bar and
//! one tab's views, the messages drawer at the bottom, and a bar under it only while a step runs.

use eframe::egui;

use crate::state::{AppState, ProjectTab};
use crate::theme;
use crate::views::{ViewId, Views, page, setup_nav};
use crate::widgets::ScrollAreaExt as _;
use crate::window_frame;

/// A screen region. Bars lay their views out in a row, side panels and the centre in a column. Side panels and
/// the centre scroll on their own; the drawer gives its views a fixed, resizable height while open and they
/// scroll their own lists (so a long list never grows the page).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    TopBar,
    /// A second bar under the top bar (the project's tabs).
    TabBar,
    BottomBar,
    Left,
    Right,
    /// The drawer under the centre, between the side panels: one line when closed, resizable when open
    /// ([`AppState::messages_open`]).
    Drawer,
    Center,
    /// Floating windows, one per view, shown while the view is in [`AppState::open_windows`].
    Window,
    /// Drawn last, over everything (modal dialogs that show themselves when needed).
    Overlay,
}

/// When a region's views are shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Always,
    /// No project is open (the start screen).
    NoProject,
    /// A project is open.
    Project,
    /// A project is open on this tab.
    Tab(ProjectTab),
    /// A step is running.
    Job,
}

impl When {
    fn holds(self, state: &AppState) -> bool {
        match self {
            When::Always => true,
            When::NoProject => state.project.is_none(),
            When::Project => state.project.is_some(),
            When::Tab(t) => state.project.is_some() && state.tab == t,
            When::Job => state.job.is_some(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Layout {
    /// Views per region and condition, in drawing order. A region with no views shown is not drawn.
    pub regions: Vec<(Region, When, Vec<ViewId>)>,
}

impl Default for Layout {
    fn default() -> Self {
        use ProjectTab::*;
        Self {
            regions: vec![
                (Region::TopBar, When::Always, vec![ViewId::TopBar]),
                (Region::TabBar, When::Project, vec![ViewId::ProjectTabs]),
                (Region::BottomBar, When::Job, vec![ViewId::JobStatus]),
                (Region::Drawer, When::Project, vec![ViewId::Messages]),
                (Region::Left, When::Tab(Setup), vec![ViewId::SetupNav]),
                (Region::Center, When::NoProject, vec![ViewId::Start]),
                (Region::Center, When::Tab(Inputs), vec![ViewId::Inputs]),
                (
                    Region::Center,
                    When::Tab(Setup),
                    vec![ViewId::Config, ViewId::Link],
                ),
                (
                    Region::Center,
                    When::Tab(Statistics),
                    vec![ViewId::Statistics],
                ),
                (Region::Center, When::Tab(Build), vec![ViewId::Build]),
                (Region::Window, When::Always, vec![ViewId::Settings]),
                (
                    Region::Overlay,
                    When::Always,
                    vec![
                        ViewId::Lightbox,
                        ViewId::JobQuestion,
                        ViewId::Dialogs,
                        ViewId::UpdateDialog,
                    ],
                ),
            ],
        }
    }
}

impl Layout {
    fn views_in(&self, region: Region, state: &AppState) -> Vec<ViewId> {
        self.regions
            .iter()
            .filter(|(r, w, _)| *r == region && w.holds(state))
            .flat_map(|(_, _, v)| v.iter().copied())
            .collect()
    }

    pub fn show(&self, ui: &mut egui::Ui, views: &mut Views, state: &mut AppState) {
        let m = theme::metrics(ui.ctx());
        let p = theme::palette(ui);
        let bar = egui::Frame::NONE
            .fill(p.bg)
            .inner_margin(egui::Margin::symmetric(
                m.page_padding as i8,
                m.bar_padding as i8,
            ));
        let page = egui::Frame::NONE
            .fill(p.bg)
            .inner_margin(egui::Margin::same(m.page_padding as i8));
        // egui needs the outer panels before the central one; the drawer sits between the side panels.
        for region in [
            Region::TopBar,
            Region::TabBar,
            Region::BottomBar,
            Region::Left,
            Region::Right,
            Region::Drawer,
        ] {
            let ids = self.views_in(region, state);
            if ids.is_empty() {
                continue;
            }
            let salt = format!("{region:?}");
            let window = ui.available_width();
            let panel = match region {
                // the title bar and the tabs under it: the same height and padding (doc/ui/shell.md, margins). The
                // separator line under each is on top of that
                Region::TopBar | Region::TabBar => egui::Panel::top(salt)
                    .exact_size(m.bar_height() + separator_width(ui))
                    .frame(bar),
                Region::BottomBar => egui::Panel::bottom(salt).frame(bar),
                Region::Left => egui::Panel::left(salt)
                    .exact_size(setup_nav::width(&state.settings, window, &m))
                    .resizable(false)
                    .frame(page),
                Region::Right => egui::Panel::right(salt)
                    .default_size(m.list_width)
                    .resizable(true)
                    .frame(page),
                Region::Drawer if state.messages_open => egui::Panel::bottom(salt)
                    .default_size(m.drawer_height)
                    .resizable(true)
                    .frame(bar),
                Region::Drawer => egui::Panel::bottom(salt).resizable(false).frame(bar),
                Region::Center | Region::Window | Region::Overlay => unreachable!(),
            };
            let shown = panel.show(ui, |ui| match region {
                Region::TopBar => {
                    window_frame::bar(ui);
                    draw(ui, true, &ids, views, state)
                }
                Region::TabBar | Region::BottomBar => draw(ui, true, &ids, views, state),
                Region::Drawer => draw(ui, false, &ids, views, state),
                _ => {
                    egui::ScrollArea::vertical().show_in(ui, region_salt(region), |ui| {
                        draw(ui, false, &ids, views, state)
                    });
                }
            });
            if region == Region::TopBar {
                window_frame::set_bar(ui.ctx(), shown.response.rect);
            }
            if region == Region::Left {
                setup_nav::edge(ui, state, shown.response.rect, window);
            }
        }
        let ids = self.views_in(Region::Center, state);
        page::load_previews(ui.ctx(), &state.settings, &state.i18n);
        egui::CentralPanel::default().frame(page).show(ui, |ui| {
            if ids.iter().any(|id| views.get(*id).scrolls_itself(state)) {
                draw(ui, false, &ids, views, state);
            } else {
                page::scroll(ui, &ids, |ui| draw(ui, false, &ids, views, state));
            }
        });
        if page::store_resized(ui.ctx(), &mut state.settings) {
            state.save_settings();
        }
        for id in self.views_in(Region::Window, state) {
            let mut open = state.open_windows.contains(&id);
            if !open {
                continue;
            }
            let view = views.get_mut(id);
            egui::Window::new(view.title(state))
                .id(egui::Id::unique(("window", id)))
                .min_width(m.dialog_width + 120.0)
                .open(&mut open)
                .collapsible(false)
                .show(ui.ctx(), |ui| view.ui(ui, state));
            if !open {
                state.open_windows.remove(&id);
            }
        }
        for id in self.views_in(Region::Overlay, state) {
            views.show(id, ui, state);
        }
    }
}

/// The room a panel keeps for the line at its edge.
fn separator_width(ui: &egui::Ui) -> f32 {
    let widgets = &ui.style().visuals.widgets;
    widgets.noninteractive.bg_stroke.width.round()
}

fn region_salt(region: Region) -> String {
    format!("{region:?}-scroll")
}

fn draw(ui: &mut egui::Ui, row: bool, ids: &[ViewId], views: &mut Views, state: &mut AppState) {
    let each = |ui: &mut egui::Ui| {
        for id in ids {
            views.show(*id, ui, state);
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
            .flat_map(|(_, _, v)| v.iter().copied())
            .collect();
        for id in ViewId::ALL {
            assert_eq!(placed.iter().filter(|p| *p == id).count(), 1, "{id:?}");
        }
    }
}
