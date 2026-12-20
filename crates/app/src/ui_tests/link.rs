//! The live link to Resonite (task 121): the "In-world avatar" entry under Platforms > Resonite, against the
//! fake Resonite of `avipack-link`.

use super::*;
use avipack_link::SessionData;
use avipack_link::fake::FakeResonite;

fn session(link_version: &str) -> SessionData {
    SessionData {
        resonite_version: "2026.11.30.1384".into(),
        resonite_link_version: link_version.into(),
        unique_session_id: "S-1".into(),
    }
}

/// Steps until a text that `found` accepts shows (the fake answers within a few frames).
fn wait_until(
    h: &mut Harness<'_, AvipackApp>,
    what: &str,
    found: impl Fn(&Harness<'_, AvipackApp>) -> bool,
) {
    for _ in 0..20 {
        if found(h) {
            return;
        }
        h.run_steps(1);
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
    assert_eq!(fake.requests(), vec!["requestSessionData"]);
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
