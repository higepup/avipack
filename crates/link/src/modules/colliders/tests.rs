//! The colliders module against the fake Resonite: both sides from avipack's own writer (the world as an older state of
//! the project, or edited as a user would), every sync through the protocol. What the shared path does (one batch,
//! failures, the report) is tested with dynamic bones.

use super::*;
use crate::avatars::tests::connected;
use crate::compare::{Counts, align, compare, links_for, module_score, modules};
use crate::connection::Connection;
use crate::drives::Definitions;
use crate::fake::{FakeResonite, avatar_slot, world_with};
use crate::live::{AvatarReader, Collected, PatchReader, Structure};
use crate::modules::dynamic_bones::DynamicBones;
use crate::step::run;
use crate::write::{BatchSender, Report, check, guard, report as write_report};
use avipack_core::config::{
    AvatarConfig, ColliderShape, ColliderSphere, PhysBoneChain, PhysBoneCollider,
};
use avipack_core::derived::DerivedData;
use avipack_core::resonite::bones::collider_spheres;
use avipack_core::resonite::expected;
use avipack_core::resonite::{Sources, glb};
use avipack_core::textures::repack::Repack;
use serde_json::{Value, json};

const HIPS: &str = "Model/Armature/Hips";
const CHEST: &str = "Model/Armature/Hips/Spine/Chest";

fn collider(name: &str, bone: &str, radius: f32, offset: [f32; 3]) -> PhysBoneCollider {
    PhysBoneCollider {
        name: name.into(),
        bone: bone.into(),
        shape: ColliderShape::Sphere { radius },
        offset,
        resonite_spheres: None,
        resonite_spheres_off: false,
    }
}

/// The humanoid with a chain on the tail that names these colliders, and one on the left hand that names none.
fn config(colliders: Vec<PhysBoneCollider>) -> AvatarConfig {
    let chain = |root: &str, colliders: Vec<String>| PhysBoneChain {
        root_bone: root.into(),
        ignored_bones: vec![],
        kind: Default::default(),
        origin: Default::default(),
        settings: Default::default(),
        colliders,
        resonite_per_child: false,
        dynamic_bone: None,
        dynamic_bone_off: false,
    };
    let mut c = AvatarConfig {
        name: "Avipack Humanoid".into(),
        ..AvatarConfig::default()
    };
    c.physbones.chains = vec![
        chain("Tail", colliders.iter().map(|k| k.name.clone()).collect()),
        chain("Hand.L", vec![]),
    ];
    c.physbones.colliders = colliders;
    c
}

fn tree(c: &AvatarConfig) -> KeyedTree {
    let model = glb::Model::read(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../core/tests/fixtures/resonite/avatar/humanoid.glb"
    )))
    .unwrap();
    let (derived, repack) = (DerivedData::default(), Repack::default());
    expected::expected(
        &model,
        c,
        None,
        Sources {
            derived: &derived,
            repack: &repack,
        },
    )
    .unwrap()
}

fn with(colliders: Vec<PhysBoneCollider>) -> KeyedTree {
    tree(&config(colliders))
}

struct World {
    fake: FakeResonite,
    c: Connection,
    id: String,
    definitions: Definitions,
}

impl World {
    fn of(tree: &KeyedTree) -> World {
        let (fake, c) = connected();
        let slot = avatar_slot(tree);
        let id = slot["id"].as_str().unwrap().to_owned();
        fake.set_world(world_with(slot));
        World {
            fake,
            c,
            id,
            definitions: Definitions::new(),
        }
    }

    fn read(&mut self) -> LiveAvatar {
        let mut reader = AvatarReader::new(
            &self.id,
            Structure::default(),
            std::mem::take(&mut self.definitions),
        );
        run(&mut reader, &mut self.c);
        let (result, definitions) = reader.into_parts();
        self.definitions = definitions;
        Collected::build(result.unwrap().unwrap())
    }

    /// One sync of `module`, all the way: its plan and report.
    fn sync(&mut self, module: &dyn Module, project: &KeyedTree, pick: &Pick) -> (Plan, Report) {
        let live = self.read();
        let aligned = align(project, &live, &[], &modules());
        let mut ids = IdAlloc::new(&format!("t{}", self.fake.request_log().len()));
        let plan = module.plan(&Context::of(project, &aligned), pick, &mut ids);
        guard::check(&plan.op_list(), &live).unwrap_or_else(|v| panic!("{v:?}\n{plan:#?}"));
        let mut sender = BatchSender::new(plan.op_list());
        run(&mut sender, &mut self.c);
        let outcome = sender.into_outcome().unwrap();
        let after = self.read();
        let expects: Vec<Expect> = plan.expects.iter().map(|(_, e)| e.clone()).collect();
        let r = write_report(&plan, &outcome, Some(&check::check(&expects, &after)));
        assert!(r.all_written(), "{r:#?}");
        (plan, r)
    }

    fn rows(&mut self, module: &dyn Module, project: &KeyedTree) -> (Vec<Row>, Counts) {
        let live = self.read();
        let aligned = align(project, &live, &[], &modules());
        let r = compare(&Context::of(project, &aligned), &[module]).remove(0);
        (r.rows, r.counts)
    }

    fn in_game(
        &mut self,
        project: &KeyedTree,
    ) -> (
        Vec<InGameSphere>,
        Vec<ProjectOnlySphere>,
        Vec<WorldOnlySphere>,
    ) {
        let live = self.read();
        let aligned = align(project, &live, &[], &modules());
        in_game(&Context::of(project, &aligned))
    }

    /// Changes the world's JSON at the slot `path` (below the avatar root).
    fn edit(&self, path: &str, edit: impl FnOnce(&mut Value)) {
        fn find<'a>(s: &'a mut Value, names: &[&str]) -> &'a mut Value {
            let Some((first, rest)) = names.split_first() else {
                return s;
            };
            let child = s["children"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|c| c["name"]["value"] == *first)
                .unwrap_or_else(|| panic!("no {first}"));
            find(child, rest)
        }
        self.fake.edit_world(|w| {
            let avatar = w["children"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|c| c["id"] == self.id.as_str())
                .unwrap();
            edit(find(avatar, &path.split('/').collect::<Vec<_>>()));
        });
    }

    /// Puts a slot with a sphere (or another component type) below `path`.
    fn put(&self, path: &str, name: &str, ty: &str, radius: f64, position: [f64; 3]) {
        let [x, y, z] = position;
        let slot = json!({
            "id": format!("W_{name}"), "isReferenceOnly": false, "children": [],
            "name": {"id": format!("W_{name}_n"), "value": name},
            "isActive": {"id": format!("W_{name}_a"), "value": true},
            "position": {"id": format!("W_{name}_p"), "value": {"x": x, "y": y, "z": z}},
            "rotation": {"id": format!("W_{name}_r"), "value": {"x": 0.0, "y": 0.0, "z": 0.0, "w": 1.0}},
            "scale": {"id": format!("W_{name}_s"), "value": {"x": 1.0, "y": 1.0, "z": 1.0}},
            "components": [{"id": format!("W_{name}_c"), "isReferenceOnly": false,
                "componentType": format!("[FrooxEngine]FrooxEngine.{ty}"),
                "members": {
                    "Enabled": {"$type": "bool", "id": format!("W_{name}_e"), "value": true},
                    "Radius": {"$type": "float", "id": format!("W_{name}_rad"), "value": radius}}}]});
        self.edit(path, |s| {
            s["children"].as_array_mut().unwrap().push(slot);
        });
    }
}

fn set_radius(s: &mut Value, r: f64) {
    for c in s["components"].as_array_mut().unwrap() {
        if c["componentType"].as_str().unwrap().ends_with(SPHERE) {
            c["members"]["Radius"]["value"] = r.into();
        }
    }
}

fn row<'a>(rows: &'a [Row], subject: &str) -> &'a Row {
    rows.iter()
        .find(|r| r.subject == subject)
        .unwrap_or_else(|| panic!("no row {subject}: {rows:#?}"))
}

fn field_keys(r: &Row) -> Vec<&str> {
    r.fields.iter().map(|f| f.field.key).collect()
}

fn kinds(plan: &Plan) -> Vec<ChangeKind> {
    plan.changes.iter().map(|c| c.kind).collect()
}

/// A sphere on the bone, one at an offset, and a capsule with an offset of its own.
fn some() -> Vec<PhysBoneCollider> {
    let mut capsule = collider("Rod", "Chest", 0.05, [0.02, 0.1, -0.03]);
    capsule.shape = ColliderShape::Capsule {
        radius: 0.05,
        height: 0.2,
    };
    vec![
        collider("Ball", "Hips", 0.1, [0.0; 3]),
        collider("Side", "Hips", 0.08, [0.1, 0.02, -0.05]),
        capsule,
    ]
}

/// Asserts that what the game has, taken into the config's spheres, is what the config had.
fn assert_taken_is(w: &mut World, project: &KeyedTree, want: &[PhysBoneCollider]) {
    let (both, only, _) = w.in_game(project);
    assert!(only.is_empty(), "{only:#?}");
    for k in want {
        let spheres = collider_spheres(k);
        let mut taken = vec![
            ColliderSphere {
                radius: 9.0,
                offset: [9.0; 3],
            };
            spheres.len()
        ];
        for s in both.iter().filter(|s| s.collider == k.name) {
            assert!(!s.differs(&spheres[s.sphere]), "{s:#?}");
            s.take(&mut taken[s.sphere]);
        }
        for (a, b) in taken.iter().zip(&spheres) {
            assert!((a.radius - b.radius).abs() < 1e-5, "{a:?} {b:?}");
            for i in 0..3 {
                assert!((a.offset[i] - b.offset[i]).abs() < 1e-5, "{a:?} {b:?}");
            }
        }
    }
}

#[test]
fn the_writers_own_tree_compares_all_same_a_row_per_sphere() {
    let t = with(some());
    let mut w = World::of(&t);
    let (rows, counts) = w.rows(&Colliders, &t);
    assert!(counts.all_same(), "{rows:#?}");
    // the capsule's three spheres, numbered
    assert_eq!(counts.same, 5, "{rows:#?}");
    assert_eq!(row(&rows, "Rod 3").slot, format!("{CHEST}/Rod 3"));
    assert!(rows.iter().all(|r| r.notes.is_empty()), "{rows:#?}");
    assert_eq!(module_score(&rows), Some(100));
    assert_taken_is(&mut w, &t, &some());
}

/// Radius and offset are written where the sphere is, so the component stays and the chain's list keeps naming it; Take
/// then gives the config's own values back (the axes and units are the same on both sides).
#[test]
fn values_are_written_in_place_and_taken_back_the_same() {
    let mut old = some();
    old[0].shape = ColliderShape::Sphere { radius: 0.2 };
    old[1].offset = [-0.1, 0.0, 0.07];
    old[2].offset = [0.0, 0.06, 0.0];
    let project = with(some());
    let mut w = World::of(&with(old));
    let (rows, _) = w.rows(&Colliders, &project);
    assert_eq!(field_keys(row(&rows, "Ball")), [FIELD_RADIUS]);
    assert_eq!(field_keys(row(&rows, "Side")), [FIELD_OFFSET]);
    let (plan, _) = w.sync(&Colliders, &project, &Pick::All);
    assert!(
        kinds(&plan).iter().all(|k| *k == ChangeKind::Set),
        "{plan:#?}"
    );
    let (rows, counts) = w.rows(&Colliders, &project);
    assert!(counts.all_same(), "{rows:#?}");
    let (rows, counts) = w.rows(&DynamicBones, &project);
    assert!(counts.all_same(), "{rows:#?}");
    assert_taken_is(&mut w, &project, &some());
}

/// A sphere the user moved into a turned and scaled slot in between: compared, taken and written by where it ends up.
#[test]
fn slots_between_the_bone_and_the_sphere_count_in() {
    let project = with(vec![collider("Side", "Hips", 0.08, [0.1, 0.02, -0.05])]);
    let mut w = World::of(&project);
    w.edit(HIPS, |s| {
        let children = s["children"].as_array_mut().unwrap();
        let i = children
            .iter()
            .position(|c| c["name"]["value"] == "Side")
            .unwrap();
        let mut side = children.remove(i);
        side["position"]["value"] = json!({"x": 0.1, "y": 0.0, "z": 0.0});
        set_radius(&mut side, 0.05);
        // a quarter turn about Z, twice the size: the centre is 0.2 along the holder's X, the bone's Y
        let h = std::f64::consts::FRAC_1_SQRT_2;
        children.push(json!({
            "id": "W_h", "isReferenceOnly": false, "components": [], "children": [side],
            "name": {"id": "W_hn", "value": "Holder"},
            "isActive": {"id": "W_ha", "value": true},
            "position": {"id": "W_hp", "value": {"x": 0.0, "y": 0.0, "z": 0.3}},
            "rotation": {"id": "W_hr", "value": {"x": 0.0, "y": 0.0, "z": h, "w": h}},
            "scale": {"id": "W_hs", "value": {"x": 2.0, "y": 2.0, "z": 2.0}}}));
    });
    let (both, _, only) = w.in_game(&project);
    assert_eq!((both.len(), only.len()), (1, 0), "{both:#?} {only:#?}");
    let mut s = ColliderSphere {
        radius: 0.0,
        offset: [0.0; 3],
    };
    assert!(both[0].take(&mut s));
    assert!((s.radius - 0.1).abs() < 1e-5, "{s:?}");
    for (a, b) in s.offset.iter().zip([0.0, 0.2, 0.3]) {
        assert!((a - b).abs() < 1e-5, "{s:?}");
    }
    let (plan, _) = w.sync(&Colliders, &project, &Pick::All);
    assert_eq!(kinds(&plan), [ChangeKind::Set]);
    let (rows, counts) = w.rows(&Colliders, &project);
    assert!(counts.all_same(), "{rows:#?}");
    // stretched unevenly it has no single radius: said, and left alone
    w.edit(&format!("{HIPS}/Holder"), |s| {
        s["scale"]["value"]["x"] = 3.0.into();
    });
    let (rows, counts) = w.rows(&Colliders, &project);
    assert_eq!(counts.not_comparable, 1, "{rows:#?}");
    assert_eq!(rows[0].note, Some(NOTE_SCALE));
}

/// A sphere on the bone itself that gets an offset needs a slot of its own: replaced. The chain's list then names
/// nothing; the confirm and the row say the chain needs a Send, and that Send puts it right.
#[test]
fn a_replaced_sphere_leaves_its_chain_to_be_sent_and_says_so() {
    let mut world = config(vec![collider("Ball", "Hips", 0.1, [0.0; 3])]);
    // another chain in the game names it too; the project's does not
    world.physbones.chains[1].colliders = vec!["Ball".into()];
    let project = with(vec![collider("Ball", "Hips", 0.1, [0.0, 0.1, 0.0])]);
    let mut w = World::of(&tree(&world));
    let (rows, _) = w.rows(&Colliders, &project);
    assert_eq!(field_keys(&rows[0]), [FIELD_OFFSET], "{rows:#?}");
    assert_eq!(rows[0].notes, [Note::new(NOTE_REPLACE)]);
    let (plan, _) = w.sync(&Colliders, &project, &Pick::All);
    assert_eq!(kinds(&plan), [ChangeKind::Replace]);
    assert_eq!(
        plan.changes[0].notes,
        [
            Note::named(NOTE_CHAIN_SEND, "Tail"),
            Note::named(NOTE_CHAIN_LOSES, "Hand.L")
        ]
    );
    // the sphere is right, and the row keeps saying what is left to do
    let (rows, counts) = w.rows(&Colliders, &project);
    assert!(counts.all_same(), "{rows:#?}");
    assert_eq!(rows[0].notes, [Note::named(NOTE_CHAIN_SEND, "Tail")]);
    let (chains, _) = w.rows(&DynamicBones, &project);
    assert_eq!(row(&chains, "Tail").kind, RowKind::Differs, "{chains:#?}");
    w.sync(&DynamicBones, &project, &Pick::All);
    let (chains, counts) = w.rows(&DynamicBones, &project);
    assert!(counts.all_same(), "{chains:#?}");
    let (rows, _) = w.rows(&Colliders, &project);
    assert!(rows[0].notes.is_empty(), "{rows:#?}");
}

/// The other way round nothing is replaced: the slot stays and moves onto the bone. The chain, which the package would
/// point at the bone's component, still finds its collider and has nothing to write.
#[test]
fn a_sphere_that_loses_its_offset_keeps_its_component_and_its_chain() {
    let project = with(vec![collider("Ball", "Hips", 0.1, [0.0; 3])]);
    let mut w = World::of(&with(vec![collider("Ball", "Hips", 0.1, [0.0, 0.1, 0.0])]));
    let (plan, _) = w.sync(&Colliders, &project, &Pick::All);
    assert_eq!(kinds(&plan), [ChangeKind::Set]);
    for m in [&Colliders as &dyn Module, &DynamicBones] {
        let (rows, counts) = w.rows(m, &project);
        assert!(counts.all_same(), "{rows:#?}");
        assert!(rows.iter().all(|r| r.notes.is_empty()), "{rows:#?}");
    }
}

/// Two spheres on one bone in another order than the package's: told apart by their size, and the chain that names
/// only one of them keeps naming that one.
#[test]
fn spheres_on_one_bone_are_told_apart_whatever_their_order() {
    let mut c = config(vec![
        collider("Small", "Hips", 0.05, [0.0; 3]),
        collider("Big", "Hips", 0.2, [0.0; 3]),
    ]);
    c.physbones.chains[0].colliders = vec!["Small".into()];
    c.physbones.chains[1].colliders = vec!["Big".into()];
    let project = tree(&c);
    let mut w = World::of(&project);
    w.edit(HIPS, |s| {
        s["components"].as_array_mut().unwrap().reverse();
    });
    for m in [&Colliders as &dyn Module, &DynamicBones] {
        let (rows, counts) = w.rows(m, &project);
        assert!(counts.all_same() && counts.same == 2, "{rows:#?}");
        assert_eq!(module_score(&rows), Some(100), "{rows:#?}");
    }
}

/// A shape that became a sphere, and a bone that changed: spheres are added and replaced; what is left over of the old
/// capsule stays until it is picked.
#[test]
fn another_shape_and_another_bone() {
    let mut rod = collider("Rod", "Hips", 0.05, [0.0, 0.0, 0.1]);
    rod.shape = ColliderShape::Capsule {
        radius: 0.05,
        height: 0.2,
    };
    let project = with(vec![collider("Rod", "Hips", 0.05, [0.0, 0.0, 0.1])]);
    let mut w = World::of(&with(vec![rod.clone()]));
    w.sync(&Colliders, &project, &Pick::All);
    let (rows, counts) = w.rows(&Colliders, &project);
    assert_eq!((counts.same, counts.only_in_world), (1, 2), "{rows:#?}");

    let mut w = World::of(&project);
    let capsule = with(vec![rod]);
    let (_, counts) = w.rows(&Colliders, &capsule);
    assert_eq!(counts.only_in_project, 2);
    w.sync(&Colliders, &capsule, &Pick::All);
    let (rows, counts) = w.rows(&Colliders, &capsule);
    assert!(counts.all_same(), "{rows:#?}");

    let moved = with(vec![collider("Rod", "Chest", 0.05, [0.0, 0.0, 0.1])]);
    let mut w = World::of(&project);
    let (rows, _) = w.rows(&Colliders, &moved);
    assert_eq!(field_keys(&rows[0]), [FIELD_BONE], "{rows:#?}");
    // its offset is from the other bone: not taken
    let (both, _, _) = w.in_game(&moved);
    assert_eq!(both[0].offset, crate::compare::InGame::Missing);
    w.sync(&Colliders, &moved, &Pick::All);
    let (rows, counts) = w.rows(&Colliders, &moved);
    assert!(counts.all_same(), "{rows:#?}");
    let after = w.read();
    assert!(
        after.tree.slot(&format!("{HIPS}/Rod")).is_none(),
        "the old slot is gone"
    );
}

/// What only the game has: never removed by Send all, removed when picked (with the slot that was there for it), taken
/// when the config can hold it. Other colliders are not listed at all.
#[test]
fn a_sphere_only_in_the_game() {
    let project = with(vec![collider("Ball", "Hips", 0.1, [0.0; 3])]);
    let mut w = World::of(&project);
    w.put(CHEST, "Extra", SPHERE, 0.07, [0.0, 0.2, 0.0]);
    w.put(CHEST, "Body", "SphereCollider", 0.07, [0.0, 0.2, 0.0]);
    w.put("Model", "Loose", SPHERE, 0.07, [0.0, 0.2, 0.0]);
    let (rows, counts) = w.rows(&Colliders, &project);
    assert_eq!((counts.same, counts.only_in_world), (1, 2), "{rows:#?}");
    let (_, _, only) = w.in_game(&project);
    let extra = only.iter().find(|s| s.name == "Extra").unwrap();
    assert_eq!(
        extra.take,
        Ok((
            "Chest".to_owned(),
            ColliderSphere {
                radius: 0.07,
                offset: [0.0, 0.2, 0.0]
            }
        ))
    );
    let loose = only.iter().find(|s| s.name == "Loose").unwrap();
    assert_eq!(loose.take, Err(Note::new(NOTE_NO_BONE)));
    let (plan, _) = w.sync(&Colliders, &project, &Pick::All);
    assert!(plan.is_empty(), "{plan:#?}");
    let (plan, _) = w.sync(&Colliders, &project, &Pick::row(extra.row));
    assert_eq!(kinds(&plan), [ChangeKind::Remove]);
    let after = w.read();
    assert!(after.tree.slot(&format!("{CHEST}/Extra")).is_none());
    assert!(after.tree.slot(&format!("{CHEST}/Body")).is_some());
    // switched off, the config can't hold it
    w.put(CHEST, "Off", SPHERE, 0.07, [0.0; 3]);
    w.edit(&format!("{CHEST}/Off"), |s| {
        s["isActive"]["value"] = false.into()
    });
    let (_, _, only) = w.in_game(&project);
    let off = only.iter().find(|s| s.name == "Off").unwrap();
    assert_eq!(off.take, Err(Note::new(NOTE_OFF)));
}

/// A radius the world drives is neither compared nor written, and a sphere it is on is not replaced.
#[test]
fn driven_values_are_left_alone() {
    let mut w = World::of(&with(vec![collider("Ball", "Hips", 0.1, [0.0; 3])]));
    let target = Key {
        slot: HIPS.into(),
        component: with(vec![collider("Ball", "Hips", 0.1, [0.0; 3])]).colliders[0]
            .key
            .component
            .clone(),
        member: "Radius".into(),
    };
    let mut live = w.read();
    live.driven.insert(target);
    let check = |project: &KeyedTree| {
        let aligned = align(project, &live, &[], &modules());
        let cx = Context::of(project, &aligned);
        let row = Colliders.compare(&cx).remove(0);
        (row, Colliders.plan(&cx, &Pick::All, &mut IdAlloc::new("t")))
    };
    let (row, plan) = check(&with(vec![collider("Ball", "Hips", 0.3, [0.0; 3])]));
    assert_eq!(row.kind, RowKind::Same);
    assert_eq!(row.driven, [FieldName::new(FIELD_RADIUS)]);
    assert!(plan.is_empty());
    let (_, plan) = check(&with(vec![collider("Ball", "Hips", 0.1, [0.0, 0.1, 0.0])]));
    assert!(plan.is_empty() && plan.changes.is_empty(), "{plan:#?}");
    assert_eq!(plan.skipped[0].note, Note::new(NOTE_DRIVEN));
}

/// A renamed slot is found by its bone, shape and size with a score below 100 %; a link by hand goes before every
/// guess and pins the components, not the bone.
#[test]
fn renamed_and_linked_by_hand() {
    let project = with(vec![
        collider("Left", "Hips", 0.1, [0.1, 0.0, 0.0]),
        collider("Right", "Hips", 0.1, [-0.1, 0.0, 0.0]),
    ]);
    let mut w = World::of(&project);
    w.edit(&format!("{HIPS}/Left"), |s| {
        s["name"]["value"] = "Cushion".into()
    });
    let live = w.read();
    let aligned = align(&project, &live, &[], &modules());
    let cx = Context::of(&project, &aligned);
    let rows = Colliders.compare(&cx);
    let left = row(&rows, "Left");
    assert_eq!(left.kind, RowKind::Same, "{rows:#?}");
    assert_eq!(left.score.unwrap().how, crate::compare::How::Guessed);
    // by hand the other way round
    let at = |name: &str| rows.iter().position(|r| r.subject == name).unwrap();
    let c = crate::compare::candidates(&Colliders, &rows, &cx, at("Left"));
    assert_eq!(c.len(), 2);
    let links = links_for(&Colliders, &cx, at("Left"), at("Right"));
    assert_eq!(links.len(), 1);
    assert!(links[0].components.is_some());
    let linked = align(&project, &live, &links, &modules());
    let rows = Colliders.compare(&Context::of(&project, &linked));
    let left = row(&rows, "Left");
    assert_eq!(left.score, Some(Score::BY_HAND), "{rows:#?}");
    assert_eq!(field_keys(left), [FIELD_OFFSET]);
}

/// The boundary to dynamic bones: this module owns the components and the slots that are there for them, dynamic bones
/// the lists and the bones; nothing is owned twice.
#[test]
fn owns_the_colliders_and_their_slots_not_the_lists_or_the_bones() {
    let t = with(some());
    let mut mine = BTreeSet::new();
    for (k, _) in t.entries() {
        let owners: Vec<&str> = modules()
            .iter()
            .filter(|m| m.owns(&k, &t))
            .map(|m| m.id())
            .collect();
        assert!(owners.len() < 2, "{k}: {owners:?}");
        if owners == ["colliders"] {
            mine.insert(k.to_string());
        } else {
            assert!(!k.to_string().contains(SPHERE), "{k}");
        }
    }
    assert!(mine.contains(&format!("{HIPS}#{SPHERE}[0].Radius")));
    assert!(mine.contains(&format!("{HIPS}/Side.Position")));
    assert!(!mine.contains(&format!("{HIPS}.Position")));
    assert!(!mine.iter().any(|k| k.contains("StaticColliders")));
}

#[test]
fn a_targeted_reread_brings_the_radius_and_the_place() {
    let project = with(vec![collider("Side", "Hips", 0.08, [0.1, 0.0, 0.0])]);
    let mut w = World::of(&project);
    let live = w.read();
    let aligned = align(&project, &live, &[], &modules());
    let targets = Colliders.ids_for(&Context::of(&project, &aligned), 0);
    assert_eq!(targets.len(), 2, "{targets:?}");
    w.edit(&format!("{HIPS}/Side"), |s| {
        s["position"]["value"]["x"] = 0.3.into();
        set_radius(s, 0.2);
    });
    let mut reader = PatchReader::new(targets);
    run(&mut reader, &mut w.c);
    let patched = live
        .patched(&reader.into_result().unwrap().unwrap())
        .unwrap();
    let aligned = align(&project, &patched, &[], &modules());
    let rows = Colliders.compare(&Context::of(&project, &aligned));
    assert_eq!(field_keys(&rows[0]), [FIELD_RADIUS, FIELD_OFFSET]);
}

/// A slot is only removed when nothing is left on it.
#[test]
fn the_guard_keeps_slots_that_hold_something() {
    let project = with(vec![collider("Side", "Hips", 0.08, [0.1, 0.0, 0.0])]);
    let live = World::of(&project).read();
    let id = |k: Key| Ids::of(&live).id(&k).unwrap().to_owned();
    let slot = Op::RemoveSlot {
        id: id(field_key(&format!("{HIPS}/Side"), "")),
    };
    let component = Op::RemoveComponent {
        id: id(project.colliders[0].key.clone()),
    };
    assert_eq!(guard::check(&[component, slot.clone()], &live), Ok(()));
    let hips = Op::RemoveSlot {
        id: id(field_key(HIPS, "")),
    };
    for ops in [vec![slot], vec![hips]] {
        let bad = guard::check(&ops, &live).unwrap_err();
        assert!(
            matches!(bad[0], guard::Violation::NotEmpty { .. }),
            "{bad:?}"
        );
    }
}
