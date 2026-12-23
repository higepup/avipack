//! Scrolling with the middle mouse button, as browsers do on Windows (task 164, doc/ui/shell.md): a middle click over
//! something that scrolls, or holding the button, scrolls it towards the pointer.
//!
//! [`Autoscroll`] is an egui plugin: it takes the mouse out of the input before any widget sees it, so nothing under
//! the pointer is pressed, dragged or hovered while it runs. Every scroll area is shown with [`ScrollAreaExt`]
//! instead of `ScrollArea::show` (clippy.toml refuses that one): it tells the plugin where the area is, and moves the
//! area when it is the one being scrolled. egui gives a wheel to whatever is under the pointer and has no way to
//! scroll one area by its id from outside.

use std::fmt::Debug;
use std::hash::Hash;

use eframe::egui::{
    Context, CursorIcon, Event, Id, IdSalt, Key, LayerId, Order, Plugin, PointerButton, Popup,
    Pos2, RawInput, Rect, ScrollArea, Shape, Stroke, Ui, Vec2, Vec2b,
    scroll_area::ScrollAreaOutput, style::ScrollAnimation, vec2,
};

use crate::theme;

/// How far from the anchor, in points, the pointer does nothing yet: per direction, and as "has moved" for a held
/// button.
pub const DEAD_ZONE: f32 = 10.0;
/// The marker's size.
const RADIUS: f32 = 14.0;

/// Points per second along one direction, for the pointer `distance` from the anchor: slow near it for reading,
/// thousands far from it.
fn speed(distance: f32) -> f32 {
    let d = (distance.abs() - DEAD_ZONE).max(0.0);
    (4.0 * d + 0.02 * d * d).copysign(distance)
}

/// What a middle click does at a place of the window.
#[derive(Clone, Copy)]
enum Use {
    /// Scrolls this area, in the directions it has more to show.
    Scroll(Id, Vec2b),
    /// The widget there uses the button itself.
    Own,
    /// A text field: Linux pastes the selected text there.
    Text,
}

struct Place {
    layer: LayerId,
    rect: Rect,
    what: Use,
}

struct Active {
    area: Id,
    directions: Vec2b,
    anchor: Pos2,
    /// The button that started it is still down.
    held: bool,
    /// The pointer left the dead zone while it was held: letting go ends it.
    moved: bool,
}

/// See the module.
#[derive(Default)]
pub struct Autoscroll {
    /// This pass's places (between passes: the last one's), inner ones before those around them.
    places: Vec<Place>,
    active: Option<Active>,
    /// Where the pointer really is: egui is told it left the window while this runs.
    pointer: Option<Pos2>,
    /// It ended without the mouse: egui has to hear where the pointer is.
    give_back: bool,
    /// Buttons and Escape whose press was taken: their release (and repeats) are too.
    taken: Vec<PointerButton>,
    escape_taken: bool,
}

/// Makes it work in this window; once per frame is fine.
pub fn install(ctx: &Context) {
    ctx.plugin_or_default::<Autoscroll>();
}

/// The widget at `rect` has its own use for the middle button: no scrolling starts there.
pub fn own_middle_button(ui: &Ui, rect: Rect) {
    add_place(ui, rect, Use::Own);
}

/// A text field at `rect`, where a middle click pastes on Linux.
pub(super) fn text_field_at(ui: &Ui, rect: Rect) {
    add_place(ui, rect, Use::Text);
}

fn add_place(ui: &Ui, rect: Rect, what: Use) {
    let place = Place {
        layer: ui.layer_id(),
        rect: rect.intersect(ui.clip_rect()),
        what,
    };
    if ui.is_enabled() && place.rect.is_positive() {
        ui.ctx()
            .with_plugin(|a: &mut Autoscroll| a.places.push(place));
    }
}

/// Shows a scroll area that the middle mouse button scrolls too, with `salt` as its `id_salt`. The method decides in
/// which directions it scrolls, whatever the area was made with: egui doesn't tell.
pub trait ScrollAreaExt: Sized {
    /// `ScrollArea::show`, scrolling down only.
    fn show_in<R>(
        self,
        ui: &mut Ui,
        salt: impl Hash + Debug,
        content: impl FnOnce(&mut Ui) -> R,
    ) -> ScrollAreaOutput<R> {
        self.show_viewport_in(ui, salt, |ui, _| content(ui))
    }

    /// `ScrollArea::show_viewport`, scrolling down only.
    fn show_viewport_in<R>(
        self,
        ui: &mut Ui,
        salt: impl Hash + Debug,
        content: impl FnOnce(&mut Ui, Rect) -> R,
    ) -> ScrollAreaOutput<R> {
        self.show_directions(ui, salt, Vec2b::new(false, true), content)
    }

    /// `ScrollArea::show`, scrolling down and sideways.
    fn show_both_in<R>(
        self,
        ui: &mut Ui,
        salt: impl Hash + Debug,
        content: impl FnOnce(&mut Ui) -> R,
    ) -> ScrollAreaOutput<R> {
        self.show_directions(ui, salt, Vec2b::TRUE, |ui, _| content(ui))
    }

    /// What the others do.
    fn show_directions<R>(
        self,
        ui: &mut Ui,
        salt: impl Hash + Debug,
        directions: Vec2b,
        content: impl FnOnce(&mut Ui, Rect) -> R,
    ) -> ScrollAreaOutput<R>;
}

impl ScrollAreaExt for ScrollArea {
    #[allow(clippy::disallowed_methods)] // the one place that may
    fn show_directions<R>(
        self,
        ui: &mut Ui,
        salt: impl Hash + Debug,
        directions: Vec2b,
        content: impl FnOnce(&mut Ui, Rect) -> R,
    ) -> ScrollAreaOutput<R> {
        let id = ui.make_persistent_id(IdSalt::new(&salt));
        // Once per frame: a pass drawn again (`page::scroll` asks for one) already has it.
        let by = (ui.ctx().current_pass_index() == 0)
            .then(|| {
                let seconds = ui.input(|i| i.stable_dt).min(0.1);
                ui.ctx()
                    .with_plugin(|a: &mut Autoscroll| a.velocity(id) * seconds)
            })
            .flatten()
            .unwrap_or_default();
        let mut area = self.id_salt(salt).scroll(directions);
        if by != Vec2::ZERO {
            // at once, like the wheel, instead of gliding there
            area = area.animated(false);
        }
        let out = area.show_viewport(ui, |ui, viewport| {
            let inner = content(ui, viewport);
            if by != Vec2::ZERO {
                // After the content: an area inside would take it.
                ui.scroll_with_delta_animation(-by, ScrollAnimation::none());
            }
            inner
        });
        debug_assert_eq!(out.id, id);
        let hidden = out.content_size - out.inner_rect.size();
        let directions = Vec2b::new(
            directions.x && hidden.x > 0.5,
            directions.y && hidden.y > 0.5,
        );
        if directions.any() {
            add_place(ui, out.inner_rect, Use::Scroll(id, directions));
        }
        out
    }
}

impl Autoscroll {
    /// How fast the area `id` scrolls now, in points per second.
    fn velocity(&self, id: Id) -> Vec2 {
        match (&self.active, self.pointer) {
            (Some(a), Some(pointer)) if a.area == id => {
                let d = pointer - a.anchor;
                a.directions.to_vec2() * vec2(speed(d.x), speed(d.y))
            }
            _ => Vec2::ZERO,
        }
    }

    /// The area a middle click at `pos` scrolls; `pastes`: the click comes with text to paste (Linux).
    fn area_at(&self, ctx: &Context, pos: Pos2, pastes: bool) -> Option<(Id, Vec2b)> {
        let layer = ctx.layer_id_at(pos)?;
        if layer.order < Order::Foreground && Popup::is_any_open(ctx) {
            // a click beside an open menu closes it
            return None;
        }
        self.places
            .iter()
            .filter(|p| p.layer == layer && p.rect.contains(pos))
            .find_map(|p| match p.what {
                Use::Scroll(id, directions) => Some(Some((id, directions))),
                Use::Own => Some(None),
                Use::Text => pastes.then_some(None),
            })
            .flatten()
    }

    /// Ends it and tells egui, in `events`, where the pointer is.
    fn end(&mut self, events: &mut Vec<Event>) {
        if self.active.take().is_some() {
            events.extend(self.pointer.map(Event::PointerMoved));
        }
    }
}

impl Plugin for Autoscroll {
    fn debug_name(&self) -> &'static str {
        "autoscroll"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        let mut out = Vec::with_capacity(input.events.len());
        if std::mem::take(&mut self.give_back) {
            out.extend(self.pointer.map(Event::PointerMoved));
        }
        let mut down = ctx.input(|i| i.pointer.any_down());
        let mut events = std::mem::take(&mut input.events).into_iter().peekable();
        while let Some(event) = events.next() {
            match event {
                Event::PointerMoved(pos) => {
                    self.pointer = Some(pos);
                    if let Some(a) = &mut self.active {
                        a.moved |= a.held && a.anchor.distance(pos) > DEAD_ZONE;
                        continue;
                    }
                }
                Event::PointerGone => {
                    // It goes on at the speed it had.
                    if self.active.is_some() {
                        continue;
                    }
                    self.pointer = None;
                }
                Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    ..
                } => {
                    self.pointer = Some(pos);
                    // a press whose release never came
                    self.taken.retain(|b| *b != button);
                    let pastes = matches!(events.peek(), Some(Event::MiddleClickPaste { .. }));
                    if self.active.is_some() {
                        self.end(&mut out);
                    } else if button == PointerButton::Middle
                        && !down
                        && input.focused
                        && let Some((area, directions)) = self.area_at(ctx, pos, pastes)
                    {
                        self.active = Some(Active {
                            area,
                            directions,
                            anchor: pos,
                            held: true,
                            moved: false,
                        });
                        // no hover, and no hints, on what passes under the pointer
                        out.push(Event::PointerGone);
                    } else {
                        down = true;
                        out.push(event);
                        continue;
                    }
                    self.taken.push(button);
                    if pastes {
                        events.next();
                    }
                    continue;
                }
                Event::PointerButton {
                    pos,
                    button,
                    pressed: false,
                    ..
                } if self.taken.contains(&button) => {
                    self.taken.retain(|b| *b != button);
                    self.pointer = Some(pos);
                    if let Some(a) = &mut self.active
                        && button == PointerButton::Middle
                    {
                        a.held = false;
                        if a.moved || a.anchor.distance(pos) > DEAD_ZONE {
                            self.end(&mut out);
                        }
                    }
                    continue;
                }
                Event::Key {
                    key: Key::Escape,
                    pressed,
                    ..
                } => {
                    if self.active.is_some() && pressed {
                        self.escape_taken = true;
                        self.end(&mut out);
                    }
                    if self.escape_taken {
                        self.escape_taken = pressed;
                        continue;
                    }
                }
                Event::MouseWheel { .. } => self.end(&mut out),
                _ => {}
            }
            out.push(event);
        }
        if !input.focused {
            self.end(&mut out);
        }
        input.events = out;
    }

    fn on_begin_pass(&mut self, _ui: &mut Ui) {
        self.places.clear();
    }

    fn on_end_pass(&mut self, ui: &mut Ui) {
        let Some(active) = &mut self.active else {
            return;
        };
        let ctx = ui.ctx().clone();
        let area = self.places.iter().find_map(|p| match p.what {
            Use::Scroll(id, directions) if id == active.area => Some(directions),
            _ => None,
        });
        let Some(directions) = area else {
            // the area is gone, or shows everything now
            self.active = None;
            self.give_back = true;
            ctx.request_repaint();
            return;
        };
        active.directions = directions;
        let (area, anchor) = (active.area, active.anchor);
        paint_marker(ui, anchor, directions);
        ctx.set_cursor_icon(match (directions.x, directions.y) {
            (true, true) => CursorIcon::AllScroll,
            (true, false) => CursorIcon::ResizeHorizontal,
            _ => CursorIcon::ResizeVertical,
        });
        if self.velocity(area) != Vec2::ZERO {
            ctx.request_repaint();
        }
    }
}

/// The anchor: a disc with a dot and an arrow in each direction the area scrolls, over everything.
fn paint_marker(ui: &Ui, at: Pos2, directions: Vec2b) {
    let p = theme::palette(ui);
    let painter = ui.ctx().layer_painter(LayerId::new(
        Order::Tooltip,
        Id::unique("autoscroll-marker"),
    ));
    painter.circle(at, RADIUS, p.bg, Stroke::new(1.0, p.muted));
    painter.circle_filled(at, 2.0, p.text);
    for (shown, along) in [(directions.x, Vec2::RIGHT), (directions.y, Vec2::DOWN)] {
        if !shown {
            continue;
        }
        for to in [along, -along] {
            let side = to.rot90() * 4.0;
            let base = at + to * 6.0;
            painter.add(Shape::convex_polygon(
                vec![base + to * 5.0, base + side, base - side],
                p.text,
                Stroke::NONE,
            ));
        }
    }
}

/// Where the marker is, while it is shown.
#[cfg(test)]
pub fn anchor(ctx: &Context) -> Option<Pos2> {
    ctx.with_plugin(|a: &mut Autoscroll| a.active.as_ref().map(|a| a.anchor))
        .flatten()
}

/// The areas with more to show than fits, inner ones first: where they are and how far they are scrolled.
#[cfg(test)]
pub fn areas(ctx: &Context) -> Vec<(Rect, Vec2)> {
    use eframe::egui::scroll_area::State;
    let places = ctx.with_plugin(|a: &mut Autoscroll| {
        let ids = a.places.iter().filter_map(|p| match p.what {
            Use::Scroll(id, _) => Some((p.rect, id)),
            _ => None,
        });
        ids.collect::<Vec<_>>()
    });
    let offset = |id| State::load(ctx, id).map_or(Vec2::ZERO, |s| s.unclamped_offset());
    let places = places.unwrap_or_default().into_iter();
    places.map(|(rect, id)| (rect, offset(id))).collect()
}
