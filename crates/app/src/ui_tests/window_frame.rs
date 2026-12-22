//! The title bar (task 138): the window commands the bar, its buttons and the window's edges send. macOS keeps the
//! system's buttons and edges.
#![cfg(not(target_os = "macos"))]

use super::*;
use eframe::egui::{Pos2, ResizeDirection, ViewportCommand, ViewportId, pos2};

/// The window commands of the last frame.
fn commands(h: &Harness<'_, AvipackApp>) -> Vec<ViewportCommand> {
    h.output().viewport_output[&ViewportId::ROOT]
        .commands
        .clone()
}

fn button(h: &mut Harness<'_, AvipackApp>, at: Pos2, pressed: bool) -> Vec<ViewportCommand> {
    h.input_mut().events.push(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    });
    h.step();
    commands(h)
}

fn hover(h: &mut Harness<'_, AvipackApp>, at: Pos2) -> Vec<ViewportCommand> {
    h.hover_at(at);
    h.step();
    let sent = commands(h);
    h.step();
    sent
}

/// Everything sent by a press at `from`, a move by 40 points down and the release; one second after what came before,
/// so it never counts as a double click.
fn drag(h: &mut Harness<'_, AvipackApp>, from: Pos2) -> Vec<ViewportCommand> {
    later(h);
    let mut sent = hover(h, from);
    sent.extend(button(h, from, true));
    sent.extend(hover(h, from + egui::vec2(0.0, 40.0)));
    sent.extend(button(h, from + egui::vec2(0.0, 40.0), false));
    sent
}

fn later(h: &mut Harness<'_, AvipackApp>) {
    let now = h.ctx.input(|i| i.time);
    h.input_mut().time = Some(now + 1.0);
    h.step();
    h.input_mut().time = None;
}

fn double_click(h: &mut Harness<'_, AvipackApp>, at: Pos2) -> Vec<ViewportCommand> {
    later(h);
    hover(h, at);
    let mut sent = Vec::new();
    for pressed in [true, false, true, false] {
        // the harness's own frames are too far apart for a double click
        let now = h.ctx.input(|i| i.time);
        h.input_mut().time = Some(now + 0.05);
        sent.extend(button(h, at, pressed));
    }
    h.input_mut().time = None;
    sent
}

fn click_button(h: &mut Harness<'_, AvipackApp>, label: &str) -> Vec<ViewportCommand> {
    let at = window_button(h, label).center();
    later(h);
    hover(h, at);
    button(h, at, true);
    button(h, at, false)
}

fn window_button(h: &Harness<'_, AvipackApp>, label: &str) -> egui::Rect {
    h.get(by().role(Role::Button).label(label)).rect()
}

fn set_maximized(h: &mut Harness<'_, AvipackApp>, maximized: bool) {
    h.input_mut()
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .maximized = Some(maximized);
    h.run_steps(2);
}

fn resizes(sent: &[ViewportCommand]) -> Vec<ResizeDirection> {
    sent.iter()
        .filter_map(|c| match c {
            ViewportCommand::BeginResize(d) => Some(*d),
            _ => None,
        })
        .collect()
}

fn project(dir: &Path) -> Harness<'static, AvipackApp> {
    let mut h = harness(app(dir));
    h.run_steps(2);
    click(&mut h, "New avatar");
    assert!(h.state().state.project.is_some());
    h
}

/// The middle of the empty space between the platform chips and Settings.
fn free_space(h: &Harness<'_, AvipackApp>) -> (Pos2, f32) {
    let left = h
        .get_all(by().role(Role::CheckBox).label("Resonite"))
        .map(|n| n.rect().right())
        .fold(0.0, f32::max);
    let settings = h.get(by().role(Role::Button).label("Settings")).rect();
    (
        pos2((left + settings.left()) / 2.0, settings.center().y),
        settings.left() - left,
    )
}

#[test]
fn the_window_buttons_send_their_commands() {
    let dir = tempfile::tempdir().unwrap();
    // the start screen has the bar too
    let mut h = harness(app(dir.path()));
    h.run_steps(2);
    snapshot(&mut h, "title-bar-start");
    assert_eq!(
        click_button(&mut h, "Minimize window"),
        [ViewportCommand::Minimized(true)]
    );
    assert_eq!(
        click_button(&mut h, "Maximize window"),
        [ViewportCommand::Maximized(true)]
    );
    assert_eq!(
        click_button(&mut h, "Close window"),
        [ViewportCommand::Close]
    );
    set_maximized(&mut h, true);
    assert_eq!(
        click_button(&mut h, "Restore window"),
        [ViewportCommand::Maximized(false)]
    );
}

#[test]
fn only_empty_bar_space_moves_and_maximizes_the_window() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = project(dir.path());
    snapshot(&mut h, "title-bar-project");
    let (free, _) = free_space(&h);
    assert_eq!(drag(&mut h, free), [ViewportCommand::StartDrag]);
    assert_eq!(
        double_click(&mut h, free),
        [ViewportCommand::Maximized(true)]
    );
    set_maximized(&mut h, true);
    assert_eq!(
        double_click(&mut h, free),
        [ViewportCommand::Maximized(false)]
    );
    set_maximized(&mut h, false);

    // the controls take clicks only, some are greyed out: a drag that starts on them must not reach the bar
    let menu = h
        .get(by().role(Role::ComboBox).value("New avatar"))
        .rect()
        .center();
    let chip = h
        .get(by().role(Role::CheckBox).label("Resonite"))
        .rect()
        .center();
    let settings = h
        .get(by().role(Role::Button).label("Settings"))
        .rect()
        .center();
    let close = window_button(&h, "Close window").center();
    for at in [menu, chip, settings, close] {
        assert_eq!(drag(&mut h, at), [], "{at:?}");
    }

    // a dialog covers the bar, the window still moves and closes
    project_menu(&mut h, "Rename…");
    h.run_steps(2);
    assert!(h.state().state.dialog.is_some());
    assert_eq!(drag(&mut h, free), [ViewportCommand::StartDrag]);
    assert_eq!(
        click_button(&mut h, "Close window"),
        [ViewportCommand::Close]
    );
    assert!(h.state().state.dialog.is_some());
}

#[test]
fn the_edges_resize_unless_maximized() {
    use ResizeDirection::*;
    let dir = tempfile::tempdir().unwrap();
    let mut h = project(dir.path());
    // a used window button comes to the front of its order: the edges still work after it
    click_button(&mut h, "Minimize window");
    let (r, b) = (1099.0, 759.0);
    let edges = [
        (pos2(500.0, 1.0), North),
        (pos2(500.0, b), South),
        (pos2(1.0, 300.0), West),
        (pos2(r, 300.0), East),
        (pos2(1.0, 1.0), NorthWest),
        (pos2(r, 1.0), NorthEast),
        (pos2(1.0, b), SouthWest),
        (pos2(r, b), SouthEast),
        // along the side of a corner too
        (pos2(r, b - 9.0), SouthEast),
    ];
    for (at, direction) in edges {
        assert_eq!(resizes(&drag(&mut h, at)), [direction], "{at:?}");
    }
    // a few pixels in, the window's content has the pointer
    for at in [pos2(1092.0, 300.0), pos2(1092.0, 752.0), pos2(500.0, 7.0)] {
        assert_eq!(resizes(&drag(&mut h, at)), [], "{at:?}");
    }
    set_maximized(&mut h, true);
    for (at, _) in edges {
        assert_eq!(resizes(&drag(&mut h, at)), [], "{at:?}");
    }
}

#[test]
fn a_narrow_window_keeps_its_buttons_and_space_to_drag_by() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path());
    app.state.set_updates(Arc::new(StubUpdates {
        newer: Some("9.9.9"),
        ..StubUpdates::none()
    }));
    let mut h = harness(app);
    h.run_steps(2);
    finish_update(&mut h);
    click(&mut h, "New avatar");
    let name = "A project with a very long name that no title bar has room for";
    h.state_mut().state.rename_project(name);
    for width in [1100.0, 800.0, 640.0, 480.0] {
        h.set_size(egui::vec2(width, 500.0));
        h.run_steps(3);
        snapshot(&mut h, &format!("title-bar-{width}"));
        let minimize = window_button(&h, "Minimize window");
        let close = window_button(&h, "Close window");
        assert!(close.right() <= width, "{width}: {close:?}");
        let settings = h.get(by().role(Role::Button).label("Settings")).rect();
        assert!(settings.right() <= minimize.left(), "{width}");
        let update = h
            .get(by().role(Role::Button).label("Update to 9.9.9"))
            .rect();
        let chip = h.get(by().role(Role::CheckBox).label("Resonite")).rect();
        assert!(
            update.left() - chip.right() >= 32.0,
            "{width}: {update:?} {chip:?}"
        );
        let free = pos2((chip.right() + update.left()) / 2.0, chip.center().y);
        assert_eq!(drag(&mut h, free), [ViewportCommand::StartDrag], "{width}");
        assert!(
            h.query(by().role(Role::ComboBox).value(name)).is_some(),
            "{width}"
        );
    }
}

/// The title bar and the tab bar under it: the same height, their controls in the middle with the same space around.
#[test]
fn the_title_bar_and_the_tab_bar_are_the_same_size() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let m = crate::theme::metrics(&h.ctx);
    let title = window_button(&h, "Close window");
    // the tab bar ends where the page starts: at the setup list's edge
    let edge = by().role(Role::Splitter).label("Resize the setup list");
    let page = h.get(edge).rect().top();
    let line = 1.0;
    assert_eq!(title.height(), m.bar_height() + line);
    assert_eq!(page - title.bottom(), title.height());
    let name = h
        .state()
        .state
        .project
        .as_ref()
        .unwrap()
        .project
        .info()
        .name
        .clone();
    for (role, control, top) in [
        (Role::ComboBox, name.as_str(), title.top()),
        (Role::CheckBox, "Resonite", title.top()),
        (Role::Button, "Settings", title.top()),
        (Role::Tab, "Avatar setup", title.bottom()),
        (Role::Tab, "Build", title.bottom()),
    ] {
        let by = by().role(role);
        let by = if role == Role::ComboBox {
            by.value(control)
        } else {
            by.label(control)
        };
        let rect = h.get_all(by).next().unwrap().rect();
        assert_eq!(rect.top() - top, m.bar_padding, "{control}");
        assert_eq!(rect.height(), m.row_height, "{control}");
    }
    let app_name = h.get_all_by_label("Avipack").next().unwrap().rect();
    let tab = h.get(by().role(Role::Tab).label("Inputs")).rect();
    assert_eq!(app_name.left(), tab.left());
}
