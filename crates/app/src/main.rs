//! The Avipack desktop app: the eframe window.
//!
//! UI structure (see doc/architecture.md, UI):
//! - [`theme`]: every colour, spacing and size, applied to egui's style in one place
//! - [`layout`]: which view sits in which screen region, in what order
//! - [`views`]: self-contained pieces of UI, each drawing itself from [`state::AppState`]
//! - [`state`]: what the views share (translations, theme, later the project)

mod layout;
mod state;
mod theme;
mod views;

use avipack_core::identity;
use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(identity::window_title())
            .with_inner_size([960.0, 640.0])
            .with_min_inner_size([480.0, 320.0]),
        ..Default::default()
    };
    eframe::run_native(
        identity::IDENTIFIER,
        options,
        Box::new(|cc| Ok(Box::new(AvipackApp::new(&cc.egui_ctx)))),
    )
}

struct AvipackApp {
    state: state::AppState,
    layout: layout::Layout,
    views: views::Views,
}

impl AvipackApp {
    fn new(ctx: &egui::Context) -> Self {
        let state = state::AppState::new();
        state.theme.apply(ctx);
        Self {
            state,
            layout: layout::Layout::default(),
            views: views::Views::default(),
        }
    }
}

impl eframe::App for AvipackApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.state.take_theme_changed() {
            self.state.theme.apply(ui.ctx());
        }
        self.layout.show(ui, &mut self.views, &mut self.state);
    }
}
