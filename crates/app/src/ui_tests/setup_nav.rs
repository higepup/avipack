//! The Avatar setup's list collapsed to its icons (task 142).

use super::*;
use crate::views::setup_nav::badge_count;
use avipack_core::derived::{Severity, Warning};

fn entry(h: &Harness<'_, AvipackApp>, name: &str) -> egui::Rect {
    h.get_all(by().role(Role::Button).label(name))
        .next()
        .unwrap_or_else(|| panic!("no entry {name}"))
        .rect()
}

#[test]
fn the_setup_list_collapses_to_icons_and_stays_so() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    setup(&mut h, "Toggles");
    let (collapse, expand) = ("Show only the icons", "Show the names");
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
        "Resonite",
        "Avatar Standards",
        "In-world avatar",
    ];
    let wide = names.map(|n| entry(&h, n));
    let button = entry(&h, collapse);
    snapshot(&mut h, "setup-list-expanded");

    // by keyboard: the button keeps the focus, so the same key brings the names back
    h.get(by().role(Role::Button).label(collapse)).focus();
    h.run_steps(1);
    for (now, collapsed) in [(expand, true), (collapse, false), (expand, true)] {
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        assert_eq!(h.state().state.settings.setup_nav_collapsed, collapsed);
        assert_eq!(entry(&h, now), button, "the button stays in place");
    }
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
        h.query_by_label(&format!("Bones\n{warned}")).is_some(),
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
