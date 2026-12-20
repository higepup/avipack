//! The live link to Resonite (tasks 121-123): the "In-world avatar" entry under Platforms > Resonite, against
//! the fake Resonite of `avipack-link`.

use super::*;
use avipack_link::SessionData;
use avipack_link::fake::{FakeResonite, fixture_world};

fn session(link_version: &str) -> SessionData {
    SessionData {
        resonite_version: "2026.11.30.1384".into(),
        resonite_link_version: link_version.into(),
        unique_session_id: "S-1".into(),
    }
}

/// Steps until `found` holds (the fake answers within a few frames; a retry after a lost connection takes
/// three seconds), at most ten seconds.
fn wait_until(
    h: &mut Harness<'_, AvipackApp>,
    what: &str,
    found: impl Fn(&Harness<'_, AvipackApp>) -> bool,
) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        if found(h) {
            return;
        }
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("{what} never showed");
}

#[test]
fn typing_a_port_and_connect_shows_the_versions() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    let fake = FakeResonite::new(41234, session("0.14.0.0"));
    h.state_mut()
        .views
        .link
        .link
        .use_connector(fake.connector());
    read_inputs(&mut h);

    setup(&mut h, "In-world avatar");
    assert_eq!(h.state().state.setup_tab, SetupTab::Link);
    assert!(h.query_by_label("Not connected").is_some());
    assert!(
        h.query_by_label_contains("Dash > Session > Settings > Enable ResoniteLink")
            .is_some()
    );
    // a port that is not one
    type_into(&mut h, "Port", "70000");
    assert!(
        h.query_by_label("A port is a number from 1 to 65535.")
            .is_some()
    );
    h.get(by().role(Role::TextInput).label("Port")).focus();
    h.run_steps(1);
    for _ in 0..5 {
        press(&mut h, egui::Key::Backspace);
    }
    type_into(&mut h, "Port", "41234");
    click(&mut h, "Connect");
    wait_until(&mut h, "connected", |h| {
        h.query_by_label("Connected to port 41234").is_some()
    });
    h.run_steps(2);
    snapshot(&mut h, "link-connected");
    assert!(h.query_by_label("2026.11.30.1384").is_some());
    assert!(h.query_by_label("0.14.0.0").is_some());
    // another ResoniteLink than the one checked: a note
    assert!(
        h.query_by_label_contains("was checked with ResoniteLink")
            .is_some()
    );
    // the empty world is looked through after connecting
    assert_eq!(fake.requests(), vec!["requestSessionData", "getSlot"]);
    assert!(
        h.query_by_label("No avatars were found in the world.")
            .is_some()
    );
    // the port is remembered
    assert_eq!(
        h.state().state.settings.other.get("resoniteLinkPort"),
        Some(&serde_json::Value::from(41234))
    );

    // dropped: lost, then back
    fake.drop_connections();
    wait_until(&mut h, "lost", |h| {
        h.query_by_label_contains("The connection was lost. Trying again in")
            .is_some()
    });
    click(&mut h, "Disconnect");
    assert!(h.query_by_label("Not connected").is_some());
    assert_eq!(fake.open_sockets(), 0);

    // only for Resonite
    checkbox_nth(&mut h, "Resonite", 0);
    assert!(!has_setup(&h, "In-world avatar"));
    assert_eq!(h.state().state.setup_tab, SetupTab::Variants);
}

/// Connects the page to `fake` on port 41234 and waits for the avatar list.
fn connect(h: &mut Harness<'_, AvipackApp>, fake: &FakeResonite) {
    h.state_mut()
        .views
        .link
        .link
        .use_connector(fake.connector());
    read_inputs(h);
    setup(h, "In-world avatar");
    type_into(h, "Port", "41234");
    click(h, "Connect");
    wait_until(h, "the avatar list", |h| {
        h.query_by_label("Refresh list").is_some()
            && h.query_by_label_contains("Looking through").is_none()
            && h.query_by_label("Avatars in your world").is_some()
            && !h.state().views.link.link.world.busy()
            && h.state().views.link.link.world.list.is_some()
    });
}

#[test]
fn the_avatars_in_the_world_are_listed_and_one_is_picked() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    let fake = FakeResonite::new(41234, session("0.13.1.0"));
    fake.set_world(fixture_world());
    connect(&mut h, &fake);
    h.run_steps(2);
    snapshot(&mut h, "link-avatars");
    // worn, standing, and an imported model that is not set up; nothing else
    assert!(h.query_by_label("Worn by TestHost").is_some());
    assert!(h.query_by_label("In the world").is_some());
    assert!(
        h.query_by_label("In the world, under Props / Shelf")
            .is_some()
    );
    assert_eq!(h.query_all_by_label("not set up").count(), 1);
    assert_eq!(h.query_all_by_label("4 meshes").count(), 2);
    assert!(h.query_by_label("Test Avatar").is_none());
    assert_eq!(
        h.query_all(by().label("Pick").role(Role::Button)).count(),
        3
    );
    // read only, and in parts: Root, then each of its children
    let kinds = fake.requests();
    assert!(
        kinds
            .iter()
            .all(|k| k == "requestSessionData" || k == "getSlot")
    );
    assert_eq!(kinds.len(), 1 + 1 + 8);

    // pick the standing one
    click_nth(&mut h, Role::Button, "Pick", 1);
    assert!(h.query_by_label("Picked").is_some());
    assert_eq!(
        h.query_all(by().label("Pick").role(Role::Button)).count(),
        2
    );
    let picked = h.state().views.link.link.world.picked.clone().unwrap();
    assert_eq!(picked.name, "Avipack Humanoid");
    assert_eq!(picked.session_id, "S-1");

    // it goes away (after its read): Refresh list says so and shows the list again
    wait_until(&mut h, "the read", |h| {
        !h.state().views.link.link.world.busy()
    });
    assert!(fake.remove_slot(&picked.slot_id));
    click(&mut h, "Refresh list");
    wait_until(&mut h, "the gone note", |h| {
        h.query_by_label_contains("is no longer in the world")
            .is_some()
    });
    assert!(h.query_by_label("Picked").is_none());
    assert_eq!(
        h.query_all(by().label("Pick").role(Role::Button)).count(),
        2
    );
    assert!(h.state().views.link.link.world.picked.is_none());

    // picked again, then a new session: gone as well
    click_nth(&mut h, Role::Button, "Pick", 0);
    assert!(
        h.query_by_label_contains("is no longer in the world")
            .is_none()
    );
    fake.set_session(SessionData {
        unique_session_id: "S-2".into(),
        ..session("0.13.1.0")
    });
    fake.drop_connections();
    wait_until(&mut h, "the gone note after a new session", |h| {
        h.query_by_label_contains("is no longer in the world")
            .is_some()
            && !h.state().views.link.link.world.busy()
    });
    assert!(h.state().views.link.link.world.picked.is_none());
    assert_eq!(
        h.query_all(by().label("Pick").role(Role::Button)).count(),
        2
    );
}

/// The summary of the last read.
fn summary(h: &Harness<'_, AvipackApp>) -> avipack_link::live::Summary {
    h.state()
        .views
        .link
        .link
        .world
        .live
        .as_ref()
        .unwrap()
        .summary
        .clone()
}

/// Removes the first `SkinnedMeshRenderer` / `MeshRenderer` below `slot` (a JSON slot of the fake's world).
fn remove_a_renderer(slot: &mut serde_json::Value) -> bool {
    if let Some(cs) = slot["components"].as_array_mut()
        && let Some(i) = cs.iter().position(|c| {
            c["componentType"].as_str().is_some_and(|t| {
                t.ends_with(".SkinnedMeshRenderer") || t.ends_with(".MeshRenderer")
            })
        })
    {
        cs.remove(i);
        return true;
    }
    slot["children"]
        .as_array_mut()
        .is_some_and(|ch| ch.iter_mut().any(remove_a_renderer))
}

#[test]
fn the_picked_avatar_is_read_and_refreshed() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    let fake = FakeResonite::new(41234, session("0.13.1.0"));
    fake.set_world(fixture_world());
    connect(&mut h, &fake);
    let reads = |h: &Harness<'_, AvipackApp>| {
        !h.state().views.link.link.world.busy() && h.state().views.link.link.world.live.is_some()
    };

    // the standing avatar avipack built: everything in one read
    click_nth(&mut h, Role::Button, "Pick", 1);
    wait_until(&mut h, "the summary", reads);
    h.run_steps(2);
    snapshot(&mut h, "link-read");
    assert!(h.query_by_label("Picked: Avipack Humanoid").is_some());
    assert_eq!(summary(&h).meshes, 4);
    for row in [
        "Meshes",
        "Materials",
        "Toggles",
        "Dynamic bone chains",
        "Read in",
        "Last read",
    ] {
        assert!(h.query_all_by_label(row).next().is_some(), "{row}");
    }
    assert!(h.query_by_label("0 (0 bones)").is_some());
    assert!(h.query_by_label_contains(" KB, ").is_some());
    assert!(
        h.query_by_label_contains("not set up as an avatar")
            .is_none()
    );
    // read only: slots, components and definitions, nothing written
    assert!(
        fake.requests()
            .iter()
            .all(|k| k.starts_with("get") || k == "requestSessionData")
    );

    // the imported model: not set up, its meshes outside it
    click_nth(&mut h, Role::Button, "Pick", 1);
    wait_until(&mut h, "the second summary", |h| {
        reads(h) && h.query_by_label("Picked: Avipack Humanoid.glb").is_some()
    });
    assert!(
        h.query_by_label_contains("not set up as an avatar")
            .is_some()
    );
    assert_eq!(summary(&h).meshes, 3);
    assert!(
        h.query_by_label_contains("assets outside the avatar were read")
            .is_some()
    );

    // a change in Resonite shows after Refresh
    let id = h
        .state()
        .views
        .link
        .link
        .world
        .picked
        .clone()
        .unwrap()
        .slot_id;
    let before = h.state().views.link.link.world.live.as_ref().unwrap().at;
    fake.edit_world(|w| {
        fn find<'a>(s: &'a mut serde_json::Value, id: &str) -> Option<&'a mut serde_json::Value> {
            if s["id"] == id {
                return Some(s);
            }
            s["children"]
                .as_array_mut()?
                .iter_mut()
                .find_map(|c| find(c, id))
        }
        assert!(remove_a_renderer(find(w, &id).unwrap()));
    });
    std::thread::sleep(Duration::from_millis(20));
    click(&mut h, "Refresh");
    wait_until(&mut h, "the refreshed summary", |h| {
        reads(h) && h.state().views.link.link.world.live.as_ref().unwrap().at != before
    });
    assert_eq!(summary(&h).meshes, 2);

    // gone: Refresh says so and shows the list
    assert!(fake.remove_slot(&id));
    click(&mut h, "Refresh");
    wait_until(&mut h, "the gone note", |h| {
        h.query_by_label_contains("is no longer in the world")
            .is_some()
            && !h.state().views.link.link.world.busy()
    });
    assert!(h.query_by_label_contains("Picked:").is_none());
    assert_eq!(
        h.query_all(by().label("Pick").role(Role::Button)).count(),
        2
    );
}
