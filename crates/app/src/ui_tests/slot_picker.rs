//! Tasks 127 and 145: one slot picker `[colour][slot] / [name]` wherever a new slot goes or variables are added: the boxes'
//! and custom spaces' "Add to", the standard's slot variables on a new slot, a custom variable's new slot and the
//! placement window. A new slot needs a name; the avatar root with no name gets a warning triangle.

use super::*;
use avipack_core::config::{CustomValue, Placement, SlotPick, SlotRef, SlotTarget};

const REQUIRED: &str = "A new slot needs a name: type it after the slash";
const ROOT_WARNING: &str = "Avatar Root is not recommended as a target";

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

/// Whether the colour square labelled `label` can be used.
fn colour_enabled(h: &Harness<'_, AvipackApp>, label: &str) -> bool {
    let square = h.get(by().role(Role::ColorWell).label(label));
    !square.accesskit_node().is_disabled()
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

    // a box's new slot (the default, Variables under the root): colour, slot and name; the name is required
    let path = "Add to: Meshes slot name";
    assert!(colour_enabled(&h, "Add to: Meshes colour"));
    assert!(
        h.query_all(by().role(Role::ComboBox).value("Avatar root"))
            .next()
            .is_some()
    );
    assert!(!has(&h, REQUIRED) && !has(&h, ROOT_WARNING));
    clear(&mut h, path);
    assert!(has(&h, REQUIRED), "an empty name is an error on the field");
    assert!(has(&h, ROOT_WARNING));
    assert!(!colour_enabled(&h, "Add to: Meshes colour"));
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

    // a target (a slot of the avatar) starts named too; the bare avatar root gets the triangle and no colour
    let last = h
        .query_all(by().role(Role::ComboBox).value("New slot"))
        .count()
        - 1;
    pick_nth(&mut h, "New slot", last, "A slot of the avatar");
    assert_eq!(
        standard(&h).placement["proposals"],
        Placement::Slot(SlotPick::root("Variables"))
    );
    assert!(!has(&h, ROOT_WARNING));
    let name = "Add to: Proposals slot name";
    let field = |h: &Harness<'_, AvipackApp>| h.get(by().role(Role::TextInput).label(name)).rect();
    let before = field(&h);
    clear(&mut h, name);
    type_into(&mut h, name, " / ");
    assert!(has(&h, ROOT_WARNING), "only spaces and slashes are no name");
    assert!(!has(&h, REQUIRED), "a target may be the slot itself");
    assert!(!colour_enabled(&h, "Add to: Proposals colour"));
    assert_eq!(field(&h), before, "nothing moves");
    snapshot(&mut h, "slot-picker-wide");
    // in a narrow window the row still ends in view
    for width in [900.0, 640.0, 480.0] {
        h.set_size(egui::vec2(width, 1400.0));
        h.run_steps(3);
        let right = h.get_by_label(ROOT_WARNING).rect().right();
        assert!(right < width - 20.0, "{right} in a window of {width}");
        snapshot(&mut h, &format!("slot-picker-{width}"));
    }
    h.set_size(egui::vec2(1700.0, 1400.0));
    h.run_steps(3);
    clear(&mut h, name);
    let last = h
        .query_all(by().role(Role::ComboBox).value("Avatar root"))
        .count()
        - 1;
    pick_nth(&mut h, "Avatar root", last, "Systems slot");
    assert!(!has(&h, ROOT_WARNING), "another slot itself is fine");
    pick(&mut h, "Systems slot", "Avatar root");
    type_into(&mut h, name, "Boxes");
    assert!(!has(&h, ROOT_WARNING));
    assert!(colour_enabled(&h, "Add to: Proposals colour"));
    assert_eq!(
        standard(&h).placement["proposals"],
        Placement::Slot(SlotPick::root("Boxes"))
    );

    // the standard's slot variable on a new slot: named after the variable, the name required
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
    clear(&mut h, "Booper slot name");
    assert!(has(&h, REQUIRED));
    type_into(&mut h, "Booper slot name", "Nose");
    assert!(!has(&h, REQUIRED));

    // a custom space: its "Add to" and a variable's new slot, named after the variable
    click(&mut h, "Add a space");
    assert!(has(&h, "Add to: AvatarExt slot name"));
    click(&mut h, "Add a variable");
    // even while the variable has no name its new slot starts with one
    clear(&mut h, "Variable name");
    pick(&mut h, "Slot", "Slot (new)");
    type_into(&mut h, "Variable name", "Variable");
    match &saved_config(&h).resonite.custom_spaces[0].variables[0].value {
        CustomValue::NewSlot { slot, suffix, .. } => {
            assert_eq!((slot, suffix.as_str()), (&SlotRef::Root, "Variable"));
        }
        other => panic!("not a new slot: {other:?}"),
    }
    assert!(has(&h, "Variable colour"));
    assert_eq!(h.query_all_by_label("Variable slot name").count(), 1);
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
    assert_eq!(h.query_all_by_label("Variable slot name").count(), 2);
}

/// Opens the colour popup of the first colour square labelled `label`.
fn open_colour(h: &mut Harness<'_, AvipackApp>, label: &str) {
    click_nth(h, Role::ColorWell, label, 0);
    h.run_steps(2);
}

/// Task 144: a swatch of Resonite's named colours stores its name for a slot (it goes in the name's tag) and its hex
/// for any other colour.
#[test]
fn named_colours_are_picked_from_the_popup() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    h.set_size(egui::vec2(1700.0, 1400.0));
    // egui's free picker has a clipboard glyph: from the system's fonts in the app, a box here
    h.ctx
        .set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    read_inputs(&mut h);
    setup(&mut h, "Avatar Standards");
    for part in ["The wearer", "Bones", "Body parts", "Meshes", "Proposals"] {
        open_part(&mut h, part);
    }
    let colour = |h: &Harness<'_, AvipackApp>, context: &str| match &saved_config(h)
        .resonite
        .standard
        .placement[context]
    {
        Placement::NewSlot(p) => p.color.clone(),
        other => panic!("not a new slot: {other:?}"),
    };

    type_into(&mut h, "Add to: Meshes slot name", " Group/Meshes");
    open_colour(&mut h, "Add to: Meshes colour");
    assert_eq!(
        h.query_all(
            by().role(Role::RadioButton)
                .predicate(|n| { n.label().is_some_and(|l| l.contains(" #")) })
        )
        .count(),
        avipack_core::colors::NAMED_COLORS.len()
    );
    click(&mut h, "hero.cyan #61d1fa");
    assert_eq!(colour(&h, "renderers").as_deref(), Some("hero.cyan"));
    // the free picker beside it does not turn the name into hex by itself
    h.run_steps(4);
    // by keyboard
    h.get_by_label("purple #8000ff").focus();
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(colour(&h, "renderers").as_deref(), Some("purple"));
    snapshot(&mut h, "colour-popup-slot");
    click(&mut h, "No colour");
    h.run_steps(2);
    assert!(h.query_by_label("purple #8000ff").is_none(), "closed");

    type_into(&mut h, "Add to: The wearer slot name", "/Name");
    // a very dark one keeps its colour, on a light backing
    for (label, swatch) in [
        ("Add to: The wearer colour", "hero.orange #e69e50"),
        ("Add to: Body parts colour", "dark.red #1a1318"),
        ("Add to: Bones colour", "blue #0000ff"),
    ] {
        open_colour(&mut h, label);
        click(&mut h, swatch);
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
    }
    assert_eq!(colour(&h, "bodyNodes").as_deref(), Some("dark.red"));
    snapshot(&mut h, "colour-slot-names");

    // the placement window's title and path
    pick_nth(&mut h, "Not set", 0, "New slot");
    open_colour(&mut h, "Booper colour");
    click(&mut h, "pink #ff0080");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    click_nth(&mut h, Role::Button, "Place in preview", 0);
    h.run_steps(2);
    snapshot(&mut h, "colour-placement-window");
    click(&mut h, "Done");

    // a colour value gets the hex, also the menu's, which Unity gets too
    open_colour(&mut h, "Color.Primary value picker");
    click(&mut h, "orange #ff8000");
    h.run_steps(2);
    snapshot(&mut h, "colour-popup-value");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_eq!(
        saved_config(&h).resonite.standard.colors["Color.Primary"],
        "#ff8000"
    );
    setup(&mut h, "Toggles");
    open_colour(&mut h, "Pick a colour");
    click(&mut h, "purple #8000ff");
    h.run_steps(2);
    snapshot(&mut h, "colour-popup-menu");
    assert_eq!(saved_config(&h).menu.top.color, "#8000ff");
}
