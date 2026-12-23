//! Scrolling with the middle mouse button (task 164).

use super::long_lists::{BIG, big_project};
use super::*;
use crate::widgets::{
    Dropdown, MenuEntry, ScrollAreaExt as _, autoscroll_anchor, autoscroll_areas,
    install_autoscroll,
};
use eframe::egui::{PointerButton, Pos2, Rect, ScrollArea, Vec2, pos2, vec2};

fn button<S>(h: &mut Harness<'_, S>, pos: Pos2, button: PointerButton, pressed: bool) {
    h.event(egui::Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: egui::Modifiers::NONE,
    });
    h.step();
}

fn click_at<S>(h: &mut Harness<'_, S>, pos: Pos2, b: PointerButton) {
    h.event(egui::Event::PointerMoved(pos));
    button(h, pos, b, true);
    button(h, pos, b, false);
}

fn move_to<S>(h: &mut Harness<'_, S>, pos: Pos2) {
    h.event(egui::Event::PointerMoved(pos));
    h.step();
}

fn runs<S>(h: &Harness<'_, S>) -> bool {
    autoscroll_anchor(&h.ctx).is_some()
}

/// Sets a window up in its first frame, which has no fonts of ours yet.
fn ready(ui: &egui::Ui) -> bool {
    let first = ui.ctx().cumulative_frame_nr() == 0;
    if first {
        crate::theme::Theme::default().apply(ui.ctx());
        install_autoscroll(ui.ctx());
    }
    !first
}

/// A page (500 x 400) that scrolls down, with a list in it that scrolls both ways, one that shows everything, and a
/// row of buttons; and what was pressed.
#[derive(Default)]
struct Small {
    pressed: usize,
    text: String,
    /// The list is not drawn any more.
    gone: bool,
    /// Scrolled so far: the page, the list.
    page: Vec2,
    list: Vec2,
}

const LIST: Pos2 = pos2(150.0, 100.0);
const SHORT: Pos2 = pos2(150.0, 230.0);
const BUTTON: Pos2 = pos2(100.0, 290.0);
const FIELD: Pos2 = pos2(100.0, 340.0);

fn small(step: f32) -> Harness<'static, Small> {
    let ui = |ui: &mut egui::Ui, s: &mut Small| {
        if !ready(ui) {
            return;
        }
        let at = |ui: &egui::Ui, y: f32, h: f32| {
            Rect::from_min_size(ui.max_rect().min + vec2(0.0, y), vec2(300.0, h))
        };
        let page = ScrollArea::vertical()
            .auto_shrink(false)
            .show_in(ui, "page", |ui| {
                let list = at(ui, 20.0, 160.0);
                if !s.gone {
                    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(list));
                    let out =
                        ScrollArea::both()
                            .auto_shrink(false)
                            .show_both_in(&mut ui, "list", |ui| {
                                ui.allocate_space(vec2(5000.0, 5000.0));
                            });
                    s.list = out.state.unclamped_offset();
                }
                let short = at(ui, 200.0, 60.0);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(short));
                ScrollArea::vertical()
                    .auto_shrink(false)
                    .show_in(&mut child, "short", |ui| {
                        ui.label("all of it");
                    });
                let wide = ui.put(at(ui, 270.0, 40.0), egui::Button::new("Press"));
                s.pressed += usize::from(wide.clicked());
                let field = at(ui, 325.0, 30.0);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field));
                crate::widgets::text_field(&mut child, &mut s.text, "", 280.0, false)
                    .widget_info(|| egui::WidgetInfo::labeled(Role::TextInput, true, "Name"));
                ui.allocate_space(vec2(300.0, 20000.0));
            });
        s.page = page.state.unclamped_offset();
    };
    let mut h = Harness::builder()
        .with_size([500.0, 400.0])
        .with_step_dt(step)
        .build_ui_state(ui, Small::default());
    h.run_steps(3);
    h
}

const FRAME: f32 = 1.0 / 60.0;

#[test]
fn a_middle_click_scrolls_the_area_under_it_until_the_next_click() {
    let mut h = small(FRAME);
    click_at(&mut h, LIST, PointerButton::Middle);
    assert_eq!(autoscroll_anchor(&h.ctx), Some(LIST));
    h.run_steps(5);
    move_to(&mut h, LIST + vec2(6.0, -6.0));
    h.run_steps(5);
    assert_eq!(h.state().list, Vec2::ZERO, "nothing near the anchor");

    // far outside the list, over a button: still the list, both ways, and only it
    move_to(&mut h, BUTTON + vec2(100.0, 0.0));
    h.run_steps(20);
    let list = h.state().list;
    assert!(list.x > 20.0 && list.y > 100.0, "{list:?}");
    assert_eq!(h.state().page, Vec2::ZERO);
    // at its end the page around it doesn't go on
    move_to(&mut h, pos2(150.0, 100_000.0));
    h.run_steps(10);
    assert!(h.state().list.y > 4000.0);
    assert_eq!(h.state().page, Vec2::ZERO);

    // the click that ends it presses nothing, the next one does
    click_at(&mut h, BUTTON, PointerButton::Primary);
    assert!(!runs(&h));
    let list = h.state().list;
    h.run_steps(5);
    assert_eq!(h.state().list, list);
    assert_eq!(h.state().pressed, 0);
    click_at(&mut h, BUTTON, PointerButton::Primary);
    assert_eq!(h.state().pressed, 1);
}

#[test]
fn holding_the_button_scrolls_until_it_is_let_go() {
    let mut h = small(FRAME);
    // over a button of the page: it is not pressed
    move_to(&mut h, BUTTON);
    button(&mut h, BUTTON, PointerButton::Middle, true);
    let far = BUTTON + vec2(0.0, 100.0);
    move_to(&mut h, far);
    h.run_steps(20);
    let page = h.state().page.y;
    assert!(page > 50.0, "{page}");
    button(&mut h, far, PointerButton::Middle, false);
    assert!(!runs(&h));
    let page = h.state().page.y;
    h.run_steps(5);
    assert_eq!(h.state().page.y, page);
    assert_eq!(h.state().list, Vec2::ZERO);
    assert_eq!(h.state().pressed, 0);
}

#[test]
fn an_area_that_shows_everything_leaves_it_to_the_one_around_it() {
    let mut h = small(FRAME);
    click_at(&mut h, SHORT, PointerButton::Middle);
    move_to(&mut h, SHORT + vec2(0.0, 100.0));
    h.run_steps(5);
    assert!(h.state().page.y > 0.0);
}

#[test]
fn other_things_end_it() {
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, 1.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    };
    type End<'a> = &'a dyn Fn(&mut Harness<'_, Small>);
    let ends: [(&str, End<'_>); 4] = [
        ("Escape", &|h| h.key_press(egui::Key::Escape)),
        ("wheel", &|h| h.event(wheel.clone())),
        ("focus", &|h| h.input_mut().focused = false),
        ("gone", &|h| h.state_mut().gone = true),
    ];
    for (name, end) in ends {
        let mut h = small(FRAME);
        click_at(&mut h, LIST, PointerButton::Middle);
        assert!(runs(&h), "{name}");
        move_to(&mut h, BUTTON);
        end(&mut h);
        h.run_steps(3);
        assert!(!runs(&h), "{name}");
        // the pointer is known again where it is
        let at = h.ctx.input(|i| i.pointer.latest_pos());
        assert_eq!(at, Some(BUTTON), "{name}");
    }
}

#[test]
fn as_far_in_a_second_at_any_frame_rate() {
    let after_a_second = |frames: usize| {
        let mut h = small(1.0 / frames as f32);
        click_at(&mut h, LIST, PointerButton::Middle);
        move_to(&mut h, LIST + vec2(0.0, 110.0));
        let start = h.state().list.y;
        h.run_steps(frames);
        h.state().list.y - start
    };
    let (slow, fast) = (after_a_second(30), after_a_second(120));
    // 100 points past the dead zone: 600 points per second
    assert!((slow - 600.0).abs() < 25.0, "{slow}");
    assert!((fast - 600.0).abs() < 25.0, "{fast}");
}

/// Linux sends the selected text along with a middle press: a text field takes it, as without scrolling.
#[test]
fn a_middle_click_that_pastes_into_a_text_field_does_not_scroll() {
    let paste = |h: &mut Harness<'_, Small>, pos: Pos2| {
        move_to(h, pos);
        // both in one frame, as egui-winit sends them
        let events = &mut h.input_mut().events;
        events.push(egui::Event::PointerButton {
            pos,
            button: PointerButton::Middle,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        let text = "Hair".to_owned();
        events.push(egui::Event::MiddleClickPaste { pos, text });
        h.step();
        button(h, pos, PointerButton::Middle, false);
    };
    let mut h = small(FRAME);
    paste(&mut h, FIELD);
    assert!(!runs(&h));
    assert_eq!(h.state().text, "Hair");
    paste(&mut h, LIST);
    assert!(runs(&h));
    assert_eq!(h.state().text, "Hair");
}

#[test]
fn an_open_dropdown_scrolls_and_stays_open() {
    let mut h = Harness::builder()
        .with_size([400.0, 600.0])
        .with_step_dt(FRAME)
        .build_ui_state(
            |ui, current: &mut usize| {
                if !ready(ui) {
                    return;
                }
                let entries: Vec<_> = (0..100)
                    .map(|i| MenuEntry::item(i, format!("Bone {i}")))
                    .collect();
                Dropdown::new("bone", "Bone")
                    .hover("The bone")
                    .show(ui, current, &entries);
            },
            0,
        );
    h.run_steps(2);
    h.get(by().role(Role::ComboBox)).click_accesskit();
    h.run_steps(3);
    let (rect, _) = autoscroll_areas(&h.ctx)[0];
    click_at(&mut h, rect.center(), PointerButton::Middle);
    move_to(&mut h, rect.center() + vec2(0.0, 150.0));
    h.run_steps(20);
    let (_, offset) = autoscroll_areas(&h.ctx)[0];
    assert!(offset.y > 100.0, "{offset:?}");
    click_at(&mut h, rect.center(), PointerButton::Primary);
    assert_eq!(*h.state(), 0, "nothing picked");
    assert_eq!(autoscroll_areas(&h.ctx).len(), 1, "still open");
    click_at(&mut h, rect.center(), PointerButton::Primary);
    assert_ne!(*h.state(), 0);
}

/// A long page builds only the rows in view and corrects its position when others turn out higher or lower (here
/// after the window got narrower): what is in view still moves steadily.
#[test]
fn a_long_page_scrolls_steadily() {
    // the names in view and how high they are
    fn names(h: &Harness<'_, AvipackApp>, page: Rect) -> std::collections::HashMap<String, f32> {
        let named = h.query_all(by().predicate(|n| {
            let label = n.label().or(n.value());
            label.is_some_and(|l| l.starts_with("Material_") || l.starts_with("Key_"))
        }));
        let mut out = std::collections::HashMap::new();
        for n in named.filter(|n| page.contains_rect(n.rect())) {
            let node = n.accesskit_node();
            let name = node.label().or(node.value()).unwrap_or_default();
            out.entry(name).or_insert(n.rect().top());
        }
        out
    }
    let dir = tempfile::tempdir().unwrap();
    let mut h = big_project(dir.path(), &BIG);
    let config = saved_config(&h);
    h.state_mut().views.config.open_lists(&config);
    for page in [SetupTab::Textures, SetupTab::ShapeKeys] {
        h.set_size(vec2(1600.0, 760.0));
        h.state_mut().state.tab = ProjectTab::Setup;
        h.state_mut().state.setup_tab = page;
        h.run_steps(12);
        h.set_size(vec2(1000.0, 760.0));
        h.run_steps(12);
        let areas = autoscroll_areas(&h.ctx);
        // not the setup list: its badges are a little wider than it, but it only scrolls down
        assert_eq!(areas.len(), 1, "{areas:?}");
        let (rect, _) = areas[0];
        let at = rect.center();
        click_at(&mut h, at, PointerButton::Middle);
        assert!(runs(&h), "{page:?}");
        move_to(&mut h, at + vec2(0.0, 60.0));
        h.step();
        let mut before = names(&h, rect);
        let mut compared = 0;
        for step in 0..30 {
            h.step();
            let now = names(&h, rect);
            for (name, y) in &now {
                if let Some(old) = before.get(name) {
                    // 250 points per second, frames of 0.1 seconds at most
                    assert!(
                        (old - y - 25.0).abs() < 1.5,
                        "{page:?} {step} {name}: {old} {y}"
                    );
                    compared += 1;
                }
            }
            before = now;
        }
        assert!(compared > 60, "{page:?}: {compared}");
        click_at(&mut h, at, PointerButton::Middle);
        assert!(!runs(&h));
    }
}

/// In a 3D preview the middle button still moves the view.
#[test]
fn a_preview_keeps_its_middle_button() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Meshes & variants");
    h.run_steps(3);
    let preview = h.get_all(by().role(Role::Canvas)).next().unwrap().rect();
    let at = preview.center();
    move_to(&mut h, at);
    button(&mut h, at, PointerButton::Middle, true);
    assert!(!runs(&h));
    move_to(&mut h, at + vec2(0.0, 40.0));
    assert!(h.ctx.input(|i| i.pointer.middle_down()));
    button(&mut h, at + vec2(0.0, 40.0), PointerButton::Middle, false);
    assert!(!runs(&h));
}

/// Not a check: the marker over a page that scrolls down only, and one that scrolls both ways.
#[test]
#[ignore = "pictures"]
fn autoscroll_pictures() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = big_project(dir.path(), &BIG);
    for (name, width) in [("vertical", 2400.0), ("both", 700.0)] {
        h.set_size(vec2(width, 760.0));
        h.state_mut().state.tab = ProjectTab::Setup;
        h.state_mut().state.setup_tab = SetupTab::Textures;
        h.run_steps(12);
        let (rect, _) = *autoscroll_areas(&h.ctx).last().unwrap();
        click_at(&mut h, rect.center(), PointerButton::Middle);
        move_to(&mut h, rect.center() + vec2(60.0, 120.0));
        h.run_steps(20);
        println!("{name}: {:?}", autoscroll_areas(&h.ctx));
        snapshot(&mut h, &format!("autoscroll-{name}"));
        click_at(&mut h, rect.center(), PointerButton::Middle);
    }
}
