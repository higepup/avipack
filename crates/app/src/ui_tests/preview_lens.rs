//! Task 152: the `[ Perspective | Orthographic ]` switch of the 3D previews.

use super::*;
use crate::views::ColliderHandle;
use avipack_core::model::wireframe::Lens;

/// Where the Bones preview drew `handle` of the first collider.
fn handle_at(h: &Harness<'_, AvipackApp>, handle: ColliderHandle) -> egui::Pos2 {
    h.state()
        .views
        .config
        .physbone_collider_handles()
        .into_iter()
        .find(|(i, x, _)| *i == 0 && *x == handle)
        .unwrap_or_else(|| panic!("no {handle:?} drawn"))
        .2
}

#[test]
fn the_lens_is_one_choice_for_every_preview_and_kept() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    h.set_size(egui::vec2(1920.0, 1040.0));
    setup(&mut h, "Bones");
    click(&mut h, "Add collider");
    pick(&mut h, "Choose…", "Head");
    h.run_steps(2);
    assert_eq!(h.state().state.settings.preview_lens, Lens::Perspective);

    for lens in [Lens::Perspective, Lens::Orthographic] {
        choose(&mut h, &format!("{lens:?}"), 0);
        h.run_steps(2);
        assert_eq!(h.state().state.settings.preview_lens, lens);
        snapshot(&mut h, &format!("lens-collider-{lens:?}"));
        // the collider's centre goes along with a dragged arrow by what the pointer moved
        let axis = (0..3)
            .map(ColliderHandle::Move)
            .find(|m| {
                h.state()
                    .views
                    .config
                    .physbone_collider_handles()
                    .iter()
                    .any(|(_, x, _)| x == m)
            })
            .expect("an arrow");
        for along in [40.0, -40.0] {
            let (centre, tip) = (handle_at(&h, ColliderHandle::Centre), handle_at(&h, axis));
            let by_ = (tip - centre).normalized() * along;
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            h.input_mut().events.push(egui::Event::PointerMoved(tip));
            h.step();
            h.input_mut().events.push(button(tip, true));
            h.step();
            for i in 1..=6 {
                let p = tip + by_ * (i as f32 / 6.0);
                h.input_mut().events.push(egui::Event::PointerMoved(p));
                h.step();
            }
            h.step();
            // before letting go: after it the view turns about the collider's new place
            let moved = handle_at(&h, ColliderHandle::Centre) - centre;
            h.input_mut().events.push(button(tip + by_, false));
            h.run_steps(4);
            assert!((moved - by_).length() < 1.5, "{lens:?}: {moved:?} {by_:?}");
        }
    }

    // another page's preview has the same choice, and so has the next start
    setup(&mut h, "Meshes & variants");
    h.run_steps(2);
    snapshot(&mut h, "lens-mesh-Orthographic");
    choose(&mut h, "Perspective", 0);
    assert_eq!(h.state().state.settings.preview_lens, Lens::Perspective);
    snapshot(&mut h, "lens-mesh-Perspective");
    choose(&mut h, "Orthographic", 0);
    drop(h);
    let app = app(dir.path());
    assert_eq!(app.state.settings.preview_lens, Lens::Orthographic);
}
