//! Task 094: the Avatar Standards page sets its variables up in the Target column: a colour field with a picker,
//! a slot field, and a new slot placed in a preview window with move and rotate handles.

use super::*;
use crate::views::Handle;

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

/// Where the open placement window drew `handle`.
fn handle_at(h: &Harness<'_, AvipackApp>, handle: Handle) -> egui::Pos2 {
    h.state()
        .views
        .config
        .placement_handles()
        .into_iter()
        .find(|(x, _)| *x == handle)
        .unwrap_or_else(|| panic!("no {handle:?} drawn"))
        .1
}

/// The first custom space's first variable's new slot: position and rotation.
fn custom_slot(h: &Harness<'_, AvipackApp>) -> ([f32; 3], [f32; 3]) {
    match &saved_config(h).resonite.custom_spaces[0].variables[0].value {
        avipack_core::config::CustomValue::NewSlot {
            position, rotation, ..
        } => (*position, *rotation),
        other => panic!("not a new slot: {other:?}"),
    }
}

#[test]
fn standard_variables_are_set_up_in_the_target_column() {
    use avipack_core::config::{SlotRef, SlotTarget};
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    h.set_size(egui::vec2(1700.0, 1100.0));
    read_inputs(&mut h);
    setup(&mut h, "Avatar Standards");
    click_nth(&mut h, Role::Button, "Proposals", 0);

    // the proposals that can't be written say why; the colours and slots have their fields
    assert!(h.query_by_label("Avatar/Font.Display").is_some());
    assert!(h.query_by_label("Avatar/IsBooped").is_some());
    assert!(h.query_all_by_label("Booper").next().is_some());
    assert!(h.query_by_label("Color.Primary value picker").is_some());
    type_into(&mut h, "Color.Primary value", "#336699");
    let s = saved_config(&h).resonite.standard;
    assert_eq!(s.colors["Color.Primary"], "#336699");
    assert!(
        !s.colors.contains_key("Color.Secondary"),
        "unset stays unset"
    );

    // MenuToggles on a slot of the avatar, Booper on a new slot
    pick_nth(&mut h, "Not set", 1, "Systems slot");
    pick_nth(&mut h, "Not set", 0, "A new slot");
    let s = saved_config(&h).resonite.standard;
    assert_eq!(
        s.slots["MenuToggles"],
        SlotTarget::Slot {
            slot: SlotRef::Systems
        }
    );
    assert!(matches!(s.slots["Booper"], SlotTarget::NewSlot { .. }));

    // a custom space's new slot, placed in the preview
    click(&mut h, "Add a space");
    click(&mut h, "Add a variable");
    pick(&mut h, "Slot", "Slot (new)");
    assert_eq!(custom_slot(&h), ([0.0; 3], [0.0; 3]));
    click_nth(&mut h, Role::Button, "Place in preview", 1);
    h.run_steps(2);
    assert!(h.query_by_label("Placement of Variable").is_some());
    snapshot(&mut h, "standard-place-slot");

    // Move: drag the up arrow (Y) up: only Y changes
    let up = handle_at(&h, Handle::Move(1));
    drag_from(&mut h, up, egui::vec2(0.0, -40.0));
    let (position, rotation) = custom_slot(&h);
    assert!(position[1] > 0.01, "{position:?}");
    assert!(
        position[0].abs() < 1e-4 && position[2].abs() < 1e-4,
        "{position:?}"
    );
    assert_eq!(rotation, [0.0; 3]);

    // Rotate: drag the Y ring: only the Y angle changes
    choose(&mut h, "Rotate", 0);
    h.run_steps(1);
    let ring = handle_at(&h, Handle::Rotate(1));
    drag_from(&mut h, ring, egui::vec2(0.0, 30.0));
    let (moved, rotation) = custom_slot(&h);
    assert_eq!(moved, position, "turning keeps the position");
    assert!(rotation[1].abs() > 1.0, "{rotation:?}");
    assert!(rotation[0] == 0.0 && rotation[2] == 0.0, "{rotation:?}");

    // the numbers stay editable beside it; Done closes the window
    click(&mut h, "Done");
    assert!(h.query_by_label("Placement of Variable").is_none());
    assert!(h.state().views.config.placement_handles().is_empty());
}
