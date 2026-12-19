//! Task 119: the Bones preview's collider handles (move along the bone's axes, radius), in the collider's view and
//! in a chain's, one undo step a drag; the Colliders and Bone radius checkboxes.

use super::*;
use crate::views::ColliderHandle;

/// Presses at `from`, drags by `by_` in a few steps and lets go.
fn drag_from(h: &mut Harness<'_, AvipackApp>, from: egui::Pos2, by_: egui::Vec2) {
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.input_mut().events.push(egui::Event::PointerMoved(from));
    h.step();
    h.input_mut().events.push(button(from, true));
    h.step();
    for i in 1..=6 {
        let p = from + by_ * (i as f32 / 6.0);
        h.input_mut().events.push(egui::Event::PointerMoved(p));
        h.step();
    }
    h.input_mut().events.push(button(from + by_, false));
    h.step();
    h.run_steps(2);
}

/// Where the preview drew `handle` of the collider at config index `index`.
fn handle_at(
    h: &Harness<'_, AvipackApp>,
    index: usize,
    handle: ColliderHandle,
) -> Option<egui::Pos2> {
    h.state()
        .views
        .config
        .physbone_collider_handles()
        .into_iter()
        .find(|(i, x, _)| *i == index && *x == handle)
        .map(|(_, _, p)| p)
}

/// The collider's move arrow drawn longest on the screen, and the screen direction from its centre to its tip.
fn a_move_handle(h: &Harness<'_, AvipackApp>, index: usize) -> (egui::Pos2, egui::Vec2) {
    let centre = handle_at(h, index, ColliderHandle::Centre).expect("centre drawn");
    let tip = (0..3)
        .filter_map(|i| handle_at(h, index, ColliderHandle::Move(i)))
        .next()
        .expect("a move arrow drawn");
    (tip, (tip - centre).normalized())
}

fn collider(h: &Harness<'_, AvipackApp>, index: usize) -> avipack_core::config::PhysBoneCollider {
    saved_config(h).physbones.colliders[index].clone()
}

fn radius(c: &avipack_core::config::PhysBoneCollider) -> f32 {
    match c.shape {
        avipack_core::config::ColliderShape::Sphere { radius } => radius,
        avipack_core::config::ColliderShape::Capsule { radius, .. } => radius,
        avipack_core::config::ColliderShape::Plane => 0.0,
    }
}

fn undo(h: &mut Harness<'_, AvipackApp>) {
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(2);
}

#[test]
fn collider_handles_edit_the_collider_in_both_views() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    h.set_size(egui::vec2(1920.0, 1040.0));
    setup(&mut h, "Bones");
    h.run_steps(2);

    // a collider on the head: its handles are named
    click(&mut h, "Add collider");
    pick(&mut h, "Choose…", "Head");
    h.run_steps(2);
    for name in [
        "Edit Collider",
        "Move Collider along X",
        "Move Collider along Y",
        "Move Collider along Z",
        "Radius of Collider",
    ] {
        assert!(h.query_by_label(name).is_some(), "{name}");
    }
    snapshot(&mut h, "physbone-collider-gizmo");
    let start = collider(&h, 0);
    assert_eq!(start.offset, [0.0; 3]);

    // drag a move arrow outwards: the offset changes, the shape stays
    let (tip, dir_) = a_move_handle(&h, 0);
    drag_from(&mut h, tip, dir_ * 40.0);
    let moved = collider(&h, 0);
    assert_ne!(moved.offset, [0.0; 3], "{:?}", moved.offset);
    assert_eq!(moved.shape, start.shape);

    // drag the radius handle out: the radius grows, the offset stays
    let r = handle_at(&h, 0, ColliderHandle::Radius).expect("radius handle");
    drag_from(&mut h, r, egui::vec2(20.0, -20.0));
    let grown = collider(&h, 0);
    assert!(radius(&grown) > radius(&start) + 0.005, "{grown:?}");
    assert_eq!(grown.offset, moved.offset);

    // Ctrl+Z undoes one drag a step
    undo(&mut h);
    assert_eq!(collider(&h, 0), moved);
    undo(&mut h);
    assert_eq!(collider(&h, 0), start);

    // a chain's view: each of its colliders has a centre handle, the active one its arrows; a drag edits it
    click(&mut h, "Add collider");
    pick(&mut h, "Choose…", "Head");
    click(&mut h, "Hair_Root");
    checkbox_nth(&mut h, "Collider", 0);
    let second = saved_config(&h).physbones.colliders[1].name.clone();
    checkbox_nth(&mut h, &second, 0);
    assert_eq!(
        saved_config(&h).physbones.chains[0].colliders,
        ["Collider".to_owned(), second.clone()]
    );
    h.run_steps(2);
    assert!(handle_at(&h, 0, ColliderHandle::Centre).is_some());
    assert!(handle_at(&h, 1, ColliderHandle::Centre).is_some());
    assert!(
        handle_at(&h, 0, ColliderHandle::Radius).is_some(),
        "the first is active"
    );
    assert!(handle_at(&h, 1, ColliderHandle::Radius).is_none());
    // a drag on the first's arrow moves it (and moves it off the second, both on the head)
    let before = collider(&h, 0);
    let (tip, dir_) = a_move_handle(&h, 0);
    drag_from(&mut h, tip, dir_ * 60.0);
    assert_ne!(collider(&h, 0).offset, before.offset);
    undo(&mut h);
    assert_eq!(collider(&h, 0), before);
    drag_from(&mut h, tip, dir_ * 60.0);
    // a click on the second's centre makes it the active one
    let centre = handle_at(&h, 1, ColliderHandle::Centre).unwrap();
    let button = |pressed| egui::Event::PointerButton {
        pos: centre,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.input_mut().events.push(egui::Event::PointerMoved(centre));
    h.step();
    h.input_mut().events.push(button(true));
    h.step();
    h.input_mut().events.push(button(false));
    h.run_steps(3);
    assert!(
        handle_at(&h, 1, ColliderHandle::Radius).is_some(),
        "the second is active"
    );
    let r = handle_at(&h, 1, ColliderHandle::Radius).unwrap();
    let small = radius(&collider(&h, 1));
    drag_from(&mut h, r, egui::vec2(20.0, -20.0));
    assert!(radius(&collider(&h, 1)) > small + 0.005);
    undo(&mut h);
    assert!((radius(&collider(&h, 1)) - small).abs() < 1e-6);
    snapshot(&mut h, "physbone-chain-collider-gizmo");

    // Colliders off: no collider lines, no faint others, no handles; on again brings them back
    let edges = |h: &Harness<'_, AvipackApp>| h.state().views.config.physbone_preview_edges();
    let extra = |h: &Harness<'_, AvipackApp>| h.state().views.config.physbone_preview_extra_edges();
    assert!(edges(&h)[2] > 0);
    checkbox_nth(&mut h, "Colliders", 0);
    assert_eq!(edges(&h)[2], 0);
    assert_eq!(extra(&h)[0], 0);
    assert!(
        h.state()
            .views
            .config
            .physbone_collider_handles()
            .is_empty()
    );
    checkbox_nth(&mut h, "Colliders", 0);
    assert!(edges(&h)[2] > 0);

    // Bone radius: the chain's bones with their collision radius, on both platforms
    assert_eq!(extra(&h)[1], 0);
    checkbox_nth(&mut h, "Bone radius", 0);
    let vrchat = extra(&h)[1];
    assert!(vrchat > 0);
    snapshot(&mut h, "physbone-bone-radius");
    choose(&mut h, "Resonite", 0);
    h.run_steps(2);
    assert!(extra(&h)[1] > 0);
}
