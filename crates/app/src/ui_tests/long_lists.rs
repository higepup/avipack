//! Task 154: long lists. A made-up avatar with hundreds of bones, shape keys, materials and toggles.

use super::*;
use avipack_core::derived::DerivedData;
use serde_json::json;

/// How many of each the made-up avatar has.
pub(super) struct Size {
    bones: usize,
    keys: usize,
    meshes: usize,
    textures: usize,
    toggles: usize,
    chains: usize,
}

pub(super) const BIG: Size = Size {
    bones: 600,
    keys: 400,
    meshes: 60,
    textures: 150,
    toggles: 200,
    chains: 80,
};

pub(super) fn big_derived(s: &Size) -> DerivedData {
    let axes = json!([[1, 0, 0], [0, 0, 1]]);
    let mut bones = vec![
        json!({"name": "Hips", "head": [0, 0, 0.95], "axes": axes}),
        json!({"name": "Spine", "parent": "Hips", "head": [0, 0, 1.15], "axes": axes}),
        json!({"name": "Head", "parent": "Spine", "head": [0, 0, 1.48], "axes": axes}),
    ];
    // strands of five bones under the head
    for i in 0..s.bones - bones.len() {
        let (strand, at) = (i / 5, i % 5);
        let parent = match at {
            0 => "Head".to_owned(),
            _ => format!("Strand_{strand:03}_{}", at - 1),
        };
        bones.push(json!({
            "name": format!("Strand_{strand:03}_{at}"), "parent": parent,
            "head": [0.001 * strand as f32, 0.05 * at as f32, 1.6], "axes": axes,
        }));
    }
    let meshes: Vec<_> = (0..s.meshes)
        .map(|m| {
            let n = if m == 0 { s.keys } else { 2 };
            let keys: Vec<_> = (0..n)
                .map(|k| json!({"name": format!("Key_{k:03}"), "movesVertices": true}))
                .collect();
            json!({
                "name": format!("Mesh_{m:02}"), "materialSlots": [format!("Material_{m:02}")],
                "vertices": 1200, "triangles": 2000, "uvLayers": ["UVMap"], "shapeKeys": keys,
            })
        })
        .collect();
    let materials: Vec<_> = (0..s.meshes)
        .map(|m| json!({"name": format!("Material_{m:02}")}))
        .collect();
    let textures: Vec<_> = (0..s.textures)
        .map(|t| {
            let role = if t < s.meshes {
                json!("baseColor")
            } else {
                json!(null)
            };
            json!({"role": role, "image": {
                "path": format!("/textures/Material_{t:02}_BaseMap.png"), "format": "png",
                "width": 1024, "height": 1024, "bitDepth": 8, "hasContent": true,
            }})
        })
        .collect();
    let warnings: Vec<_> = (0..s.textures)
        .map(|t| {
            json!({"severity": "warning", "code": "warn-assign-file-unused",
                "args": {"file": format!("Texture_{t}.png")}})
        })
        .collect();
    let d = json!({
        "formatVersion": 1,
        "model": {
            "kind": "blend",
            "armature": {"name": "Armature", "bones": bones},
            "meshes": meshes,
            "materials": materials,
        },
        "textureFiles": textures,
        "warnings": warnings,
    });
    DerivedData::from_json(&d.to_string()).expect("made-up derived data")
}

/// A project with the made-up avatar read.
pub(super) fn big_project(dir: &Path, s: &Size) -> Harness<'static, AvipackApp> {
    use avipack_core::config::{PhysBoneChain, PhysBoneCollider};
    let mut h = derived_project(dir, &[]);
    read_inputs(&mut h);
    let state = &mut h.state_mut().state;
    state.project.as_mut().unwrap().derived = Some(big_derived(s));
    state.revision += 1;
    state.fill_config_from_defaults();
    let mut c = state.project.as_ref().unwrap().config.clone().unwrap();
    c.toggles = (0..s.toggles)
        .map(|i| {
            serde_json::from_value::<Toggle>(json!({
                "label": format!("Toggle_{i:03}"), "menu": format!("Menu {}", i / 20),
                "actions": [{"type": "mesh", "mesh": format!("Mesh_{:02}", i % s.meshes), "on": true}],
            }))
            .expect("a toggle")
        })
        .collect();
    c.physbones.chains = (0..s.chains)
        .map(|i| {
            serde_json::from_value::<PhysBoneChain>(json!({"rootBone": format!("Strand_{i:03}_0")}))
                .expect("a chain")
        })
        .collect();
    c.physbones.colliders = (0..s.chains)
        .map(|i| {
            serde_json::from_value::<PhysBoneCollider>(json!({
                "name": format!("Collider {i}"), "bone": "Head",
                "shape": {"type": "sphere", "radius": 0.1},
            }))
            .expect("a collider")
        })
        .collect();
    state.set_config(c);
    h
}

/// A custom space with `n` variables, every fifth one a new slot, the others slots.
fn custom_space(n: usize) -> avipack_core::config::CustomSpace {
    use avipack_core::config::{CustomSpace, CustomValue, CustomVariable, SlotRef};
    let variables = (0..n)
        .map(|i| {
            let slot = SlotRef::Bone {
                bone: format!("Strand_{i:03}_0"),
            };
            let value = if i % 5 == 0 {
                CustomValue::NewSlot {
                    slot,
                    suffix: format!("New {i}"),
                    color: None,
                    position: [0.0; 3],
                    rotation: [0.0; 3],
                }
            } else {
                CustomValue::Slot { slot }
            };
            CustomVariable {
                name: format!("Variable.{i:03}"),
                value,
            }
        })
        .collect();
    CustomSpace {
        name: "Example".into(),
        variables,
        ..Default::default()
    }
}

/// Not a check: prints how long a frame of each page takes with the made-up avatar. Without a window: the pass
/// (layout and views) and egui's tessellation, no GPU.
/// `cargo test --release -p avipack frame_times -- --ignored --nocapture`
#[test]
#[ignore = "a measurement"]
fn frame_times() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = big_project(dir.path(), &BIG);
    let app = std::mem::replace(h.state_mut(), app(&dir.path().join("other")));
    drop(h);
    let mut app = app;
    app.state.mark_theme_changed();
    app.state.tab = ProjectTab::Setup;
    let ctx = egui::Context::default();
    // what a screen reader (or anything else that asks Windows for the window's controls) switches on
    if std::env::var_os("AVIPACK_ACCESSKIT").is_some() {
        ctx.enable_accesskit();
    }
    let mut time = 0.0;
    let mut frame = |app: &mut AvipackApp, events: Vec<egui::Event>| {
        time += 1.0 / 60.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1900.0, 1000.0),
            )),
            time: Some(time),
            events,
            ..Default::default()
        };
        let t = Instant::now();
        let out = ctx.run_ui(input, |ui| app.frame(ui));
        let pass = t.elapsed();
        let t = Instant::now();
        let shapes = out.shapes.len();
        let meshes = ctx.tessellate(out.shapes, out.pixels_per_point);
        std::hint::black_box(&meshes);
        let mut textures = out.textures_delta;
        textures.clear();
        let nodes = out
            .platform_output
            .accesskit_update
            .map_or(0, |u| u.nodes.len());
        let repaints = out
            .viewport_output
            .values()
            .any(|v| v.repaint_delay.is_zero());
        (pass, t.elapsed(), shapes, nodes, repaints)
    };
    let mut page = |app: &mut AvipackApp, name: &str| {
        for _ in 0..30 {
            frame(app, vec![]);
        }
        let mut measure = |app: &mut AvipackApp, scroll: f32| {
            let n = 60;
            let mut pass = vec![];
            let mut tess = vec![];
            let (mut shapes, mut nodes, mut repaints) = (0, 0, 0);
            for _ in 0..n {
                let events = if scroll == 0.0 {
                    vec![]
                } else {
                    vec![
                        egui::Event::PointerMoved(egui::pos2(500.0, 500.0)),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(0.0, -scroll),
                            phase: egui::TouchPhase::Move,
                            source: egui::MouseWheelSource::Wheel,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ]
                };
                let (p, t, s, a, r) = frame(app, events);
                pass.push(p.as_secs_f64() * 1e3);
                tess.push(t.as_secs_f64() * 1e3);
                shapes = s;
                nodes = a;
                repaints += usize::from(r);
            }
            pass.sort_by(f64::total_cmp);
            tess.sort_by(f64::total_cmp);
            format!(
                "pass {:6.2} (max {:6.2}) tess {:5.2} shapes {:5} nodes {:5} repaints {:2}",
                pass[n / 2],
                pass[n - 1],
                tess[n / 2],
                shapes,
                nodes,
                repaints
            )
        };
        let still = measure(app, 0.0);
        let scrolling = measure(app, 60.0);
        println!("{name:29} still {still} | scrolling {scrolling}");
    };
    println!(
        "bones {} keys {} meshes {} textures {} toggles {} chains {}",
        BIG.bones, BIG.keys, BIG.meshes, BIG.textures, BIG.toggles, BIG.chains
    );
    for (name, tab) in [
        ("Meshes & variants", SetupTab::Variants),
        ("Shape keys", SetupTab::ShapeKeys),
        ("Toggles", SetupTab::Toggles),
        ("Bones", SetupTab::PhysBones),
        ("Textures", SetupTab::Textures),
        ("Resonite Avatar", SetupTab::Resonite(ResonitePage::Avatar)),
        ("Resonite Assets", SetupTab::Resonite(ResonitePage::Assets)),
        (
            "Standards, parts closed",
            SetupTab::Resonite(ResonitePage::Standards),
        ),
    ] {
        app.state.setup_tab = tab;
        page(&mut app, name);
    }
    use avipack_core::resonite::standard::{Context, Found, entries};
    for (name, parts) in [
        ("Standards, Bones open", vec![Context::Bones]),
        ("Standards, Materials open", vec![Context::Materials]),
        ("Standards, Renderers open", vec![Context::Renderers]),
        ("Standards, all open", Context::ALL.to_vec()),
    ] {
        app.views.config.open_standards(&parts);
        page(&mut app, name);
    }
    app.views.config.open_standards(&[]);
    // many variables of the user's own
    let mut c = app.state.project.as_ref().unwrap().config.clone().unwrap();
    c.resonite.custom_spaces = vec![custom_space(150)];
    app.state.set_config(c.clone());
    page(&mut app, "Standards, 150 own variables");
    c.resonite.custom_spaces.clear();
    // a chain with every bone, its values per bone
    c.physbones.chains[0].root_bone = "Head".into();
    c.physbones.chains[0].dynamic_bone = Some(Default::default());
    app.state.set_config(c.clone());
    app.state.setup_tab = SetupTab::PhysBones;
    page(&mut app, "Bones, a chain of all");
    app.views.config.open_lists(&c);
    app.state.setup_tab = SetupTab::ShapeKeys;
    page(&mut app, "Shape keys, open");
    app.state.setup_tab = SetupTab::Textures;
    page(&mut app, "Textures, unused open");
    for (name, tab) in [
        ("Inputs", ProjectTab::Inputs),
        ("Statistics", ProjectTab::Statistics),
        ("Build", ProjectTab::Build),
    ] {
        app.state.tab = tab;
        page(&mut app, name);
    }
    app.state.messages_open = true;
    page(&mut app, "Build, messages open");
    open_menu_time();
    let open = app.state.project.as_ref().unwrap();
    let (c, d) = (
        open.config.as_ref().unwrap(),
        open.derived.as_ref().unwrap(),
    );
    let time = |name: &str, f: &mut dyn FnMut()| {
        let t = Instant::now();
        for _ in 0..50 {
            f();
        }
        println!("{name:28} {:.3} ms", t.elapsed().as_secs_f64() * 1e3 / 50.0);
    };
    time("config clone", &mut || {
        std::hint::black_box(c.clone());
    });
    time("config ==", &mut || {
        std::hint::black_box(c == &c.clone());
    });
    time("Found::of", &mut || {
        std::hint::black_box(Found::of(c, d));
    });
    let found = Found::of(c, d);
    let plan = avipack_core::textures::repack::plan(d, c);
    time("performance::estimate", &mut || {
        std::hint::black_box(avipack_core::performance::estimate(d, c, &plan, None));
    });
    time("textures::assign", &mut || {
        std::hint::black_box(avipack_core::textures::assign::assign(d, &c.textures));
    });
    time("resonite menu_items", &mut || {
        std::hint::black_box(avipack_core::resonite::toggles::menu_items(c, d, None));
    });
    time("resonite avatar missing", &mut || {
        std::hint::black_box(avipack_core::resonite::avatar::missing(c, None, d));
    });
    time("rules::defaults", &mut || {
        std::hint::black_box(avipack_core::rules::defaults("Example", d));
    });
    time("entries", &mut || {
        std::hint::black_box(entries(&c.resonite.standard, &found));
    });
}

/// The made-up avatar's Avatar Standards page with these parts open.
fn standards(
    dir: &Path,
    parts: &[avipack_core::resonite::standard::Context],
) -> Harness<'static, AvipackApp> {
    let mut h = big_project(dir, &BIG);
    let state = &mut h.state_mut().state;
    state.tab = ProjectTab::Setup;
    state.setup_tab = SetupTab::Resonite(ResonitePage::Standards);
    h.state_mut().views.config.open_standards(parts);
    h.run_steps(12);
    h
}

/// Turns the wheel over the page by `down` points.
fn wheel(h: &mut Harness<'_, AvipackApp>, down: f32) {
    let to = egui::pos2(500.0, 450.0);
    h.event(egui::Event::PointerMoved(to));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -down),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    });
    // off the rows again: no hover in the picture
    h.run_steps(30);
    h.event(egui::Event::PointerMoved(egui::pos2(5.0, 755.0)));
    h.run_steps(12);
}

/// Not a check: pictures of long lists at their start, middle and end.
#[test]
#[ignore = "pictures"]
fn long_list_pictures() {
    use avipack_core::resonite::standard::Context;
    let shoot = |h: &mut Harness<'_, AvipackApp>, name: &str| {
        for (at, down) in [("1-start", -1e6), ("2-middle", 6000.0), ("3-end", 1e6)] {
            wheel(h, down);
            snapshot(h, &format!("{name}-{at}"));
        }
    };
    let dir = tempfile::tempdir().unwrap();
    let mut h = standards(dir.path(), &[Context::Bones]);
    shoot(&mut h, "bones");
    h.state_mut().views.config.open_standards(&Context::ALL);
    shoot(&mut h, "all-parts");
    h.state_mut().views.config.open_standards(&[]);
    let mut c = saved_config(&h);
    c.resonite.custom_spaces = vec![custom_space(150)];
    c.physbones.chains[0].root_bone = "Head".into();
    c.physbones.chains[0].dynamic_bone = Some(Default::default());
    h.state_mut().state.set_config(c.clone());
    shoot(&mut h, "variables");
    h.state_mut().views.config.open_lists(&c);
    for (name, tab) in [
        ("meshes", SetupTab::Variants),
        ("shape-keys", SetupTab::ShapeKeys),
        ("chains", SetupTab::PhysBones),
        ("textures", SetupTab::Textures),
        ("resonite-avatar", SetupTab::Resonite(ResonitePage::Avatar)),
    ] {
        h.state_mut().state.setup_tab = tab;
        h.run_steps(8);
        shoot(&mut h, name);
    }
    h.state_mut().state.tab = ProjectTab::Statistics;
    h.run_steps(8);
    shoot(&mut h, "statistics");
}

/// The frame of an open dropdown with 600 entries.
fn open_menu_time() {
    use crate::widgets::{Dropdown, MenuEntry};
    let ctx = egui::Context::default();
    crate::theme::Theme::default().apply(&ctx);
    let entries: Vec<_> = (0..600)
        .map(|i| MenuEntry::item(i, format!("Strand_{i:03}")))
        .collect();
    let mut current = 0;
    let mut times = vec![];
    for i in 0..90 {
        let at = egui::pos2(40.0, 18.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 800.0),
            )),
            time: Some(f64::from(i) / 60.0),
            events: match i {
                5 => vec![egui::Event::PointerMoved(at)],
                6 => vec![button(true)],
                7 => vec![button(false)],
                _ => vec![],
            },
            ..Default::default()
        };
        let t = Instant::now();
        let mut out = ctx.run_ui(input, |ui| {
            Dropdown::new("menu", "menu")
                .width(200.0)
                .show(ui, &mut current, &entries);
        });
        out.textures_delta.clear();
        times.push(t.elapsed().as_secs_f64() * 1e3);
    }
    assert!(egui::Popup::is_any_open(&ctx));
    let mut open = times.split_off(30);
    open.sort_by(f64::total_cmp);
    println!("a menu of 600 open           pass {:6.2}", open[30]);
}

/// The middle of the first widget labelled `label`, if it was drawn.
fn place(h: &Harness<'_, AvipackApp>, label: &str) -> Option<egui::Rect> {
    h.query_all(by().label(label)).next().map(|n| n.rect())
}

/// Scrolled, only the rows around the view are built, and an edit, its undo and another avatar show at once.
#[test]
fn a_long_list_builds_what_is_in_view_and_never_shows_old_values() {
    use avipack_core::resonite::standard::Context;
    let dir = tempfile::tempdir().unwrap();
    let mut h = standards(dir.path(), &[Context::Bones]);
    let (built, all) = crate::widgets::built_rows(&h.ctx);
    assert!(all == BIG.bones && built < 80, "{built} of {all}");
    assert!(place(&h, "Bone.Strand_060_0").is_none());
    wheel(&mut h, 6000.0);
    let before = saved_config(&h);
    let shown = |h: &Harness<'_, AvipackApp>, bone: &str| {
        place(h, &format!("Bone.{bone}")).is_some_and(|r| (60.0..700.0).contains(&r.center().y))
    };
    let bone = (0..119)
        .map(|i| format!("Strand_{i:03}_0"))
        .find(|b| shown(&h, b))
        .expect("a bone in view");
    let (built, _) = crate::widgets::built_rows(&h.ctx);
    assert!(built < 80, "{built}");

    // the avatar read again without that bone: its row is gone, the ones after it move up
    let state = &mut h.state_mut().state;
    let old = state.project.as_ref().unwrap().derived.clone().unwrap();
    let mut d = old.clone();
    let arm = d.model.as_mut().unwrap().armature.as_mut().unwrap();
    arm.bones.retain(|b| b.name != bone);
    state.project.as_mut().unwrap().derived = Some(d);
    state.revision += 1;
    h.step();
    assert!(!shown(&h, &bone));
    let state = &mut h.state_mut().state;
    state.project.as_mut().unwrap().derived = Some(old);
    state.revision += 1;
    h.step();
    assert!(shown(&h, &bone));

    // every variable off, then the config from before again (an undo)
    let checked = |h: &Harness<'_, AvipackApp>| {
        h.query_all(by().role(Role::CheckBox))
            .filter(|n| n.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))
            .count()
    };
    let on = checked(&h);
    assert!(on > 10, "{on}");
    let mut c = before.clone();
    c.resonite.standard.enabled = false;
    h.state_mut().state.set_config(c);
    h.step();
    let off = checked(&h);
    assert!(off < on, "{off} of {on}");
    h.state_mut().state.set_config(before);
    h.step();
    assert_eq!(checked(&h), on);
}

/// A name being typed goes on, and an open menu stays, when their row is scrolled out of view.
#[test]
fn typing_and_an_open_menu_survive_scrolling_away() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = standards(dir.path(), &[]);
    let mut c = saved_config(&h);
    c.resonite.custom_spaces = vec![custom_space(150)];
    h.state_mut().state.set_config(c);
    h.run_steps(12);
    wheel(&mut h, 1500.0);
    let name = |h: &Harness<'_, AvipackApp>, i: usize| {
        saved_config(h).resonite.custom_spaces[0].variables[i]
            .name
            .clone()
    };
    let (i, field) = (1..149)
        .find_map(|i| {
            let value = format!("Variable.{i:03}");
            let r = h
                .query_all(by().role(Role::TextInput).value(&value))
                .next()?
                .rect();
            (200.0..500.0).contains(&r.center().y).then_some((i, r))
        })
        .expect("a name in view");
    h.event(egui::Event::PointerMoved(field.center()));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: field.center(),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    h.run_steps(3);
    wheel(&mut h, 3000.0);
    h.key_press(egui::Key::End);
    h.event(egui::Event::Text("x".into()));
    h.run_steps(4);
    assert_eq!(name(&h, i), format!("Variable.{i:03}x"));

    // the type's menu of a row in view, opened, then the page scrolled under it
    let menu = h
        .query_all(by().role(Role::ComboBox))
        .find(|n| (200.0..350.0).contains(&n.rect().center().y))
        .expect("a menu in view");
    menu.click_accesskit();
    h.run_steps(4);
    assert!(egui::Popup::is_any_open(&h.ctx));
    let edge = egui::pos2(270.0, 650.0);
    h.event(egui::Event::PointerMoved(edge));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -2000.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(30);
    assert!(egui::Popup::is_any_open(&h.ctx));
}

/// A list of texts that wrap, while the page's width changes in every frame (the setup list is dragged): the rows in
/// view follow each other without a gap and few are built; let go, every size is right and the page doesn't jump.
#[test]
fn wrapped_rows_stay_in_place_while_the_width_is_dragged() {
    use crate::views::page;
    use crate::widgets::Rows;
    use eframe::egui::{Rect, pos2, vec2};
    let text = |i: usize| format!("{i} {}", "some words that wrap ".repeat(i % 7));
    // the rows drawn in the frame (its last pass), and the content's height
    type Frame = (Vec<(usize, Rect)>, f32);
    let frame = |ctx: &egui::Context, width: f32, lazy: bool, events: Vec<egui::Event>| -> Frame {
        let mut out = (vec![], 0.0);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 400.0))),
            events,
            ..Default::default()
        };
        let mut o = ctx.run_ui(input, |ui| {
            out.0.clear();
            let edge = Rect::from_min_max(pos2(width, 0.0), pos2(width + 20.0, 400.0));
            ui.interact(edge, egui::Id::unique("edge"), egui::Sense::drag());
            let left = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, 400.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
                page::scroll(ui, "test", |ui| {
                    let top = ui.cursor().top();
                    let mut row = |ui: &mut egui::Ui, i| {
                        let r = ui.add(egui::Label::new(text(i)).wrap());
                        out.0.push((i, r.rect));
                    };
                    // two lists: what the first one grows moves the second
                    for list in 0..2 {
                        let of = list * 200..(list + 1) * 200;
                        if lazy {
                            let mut rows = Rows::new(ui, list, 1, 200);
                            for i in of {
                                rows.row(ui, i, |ui| row(ui, i));
                            }
                            rows.end(ui);
                        } else {
                            of.for_each(|i| {
                                ui.scope(|ui| row(ui, i));
                            });
                        }
                    }
                    out.1 = ui.cursor().top() - top;
                });
            });
        });
        o.textures_delta.clear();
        out
    };
    let context = || {
        let ctx = egui::Context::default();
        crate::theme::Theme::default().apply(&ctx);
        ctx
    };
    let pointer = |x: f32| egui::Event::PointerMoved(pos2(x, 200.0));
    let button = |x: f32, pressed| egui::Event::PointerButton {
        pos: pos2(x, 200.0),
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let height = |width: f32| {
        let ctx = context();
        frame(&ctx, width, false, vec![]);
        frame(&ctx, width, false, vec![]).1
    };
    let view = 0.0..400.0;
    let first = |f: &Frame| *f.0.iter().find(|(_, r)| r.top() >= 0.0).expect("a row");
    for down in [3000.0, 9000.0] {
        let ctx = context();
        for _ in 0..8 {
            frame(&ctx, 600.0, true, vec![]);
        }
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -down),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        };
        frame(&ctx, 600.0, true, vec![pointer(300.0), wheel]);
        for _ in 0..60 {
            frame(&ctx, 600.0, true, vec![]);
        }
        frame(&ctx, 600.0, true, vec![pointer(610.0)]);
        frame(&ctx, 600.0, true, vec![button(610.0, true)]);
        let mut width = 600.0;
        let mut last = frame(&ctx, width, true, vec![]);
        for step in 0..60 {
            // held still for a frame now and then
            if step % 5 != 0 {
                width -= 6.0;
            }
            last = frame(&ctx, width, true, vec![pointer(width + 10.0)]);
            assert!(ctx.dragged_id().is_some());
            assert!(last.0.len() < 80, "{} built", last.0.len());
            let shown: Vec<_> = last
                .0
                .iter()
                .filter(|(_, r)| r.bottom() > view.start && r.top() < view.end)
                .collect();
            assert!(shown[0].1.top() <= 8.0 && shown.last().unwrap().1.bottom() >= 380.0);
            for pair in shown.windows(2) {
                let gap = pair[1].1.top() - pair[0].1.bottom();
                assert_eq!(pair[1].0, pair[0].0 + 1, "a row is missing");
                assert!((0.0..12.0).contains(&gap), "{gap} at {width}");
            }
        }
        let held = first(&last);
        let mut end = frame(&ctx, width, true, vec![button(width + 10.0, false)]);
        for n in 0..8 {
            let now = first(&end);
            assert_eq!(now.0, held.0, "frame {n} after {down}");
            assert!(
                (now.1.top() - held.1.top()).abs() < 1.0,
                "frame {n} after {down}: {held:?} {now:?}"
            );
            end = frame(&ctx, width, true, vec![]);
        }
        assert!(end.0.len() < 80);
        let full = height(width);
        assert!((end.1 - full).abs() < 1.0, "{} is {full}", end.1);
    }
}

/// In a long list only the textures in view are asked for, as the config has them now (task 156).
#[test]
fn a_long_list_asks_for_the_pictures_in_view_only() {
    use crate::thumbnails::Image;
    use avipack_core::config::Targets;
    let dir = tempfile::tempdir().unwrap();
    let mut h = big_project(dir.path(), &BIG);
    let asked = |h: &Harness<'_, AvipackApp>, max: u32| {
        let all = h.state().state.thumbnails.asked();
        all.iter()
            .filter(|i| matches!(i, Image::Output(j) if j.max_size == max))
            .count()
    };
    let max = saved_config(&h).textures.output.max_size;
    for (at, tab) in [ProjectTab::Setup, ProjectTab::Statistics]
        .into_iter()
        .enumerate()
    {
        // each page with sizes of its own, so the pictures are its own
        let size = |n: u32| max >> (1 + n + 2 * at as u32);
        let mut c = saved_config(&h);
        c.targets = Targets::default();
        c.textures.output.max_size = size(0);
        h.state_mut().state.tab = tab;
        h.state_mut().state.setup_tab = SetupTab::Textures;
        h.state_mut().state.set_config(c.clone());
        h.run_steps(12);
        // down to the list (Statistics has others above it)
        for _ in 0..40 {
            if asked(&h, size(0)) > 0 {
                break;
            }
            wheel(&mut h, 400.0);
        }
        let first = asked(&h, size(0));
        assert!((1..BIG.meshes * 3 / 4).contains(&first), "{tab:?}: {first}");
        wheel(&mut h, 600.0);
        assert!(asked(&h, size(0)) > first, "{tab:?}: the rows scrolled to");

        // another size and other targets show at once, in the middle of the list
        c.textures.output.max_size = size(1);
        h.state_mut().state.set_config(c.clone());
        h.step();
        let now = asked(&h, size(1));
        assert!((1..BIG.meshes * 3 / 4).contains(&now), "{tab:?}: {now}");
        c.targets = Targets::new(false, true).unwrap();
        let unity =
            |h: &Harness<'_, AvipackApp>| h.query_all_by_label_contains("Poiyomi").next().is_some();
        assert!(unity(&h) || tab == ProjectTab::Setup);
        h.state_mut().state.set_config(c);
        h.step();
        assert!(!unity(&h), "{tab:?}");
    }
}
