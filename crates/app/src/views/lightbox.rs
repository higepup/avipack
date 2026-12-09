//! The texture lightbox (task 074): a left-click on a texture thumbnail ([`crate::thumbnails::show_target`]) shows
//! the texture as large as the window allows over the dimmed app, with its file name, size in pixels and role.
//! Escape, a click outside or the close button closes it.

use eframe::egui::{self, RichText};

use super::View;
use crate::state::AppState;
use crate::thumbnails;

#[derive(Default)]
pub struct Lightbox;

impl View for Lightbox {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let ctx = ui.ctx().clone();
        let Some(open) = thumbnails::lightbox(&ctx) else {
            return;
        };
        let p = crate::theme::palette(ui);
        let m = crate::theme::metrics(&ctx);
        let i18n = &state.i18n;
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("texture-lightbox-modal")).show(&ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(thumbnails::file_label(&open.path)).strong());
                if let Some([width, height]) = state.thumbnails.source_size(&open.path) {
                    let mut args = avipack_i18n::FluentArgs::new();
                    args.set("width", width);
                    args.set("height", height);
                    ui.label(RichText::new(i18n.tr_args("thumbnail-size", &args)).color(p.muted));
                }
                if let Some(role) = &open.role {
                    ui.label(RichText::new(role).color(p.muted));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::widgets::close_button(ui, &i18n.tr("lightbox-close")).clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(m.section_gap / 2.0);
            // As large as the window allows, leaving the dimmed app visible around it.
            let screen = ctx.content_rect().size();
            let max = egui::vec2(
                screen.x * 0.9 - 2.0 * m.page_padding,
                screen.y * 0.9 - 2.0 * m.page_padding - 2.0 * m.row_height,
            );
            thumbnails::preview(ui, &state.thumbnails, &open.path, max, &p, i18n);
        });
        if close || modal.should_close() {
            thumbnails::close_lightbox(&ctx);
        }
    }
}
