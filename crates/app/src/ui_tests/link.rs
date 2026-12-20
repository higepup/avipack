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

    // it goes away: Refresh list says so and shows the list again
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
