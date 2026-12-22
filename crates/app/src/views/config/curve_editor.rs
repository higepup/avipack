//! A PhysBone field's curve along the chain (task 113) and its editor, with Unity's key and tangent controls
//! (task 116): click a key to pick it, drag it, drag a picked key's tangent handles; a right-click on a key gives
//! Delete key, Edit key…, the smooth modes (Clamped Auto, Auto, Free Smooth, Flat), Broken and each side's Free /
//! Linear / Constant; a right-click on empty space Add key; double-click adds one too. Presets under the graph.

use crate::widgets::HintExt as _;
use avipack_core::config::{CurveKey, PbCurve, TangentMode};
use eframe::egui;

use super::Ctx;
use super::list_edit::{self, Menu};
use crate::widgets::{self, Icon, Slider};

/// The ∿ button: on, the field has a curve along the chain. Switching it off keeps the curve (not used); on again
/// brings it back; the first time it is flat.
pub(super) fn curve_toggle(
    ui: &mut egui::Ui,
    c: &Ctx,
    slot: &mut Option<PbCurve>,
    name: &str,
) -> egui::Response {
    let on = slot.as_ref().is_some_and(|cv| !cv.off);
    let h = c.metrics.row_height;
    let (rect, r) = ui.allocate_exact_size(egui::vec2(h, h), egui::Sense::click());
    let label = c.tr_args("config-curve-toggle", &[("field", name.to_owned())]);
    r.widget_info(|| {
        egui::WidgetInfo::selected(egui::accesskit::Role::CheckBox, ui.is_enabled(), on, &label)
    });
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let colour = if !ui.is_enabled() {
            c.palette.disabled
        } else if on {
            p.rect_filled(rect.shrink(1.0), 0.0, c.palette.accent);
            c.palette.on_accent
        } else if r.hovered() {
            c.palette.accent
        } else {
            c.palette.text
        };
        // one wave across the box
        let inner = rect.shrink(4.0);
        let pts: Vec<egui::Pos2> = (0..=16)
            .map(|i| {
                let f = i as f32 / 16.0;
                egui::pos2(
                    inner.left() + f * inner.width(),
                    inner.center().y - (f * std::f32::consts::TAU).sin() * inner.height() * 0.35,
                )
            })
            .collect();
        p.add(egui::Shape::line(pts, egui::Stroke::new(1.4, colour)));
    }
    let r = r.on_hover_hint(c.tr("config-curve-toggle-hint"));
    if r.clicked() {
        match slot {
            Some(cv) if on => cv.off = true,
            Some(cv) => cv.off = false,
            None => *slot = Some(PbCurve::flat()),
        }
    }
    r
}

/// The curve presets: Flat, Ramp up, Ramp down (straight lines), Ease (fast at the root, flat at the end: a slope of
/// 2 out of the first key, 0 into the last, so 2t - t²).
fn preset(key: &str) -> PbCurve {
    match key {
        "config-curve-flat" => PbCurve::flat(),
        "config-curve-ramp-up" => PbCurve::of(&[(0.0, 0.0), (1.0, 1.0)]),
        "config-curve-ramp-down" => PbCurve::of(&[(0.0, 1.0), (1.0, 0.0)]),
        _ => {
            let free = |time, value, slope| CurveKey {
                left: TangentMode::Free,
                right: TangentMode::Free,
                in_slope: slope,
                out_slope: slope,
                ..CurveKey::new(time, value)
            };
            PbCurve {
                keys: vec![free(0.0, 0.0, 2.0), free(1.0, 1.0, 0.0)],
                off: false,
            }
        }
    }
}

const PRESETS: [&str; 4] = [
    "config-curve-flat",
    "config-curve-ramp-up",
    "config-curve-ramp-down",
    "config-curve-ease",
];

/// Which side of a key a tangent command changes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sides {
    Left,
    Right,
    Both,
}

/// What a pointer press in the graph holds.
#[derive(Clone, Copy)]
enum Drag {
    Key(usize),
    /// A tangent handle of key `.0`; `.1`: the left one.
    Handle(usize, bool),
}

/// A command from the graph's right-click menu.
enum Command {
    Delete(usize),
    Edit(usize),
    /// Clamped Auto, Auto or Free Smooth on both sides, not broken.
    Smooth(usize, TangentMode),
    Flat(usize),
    Broken(usize),
    Side(usize, Sides, TangentMode),
    Add(f32, f32),
}

/// Key `i`'s slopes with a Constant side as 0 (what a side switched to Free starts with).
fn finite_slopes(curve: &PbCurve, i: usize) -> (f32, f32) {
    let (a, b) = curve.slopes(i);
    let f = |s: f32| if s.is_finite() { s } else { 0.0 };
    (f(a), f(b))
}

/// Breaks key `i` keeping how it looks now: a smooth side becomes Free with its slope.
fn break_key(curve: &mut PbCurve, i: usize) {
    let (ml, mr) = curve.modes(i);
    let (a, b) = finite_slopes(curve, i);
    let k = &mut curve.keys[i];
    let free = |m: TangentMode| if m.smooth() { TangentMode::Free } else { m };
    (k.left, k.in_slope, k.right, k.out_slope) = (free(ml), a, free(mr), b);
    k.broken = true;
}

/// Both sides one smooth mode, not broken; Free Smooth keeps the key's slope (the mean of a broken key's two).
fn set_smooth(curve: &mut PbCurve, i: usize, mode: TangentMode) {
    let (a, b) = finite_slopes(curve, i);
    let k = &mut curve.keys[i];
    (k.left, k.right, k.broken) = (mode, mode, false);
    if mode == TangentMode::Free {
        let s = (a + b) / 2.0;
        (k.in_slope, k.out_slope) = (s, s);
    }
}

fn apply(curve: &mut PbCurve, cmd: Command, picked: &mut Option<usize>, editing: &mut bool) {
    match cmd {
        Command::Delete(i) if curve.keys.len() > 1 && i < curve.keys.len() => {
            curve.keys.remove(i);
            *picked = None;
            *editing = false;
        }
        Command::Delete(_) => {}
        Command::Edit(i) => {
            *picked = Some(i);
            *editing = true;
        }
        Command::Smooth(i, mode) => set_smooth(curve, i, mode),
        Command::Flat(i) => {
            set_smooth(curve, i, TangentMode::Free);
            let k = &mut curve.keys[i];
            (k.in_slope, k.out_slope) = (0.0, 0.0);
        }
        Command::Broken(i) if curve.keys[i].broken => {
            let (ml, mr) = curve.modes(i);
            let mode = if ml == mr && ml.smooth() {
                ml
            } else {
                TangentMode::Free
            };
            set_smooth(curve, i, mode);
        }
        Command::Broken(i) => break_key(curve, i),
        Command::Side(i, sides, mode) => {
            break_key(curve, i);
            let k = &mut curve.keys[i];
            if sides != Sides::Right {
                k.left = mode;
            }
            if sides != Sides::Left {
                k.right = mode;
            }
            // a side that is not Free keeps no slope of its own
            if k.left != TangentMode::Free {
                k.in_slope = 0.0;
            }
            if k.right != TangentMode::Free {
                k.out_slope = 0.0;
            }
            if !k.left.smooth() && !k.right.smooth() {
                k.broken = false;
            }
        }
        Command::Add(time, value) => {
            let at = curve.keys.partition_point(|k| k.time < time);
            curve.keys.insert(at, CurveKey::clamped_auto(time, value));
            *picked = Some(at);
            *editing = false;
        }
    }
}

/// The right-click menu of key `i`.
fn key_menu(m: &mut Menu<'_>, c: &Ctx, curve: &PbCurve, i: usize) -> Option<Command> {
    let mut cmd = None;
    let k = curve.keys[i];
    let (ml, mr) = curve.modes(i);
    let last = c.tr("config-curve-key-last");
    let one_left = (curve.keys.len() <= 1).then_some(last.as_str());
    if m.command(Icon::Delete, &c.tr("config-curve-key-delete"), "", one_left) {
        cmd = Some(Command::Delete(i));
    }
    if m.command(Icon::Setup, &c.tr("config-curve-key-edit"), "", None) {
        cmd = Some(Command::Edit(i));
    }
    m.rule();
    for (key, mode) in [
        ("config-curve-clamped-auto", TangentMode::ClampedAuto),
        ("config-curve-auto", TangentMode::Auto),
        ("config-curve-free-smooth", TangentMode::Free),
    ] {
        if m.check(&c.tr(key), !k.broken && ml == mode) {
            cmd = Some(Command::Smooth(i, mode));
        }
    }
    let flat = !k.broken && ml == TangentMode::Free && k.in_slope == 0.0;
    if m.check(&c.tr("config-curve-flat-key"), flat) {
        cmd = Some(Command::Flat(i));
    }
    if m.check(&c.tr("config-curve-broken"), k.broken) {
        cmd = Some(Command::Broken(i));
    }
    m.rule();
    for (key, sides) in [
        ("config-curve-left", Sides::Left),
        ("config-curve-right", Sides::Right),
        ("config-curve-both", Sides::Both),
    ] {
        m.submenu(Icon::Blank, &c.tr(key), |m| {
            for (key, mode) in [
                ("config-curve-free", TangentMode::Free),
                ("config-curve-linear", TangentMode::Linear),
                ("config-curve-constant", TangentMode::Constant),
            ] {
                let on = match sides {
                    Sides::Left => ml == mode,
                    Sides::Right => mr == mode,
                    Sides::Both => ml == mode && mr == mode,
                };
                if m.check(&c.tr(key), on) {
                    cmd = Some(Command::Side(i, sides, mode));
                }
            }
        });
    }
    cmd
}

/// Length of a tangent handle on screen.
const HANDLE: f32 = 26.0;

/// A curve along the chain (0 the root, left; 1 the end, right; 0 to 1 up), as Unity's curve editor edits one (see
/// the module).
pub(super) fn curve_editor(ui: &mut egui::Ui, c: &Ctx, curve: &mut PbCurve, name: &str) {
    ui.vertical(|ui| {
        let (rect, r) =
            ui.allocate_exact_size(egui::vec2(220.0, 70.0), egui::Sense::click_and_drag());
        let label = c.tr_args("config-curve-editor", &[("field", name.to_owned())]);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Image, true, &label));
        let inner = rect.shrink2(egui::vec2(8.0, 7.0));
        let to_screen = |t: f32, v: f32| {
            egui::pos2(
                inner.left() + t * inner.width(),
                inner.bottom() - v * inner.height(),
            )
        };
        let unclamped = |p: egui::Pos2| {
            (
                (p.x - inner.left()) / inner.width(),
                (inner.bottom() - p.y) / inner.height(),
            )
        };
        let from_screen = |p: egui::Pos2| {
            let (t, v) = unclamped(p);
            (t.clamp(0.0, 1.0), v.clamp(0.0, 1.0))
        };
        let drag_id = r.id.with("point");
        let picked_id = r.id.with("picked");
        let edit_id = r.id.with("edit");
        let menu_id = r.id.with("menu");
        let ctx = ui.ctx().clone();
        let mut picked = ctx
            .data(|d| d.get_temp::<usize>(picked_id))
            .filter(|i| *i < curve.keys.len());
        let mut editing =
            picked.is_some() && ctx.data(|d| d.get_temp::<bool>(edit_id)) == Some(true);
        // the picked key's tangent handles: its smooth sides (Unity draws them for the auto modes too; dragging
        // one makes that side Free)
        let handles = |curve: &PbCurve, picked: Option<usize>| -> Vec<(usize, bool, egui::Pos2)> {
            let Some(i) = picked else {
                return Vec::new();
            };
            let k = curve.keys[i];
            let (ml, mr) = curve.modes(i);
            let (a, b) = curve.slopes(i);
            let at = to_screen(k.time, k.value);
            let mut out = Vec::new();
            for (left, mode, slope) in [(true, ml, a), (false, mr, b)] {
                if mode.smooth() && slope.is_finite() {
                    let dir = if left {
                        egui::vec2(-inner.width(), inner.height() * slope)
                    } else {
                        egui::vec2(inner.width(), -inner.height() * slope)
                    };
                    out.push((i, left, at + dir.normalized() * HANDLE));
                }
            }
            out
        };
        let hit = |curve: &PbCurve, picked: Option<usize>, p: egui::Pos2| -> Option<Drag> {
            if let Some((i, left, _)) = handles(curve, picked)
                .into_iter()
                .find(|(_, _, h)| h.distance(p) < 7.0)
            {
                return Some(Drag::Handle(i, left));
            }
            curve
                .keys
                .iter()
                .enumerate()
                .map(|(i, k)| (i, to_screen(k.time, k.value).distance(p)))
                .filter(|(_, d)| *d < 9.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| Drag::Key(i))
        };
        let mut command = None;
        if ui.is_enabled() {
            let at = r.interact_pointer_pos();
            if r.drag_started()
                && let Some(p) = at
                && let Some(d) = hit(curve, picked, p)
            {
                if let Drag::Key(i) = d {
                    picked = Some(i);
                }
                ctx.data_mut(|m| m.insert_temp(drag_id, d));
            }
            if r.dragged()
                && let Some(p) = at
            {
                match ctx.data(|d| d.get_temp::<Drag>(drag_id)) {
                    Some(Drag::Key(i)) if i < curve.keys.len() => {
                        let (t, v) = from_screen(p);
                        // a point stays between its neighbours
                        let lo = if i > 0 { curve.keys[i - 1].time } else { 0.0 };
                        let hi = curve.keys.get(i + 1).map_or(1.0, |k| k.time);
                        let k = &mut curve.keys[i];
                        (k.time, k.value) = (t.clamp(lo, hi), v);
                    }
                    Some(Drag::Handle(i, left)) if i < curve.keys.len() => {
                        let (t, v) = unclamped(p);
                        let k = curve.keys[i];
                        let dt = if left {
                            (t - k.time).min(-1e-3)
                        } else {
                            (t - k.time).max(1e-3)
                        };
                        let slope = (v - k.value) / dt;
                        if k.broken {
                            break_key(curve, i);
                            let k = &mut curve.keys[i];
                            if left {
                                (k.left, k.in_slope) = (TangentMode::Free, slope);
                            } else {
                                (k.right, k.out_slope) = (TangentMode::Free, slope);
                            }
                        } else {
                            let k = &mut curve.keys[i];
                            (k.left, k.right) = (TangentMode::Free, TangentMode::Free);
                            (k.in_slope, k.out_slope) = (slope, slope);
                        }
                    }
                    _ => {}
                }
            }
            if r.drag_stopped() {
                ctx.data_mut(|d| d.remove::<Drag>(drag_id));
            }
            if r.clicked()
                && let Some(p) = at
            {
                match hit(curve, picked, p) {
                    Some(Drag::Key(i)) => picked = Some(i),
                    Some(Drag::Handle(..)) => {}
                    None => {
                        picked = None;
                        editing = false;
                    }
                }
            }
            if r.double_clicked()
                && let Some(p) = at
                && hit(curve, picked, p).is_none()
            {
                let (time, value) = from_screen(p);
                command = Some(Command::Add(time, value));
            }
            // a right-click: the menu of the key under it, else Add key there
            if r.secondary_clicked()
                && let Some(p) = at
            {
                let key = match hit(curve, picked, p) {
                    Some(Drag::Key(i) | Drag::Handle(i, _)) => Some(i),
                    None => None,
                };
                if key.is_some() {
                    picked = key;
                }
                let (t, v) = from_screen(p);
                ctx.data_mut(|d| d.insert_temp(menu_id, (key, t, v)));
            }
            let target = ctx.data(|d| d.get_temp::<(Option<usize>, f32, f32)>(menu_id));
            list_edit::row_menu(ui, &r, false, |m| match target {
                Some((Some(i), ..)) if i < curve.keys.len() => {
                    command = key_menu(m, c, curve, i).or(command.take());
                }
                Some((None, t, v)) => {
                    let add = m.command(Icon::Blank, &c.tr("config-curve-key-add"), "", None);
                    if add {
                        command = Some(Command::Add(t, v));
                    }
                }
                _ => {}
            });
        }
        if let Some(cmd) = command {
            apply(curve, cmd, &mut picked, &mut editing);
        }
        ctx.data_mut(|d| {
            match picked {
                Some(i) => {
                    d.insert_temp(picked_id, i);
                }
                None => d.remove::<usize>(picked_id),
            }
            d.insert_temp(edit_id, editing);
        });

        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            p.rect_filled(rect, 0.0, c.palette.field);
            p.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(1.0, c.palette.line),
                egui::StrokeKind::Inside,
            );
            let axis = egui::Stroke::new(1.0, c.palette.line);
            p.line_segment([to_screen(0.0, 0.0), to_screen(1.0, 0.0)], axis);
            p.line_segment([to_screen(0.0, 0.0), to_screen(0.0, 1.0)], axis);
            let colour = if ui.is_enabled() {
                c.palette.accent
            } else {
                c.palette.disabled
            };
            p.add(egui::Shape::line(
                curve_line(curve, &to_screen),
                egui::Stroke::new(1.5, colour),
            ));
            // the picked key's handles: a thin line out to a small square
            for (i, _, h) in handles(curve, picked) {
                let k = curve.keys[i];
                p.line_segment(
                    [to_screen(k.time, k.value), h],
                    egui::Stroke::new(1.0, c.palette.muted),
                );
                p.rect_filled(
                    egui::Rect::from_center_size(h, egui::vec2(5.0, 5.0)),
                    0.0,
                    c.palette.muted,
                );
            }
            for (i, k) in curve.keys.iter().enumerate() {
                let at = to_screen(k.time, k.value.clamp(0.0, 1.0));
                let (size, fill) = if picked == Some(i) {
                    (8.0, colour)
                } else {
                    (6.0, c.palette.text)
                };
                p.rect_filled(
                    egui::Rect::from_center_size(at, egui::vec2(size, size)),
                    0.0,
                    fill,
                );
            }
        }
        // Edit key…: the picked key's time and value as numbers
        if editing && let Some(i) = picked {
            let lo = if i > 0 { curve.keys[i - 1].time } else { 0.0 };
            let hi = curve.keys.get(i + 1).map_or(1.0, |k| k.time);
            let k = &mut curve.keys[i];
            ui.horizontal(|ui| {
                let l = c.label(ui, "config-curve-key-time");
                Slider::new(&mut k.time, lo..=hi)
                    .clamp(lo..=hi)
                    .decimals(3)
                    .show(ui)
                    .labelled_by(l.id);
                let l = c.label(ui, "config-curve-key-value");
                Slider::new(&mut k.value, 0.0..=1.0)
                    .clamp(0.0..=1.0)
                    .decimals(3)
                    .show(ui)
                    .labelled_by(l.id);
            });
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for key in PRESETS {
                if widgets::button(ui, c.tr(key)).clicked() {
                    *curve = preset(key);
                }
            }
        });
        widgets::tip(ui, c.tr("config-curve-help"));
    });
}

/// The curve as screen points: each segment sampled, a step drawn straight up or down at its next key.
fn curve_line(curve: &PbCurve, to_screen: &dyn Fn(f32, f32) -> egui::Pos2) -> Vec<egui::Pos2> {
    let k = &curve.keys;
    let at = |t: f32| to_screen(t, curve.eval(t).clamp(0.0, 1.0));
    let (Some(first), Some(last)) = (k.first(), k.last()) else {
        return Vec::new();
    };
    let mut out = vec![to_screen(0.0, first.value.clamp(0.0, 1.0))];
    for w in k.windows(2) {
        let (a, b) = (w[0].time, w[1].time);
        for s in 0..24 {
            out.push(at(a + (b - a) * s as f32 / 24.0));
        }
        // just before the next key, so a step reads as one
        out.push(at(b - (b - a) * 1e-4));
    }
    out.push(to_screen(last.time, last.value.clamp(0.0, 1.0)));
    out.push(to_screen(1.0, last.value.clamp(0.0, 1.0)));
    out
}
