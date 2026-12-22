//! The placement of a new slot (task 094, doc/ui/resonite_pages.md, a new slot placed in a preview): a window with the whole
//! avatar ([`wire_view`], as the other previews), the new slot drawn at its position and rotation, and handles to
//! move it along its parent's axes or turn it about its rotation's axes. The numbers stay editable under the view.
//!
//! A new slot's position and rotation are in its parent's space as Resonite reads them (metres, Euler degrees
//! X Y Z applied Z, then X, then Y; `resonite::custom::euler`). The preview is in Blender's axes, so the parent's
//! frame maps them: a bone's own axes with X mirrored ([`Frame`], the PhysBones preview's rule), the root's axes
//! (Resonite's X the avatar's right, Y up, Z forward) for the root and the slots on it. A proxy is drawn at its bone with the
//! root's axes, which is where the avatar setup puts the head, hips and chest proxies; the hand proxies are turned
//! to the hand, so a slot under one shows its position, not its turn, rightly.
//!
//! The handles are drawn by the app on the view's painter (doc/architecture.md, the gizmo): an arrow per axis to
//! move, and three rings to turn, each ring about the axis its Euler angle turns about (Y about the parent's Y, X
//! about Y-turned X, Z about the slot's own Z), so a drag on a ring changes that one angle.

use std::f32::consts::{PI, TAU};
use std::hash::{Hash, Hasher};

use avipack_core::config::SlotRef;
use avipack_core::model::wireframe::rig::Frame;
use avipack_core::model::wireframe::{Bounds, View};
use avipack_core::resonite::custom::euler;
use avipack_core::resonite::standard::Found;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2, vec2};

use super::Ctx;
use super::material_preview::{surface, whole_bounds};
use super::resonite::Made;
use crate::views::wire_view::{self, BaseColors, Layer, Look, Overlay, Scene, WireView};
use crate::widgets::{self, SegItem, Slider};

/// The arrows' length and the rings' radius, in pixels.
const ARROW: f32 = 70.0;
const RING: f32 = 58.0;
/// How near the pointer must be to a handle to take it, in pixels.
const HIT: f32 = 9.0;
/// Points of a ring.
const RING_POINTS: usize = 96;
/// The view's size in the window.
const VIEW_SIZE: Vec2 = vec2(520.0, 440.0);

/// What the window places: a standard variable's new slot (`Booper`, `MenuToggles`) or a custom space's.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Target {
    Standard(String),
    Custom { space: usize, variable: usize },
}

/// What the window edits: the new slot's name (shown), where it goes (the slot picker's slot, path and colour, task
/// 127; `label` names the picker), its position and rotation.
pub struct Edit<'a> {
    pub name: String,
    pub label: String,
    pub slot: &'a mut SlotRef,
    pub suffix: &'a mut String,
    pub color: &'a mut Option<String>,
    pub position: &'a mut [f32; 3],
    pub rotation: &'a mut [f32; 3],
}

/// Where the new slot goes, edited under the view.
struct Where<'a> {
    label: &'a str,
    slot: &'a mut SlotRef,
    suffix: &'a mut String,
    color: &'a mut Option<String>,
}

/// Whether the handles move or turn the slot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Move,
    Rotate,
}

/// A handle: an axis to move along, or an Euler angle's ring; by axis index (X 0, Y 1, Z 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    Move(usize),
    Rotate(usize),
}

/// The open window: its subject and the preview's state.
pub struct Placing {
    pub target: Target,
    view: WireView,
    mode: Mode,
    look: Look,
    /// The handle being dragged and, for a ring, the angle the pointer was last at.
    drag: Option<(Handle, f32)>,
    /// Where each handle was drawn last (its tip, or its ring's point nearest the view's right), for the tests.
    pub handles: Vec<(Handle, Pos2)>,
    /// The base colour textures, made when the window opens and again when the data changes.
    bases: Option<(u64, BaseColors)>,
}

impl Placing {
    pub fn new(target: Target) -> Self {
        Placing {
            target,
            view: WireView::default(),
            mode: Mode::Move,
            look: Look::Wireframe,
            drag: None,
            handles: Vec::new(),
            bases: None,
        }
    }

    /// The window; returns false when it was closed.
    pub fn window(&mut self, ui: &egui::Ui, c: &Ctx, edit: Edit<'_>, made: &Made) -> bool {
        let mut open = true;
        let mut close = false;
        let title = title(ui, c, &edit);
        egui::Window::new(title)
            .id(egui::Id::unique(("slot-place", &self.target)))
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_pos(ui.ctx().content_rect().center() - VIEW_SIZE / 2.0)
            .show(ui.ctx(), |ui| {
                close = self.body(ui, c, edit, made);
            });
        open && !close
    }

    fn body(&mut self, ui: &mut egui::Ui, c: &Ctx, edit: Edit<'_>, made: &Made) -> bool {
        let Edit {
            name,
            label: picker,
            slot,
            suffix,
            color,
            position,
            rotation,
        } = edit;
        let place = Where {
            label: &picker,
            slot,
            suffix,
            color,
        };
        let (p, m) = (&c.palette, &c.metrics);
        ui.set_max_width(VIEW_SIZE.x);
        ui.horizontal_wrapped(|ui| {
            let modes = [
                SegItem::new(Mode::Move, c.tr("slot-place-move")),
                SegItem::new(Mode::Rotate, c.tr("slot-place-rotate")),
            ];
            widgets::seg(ui, &mut self.mode, &modes);
            wire_view::look_switch(ui, c.i18n, &mut self.look);
            wire_view::lens_switch(ui, c.i18n);
            widgets::tip(ui, c.tr("slot-place-hint"));
        });
        // the picked slot's frame: the slots a path makes along the way sit at its origin, unturned
        let frame = parent_frame(place.slot, c, &made.found);
        let Some(model) = c.wireframe.as_deref() else {
            self.handles.clear();
            self.view.placeholder(
                ui,
                p,
                m,
                VIEW_SIZE,
                &c.tr("config-preview-missing"),
                Some(&mut |ui| super::material_preview::read_again(ui, c)),
            );
            return numbers(ui, c, place, position, rotation, made);
        };
        // the model, and the slot kept in the frame
        let at = frame.local(*position);
        let point = Bounds { min: at, max: at };
        let framed = whole_bounds(model).map_or(point, |b| wire_view::union(b, point));
        let textured = self.look == Look::Texture;
        if textured && self.bases.as_ref().is_none_or(|(r, _)| *r != c.revision) {
            let bases = c
                .derived
                .map(|d| wire_view::base_colors(d, Some(c.setup), None))
                .unwrap_or_default();
            self.bases = Some((c.revision, bases));
        }
        let empty = BaseColors::new();
        let bases = self.bases.as_ref().map_or(&empty, |(_, b)| b);
        let layers: Vec<Layer<'_>> = if self.look.filled() {
            Vec::new()
        } else {
            model
                .materials
                .iter()
                .map(|w| Layer {
                    wire: w,
                    color: p.muted.gamma_multiply(0.6),
                    offset: [0.0; 3],
                })
                .collect()
        };
        let surfaces: Vec<_> = if self.look.filled() {
            model
                .materials
                .iter()
                .filter(|w| !w.surface.is_empty())
                .map(|w| surface(ui, c, w, bases, textured, p.text.gamma_multiply(0.7)))
                .collect()
        } else {
            Vec::new()
        };
        let content = {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (c.revision, c.off_key(), self.look as u8).hash(&mut h);
            h.finish()
        };
        let subject = format!("\u{0}place {:?}", self.target);
        let label = c.tr_args("slot-place-label", &[("name", name.clone())]);
        let hint = c.tr("slot-place-hint");
        let scene = Scene {
            subject: &subject,
            content,
            frame: framed,
            // the model: moving the slot (out of the model) does not move the pivot under the handle
            focus: whole_bounds(model),
            layers: &layers,
            surfaces: &surfaces,
            label: &label,
            hint: &hint,
        };
        let nums = {
            let [x, y, z] = position.map(|v| format!("{:.1}", v * 100.0));
            let [rx, ry, rz] = rotation.map(|v| format!("{v:.0}"));
            c.tr_args(
                "slot-place-value",
                &[
                    ("x", x),
                    ("y", y),
                    ("z", z),
                    ("rx", rx),
                    ("ry", ry),
                    ("rz", rz),
                ],
            )
        };
        let mut gizmo = Gizmo {
            frame,
            position,
            rotation,
            mode: self.mode,
            drag: &mut self.drag,
            handles: &mut self.handles,
            colors: [p.error, p.success, p.info],
            accent: p.accent,
            muted: p.muted,
        };
        self.view.show_with(
            ui,
            p,
            m,
            VIEW_SIZE,
            &scene,
            |v| format!("{}; {nums}", wire_view::describe(|k, a| c.tr_args(k, a), v)),
            Some(&mut gizmo),
        );
        numbers(ui, c, place, position, rotation, made)
    }
}

/// The window's title, the new slot's name in its colour (task 144).
fn title(ui: &egui::Ui, c: &Ctx, edit: &Edit<'_>) -> egui::text::LayoutJob {
    let text = c.tr_args("slot-place-title", &[("name", edit.name.clone())]);
    let rgb = edit
        .color
        .as_deref()
        .and_then(avipack_core::colors::slot_rgb);
    let at = text.rfind(&edit.name).unwrap_or(text.len());
    let (before, rest) = text.split_at(at);
    let (name, after) = rest.split_at(edit.name.len().min(rest.len()));
    let plain = widgets::name_format(ui, None);
    let mut job = egui::text::LayoutJob::default();
    job.append(before, 0.0, plain.clone());
    job.append(name, 0.0, widgets::name_format(ui, rgb));
    job.append(after, 0.0, plain);
    job
}

/// The numbers under the view: where the slot goes (the slot picker), the position in centimetres and the
/// rotation in degrees, and Done. Returns whether Done was clicked.
fn numbers(
    ui: &mut egui::Ui,
    c: &Ctx,
    place: Where<'_>,
    position: &mut [f32; 3],
    rotation: &mut [f32; 3],
    made: &Made,
) -> bool {
    super::custom_spaces::pick_slot_of(
        ui,
        c,
        &made.slots,
        "place-where",
        widgets::SlotPickKind::NewSlot,
        place.label,
        place.slot,
        place.suffix,
        place.color,
    );
    position_fields(ui, c, position, rotation);
    widgets::button(ui, c.tr("slot-place-done")).clicked()
}

/// Three position sliders (centimetres, the config in metres) and three rotation sliders (degrees).
pub(super) fn position_fields(
    ui: &mut egui::Ui,
    c: &Ctx,
    position: &mut [f32; 3],
    rotation: &mut [f32; 3],
) {
    ui.horizontal(|ui| {
        for (i, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
            let mut cm = position[i] * 100.0;
            let r = ui.push_id(("position", i), |ui| {
                Slider::new(&mut cm, -50.0..=50.0)
                    .clamp(-1000.0..=1000.0)
                    .label(c.tr_args("custom-position", &[("axis", axis.to_owned())]))
                    .decimals(1)
                    .width(110.0)
                    .show(ui)
            });
            if r.inner.changed() {
                position[i] = cm / 100.0;
            }
        }
    });
    ui.horizontal(|ui| {
        for (i, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
            ui.push_id(("rotation", i), |ui| {
                Slider::new(&mut rotation[i], -180.0..=180.0)
                    .clamp(-360.0..=360.0)
                    .label(c.tr_args("custom-rotation", &[("axis", axis.to_owned())]))
                    .decimals(0)
                    .width(110.0)
                    .show(ui)
            });
        }
    });
}

/// The root's frame in the preview's space: Resonite's X (the avatar's right), Y (up) and Z (forward) as Blender
/// has them, through [`Frame::local`]'s mirrored X.
pub const ROOT: Frame = Frame {
    origin: [0.0; 3],
    x: [1.0, 0.0, 0.0],
    y: [0.0, 0.0, 1.0],
    z: [0.0, -1.0, 0.0],
};

/// The frame of the slot `r` names, in the preview's space.
pub fn parent_frame(r: &SlotRef, c: &Ctx, found: &Found) -> Frame {
    let armature = c.model().and_then(|m| m.armature.as_ref());
    let bone = |name: &str| armature.and_then(|a| a.bones.iter().find(|b| b.name == name));
    match r {
        SlotRef::Bone { bone: b } => bone(b).map_or(ROOT, |b| Frame::of(b).0),
        SlotRef::Proxy { node } => found
            .body_nodes
            .iter()
            .find(|(n, _)| n == node)
            .and_then(|(_, b)| bone(b))
            .map_or(ROOT, |b| Frame {
                origin: b.head,
                ..ROOT
            }),
        _ => ROOT,
    }
}

/// A direction given in the frame's local axes (X mirrored), in the preview's space.
pub fn direction(f: &Frame, v: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|i| -v[0] * f.x[i] + v[1] * f.y[i] + v[2] * f.z[i])
}

/// `v` turned by the quaternion `q` (`[x, y, z, w]`).
pub fn rotate(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let u = [q[0], q[1], q[2]];
    let t = cross(u, v).map(|x| 2.0 * x);
    let ut = cross(u, t);
    [0, 1, 2].map(|i| v[i] + q[3] * t[i] + ut[i])
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The axis (in the parent's space) the Euler angle `i` of `rotation` turns about: Y the parent's Y, X the
/// Y-turned X, Z the slot's own Z (the angles apply Z, then X, then Y).
pub fn gimbal_axis(rotation: [f32; 3], i: usize) -> [f32; 3] {
    match i {
        0 => rotate(euler([0.0, rotation[1], 0.0]), [1.0, 0.0, 0.0]),
        1 => [0.0, 1.0, 0.0],
        _ => rotate(euler([rotation[0], rotation[1], 0.0]), [0.0, 0.0, 1.0]),
    }
}

/// Two unit vectors that span the plane square to the unit vector `a`, `b = a × u`: a turn by a positive angle
/// about `a` takes `u` towards `b`.
fn plane(a: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let helper = if a[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let u = normalized(cross(helper, a));
    (u, cross(a, u))
}

fn normalized(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l < 1e-9 { v } else { v.map(|x| x / l) }
}

/// The angle `a - b` brought into -π..π.
fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// An angle in degrees brought into -180..180.
fn wrap_degrees(a: f32) -> f32 {
    (a + 180.0).rem_euclid(360.0) - 180.0
}

/// The distance from `p` to the segment `a`-`b`, and where along it (0 at `a`, 1 at `b`).
fn to_segment(p: Pos2, a: Pos2, b: Pos2) -> (f32, f32) {
    let d = b - a;
    let len2 = d.length_sq();
    let t = if len2 < 1e-9 {
        0.0
    } else {
        ((p - a).dot(d) / len2).clamp(0.0, 1.0)
    };
    ((a + d * t - p).length(), t)
}

/// The handles drawn over the view (an [`Overlay`]): they read and change the slot's numbers.
struct Gizmo<'a> {
    frame: Frame,
    position: &'a mut [f32; 3],
    rotation: &'a mut [f32; 3],
    mode: Mode,
    drag: &'a mut Option<(Handle, f32)>,
    handles: &'a mut Vec<(Handle, Pos2)>,
    /// X, Y, Z.
    colors: [Color32; 3],
    accent: Color32,
    muted: Color32,
}

/// What a frame's handles look like on screen.
struct Drawn {
    centre: Pos2,
    /// The slot's place in the preview's space.
    origin: [f32; 3],
    /// The line from the parent's origin to the slot (the part in front of the camera).
    parent: Option<[Pos2; 2]>,
    /// Per axis: the arrow's tip (none when it points at the viewer) and its direction in the preview's space.
    arrows: [(Option<Pos2>, [f32; 3]); 3],
    /// Per Euler angle: the ring's points and their angles.
    rings: [Vec<(Pos2, f32)>; 3],
    /// The slot's own axes' ends.
    axes: [Pos2; 3],
}

impl Gizmo<'_> {
    /// None while the slot is behind the camera.
    fn drawn(&self, view: &View, rect: Rect) -> Option<Drawn> {
        let size = [rect.width(), rect.height()];
        let pr = view.projector(size);
        let screen = |v: [f32; 3]| rect.min + Vec2::from(pr.to_screen(v));
        let origin = self.frame.local(*self.position);
        if !pr.in_front(origin) {
            return None;
        }
        let at = pr.to_view(origin);
        let parent = pr
            .clip(pr.to_view(self.frame.origin), at)
            .map(|(a, b)| [screen(a), screen(b)]);
        let screen = |p: [f32; 3]| screen(pr.to_view(p));
        let per_px = 1.0 / pr.scale_at(at[2]).max(1e-6);
        let centre = screen(origin);
        let along = |d: [f32; 3], len: f32| screen([0, 1, 2].map(|i| origin[i] + d[i] * len));
        let arrows = [0, 1, 2].map(|i| {
            let mut e = [0.0; 3];
            e[i] = 1.0;
            let d = direction(&self.frame, e);
            let metre = Vec2::from(pr.tangent(origin, d));
            let px = metre.length() * per_px;
            // an axis seen end-on has no arrow to grab
            let tip = (px > 0.25).then(|| centre + metre.normalized() * ARROW);
            (tip, d)
        });
        let q = euler(*self.rotation);
        let axes = [0, 1, 2].map(|i| {
            let mut e = [0.0; 3];
            e[i] = 1.0;
            along(direction(&self.frame, rotate(q, e)), ARROW * 0.45 * per_px)
        });
        let rings = [0, 1, 2].map(|i| {
            let a = gimbal_axis(*self.rotation, i);
            let (u, v) = plane(a);
            (0..=RING_POINTS)
                .map(|k| {
                    let t = TAU * k as f32 / RING_POINTS as f32;
                    let local = [0, 1, 2].map(|j| t.cos() * u[j] + t.sin() * v[j]);
                    (along(direction(&self.frame, local), RING * per_px), t)
                })
                .collect()
        });
        Some(Drawn {
            centre,
            origin,
            parent,
            arrows,
            rings,
            axes,
        })
    }

    /// The handle under `p`, if any, and the ring angle there.
    fn hit(&self, d: &Drawn, p: Pos2) -> Option<(Handle, f32)> {
        let mut best: Option<(f32, Handle, f32)> = None;
        let mut consider = |dist: f32, h: Handle, t: f32| {
            if dist <= HIT && best.is_none_or(|(b, _, _)| dist < b) {
                best = Some((dist, h, t));
            }
        };
        match self.mode {
            Mode::Move => {
                for (i, (tip, _)) in d.arrows.iter().enumerate() {
                    if let Some(tip) = tip {
                        consider(to_segment(p, d.centre, *tip).0, Handle::Move(i), 0.0);
                    }
                }
            }
            Mode::Rotate => {
                for (i, ring) in d.rings.iter().enumerate() {
                    let (dist, t) = ring_point(ring, p);
                    consider(dist, Handle::Rotate(i), t);
                }
            }
        }
        best.map(|(_, h, t)| (h, t))
    }
}

/// The distance from `p` to the ring and the ring's angle nearest it.
fn ring_point(ring: &[(Pos2, f32)], p: Pos2) -> (f32, f32) {
    let mut best = (f32::MAX, 0.0);
    for w in ring.windows(2) {
        let ((a, ta), (b, tb)) = (w[0], w[1]);
        let (dist, s) = to_segment(p, a, b);
        if dist < best.0 {
            best = (dist, ta + (tb - ta) * s);
        }
    }
    best
}

impl Overlay for Gizmo<'_> {
    fn input(&mut self, ui: &egui::Ui, r: &egui::Response, view: &View, rect: Rect) -> bool {
        let Some(d) = self.drawn(view, rect) else {
            *self.drag = None;
            return false;
        };
        let pointer = r.interact_pointer_pos();
        if r.drag_started_by(egui::PointerButton::Primary)
            && !ui.input(|i| i.modifiers.shift)
            && let Some(p) = pointer
        {
            // where the press was, before egui's drag threshold
            let press = ui.input(|i| i.pointer.press_origin()).unwrap_or(p);
            *self.drag = self.hit(&d, press);
        }
        let Some((handle, last)) = *self.drag else {
            return false;
        };
        if !r.dragged() {
            *self.drag = None;
            return false;
        }
        match handle {
            Handle::Move(i) => {
                let pr = view.projector([rect.width(), rect.height()]);
                self.position[i] += pr.slide(d.origin, d.arrows[i].1, r.drag_delta().into());
            }
            Handle::Rotate(i) => {
                if let Some(p) = pointer {
                    let (_, t) = ring_point(&d.rings[i], p);
                    let delta = wrap(t - last);
                    self.rotation[i] = wrap_degrees(self.rotation[i] + delta.to_degrees());
                    *self.drag = Some((handle, t));
                }
            }
        }
        ui.ctx().request_repaint();
        true
    }

    fn paint(&mut self, painter: &egui::Painter, view: &View, rect: Rect) {
        self.handles.clear();
        let Some(d) = self.drawn(view, rect) else {
            return;
        };
        let active = self.drag.map(|(h, _)| h);
        let color = |h: Handle, i: usize| {
            if active == Some(h) {
                self.accent
            } else {
                self.colors[i]
            }
        };
        // a thin line from the parent, the slot's own axes, then the handles
        if let Some(line) = d.parent {
            painter.line_segment(line, Stroke::new(1.0, self.muted));
        }
        for (i, end) in d.axes.iter().enumerate() {
            painter.line_segment([d.centre, *end], Stroke::new(1.0, self.colors[i]));
        }
        match self.mode {
            Mode::Move => {
                for (i, (tip, _)) in d.arrows.iter().enumerate() {
                    let Some(tip) = *tip else { continue };
                    let c = color(Handle::Move(i), i);
                    painter.line_segment([d.centre, tip], Stroke::new(2.0, c));
                    painter.rect_filled(Rect::from_center_size(tip, vec2(8.0, 8.0)), 0.0, c);
                    self.handles.push((Handle::Move(i), tip));
                }
            }
            Mode::Rotate => {
                for (i, ring) in d.rings.iter().enumerate() {
                    let c = color(Handle::Rotate(i), i);
                    let points: Vec<Pos2> = ring.iter().map(|(p, _)| *p).collect();
                    painter.add(egui::Shape::line(points, Stroke::new(2.0, c)));
                    // the point to grab it by: the ring's farthest from the centre (clear of the others)
                    let grab = ring
                        .iter()
                        .map(|(p, _)| *p)
                        .max_by(|a, b| {
                            (*a - d.centre)
                                .length_sq()
                                .total_cmp(&(*b - d.centre).length_sq())
                        })
                        .unwrap_or(d.centre);
                    self.handles.push((Handle::Rotate(i), grab));
                }
            }
        }
        painter.rect_filled(
            Rect::from_center_size(d.centre, vec2(6.0, 6.0)),
            0.0,
            self.accent,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    #[test]
    fn the_root_frame_maps_resonite_axes_to_blender() {
        // Resonite's up is Blender's Z, forward (Z) is Blender's -Y (the model faces -Y), X is mirrored
        assert!(close(ROOT.local([0.0, 1.0, 0.0]), [0.0, 0.0, 1.0]));
        assert!(close(ROOT.local([0.0, 0.0, 1.0]), [0.0, -1.0, 0.0]));
        assert!(close(ROOT.local([1.0, 0.0, 0.0]), [-1.0, 0.0, 0.0]));
        assert!(close(direction(&ROOT, [0.0, 2.0, 0.0]), [0.0, 0.0, 2.0]));
    }

    #[test]
    fn a_quaternion_turns_like_the_euler_angles() {
        let q = euler([0.0, 90.0, 0.0]);
        assert!(close(rotate(q, [1.0, 0.0, 0.0]), [0.0, 0.0, -1.0]));
        assert!(close(rotate(q, [0.0, 1.0, 0.0]), [0.0, 1.0, 0.0]));
    }

    #[test]
    fn each_ring_turns_about_its_angles_axis() {
        // with Y at 90°, X turns about the Y-turned X; Z about the slot's own Z
        let r = [30.0, 90.0, 0.0];
        assert!(close(gimbal_axis(r, 1), [0.0, 1.0, 0.0]));
        assert!(close(gimbal_axis(r, 0), [0.0, 0.0, -1.0]));
        let z = gimbal_axis(r, 2);
        assert!(close(z, rotate(euler(r), [0.0, 0.0, 1.0])));
        // a small change of the angle turns the slot about that axis: the slot's axes stay square to it
        for i in 0..3 {
            let a = gimbal_axis(r, i);
            let mut r2 = r;
            r2[i] += 0.5;
            let (q1, q2) = (euler(r), euler(r2));
            // a vector along the axis is turned the same by both
            let back = |q: [f32; 4], v: [f32; 3]| rotate([-q[0], -q[1], -q[2], q[3]], v);
            let v1 = back(q1, a);
            let v2 = back(q2, a);
            assert!(close(v1, v2), "{i}: {v1:?} {v2:?}");
        }
    }

    #[test]
    fn a_ring_point_gives_its_angle() {
        let ring: Vec<(Pos2, f32)> = (0..=8)
            .map(|k| {
                let t = TAU * k as f32 / 8.0;
                (pos2(t.cos() * 10.0, t.sin() * 10.0), t)
            })
            .collect();
        let (dist, t) = ring_point(&ring, pos2(0.0, 10.0));
        assert!(dist < 1.0 && (t - PI / 2.0).abs() < 0.01, "{dist} {t}");
        assert!((wrap(TAU - 0.1) + 0.1).abs() < 1e-5);
        assert_eq!(wrap_degrees(190.0), -170.0);
    }
}
