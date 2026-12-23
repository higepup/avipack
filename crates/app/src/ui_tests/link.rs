//! The live link to Resonite (tasks 121-126): the "In-world avatar" entry under Avatar setup > Resonite, against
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
    // what connecting needs is the title's hint, a line per point (read out without its markup), not a box of
    // its own
    let hint = h.get(by().label_contains("Dash > Session > Settings > Enable ResoniteLink"));
    let lines = hint.accesskit_node().value().unwrap_or_default();
    assert!(
        lines.contains("\nThe world must allow ResoniteLink.\n"),
        "{lines}"
    );
    assert!(h.query_by_label("Before you connect").is_none());
    hint.hover();
    h.run_steps(30);
    snapshot(&mut h, "link-hint");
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
    assert!(
        h.query_by_label_contains("Check that ResoniteLink is switched on")
            .is_some()
    );
    snapshot(&mut h, "link-lost");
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

/// Task 124: the picked avatar compared with the project. The fake holds the writer's own tree of the project
/// (the humanoid GLB read as it is instead of a Blender export): all same; a mesh removed in Resonite shows after
/// Refresh; the variant without that mesh compares all same again.
#[test]
fn the_picked_avatar_is_compared_with_the_project() {
    use avipack_core::config::Variant;
    use avipack_core::resonite::{Sources, expected, glb};
    use avipack_core::textures::repack::Repack;
    use avipack_link::fake::{avatar_slot, world_with};

    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let glb_path = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../core/tests/fixtures/resonite/avatar/humanoid.glb"
    ));
    // the project's variant without the hat
    {
        let open = h.state_mut().state.project.as_mut().unwrap();
        open.config.as_mut().unwrap().variants.push(Variant {
            name: "No hat".into(),
            removed: ["Hat".to_owned()].into(),
            toggle_defaults: Default::default(),
            unity: true,
            resonite: true,
            quest: false,
        });
    }
    // the world: the package of the base avatar, as the writer builds it
    let tree = {
        let open = h.state().state.project.as_ref().unwrap();
        let repack = Repack::default();
        expected::expected(
            &glb::Model::read(&glb_path).unwrap(),
            open.config.as_ref().unwrap(),
            None,
            Sources {
                derived: open.derived.as_ref().unwrap(),
                repack: &repack,
            },
        )
        .unwrap()
    };
    let mut slot = avatar_slot(&tree);
    if !tree.slots[0]
        .components
        .iter()
        .any(|c| c.key.short_type() == "BipedRig")
    {
        // listed as an avatar: a rig on the root (the meshes don't look at it)
        slot["components"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "id": "Fake_Rig", "isReferenceOnly": false,
                "componentType": "[FrooxEngine]FrooxEngine.BipedRig", "members": {},
            }));
    }
    let fake = FakeResonite::new(41234, session("0.13.1.0"));
    fake.set_world(world_with(slot));
    connect(&mut h, &fake);
    click_nth(&mut h, Role::Button, "Pick", 0);
    let reads = |h: &Harness<'_, AvipackApp>| {
        !h.state().views.link.link.world.busy() && h.state().views.link.link.world.live.is_some()
    };
    wait_until(&mut h, "the read", reads);
    assert!(h.query_by_label("Compare with the project").is_some());
    assert!(h.query_by_label_contains("press Compare").is_some());
    let compared = |h: &Harness<'_, AvipackApp>| {
        let c = &h.state().views.link.link.compare;
        !c.building() && c.result.is_some()
    };
    // the sample was read without what the comparison needs (as by a version before task 134)
    click(&mut h, "Compare");
    wait_until(&mut h, "the stale read", |h| {
        h.state().views.link.link.compare.error.is_some()
    });
    h.run_steps(2);
    assert!(
        h.query_by_label_contains("Read files again (Inputs tab)")
            .is_some()
    );
    h.state_mut().views.link.link.compare.use_glb(&glb_path);
    click(&mut h, "Compare");
    wait_until(&mut h, "the comparison", compared);
    // tall enough to show the comparison below the read
    h.set_size(egui::vec2(1100.0, 1000.0));
    h.run_steps(2);
    snapshot(&mut h, "link-compare");
    // one line per module with a link to its page; the rows show there (task 132)
    assert!(
        h.query_by_label("Meshes and materials: 3 same · 100 % matched")
            .is_some()
    );
    assert!(h.query_by_label("→ Meshes").is_some());
    assert!(h.query_by_label("→ Bones").is_some());
    assert!(h.query_by_label("Same").is_none());
    // read only
    assert!(
        fake.requests()
            .iter()
            .all(|k| k.starts_with("get") || k == "requestSessionData")
    );

    // the hat removed in Resonite: Refresh reads and compares again
    let before = h.state().views.link.link.world.live.as_ref().unwrap().at;
    fake.edit_world(|w| {
        let model = w["children"][0]["children"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|c| c["name"]["value"] == "Model")
            .unwrap();
        model["children"]
            .as_array_mut()
            .unwrap()
            .retain(|c| c["name"]["value"] != "Hat");
    });
    std::thread::sleep(Duration::from_millis(20));
    click(&mut h, "Refresh");
    wait_until(&mut h, "the second comparison", |h| {
        compared(h)
            && h.state()
                .views
                .link
                .link
                .compare
                .result
                .as_ref()
                .unwrap()
                .read_at
                != before
    });
    h.run_steps(2);
    assert!(
        h.query_by_label("Meshes and materials: 2 same · 1 only in the project · 100 % matched")
            .is_some()
    );
    snapshot(&mut h, "link-compare-changed");

    // the variant without the hat: all same again
    pick(&mut h, "Base avatar", "No hat");
    wait_until(&mut h, "the variant's comparison", |h| {
        compared(h)
            && h.query_by_label("Meshes and materials: 2 same · 100 % matched")
                .is_some()
    });
    assert!(h.query_by_label_contains("only in the project").is_none());
}

/// Task 126 (on the Bones page since task 132): the dynamic bones synced. The world holds the project's package
/// from before (the tail's chain with its mapped values); the project now has its own elasticity on the tail and a
/// chain on the right hand. Send all: the confirm lists the change and the add, Write sends one batch, the avatar
/// is read again and checked, the result says so (and that the user saves in Resonite), and the chains compare all
/// same.
#[test]
fn dynamic_bones_are_synced_onto_the_avatar() {
    use avipack_core::config::{AvatarConfig, DynamicBoneSettings, PhysBoneChain};
    use avipack_core::resonite::{Sources, expected, glb};
    use avipack_core::textures::repack::Repack;
    use avipack_link::fake::{avatar_slot, world_with};

    let chain = |root: &str| PhysBoneChain {
        root_bone: root.into(),
        ignored_bones: vec![],
        kind: Default::default(),
        origin: Default::default(),
        settings: Default::default(),
        colliders: vec![],
        resonite_per_child: false,
        dynamic_bone: None,
        dynamic_bone_off: false,
    };
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let glb_path = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../core/tests/fixtures/resonite/avatar/humanoid.glb"
    ));
    let tree = |h: &Harness<'_, AvipackApp>, config: &AvatarConfig| {
        let open = h.state().state.project.as_ref().unwrap();
        let repack = Repack::default();
        expected::expected(
            &glb::Model::read(&glb_path).unwrap(),
            config,
            None,
            Sources {
                derived: open.derived.as_ref().unwrap(),
                repack: &repack,
            },
        )
        .unwrap()
    };
    // the world: the package with the tail's chain as it was
    let mut before = h
        .state()
        .state
        .project
        .as_ref()
        .unwrap()
        .config
        .clone()
        .unwrap();
    before.physbones.chains = vec![chain("Tail")];
    let mut slot = avatar_slot(&tree(&h, &before));
    slot["components"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": "Fake_Rig", "isReferenceOnly": false,
            "componentType": "[FrooxEngine]FrooxEngine.BipedRig", "members": {},
        }));
    // the project now: the tail with its own elasticity, and the right hand
    {
        let open = h.state_mut().state.project.as_mut().unwrap();
        let config = open.config.as_mut().unwrap();
        let mut tail = chain("Tail");
        tail.dynamic_bone = Some(DynamicBoneSettings {
            elasticity: 150.0,
            ..DynamicBoneSettings::default()
        });
        config.physbones.chains = vec![tail, chain("Hand.R")];
    }
    let fake = FakeResonite::new(41234, session("0.13.1.0"));
    fake.set_world(world_with(slot));
    h.state_mut().views.link.link.compare.use_glb(&glb_path);
    connect(&mut h, &fake);
    click_nth(&mut h, Role::Button, "Pick", 0);
    let idle = |h: &Harness<'_, AvipackApp>| {
        let l = &h.state().views.link.link;
        !l.world.busy() && l.world.live.is_some() && !l.compare.building()
    };
    wait_until(&mut h, "the read", idle);
    click(&mut h, "Compare");
    wait_until(&mut h, "the comparison", |h| {
        idle(h) && h.state().views.link.link.compare.result.is_some()
    });
    h.set_size(egui::vec2(1100.0, 1400.0));
    h.run_steps(2);
    assert!(
        h.query_by_label("Dynamic bones: 1 differ · 1 only in the project · 100 % matched")
            .is_some()
    );
    // no Sync on the In-world avatar page any more: Send on the Bones page
    assert!(h.query_by_label("Sync all").is_none());
    click(&mut h, "→ Bones");
    assert_eq!(h.state().state.setup_tab, SetupTab::PhysBones);
    click(&mut h, "Send all");
    wait_until(&mut h, "the plan", |h| {
        h.query_by_label("Write to the avatar in Resonite")
            .is_some()
    });
    assert!(
        h.query_by_label("Write to the avatar in Resonite")
            .is_some()
    );
    assert!(h.query_by_label("· Change the chain on Tail").is_some());
    assert!(h.query_by_label_contains("→ 150.0000").is_some());
    assert!(h.query_by_label("· Add the chain on Hand.R").is_some());
    snapshot(&mut h, "link-sync-confirm");
    // nothing sent before the yes
    assert!(
        !fake
            .requests()
            .iter()
            .any(|k| k == "dataModelOperationBatch")
    );
    // cancel, then again and write
    click(&mut h, "Cancel");
    assert!(
        h.query_by_label("Write to the avatar in Resonite")
            .is_none()
    );
    click(&mut h, "Send all");
    wait_until(&mut h, "the plan", |h| {
        h.query_by_label("Write to the avatar in Resonite")
            .is_some()
    });
    click(&mut h, "Write");
    wait_until(&mut h, "the result", |h| {
        idle(h) && h.state().views.link.link.compare.sync.done.is_some()
    });
    h.run_steps(3);
    snapshot(&mut h, "link-sync-done");
    assert!(
        h.query_by_label("All 2 changes were written and read back as planned.")
            .is_some()
    );
    assert!(
        h.query_by_label_contains("save the avatar in Resonite to keep it")
            .is_some()
    );
    assert!(
        h.query_by_label("Written: Add the chain on Hand.R")
            .is_some()
    );
    let batches = fake
        .requests()
        .iter()
        .filter(|k| *k == "dataModelOperationBatch")
        .count();
    assert_eq!(batches, 1);
    // read again and compared: all same
    wait_until(&mut h, "the comparison after", |h| {
        h.query_by_label("In the game: 2 same · 100 % matched")
            .is_some()
    });
    click(&mut h, "Close");
    assert!(
        h.query_by_label_contains("were written and read back")
            .is_none()
    );
}

/// A float as the in-game value shows it (`views/link/inline.rs`).
fn in_game_number(f: f32) -> String {
    let s = format!("{f:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Changes a member of the `DynamicBoneChain` on the world's slot named `slot` (anywhere in the world).
fn set_chain_member(fake: &FakeResonite, slot: &str, member: &str, value: f64) {
    fn walk(s: &mut serde_json::Value, slot: &str, member: &str, value: f64) -> bool {
        if s["name"]["value"] == slot
            && let Some(cs) = s["components"].as_array_mut()
        {
            for c in cs {
                if c["componentType"]
                    .as_str()
                    .is_some_and(|t| t.ends_with("DynamicBoneChain"))
                {
                    c["members"][member]["value"] = serde_json::json!(value);
                    return true;
                }
            }
        }
        s["children"]
            .as_array_mut()
            .is_some_and(|cs| cs.iter_mut().any(|c| walk(c, slot, member, value)))
    }
    fake.edit_world(|w| assert!(walk(w, slot, member, value), "no chain on {slot}"));
}

/// Task 132: the in-game values on the Bones page and the Meshes page. The world holds the package from before
/// (the tail with its mapped values, chains on the left hand and the left toes the project lacks, no Body mesh);
/// the project has its own elasticity on the tail and a chain on the right hand. The in-game elasticity shows next
/// to the app's (a dot where the values are the same) and a click takes it (one undo step); Take on the chain
/// takes all its values (one undo step); Send writes it and the values match after; Take all after a change in
/// the world; a chain only in the game is taken when its bones are in the model, greyed when not; the Meshes page
/// shows the Body as off in the game; the In-world avatar page only has the count lines.
#[test]
fn in_game_values_are_taken_and_sent_on_the_bones_page() {
    use avipack_core::config::{
        AvatarConfig, DynamicBoneSettings, PhysBoneChain, PhysBoneSettings,
    };
    use avipack_core::derived::Bone;
    use avipack_core::resonite::bones::mapped;
    use avipack_core::resonite::{Sources, expected, glb};
    use avipack_core::textures::repack::Repack;
    use avipack_link::fake::{avatar_slot, world_with};

    let chain = |root: &str| PhysBoneChain {
        root_bone: root.into(),
        ignored_bones: vec![],
        kind: Default::default(),
        origin: Default::default(),
        settings: Default::default(),
        colliders: vec![],
        resonite_per_child: false,
        dynamic_bone: None,
        dynamic_bone_off: false,
    };
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let glb_path = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../core/tests/fixtures/resonite/avatar/humanoid.glb"
    ));
    let tree = |h: &Harness<'_, AvipackApp>, config: &AvatarConfig| {
        let open = h.state().state.project.as_ref().unwrap();
        let repack = Repack::default();
        expected::expected(
            &glb::Model::read(&glb_path).unwrap(),
            config,
            None,
            Sources {
                derived: open.derived.as_ref().unwrap(),
                repack: &repack,
            },
        )
        .unwrap()
    };
    let mut before = h
        .state()
        .state
        .project
        .as_ref()
        .unwrap()
        .config
        .clone()
        .unwrap();
    before.physbones.chains = vec![chain("Tail"), chain("Hand.L"), chain("Toes.L")];
    let mut slot = avatar_slot(&tree(&h, &before));
    slot["components"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": "Fake_Rig", "isReferenceOnly": false,
            "componentType": "[FrooxEngine]FrooxEngine.BipedRig", "members": {},
        }));
    // no Body in the world
    let model = slot["children"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|c| c["name"]["value"] == "Model")
        .unwrap();
    model["children"]
        .as_array_mut()
        .unwrap()
        .retain(|c| c["name"]["value"] != "Body");
    {
        let open = h.state_mut().state.project.as_mut().unwrap();
        let config = open.config.as_mut().unwrap();
        let mut tail = chain("Tail");
        tail.dynamic_bone = Some(DynamicBoneSettings {
            elasticity: 150.0,
            ..DynamicBoneSettings::default()
        });
        config.physbones.chains = vec![tail, chain("Hand.R")];
    }
    let fake = FakeResonite::new(41234, session("0.13.1.0"));
    fake.set_world(world_with(slot));
    h.state_mut().views.link.link.compare.use_glb(&glb_path);
    connect(&mut h, &fake);
    click_nth(&mut h, Role::Button, "Pick", 0);
    let idle = |h: &Harness<'_, AvipackApp>| {
        let l = &h.state().views.link.link;
        !l.world.busy() && l.world.live.is_some() && !l.compare.building()
    };
    wait_until(&mut h, "the read", idle);
    click(&mut h, "Compare");
    wait_until(&mut h, "the comparison", |h| {
        idle(h) && h.state().views.link.link.compare.result.is_some()
    });
    h.set_size(egui::vec2(1300.0, 1600.0));
    h.run_steps(2);
    // the In-world avatar page: only the count lines
    assert!(
        h.query_by_label(
            "Dynamic bones: 1 differ · 1 only in the project · 2 only in the game · 50 % matched"
        )
        .is_some()
    );
    assert!(h.query_by_label("Sync").is_none());
    let tail_elasticity = |h: &Harness<'_, AvipackApp>| {
        h.state()
            .state
            .project
            .as_ref()
            .unwrap()
            .config
            .as_ref()
            .unwrap()
            .physbones
            .chains[0]
            .dynamic_bone
            .as_ref()
            .unwrap()
            .elasticity
    };

    // the Bones page: the tail is picked; its in-game elasticity next to the app's, dots where the same
    click(&mut h, "→ Bones");
    assert_eq!(h.state().state.setup_tab, SetupTab::PhysBones);
    let world_e = mapped(&PhysBoneSettings::default()).elasticity;
    let blue = format!("In the game: {}", in_game_number(world_e));
    assert!(h.query_by_label(&blue).is_some(), "{blue}");
    assert!(h.query_all_by_label("Same in the game").count() > 5);
    snapshot(&mut h, "link-bones-in-game");
    // a click takes it; undo puts the app's back
    click(&mut h, &blue);
    assert_eq!(tail_elasticity(&h), world_e);
    assert!(h.query_by_label(&blue).is_none());
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(2);
    assert_eq!(tail_elasticity(&h), 150.0);

    // Take on the chain (the last Take: the list's "Only in the game" ones come first), one undo step
    let takes = h.query_all(by().label("Take").role(Role::Button)).count();
    assert_eq!(takes, 3);
    click_nth(&mut h, Role::Button, "Take", takes - 1);
    assert_eq!(tail_elasticity(&h), world_e);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(2);
    assert_eq!(tail_elasticity(&h), 150.0);

    // Send on the chain: the confirm under it, Write, read again: the values match
    let sends = h.query_all(by().label("Send").role(Role::Button)).count();
    click_nth(&mut h, Role::Button, "Send", sends - 1);
    wait_until(&mut h, "the plan", |h| {
        h.query_by_label("Write to the avatar in Resonite")
            .is_some()
    });
    assert!(h.query_by_label("· Change the chain on Tail").is_some());
    assert!(h.query_by_label("· Add the chain on Hand.R").is_none());
    click(&mut h, "Write");
    wait_until(&mut h, "the result", |h| {
        idle(h) && h.state().views.link.link.compare.sync.done.is_some()
    });
    wait_until(&mut h, "the values after", |h| {
        h.query_by_label(&blue).is_none()
            && h.query_by_label(
                "In the game: 1 same · 1 only in the project · 2 only in the game · 50 % matched",
            )
            .is_some()
    });
    click(&mut h, "Close");

    // Take all after the world changed (Refresh on the page)
    std::thread::sleep(Duration::from_millis(20));
    set_chain_member(&fake, "Tail", "Elasticity", 55.0);
    click(&mut h, "Refresh");
    wait_until(&mut h, "the new read", |h| {
        idle(h) && h.query_by_label("In the game: 55").is_some()
    });
    click(&mut h, "Take all");
    assert_eq!(tail_elasticity(&h), 55.0);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(2);
    assert_eq!(tail_elasticity(&h), 150.0);

    // only in the game: the left hand's bones are not in the model (greyed), the toes' are (Take adds it)
    // the model gets the left toes (the sample does not have them), not the left hand
    {
        let open = h.state_mut().state.project.as_mut().unwrap();
        let arm = open
            .derived
            .as_mut()
            .unwrap()
            .model
            .as_mut()
            .unwrap()
            .armature
            .as_mut()
            .unwrap();
        arm.bones.push(Bone {
            name: "Toes.L".into(),
            parent: Some("Hips".into()),
            head: [0.0; 3],
            axes: None,
        });
    }
    h.run_steps(2);
    assert!(h.query_by_label("Only in the game").is_some());
    let list_takes: Vec<bool> = h
        .query_all(by().label("Take").role(Role::Button))
        .take(2)
        .map(|n| n.accesskit_node().is_disabled())
        .collect();
    assert_eq!(
        list_takes.iter().filter(|d| **d).count(),
        1,
        "{list_takes:?}"
    );
    let enabled = list_takes.iter().position(|d| !d).unwrap();
    click_nth(&mut h, Role::Button, "Take", enabled);
    let chains = &h
        .state()
        .state
        .project
        .as_ref()
        .unwrap()
        .config
        .as_ref()
        .unwrap()
        .physbones
        .chains;
    let toes = chains
        .iter()
        .find(|c| c.root_bone == "Toes.L")
        .expect("the toes taken");
    assert!(toes.dynamic_bone.is_some() && !toes.dynamic_bone_off);

    // the Meshes page: the Body is off in the game
    h.state_mut().state.setup_tab = SetupTab::Variants;
    h.run_steps(2);
    assert!(h.query_by_label("In the game: off").is_some());
    snapshot(&mut h, "link-meshes-in-game");
}

/// Task 135: the world's content root renamed. Every chain and mesh is still found, the pages show how well each
/// module matched and a guess's score; a chain matched by hand to the wrong chain leaves the tail only in the game,
/// whose Take goes into the project's tail (no second chain) and links the two, so it shows matched at once; picking
/// the avatar again forgets the links.
#[test]
fn renamed_paths_still_match_with_a_score_and_take_links_instead_of_adding() {
    use avipack_core::config::{DynamicBoneSettings, PhysBoneChain};
    use avipack_core::resonite::{Sources, expected, glb};
    use avipack_core::textures::repack::Repack;
    use avipack_link::fake::{avatar_slot, world_with};

    let chain = |root: &str| PhysBoneChain {
        root_bone: root.into(),
        ignored_bones: vec![],
        kind: Default::default(),
        origin: Default::default(),
        settings: Default::default(),
        colliders: vec![],
        resonite_per_child: false,
        dynamic_bone: None,
        dynamic_bone_off: false,
    };
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let glb_path = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../core/tests/fixtures/resonite/avatar/humanoid.glb"
    ));
    let config = |h: &Harness<'_, AvipackApp>| {
        h.state()
            .state
            .project
            .as_ref()
            .unwrap()
            .config
            .clone()
            .unwrap()
    };
    let mut before = config(&h);
    before.physbones.chains = vec![chain("Tail"), chain("Hand.L")];
    let tree = {
        let open = h.state().state.project.as_ref().unwrap();
        let repack = Repack::default();
        expected::expected(
            &glb::Model::read(&glb_path).unwrap(),
            &before,
            None,
            Sources {
                derived: open.derived.as_ref().unwrap(),
                repack: &repack,
            },
        )
        .unwrap()
    };
    let mut slot = avatar_slot(&tree);
    slot["components"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": "Fake_Rig", "isReferenceOnly": false,
            "componentType": "[FrooxEngine]FrooxEngine.BipedRig", "members": {},
        }));
    // the world: the package as it was, its "Model" slot renamed
    slot["children"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|c| c["name"]["value"] == "Model")
        .unwrap()["name"]["value"] = "ContentRoot".into();
    {
        let open = h.state_mut().state.project.as_mut().unwrap();
        let c = open.config.as_mut().unwrap();
        let mut tail = chain("Tail");
        tail.dynamic_bone = Some(DynamicBoneSettings {
            elasticity: 150.0,
            ..DynamicBoneSettings::default()
        });
        c.physbones.chains = vec![tail, chain("Hand.L")];
    }
    let fake = FakeResonite::new(41234, session("0.13.1.0"));
    fake.set_world(world_with(slot));
    h.state_mut().views.link.link.compare.use_glb(&glb_path);
    connect(&mut h, &fake);
    click_nth(&mut h, Role::Button, "Pick", 0);
    let idle = |h: &Harness<'_, AvipackApp>| {
        let l = &h.state().views.link.link;
        !l.world.busy() && l.world.live.is_some() && !l.compare.building()
    };
    wait_until(&mut h, "the read", idle);
    click(&mut h, "Compare");
    wait_until(&mut h, "the comparison", |h| {
        idle(h) && h.state().views.link.link.compare.result.is_some()
    });
    h.set_size(egui::vec2(1300.0, 1600.0));
    h.run_steps(2);
    let score = |h: &Harness<'_, AvipackApp>, id: &str| {
        let r = h.state().views.link.link.compare.result.as_ref().unwrap();
        r.modules
            .iter()
            .find(|m| m.id == id)
            .unwrap()
            .score
            .unwrap()
    };
    // every chain and mesh found, at a high score; the count lines say so
    let (db, meshes) = (score(&h, "dynamic_bones"), score(&h, "meshes"));
    assert!((95..100).contains(&db) && meshes >= 95, "{db} {meshes}");
    let line = format!("Dynamic bones: 1 same · 1 differ · {db} % matched");
    let line2 = format!("Dynamic bones: 1 differ · 1 same · {db} % matched");
    assert!(
        h.query_by_label(&line).is_some() || h.query_by_label(&line2).is_some(),
        "{line}"
    );
    let meshes_line = |h: &Harness<'_, AvipackApp>, start: &str| {
        h.query_all(by().label_contains(&format!("{meshes} % matched")))
            .any(|n| format!("{:?}", n.accesskit_node()).contains(start))
    };
    assert!(meshes_line(&h, "Meshes and materials: "));

    // the Bones page: the module's score in the top line, the tail's guess after its state
    click(&mut h, "→ Bones");
    assert!(
        h.query_by_label_contains(&format!("· {db} % matched"))
            .is_some()
    );
    assert!(h.query_by_label("Differs in the game").is_some());
    assert!(h.query_by_label("99 % match").is_some());

    // matched by hand with the left hand's chain: the tail is "linked by hand", the world's tail only in the game
    let r = h.state().views.link.link.compare.result.as_ref().unwrap();
    let tail_row = r.chains.iter().find(|c| c.root == "Tail").unwrap().row;
    let hand = h
        .state()
        .views
        .link
        .link
        .compare
        .candidates("dynamic_bones", tail_row)
        .into_iter()
        .find(|(_, n, _)| n == "Hand.L")
        .unwrap();
    pick(&mut h, "Match with…", &format!("Hand.L · {} %", hand.2));
    wait_until(&mut h, "the comparison with the link", |h| {
        h.query_by_label("linked by hand").is_some()
    });
    assert_eq!(
        h.state().views.link.link.compare.links[0].project,
        "Model/Armature/Hips/Tail"
    );
    assert!(h.query_by_label("Only in the game").is_some());
    // the model has the tail's bones (the made-up sample does not)
    {
        let open = h.state_mut().state.project.as_mut().unwrap();
        let arm = open
            .derived
            .as_mut()
            .unwrap()
            .model
            .as_mut()
            .unwrap()
            .armature
            .as_mut()
            .unwrap();
        for (name, parent) in [
            ("Tail", "Hips"),
            ("Tail.001", "Tail"),
            ("Tail.002", "Tail.001"),
        ] {
            if !arm.bones.iter().any(|b| b.name == name) {
                arm.bones.push(avipack_core::derived::Bone {
                    name: name.into(),
                    parent: Some(parent.into()),
                    head: [0.0; 3],
                    axes: None,
                });
            }
        }
    }
    h.run_steps(2);
    let chains_before = config(&h).physbones.chains.len();
    // Take on the tail only in the game (its row in the list comes before the chain's own Take)
    let takes = h.query_all(by().label("Take").role(Role::Button)).count();
    let only = h
        .state()
        .views
        .link
        .link
        .compare
        .result
        .as_ref()
        .unwrap()
        .chains
        .iter()
        .filter(|c| c.kind == avipack_link::compare::RowKind::OnlyInWorld)
        .position(|c| c.root == "Tail")
        .unwrap();
    assert!(only < takes - 1);
    click_nth(&mut h, Role::Button, "Take", only);
    let after = config(&h).physbones.chains;
    assert_eq!(after.len(), chains_before, "no second chain");
    assert_eq!(after.iter().filter(|c| c.root_bone == "Tail").count(), 1);
    assert_ne!(
        after[0].dynamic_bone.as_ref().unwrap().elasticity,
        150.0,
        "taken into the tail"
    );
    // linked with the tail it was taken from: matched (by hand), no longer only in the game
    wait_until(&mut h, "the tail matched", |h| {
        let l = &h.state().views.link.link;
        l.compare.current(&l.world).is_some_and(|r| {
            r.chains.iter().filter(|c| c.root == "Tail").count() == 1
                && r.chains.iter().any(|c| {
                    c.root == "Tail"
                        && c.kind != avipack_link::compare::RowKind::OnlyInWorld
                        && c.score
                            .is_some_and(|s| s.how == avipack_link::compare::How::ByHand)
                })
        }) && h.query_by_label("linked by hand").is_some()
    });
    assert!(h.query_by_label("Only in the game").is_none());
    let links = &h.state().views.link.link.compare.links;
    assert!(
        links.iter().any(|l| l.project == "Model/Armature/Hips/Tail"
            && l.world == "ContentRoot/Armature/Hips/Tail"),
        "{links:?}"
    );

    // the Meshes page: the module's score under the table
    h.state_mut().state.setup_tab = SetupTab::Variants;
    h.run_steps(2);
    assert!(meshes_line(&h, "In the game: "));

    // connecting again (and picking the avatar again) forgets the links
    setup(&mut h, "In-world avatar");
    click(&mut h, "Disconnect");
    click(&mut h, "Connect");
    wait_until(&mut h, "the avatar list again", |h| {
        !h.state().views.link.link.world.busy() && h.state().views.link.link.world.list.is_some()
    });
    if h.query_by_label("Pick").is_some() {
        click_nth(&mut h, Role::Button, "Pick", 0);
    }
    h.run_steps(2);
    assert!(h.state().views.link.link.compare.links.is_empty());
}

/// The id of the `DynamicBoneChain` on the world's slot named `slot`.
fn chain_id(fake: &FakeResonite, slot: &str) -> String {
    fn walk(s: &serde_json::Value, slot: &str) -> Option<String> {
        if s["name"]["value"] == slot {
            for c in s["components"].as_array()? {
                if c["componentType"]
                    .as_str()
                    .is_some_and(|t| t.ends_with("DynamicBoneChain"))
                {
                    return c["id"].as_str().map(str::to_owned);
                }
            }
        }
        s["children"].as_array()?.iter().find_map(|c| walk(c, slot))
    }
    walk(&fake.world(), slot).unwrap_or_else(|| panic!("no chain on {slot}"))
}

/// Task 136: opening a chain on the Bones page reads that chain again, in one batch of its own ids: a value changed
/// in Resonite shows; opened again within the window it is not read again; a failed re-read keeps the values with a
/// warning; a gone id reads the whole avatar again; a slow one shows "reading…".
#[test]
fn opening_a_chain_reads_its_values_again() {
    use avipack_core::config::PhysBoneChain;
    use avipack_core::resonite::{Sources, expected, glb};
    use avipack_core::textures::repack::Repack;
    use avipack_link::fake::{avatar_slot, world_with};
    use avipack_link::protocol::Request;

    let chain = |root: &str| PhysBoneChain {
        root_bone: root.into(),
        ignored_bones: vec![],
        kind: Default::default(),
        origin: Default::default(),
        settings: Default::default(),
        colliders: vec![],
        resonite_per_child: false,
        // the Dynamic Bone override open: its in-game values show
        dynamic_bone: Some(avipack_core::config::DynamicBoneSettings::default()),
        dynamic_bone_off: false,
    };
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let glb_path = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../core/tests/fixtures/resonite/avatar/humanoid.glb"
    ));
    {
        let open = h.state_mut().state.project.as_mut().unwrap();
        open.config.as_mut().unwrap().physbones.chains = vec![chain("Tail"), chain("Hand.L")];
    }
    let tree = {
        let open = h.state().state.project.as_ref().unwrap();
        let repack = Repack::default();
        expected::expected(
            &glb::Model::read(&glb_path).unwrap(),
            open.config.as_ref().unwrap(),
            None,
            Sources {
                derived: open.derived.as_ref().unwrap(),
                repack: &repack,
            },
        )
        .unwrap()
    };
    let mut slot = avatar_slot(&tree);
    slot["components"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": "Fake_Rig", "isReferenceOnly": false,
            "componentType": "[FrooxEngine]FrooxEngine.BipedRig", "members": {},
        }));
    let fake = FakeResonite::new(41234, session("0.13.1.0"));
    fake.set_world(world_with(slot));
    h.state_mut().views.link.link.compare.use_glb(&glb_path);
    connect(&mut h, &fake);
    click_nth(&mut h, Role::Button, "Pick", 0);
    let idle = |h: &Harness<'_, AvipackApp>| {
        let l = &h.state().views.link.link;
        !l.world.busy()
            && !l.world.rereading_any()
            && l.world.live.is_some()
            && !l.compare.building()
            && l.compare.current(&l.world).is_some()
    };
    wait_until(&mut h, "the read", |h| {
        let l = &h.state().views.link.link;
        !l.world.busy() && l.world.live.is_some()
    });
    click(&mut h, "Compare");
    wait_until(&mut h, "the comparison", idle);
    h.set_size(egui::vec2(1300.0, 1600.0));
    h.run_steps(2);
    let set_window = |h: &mut Harness<'_, AvipackApp>, w: Duration| {
        h.state_mut().views.link.link.refresh.window = Some(w);
    };
    let open_chain = |h: &mut Harness<'_, AvipackApp>, name: &str| {
        h.get_all(by().label(name).predicate(|n| n.role() != Role::Label))
            .next()
            .unwrap_or_else(|| panic!("no row {name}"))
            .click_accesskit();
        h.run_steps(2);
    };
    let full_at = |h: &Harness<'_, AvipackApp>| {
        h.state()
            .views
            .link
            .link
            .world
            .live
            .as_ref()
            .unwrap()
            .full_at
    };

    // every showing reads again; the left hand's elasticity changed in Resonite
    set_window(&mut h, Duration::ZERO);
    set_chain_member(&fake, "Hand.L", "Elasticity", 66.0);
    let first = full_at(&h);
    click(&mut h, "→ Bones");
    wait_until(&mut h, "the tail read again", idle);
    let n0 = fake.request_log().len();
    open_chain(&mut h, "Hand.L");
    wait_until(&mut h, "the left hand's value", |h| {
        idle(h) && h.query_by_label("In the game: 66").is_some()
    });
    let log = fake.request_log();
    assert_eq!(log.len(), n0 + 1, "{:?}", &log[n0..]);
    let Request::DataModelOperationBatch { operations } = &log[n0] else {
        panic!("{:?}", log[n0]);
    };
    let bones = {
        let l = &h.state().views.link.link;
        let r = l.compare.current(&l.world).unwrap();
        r.chains
            .iter()
            .find(|c| c.root == "Hand.L")
            .unwrap()
            .bones
            .len()
    };
    assert_eq!(operations.len(), 1 + bones);
    assert_eq!(operations[0]["$type"], "getComponent");
    assert_eq!(
        operations[0]["componentId"],
        chain_id(&fake, "Hand.L").as_str()
    );
    assert_eq!(full_at(&h), first, "no full read");
    snapshot(&mut h, "link-bones-reread");

    // within the window: switching back and forth reads nothing
    set_window(&mut h, Duration::from_secs(600));
    let n1 = fake.request_log().len();
    open_chain(&mut h, "Tail");
    open_chain(&mut h, "Hand.L");
    h.run_steps(4);
    assert_eq!(fake.request_log().len(), n1);
    assert!(h.query_by_label("In the game: 66").is_some());

    // a failed re-read: the values stay, with a warning
    set_window(&mut h, Duration::ZERO);
    fake.set_failing(Some("Something broke."));
    set_chain_member(&fake, "Hand.L", "Elasticity", 44.0);
    open_chain(&mut h, "Tail");
    open_chain(&mut h, "Hand.L");
    wait_until(&mut h, "the warning", |h| {
        idle(h) && h.query_by_label("not read again").is_some()
    });
    assert!(h.query_by_label("In the game: 66").is_some());
    fake.set_failing(None);

    // a gone id: the whole avatar is read again (and the warning goes)
    fake.set_gone(&chain_id(&fake, "Hand.L"));
    open_chain(&mut h, "Tail");
    open_chain(&mut h, "Hand.L");
    wait_until(&mut h, "the full read", |h| idle(h) && full_at(h) != first);
    assert!(
        fake.request_log()
            .iter()
            .any(|r| matches!(r, Request::GetSlot { depth: -1, .. }))
    );
    wait_until(&mut h, "the new value", |h| {
        h.query_by_label("In the game: 44").is_some()
    });
    assert!(h.query_by_label("not read again").is_none());

    // a slow re-read shows "reading…"
    fake.set_answering(false);
    open_chain(&mut h, "Tail");
    std::thread::sleep(Duration::from_millis(350));
    h.run_steps(2);
    assert!(h.query_by_label("reading…").is_some());
}

/// Task 167: the colliders on the Bones page. The world holds the package from before: one collider the same (a capsule,
/// so several spheres), one with another size and place, and two the project lacks (one on a bone the model lacks); the
/// project has one the world lacks and one no chain uses. In-game values show at the spheres; Take writes them as one
/// undo step; Take of one only in the game adds it to the project and its chain; Send adds a collider and names the
/// chain to send after it.
#[test]
fn colliders_are_compared_taken_and_sent_on_the_bones_page() {
    use avipack_core::config::{AvatarConfig, ColliderShape, PhysBoneChain, PhysBoneCollider};
    use avipack_core::resonite::bones::collider_spheres;
    use avipack_core::resonite::{Sources, expected, glb};
    use avipack_core::textures::repack::Repack;
    use avipack_link::fake::{avatar_slot, world_with};

    let collider = |name: &str, bone: &str, radius: f32, offset: [f32; 3]| PhysBoneCollider {
        name: name.into(),
        bone: bone.into(),
        shape: ColliderShape::Sphere { radius },
        offset,
        resonite_spheres: None,
        resonite_spheres_off: false,
    };
    let mut rod = collider("Rod", "Hips", 0.05, [0.0, 0.2, 0.0]);
    rod.shape = ColliderShape::Capsule {
        radius: 0.05,
        height: 0.2,
    };
    let chain = |colliders: &[&str]| PhysBoneChain {
        root_bone: "Tail".into(),
        ignored_bones: vec![],
        kind: Default::default(),
        origin: Default::default(),
        settings: Default::default(),
        colliders: colliders.iter().map(|c| (*c).to_owned()).collect(),
        resonite_per_child: false,
        dynamic_bone: None,
        dynamic_bone_off: false,
    };
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    read_inputs(&mut h);
    let glb_path = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../core/tests/fixtures/resonite/avatar/humanoid.glb"
    ));
    let config = |h: &Harness<'_, AvipackApp>| -> AvatarConfig {
        let open = h.state().state.project.as_ref().unwrap();
        open.config.clone().unwrap()
    };
    let mut before = config(&h);
    before.physbones.colliders = vec![
        rod.clone(),
        collider("Belly", "Hips", 0.2, [0.0, 0.1, 0.05]),
        collider("Pillow", "Hips", 0.03, [0.3, 0.0, 0.0]),
        collider("Shoe", "Toes.L", 0.04, [0.0; 3]),
    ];
    before.physbones.chains = vec![chain(&["Rod", "Belly", "Pillow", "Shoe"])];
    let tree = {
        let open = h.state().state.project.as_ref().unwrap();
        let repack = Repack::default();
        expected::expected(
            &glb::Model::read(&glb_path).unwrap(),
            &before,
            None,
            Sources {
                derived: open.derived.as_ref().unwrap(),
                repack: &repack,
            },
        )
        .unwrap()
    };
    let mut slot = avatar_slot(&tree);
    slot["components"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": "Fake_Rig", "isReferenceOnly": false,
            "componentType": "[FrooxEngine]FrooxEngine.BipedRig", "members": {},
        }));
    {
        let open = h.state_mut().state.project.as_mut().unwrap();
        let pb = &mut open.config.as_mut().unwrap().physbones;
        pb.colliders = vec![
            rod,
            collider("Belly", "Hips", 0.1, [0.0, 0.1, 0.0]),
            collider("Back", "Hips", 0.12, [0.0, 0.0, -0.4]),
            collider("Spare", "Hips", 0.07, [0.0; 3]),
        ];
        pb.chains = vec![chain(&["Rod", "Belly", "Back"])];
    }
    let fake = FakeResonite::new(41234, session("0.13.1.0"));
    fake.set_world(world_with(slot));
    h.state_mut().views.link.link.compare.use_glb(&glb_path);
    connect(&mut h, &fake);
    click_nth(&mut h, Role::Button, "Pick", 0);
    let idle = |h: &Harness<'_, AvipackApp>| {
        let l = &h.state().views.link.link;
        !l.world.busy() && l.world.live.is_some() && !l.compare.building()
    };
    wait_until(&mut h, "the read", idle);
    click(&mut h, "Compare");
    wait_until(&mut h, "the comparison", |h| {
        idle(h) && h.state().views.link.link.compare.result.is_some()
    });
    h.set_size(egui::vec2(1300.0, 1600.0));
    h.run_steps(2);
    assert!(
        h.query_by_label_contains(
            "Colliders (each sphere counted): 3 same · 1 differ · 1 only in the project · 2 only in the game"
        )
        .is_some()
    );
    snapshot(&mut h, "link-colliders-counts");
    click(&mut h, "→ Colliders");
    assert_eq!(h.state().state.setup_tab, SetupTab::PhysBones);

    // the same on both sides
    click(&mut h, "Collider: Rod");
    snapshot(&mut h, "link-collider-same");
    assert!(h.query_by_label("Same in the game").is_some());
    // differs: listed under the bar while VRChat's own collider is what is edited
    click(&mut h, "Collider: Belly");
    let line = "radius: 0.1 here, 0.2 in the game";
    assert!(h.query_by_label(line).is_some());
    snapshot(&mut h, "link-collider-differs");
    // Take: into the Dynamic Bone override, one undo step
    let taken = |h: &Harness<'_, AvipackApp>| config(h).physbones.colliders[1].clone();
    let last = |h: &Harness<'_, AvipackApp>, label: &str| {
        h.query_all(by().label(label).role(Role::Button)).count() - 1
    };
    let n = last(&h, "Take");
    click_nth(&mut h, Role::Button, "Take", n);
    let spheres = collider_spheres(&taken(&h));
    assert!((spheres[0].radius - 0.2).abs() < 1e-5, "{spheres:?}");
    assert!((spheres[0].offset[2] - 0.05).abs() < 1e-5, "{spheres:?}");
    assert_eq!(
        taken(&h).shape,
        ColliderShape::Sphere { radius: 0.1 },
        "VRChat's own stays"
    );
    h.run_steps(2);
    assert!(h.query_by_label(line).is_none());
    // the dots at the radius and the offset, and the state
    assert_eq!(h.query_all_by_label("Same in the game").count(), 3);
    snapshot(&mut h, "link-collider-taken");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(2);
    assert!(taken(&h).resonite_spheres.is_none());

    // no chain uses it: said, nothing to send
    click(&mut h, "Collider: Spare");
    assert!(
        h.query_by_label("No chain uses it, so it is not on the avatar.")
            .is_some()
    );

    // only in the project: Send adds it, and says which chain has to be sent after it
    click(&mut h, "Collider: Back");
    assert!(h.query_by_label("Not in the game: Send adds it.").is_some());
    snapshot(&mut h, "link-collider-missing");
    let n = last(&h, "Send");
    click_nth(&mut h, Role::Button, "Send", n);
    wait_until(&mut h, "the plan", |h| {
        h.query_by_label("Write to the avatar in Resonite")
            .is_some()
    });
    assert!(h.query_by_label("· Add the collider Back").is_some());
    assert!(
        h.query_by_label_contains("press Send on that chain too")
            .is_some()
    );
    snapshot(&mut h, "link-collider-confirm");
    click(&mut h, "Write");
    wait_until(&mut h, "the state after", |h| {
        idle(h)
            && h.state().views.link.link.compare.sync.done.is_some()
            && h.query_by_label("Same in the game").is_some()
    });
    click(&mut h, "Close");
    // written; the chain's list still lacks it, and that stays said
    assert!(
        h.query_by_label_contains("press Send on that chain too")
            .is_some()
    );

    // only in the game: one is on a bone the model lacks (greyed); the other is added, to the chain too
    let enabled: Vec<usize> = h
        .query_all(by().label("Take").role(Role::Button))
        .enumerate()
        .filter(|(_, n)| !n.accesskit_node().is_disabled())
        .map(|(i, _)| i)
        .collect();
    assert_eq!(enabled.len(), 1, "{enabled:?}");
    click_nth(&mut h, Role::Button, "Take", enabled[0]);
    let pb = config(&h).physbones;
    let new = pb.colliders.last().unwrap();
    assert_eq!((new.name.as_str(), new.bone.as_str()), ("Pillow", "Hips"));
    assert!(pb.chains[0].colliders.contains(&"Pillow".to_owned()));
    // the comparison learns of it by itself
    wait_until(&mut h, "the new collider compared", |h| {
        idle(h) && h.query_by_label("Same in the game").is_some()
    });
    snapshot(&mut h, "link-collider-new");
}
