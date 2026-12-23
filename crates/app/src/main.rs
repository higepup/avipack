//! The Avipack desktop app: the eframe window.
//!
//! UI structure (see doc/architecture.md, UI):
//! - [`theme`]: every colour, spacing and size, applied to egui's style in one place
//! - [`layout`]: which view sits in which screen region, in what order
//! - [`views`]: self-contained pieces of UI, each drawing itself from [`state::AppState`]
//! - [`widgets`]: the controls of the TUI look (buttons, checkboxes, dropdowns, sliders, section boxes)
//! - [`window_frame`]: the window's own title bar buttons, moving and resizing it
//! - [`icon`]: the window's icon
//! - [`state`]: what the views share (translations, theme, storage, settings, the open project, the running job)
//! - [`texture_outputs`]: the files the texture repacking writes, looked up for the views
//! - [`thumbnails`]: texture previews decoded off the UI thread and cached as egui textures
//!
//! Not UI, kept here until they move to `avipack-core`: [`inputs`] (input roles), [`settings`] (settings.json),
//! [`jobs`] (progress / cancel for long steps), [`derive`] (the seam where the derive step plugs in), [`update`]
//! (the seam where the updater plugs in).
//!
//! Release builds on Windows are GUI programs: no console window opens with the app. Debug builds keep the console
//! for logs. Child processes are started with `CREATE_NO_WINDOW` (`avipack_core::tools::process`), so none pops up.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod derive;
mod fuzzy;
mod generate;
mod icon;
mod inputs;
mod jobs;
mod layout;
mod settings;
mod state;
mod texture_outputs;
mod theme;
mod thumbnails;
mod update;
mod views;
mod widgets;
mod window_frame;

use avipack_core::identity;
use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: icon::viewport(window_frame::viewport(
            egui::ViewportBuilder::default()
                .with_title(identity::window_title())
                .with_inner_size([1100.0, 720.0])
                .with_maximized(true)
                .with_min_inner_size([480.0, 320.0]),
        )),
        ..Default::default()
    };
    eframe::run_native(
        identity::IDENTIFIER,
        options,
        Box::new(|cc| {
            icon::set_from_exe(cc);
            Ok(Box::new(AvipackApp::new()))
        }),
    )
}

struct AvipackApp {
    state: state::AppState,
    layout: layout::Layout,
    views: views::Views,
}

impl AvipackApp {
    fn new() -> Self {
        Self::with_state(state::AppState::new())
    }

    fn with_state(mut state: state::AppState) -> Self {
        state.mark_theme_changed();
        Self {
            state,
            layout: layout::Layout::default(),
            views: views::Views::default(),
        }
    }

    /// One frame of the whole window.
    fn frame(&mut self, ui: &mut egui::Ui) {
        if self.state.take_theme_changed() {
            self.state.theme.apply(ui.ctx());
            // This frame's root `Ui` was made with the old style: give it the new one right away.
            ui.set_style(ui.ctx().global_style());
        }
        widgets::install_autoscroll(ui.ctx());
        self.state.poll_job();
        self.state.poll_updates(ui.ctx());
        self.views.link.update(ui.ctx(), &self.state);
        handle_dropped_files(ui, &mut self.state);
        let saved = self.state.settings.preview_lens;
        let lens = views::wire_view::with_lens(&ui.ctx().clone(), saved, || {
            self.layout.show(ui, &mut self.views, &mut self.state);
        });
        if lens != saved {
            self.state.settings.preview_lens = lens;
            self.state.save_settings();
        }
        let palette = self.state.theme.palette(ui);
        window_frame::controls(ui.ctx(), &self.state.i18n, palette);
    }
}

impl eframe::App for AvipackApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frame(ui);
    }
}

#[cfg(test)]
mod ui_tests;

/// Files dropped anywhere on the window are added as inputs by what they are; while files hover the window is
/// shaded with a hint.
fn handle_dropped_files(ui: &egui::Ui, state: &mut state::AppState) {
    let ctx = ui.ctx();
    let (hovering, dropped) = ctx.input(|i| {
        (
            !i.raw.hovered_files.is_empty(),
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect::<Vec<_>>(),
        )
    });
    if !dropped.is_empty() {
        state.add_inputs(None, dropped);
    }
    if hovering {
        let rect = ctx.content_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("drop_overlay"),
        ));
        let palette = state.theme.palette(ui);
        painter.rect_filled(rect, 0.0, palette.drop_overlay);
        let hint = if state.project.is_some() {
            jobs::Message::new("drop-files-here")
        } else {
            jobs::Message::new("drop-files-new-project")
        };
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            state.text(&hint),
            egui::TextStyle::Heading.resolve(ui.style()),
            ui.visuals().strong_text_color(),
        );
    }
}
