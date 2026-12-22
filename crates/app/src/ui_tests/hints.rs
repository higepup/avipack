//! Hover hints (task 146): lists and paragraphs drawn by the shared helper, inside the window at any size.

use avipack_i18n::Localizer;
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable, by};

use crate::widgets;

/// The hint `key` on an ⓘ in a window of `size`, hovered.
fn hovered(key: &str, size: [f32; 2]) -> Harness<'static> {
    let text = Localizer::new("en").tr(key);
    let label = widgets::plain_hint(&text);
    let mut h = Harness::builder().with_size(size).build_ui(move |ui| {
        // the app's font and sizes, from the next frame on
        if ui.ctx().cumulative_pass_nr() == 0 {
            crate::theme::Theme::default().apply(ui.ctx());
            return;
        }
        egui::Frame::central_panel(ui.style()).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            widgets::tip(ui, text.clone());
        });
    });
    h.run_steps(3);
    h.get_by_label(&label).hover();
    h.run_steps(40);
    if let Some(dir) = std::env::var_os("AVIPACK_UI_SNAPSHOTS") {
        std::fs::create_dir_all(&dir).unwrap();
        let name = format!("hint-{key}-{}.png", size[0]);
        let image = h.render().expect("render (wgpu)");
        image.save(std::path::Path::new(&dir).join(name)).unwrap();
    }
    h
}

/// Every line of the hint is shown on its own, inside the window.
fn assert_inside(key: &str, size: [f32; 2]) {
    let h = hovered(key, size);
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
    let text = widgets::plain_hint(&Localizer::new("en").tr(key));
    for line in text.lines() {
        let shown: Vec<_> = h
            .query_all(by().label_contains(line))
            .filter(|n| n.accesskit_node().value().as_deref() == Some(line))
            .map(|n| n.rect())
            .collect();
        assert!(!shown.is_empty(), "{key} at {size:?}: no line {line:?}");
        for r in shown {
            assert!(window.contains_rect(r), "{key} at {size:?}: {line:?} {r:?}");
        }
    }
}

#[test]
fn long_hints_stay_inside_the_window() {
    // the longest hint, and the ones with most lines
    for key in [
        "physbone-preview-hint",
        "mesh-preview-hint",
        "slot-place-hint",
        "standard-place-hint",
        "link-title-hint",
        "config-format-hint",
        "assets-hint",
    ] {
        assert_inside(key, [1100.0, 720.0]);
        // the smallest the app's window gets
        assert_inside(key, [480.0, 320.0]);
    }
}
