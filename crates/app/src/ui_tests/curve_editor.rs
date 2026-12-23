//! Task 153: a double-click in the curve editor changes a tangent's type (on its point) or both sides' (on a key).

use super::*;
use TangentMode::{Constant, Free, Linear};
use avipack_core::config::{CurveKey, PbCurve, PbCurveField, TangentMode};

/// The graph on screen, to turn curve points into screen points as the editor does.
fn graph(h: &Harness<'_, AvipackApp>) -> egui::Rect {
    h.get(by().label("Pull curve along the chain")).rect()
}

fn at(h: &Harness<'_, AvipackApp>, time: f32, value: f32) -> egui::Pos2 {
    let inner = graph(h).shrink2(egui::vec2(8.0, 7.0));
    egui::pos2(
        inner.left() + time * inner.width(),
        inner.bottom() - value * inner.height(),
    )
}

/// The point of a tangent with `slope` on the side `x` (-1 left, 1 right) of the key at `time`, `value`.
fn point(h: &Harness<'_, AvipackApp>, time: f32, value: f32, x: f32, slope: f32) -> egui::Pos2 {
    let dir = at(h, time + x, value + x * slope) - at(h, time, value);
    at(h, time, value) + dir.normalized() * 26.0
}

/// One frame with `event`, `dt` seconds after the last one.
fn event(h: &mut Harness<'_, AvipackApp>, dt: f64, event: egui::Event) {
    let now = h.ctx.input(|i| i.time);
    h.input_mut().time = Some(now + dt);
    h.input_mut().events.push(event);
    h.step();
    // the harness' own clock again
    h.input_mut().time = None;
}

fn button(h: &mut Harness<'_, AvipackApp>, pos: egui::Pos2, pressed: bool) {
    let e = egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    event(h, 0.03, e);
}

/// `n` quick clicks at `pos`, some time after the last ones.
fn clicks(h: &mut Harness<'_, AvipackApp>, pos: egui::Pos2, n: usize) {
    event(h, 2.0, egui::Event::PointerMoved(pos));
    for _ in 0..n {
        button(h, pos, true);
        button(h, pos, false);
    }
    h.run_steps(2);
}

/// Rests the pointer at `pos` until a hint shows; after a click egui waits for a movement first.
fn hover(h: &mut Harness<'_, AvipackApp>, pos: egui::Pos2) {
    for i in (0..4).rev() {
        let p = pos - egui::vec2(i as f32, 0.0);
        event(h, 0.03, egui::Event::PointerMoved(p));
    }
    h.run_steps(8);
}

fn drag(h: &mut Harness<'_, AvipackApp>, from: egui::Pos2, to: egui::Pos2) {
    event(h, 2.0, egui::Event::PointerMoved(from));
    button(h, from, true);
    for i in 1..=5 {
        let p = from + (to - from) * (i as f32 / 5.0);
        event(h, 0.03, egui::Event::PointerMoved(p));
    }
    button(h, to, false);
    h.run_steps(2);
}

fn keys(h: &Harness<'_, AvipackApp>) -> Vec<CurveKey> {
    let c = &saved_config(h).physbones.chains[0];
    let curve = c.settings.curves.get(PbCurveField::Pull);
    curve.map(|c| c.keys.clone()).unwrap_or_default()
}

fn types(h: &Harness<'_, AvipackApp>, i: usize) -> (TangentMode, TangentMode) {
    PbCurve {
        keys: keys(h),
        off: false,
    }
    .modes(i)
}

/// A snapshot with the pointer away from the graph.
fn picture(h: &mut Harness<'_, AvipackApp>, name: &str) {
    let away = graph(h).left_top() - egui::vec2(60.0, 0.0);
    event(h, 2.0, egui::Event::PointerMoved(away));
    h.run_steps(2);
    snapshot(h, name);
}

/// The Bones page with a "Ramp down" curve on Pull and a third key in the middle.
fn three_keys(dir: &Path) -> Harness<'static, AvipackApp> {
    let mut h = derived_project(dir, &[]);
    read_inputs(&mut h);
    h.set_size(egui::vec2(1920.0, 1040.0));
    setup(&mut h, "Bones");
    checkbox_nth(&mut h, "Pull curve", 0);
    click(&mut h, "Ramp down");
    // a double-click on empty space still adds a key
    let middle = at(&h, 0.5, 0.5);
    clicks(&mut h, middle, 2);
    let k = keys(&h);
    assert_eq!(k.len(), 3);
    assert!((k[1].time - 0.5).abs() < 0.01 && (k[1].value - 0.5).abs() < 0.02);
    h
}

#[test]
fn double_click_changes_the_type_of_a_side_or_a_key() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = three_keys(dir.path());
    let place = |h: &Harness<'_, AvipackApp>| keys(h).iter().map(|k| (k.time, k.value)).collect();
    let before: Vec<(f32, f32)> = place(&h);
    let (time, value) = before[1];
    let key = at(&h, time, value);

    // a key: Clamped Auto -> Linear -> Constant -> Free, both sides, not broken, nothing moved or added
    picture(&mut h, "curve-types-free");
    for (mode, name) in [(Linear, "linear"), (Constant, "constant"), (Free, "smooth")] {
        clicks(&mut h, key, 2);
        assert_eq!(types(&h, 1), (mode, mode));
        assert!(!keys(&h)[1].broken);
        assert_eq!(place(&h), before);
        picture(&mut h, &format!("curve-types-{name}"));
    }
    assert_eq!(keys(&h)[1].in_slope, 0.0);

    // the left point: only that side changes, the key breaks; one undo step
    let left = point(&h, time, value, -1.0, 0.0);
    clicks(&mut h, left, 2);
    assert_eq!(types(&h, 1), (Linear, Free));
    assert!(keys(&h)[1].broken);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(2);
    assert_eq!(types(&h, 1), (Free, Free));
    assert!(!keys(&h)[1].broken);
    clicks(&mut h, left, 2);
    picture(&mut h, "curve-types-linear-free");

    // on its point where it is now: Constant, then without moving the pointer Free
    let left = point(&h, time, value, -1.0, -1.0);
    clicks(&mut h, left, 2);
    assert_eq!(types(&h, 1), (Constant, Free));
    clicks(&mut h, left, 2);
    assert_eq!(types(&h, 1), (Free, Free));
    // four quick clicks are two double-clicks
    let left = point(&h, time, value, -1.0, 0.0);
    clicks(&mut h, left, 4);
    assert_eq!(types(&h, 1), (Constant, Free));

    // the right point, then a key whose sides differ: both the type after the left one's
    let right = point(&h, time, value, 1.0, 0.0);
    clicks(&mut h, right, 2);
    assert_eq!(types(&h, 1), (Constant, Linear));
    picture(&mut h, "curve-types-constant-linear");
    clicks(&mut h, key, 2);
    assert_eq!(types(&h, 1), (Free, Free));
    assert!(!keys(&h)[1].broken);

    // a key that wasn't picked: picked (its hint and its points are there) and changed
    let last = at(&h, 1.0, 0.0);
    clicks(&mut h, last, 2);
    assert_eq!(types(&h, 2), (Constant, Constant));
    hover(&mut h, last);
    snapshot(&mut h, "curve-types-key-hint");
    let hint = "Key: Constant. Double-click to make both tangents Free.";
    assert!(h.query_by_label(hint).is_some(), "the key's hint");
    let left = point(&h, 1.0, 0.0, -1.0, 0.0);
    hover(&mut h, left);
    let hint = "Left tangent: Constant. Double-click for Free.";
    assert!(h.query_by_label(hint).is_some(), "the point's hint");
    snapshot(&mut h, "curve-types-hint");
    assert_eq!(place(&h), before);
}

#[test]
fn dragging_a_linear_point_makes_that_side_free() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = three_keys(dir.path());
    let (time, value) = (keys(&h)[1].time, keys(&h)[1].value);
    let key = at(&h, time, value);
    clicks(&mut h, key, 2);
    assert_eq!(types(&h, 1), (Linear, Linear));
    let right = point(&h, time, value, 1.0, -1.0);
    // a press held still changes nothing
    event(&mut h, 2.0, egui::Event::PointerMoved(right));
    button(&mut h, right, true);
    h.run_steps(8);
    button(&mut h, right, false);
    assert_eq!(types(&h, 1), (Linear, Linear));
    // level with the key: slope 0 on the right, the left side stays Linear
    drag(&mut h, right, key + egui::vec2(40.0, 0.0));
    assert_eq!(types(&h, 1), (Linear, Free));
    let k = keys(&h)[1];
    assert!(k.broken && k.out_slope.abs() < 0.05, "{k:?}");
    assert_eq!((k.time, k.value), (time, value));
}

/// Task 164: the page scrolls with the middle button, the graph in it drags its points with any button.
#[test]
fn the_middle_button_over_the_graph_scrolls_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = three_keys(dir.path());
    h.set_size(egui::vec2(1920.0, 700.0));
    h.run_steps(3);
    let page = *crate::widgets::autoscroll_areas(&h.ctx).last().unwrap();
    let key = at(&h, 0.5, 0.5);
    assert!(page.0.contains(key), "{page:?} {key:?}");
    let press = |h: &mut Harness<'_, AvipackApp>, pos, pressed| {
        let button = egui::PointerButton::Middle;
        let modifiers = egui::Modifiers::NONE;
        let e = egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers,
        };
        event(h, 0.03, e);
    };
    let to = at(&h, 0.5, 0.8);
    event(&mut h, 2.0, egui::Event::PointerMoved(key));
    press(&mut h, key, true);
    assert_eq!(crate::widgets::autoscroll_anchor(&h.ctx), None);
    event(&mut h, 0.03, egui::Event::PointerMoved(to));
    press(&mut h, to, false);
    h.run_steps(2);
    assert!((keys(&h)[1].value - 0.8).abs() < 0.03, "{:?}", keys(&h));
    assert_eq!(
        *crate::widgets::autoscroll_areas(&h.ctx).last().unwrap(),
        page
    );
}
