//! Lists in the user's own order moved with Up / Down (task 139, doc/ui/shell.md, lists), and the columns of the
//! Textures page's size table.

use avipack_core::config::ListOrder;

use super::*;

const NONE: egui::Modifiers = egui::Modifiers::NONE;

fn arrow(h: &mut Harness<'_, AvipackApp>, key: egui::Key) {
    h.key_press(key);
    h.run_steps(3);
}

fn up(h: &mut Harness<'_, AvipackApp>) {
    arrow(h, egui::Key::ArrowUp);
}

fn down(h: &mut Harness<'_, AvipackApp>) {
    arrow(h, egui::Key::ArrowDown);
}

/// The toggles' labels in the order the tree lists them, but the sample's guessed one.
fn toggles(h: &Harness<'_, AvipackApp>) -> Vec<String> {
    let c = saved_config(h);
    ListOrder::resolve(&c.list_order.toggles, c.toggles.len())
        .into_iter()
        .filter(|i| !c.toggles[*i].only_moves_key("Body", "Jacket_off"))
        .map(|i| c.toggles[i].label.clone())
        .collect()
}

fn row_click(h: &mut Harness<'_, AvipackApp>, label: &str, modifiers: egui::Modifiers) {
    h.get(by().label(label).role(Role::Button))
        .click_modifiers(modifiers);
    h.run_steps(3);
}

/// The Toggles part with `n` new toggles in the top menu, under the sample's guessed one (moved into a submenu, so
/// that the new ones are a level of their own).
fn with_toggles(dir: &Path, n: usize) -> Harness<'static, AvipackApp> {
    let mut h = derived_project(dir, &[]);
    read_inputs(&mut h);
    let mut c = saved_config(&h);
    for t in &mut c.toggles {
        t.menu = "Other".into();
    }
    h.state_mut().state.set_config(c);
    setup(&mut h, "Toggles");
    for _ in 0..n {
        tree_row(&mut h, "Example");
        click(&mut h, "Add toggle");
    }
    h
}

#[test]
fn up_and_down_move_the_picked_toggle() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = with_toggles(dir.path(), 3);
    assert_eq!(toggles(&h), ["Toggle", "Toggle 2", "Toggle 3"]);
    row_click(&mut h, "Toggle 2", NONE);
    up(&mut h);
    up(&mut h); // at the top already
    assert_eq!(toggles(&h), ["Toggle 2", "Toggle", "Toggle 3"]);

    // with the keyboard on the row: the row moves, the focus stays on it
    h.get(by().label("Toggle 2").role(Role::Button)).focus();
    h.run_steps(3);
    for _ in 0..3 {
        down(&mut h); // the last one is at the bottom already
        let row = h.get(by().label("Toggle 2").role(Role::Button));
        assert!(row.is_focused(), "the focus went elsewhere");
    }
    assert_eq!(toggles(&h), ["Toggle", "Toggle 3", "Toggle 2"]);
    up(&mut h);
    assert_eq!(toggles(&h), ["Toggle", "Toggle 2", "Toggle 3"]);

    // not while a text field has the keyboard
    h.get_all(by().role(Role::TextInput))
        .next()
        .expect("the name field")
        .focus();
    h.run_steps(3);
    up(&mut h);
    down(&mut h);
    down(&mut h);
    assert_eq!(toggles(&h), ["Toggle", "Toggle 2", "Toggle 3"]);
}

#[test]
fn toggles_picked_together_move_together() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = with_toggles(dir.path(), 4);
    row_click(&mut h, "Toggle 2", NONE);
    row_click(&mut h, "Toggle 4", egui::Modifiers::COMMAND);
    up(&mut h);
    assert_eq!(toggles(&h), ["Toggle 2", "Toggle", "Toggle 4", "Toggle 3"]);
    snapshot(&mut h, "139-toggles");
    // the first one stays at the top, the other never passes it
    up(&mut h);
    up(&mut h);
    assert_eq!(toggles(&h), ["Toggle 2", "Toggle 4", "Toggle", "Toggle 3"]);
    for _ in 0..3 {
        down(&mut h);
    }
    assert_eq!(toggles(&h), ["Toggle", "Toggle 3", "Toggle 2", "Toggle 4"]);
}

#[test]
fn a_moved_row_stays_in_view() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = with_toggles(dir.path(), 24);
    h.set_size(egui::vec2(1200.0, 420.0));
    row_click(&mut h, "Toggle", NONE);
    for _ in 0..23 {
        down(&mut h);
    }
    h.run_steps(30); // the scroll glides
    assert_eq!(toggles(&h).last().unwrap(), "Toggle");
    let row = rect_of(&h, "Toggle", Role::Button);
    assert!(row.min.y > 0.0 && row.max.y < 420.0, "{row:?}");
}

#[test]
fn a_dropdown_and_the_base_keep_the_arrow_keys_from_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Meshes & variants");
    click(&mut h, "Add variant");
    click(&mut h, "Add variant");
    let order = |h: &Harness<'_, AvipackApp>| saved_config(h).list_order.variants;
    up(&mut h);
    assert_eq!(order(&h), [1, 0]);
    row_click(&mut h, "Base", NONE);
    down(&mut h);
    assert_eq!(order(&h), [1, 0], "the Base stays first");

    // the project menu open: the keys are the menu's
    row_click(&mut h, "Variant 2", NONE);
    h.get(by().role(Role::ComboBox).value("Example")).click();
    h.run_steps(3);
    down(&mut h);
    assert_eq!(order(&h), [1, 0]);
    // closed with Escape its field has the keyboard, and Down opens it again
    arrow(&mut h, egui::Key::Escape);
    down(&mut h);
    assert_eq!(order(&h), [1, 0]);
    arrow(&mut h, egui::Key::Escape);
    row_click(&mut h, "Variant 2", NONE);
    down(&mut h);
    assert!(order(&h).is_empty(), "a row clicked: the list's again");
}

/// The size table: every row's checkbox under "Select all", and the thumbnails as large as the materials table's.
#[test]
fn the_texture_tables_line_up() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = sizes_project(dir.path());
    setup(&mut h, "Textures");
    h.set_size(egui::vec2(1600.0, 1200.0));
    h.run_steps(3);
    let all = rect_of(&h, "Select all", Role::CheckBox);
    for file in ["Skin_BaseColor.png", "Cloth_BaseColor.png"] {
        let row = rect_of(&h, file, Role::CheckBox);
        assert_eq!(row.min.x, all.min.x, "{file}");
    }
    // the result size centred under its header
    let head = rect_of(&h, "Result size", Role::Label);
    h.get_all(by().role(Role::Label).label_contains(" × "))
        .filter_map(|n| n.accesskit_node().bounding_box())
        .find(|r| ((r.x0 + r.x1) as f32 / 2.0 - head.center().x).abs() < 1.0)
        .expect("a size centred under Result size");
    snapshot(&mut h, "139-textures");
}
