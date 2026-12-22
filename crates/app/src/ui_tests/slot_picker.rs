//! Task 127: one slot picker `[colour][slot] / [path]` wherever a new slot goes or variables are added: the boxes'
//! and custom spaces' "Add to", the standard's slot variables on a new slot, a custom variable's new slot and the
//! placement window. A new slot needs a path; a target that is the avatar root gets a note.

use super::*;
use avipack_core::config::{CustomValue, Placement, SlotPick, SlotRef, SlotTarget};

const REQUIRED: &str = "A new slot needs a name: type it after the slash";
const ROOT_NOTE: &str =
    "Components are better not added to the avatar root: pick a slot or type a path below it";

/// Empties the text field labelled `label`.
fn clear(h: &mut Harness<'_, AvipackApp>, label: &str) {
    h.get(by().role(Role::TextInput).label(label)).focus();
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.key_press(egui::Key::Backspace);
    h.run_steps(2);
}

fn has(h: &Harness<'_, AvipackApp>, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

#[test]
fn slot_pickers_place_new_slots_and_targets() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    h.set_size(egui::vec2(1700.0, 1400.0));
    read_inputs(&mut h);
    setup(&mut h, "Avatar Standards");
    open_part(&mut h, "Meshes");
    open_part(&mut h, "Proposals");
    let standard = |h: &Harness<'_, AvipackApp>| saved_config(h).resonite.standard;

    // a box's new slot (the default, Variables under the root): colour, slot and path; the path is required
    let path = "Add to: Meshes path";
    assert!(
        has(&h, "Add to: Meshes colour"),
        "a new slot has its colour"
    );
    assert!(
        h.query_all(by().role(Role::ComboBox).value("Avatar root"))
            .next()
            .is_some()
    );
    assert!(!has(&h, REQUIRED));
    clear(&mut h, path);
    assert!(has(&h, REQUIRED), "an empty path is an error on the field");
    assert_eq!(
        standard(&h).placement["renderers"],
        Placement::NewSlot(SlotPick::root(""))
    );
    type_into(&mut h, path, "Systems Group/Meshes");
    assert!(!has(&h, REQUIRED));
    assert_eq!(
        standard(&h).placement["renderers"],
        Placement::NewSlot(SlotPick::root("Systems Group/Meshes"))
    );
    // no colour yet (egui's colour picker opens from the square; its copy button's glyph is not in the test fonts)
    assert!(
        h.query_all(
            by().role(Role::ColorWell)
                .label("Add to: Meshes colour")
                .value("No colour")
        )
        .next()
        .is_some()
    );

    // a target (a slot of the avatar): the avatar root gets a note and no colour; a path below it does
    let last = h
        .query_all(by().role(Role::ComboBox).value("New slot"))
        .count()
        - 1;
    pick_nth(&mut h, "New slot", last, "A slot of the avatar");
    assert_eq!(
        standard(&h).placement["proposals"],
        Placement::Slot(SlotPick::default())
    );
    assert!(has(&h, ROOT_NOTE));
    assert!(!has(&h, "Add to: Proposals colour"));
    type_into(&mut h, "Add to: Proposals path", "Boxes");
    assert!(!has(&h, ROOT_NOTE));
    assert!(has(&h, "Add to: Proposals colour"));
    assert_eq!(
        standard(&h).placement["proposals"],
        Placement::Slot(SlotPick::root("Boxes"))
    );

    // the standard's slot variable on a new slot: named after the variable, the path required
    pick_nth(&mut h, "Not set", 0, "New slot");
    assert_eq!(
        standard(&h).slots["Booper"],
        SlotTarget::NewSlot {
            slot: SlotRef::Root,
            suffix: "Booper".into(),
            color: None,
            position: [0.0; 3],
            rotation: [0.0; 3],
        }
    );
    assert!(has(&h, "Booper colour"));
    clear(&mut h, "Booper path");
    assert!(has(&h, REQUIRED));
    type_into(&mut h, "Booper path", "Nose");
    assert!(!has(&h, REQUIRED));

    // a custom space: its "Add to" and a variable's new slot, named after the variable
    click(&mut h, "Add a space");
    assert!(has(&h, "Add to: AvatarExt path"));
    click(&mut h, "Add a variable");
    pick(&mut h, "Slot", "Slot (new)");
    match &saved_config(&h).resonite.custom_spaces[0].variables[0].value {
        CustomValue::NewSlot { slot, suffix, .. } => {
            assert_eq!((slot, suffix.as_str()), (&SlotRef::Root, "Variable"));
        }
        other => panic!("not a new slot: {other:?}"),
    }
    assert!(has(&h, "Variable colour"));
    assert_eq!(h.query_all_by_label("Variable path").count(), 1);
    click(&mut h, "Add a variable");
    open_part(&mut h, "All");
    snapshot(&mut h, "custom-space-variables");
    // the placement window edits it with the same picker
    let n = h
        .query_all(by().label("Place in preview").role(Role::Button))
        .count();
    click_nth(&mut h, Role::Button, "Place in preview", n - 1);
    h.run_steps(2);
    assert!(h.query_by_label("Placement of Variable").is_some());
    assert_eq!(h.query_all_by_label("Variable path").count(), 2);
}
