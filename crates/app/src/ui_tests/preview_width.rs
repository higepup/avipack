//! The previews on the right of the pages, resized by the line at their left (task 151).

use super::*;
use eframe::egui::{Pos2, pos2, vec2};

const LINE: &str = "Resize the preview";

fn line(h: &Harness<'_, AvipackApp>) -> Pos2 {
    let node = h.get(by().role(Role::Splitter).label(LINE));
    node.rect().center()
}

fn button(h: &mut Harness<'_, AvipackApp>, pos: Pos2, pressed: bool) {
    h.input_mut().events.push(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    });
    h.step();
}

/// Moves the line `by` points, in steps, from a little beside its middle.
fn drag_line(h: &mut Harness<'_, AvipackApp>, by: f32) {
    let from = line(h) + vec2(3.0, 0.0);
    h.hover_at(from);
    h.step();
    button(h, from, true);
    for part in [0.2, 0.6, 1.0] {
        h.hover_at(from + vec2(by * part, 0.0));
        h.step();
        assert!(
            !settings_file(h).contains("previewShares"),
            "not saved while it is held"
        );
    }
    button(h, from + vec2(by, 0.0), false);
    h.run_steps(2);
}

fn settings_file(h: &Harness<'_, AvipackApp>) -> String {
    let storage = h.state().state.storage.as_ref().unwrap();
    let settings = storage.read_settings().unwrap();
    settings.map_or_else(String::new, |v| v.to_string())
}

fn value(h: &Harness<'_, AvipackApp>, label: &str) -> String {
    let node = h.get(by().label(label));
    node.accesskit_node().value().unwrap_or_default()
}

#[test]
fn a_preview_is_resized_for_its_page_only_and_stays_so() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    h.set_size(vec2(1600.0, 900.0));
    setup(&mut h, "Meshes & variants");
    h.run_steps(2);
    let usual = line(&h);
    setup(&mut h, "Toggles");
    h.get_all(by().label("Jacket")).next().unwrap().click();
    h.run_steps(3);
    assert_eq!(line(&h), usual, "the same on every page");

    // turned and zoomed first: resizing keeps the view
    let view = "Preview of Jacket, On";
    h.get(by().label(view)).focus();
    h.run_steps(2);
    h.key_press(egui::Key::ArrowRight);
    h.key_press(egui::Key::Plus);
    h.run_steps(40);
    let turned = value(&h, view);
    assert!(
        !turned.is_empty() && !turned.ends_with("zoom 100 %"),
        "{turned}"
    );

    drag_line(&mut h, -200.0);
    let wide = line(&h);
    assert!(
        (wide.x - (usual.x - 200.0)).abs() < 1.0,
        "{usual:?} {wide:?}"
    );
    assert_eq!(value(&h, view), turned);
    snapshot(&mut h, "151-toggles-dragged");
    setup(&mut h, "Meshes & variants");
    h.run_steps(2);
    assert_eq!(line(&h), usual, "another page keeps the usual size");
    drop(h);

    // the next start has it too, and the arrow keys and a double-click change it
    let mut h = harness(app(dir.path()));
    h.set_size(vec2(1600.0, 900.0));
    h.run_steps(3);
    if h.state().state.project.is_none() {
        click(&mut h, "Example");
    }
    setup(&mut h, "Toggles");
    h.run_steps(3);
    assert!((line(&h).x - wide.x).abs() < 1.0);
    h.get(by().role(Role::Splitter).label(LINE)).focus();
    h.run_steps(2);
    for _ in 0..2 {
        h.key_press(egui::Key::ArrowRight);
        h.run_steps(2);
    }
    assert!((line(&h).x - (wide.x + 32.0)).abs() < 1.0);
    let at = line(&h);
    let now = h.ctx.input(|i| i.time);
    h.hover_at(at);
    h.step();
    for (n, pressed) in [true, false, true, false].into_iter().enumerate() {
        // the harness's own frames are too far apart for a double click
        h.input_mut().time = Some(now + 1.0 + 0.05 * n as f64);
        button(&mut h, at, pressed);
    }
    h.input_mut().time = None;
    h.run_steps(3);
    assert_eq!(line(&h), usual);
    assert!(!settings_file(&h).contains("previewShares"));
}

#[test]
fn a_small_window_keeps_room_for_the_content_and_the_preview() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Toggles");
    h.run_steps(2);
    let (left, right) = (234.0, 1100.0);
    drag_line(&mut h, -2000.0);
    let x = line(&h).x;
    assert!(x > left + 320.0 && x < left + 350.0, "{x}");
    // the share is clamped again when the window gets smaller, and back when it grows
    h.set_size(vec2(800.0, 760.0));
    h.run_steps(3);
    assert!(line(&h).x > left + 200.0 && line(&h).x < 800.0 - 200.0);
    h.set_size(vec2(right, 760.0));
    h.run_steps(3);
    assert_eq!(line(&h).x, x);
    h.state_mut().state.settings.preview_shares.clear();
    h.state_mut().state.save_settings();
    h.run_steps(2);
    drag_line(&mut h, 2000.0);
    let x = line(&h).x;
    assert!(x > right - 250.0 && x < right - 200.0, "{x}");
    // the rest of the page still takes the pointer beside the line
    let beside = pos2(x - 10.0, 300.0);
    h.hover_at(beside);
    h.run_steps(2);
    assert_ne!(
        h.output().platform_output.cursor_icon,
        egui::CursorIcon::ResizeHorizontal
    );
}

/// 1600 wide the pages' content fits beside a preview of the usual size; narrower it scrolls sideways.
#[test]
fn the_usual_size_leaves_the_content_its_room() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, _) = textures_project(dir.path());
    for (width, name) in [(1600.0, "1600"), (1100.0, "1100")] {
        h.set_size(vec2(width, 900.0));
        for (page, key) in [
            ("Toggles", "toggles"),
            ("Meshes & variants", "variants"),
            ("Textures", "textures"),
            ("Bones", "bones"),
        ] {
            setup(&mut h, page);
            h.run_steps(3);
            if page == "Toggles" {
                h.get_all(by().label("Jacket")).next().unwrap().click();
                h.run_steps(3);
            }
            snapshot(&mut h, &format!("151-{page}-{name}"));
            let (view, used) = crate::views::page::widths(&h.ctx, key).unwrap();
            assert_eq!(
                used < view + 1.0,
                width > 1500.0,
                "{page}: {used} in {view}"
            );
        }
    }
    // the resize cursor over the line
    let at = line(&h);
    h.hover_at(at);
    h.run_steps(2);
    let cursor = h.output().platform_output.cursor_icon;
    assert_eq!(cursor, egui::CursorIcon::ResizeHorizontal);
}
