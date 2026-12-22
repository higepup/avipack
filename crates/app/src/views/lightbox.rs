//! The texture lightbox (task 074): a left-click on a texture thumbnail ([`crate::thumbnails::show_target`]) shows
//! the texture as large as the window allows over the dimmed app, with its file name, size in pixels and role, and
//! a switch for the channels shown (task 149). A texture a material uses is the file an engine gets (task 156), with its
//! engine and source files named, and a `[ Unity | Resonite ]` switch when they get different ones. Escape, a click outside or the close button closes it.

use avipack_core::config::Platform;
use avipack_i18n::Localizer;
use eframe::egui::{self, Label, RichText, TextStyle, TextWrapMode, WidgetText};

use super::View;
use crate::state::AppState;
use crate::thumbnails::{self, Channels};
use crate::widgets::{self, HintExt as _, SegItem};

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

/// The parts of the engine switch; none when both engines get the same file or only one gets any.
fn engine_items(i18n: &Localizer, open: &thumbnails::Lightbox) -> Vec<SegItem<Platform>> {
    if !open.texture.differs() {
        return Vec::new();
    }
    [Platform::Unity, Platform::Resonite]
        .into_iter()
        .map(|p| SegItem::new(p, i18n.tr(thumbnails::engine_key(p))))
        .collect()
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
        let image = open.image();
        let alpha = state.thumbnails.has_alpha(&image);
        // Picked while the file was still loading.
        if open.channels == Channels::A && alpha == Some(false) {
            open.channels = Channels::default();
        }
        let items = channel_items(i18n, alpha);
        let engines = engine_items(i18n, &open);
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("texture-lightbox-modal")).show(&ctx, |ui| {
            // As large as the window allows, leaving the dimmed app visible around it.
            let screen = ctx.content_rect().size();
            let mut max = egui::vec2(
                screen.x * 0.9 - 2.0 * m.page_padding,
                screen.y * 0.9 - 2.0 * m.page_padding - 2.0 * m.row_height,
            );
            let name = RichText::new(image.label()).strong();
            let mut details = Vec::new();
            let source = state.thumbnails.source_size(&image);
            details.extend(thumbnails::size_text(&state.thumbnails, &image, i18n));
            // The switch names the engine when there is one.
            if engines.is_empty() {
                details.extend(open.texture.engines(open.platform, i18n));
            }
            details.extend(open.role.clone());
            let sources = open.texture.made_from(open.platform, i18n);
            if sources.is_some() {
                max.y -= m.row_height + ui.spacing().item_spacing.y;
            }

            // The switches go under the title when all don't fit side by side, and under each other when they don't
            // either; a name still too long is cut.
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
            let channels =
                widgets::seg_width(ui, items.iter().map(|i| i.text.as_str())) + 2.0 * gap;
            let engine = if engines.is_empty() {
                0.0
            } else {
                widgets::seg_width(ui, engines.iter().map(|i| i.text.as_str())) + 2.0 * gap
            };
            let switch = channels + engine;
            let stacked = switch > max.x;
            let one_row = name_width + others + switch <= max.x;
            let mut row = name_width + others;
            if one_row {
                row += switch;
            } else {
                row = row.max(if stacked {
                    channels.max(engine)
                } else {
                    switch
                });
                let rows = if stacked { 2.0 } else { 1.0 };
                max.y -= rows * (m.row_height + ui.spacing().item_spacing.y);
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
                    if !engines.is_empty() {
                        widgets::seg(ui, &mut open.platform, &engines);
                    }
                    widgets::seg(ui, &mut open.channels, &items);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::close_button(ui, &i18n.tr("lightbox-close")).clicked() {
                        close = true;
                    }
                });
            });
            if !one_row {
                let mut switches = |ui: &mut egui::Ui| {
                    if !engines.is_empty() {
                        widgets::seg(ui, &mut open.platform, &engines);
                    }
                    widgets::seg(ui, &mut open.channels, &items);
                };
                if stacked {
                    switches(ui);
                } else {
                    ui.horizontal(switches);
                }
            }
            // Which files it was made from: one line, the full paths on hover.
            if let Some(paths) = sources {
                let names: Vec<&str> = paths
                    .lines()
                    .map(|l| l.rsplit(['/', '\\']).next().unwrap_or(l))
                    .collect();
                let text = format!("{} {}", names[0], names[1..].join(", "));
                ui.add(Label::new(RichText::new(text).color(p.muted)).truncate())
                    .on_hover_hint(paths);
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
