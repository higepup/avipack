//! The Avatar setup's list: resized by its edge and collapsed to its icons (tasks 142, 155).

use super::*;
use crate::views::setup_nav::badge_count;
use avipack_core::derived::{Severity, Warning};
use eframe::egui::{Pos2, pos2, vec2};

const EDGE: &str = "Resize the setup list";

fn entry(h: &Harness<'_, AvipackApp>, name: &str) -> egui::Rect {
    h.get_all(by().role(Role::Button).label(name))
        .next()
        .unwrap_or_else(|| panic!("no entry {name}"))
        .rect()
}

/// Where the window's content starts, inside its frame.
const LEFT: f32 = 8.0;

/// The list's width: where its edge is.
fn edge(h: &Harness<'_, AvipackApp>) -> f32 {
    let node = h.get(by().role(Role::Splitter).label(EDGE));
    node.rect().center().x - LEFT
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

/// Takes the edge a little beside its middle.
fn press(h: &mut Harness<'_, AvipackApp>) {
    let at = pos2(LEFT + edge(h) + 2.0, 400.0);
    h.hover_at(at);
    h.step();
    button(h, at, true);
}

/// The held edge with the pointer taking it to `x`: whether the list is collapsed, and where the edge is then.
fn hold(h: &mut Harness<'_, AvipackApp>, x: f32) -> (bool, f32) {
    h.hover_at(pos2(LEFT + x + 2.0, 420.0));
    h.run_steps(3);
    let cursor = h.output().platform_output.cursor_icon;
    assert_eq!(cursor, egui::CursorIcon::ResizeHorizontal);
    (h.state().state.settings.setup_nav_collapsed, edge(h))
}

fn release(h: &mut Harness<'_, AvipackApp>, x: f32) {
    button(h, pos2(LEFT + x + 2.0, 420.0), false);
    h.run_steps(2);
}

fn drag(h: &mut Harness<'_, AvipackApp>, x: f32) {
    press(h);
    hold(h, x);
    release(h, x);
}

fn double_click(h: &mut Harness<'_, AvipackApp>) {
    let at = pos2(LEFT + edge(h), 400.0);
    h.hover_at(at);
    h.step();
    let now = h.ctx.input(|i| i.time);
    for (n, pressed) in [true, false, true, false].into_iter().enumerate() {
        // the harness's own frames are too far apart for a double click
        h.input_mut().time = Some(now + 1.0 + 0.05 * n as f64);
        button(h, at, pressed);
    }
    h.input_mut().time = None;
    h.run_steps(3);
}

/// The list's width and whether it is collapsed, in the settings file.
fn saved(h: &Harness<'_, AvipackApp>) -> (Option<f64>, bool) {
    let storage = h.state().state.storage.as_ref().unwrap();
    let s = storage.read_settings().unwrap().unwrap_or_default();
    (s["setupNavWidth"].as_f64(), s["setupNavCollapsed"] == true)
}

#[test]
fn the_edge_resizes_collapses_and_expands_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Toggles");
    h.run_steps(2);
    let usual = edge(&h);

    drag(&mut h, 320.0);
    assert_eq!((edge(&h), saved(&h)), (320.0, (Some(320.0), false)));
    snapshot(&mut h, "setup-list-wide");

    // one drag: narrower, to the icons, back, and to the icons again; saved only when it is let go
    press(&mut h);
    assert_eq!(hold(&mut h, 200.0), (false, 200.0));
    assert_eq!(hold(&mut h, 150.0), (false, 180.0), "the narrowest");
    assert_eq!(hold(&mut h, 115.0), (false, 180.0));
    assert_eq!(hold(&mut h, 105.0), (true, 50.0));
    assert_eq!(hold(&mut h, 125.0), (true, 50.0), "no flicker");
    assert_eq!(hold(&mut h, 240.0), (false, 240.0));
    assert_eq!(hold(&mut h, 20.0), (true, 50.0));
    assert_eq!(saved(&h), (Some(320.0), false));
    release(&mut h, 20.0);
    assert_eq!(saved(&h), (Some(320.0), true));

    // the icons' edge opens it again, as wide as before with a double-click; another puts the usual width back
    double_click(&mut h);
    assert_eq!((edge(&h), saved(&h)), (320.0, (Some(320.0), false)));
    double_click(&mut h);
    assert_eq!((edge(&h), saved(&h)), (usual, (None, false)));
    drag(&mut h, 20.0);
    assert_eq!(saved(&h), (None, true));
    drag(&mut h, 2000.0);
    assert_eq!((edge(&h), saved(&h)), (400.0, (Some(400.0), false)));

    // a smaller window narrows the list, not what is saved
    h.set_size(vec2(600.0, 760.0));
    h.run_steps(3);
    assert_eq!(
        (edge(&h), saved(&h)),
        (600.0 - 2.0 * LEFT - 320.0, (Some(400.0), false))
    );
    snapshot(&mut h, "setup-list-small-window");
    h.set_size(vec2(1100.0, 760.0));
    h.run_steps(3);
    assert_eq!(edge(&h), 400.0);
    drop(h);
    assert_eq!(app(dir.path()).state.settings.setup_nav_width, Some(400.0));
}

/// The groups' headings, and no empty one for a project that isn't made for Resonite.
#[test]
fn the_list_without_resonite() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Toggles");
    checkbox_nth(&mut h, "Resonite", 0);
    h.run_steps(2);
    assert!(h.query_by_label("AVATAR").is_some());
    assert!(h.query_by_label("RESONITE").is_none());
    snapshot(&mut h, "setup-list-no-resonite");
    drag(&mut h, 20.0);
    snapshot(&mut h, "setup-list-no-resonite-collapsed");
}

#[test]
fn the_setup_list_collapses_to_icons_and_stays_so() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Toggles");
    let badge = "Warnings you can fix here";
    let warning = |code: &str| Warning {
        severity: Severity::Warning,
        code: code.into(),
        args: Default::default(),
        subject: None,
    };
    h.state_mut().state.project.as_mut().unwrap().last_build =
        Some(crate::generate::GenerateResult {
            out_dir: PathBuf::new(),
            files: Vec::new(),
            warnings: [
                "warn-resonite-collider-plane",
                "warn-resonite-collider-plane",
                "warn-resonite-no-humanoid",
            ]
            .map(warning)
            .into(),
            decimation: Vec::new(),
            exported_meshes: Vec::new(),
            finished: std::time::SystemTime::now(),
        });
    h.run_steps(2);
    let count = badge_count(&h.state().state, Some(SetupTab::PhysBones));
    assert!(count >= 2);
    let warned = format!("{count} warnings you can fix here");
    let badges = h.query_all_by_label(badge).count();
    let names = [
        "Meshes & variants",
        "Toggles",
        "Textures",
        "Assets",
        "Avatar Standards",
        "In-world avatar",
    ];
    let wide = names.map(|n| entry(&h, n));
    snapshot(&mut h, "setup-list-expanded");

    // by keyboard: the edge keeps the focus in both forms
    h.get(by().role(Role::Splitter).label(EDGE)).focus();
    h.run_steps(2);
    let at = edge(&h);
    let left = |h: &mut Harness<'_, AvipackApp>| {
        h.key_press(egui::Key::ArrowLeft);
        h.run_steps(3);
        (h.state().state.settings.setup_nav_collapsed, edge(h))
    };
    assert_eq!(left(&mut h), (false, at - 16.0));
    for width in [200.0, 184.0, 180.0] {
        assert_eq!(left(&mut h), (false, width));
    }
    snapshot(&mut h, "setup-list-narrowest");
    assert_eq!(left(&mut h), (true, 50.0));
    h.key_press(egui::Key::ArrowRight);
    h.run_steps(3);
    assert_eq!(edge(&h), 180.0);
    assert_eq!(left(&mut h), (true, 50.0));
    assert!(saved(&h).1);
    // the rows keep their heights and places, only narrower
    for (name, wide) in names.iter().zip(wide) {
        let icon = entry(&h, name);
        assert_eq!(icon.y_range(), wide.y_range(), "{name}");
        assert!(icon.width() < 40.0, "{name}: {icon:?}");
    }

    // the badge is a dot on the icon: only the tab's own badge is left, the count is in the entry's description
    assert_eq!(h.query_all_by_label(badge).count(), 1);
    assert!(badges > 1);
    let bones = h.get(by().role(Role::Button).label("Bones"));
    assert_eq!(bones.accesskit_node().description(), Some(warned.clone()));
    snapshot(&mut h, "setup-list-collapsed");

    // an icon opens its page, with the mouse and with the keyboard; its name shows on hover
    let at = entry(&h, "Bones").center();
    h.hover_at(at);
    h.run_steps(60);
    snapshot(&mut h, "setup-list-collapsed-hover");
    assert!(
        h.query_by_label(&warned).is_some(),
        "the name and the warnings on hover"
    );
    click_nth(&mut h, Role::Button, "Textures", 0);
    assert_eq!(h.state().state.setup_tab, SetupTab::Textures);
    h.get(by().role(Role::Button).label("In-world avatar"))
        .focus();
    h.run_steps(1);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().state.setup_tab, SetupTab::Link);
    drop(h);

    // the next start has it collapsed too
    let app = app(dir.path());
    assert!(app.state.settings.setup_nav_collapsed);
}
