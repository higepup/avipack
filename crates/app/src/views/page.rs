//! How a page is laid out (doc/ui/shell.md, pages with a preview): its content scrolls, and a page with a preview has
//! it on the right, fixed at the full height of the page, whatever the window's width. The line between the two is
//! dragged to resize the preview, for each page on its own (task 151).

use std::collections::BTreeMap;
use std::sync::Arc;

use avipack_i18n::Localizer;
use eframe::egui::{self, Rect, UiBuilder, Vec2, vec2};

use crate::settings::Settings;
use crate::theme::{self, Metrics};
use crate::widgets::{self, HintExt, ScrollAreaExt as _};

/// The share of the page's width a preview has until its page is resized, and the widest it is then.
const PREVIEW_SHARE: f32 = 0.21;
const PREVIEW_MAX: f32 = 720.0;
/// The narrowest a preview can be dragged to, and the least its page's content keeps beside it.
const DRAG_MIN: f32 = 200.0;
const CONTENT_MIN: f32 = 320.0;
/// How wide the line between content and preview is to grab, in the middle of the gap; how far an arrow key moves it.
const GRAB_WIDTH: f32 = 8.0;
const KEY_STEP: f32 = 16.0;

/// The width of the preview on the right of a page `available` wide: `share` of it (the page was resized) or the
/// usual one, within the limits; on a page too small for both, half each.
pub fn preview_width(available: f32, share: Option<f32>, m: &Metrics) -> f32 {
    let half = ((available - m.section_gap) / 2.0).max(0.0);
    let width = match share {
        Some(s) => available * s,
        None => (available * PREVIEW_SHARE).clamp(m.preview_min_width, PREVIEW_MAX),
    };
    let least = DRAG_MIN.min(half);
    let most = (available - m.section_gap - CONTENT_MIN).max(half.min(m.preview_min_width));
    width.clamp(least, most.max(least))
}

/// What [`with_preview`] needs of the app, handed over through egui's memory: the pages only get their own state.
#[derive(Clone)]
struct Previews {
    shares: BTreeMap<String, f32>,
    label: String,
    hint: String,
}

/// A preview resized and let go: its page and its new share (`None`: the usual size).
#[derive(Clone, Default)]
struct Resized(String, Option<f32>);

/// The line while it is held: the preview's share now, and where the pointer took it, from its middle.
#[derive(Clone, Copy)]
struct Held {
    share: f32,
    grab: f32,
}

fn previews_id() -> egui::Id {
    egui::Id::unique("page-previews")
}

/// Before the pages are drawn: the previews' saved sizes.
pub fn load_previews(ctx: &egui::Context, settings: &Settings, i18n: &Localizer) {
    let previews = Previews {
        shares: settings.preview_shares.clone(),
        label: i18n.tr("preview-resize"),
        hint: i18n.tr("preview-resize-hint"),
    };
    ctx.data_mut(|d| d.insert_temp(previews_id(), Arc::new(previews)));
}

/// After the pages are drawn: puts a preview's new size in `settings`; whether there was one (to save).
pub fn store_resized(ctx: &egui::Context, settings: &mut Settings) -> bool {
    let Some(Resized(page, share)) = ctx.data_mut(|d| d.remove_temp(previews_id())) else {
        return false;
    };
    match share {
        Some(s) => settings.preview_shares.insert(page, s),
        None => settings.preview_shares.remove(&page),
    };
    true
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
    let mut area = egui::ScrollArea::both().auto_shrink([false, false]);
    if let Some(offset) = ui.data_mut(|d| d.remove_temp::<f32>(id)) {
        area = area.vertical_scroll_offset(offset);
    }
    let out = area.show_both_in(ui, id, |ui| {
        // ids of its own: a field with the keyboard on one page is not some other widget on the next
        ui.push_id(id, |ui| {
            ui.set_width(known);
            content(ui);
        })
        .response
        .rect
        .width()
    });
    let shift = widgets::take_rows_shift(ui.ctx());
    if shift != 0.0 {
        // in this frame still: the pass with the rows moved is not shown
        let offset = (out.state.unclamped_offset().y + shift).max(0.0);
        ui.data_mut(|d| d.insert_temp(id, offset));
        ui.ctx()
            .request_discard("the rows above the view have another height");
        ui.ctx().request_repaint();
    }
    let used = out.inner;
    ui.data_mut(|d| d.insert_temp(id, (view, used.max(view))));
    if used > known + 0.5 {
        ui.ctx().request_repaint();
    }
}

/// The width page `page` last had for its content, and the width the content took.
#[cfg(test)]
pub fn widths(ctx: &egui::Context, page: &str) -> Option<(f32, f32)> {
    let id = egui::Id::unique(("page-scroll", egui::Id::unique(page)));
    ctx.data(|d| d.get_temp(id))
}

/// A page with a preview: `content` on the left, which scrolls ([`scroll`]), then `preview` on the right with the
/// size it gets, as tall as the page; it stays where it is while the content scrolls. `page` also names the page in
/// the settings, for the size the user gave its preview.
pub fn with_preview<S>(
    ui: &mut egui::Ui,
    page: &str,
    state: &mut S,
    content: impl FnOnce(&mut S, &mut egui::Ui),
    preview: impl FnOnce(&mut S, &mut egui::Ui, Vec2),
) {
    let m = theme::metrics(ui.ctx());
    let area = ui.available_rect_before_wrap();
    let previews = ui.data(|d| d.get_temp::<Arc<Previews>>(previews_id()));
    let line = egui::Id::unique(("preview-resize", page));
    let share = ui
        .data(|d| d.get_temp::<Held>(line))
        .map(|h| h.share)
        .or_else(|| previews.as_ref()?.shares.get(page).copied());
    let width = preview_width(area.width(), share, &m);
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
    if let Some(previews) = previews {
        let gap = Rect::from_min_max(left.right_top(), right.left_bottom());
        resize_line(ui, line, page, &previews, area, gap);
    }
}

/// The line in the `gap` between a page's content and its preview: dragged, or moved with Left / Right while it has
/// the focus, it resizes the preview; a double-click puts the usual size back. The new size goes to
/// [`store_resized`] once the line is let go.
fn resize_line(
    ui: &mut egui::Ui,
    id: egui::Id,
    page: &str,
    previews: &Previews,
    area: Rect,
    gap: Rect,
) {
    let middle = gap.center().x;
    let grab = Rect::from_center_size(gap.center(), vec2(GRAB_WIDTH, gap.height()));
    let r = ui.interact(grab, id, egui::Sense::click_and_drag());
    r.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::accesskit::Role::Splitter,
            ui.is_enabled(),
            &previews.label,
        )
    });
    let r = r
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
        .on_hover_hint(&previews.hint);
    let before = ui.data(|d| d.get_temp::<Held>(id));
    let mut held = before;
    // the share that puts the line's middle at `x`, within the limits
    let share_at = |x: f32| {
        let m = theme::metrics(ui.ctx());
        let wanted = (area.right() - x - gap.width() / 2.0) / area.width();
        preview_width(area.width(), Some(wanted), &m) / area.width()
    };
    if r.dragged()
        && let Some(at) = r.interact_pointer_pos()
    {
        let grab = held.map_or_else(
            || ui.input(|i| i.pointer.press_origin()).unwrap_or(at).x - middle,
            |h| h.grab,
        );
        let share = share_at(at.x - grab);
        held = Some(Held { share, grab });
    }
    let mut key_down = false;
    if r.has_focus() {
        // Left and Right are the line's own, they don't hand the focus on
        let filter = egui::EventFilter {
            horizontal_arrows: true,
            ..Default::default()
        };
        ui.memory_mut(|mem| mem.set_focus_lock_filter(id, filter));
        let (left, right) = (egui::Key::ArrowLeft, egui::Key::ArrowRight);
        let steps = ui.input(|i| {
            key_down = i.key_down(left) || i.key_down(right);
            i.num_presses(right) as f32 - i.num_presses(left) as f32
        });
        if steps != 0.0 {
            let share = share_at(middle + steps * KEY_STEP);
            held = Some(Held { share, grab: 0.0 });
        }
    }
    let resized = if r.double_clicked() {
        Some(None)
    } else if r.dragged() || key_down {
        None
    } else {
        held.map(|h| Some(h.share))
    };
    ui.data_mut(|d| match (&resized, held) {
        (Some(share), _) => {
            d.remove::<Held>(id);
            d.insert_temp(previews_id(), Resized(page.to_owned(), *share));
        }
        (None, Some(h)) => {
            d.insert_temp(id, h);
        }
        (None, None) => {}
    });
    if resized.is_some() || held.map(|h| h.share) != before.map(|h| h.share) {
        ui.ctx().request_repaint();
    }
    if r.hovered() || r.dragged() || r.has_focus() {
        ui.painter().vline(
            middle,
            gap.y_range(),
            egui::Stroke::new(2.0, theme::palette(ui).accent),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preview_keeps_within_its_limits() {
        let m = Metrics::default();
        let usual = |w| preview_width(w, None, &m);
        assert_eq!(usual(2000.0), 2000.0 * PREVIEW_SHARE);
        assert_eq!(usual(5000.0), PREVIEW_MAX);
        assert_eq!(usual(850.0), m.preview_min_width);
        // resized: the share follows the window, the content and the preview both keep their least
        let resized = |w, s| preview_width(w, Some(s), &m);
        assert_eq!(resized(1000.0, 0.5), 500.0);
        assert_eq!(resized(3000.0, 0.5), 1500.0);
        assert_eq!(resized(1000.0, 0.01), DRAG_MIN);
        assert_eq!(resized(1000.0, 0.99), 1000.0 - m.section_gap - CONTENT_MIN);
        // a tiny page is shared
        for share in [None, Some(0.01), Some(0.99)] {
            assert_eq!(preview_width(212.0, share, &m), 100.0);
            assert_eq!(preview_width(0.0, share, &m), 0.0);
        }
    }
}
