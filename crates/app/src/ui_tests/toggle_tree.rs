//! The toggles' menu tree as a file tree (tasks 068, 069, 070): icons and `(n)` counts with no `▸` on the picked
//! row, the right-click menu, Ctrl+C / V / D, Delete, undo and redo, drag and drop, and the colour formats.

use super::*;

/// The toggles as `(label, menu)`, on each level in the order the tree lists them, but the sample's guessed toggle on the shape key
/// `Jacket_off`.
fn toggles(h: &Harness<'_, AvipackApp>) -> Vec<(String, String)> {
    let c = saved_config(h);
    c.toggle_order()
        .into_iter()
        .filter(|i| !c.toggles[*i].only_moves_key("Body", "Jacket_off"))
        .map(|i| (c.toggles[i].label.clone(), c.toggles[i].menu.clone()))
        .collect()
}

fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
    v.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

/// The stored submenu paths.
fn submenus(h: &Harness<'_, AvipackApp>) -> Vec<String> {
    saved_config(h)
        .menu
        .submenus
        .iter()
        .map(|s| s.path.clone())
        .collect()
}

/// A Toggles part with nothing but the sample's guessed toggle.
fn toggles_part(dir: &Path) -> Harness<'static, AvipackApp> {
    let mut h = derived_project(dir, &[]);
    read_inputs(&mut h);
    setup(&mut h, "Toggles");
    h
}

fn keys(h: &mut Harness<'_, AvipackApp>, modifiers: egui::Modifiers, key: egui::Key) {
    h.key_press_modifiers(modifiers, key);
    h.run_steps(2);
}

const CMD: egui::Modifiers = egui::Modifiers::COMMAND;

/// Every text drawn in the last frame with where it was drawn.
fn texts(h: &Harness<'_, AvipackApp>) -> Vec<(egui::Pos2, String)> {
    fn walk(s: &egui::Shape, out: &mut Vec<(egui::Pos2, String)>) {
        match s {
            egui::Shape::Text(t) => out.push((t.pos, t.galley.text().to_owned())),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for c in &h.output().shapes {
        walk(&c.shape, &mut out);
    }
    out
}

/// The `(n)` a tree row shows after its name (its accessible value).
fn count_of(h: &Harness<'_, AvipackApp>, row: &str) -> Option<String> {
    h.get(by().label(row).role(Role::Button))
        .accesskit_node()
        .value()
        .map(|v| v.to_string())
}

/// Task 068: a submenu row says `(n)` after its name, and the picked row has no `▸` (only a closed submenu has).
#[test]
fn tree_rows_count_their_entries_and_mark_no_pick_with_an_arrow() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    assert_eq!(count_of(&h, "Outfit").as_deref(), Some("(1)"));
    click(&mut h, "New submenu");
    assert_eq!(count_of(&h, "Submenu").as_deref(), Some("(0)"));
    click(&mut h, "Add toggle");
    assert_eq!(count_of(&h, "Submenu").as_deref(), Some("(1)"));
    assert!(texts(&h).iter().any(|(_, t)| t == "Submenu (1)"));
    assert!(
        !texts(&h)
            .iter()
            .any(|(_, t)| t == "1 entry" || t == "0 entries")
    );
    snapshot(&mut h, "068-tree-icons-counts");

    // The tree: from the top row down to the last row, a little left of the rows for the arrows.
    let names = ["Example", "Outfit", "Jacket", "Submenu", "Toggle"];
    let rects: Vec<egui::Rect> = names.iter().map(|n| rect_of(&h, n, Role::Button)).collect();
    let tree = rects
        .iter()
        .fold(rects[0], |a, r| a.union(*r))
        .expand2(egui::vec2(30.0, 0.0));
    let arrows = |h: &Harness<'_, AvipackApp>| {
        texts(h)
            .into_iter()
            .filter(|(p, t)| t.contains('▸') && tree.contains(*p))
            .count()
    };
    // The toggle and then the submenu picked: no arrow anywhere in the tree (every submenu is open).
    tree_row(&mut h, "Toggle");
    assert_eq!(arrows(&h), 0, "a picked toggle row shows ▸");
    tree_row(&mut h, "Submenu");
    assert_eq!(arrows(&h), 0, "a picked submenu row shows ▸");
    // A closed submenu has its arrow (the check above sees it).
    click(&mut h, "Close Outfit");
    assert_eq!(arrows(&h), 1);
}

/// Task 069: the keys copy, paste, duplicate, delete, undo and redo; paste goes right after the picked entry, and no
/// key acts on the tree while a text field has the keyboard. Typing in one field is one undo step.
#[test]
fn tree_shortcuts_paste_duplicate_undo_redo() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    click(&mut h, "Add toggle");
    click(&mut h, "Add toggle");
    tree_row(&mut h, "Toggle");
    keys(&mut h, CMD, egui::Key::C);
    keys(&mut h, CMD, egui::Key::V);
    // Right after the picked toggle, numbered.
    let three = pairs(&[("Toggle", ""), ("Toggle 3", ""), ("Toggle 2", "")]);
    assert_eq!(toggles(&h), three);
    // Duplicate the pasted one (picked): right after it, named from the base name.
    keys(&mut h, CMD, egui::Key::D);
    let four = pairs(&[
        ("Toggle", ""),
        ("Toggle 3", ""),
        ("Toggle 4", ""),
        ("Toggle 2", ""),
    ]);
    assert_eq!(toggles(&h), four);

    // Undo twice, redo with Ctrl+Shift+Z and Ctrl+Y.
    keys(&mut h, CMD, egui::Key::Z);
    assert_eq!(toggles(&h), three);
    keys(&mut h, CMD, egui::Key::Z);
    assert_eq!(toggles(&h), pairs(&[("Toggle", ""), ("Toggle 2", "")]));
    keys(&mut h, CMD | egui::Modifiers::SHIFT, egui::Key::Z);
    assert_eq!(toggles(&h), three);
    keys(&mut h, CMD, egui::Key::Y);
    assert_eq!(toggles(&h), four);
    // Nothing left to redo.
    keys(&mut h, CMD, egui::Key::Y);
    assert_eq!(toggles(&h), four);

    // Delete asks; Enter deletes; Ctrl+Z brings it back.
    tree_row(&mut h, "Toggle 4");
    h.key_press(egui::Key::Delete);
    h.run_steps(2);
    assert!(h.query_by_label("Delete Toggle 4?").is_some());
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(toggles(&h), three);
    keys(&mut h, CMD, egui::Key::Z);
    assert_eq!(toggles(&h), four);

    // While the label field has the keyboard the keys are the field's.
    tree_row(&mut h, "Toggle");
    h.key_press(egui::Key::F2);
    h.run_steps(2);
    keys(&mut h, CMD, egui::Key::D);
    keys(&mut h, CMD, egui::Key::V);
    assert_eq!(toggles(&h), four);
    // Typing is one undo step.
    for ch in ["H", "a", "t"] {
        h.input_mut().events.push(egui::Event::Text(ch.into()));
        h.run_steps(1);
    }
    h.run_steps(1);
    assert_eq!(toggles(&h)[0].0, "ToggleHat");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    keys(&mut h, CMD, egui::Key::Z);
    assert_eq!(toggles(&h), four);

    // Looking at another part keeps the history: the redone delete is undone next.
    setup(&mut h, "Shape keys");
    setup(&mut h, "Toggles");
    keys(&mut h, CMD, egui::Key::Z);
    assert_eq!(toggles(&h), three);
    // A change made elsewhere starts it again.
    let mut c = saved_config(&h);
    c.toggles[1].label = "Elsewhere".into(); // after the guessed Jacket
    h.state_mut().state.set_config(c);
    h.run_steps(2);
    keys(&mut h, CMD, egui::Key::Z);
    assert_eq!(toggles(&h)[0].0, "Elsewhere");
    assert_eq!(toggles(&h).len(), 3);
}

/// Task 069: paste into the picked submenu, from the system clipboard's text too; the right-click menu's commands
/// (with Copy greyed on the top menu) and duplicating a submenu with what is in it.
#[test]
fn tree_paste_places_and_the_right_click_menu() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    click(&mut h, "Add toggle");
    click(&mut h, "New submenu");
    assert_eq!(submenus(&h), ["Submenu"]);
    // Copy the toggle, paste with the submenu picked: into it.
    tree_row(&mut h, "Toggle");
    // One event, so the frame that copies is the last one run (kittest runs a frame per queued event).
    h.event(egui::Event::Key {
        key: egui::Key::C,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: CMD,
    });
    h.run_steps(1);
    let copied = h
        .output()
        .platform_output
        .commands
        .iter()
        .find_map(|c| match c {
            egui::OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        })
        .expect("the copy is on the clipboard as text");
    h.run_steps(1);
    tree_row(&mut h, "Submenu");
    keys(&mut h, CMD, egui::Key::V);
    assert_eq!(
        toggles(&h),
        pairs(&[("Toggle", ""), ("Toggle 2", "Submenu")])
    );
    // The clipboard's text pasted (as the window sends Ctrl+V), with the top menu picked: on the top.
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    h.event(egui::Event::Paste(copied));
    h.run_steps(2);
    assert_eq!(toggles(&h).last().unwrap(), &("Toggle 3".into(), "".into()));
    // Other text pasted is no menu entry: what was copied here is pasted.
    tree_row(&mut h, "Submenu");
    h.event(egui::Event::Paste("hello".into()));
    h.run_steps(2);
    assert_eq!(
        toggles(&h).last().unwrap(),
        &("Toggle 4".into(), "Submenu".into())
    );

    // Right-click the submenu: Duplicate copies it with its toggles, next to it.
    h.get(by().label("Submenu").role(Role::Button))
        .click_secondary();
    h.run_steps(2);
    for item in [
        "Copy",
        "Paste",
        "Duplicate",
        "Delete",
        "New submenu",
        "Add toggle",
    ] {
        assert!(
            h.query(by().label(item).role(Role::MenuItem)).is_some(),
            "no {item} in the menu"
        );
    }
    snapshot(&mut h, "069-right-click-menu");
    h.get(by().label("Duplicate").role(Role::MenuItem)).click();
    h.run_steps(2);
    assert_eq!(submenus(&h), ["Submenu", "Submenu 2"]);
    let in_copy: Vec<_> = toggles(&h)
        .into_iter()
        .filter(|(_, m)| m == "Submenu 2")
        .map(|(l, _)| l)
        .collect();
    assert_eq!(in_copy, ["Toggle 5", "Toggle 6"]);

    // On the top menu Copy, Duplicate and Delete are greyed; Add toggle works.
    h.get(by().label("Example").role(Role::Button))
        .click_secondary();
    h.run_steps(2);
    for item in ["Copy", "Duplicate", "Delete"] {
        assert!(
            h.get(by().label(item).role(Role::MenuItem))
                .accesskit_node()
                .is_disabled(),
            "{item} is not greyed on the top menu"
        );
    }
    h.get(by().label("Add toggle").role(Role::MenuItem)).click();
    h.run_steps(2);
    assert_eq!(toggles(&h).last().unwrap(), &("Toggle 7".into(), "".into()));
}

/// Presses at `from`, drags through a point in between to `to` (one frame each) and lets go there.
fn drag_row(h: &mut Harness<'_, AvipackApp>, from: egui::Pos2, to: egui::Pos2) {
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    for p in [from + egui::vec2(0.0, 8.0), from.lerp(to, 0.5), to] {
        h.hover_at(p);
        h.run_steps(1);
    }
    h.drop_at(to);
    h.run_steps(2);
}

/// Task 069: rows dragged before and after other rows, into a submenu, out to the top menu; a submenu dragged into
/// another; undone in one step.
#[test]
fn tree_rows_are_dragged() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    for _ in 0..3 {
        tree_row(&mut h, "Example");
        click(&mut h, "Add toggle");
    }
    tree_row(&mut h, "Example");
    click(&mut h, "New submenu");
    tree_row(&mut h, "Example");
    click(&mut h, "New submenu");
    assert_eq!(submenus(&h), ["Submenu", "Submenu 2"]);
    let row = |h: &Harness<'_, AvipackApp>, label: &str| rect_of(h, label, Role::Button);

    // Toggle 3 onto the upper half of Toggle: before it.
    let to = row(&h, "Toggle").center_top() + egui::vec2(0.0, 2.0);
    let from = row(&h, "Toggle 3").center();
    drag_row(&mut h, from, to);
    assert_eq!(
        toggles(&h),
        pairs(&[("Toggle 3", ""), ("Toggle", ""), ("Toggle 2", "")])
    );
    // Toggle onto the lower half of Toggle 2: after it.
    let to = row(&h, "Toggle 2").center_bottom() - egui::vec2(0.0, 2.0);
    let from = row(&h, "Toggle").center();
    drag_row(&mut h, from, to);
    assert_eq!(
        toggles(&h),
        pairs(&[("Toggle 3", ""), ("Toggle 2", ""), ("Toggle", "")])
    );
    // Toggle into Submenu (the row's middle).
    let r = row(&h, "Submenu");
    let from = row(&h, "Toggle").center();
    let to = r.center();
    drag_row(&mut h, from, to);
    assert_eq!(toggles(&h)[2], ("Toggle".into(), "Submenu".into()));
    snapshot(&mut h, "069-dragged-into");
    // Out again onto the top menu.
    let from = row(&h, "Toggle").center();
    let to = row(&h, "Example").center();
    drag_row(&mut h, from, to);
    assert_eq!(toggles(&h)[2], ("Toggle".into(), "".into()));
    // Submenu 2 into Submenu; not Submenu into its own child.
    let r = row(&h, "Submenu");
    let from = row(&h, "Submenu 2").center();
    let to = r.center();
    drag_row(&mut h, from, to);
    assert_eq!(submenus(&h), ["Submenu", "Submenu/Submenu 2"]);
    let r = row(&h, "Submenu 2");
    let from = row(&h, "Submenu").center();
    let to = r.center();
    drag_row(&mut h, from, to);
    assert_eq!(submenus(&h), ["Submenu", "Submenu/Submenu 2"]);
    // One drag is one undo step.
    keys(&mut h, CMD, egui::Key::Z);
    assert_eq!(submenus(&h), ["Submenu", "Submenu 2"]);
}

/// Task 168: a submenu is dragged between the toggles and before the first one, a toggle after an open submenu (below
/// what is in it), and Up / Down move the picked submenu past the toggles.
#[test]
fn a_submenu_stands_anywhere_among_the_toggles() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    for _ in 0..4 {
        tree_row(&mut h, "Example");
        click(&mut h, "Add toggle");
    }
    tree_row(&mut h, "Example");
    click(&mut h, "New submenu");
    let row = |h: &Harness<'_, AvipackApp>, label: &str| rect_of(h, label, Role::Button);
    let to = row(&h, "Submenu").center();
    let from = row(&h, "Toggle 4").center();
    drag_row(&mut h, from, to);
    let shown = |h: &Harness<'_, AvipackApp>| -> Vec<&'static str> {
        let mut rows: Vec<_> = ["Toggle", "Toggle 2", "Toggle 3", "Toggle 4", "Submenu"]
            .map(|l| (row(h, l).top(), l))
            .to_vec();
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        rows.into_iter().map(|(_, l)| l).collect()
    };
    let start = ["Toggle", "Toggle 2", "Toggle 3", "Submenu", "Toggle 4"];
    assert_eq!(shown(&h), start);

    // the submenu onto the upper half of Toggle 2, seen on the way
    let from = row(&h, "Submenu").center();
    let to = row(&h, "Toggle 2").center_top() + egui::vec2(0.0, 2.0);
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    for p in [from.lerp(to, 0.5), to] {
        h.hover_at(p);
        h.run_steps(1);
    }
    snapshot(&mut h, "168-dragging");
    h.drop_at(to);
    h.run_steps(2);
    let between = ["Toggle", "Submenu", "Toggle 4", "Toggle 2", "Toggle 3"];
    assert_eq!(shown(&h), between);
    snapshot(&mut h, "168-between");

    // a toggle after the open submenu: the lower edge of its row, the line below what is in it
    let from = row(&h, "Toggle").center();
    let to = row(&h, "Submenu").center_bottom() - egui::vec2(0.0, 1.0);
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    for p in [from.lerp(to, 0.5), to] {
        h.hover_at(p);
        h.run_steps(1);
    }
    snapshot(&mut h, "168-dragging-after-open");
    h.drop_at(to);
    h.run_steps(2);
    assert_eq!(
        shown(&h),
        ["Submenu", "Toggle 4", "Toggle", "Toggle 2", "Toggle 3"]
    );
    assert_eq!(toggles(&h)[0], ("Toggle".into(), "".into()));
    keys(&mut h, CMD, egui::Key::Z);
    assert_eq!(shown(&h), between);

    // with the keys: up past the first toggle, the guessed Jacket's submenu stays where it is
    tree_row(&mut h, "Submenu");
    keys(&mut h, egui::Modifiers::NONE, egui::Key::ArrowUp);
    keys(&mut h, egui::Modifiers::NONE, egui::Key::ArrowUp);
    assert_eq!(shown(&h)[..3], ["Submenu", "Toggle 4", "Toggle"]);
    for _ in 0..3 {
        keys(&mut h, egui::Modifiers::NONE, egui::Key::ArrowDown);
    }
    assert_eq!(shown(&h), start);
}

/// Puts the keyboard in the field labelled `label` with all its text selected.
fn select_all(h: &mut Harness<'_, AvipackApp>, label: &str) {
    h.get(by().role(Role::TextInput).label(label)).focus();
    h.run_steps(1);
    h.key_press_modifiers(CMD, egui::Key::A);
    h.run_steps(1);
}

/// Task 070: the colour field takes HEX with or without `#` (also `#rgb`), RGB and HSV; the placeholder shows the
/// chosen format, and `avatar.json` keeps `#rrggbb`.
#[test]
fn menu_colour_formats() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    let color = |h: &Harness<'_, AvipackApp>| saved_config(h).menu.top.color;
    let field = |h: &Harness<'_, AvipackApp>| {
        h.get(by().role(Role::TextInput).label("Colour"))
            .accesskit_node()
            .value()
            .map(|v| v.to_string())
            .unwrap_or_default()
    };
    let shown = |h: &Harness<'_, AvipackApp>, t: &str| texts(h).iter().any(|(_, x)| x == t);
    assert!(shown(&h, "#rrggbb"), "the HEX placeholder");

    type_into(&mut h, "Colour", "a259f0");
    assert_eq!(color(&h), "#a259f0", "hex without #");
    retype(&mut h, "Colour", "#FF8800");
    assert_eq!(color(&h), "#ff8800", "hex with #");
    retype(&mut h, "Colour", "#3c6");
    assert_eq!(color(&h), "#33cc66", "short hex");

    // RGB: the field shows the colour that way, and reads it.
    choose(&mut h, "RGB", 0);
    assert_eq!(field(&h), "51, 204, 102");
    retype(&mut h, "Colour", "255, 136, 0");
    assert_eq!(color(&h), "#ff8800");
    // Text that is no colour says how to write it (while typed) and keeps the colour.
    select_all(&mut h, "Colour");
    h.get(by().role(Role::TextInput).label("Colour"))
        .type_text("300, 1, 2");
    h.run_steps(2);
    assert!(
        h.query_by_label("Write the colour as r, g, b from 0 to 255, e.g. 162, 89, 240.")
            .is_some()
    );
    assert_eq!(color(&h), "#ff8800");
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(field(&h), "255, 136, 0", "left: the stored colour again");

    // HSV.
    choose(&mut h, "HSV", 0);
    retype(&mut h, "Colour", "240, 100%, 50%");
    assert_eq!(color(&h), "#000080");
    // Emptied: the default colour, the placeholder in the chosen format.
    select_all(&mut h, "Colour");
    h.key_press(egui::Key::Backspace);
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(color(&h), "");
    assert!(shown(&h, "h, s%, v%"), "the HSV placeholder");
    choose(&mut h, "RGB", 0);
    assert!(shown(&h, "r, g, b"), "the RGB placeholder");
    snapshot(&mut h, "070-colour-formats");
}

/// The `count` text fields labelled `label` show their text (or hint) on the same height as the label beside them.
fn assert_on_one_line(h: &Harness<'_, AvipackApp>, label: &str, count: usize) {
    let texts = texts(h);
    let fields: Vec<egui::Rect> = h
        .get_all(by().label(label).role(Role::TextInput))
        .map(|n| n.rect())
        .collect();
    assert_eq!(fields.len(), count, "{label}");
    for field in fields {
        // every text is one row of the same font, so equal tops are equal baselines
        let top = |inside: &dyn Fn(egui::Pos2, &str) -> bool| -> f32 {
            let found = texts.iter().find(|(pos, t)| inside(*pos, t));
            found.unwrap_or_else(|| panic!("{label}: no text")).0.y
        };
        let own = top(&|pos, _| field.contains(pos));
        let beside = top(&|pos, t| t == label && field.y_range().contains(pos.y));
        assert!((own - beside).abs() <= 1.0, "{label}: {own} and {beside}");
    }
}

/// Task 140: a label and its field's text share a line, also with an error under the field; a platform has a box only
/// when it has a setting: none for a toggle in Resonite, a slider keeps its step there.
#[test]
fn a_picked_entry_has_aligned_fields_and_no_empty_box() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    let resonite = |h: &Harness<'_, AvipackApp>| {
        let texts = h.query_all(by().label("Resonite").role(Role::Label));
        texts.count()
    };
    tree_row(&mut h, "Example");
    let without = resonite(&h);
    tree_row(&mut h, "Jacket");
    h.run_steps(2);
    assert_on_one_line(&h, "Label", 1);
    assert_on_one_line(&h, "Exclusive groups", 1);
    assert!(h.query_by_label("Saved between worlds").is_some());
    assert_eq!(resonite(&h), without);
    snapshot(&mut h, "140-toggle");
    // a second Jacket: the label is taken, said under the field
    let mut cfg = saved_config(&h);
    let copy = cfg.toggles[0].clone();
    cfg.toggles.push(copy);
    h.state_mut().state.set_config(cfg);
    h.run_steps(2);
    tree_row(&mut h, "Jacket");
    h.run_steps(2);
    assert!(texts(&h).iter().any(|(_, t)| t.contains("label must be")));
    assert_on_one_line(&h, "Label", 1);
    snapshot(&mut h, "140-toggle-error");

    let mut cfg = saved_config(&h);
    cfg.set_purpose(
        "Body",
        "Smile",
        ShapeKeyPurpose::Slider(avipack_core::config::Slider {
            label: "Smile".into(),
            ..Default::default()
        }),
    );
    h.state_mut().state.set_config(cfg);
    h.run_steps(2);
    tree_row(&mut h, "Smile");
    h.run_steps(2);
    assert_on_one_line(&h, "Label", 1);
    assert_eq!(resonite(&h), without + 1);
    assert!(h.query_by_label("Step").is_some());
    snapshot(&mut h, "140-slider");
}

/// Task 078: "Add cycler" makes a cycler that starts with an empty "Off" option, and two more; options and their actions are added, the start option
/// is picked, and Delete deletes it after asking.
#[test]
fn a_cycler_is_added_edited_and_deleted() {
    use avipack_core::config::CyclerAction;
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    h.set_size(egui::vec2(1400.0, 760.0));
    h.run_steps(2);
    let before = saved_config(&h).toggles.len();
    click(&mut h, "Add cycler");
    let names = |h: &Harness<'_, AvipackApp>| -> Vec<String> {
        let c = saved_config(h);
        let t = c.toggles.last().unwrap();
        t.options.iter().map(|o| o.name.clone()).collect()
    };
    let c = saved_config(&h);
    assert_eq!(c.toggles.len(), before + 1);
    assert_eq!(c.toggles.last().unwrap().label, "Cycler");
    assert_eq!(names(&h), ["Off", "Option 1", "Option 2"]);
    assert_eq!(c.toggles.last().unwrap().start_option, 0);
    click(&mut h, "Add option");
    assert_eq!(names(&h), ["Off", "Option 1", "Option 2", "Option"]);
    // an action on the second option: a shape key, at 1
    h.get_all(
        by().label("Add action")
            .predicate(|n| n.role() != Role::Label),
    )
    .nth(1)
    .unwrap()
    .click_accesskit();
    h.run_steps(2);
    let c = saved_config(&h);
    let t = c.toggles.last().unwrap();
    assert!(t.options[0].actions.is_empty());
    assert!(matches!(
        &t.options[1].actions[..],
        [CyclerAction::ShapeKey { value, .. }] if *value == 1.0
    ));
    // starts with the second option
    pick(&mut h, "Off", "Option 1");
    assert_eq!(saved_config(&h).toggles.last().unwrap().start_option, 1);
    // moving the second option up keeps it the start option
    click_nth(&mut h, Role::Button, "Move up", 1);
    assert_eq!(names(&h), ["Option 1", "Off", "Option 2", "Option"]);
    assert_eq!(saved_config(&h).toggles.last().unwrap().start_option, 0);
    // removing an option
    click(&mut h, "Delete option \"Option\"");
    assert_eq!(names(&h), ["Option 1", "Off", "Option 2"]);
    // an option's row: delete, up, down, then the name
    let nth = |label: &str| {
        let r = h.get_all(by().label(label).role(Role::Button)).next();
        r.unwrap().rect()
    };
    let field = h.get_all(by().label("Name").role(Role::TextInput)).next();
    let row = [
        nth("Delete option \"Option 1\""),
        nth("Move up"),
        nth("Move down"),
        field.unwrap().rect(),
    ];
    for pair in row.windows(2) {
        assert!(pair[0].right() < pair[1].left(), "{row:?}");
        assert!(pair[0].y_range().contains(pair[1].center().y), "{row:?}");
    }
    assert_on_one_line(&h, "Name", 3);
    h.set_size(egui::vec2(1700.0, 760.0));
    h.run_steps(2);
    snapshot(&mut h, "140-cycler-wide");
    h.set_size(egui::vec2(1100.0, 760.0));
    h.run_steps(2);
    snapshot(&mut h, "078-cycler");
    // Delete asks first
    tree_row(&mut h, "Cycler");
    keys(&mut h, egui::Modifiers::NONE, egui::Key::Delete);
    click(&mut h, "Delete toggle");
    assert_eq!(saved_config(&h).toggles.len(), before);
}

/// Whether the tree row `label` is one of the entries picked together (task 101).
fn row_selected(h: &Harness<'_, AvipackApp>, label: &str) -> bool {
    h.get(by().label(label).role(Role::Button))
        .accesskit_node()
        .is_selected()
        .unwrap_or(false)
}

/// Task 101: Ctrl+click picks several entries, Shift+click a range; dragging one of them moves them all, in the
/// tree's order, as one undo step; a plain click picks one again.
#[test]
fn several_toggles_are_picked_and_moved_together() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    for _ in 0..4 {
        tree_row(&mut h, "Example");
        click(&mut h, "Add toggle");
    }
    tree_row(&mut h, "Example");
    click(&mut h, "New submenu");
    let row = |h: &Harness<'_, AvipackApp>, label: &str| rect_of(h, label, Role::Button);
    let click_with = |h: &mut Harness<'_, AvipackApp>, label: &str, m: egui::Modifiers| {
        h.get(by().label(label).role(Role::Button))
            .click_modifiers(m);
        h.run_steps(2);
    };

    // Toggle, then Ctrl+click Toggle 3: both picked
    tree_row(&mut h, "Toggle");
    click_with(&mut h, "Toggle 3", CMD);
    assert!(row_selected(&h, "Toggle") && row_selected(&h, "Toggle 3"));
    assert!(!row_selected(&h, "Toggle 2"));
    assert!(h.query_by_label_contains("2 picked").is_some());
    // dragging Toggle 3 into Submenu takes Toggle with it, Toggle first
    let r = row(&h, "Submenu");
    let from = row(&h, "Toggle 3").center();
    let to = r.center();
    drag_row(&mut h, from, to);
    assert_eq!(
        toggles(&h),
        pairs(&[
            ("Toggle", "Submenu"),
            ("Toggle 2", ""),
            ("Toggle 3", "Submenu"),
            ("Toggle 4", ""),
        ])
    );
    // one undo step
    keys(&mut h, CMD, egui::Key::Z);
    assert_eq!(
        toggles(&h),
        pairs(&[
            ("Toggle", ""),
            ("Toggle 2", ""),
            ("Toggle 3", ""),
            ("Toggle 4", ""),
        ])
    );

    // a plain click picks one again; Shift+click picks the rows from it
    tree_row(&mut h, "Toggle 2");
    assert!(!row_selected(&h, "Toggle 3"));
    click_with(&mut h, "Toggle 4", egui::Modifiers::SHIFT);
    for t in ["Toggle 2", "Toggle 3", "Toggle 4"] {
        assert!(row_selected(&h, t), "{t}");
    }
    assert!(!row_selected(&h, "Toggle"));
    // Ctrl+click takes one away again
    click_with(&mut h, "Toggle 3", CMD);
    assert!(!row_selected(&h, "Toggle 3"));
    assert!(row_selected(&h, "Toggle 2") && row_selected(&h, "Toggle 4"));
    snapshot(&mut h, "101-picked-together");
}

/// Tasks 100, 105: the list's edge is dragged (or moved with the arrow keys) to make it wider; the width is saved
/// for this project and this page, another page keeps its own, and saved to the settings file.
#[test]
fn the_side_list_is_resized() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    let list = |h: &Harness<'_, AvipackApp>| rect_of(h, "Resize the list", Role::Splitter);
    let before = list(&h);
    let from = before.center();
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    for dx in [20.0, 60.0, 100.0] {
        h.hover_at(from + egui::vec2(dx, 0.0));
        h.run_steps(1);
    }
    h.drop_at(from + egui::vec2(100.0, 0.0));
    h.run_steps(2);
    let after = list(&h);
    assert!(
        (after.center().x - before.center().x - 100.0).abs() < 2.0,
        "{before:?} {after:?}"
    );
    let width = |h: &Harness<'_, AvipackApp>, page: &str| {
        let st = &h.state().state;
        let id = st
            .project
            .as_ref()
            .unwrap()
            .project
            .id()
            .as_str()
            .to_owned();
        st.settings.list_width(&id, page)
    };
    let saved = width(&h, "setup-toggles").unwrap();
    assert!((saved - 395.0).abs() < 2.0, "{saved}");
    // another page has the usual width; back on Toggles the dragged one
    assert_eq!(width(&h, "setup-physbones"), None);
    setup(&mut h, "Bones");
    h.run_steps(2);
    // (which the Toggles page starts wider than, for its columns)
    assert!((list(&h).center().x - before.center().x + 55.0).abs() < 2.0);
    setup(&mut h, "Toggles");
    h.run_steps(2);
    assert!((list(&h).center().x - after.center().x).abs() < 2.0);
    // in the settings file
    let file = std::fs::read_to_string(dir.path().join("config").join("settings.json"))
        .unwrap_or_default();
    assert!(file.contains("sideListWidths"), "{file}");
    // the arrow keys while it has the focus
    h.get(by().label("Resize the list").role(Role::Splitter))
        .focus();
    h.run_steps(1);
    keys(&mut h, egui::Modifiers::NONE, egui::Key::ArrowLeft);
    let saved = width(&h, "setup-toggles").unwrap();
    assert!((saved - 379.0).abs() < 2.0, "{saved}");
}

/// Task 102: the entries' details start in one column, whatever the length of the name before them and in every
/// submenu; each is its type's icon, then the name.
#[test]
fn toggle_details_start_in_one_column() {
    use avipack_core::config::{Toggle, ToggleAction};
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    let mut cfg = saved_config(&h);
    let toggle = |label: &str, mesh: &str| Toggle {
        label: label.into(),
        menu: String::new(),
        default_on: true,
        exclusive_groups: Vec::new(),
        saved: true,
        unity: true,
        resonite: true,
        actions: vec![ToggleAction::Mesh {
            mesh: mesh.into(),
            on: true,
        }],
        options: Vec::new(),
        start_option: 0,
        takeover: None,
    };
    cfg.toggles.push(toggle("A", "Hair"));
    cfg.toggles.push(toggle("A much longer name", "Body"));
    h.state_mut().state.set_config(cfg);
    // a list wide enough for the names, the details and the Starts switches
    let st = &mut h.state_mut().state;
    let id = st
        .project
        .as_ref()
        .unwrap()
        .project
        .id()
        .as_str()
        .to_owned();
    st.settings
        .set_list_width(&id, "setup-toggles", Some(480.0));
    h.run_steps(2);
    let x = |h: &Harness<'_, AvipackApp>, start: &str| {
        texts(h)
            .into_iter()
            .find(|(_, t)| t.starts_with(start))
            .unwrap_or_else(|| panic!("no text {start}"))
            .0
            .x
    };
    let hair = x(&h, "Hair");
    assert!((hair - x(&h, "Body")).abs() < 0.5);
    // the guessed key toggle in its submenu: the same column
    assert!((hair - x(&h, "Body.Jacket")).abs() < 0.5);
    // after the longest name
    assert!(hair > rect_of(&h, "A much longer name", Role::Button).left() + 100.0);
    snapshot(&mut h, "102-details-column");
}

/// Picks the state the toggle preview shows, by its switch (the last of that name on the page).
fn preview_state(h: &mut Harness<'_, AvipackApp>, state: &str) {
    let n = h
        .query_all(by().label(state).role(Role::RadioButton))
        .count();
    click_nth(h, Role::RadioButton, state, n - 1);
}

/// Tasks 103, 137: the picked entry's preview, with a switch for the state it shows (Off or On, a cycler's option),
/// which changes the preview and never the config; a key the preview file has no shape for gets a note to read the
/// files again.
#[test]
fn a_toggle_shows_its_preview() {
    use avipack_core::config::{CyclerAction, CyclerOption, Toggle, ToggleAction};
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    let mesh = |h: &Harness<'_, AvipackApp>| h.state().views.config.toggle_preview_mesh();
    // the sample's guessed toggle on Body's Jacket_off: On first, Off with the switch
    tree_row(&mut h, "Jacket");
    h.run_steps(2);
    let before = saved_config(&h);
    assert!(h.query_by_label("Preview of Jacket, On").is_some());
    let on = mesh(&h);
    assert!(!on.is_empty());
    snapshot(&mut h, "103-key-toggle");
    preview_state(&mut h, "Off");
    assert!(h.query_by_label("Preview of Jacket, Off").is_some());
    let off = mesh(&h);
    assert_ne!(off, on, "the key moves the mesh between Off and On");
    preview_state(&mut h, "On");
    assert_eq!(mesh(&h), on);
    assert_eq!(saved_config(&h), before, "only the preview changed");

    // a mesh toggle and a cycler
    let mut cfg = saved_config(&h);
    let toggle = |label: &str, actions: Vec<ToggleAction>| Toggle {
        label: label.into(),
        menu: String::new(),
        default_on: true,
        exclusive_groups: Vec::new(),
        saved: true,
        unity: true,
        resonite: true,
        actions,
        options: Vec::new(),
        start_option: 0,
        takeover: None,
    };
    cfg.toggles.push(toggle(
        "Hair toggle",
        vec![ToggleAction::Mesh {
            mesh: "Hair".into(),
            on: true,
        }],
    ));
    // a key no longer in the model, with a mesh that is (on the key alone it would be archived, task 107)
    cfg.toggles.push(toggle(
        "Wink",
        vec![
            ToggleAction::ShapeKey {
                mesh: "Body".into(),
                key: "Wink".into(),
                off_value: 0.0,
                on_value: 1.0,
                uv_discard: false,
            },
            ToggleAction::Mesh {
                mesh: "Hair".into(),
                on: true,
            },
        ],
    ));
    let mut cycler = toggle("Steps", Vec::new());
    for (name, value) in [("None", 0.0), ("Half", 0.5), ("Full", 1.0)] {
        cycler.options.push(CyclerOption {
            name: name.into(),
            actions: vec![CyclerAction::ShapeKey {
                mesh: "Body".into(),
                key: "Jacket_off".into(),
                value,
            }],
        });
    }
    cfg.toggles.push(cycler);
    h.state_mut().state.set_config(cfg);
    h.run_steps(2);
    tree_row(&mut h, "Hair toggle");
    h.run_steps(2);
    assert!(h.query_by_label("Preview of Hair toggle, On").is_some());
    tree_row(&mut h, "Steps");
    h.run_steps(2);
    assert!(h.query_by_label("Preview of Steps, None").is_some());
    let none = mesh(&h);
    let before = saved_config(&h);
    preview_state(&mut h, "Half");
    assert!(h.query_by_label("Preview of Steps, Half").is_some());
    assert_ne!(mesh(&h), none);
    assert_eq!(saved_config(&h), before);
    // a key the preview has no shape of
    tree_row(&mut h, "Wink");
    h.run_steps(2);
    assert!(
        h.query_by_label_contains("The preview has no shapes for Body.Wink yet")
            .is_some()
    );
}

/// Each toggle row has its start checkbox on the right under a "Default" heading, at the same x in every row: a
/// click sets one, a drag paints them all; a cycler has none.
#[test]
fn toggle_rows_set_their_start_state() {
    use avipack_core::config::{Toggle, ToggleAction};
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    let mut cfg = saved_config(&h);
    for (label, mesh) in [("A", "Hair"), ("B", "Body")] {
        cfg.toggles.push(Toggle {
            label: label.into(),
            menu: String::new(),
            default_on: true,
            exclusive_groups: Vec::new(),
            saved: true,
            unity: true,
            resonite: true,
            actions: vec![ToggleAction::Mesh {
                mesh: mesh.into(),
                on: true,
            }],
            options: Vec::new(),
            start_option: 0,
            takeover: None,
        });
    }
    h.state_mut().state.set_config(cfg);
    h.run_steps(2);
    click(&mut h, "Add cycler");
    tree_row(&mut h, "Outfit"); // a submenu: nothing else on the page starts on
    assert!(h.query_by_label("Default").is_some(), "the heading");
    let boxes = |h: &Harness<'_, AvipackApp>| -> Vec<egui::Pos2> {
        let mut v: Vec<_> = h
            .get_all(by().role(Role::CheckBox))
            .filter(|n| {
                n.accesskit_node()
                    .label()
                    .is_some_and(|l| l.ends_with(" starts on"))
            })
            .map(|n| n.rect().center())
            .collect();
        v.sort_by(|a, b| a.y.total_cmp(&b.y));
        v
    };
    let starts = |h: &Harness<'_, AvipackApp>| -> Vec<(String, bool)> {
        saved_config(h)
            .toggles
            .iter()
            .filter(|t| !t.is_cycler())
            .map(|t| (t.label.clone(), t.default_on))
            .collect()
    };
    let at = boxes(&h);
    // A, B and the guessed key toggle; not the cycler
    assert_eq!(at.len(), 3, "{at:?}");
    assert!(at.iter().all(|p| (p.x - at[0].x).abs() < 0.5));
    // a click flips one
    h.get(by().label("A starts on").role(Role::CheckBox))
        .click_accesskit();
    h.run_steps(2);
    assert_eq!(
        starts(&h).iter().filter(|(_, on)| !on).count(),
        1,
        "{:?}",
        starts(&h)
    );
    // a drag from an off box over every row turns them all on
    let a = h
        .get(by().label("A starts on").role(Role::CheckBox))
        .rect()
        .center();
    let others: Vec<_> = at
        .iter()
        .copied()
        .filter(|p| (p.y - a.y).abs() > 1.0)
        .collect();
    paint(&mut h, a, &others);
    assert!(starts(&h).iter().all(|(_, on)| *on), "{:?}", starts(&h));
    // and off again from the first
    paint(&mut h, at[0], &[at[2]]);
    assert!(starts(&h).iter().all(|(_, on)| !on), "{:?}", starts(&h));
    // one undo step for the whole drag
    keys(&mut h, CMD, egui::Key::Z);
    assert!(starts(&h).iter().all(|(_, on)| *on), "{:?}", starts(&h));
}

/// Task 107: a toggle that acts only on what is no longer in the model is archived: not in the tree, counted in a
/// note, its settings kept. One that still acts on something in the model stays, and so does one not set up yet.
#[test]
fn toggles_on_what_the_model_lost_are_archived() {
    use avipack_core::config::{Toggle, ToggleAction};
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    let toggle = |label: &str, actions: Vec<ToggleAction>| Toggle {
        label: label.into(),
        menu: String::new(),
        default_on: false,
        exclusive_groups: Vec::new(),
        saved: true,
        unity: true,
        resonite: true,
        actions,
        options: Vec::new(),
        start_option: 0,
        takeover: None,
    };
    let key = |key: &str| ToggleAction::ShapeKey {
        mesh: "Body".into(),
        key: key.into(),
        off_value: 0.0,
        on_value: 1.0,
        uv_discard: false,
    };
    let mesh = |mesh: &str| ToggleAction::Mesh {
        mesh: mesh.into(),
        on: true,
    };
    let mut cfg = saved_config(&h);
    cfg.toggles.push(toggle("GoneKey", vec![key("Gloves_off")]));
    cfg.toggles.push(toggle("GoneMesh", vec![mesh("Scarf")]));
    cfg.toggles
        .push(toggle("Half", vec![mesh("Hair"), key("Gloves_off")]));
    cfg.toggles.push(toggle("Unset", vec![key("")]));
    h.state_mut().state.set_config(cfg.clone());
    h.run_steps(2);
    let row = |h: &Harness<'_, AvipackApp>, label: &str| {
        h.query_all(by().label(label).role(Role::Button))
            .next()
            .is_some()
    };
    assert!(!row(&h, "GoneKey"));
    assert!(!row(&h, "GoneMesh"));
    assert!(row(&h, "Half"));
    assert!(row(&h, "Unset"));
    assert!(h.query_by_label("2 entries archived").is_some());
    assert_eq!(
        saved_config(&h).toggles,
        cfg.toggles,
        "the settings are kept"
    );
}

/// Task 128: "Add takeover" makes a takeover that takes nothing; targets of every kind are added (a mesh first,
/// then the kind picked), the takeovers' order is changed with its arrows, the tree shows its icon and details, and
/// the preview shows what it takes.
#[test]
fn a_takeover_is_added_with_every_target_kind_and_ordered() {
    use avipack_core::config::TakeTarget;
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    let before = saved_config(&h).toggles.len();
    click(&mut h, "Add takeover");
    let c = saved_config(&h);
    assert_eq!(c.toggles.len(), before + 1);
    let t = c.toggles.last().unwrap();
    assert_eq!(t.label, "Takeover");
    assert!(t.is_takeover() && !t.is_cycler());
    assert_eq!(t.takeover.as_ref().unwrap().takes, []);
    assert!(
        h.query_by_label("This takeover takes over nothing yet.")
            .is_some()
    );
    // five targets, each a mesh at first; then the 2nd to 5th get the other kinds
    for _ in 0..5 {
        click(&mut h, "Add target");
    }
    let takes = |h: &Harness<'_, AvipackApp>| -> Vec<TakeTarget> {
        saved_config(h)
            .toggles
            .last()
            .unwrap()
            .takeover
            .clone()
            .unwrap()
            .takes
    };
    assert!(
        takes(&h)
            .iter()
            .all(|t| matches!(t, TakeTarget::Mesh { .. }))
    );
    for kind in [
        "Group of toggles",
        "Toggle",
        "Set shape key",
        "Swap material",
    ] {
        pick_nth(&mut h, "Show / hide mesh", 1, kind);
    }
    let kinds: Vec<&str> = takes(&h)
        .iter()
        .map(|t| match t {
            TakeTarget::Group { .. } => "group",
            TakeTarget::Toggle { .. } => "toggle",
            TakeTarget::Mesh { .. } => "mesh",
            TakeTarget::ShapeKey { .. } => "key",
            TakeTarget::Material { .. } => "material",
        })
        .collect();
    assert_eq!(kinds, ["mesh", "group", "toggle", "key", "material"]);
    // the toggle target: the guessed Jacket toggle, forced on
    pick_nth(&mut h, "Choose…", 1, "Jacket");
    click_nth(&mut h, Role::RadioButton, "On", 2);
    assert!(takes(&h).iter().any(|t| matches!(
        t,
        TakeTarget::Toggle { toggle, on: true } if toggle == "Jacket"
    )));
    snapshot(&mut h, "128-takeover");
    // the tree row: the takeover's icon and what it takes in grey
    let row = h.get(by().label("Takeover").role(Role::Button));
    let description = row
        .accesskit_node()
        .description()
        .unwrap_or_default()
        .to_owned();
    assert!(description.contains("Jacket (toggle)"), "{description}");

    // a second takeover comes last in the order; its ▴ puts it first
    click(&mut h, "Add takeover");
    let order = |h: &Harness<'_, AvipackApp>| -> Vec<String> {
        saved_config(h)
            .takeover_rank()
            .iter()
            .map(|t| t.label.clone())
            .collect()
    };
    assert_eq!(order(&h), ["Takeover", "Takeover 2"]);
    let ups = h
        .query_all(by().label("Move up").role(Role::Button))
        .count();
    click_nth(&mut h, Role::Button, "Move up", ups - 1);
    assert_eq!(order(&h), ["Takeover 2", "Takeover"]);
    snapshot(&mut h, "140-takeover-order");

    // the preview: a takeover that shows Hair and moves Jacket_off has Off and On views
    let mut cfg = saved_config(&h);
    let t = cfg
        .toggles
        .iter_mut()
        .find(|t| t.label == "Takeover 2")
        .unwrap();
    t.takeover.as_mut().unwrap().takes = vec![
        TakeTarget::Mesh {
            mesh: "Hair".into(),
            shown: true,
        },
        TakeTarget::ShapeKey {
            mesh: "Body".into(),
            key: "Jacket_off".into(),
            value: 1.0,
        },
    ];
    h.state_mut().state.set_config(cfg);
    h.run_steps(2);
    tree_row(&mut h, "Takeover 2");
    h.run_steps(2);
    assert!(h.query_by_label("Preview of Takeover 2, On").is_some());
    let on = h.state().views.config.toggle_preview_mesh();
    preview_state(&mut h, "Off");
    assert!(h.query_by_label("Preview of Takeover 2, Off").is_some());
    let off = h.state().views.config.toggle_preview_mesh();
    assert_ne!(off, on, "the key moves between Off and On");
}

/// A toggle showing `mesh` while on, in the exclusive group `group`.
fn grouped(label: &str, mesh: &str, group: &str, on: bool) -> avipack_core::config::Toggle {
    avipack_core::config::Toggle {
        label: label.into(),
        menu: String::new(),
        default_on: on,
        exclusive_groups: avipack_core::config::split_groups(group),
        saved: true,
        unity: true,
        resonite: true,
        actions: vec![avipack_core::config::ToggleAction::Mesh {
            mesh: mesh.into(),
            on: true,
        }],
        options: Vec::new(),
        start_option: 0,
        takeover: None,
    }
}

/// Whether the toggle's box in the list is ticked.
fn ticked(h: &Harness<'_, AvipackApp>, label: &str) -> bool {
    h.get(
        by().label(&format!("{label} starts on"))
            .role(Role::CheckBox),
    )
    .accesskit_node()
    .toggled()
        == Some(egui::accesskit::Toggled::True)
}

fn press_box(h: &mut Harness<'_, AvipackApp>, label: &str) {
    h.get(
        by().label(&format!("{label} starts on"))
            .role(Role::CheckBox),
    )
    .click_accesskit();
    h.run_steps(2);
}

/// Which toggles are stored as on.
fn stored_on(h: &Harness<'_, AvipackApp>) -> Vec<String> {
    saved_config(h)
        .toggles
        .iter()
        .filter(|t| t.default_on)
        .map(|t| t.label.clone())
        .collect()
}

/// Task 150: the list follows exclusive groups. An older project with several on shows the first without being
/// written; ticking one turns the others off; the column and the "Turns off" line name the group and its toggles;
/// a toggle that joins a group while on stays on there, one undo step with the name typed.
#[test]
fn the_toggles_list_follows_exclusive_groups() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    let mut cfg = saved_config(&h);
    cfg.toggles.clear();
    cfg.toggles.push(grouped("Shirt", "Hair", "clothes", true));
    cfg.toggles.push(grouped("Pants", "Body", "clothes", true));
    cfg.toggles.push(grouped("Hat", "Hair", "", true));
    h.state_mut().state.set_config(cfg.clone());
    h.run_steps(2);
    assert!(ticked(&h, "Shirt") && !ticked(&h, "Pants") && ticked(&h, "Hat"));
    assert_eq!(
        saved_config(&h).toggles,
        cfg.toggles,
        "opening writes nothing"
    );
    let heading = |h: &Harness<'_, AvipackApp>| h.query_all_by_label("Exclusive groups").count();
    assert_eq!(heading(&h), 1);
    let in_groups = |h: &Harness<'_, AvipackApp>, label: &str| {
        h.query_by_label(&format!("{label}, exclusive groups: clothes"))
            .is_some()
    };
    assert!(in_groups(&h, "Shirt") && in_groups(&h, "Pants") && !in_groups(&h, "Hat"));

    press_box(&mut h, "Pants");
    assert_eq!(stored_on(&h), ["Pants", "Hat"]);
    press_box(&mut h, "Pants");
    assert_eq!(stored_on(&h), ["Hat"]);
    press_box(&mut h, "Shirt");

    // the picked toggle joins while it is on: it stays on, once the name is added
    tree_row(&mut h, "Hat");
    assert!(h.query_by_label_contains("Turns off").is_none());
    type_into(&mut h, "Exclusive groups", "clothes");
    assert!(
        h.query_by_label_contains("Turns off").is_none(),
        "half typed"
    );
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(h.query_by_label("Turns off: Shirt, Pants").is_some());
    assert_eq!(stored_on(&h), ["Hat"]);
    assert!(!ticked(&h, "Shirt") && ticked(&h, "Hat"));
    keys(&mut h, egui::Modifiers::NONE, egui::Key::Escape);
    keys(&mut h, CMD, egui::Key::Z);
    assert_eq!(stored_on(&h), ["Shirt", "Hat"]);
    assert!(saved_config(&h).toggles[2].exclusive_groups.is_empty());

    // a name too long for the column is shown whole on hover
    let long = "everything worn over the shirt and the pants in any season";
    let mut cfg = saved_config(&h);
    for t in &mut cfg.toggles[..2] {
        t.exclusive_groups = vec![long.into()];
    }
    h.state_mut().state.set_config(cfg);
    h.run_steps(2);
    let name = format!("Pants, exclusive groups: {long}");
    let cell = h.get(by().label(&name));
    let at = cell.rect().center();
    h.hover_at(at);
    h.run_steps(20);
    assert!(h.query_by_label(long).is_some());
    snapshot(&mut h, "150-group-hover");
    h.hover_at(egui::pos2(5.0, 5.0));

    // a copy of a toggle that is on doesn't turn it off
    tree_row(&mut h, "Shirt");
    keys(&mut h, CMD, egui::Key::D);
    assert_eq!(stored_on(&h), ["Shirt", "Hat"]);
}

/// Clicks into the text field `label` with the mouse, as a user does: the pointer moves there, presses and releases
/// in frames of their own.
fn click_into(h: &mut Harness<'_, AvipackApp>, label: &str) {
    let at = rect_of(h, label, Role::TextInput).center();
    h.hover_at(at);
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(2);
    }
}

/// Types `text` letter by letter as the window gets it: the key and its text in one frame, a few frames, the key
/// let go, a few frames.
fn type_letters(h: &mut Harness<'_, AvipackApp>, text: &str) {
    for ch in text.chars() {
        let key = egui::Key::from_name(&ch.to_uppercase().to_string());
        let event = |key, pressed| egui::Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        if let Some(key) = key {
            h.event(event(key, true));
        }
        h.event(egui::Event::Text(ch.to_string()));
        h.run_steps(4);
        if let Some(key) = key {
            h.event(event(key, false));
        }
        h.run_steps(4);
    }
}

/// The text in the field `label`.
fn typed_in(h: &Harness<'_, AvipackApp>, label: &str) -> String {
    h.get(by().role(Role::TextInput).label(label))
        .value()
        .unwrap_or_default()
}

/// Whether the field `label` has the keyboard.
fn typing_in(h: &Harness<'_, AvipackApp>, label: &str) -> bool {
    h.get(by().role(Role::TextInput).label(label)).is_focused()
}

/// Task 169: letters typed into the field for another exclusive group stay there, one by one, without groups in the
/// project and with some, and also when another toggle has the same label (each letter became a group of that one).
#[test]
fn letters_typed_for_a_group_add_nothing() {
    const FIELD: &str = "Exclusive groups";
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    h.set_size(egui::vec2(1600.0, 900.0));
    let sample = saved_config(&h);
    for (group, other) in [("", "Shirt"), ("Tops", "Shirt"), ("", "Dress")] {
        let mut cfg = sample.clone();
        cfg.toggles = vec![
            grouped(other, "Hair", group, true),
            grouped("Dress", "Body", "", true),
        ];
        h.state_mut().state.set_config(cfg.clone());
        h.run_steps(3);
        let rows = h.query_all(by().label("Dress").role(Role::Button)).count();
        click_nth(&mut h, Role::Button, "Dress", rows - 1);
        click_into(&mut h, FIELD);
        for (letter, so_far) in [("k", "k"), ("i", "ki"), ("f", "kif")] {
            type_letters(&mut h, letter);
            assert_eq!(typed_in(&h, FIELD), so_far, "{group:?} {other}");
            assert!(typing_in(&h, FIELD));
            assert_eq!(saved_config(&h).toggles, cfg.toggles);
        }
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        assert_eq!(typed_in(&h, FIELD), "");
    }
}

/// Task 169: the page's other text fields keep the keyboard from letter to letter too, also while the label is one
/// another toggle has (an error line shows under it).
#[test]
fn the_toggles_page_fields_keep_the_keyboard() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    h.set_size(egui::vec2(1600.0, 1200.0));
    let mut cfg = saved_config(&h);
    cfg.toggles = vec![
        grouped("Kim", "Hair", "", true),
        grouped("K", "Body", "", true),
    ];
    h.state_mut().state.set_config(cfg);
    h.run_steps(2);
    let types = |h: &mut Harness<'_, AvipackApp>, label: &str| {
        click_into(h, label);
        h.key_press_modifiers(CMD, egui::Key::A);
        h.run_steps(1);
        for (letter, so_far) in [("K", "K"), ("i", "Ki"), ("m", "Kim"), ("s", "Kims")] {
            type_letters(h, letter);
            assert_eq!(typed_in(h, label), so_far, "{label}");
            assert!(typing_in(h, label), "{label}");
        }
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
    };
    tree_row(&mut h, "K");
    types(&mut h, "Label");
    click(&mut h, "New submenu");
    types(&mut h, "Name");
    click(&mut h, "Add cycler");
    types(&mut h, "Label");
}

/// Tasks 148 and 169: a toggle in several exclusive groups. Names are typed and added with `[ + Add ]` or Enter, or
/// picked from those in use, each with a button to take it away; the "Turns off" line and the column cover all of
/// them, and joining keeps the picked toggle on.
#[test]
fn a_toggle_goes_in_several_exclusive_groups() {
    const FIELD: &str = "Exclusive groups";
    const ADD: &str = "Add the exclusive group";
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    h.set_size(egui::vec2(1600.0, 900.0));
    let mut cfg = saved_config(&h);
    cfg.toggles = vec![
        grouped("Shirt", "Hair", "", true),
        grouped("Pants", "Body", "", true),
        grouped("Dress", "Body", "", true),
        grouped("Shoes", "Hair", "", true),
    ];
    h.state_mut().state.set_config(cfg.clone());
    h.run_steps(2);
    let groups = |h: &Harness<'_, AvipackApp>| saved_config(h).toggles[2].exclusive_groups.clone();
    let shots = |h: &mut Harness<'_, AvipackApp>, name: &str| {
        for (size, wide) in [(1600.0, "wide"), (1100.0, "1100")] {
            // as an edge dragged there: egui's grid knows its new widths a frame late
            for w in [size + 1.0, size] {
                h.set_size(egui::vec2(w, 900.0));
                h.run_steps(3);
            }
            // the narrow page scrolls sideways to the end of the row
            h.hover_at(egui::pos2(500.0, 600.0));
            h.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(-2000.0, 0.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            });
            h.run_steps(6);
            snapshot(h, &format!("169-{name}-{wide}"));
        }
        h.set_size(egui::vec2(1600.0, 900.0));
        h.run_steps(3);
    };
    let can_add = |h: &Harness<'_, AvipackApp>| {
        let button = h.get(by().label(ADD).role(Role::Button));
        !button.accesskit_node().is_disabled()
    };
    tree_row(&mut h, "Dress");
    assert!(!can_add(&h));
    assert!(h.query_by_label("Pick").is_none());
    shots(&mut h, "0-empty-no-groups");

    for (i, group) in [(0, "Tops"), (1, "Bottoms"), (3, "Shoes")] {
        cfg.toggles[i].exclusive_groups = vec![group.into()];
    }
    h.state_mut().state.set_config(cfg);
    h.run_steps(2);
    shots(&mut h, "1-empty");

    // in a narrow window the field gives way: with `[ + Add ]` the row is no wider than it was without (task 169)
    h.set_size(egui::vec2(1100.0, 900.0));
    h.run_steps(3);
    let field = rect_of(&h, FIELD, Role::TextInput);
    let end = h
        .get(by().role(Role::ComboBox).value("Pick"))
        .rect()
        .right();
    assert!(end - field.left() <= 262.0, "{}", end - field.left());
    h.set_size(egui::vec2(1600.0, 900.0));
    h.run_steps(3);

    // Enter adds and keeps the keyboard for the next name; the group in use is meant, whatever the case
    type_into(&mut h, FIELD, " tops ");
    assert!(groups(&h).is_empty() && can_add(&h));
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(groups(&h), ["Tops"]);
    assert_eq!(stored_on(&h), ["Pants", "Dress", "Shoes"]);
    assert!(typing_in(&h, FIELD) && !can_add(&h));
    // several at once with the button, one of them there already
    type_letters(&mut h, "TOPS, Long festive clothes");
    shots(&mut h, "2-typed");
    assert_eq!(groups(&h), ["Tops"]);
    click(&mut h, ADD);
    assert_eq!(groups(&h), ["Tops", "Long festive clothes"]);
    assert_eq!(typed_in(&h, FIELD), "");
    assert!(h.query_by_label("Already in Tops").is_some());
    shots(&mut h, "3-two-groups");
    type_into(&mut h, FIELD, "B");
    assert!(h.query_by_label("Already in Tops").is_none());

    // left without adding: the name stays while the toggle is picked, and goes with another pick
    click_into(&mut h, "Label");
    assert_eq!(typed_in(&h, FIELD), "B");
    assert_eq!(groups(&h).len(), 2);
    keys(&mut h, egui::Modifiers::NONE, egui::Key::Escape);
    tree_row(&mut h, "Shirt");
    assert_eq!(typed_in(&h, FIELD), "");
    tree_row(&mut h, "Dress");
    assert_eq!(typed_in(&h, FIELD), "");
    assert_eq!(groups(&h).len(), 2);

    pick(&mut h, "Pick", "Bottoms");
    assert_eq!(groups(&h), ["Tops", "Long festive clothes", "Bottoms"]);
    assert_eq!(stored_on(&h), ["Dress", "Shoes"]);
    assert!(h.query_by_label("Turns off: Shirt, Pants").is_some());
    assert!(
        h.query_by_label("Dress, exclusive groups: Tops, Long festive clothes, Bottoms")
            .is_some()
    );

    // the list: shirt and pants go on together, the dress turns both off
    press_box(&mut h, "Shirt");
    press_box(&mut h, "Pants");
    assert_eq!(stored_on(&h), ["Shirt", "Pants", "Shoes"]);
    press_box(&mut h, "Dress");
    assert_eq!(stored_on(&h), ["Dress", "Shoes"]);

    click(&mut h, "Remove from Tops");
    assert_eq!(groups(&h), ["Long festive clothes", "Bottoms"]);
    assert!(h.query_by_label("Turns off: Pants").is_some());
    keys(&mut h, CMD, egui::Key::Z);
    assert_eq!(groups(&h).len(), 3);

    // names added one after the other are undone one by one
    for name in ["One", "Two"] {
        type_into(&mut h, FIELD, name);
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
    }
    assert_eq!(groups(&h).len(), 5);
    keys(&mut h, egui::Modifiers::NONE, egui::Key::Escape);
    keys(&mut h, CMD, egui::Key::Z);
    assert_eq!(groups(&h).last().unwrap(), "One");
}

/// Task 150: a takeover ticked in the list forces its toggles, named in a column of its own; pressing a forced
/// toggle changes only its own state, which shows again once the takeover is off. The preview follows without
/// changing anything.
#[test]
fn the_toggles_list_follows_takeovers() {
    use avipack_core::config::{TakeTarget, Takeover, Toggle};
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    let mut cfg = saved_config(&h);
    cfg.toggles.clear();
    cfg.toggles.push(grouped("Shirt", "Hair", "clothes", true));
    cfg.toggles.push(grouped("Pants", "Body", "clothes", false));
    cfg.toggles.push(Toggle {
        actions: Vec::new(),
        takeover: Some(Takeover {
            takes: vec![TakeTarget::Group {
                group: "clothes".into(),
                on: false,
            }],
            order: 0,
        }),
        ..grouped("Bikini", "", "", false)
    });
    h.state_mut().state.set_config(cfg);
    h.run_steps(2);
    assert!(h.query_by_label("Forced").is_none());
    let forced = |h: &Harness<'_, AvipackApp>, label: &str| {
        h.query_by_label(&format!("{label}: Forced off by Bikini while it is on"))
            .is_some()
    };
    let mesh = |h: &Harness<'_, AvipackApp>| h.state().views.config.toggle_preview_mesh();
    tree_row(&mut h, "Shirt");
    h.run_steps(2);
    let shown = mesh(&h);

    press_box(&mut h, "Bikini");
    assert!(h.query_by_label("Forced").is_some());
    assert!(forced(&h, "Shirt") && forced(&h, "Pants") && !forced(&h, "Bikini"));
    assert!(ticked(&h, "Shirt"), "its own state is kept");
    // the picked toggle's box says so too, and its preview shows it off
    assert!(
        h.query_by_label("Forced off by Bikini while it is on")
            .is_some()
    );
    assert_ne!(mesh(&h), shown);
    snapshot(&mut h, "150-forced");
    h.set_size(egui::vec2(1600.0, 900.0));
    h.run_steps(3);
    snapshot(&mut h, "150-forced-wide");
    // list with all its columns, editor and preview fit beside the open setup list
    let (view, used) = crate::views::page::widths(&h.ctx, "toggles").unwrap();
    assert!(used < view + 1.0, "{used} in {view}");
    h.set_size(egui::vec2(1100.0, 900.0));
    h.run_steps(3);
    snapshot(&mut h, "150-forced-1100");
    h.set_size(egui::vec2(640.0, 900.0));
    h.run_steps(3);
    snapshot(&mut h, "150-forced-narrow");
    h.set_size(egui::vec2(1100.0, 760.0));
    h.run_steps(3);

    press_box(&mut h, "Pants");
    assert_eq!(stored_on(&h), ["Pants", "Bikini"]);
    assert!(forced(&h, "Pants"));
    press_box(&mut h, "Bikini");
    assert_eq!(stored_on(&h), ["Pants"]);
    assert!(!forced(&h, "Pants") && ticked(&h, "Pants") && !ticked(&h, "Shirt"));

    let before = saved_config(&h);
    tree_row(&mut h, "Bikini");
    h.run_steps(2);
    let on = mesh(&h);
    preview_state(&mut h, "Off");
    assert_ne!(mesh(&h), on);
    assert_eq!(saved_config(&h), before);
}

/// Task 159: the column headings sit in the top menu's row, on one line, and a click on one picks the row. A picked
/// entry's name is only in the list and its field; its box and its Delete still say it to screen readers.
#[test]
fn the_top_menus_row_has_the_column_headings() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = toggles_part(dir.path());
    let mut cfg = saved_config(&h);
    cfg.menu.top.label = "Example menu".into();
    cfg.toggles = vec![
        grouped("Shirt", "Hair", "clothes", true),
        grouped("Pants", "Body", "clothes", false),
    ];
    h.state_mut().state.set_config(cfg);
    h.run_steps(2);
    // its box is titled "Top menu"
    let top = |h: &Harness<'_, AvipackApp>| h.query_by_label("Top menu").is_some();
    for (width, name) in [(1600.0, "wide"), (1100.0, "usual"), (800.0, "narrow")] {
        h.set_size(egui::vec2(width, 760.0));
        tree_row(&mut h, "Shirt");
        h.run_steps(3);
        assert!(!top(&h));
        assert!(!texts(&h).iter().any(|(_, t)| t == "top menu"));
        snapshot(&mut h, &format!("159-{name}"));
        let row = rect_of(&h, "Example menu", Role::Button);
        let heading = rect_of(&h, "Default", Role::Label);
        assert!(row.contains_rect(heading), "{heading:?} not in {row:?}");
        assert_eq!(row.height(), rect_of(&h, "Shirt", Role::Button).height());
        if width > 1200.0 {
            // whole, on one line
            assert!(
                texts(&h)
                    .iter()
                    .any(|(pos, t)| t == "Exclusive groups" && row.contains(*pos))
            );
        }
        let at = heading.center();
        h.hover_at(at);
        h.drag_at(at);
        h.drop_at(at);
        h.run_steps(3);
        assert!(top(&h), "a click on a heading");
        h.hover_at(egui::pos2(5.0, 5.0));
        h.run_steps(3);
        snapshot(&mut h, &format!("159-{name}-top-picked"));
    }

    tree_row(&mut h, "Pants");
    h.run_steps(2);
    assert_eq!(
        h.query_all(by().label("Pants").role(Role::Label)).count(),
        0
    );
    assert!(h.query(by().label("Pants").role(Role::Group)).is_some());
    assert!(
        h.query(by().label("Delete Pants").role(Role::Button))
            .is_some()
    );
    h.set_size(egui::vec2(1100.0, 760.0));
    for (add, name) in [
        ("Add cycler", "cycler"),
        ("Add takeover", "takeover"),
        ("New submenu", "submenu"),
    ] {
        click(&mut h, add);
        h.run_steps(3);
        snapshot(&mut h, &format!("159-{name}"));
    }
}
