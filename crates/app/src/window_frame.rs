//! The app's own title bar (task 138, doc/ui/shell.md, title bar): the window has no title bar of the system; the top
//! bar takes its place. An empty spot of it moves the window, a double click there maximizes it, its right end has
//! minimize, maximize and close, and the window's edges resize it. On macOS the system's own buttons stay, over the
//! left end of the bar, and the system does the edges.

use crate::widgets::HintExt as _;
use avipack_i18n::Localizer;
use eframe::egui::{
    self, Align2, Area, Color32, CursorIcon, Id, Order, Rect, ResizeDirection, Response, Sense,
    Shape, Stroke, Ui, ViewportBuilder, ViewportCommand, pos2, vec2,
};

use crate::theme::Palette;

/// Whether the app draws minimize, maximize and close and resizes at the edges (else the system does).
const OWN_CONTROLS: bool = !cfg!(target_os = "macos");
/// The width of one window button.
const BUTTON_WIDTH: f32 = 40.0;
/// The room the macOS buttons take at the left of the bar.
const MAC_BUTTONS_WIDTH: f32 = 72.0;
/// How far from the window's edge, and from its corners along the edge, a press resizes it.
const EDGE: f32 = 5.0;
const CORNER: f32 = 12.0;

/// The window without the system's title bar. The title stays for the taskbar and window lists.
pub fn viewport(builder: ViewportBuilder) -> ViewportBuilder {
    if OWN_CONTROLS {
        builder.with_decorations(false)
    } else {
        builder
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false)
    }
}

/// The space to leave free at the left and the right end of the bar for the window buttons.
pub fn bar_insets(ctx: &egui::Context) -> [f32; 2] {
    if OWN_CONTROLS {
        [0.0, 3.0 * BUTTON_WIDTH]
    } else if ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
        [0.0, 0.0]
    } else {
        [MAC_BUTTONS_WIDTH, 0.0]
    }
}

fn bar_id() -> Id {
    Id::unique("window-bar")
}

/// Notes where the bar was drawn, for [`bar`] and [`controls`] on the next frame.
pub fn set_bar(ctx: &egui::Context, rect: Rect) {
    ctx.data_mut(|d| d.insert_temp(bar_id(), rect));
}

fn held_id() -> Id {
    Id::unique("window-bar-held")
}

/// Notes the parts of the bar with controls: a press there never moves or maximizes the window, also where a control
/// takes clicks only or is greyed out (egui would hand its drags to the bar behind it).
pub fn set_held(ctx: &egui::Context, rects: Vec<Rect>) {
    ctx.data_mut(|d| d.insert_temp(held_id(), rects));
}

fn bar_rect(ctx: &egui::Context) -> Option<Rect> {
    ctx.data(|d| d.get_temp(bar_id()))
}

fn maximized(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

/// Makes the empty spots of the bar move the window (a double click maximizes or restores it). Call it before the
/// bar's content, which stays on top.
pub fn bar(ui: &mut Ui) {
    // dragging over the texts moves the window instead of marking them
    ui.style_mut().interaction.selectable_labels = false;
    if let Some(rect) = bar_rect(ui.ctx()) {
        // not `Sense::click_and_drag`: the bar takes no keyboard focus
        let r = ui.interact(rect, bar_id(), Sense::CLICK | Sense::DRAG);
        let held: Vec<Rect> = ui.ctx().data(|d| d.get_temp(held_id())).unwrap_or_default();
        let at = ui.input(|i| i.pointer.press_origin().or(i.pointer.interact_pos()));
        if !at.is_some_and(|at| held.iter().any(|h| h.contains(at))) {
            drag(ui.ctx(), &r);
        }
    }
}

fn drag(ctx: &egui::Context, r: &Response) {
    if r.double_clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized(ctx)));
    } else if r.drag_started_by(egui::PointerButton::Primary) {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

/// The window buttons and the edges that resize, over everything: they also work while a dialog is open.
pub fn controls(ctx: &egui::Context, i18n: &Localizer, p: &Palette) {
    let Some(rect) = bar_rect(ctx) else {
        return;
    };
    if ctx.memory(|m| m.top_modal_layer().is_some()) {
        // the dialog covers the bar: the window can still be moved
        let free = rect.with_max_x(rect.right() - bar_insets(ctx)[1]);
        area("window-bar-over-dialog", free).show(ctx, |ui| {
            let r = ui.allocate_response(free.size(), Sense::CLICK | Sense::DRAG);
            drag(ctx, &r);
        });
    }
    if !OWN_CONTROLS {
        return;
    }
    let maximized = maximized(ctx);
    let buttons = Rect::from_min_max(
        pos2(rect.right() - 3.0 * BUTTON_WIDTH, rect.top()),
        rect.max,
    );
    area("window-buttons", buttons).show(ctx, |ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        ui.horizontal(|ui| {
            let height = rect.height();
            if button(ui, height, Glyph::Minimize, &i18n.tr("window-minimize"), p) {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
            let (glyph, name) = if maximized {
                (Glyph::Restore, "window-restore")
            } else {
                (Glyph::Maximize, "window-maximize")
            };
            if button(ui, height, glyph, &i18n.tr(name), p) {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
            }
            // the same request as the system's own close button makes
            if button(ui, height, Glyph::Close, &i18n.tr("window-close"), p) {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        });
    });
    let fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
    if !maximized && !fullscreen {
        edges(ctx, p);
    }
}

fn area(name: &str, rect: Rect) -> Area {
    Area::new(Id::unique(name))
        .order(Order::Tooltip)
        .pivot(Align2::LEFT_TOP)
        .fixed_pos(rect.min)
        .constrain(false)
        .movable(false)
}

#[derive(Clone, Copy, PartialEq)]
enum Glyph {
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// One window button, drawn as lines (no font has all of them). Returns whether it was clicked.
fn button(ui: &mut Ui, height: f32, glyph: Glyph, name: &str, p: &Palette) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(BUTTON_WIDTH, height), Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let hot = r.hovered() || r.has_focus();
    let (fill, color) = match (hot, glyph) {
        (false, _) => (Color32::TRANSPARENT, p.muted),
        (true, Glyph::Close) => (p.error, p.bg),
        (true, _) => (p.accent, p.on_accent),
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, fill);
    let stroke = Stroke::new(1.0, color);
    let mark = Rect::from_center_size(rect.center().round(), vec2(10.0, 10.0));
    let square = |r: Rect| Shape::rect_stroke(r, 0.0, stroke, egui::StrokeKind::Inside);
    match glyph {
        Glyph::Minimize => {
            painter.line_segment([mark.left_center(), mark.right_center()], stroke);
        }
        Glyph::Maximize => {
            painter.add(square(mark));
        }
        Glyph::Restore => {
            painter.add(square(
                mark.with_min_y(mark.top() + 3.0)
                    .with_max_x(mark.right() - 3.0),
            ));
            painter.line_segment([mark.left_top() + vec2(3.0, 0.5), mark.right_top()], stroke);
            painter.line_segment(
                [
                    mark.right_top() - vec2(0.5, 0.0),
                    mark.right_bottom() - vec2(0.5, 3.0),
                ],
                stroke,
            );
        }
        Glyph::Close => {
            painter.line_segment([mark.left_top(), mark.right_bottom()], stroke);
            painter.line_segment([mark.right_top(), mark.left_bottom()], stroke);
        }
    }
    r.on_hover_hint(name).clicked()
}

/// The edges and corners of the window: a press there starts the system's resizing. A line around the window sets it
/// off from what is behind it.
fn edges(ctx: &egui::Context, p: &Palette) {
    let w = ctx.content_rect();
    ctx.layer_painter(egui::LayerId::new(
        Order::Tooltip,
        Id::unique("window-line"),
    ))
    .rect_stroke(w, 0.0, Stroke::new(1.0, p.line), egui::StrokeKind::Inside);
    for (name, rect, direction, cursor) in edge_rects(w) {
        let area = area(&format!("window-edge-{name}"), rect);
        // an area that was clicked (the window buttons) or just appeared goes on top: the edges stay above it
        ctx.move_to_top(area.layer());
        area.show(ctx, |ui| {
            let r = ui
                .allocate_response(rect.size(), Sense::DRAG)
                .on_hover_and_drag_cursor(cursor);
            // only inside the strip: egui also gives it presses a few pixels beside it
            if r.is_pointer_button_down_on()
                && ui.input(|i| {
                    i.pointer.primary_pressed()
                        && i.pointer.interact_pos().is_some_and(|at| rect.contains(at))
                })
            {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
            }
        });
    }
}

/// The thin strips along the window's edges that resize it. A corner is two strips, not a square, so it takes no more
/// than [`EDGE`] from a button or scroll bar next to it.
fn edge_rects(w: Rect) -> [(&'static str, Rect, ResizeDirection, CursorIcon); 12] {
    use CursorIcon as C;
    use ResizeDirection as D;
    let (l, t, r, b) = (w.left(), w.top(), w.right(), w.bottom());
    let (e, k) = (EDGE, CORNER);
    [
        ("n", [l + k, t, r - k, t + e], D::North, C::ResizeNorth),
        ("s", [l + k, b - e, r - k, b], D::South, C::ResizeSouth),
        ("w", [l, t + k, l + e, b - k], D::West, C::ResizeWest),
        ("e", [r - e, t + k, r, b - k], D::East, C::ResizeEast),
        ("nw", [l, t, l + k, t + e], D::NorthWest, C::ResizeNorthWest),
        (
            "nw2",
            [l, t + e, l + e, t + k],
            D::NorthWest,
            C::ResizeNorthWest,
        ),
        ("ne", [r - k, t, r, t + e], D::NorthEast, C::ResizeNorthEast),
        (
            "ne2",
            [r - e, t + e, r, t + k],
            D::NorthEast,
            C::ResizeNorthEast,
        ),
        ("sw", [l, b - e, l + k, b], D::SouthWest, C::ResizeSouthWest),
        (
            "sw2",
            [l, b - k, l + e, b - e],
            D::SouthWest,
            C::ResizeSouthWest,
        ),
        ("se", [r - k, b - e, r, b], D::SouthEast, C::ResizeSouthEast),
        (
            "se2",
            [r - e, b - k, r, b - e],
            D::SouthEast,
            C::ResizeSouthEast,
        ),
    ]
    .map(|(name, [x0, y0, x1, y1], direction, cursor)| {
        let rect = Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
        (name, rect, direction, cursor)
    })
}
