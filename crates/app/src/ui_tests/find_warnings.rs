//! Task 160: a badge counts the marked rows, a click on it goes to the next one, and toggles on what the model doesn't
//! have are marked without a build.

use super::long_lists::{BIG, big_derived, big_project};
use super::*;
use crate::views::marks::Place;
use crate::views::setup_nav::badge_count;
use avipack_core::derived::{Severity, Subject, Warning};
use avipack_core::setup_check::Entry;
use serde_json::{Value, json};

const BADGE: &str = "Warnings you can fix here";

fn toggle(label: &str, menu: &str, actions: Value) -> Toggle {
    serde_json::from_value(json!({"label": label, "menu": menu, "actions": actions}))
        .expect("a toggle")
}

fn mesh(name: &str) -> Value {
    json!({"type": "mesh", "mesh": name, "on": true})
}

fn key(mesh: &str, key: &str) -> Value {
    json!({"type": "shapeKey", "mesh": mesh, "key": key})
}

/// The badge of a page's entry in the setup list; the tab's for none.
fn click_badge(h: &mut Harness<'_, AvipackApp>, page: Option<&str>) {
    let badges: Vec<egui::Rect> = h
        .get_all(by().label(BADGE).role(Role::Button))
        .map(|n| n.rect())
        .collect();
    let at = match page {
        // the tabs are above the list
        None => badges
            .iter()
            .min_by(|a, b| a.top().total_cmp(&b.top()))
            .copied(),
        Some(p) => {
            let row = h
                .get_all(by().label(p).role(Role::Button))
                .map(|n| n.rect())
                .min_by(|a, b| a.left().total_cmp(&b.left()))
                .unwrap();
            badges
                .into_iter()
                .find(|b| row.y_range().contains(b.center().y) && b.left() >= row.left())
        }
    };
    let at = at.expect("a badge").center();
    h.hover_at(at);
    h.run_steps(1);
    h.drag_at(at);
    h.run_steps(1);
    h.drop_at(at);
    h.run_steps(8);
}

/// Where the triangle with this text is drawn, if it is in the window.
fn triangle(h: &Harness<'_, AvipackApp>, text: &str) -> Option<egui::Rect> {
    let window = h.ctx.content_rect();
    h.query_all(by().label_contains(text).role(Role::Image))
        .map(|n| n.rect())
        .find(|r| window.shrink(40.0).contains(r.center()))
}

fn build_with(h: &mut Harness<'_, AvipackApp>, warnings: Vec<Warning>) {
    let open = h.state_mut().state.project.as_mut().unwrap();
    open.last_build = Some(crate::generate::GenerateResult {
        out_dir: PathBuf::new(),
        files: Vec::new(),
        warnings,
        decimation: Vec::new(),
        exported_meshes: Vec::new(),
        finished: std::time::SystemTime::now(),
    });
    h.run_steps(3);
}

fn count(h: &Harness<'_, AvipackApp>, tab: SetupTab) -> usize {
    badge_count(&h.state().state, Some(tab))
}

/// The big avatar with a toggle on a key the mesh doesn't have near the end of the last submenu, one near the start and
/// one that does nothing at all.
fn broken(dir: &Path) -> Harness<'static, AvipackApp> {
    let mut h = big_project(dir, &BIG);
    let mut c = saved_config(&h);
    let no_key = |i: usize| json!([mesh(&format!("Mesh_{i:02}")), key("Mesh_01", "Gone")]);
    c.toggles[3] = toggle("Half", "Menu 0", no_key(3));
    c.toggles[30] = toggle("Dead", "Menu 1", json!([mesh("Scarf")]));
    c.toggles[195] = toggle("Far", "Menu 9", no_key(5));
    h.state_mut().state.set_config(c);
    h.run_steps(3);
    h
}

#[test]
fn a_missing_key_or_mesh_is_marked_without_a_build() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = broken(dir.path());
    let t = SetupTab::Toggles;
    assert_eq!(count(&h, t), 3);
    // the build says the same of it: not counted twice, and what is fixed since goes
    let warning = |toggle: &str, key: &str| Warning {
        severity: Severity::Warning,
        code: "warn-resonite-key-missing".into(),
        args: [("toggle", toggle), ("mesh", "Mesh_01"), ("key", key)]
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .into(),
        subject: None,
    };
    build_with(
        &mut h,
        vec![warning("Half", "Gone"), warning("Toggle_100", "Old")],
    );
    assert_eq!(count(&h, t), 3);
    let listed = h.state().state.marks().warnings.clone();
    assert!(listed.iter().all(|w| w.code != "warn-resonite-key-missing"));
    let live = listed.iter().filter(|w| w.code.starts_with("warn-toggle-"));
    assert_eq!(live.count(), 3);

    // each edit is seen at once
    let mut c = saved_config(&h);
    c.toggles[30] = toggle("Dead", "Menu 1", json!([mesh("Mesh_02")]));
    c.toggles[3].actions.pop();
    h.state_mut().state.set_config(c.clone());
    h.run_steps(2);
    assert_eq!(count(&h, t), 1);
    c.excluded_meshes.push("Mesh_01".into());
    h.state_mut().state.set_config(c);
    h.run_steps(2);
    assert_eq!(count(&h, t), 0, "on a mesh that is Off on purpose");
}

#[test]
fn a_click_on_a_badge_goes_from_row_to_row() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = broken(dir.path());
    setup(&mut h, "Toggles");
    // fold the submenu the last one is in
    h.get_by_label("Close Menu 9").click_accesskit();
    h.run_steps(4);
    assert!(h.query_by_label("Open Menu 9").is_some());
    setup(&mut h, "Meshes & variants");

    click_badge(&mut h, Some("Toggles"));
    assert_eq!(h.state().state.setup_tab, SetupTab::Toggles);
    let half = triangle(&h, "Toggle Half uses shape key Gone").expect("the first row");
    snapshot(&mut h, "warnings-jump-first");
    // the row in the folded submenu, far below
    click_badge(&mut h, Some("Toggles"));
    assert!(h.query_by_label("Close Menu 9").is_some());
    assert!(triangle(&h, "Toggle Half uses").is_none_or(|r| r != half));
    assert!(triangle(&h, "Toggle Far uses shape key Gone").is_some());
    snapshot(&mut h, "warnings-jump-far");
    // the archived one
    click_badge(&mut h, Some("Toggles"));
    let dead = "Toggle Dead acts on Scarf, which is not in the model, so it does nothing.";
    assert!(triangle(&h, dead).is_some());
    snapshot(&mut h, "warnings-jump-archived");
    // it can be deleted from there (asked first, as in the tree)
    h.key_press(egui::Key::Delete);
    h.run_steps(2);
    assert!(h.query_by_label("Delete Dead?").is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    // and round to the first
    click_badge(&mut h, Some("Toggles"));
    assert!(triangle(&h, "Toggle Half uses").is_some());
    // fixed in the editor, the archived one is back in the tree
    click_badge(&mut h, Some("Toggles"));
    click_badge(&mut h, Some("Toggles"));
    let mut c = saved_config(&h);
    c.toggles[30].actions = vec![serde_json::from_value(mesh("Mesh_02")).unwrap()];
    h.state_mut().state.set_config(c);
    h.run_steps(8);
    assert!(h.query_by_label("1 entry archived").is_none());
    let row = h.get_all(by().label("Dead").role(Role::Button)).next();
    assert!(h.ctx.content_rect().contains(row.unwrap().rect().center()));
}

/// The number on every badge is the number of marked places, and each place's triangle is drawn when the jump gets
/// there: on every page.
#[test]
fn every_counted_warning_is_marked_on_its_page() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = broken(dir.path());
    let warning = |code: &str, args: &[(&str, &str)], subject: Option<Subject>| Warning {
        severity: Severity::Warning,
        code: code.into(),
        args: args
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        subject,
    };
    let mut c = saved_config(&h);
    c.physbones.chains[70].root_bone = "Tail".into();
    c.physbones.colliders[60].shape = avipack_core::config::ColliderShape::Plane;
    c.physbones.chains[2].colliders = vec!["Collider 60".into()];
    c.decimation = serde_json::from_value(json!({"Mesh_50": {"ratio": 7.0}})).unwrap();
    c.textures.assignments =
        serde_json::from_value(json!({"Old": {"none": true}})).expect("an assignment");
    c.toggles[10] = toggle(
        "Hides",
        "Menu 0",
        json!([{"type": "shapeKey", "mesh": "Mesh_00", "key": "Key_350", "uvDiscard": true}]),
    );
    let d = big_derived(&BIG);
    let mut plan = avipack_core::model::decimate::plan(d.model.as_ref().unwrap(), &c).1;
    let ratio = plan.pop().expect("a warning about the ratio");
    h.state_mut().state.set_config(c);
    build_with(
        &mut h,
        vec![
            warning("warn-resonite-bone-missing", &[("bone", "Tail")], None),
            warning(
                "warn-resonite-collider-plane",
                &[("collider", "Collider 60")],
                None,
            ),
            warning("warn-resonite-no-humanoid", &[], None),
            ratio,
            warning(
                "warn-uv-discard-empty",
                &[("mesh", "Mesh_00"), ("key", "Key_350")],
                Some(Subject::ShapeKey {
                    mesh: "Mesh_00".into(),
                    key: "Key_350".into(),
                }),
            ),
            warning(
                "warn-repack-unreadable",
                &[("material", "Material_40"), ("file", "x.png")],
                None,
            ),
        ],
    );
    let marks = h.state().state.marks();
    let mut seen = Vec::new();
    for _ in 0..marks.count(None) {
        // each click goes on to the next place, over all pages
        h.state_mut().state.jump_next(None);
        let (tab, place) = h.state().state.jump.clone().expect("a jump");
        h.run_steps(3);
        if !matches!(place, Place::File(_)) {
            snapshot(&mut h, &format!("warnings-highlight-{}", seen.len()));
        }
        h.run_steps(5);
        assert_eq!(h.state().state.setup_tab, tab);
        let text = marks.text(tab, &place).expect("marked").to_owned();
        assert!(triangle(&h, &text).is_some(), "{tab:?} {place:?}: {text}");
        assert!(!seen.contains(&(tab, place.clone())), "{place:?} twice");
        seen.push((tab, place));
    }
    for tab in SetupTab::ALL {
        let places = seen.iter().filter(|(t, _)| *t == tab).count();
        assert_eq!(count(&h, tab), places, "{tab:?}");
    }
    let places: Vec<&Place> = seen.iter().map(|(_, p)| p).collect();
    for p in [
        Place::Toggle(Entry::Toggle(195)),
        Place::Chain(70),
        Place::Collider(60),
        Place::Mesh("Mesh_50".into()),
        Place::Material("Material_40".into()),
        Place::ShapeKey {
            mesh: "Mesh_00".into(),
            key: "Key_350".into(),
        },
        Place::File("/textures/Material_149_BaseMap.png".into()),
    ] {
        assert!(places.contains(&&p), "{p:?}");
    }
    // the material that is gone has no row: its line can remove the choice
    let tab = SetupTab::Textures;
    let before = count(&h, tab);
    setup(&mut h, "Textures");
    snapshot(&mut h, "warnings-top-line");
    h.get_all_by_label("Remove").next().unwrap().click();
    h.run_steps(3);
    assert!(saved_config(&h).textures.assignments.is_empty());
    assert_eq!(count(&h, tab), before - 1);
}

#[test]
fn unused_sets_are_listed_and_marked() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let state = &mut h.state_mut().state;
    let d = state.project.as_mut().unwrap().derived.as_mut().unwrap();
    d.texture_sets = ["Boots_Old", "Gloves_Old"]
        .map(|name| {
            serde_json::from_value(json!({
                "name": name, "source": {"type": "files"},
                "maps": [{"channel": "baseColor", "role": "baseColor", "image": {
                    "path": format!("/textures/{name}.png"), "format": "png", "width": 64, "height": 64,
                    "bitDepth": 8, "hasContent": true,
                }}],
            }))
            .expect("a texture set")
        })
        .into();
    state.revision += 1;
    setup(&mut h, "Textures");
    let tab = SetupTab::Textures;
    let before = count(&h, tab);
    assert!(before >= 2);
    assert!(h.query_by_label_contains("warnings are in here").is_some());
    snapshot(&mut h, "warnings-unused-closed");
    for _ in 0..10 {
        click_badge(&mut h, Some("Textures"));
        if triangle(&h, "The texture set Boots_Old is not used").is_some() {
            break;
        }
    }
    assert!(triangle(&h, "The texture set Boots_Old is not used").is_some());
    snapshot(&mut h, "warnings-unused-sets");
    // given to a material, its warning is gone without reading the inputs again
    let mut c = saved_config(&h);
    c.textures.assignments =
        serde_json::from_value(json!({"Skin": {"textureSet": "Boots_Old"}})).unwrap();
    h.state_mut().state.set_config(c);
    h.run_steps(3);
    assert!(
        h.query_by_label_contains("The texture set Boots_Old is not used")
            .is_none()
    );
    assert!(count(&h, tab) < before);
}

/// The triangles in the editors: at the action that does nothing.
#[test]
fn the_editor_marks_the_action() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let mut c = saved_config(&h);
    c.toggles.push(toggle(
        "Raincoat",
        "Clothes",
        json!([mesh("Hair"), key("Body", "Gloves_off")]),
    ));
    c.toggles.push(toggle("Scarf", "", json!([mesh("Scarf")])));
    let mut cycler = toggle("Styles", "Clothes", json!([]));
    cycler.options = serde_json::from_value(json!([
        {"name": "Off", "actions": []},
        {"name": "Long", "actions": [
            {"type": "mesh", "mesh": "Hair", "shown": true},
            {"type": "mesh", "mesh": "Braid", "shown": true},
        ]},
    ]))
    .unwrap();
    c.toggles.push(cycler);
    let mut takeover = toggle("Swim", "", json!([]));
    takeover.takeover = serde_json::from_value(json!({"takes": [
        {"type": "mesh", "mesh": "Hair", "shown": false},
        {"type": "shapeKey", "mesh": "Body", "key": "Coat", "value": 1.0},
    ]}))
    .unwrap();
    c.toggles.push(takeover);
    h.state_mut().state.set_config(c);
    h.run_steps(2);
    setup(&mut h, "Toggles");
    snapshot(&mut h, "warnings-toggles");
    click(&mut h, "Close Clothes");
    assert!(h.query_by_label("2 warnings are in here").is_some());
    snapshot(&mut h, "warnings-folded");
    click(&mut h, "Open Clothes");
    for (label, text) in [
        (
            "Raincoat",
            "Toggle Raincoat uses shape key Gloves_off, which Body doesn't have",
        ),
        ("Styles", "Cycler Styles acts on Braid"),
        ("Swim", "Takeover Swim uses shape key Coat"),
    ] {
        h.get_all(by().label(label).role(Role::Button))
            .next()
            .unwrap()
            .click_accesskit();
        h.run_steps(3);
        // the row's and the action's
        let marks = h.query_all(by().label_contains(text).role(Role::Image));
        assert_eq!(marks.count(), 2, "{label}");
        snapshot(&mut h, &format!("warnings-editor-{label}"));
    }
}

/// With the column headings in the top menu's row (task 159): the triangles leave the columns under their headings, and
/// a marked entry's box says its name in the Label field only, also for a slider and an archived toggle.
#[test]
fn triangles_leave_the_columns_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let mut c = saved_config(&h);
    let grouped = |label: &str, menu: &str, actions: Value| {
        let mut t = toggle(label, menu, actions);
        t.exclusive_groups = vec!["Outfit".into()];
        t
    };
    let gone = json!([mesh("Hair"), key("Body", "Gone")]);
    c.toggles.push(grouped("Shirt", "", json!([mesh("Hair")])));
    c.toggles.push(grouped("Raincoat", "", gone.clone()));
    c.toggles.push(grouped("Boots", "Clothes", gone));
    c.toggles.push(grouped("Scarf", "", json!([mesh("Scarf")])));
    c.shape_keys.push(
        serde_json::from_value(
            json!({"mesh": "Body", "key": "Frown", "purpose": {"type": "slider"}}),
        )
        .unwrap(),
    );
    h.state_mut().state.set_config(c);
    h.run_steps(2);
    setup(&mut h, "Toggles");
    let triangles = |h: &Harness<'_, AvipackApp>, text: &str| {
        h.query_all(by().label_contains(text).role(Role::Image))
            .count()
    };
    for (width, name) in [(1600.0, "wide"), (800.0, "narrow")] {
        h.set_size(egui::vec2(width, 760.0));
        tree_row(&mut h, "Raincoat");
        h.run_steps(3);
        snapshot(&mut h, &format!("159-160-{name}-marked"));
        let row = rect_of(&h, "Raincoat", Role::Button);
        assert_eq!(row.left(), rect_of(&h, "Shirt", Role::Button).left());
        let heading = rect_of(&h, "Default", Role::Label);
        for label in ["Shirt", "Raincoat"] {
            let start = rect_of(&h, &format!("{label} starts on"), Role::CheckBox);
            assert!(
                heading.x_range().contains(start.center().x),
                "{start:?} not under {heading:?}"
            );
        }
        let mark = triangle(&h, "Toggle Raincoat uses").expect("the row's triangle");
        assert!(mark.right() <= row.left());
        // the row's and the action's
        assert_eq!(triangles(&h, "Toggle Raincoat uses"), 2);

        click(&mut h, "Close Clothes");
        h.run_steps(3);
        snapshot(&mut h, &format!("159-160-{name}-closed"));
        let inside = rect_of(&h, "A warning is in here", Role::Image);
        assert!(inside.right() <= rect_of(&h, "Clothes", Role::Button).left());
        assert_eq!(heading, rect_of(&h, "Default", Role::Label));
        click(&mut h, "Open Clothes");

        click(&mut h, "Show the archived entries");
        h.run_steps(3);
        for (label, text) in [("Scarf", "Toggle Scarf acts on"), ("Frown", "Slider Frown")] {
            tree_row(&mut h, label);
            h.run_steps(3);
            snapshot(&mut h, &format!("159-160-{name}-{label}"));
            assert!(triangles(&h, text) >= 1, "{label}");
            let boxed = by().label(label).role(Role::Group);
            assert!(h.query(boxed).is_some(), "{label}");
            let drawn = by().label(label).role(Role::Label);
            assert_eq!(h.query_all(drawn).count(), 0, "{label}");
        }
        click(&mut h, "Hide the archived entries");
    }
}
