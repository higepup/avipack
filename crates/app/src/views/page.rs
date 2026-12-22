//! How a page is laid out (doc/ui/shell.md, pages with a preview): its content scrolls, and a page with a preview has
//! it on the right, fixed at the full height of the page, whatever the window's width.

use eframe::egui::{self, Rect, UiBuilder, Vec2, vec2};

use crate::theme::{self, Metrics};

/// The preview's share of the page's width, the share it can shrink to so the content fits, and the widest it gets.
const PREVIEW_SHARE: f32 = 0.4;
const PREVIEW_LEAST_SHARE: f32 = 0.3;
const PREVIEW_MAX: f32 = 1200.0;

/// The width of the preview on the right of a page `available` wide: its share, less when the content needs the
/// room, but never under its least share and width (on a page too small for both, half each).
pub fn preview_width(available: f32, m: &Metrics) -> f32 {
    let rest = available - m.content_width - m.section_gap;
    (available * PREVIEW_SHARE)
        .min(rest)
        .max(available * PREVIEW_LEAST_SHARE)
        .max(m.preview_min_width)
        .min(PREVIEW_MAX)
        .min((available - m.section_gap) / 2.0)
        .max(0.0)
}

/// A page's content in the space `ui` has left, scrolling down, and sideways where it is wider. `page` tells pages
/// apart: each keeps its own scroll position.
pub fn scroll(
    ui: &mut egui::Ui,
    page: impl std::hash::Hash + std::fmt::Debug,
    content: impl FnOnce(&mut egui::Ui),
) {
    let id = egui::Id::unique(("page-scroll", egui::Id::unique(page)));
    let view = ui.available_width();
    // What is wider than the page (a table) widens the whole content, so every box ends at the same edge: as wide
    // as the content was, until the page's own width changes.
    let known = ui
        .data(|d| d.get_temp::<(f32, f32)>(id))
        .filter(|(v, _)| (v - view).abs() < 0.5)
        .map_or(view, |(_, w)| w);
    if known > view + 0.5 {
        // cut off at the right: the bar that shows the rest is always there, not only under the pointer
        ui.spacing_mut().scroll.dormant_handle_opacity = 0.5;
    }
    let used = egui::ScrollArea::both()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // ids of its own: a field with the keyboard on one page is not some other widget on the next
            ui.push_id(id, |ui| {
                ui.set_width(known);
                content(ui);
            })
            .response
            .rect
            .width()
        })
        .inner;
    ui.data_mut(|d| d.insert_temp(id, (view, used.max(view))));
    if used > known + 0.5 {
        ui.ctx().request_repaint();
    }
}

/// A page with a preview: `content` on the left, which scrolls ([`scroll`]), then `preview` on the right with the
/// size it gets, as tall as the page; it stays where it is while the content scrolls.
pub fn with_preview<S>(
    ui: &mut egui::Ui,
    page: impl std::hash::Hash + std::fmt::Debug,
    state: &mut S,
    content: impl FnOnce(&mut S, &mut egui::Ui),
    preview: impl FnOnce(&mut S, &mut egui::Ui, Vec2),
) {
    let m = theme::metrics(ui.ctx());
    let area = ui.available_rect_before_wrap();
    let width = preview_width(area.width(), &m);
    let right = Rect::from_min_max(egui::pos2(area.right() - width, area.top()), area.max);
    let left = Rect::from_min_size(
        area.min,
        vec2(area.width() - width - m.section_gap, area.height()),
    );
    ui.scope_builder(UiBuilder::new().id_salt("content").max_rect(left), |ui| {
        scroll(ui, page, |ui| content(state, ui));
    });
    ui.scope_builder(UiBuilder::new().id_salt("preview").max_rect(right), |ui| {
        // a page too low for the preview cuts it off instead of growing
        ui.shrink_clip_rect(right.expand(1.0));
        preview(state, ui, right.size());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preview_gives_way_to_the_content_down_to_its_minimum() {
        let m = Metrics::default();
        // 40 % of a wide page
        assert_eq!(preview_width(2000.0, &m), 800.0);
        assert_eq!(preview_width(5000.0, &m), PREVIEW_MAX);
        // the content gets the room it needs first
        let w = m.content_width + m.section_gap + 500.0;
        assert_eq!(preview_width(w, &m), 500.0);
        // then the preview keeps its own, and a tiny page is shared
        assert_eq!(preview_width(700.0, &m), m.preview_min_width);
        assert_eq!(preview_width(212.0, &m), 100.0);
    }
}
