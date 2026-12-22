//! The colliders' handles in the Bones preview (task 119, doc/ui/bones_preview.md, collider gizmos): drawn by the app on the
//! view's painter as the new slot's handles are ([`super::slot_preview`]), all in [`COLLIDER_COLOR`].
//!
//! Each editable collider shown has a centre handle. One of them is the active collider (the picked collider; in a
//! chain's view the one last touched, else the first): it also has a move arrow along each of its bone's own axes
//! (X mirrored, as the targets read an offset: [`Frame`]), a radius handle on its outline (a sphere or capsule) and,
//! for a capsule, a height handle at its end along the bone's Y. Pressing another collider's centre handle makes it
//! the active one. A drag changes the collider's offset, radius or height (never below twice the radius).

use avipack_core::config::ColliderShape;
use avipack_core::model::wireframe::View;
use avipack_core::model::wireframe::rig::Frame;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};

use super::slot_preview::direction;
use crate::views::wire_view::Overlay;

/// Every collider-related visual of the Bones preview (asked for 2026-12-19: #00c7ff).
pub const COLLIDER_COLOR: Color32 = Color32::from_rgb(0x00, 0xc7, 0xff);
/// The move arrows' length, in pixels.
const ARROW: f32 = 60.0;
/// How near the pointer must be to a handle to take it, in pixels.
const HIT: f32 = 9.0;
/// The radius handle sits at least this far from the centre, in pixels (a tiny sphere's handle stays grabbable).
const RADIUS_MIN_PX: f32 = 16.0;
/// The smallest radius a drag leaves, in metres.
const MIN_RADIUS: f32 = 0.002;

/// A handle of a collider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Handle {
    /// Picks the collider for its other handles.
    Centre,
    /// Moves it along its bone's axis (X 0, Y 1, Z 2).
    Move(usize),
    Radius,
    /// A capsule's height.
    Height,
}

/// The handles' names for screen readers and the tests.
#[derive(Debug, Clone, Default)]
pub struct Labels {
    pub centre: String,
    pub moves: [String; 3],
    pub radius: String,
    pub height: String,
}

/// One collider the handles edit.
#[derive(Debug, Clone)]
pub struct Target {
    /// Its index in the config's colliders.
    pub index: usize,
    /// Its bone's frame where the bone is drawn now.
    pub frame: Frame,
    pub shape: ColliderShape,
    pub offset: [f32; 3],
    pub labels: Labels,
}

/// A handle as placed on the screen.
struct Placed {
    /// Index into the targets.
    target: usize,
    handle: Handle,
    at: Pos2,
    centre: Pos2,
    /// The point it moves and the direction it moves it in, in the preview's space (a drag slides the point along it:
    /// `Projector::slide`).
    from: [f32; 3],
    along: [f32; 3],
}

/// The handles over the view: they read and change the targets.
pub struct Gizmo<'a> {
    pub targets: &'a mut [Target],
    /// The active collider's config index.
    pub active: &'a mut Option<usize>,
    /// The handle being dragged: the collider's config index and the handle.
    pub drag: &'a mut Option<(usize, Handle)>,
    /// Where each handle was drawn last (config index, handle, place), for the tests.
    pub handles: &'a mut Vec<(usize, Handle, Pos2)>,
}

impl Gizmo<'_> {
    /// The target with the other handles: the active one when it is shown, else the first.
    fn active_target(&self) -> Option<usize> {
        self.targets
            .iter()
            .position(|t| Some(t.index) == *self.active)
            .or((!self.targets.is_empty()).then_some(0))
    }

    fn placed(&self, view: &View, rect: Rect) -> Vec<Placed> {
        let size = [rect.width(), rect.height()];
        let pr = view.projector(size);
        let screen = |p: [f32; 3]| {
            let q = pr.project(p);
            pos2(rect.min.x + q.x, rect.min.y + q.y)
        };
        let active = self.active_target();
        let mut out = Vec::new();
        for (k, t) in self.targets.iter().enumerate() {
            let origin = t.frame.local(t.offset);
            if !pr.in_front(origin) {
                continue;
            }
            let centre = screen(origin);
            let scale = pr.scale_at(pr.to_view(origin)[2]).max(1e-6);
            let on = |d: [f32; 3], by: f32| [0, 1, 2].map(|i| origin[i] + d[i] * by);
            if Some(k) == active {
                for i in 0..3 {
                    let mut e = [0.0; 3];
                    e[i] = 1.0;
                    let along = direction(&t.frame, e);
                    let metre = Vec2::from(pr.tangent(origin, along));
                    // an axis seen end-on has no arrow to grab
                    if metre.length() / scale > 0.25 {
                        out.push(Placed {
                            target: k,
                            handle: Handle::Move(i),
                            at: centre + metre.normalized() * ARROW,
                            centre,
                            from: origin,
                            along,
                        });
                    }
                }
                // the radius on the outline, up and to the right (clear of most arrows)
                let radius = match t.shape {
                    ColliderShape::Sphere { radius } => Some(radius),
                    ColliderShape::Capsule { radius, .. } => Some(radius),
                    ColliderShape::Plane => None,
                };
                if let Some(r) = radius {
                    let diag = vec2(1.0, -1.0).normalized();
                    out.push(Placed {
                        target: k,
                        handle: Handle::Radius,
                        at: centre + diag * (r * scale).max(RADIUS_MIN_PX),
                        centre,
                        from: origin,
                        along: pr.across(diag.x, -diag.y),
                    });
                }
                if let ColliderShape::Capsule { height, .. } = t.shape {
                    let along = direction(&t.frame, [0.0, 1.0, 0.0]);
                    let metre = Vec2::from(pr.tangent(origin, along));
                    let end = on(along, height / 2.0);
                    if metre.length() / scale > 0.25 && pr.in_front(end) {
                        out.push(Placed {
                            target: k,
                            handle: Handle::Height,
                            at: screen(end),
                            centre,
                            from: end,
                            along,
                        });
                    }
                }
            }
            out.push(Placed {
                target: k,
                handle: Handle::Centre,
                at: centre,
                centre,
                from: origin,
                along: [0.0; 3],
            });
        }
        out
    }

    /// The handle under `p`, if any (the nearest).
    fn hit(placed: &[Placed], p: Pos2) -> Option<&Placed> {
        placed
            .iter()
            .map(|h| {
                let d = match h.handle {
                    Handle::Move(_) => to_segment(p, h.centre, h.at),
                    _ => (h.at - p).length(),
                };
                (d, h)
            })
            .filter(|(d, _)| *d <= HIT)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, h)| h)
    }

    fn label(&self, h: &Placed) -> &str {
        let l = &self.targets[h.target].labels;
        match h.handle {
            Handle::Centre => &l.centre,
            Handle::Move(i) => &l.moves[i],
            Handle::Radius => &l.radius,
            Handle::Height => &l.height,
        }
    }
}

/// The distance from `p` to the segment `a`-`b`.
fn to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let d = b - a;
    let len2 = d.length_sq();
    let t = if len2 < 1e-9 {
        0.0
    } else {
        ((p - a).dot(d) / len2).clamp(0.0, 1.0)
    };
    (a + d * t - p).length()
}

/// Changes `t` by a drag of `handle` by `along` metres.
pub fn apply(t: &mut Target, handle: Handle, along: f32) {
    match (handle, &mut t.shape) {
        (Handle::Move(i), _) => t.offset[i] += along,
        (Handle::Radius, ColliderShape::Sphere { radius }) => {
            *radius = (*radius + along).max(MIN_RADIUS);
        }
        (Handle::Radius, ColliderShape::Capsule { radius, height }) => {
            *radius = (*radius + along).max(MIN_RADIUS);
            *height = height.max(2.0 * *radius);
        }
        // the end moves by the drag, the other end stays mirrored: the height changes twice as much
        (Handle::Height, ColliderShape::Capsule { radius, height }) => {
            *height = (*height + 2.0 * along).max(2.0 * *radius);
        }
        _ => {}
    }
}

impl Overlay for Gizmo<'_> {
    fn input(&mut self, ui: &egui::Ui, r: &egui::Response, view: &View, rect: Rect) -> bool {
        let placed = self.placed(view, rect);
        // each handle named for screen readers (and found by the tests); it only listens for hover, the view
        // keeps the pointer
        for h in &placed {
            let id =
                ui.scope_id()
                    .with(("collider-handle", self.targets[h.target].index, h.handle));
            let label = self.label(h).to_owned();
            ui.interact(
                Rect::from_center_size(h.at, vec2(10.0, 10.0)),
                id,
                egui::Sense::hover(),
            )
            .widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, &label));
        }
        let shift = ui.input(|i| i.modifiers.shift);
        if r.drag_started_by(egui::PointerButton::Primary)
            && !shift
            && let Some(p) = r.interact_pointer_pos()
        {
            // where the press was, before egui's drag threshold
            let press = ui.input(|i| i.pointer.press_origin()).unwrap_or(p);
            *self.drag =
                Self::hit(&placed, press).map(|h| (self.targets[h.target].index, h.handle));
            if let Some((i, _)) = *self.drag {
                *self.active = Some(i);
            }
        }
        if r.clicked()
            && let Some(h) = r.interact_pointer_pos().and_then(|p| Self::hit(&placed, p))
        {
            *self.active = Some(self.targets[h.target].index);
        }
        let Some((index, handle)) = *self.drag else {
            return false;
        };
        if !r.dragged() {
            *self.drag = None;
            return false;
        }
        let found = placed
            .iter()
            .find(|h| self.targets[h.target].index == index && h.handle == handle);
        if let Some(h) = found {
            let pr = view.projector([rect.width(), rect.height()]);
            let along = pr.slide(h.from, h.along, r.drag_delta().into());
            apply(&mut self.targets[h.target], handle, along);
        }
        ui.ctx().request_repaint();
        true
    }

    fn paint(&mut self, painter: &egui::Painter, view: &View, rect: Rect) {
        let placed = self.placed(view, rect);
        let active = self.active_target();
        let dragged = *self.drag;
        let c = COLLIDER_COLOR;
        let font = egui::FontId::proportional(11.0);
        self.handles.clear();
        for h in &placed {
            let index = self.targets[h.target].index;
            let held = dragged == Some((index, h.handle));
            let grow = if held { 2.0 } else { 0.0 };
            match h.handle {
                Handle::Centre if Some(h.target) == active => {
                    painter.rect_filled(
                        Rect::from_center_size(h.at, Vec2::splat(7.0 + grow)),
                        0.0,
                        c,
                    );
                }
                Handle::Centre => {
                    painter.circle_stroke(h.at, 4.0 + grow, Stroke::new(1.5, c));
                }
                Handle::Move(i) => {
                    painter.line_segment([h.centre, h.at], Stroke::new(2.0 + grow / 2.0, c));
                    painter.rect_filled(
                        Rect::from_center_size(h.at, Vec2::splat(8.0 + grow)),
                        0.0,
                        c,
                    );
                    // the axis's letter beyond the tip (the arrows share one colour)
                    let out = (h.at - h.centre).normalized() * 12.0;
                    painter.text(
                        h.at + out,
                        egui::Align2::CENTER_CENTER,
                        ["X", "Y", "Z"][i],
                        font.clone(),
                        c,
                    );
                }
                Handle::Radius => {
                    painter.line_segment([h.centre, h.at], Stroke::new(1.0, c.gamma_multiply(0.6)));
                    painter.circle_filled(h.at, 5.0 + grow, c);
                }
                Handle::Height => {
                    painter.circle_stroke(h.at, 5.0 + grow, Stroke::new(2.0, c));
                }
            }
            self.handles.push((index, h.handle, h.at));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(shape: ColliderShape) -> Target {
        Target {
            index: 0,
            frame: Frame {
                origin: [0.0; 3],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 0.0, 1.0],
                z: [0.0, -1.0, 0.0],
            },
            shape,
            offset: [0.0; 3],
            labels: Labels::default(),
        }
    }

    #[test]
    fn a_drag_moves_resizes_and_keeps_a_capsule_whole() {
        let mut t = target(ColliderShape::Capsule {
            radius: 0.05,
            height: 0.2,
        });
        apply(&mut t, Handle::Move(1), 0.1);
        assert!((t.offset[1] - 0.1).abs() < 1e-6, "{:?}", t.offset);
        // the height never below twice the radius
        apply(&mut t, Handle::Height, -0.5);
        assert_eq!(
            t.shape,
            ColliderShape::Capsule {
                radius: 0.05,
                height: 0.1
            }
        );
        // a bigger radius makes the capsule longer with it
        apply(&mut t, Handle::Radius, 0.1);
        let ColliderShape::Capsule { radius, height } = t.shape else {
            unreachable!()
        };
        assert!((radius - 0.15).abs() < 1e-6 && (height - 0.3).abs() < 1e-6);
        // a radius never below the smallest
        let mut s = target(ColliderShape::Sphere { radius: 0.05 });
        apply(&mut s, Handle::Radius, -1.0);
        assert_eq!(s.shape, ColliderShape::Sphere { radius: MIN_RADIUS });
    }
}
