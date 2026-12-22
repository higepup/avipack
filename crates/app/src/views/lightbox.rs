//! The texture lightbox (task 074): a left-click on a texture thumbnail ([`crate::thumbnails::show_target`]) shows
//! the texture as large as the window allows over the dimmed app, with its file name, size in pixels and role, and
//! a switch for the channels shown (task 149). Escape, a click outside or the close button closes it.

use avipack_i18n::Localizer;
use eframe::egui::{self, Label, RichText, TextStyle, TextWrapMode, WidgetText};

use super::View;
use crate::state::AppState;
use crate::thumbnails::{self, Channels};
use crate::widgets::{self, SegItem};

#[derive(Default)]
pub struct Lightbox;

/// The parts of the channel switch; alpha can't be picked when the file is known to have none.
fn channel_items(i18n: &Localizer, alpha: Option<bool>) -> Vec<SegItem<Channels>> {
    let item = |c| {
        let key = match c {
            Channels::Rgba => "lightbox-channels-rgba",
            Channels::Rgb => "lightbox-channels-rgb",
            Channels::R => "lightbox-channels-r",
            Channels::G => "lightbox-channels-g",
            Channels::B => "lightbox-channels-b",
            Channels::A => "lightbox-channels-a",
        };
        let mut item = SegItem::new(c, i18n.tr(key));
        if c == Channels::A && alpha == Some(false) {
            item.disabled = Some(i18n.tr("lightbox-no-alpha-hint"));
        }
        item
    };
    Channels::ALL.into_iter().map(item).collect()
}

impl View for Lightbox {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let ctx = ui.ctx().clone();
        let Some(mut open) = thumbnails::lightbox(&ctx) else {
            state.thumbnails.close_view();
            return;
        };
        let p = crate::theme::palette(ui);
        let m = crate::theme::metrics(&ctx);
        let i18n = &state.i18n;
        let alpha = state.thumbnails.has_alpha(&open.path);
        // Picked while the file was still loading.
        if open.channels == Channels::A && alpha == Some(false) {
            open.channels = Channels::default();
        }
        let items = channel_items(i18n, alpha);
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("texture-lightbox-modal")).show(&ctx, |ui| {
            // As large as the window allows, leaving the dimmed app visible around it.
            let screen = ctx.content_rect().size();
            let mut max = egui::vec2(
                screen.x * 0.9 - 2.0 * m.page_padding,
                screen.y * 0.9 - 2.0 * m.page_padding - 2.0 * m.row_height,
            );
            let name = RichText::new(thumbnails::file_label(&open.path)).strong();
            let mut details = Vec::new();
            let source = state.thumbnails.source_size(&open.path);
            if let Some([width, height]) = source {
                let mut args = avipack_i18n::FluentArgs::new();
                args.set("width", width);
                args.set("height", height);
                details.push(i18n.tr_args("thumbnail-size", &args));
            }
            details.extend(open.role.clone());

            // The switch goes under the title when both don't fit side by side; a name still too long is cut.
            let gap = ui.spacing().item_spacing.x;
            let width = |text: WidgetText| {
                let wrap = Some(TextWrapMode::Extend);
                text.into_galley(ui, wrap, f32::INFINITY, TextStyle::Body)
                    .size()
                    .x
                    + gap
            };
            let name_width = width(name.clone().into());
            let others = details.iter().map(|d| width(d.into())).sum::<f32>() + m.row_height;
            let switch = widgets::seg_width(ui, items.iter().map(|i| i.text.as_str())) + 2.0 * gap;
            let one_row = name_width + others + switch <= max.x;
            let mut row = name_width + others;
            if one_row {
                row += switch;
            } else {
                row = row.max(switch);
                max.y -= m.row_height + ui.spacing().item_spacing.y;
            }
            // As wide as the picture and the rows over it: the modal remembers its width, and the close button at its
            // right edge would keep it as wide as it ever was (while loading, in a larger window).
            let picture = source.map_or(max.x, |[w, h]| {
                let (w, h) = (w.max(1) as f32, h.max(1) as f32);
                w * (max.x / w).min(max.y / h)
            });
            ui.set_max_width(picture.max(row).min(max.x));
            ui.horizontal(|ui| {
                if name_width + others <= max.x {
                    ui.label(name);
                } else {
                    let size = egui::vec2((max.x - others - gap).max(0.0), m.row_height);
                    ui.add_sized(size, Label::new(name).truncate());
                }
                for text in details {
                    ui.label(RichText::new(text).color(p.muted));
                }
                if one_row {
                    widgets::seg(ui, &mut open.channels, &items);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::close_button(ui, &i18n.tr("lightbox-close")).clicked() {
                        close = true;
                    }
                });
            });
            if !one_row {
                widgets::seg(ui, &mut open.channels, &items);
            }
            widgets::half_gap(ui);
            ui.vertical_centered(|ui| {
                thumbnails::lightbox_preview(ui, &state.thumbnails, &open, max, &p, i18n);
            });
        });
        if close || modal.should_close() {
            thumbnails::close_lightbox(&ctx);
        } else {
            thumbnails::open_lightbox(&ctx, open);
        }
    }
}
