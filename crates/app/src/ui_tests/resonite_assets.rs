//! Task 147: Resonite's Assets page: a slot picker each for materials, textures, proxies and toggle logic.

use super::*;
use crate::views::setup_nav::{badge_count, resonite_badge_count};
use avipack_core::config::{AssetSlots, SlotPick, SlotRef};
use avipack_core::derived::{Severity, Warning};

const ROWS: [(&str, &str); 4] = [
    ("Materials", "Assets/Materials"),
    ("Textures", "Assets/Textures"),
    ("Proxies", "Proxies"),
    ("Toggles", "Toggles"),
];

fn name_field(row: &str) -> String {
    format!("{row} slot name")
}

/// The options of the slot dropdown of row `n`, which shows `value`; closed again after.
fn offered(h: &mut Harness<'_, AvipackApp>, value: &str, n: usize) -> Vec<String> {
    let combo = |h: &Harness<'_, AvipackApp>| {
        h.get_all(by().role(Role::ComboBox).value(value))
            .nth(n)
            .unwrap()
            .click_accesskit();
    };
    combo(h);
    h.run_steps(2);
    let list = h
        .get_all(by().role(Role::ListBoxOption))
        .filter_map(|o| o.accesskit_node().label())
        .collect();
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    list
}

#[test]
fn the_assets_page_picks_a_slot_per_row() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Assets");
    let assets = |h: &Harness<'_, AvipackApp>| saved_config(h).resonite.assets;
    let shows = |h: &Harness<'_, AvipackApp>, text: &str| {
        h.query_all_by_label_contains(text).next().is_some()
    };

    // the rows in order with their defaults, the pickers under each other
    let mut last: Option<egui::Rect> = None;
    for (row, default) in ROWS {
        let name = name_field(row);
        let field = h.get(by().role(Role::TextInput).label(&name));
        assert_eq!(field.value().as_deref(), Some(default), "{row}");
        let rect = field.rect();
        if let Some(last) = last {
            assert_eq!(rect.x_range(), last.x_range(), "{row}");
            assert!(rect.top() > last.bottom(), "{row}");
        }
        last = Some(rect);
    }
    assert!(!shows(&h, "instead."));
    snapshot(&mut h, "assets-page");

    // no mesh, proxy or context menu to pick, and for the proxies no bone
    let materials = offered(&mut h, "Avatar root", 0);
    assert_eq!(materials[..2], ["Avatar root", "Systems slot"]);
    assert!(materials.contains(&"Hips".to_owned()));
    assert!(!materials.iter().any(|o| o == "Body" || o == "Context menu"));
    assert_eq!(
        offered(&mut h, "Avatar root", 2),
        ["Avatar root", "Systems slot"]
    );

    // one row changed and saved, the others left as they are
    pick_nth(&mut h, "Avatar root", 1, "Systems slot");
    let name = name_field("Textures");
    h.get(by().role(Role::TextInput).label(&name)).focus();
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    type_into(&mut h, &name, "Fox/Images");
    let changed = AssetSlots {
        textures: SlotPick {
            slot: SlotRef::Systems,
            suffix: "Fox/Images".into(),
            color: None,
        },
        ..Default::default()
    };
    assert_eq!(assets(&h), changed);
    assert!(!shows(&h, "instead."));

    // picks that can't be used (an edited or older project): each says why under its row
    let on = |slot, suffix: &str| SlotPick {
        slot,
        suffix: suffix.into(),
        color: None,
    };
    let bone = |b: &str| SlotRef::Bone { bone: b.into() };
    let mut config = saved_config(&h);
    config.resonite.assets = AssetSlots {
        materials: on(bone("Gone"), "Materials"),
        textures: on(
            SlotRef::Mesh {
                mesh: "Body".into(),
            },
            "Textures",
        ),
        proxies: on(bone("Hips"), "Proxies"),
        toggles: SlotPick::root("Model/Toggles"),
    };
    h.state_mut().state.set_config(config);
    h.run_steps(3);
    for (row, text) in [
        (
            "Materials",
            "The model has no bone with this name. Using Assets/Materials instead.",
        ),
        (
            "Textures",
            "Can't go on a mesh, a proxy or the context menu. Using Assets/Textures instead.",
        ),
        (
            "Proxies",
            "Proxies move the bones, so they can't go on one. Using Proxies instead.",
        ),
        (
            "Toggles",
            "The avatar already uses the names Model and Context menu. Using Toggles instead.",
        ),
    ] {
        let name = name_field(row);
        let field = h.get(by().role(Role::TextInput).label(&name)).rect();
        let problem = h.get_by_label(text).rect();
        assert!(problem.top() >= field.bottom(), "{row}");
        assert!(problem.top() < field.bottom() + 20.0, "{row}");
    }

    // the build's warning counts on this page
    let warning = Warning {
        severity: Severity::Warning,
        code: "warn-resonite-asset-slot".into(),
        args: [("target".to_owned(), "proxies".into())].into(),
        subject: None,
    };
    h.state_mut().state.project.as_mut().unwrap().last_build =
        Some(crate::generate::GenerateResult {
            out_dir: PathBuf::new(),
            files: Vec::new(),
            warnings: vec![warning],
            decimation: Vec::new(),
            exported_meshes: Vec::new(),
            finished: std::time::SystemTime::now(),
        });
    h.run_steps(2);
    let st = &h.state().state;
    let page = SetupTab::Resonite(ResonitePage::Assets);
    assert_eq!(badge_count(st, Some(page)), 1);
    assert_eq!(resonite_badge_count(st), 1);

    for width in [1700.0, 640.0, 480.0] {
        h.set_size(egui::vec2(width, 760.0));
        h.run_steps(3);
        snapshot(&mut h, &format!("assets-problems-{width}"));
    }
}
