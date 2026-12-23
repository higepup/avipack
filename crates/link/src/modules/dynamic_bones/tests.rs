//! The dynamic bones module against the fake Resonite: both sides from avipack's own writer (the world as an older
//! state of the project), every sync through the protocol (plan, guard, one batch, read again, check, compare).

use super::*;
use crate::avatars::tests::connected;
use crate::compare::{
    AppValue, Counts, InGame, Score, align, compare, compare_all, links_for, modules, same,
};
use crate::connection::Connection;
use crate::drives::Definitions;
use crate::fake::{FakeResonite, avatar_slot, world_with};
use crate::live::{AvatarReader, Collected, Structure};
use crate::protocol::Request;
use crate::step::run;
use crate::write::{
    BatchSender, ChangeStatus, Report, Skipped, check, guard, report as write_report,
};
use avipack_core::config::{
    AvatarConfig, ColliderShape, DynamicBoneSettings, PhysBoneChain, PhysBoneCollider,
};
use avipack_core::derived::DerivedData;
use avipack_core::resonite::expected::{self, KeyedTree};
use avipack_core::resonite::{Sources, glb};
use avipack_core::textures::repack::Repack;
use serde_json::Value;

const TAIL: &str = "Model/Armature/Hips/Tail";
const HAND_L: &str = "Model/Armature/Hips/Spine/Chest/Shoulder.L/UpperArm.L/LowerArm.L/Hand.L";
const HAND_R: &str = "Model/Armature/Hips/Spine/Chest/Shoulder.R/UpperArm.R/LowerArm.R/Hand.R";

fn model() -> glb::Model {
    glb::Model::read(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../core/tests/fixtures/resonite/avatar/humanoid.glb"
    )))
    .unwrap()
}

fn chain(root: &str) -> PhysBoneChain {
    PhysBoneChain {
        root_bone: root.into(),
        ignored_bones: vec![],
        kind: Default::default(),
        origin: Default::default(),
        settings: Default::default(),
        colliders: vec![],
        resonite_per_child: false,
        dynamic_bone: None,
        dynamic_bone_off: false,
    }
}

fn ball() -> PhysBoneCollider {
    PhysBoneCollider {
        name: "Ball".into(),
        bone: "Hips".into(),
        shape: ColliderShape::Sphere { radius: 0.1 },
        offset: [0.0; 3],
        resonite_spheres: None,
        resonite_spheres_off: false,
    }
}

/// The humanoid with these chains and colliders.
fn config(chains: Vec<PhysBoneChain>, colliders: Vec<PhysBoneCollider>) -> AvatarConfig {
    let mut c = AvatarConfig {
        name: "Avipack Humanoid".into(),
        ..AvatarConfig::default()
    };
    c.physbones.chains = chains;
    c.physbones.colliders = colliders;
    c
}

/// The tail (with the Ball collider) and the left hand.
fn base() -> AvatarConfig {
    let mut tail = chain("Tail");
    tail.colliders = vec!["Ball".into()];
    config(vec![tail, chain("Hand.L")], vec![ball()])
}

fn tree(c: &AvatarConfig) -> KeyedTree {
    let derived = DerivedData::default();
    let repack = Repack::default();
    expected::expected(
        &model(),
        c,
        None,
        Sources {
            derived: &derived,
            repack: &repack,
        },
    )
    .unwrap()
}

/// A chain's own Resonite values with another elasticity.
fn with_elasticity(mut c: PhysBoneChain, e: f32) -> PhysBoneChain {
    c.dynamic_bone = Some(DynamicBoneSettings {
        elasticity: e,
        ..DynamicBoneSettings::default()
    });
    c
}

struct World {
    fake: FakeResonite,
    c: Connection,
    id: String,
    definitions: Definitions,
}

impl World {
    /// The fake holding `tree` as the only avatar.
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

    /// Plans (on the read matched to the project), guards, sends, reads again and checks: the plan, the report
    /// and the read after.
    fn sync(&mut self, project: &KeyedTree, pick: &Pick) -> (Plan, Report, LiveAvatar) {
        let live = self.read();
        let mut ids = IdAlloc::new("t");
        let aligned = align(project, &live, &[], &crate::compare::modules());
        let plan = DynamicBones.plan(&Context::of(project, &aligned), pick, &mut ids);
        if let Err(v) = guard::check(&plan.op_list(), &live) {
            let r = Report::refused(&plan, v);
            return (plan, r, live);
        }
        let mut sender = BatchSender::new(plan.op_list());
        run(&mut sender, &mut self.c);
        let outcome = sender.into_outcome().unwrap();
        let after = self.read();
        let expects: Vec<Expect> = plan.expects.iter().map(|(_, e)| e.clone()).collect();
        let checked = check::check(&expects, &after);
        let r = write_report(&plan, &outcome, Some(&checked));
        (plan, r, after)
    }

    fn batches(&self) -> Vec<Request> {
        self.fake
            .request_log()
            .into_iter()
            .filter(|r| matches!(r, Request::DataModelOperationBatch { .. }))
            .collect()
    }

    /// Changes the world's JSON at the slot `path` (below the avatar root).
    fn edit_slot(&self, path: &str, edit: impl FnOnce(&mut Value)) {
        fn find<'a>(s: &'a mut Value, names: &[&str]) -> Option<&'a mut Value> {
            let Some((first, rest)) = names.split_first() else {
                return Some(s);
            };
            let child = s["children"]
                .as_array_mut()?
                .iter_mut()
                .find(|c| c["name"]["value"] == *first)?;
            find(child, rest)
        }
        let id = self.id.clone();
        self.fake.edit_world(|w| {
            let avatar = w["children"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|c| c["id"] == id.as_str())
                .unwrap();
            let names: Vec<&str> = path.split('/').filter(|n| !n.is_empty()).collect();
            edit(find(avatar, &names).unwrap());
        });
    }
}

fn rows_of(project: &KeyedTree, live: &LiveAvatar) -> (Vec<Row>, Counts) {
    let r = compare(
        &Context {
            project,
            world: live,
            matching: &Default::default(),
        },
        &[&DynamicBones],
    )
    .remove(0);
    assert_eq!(r.id, "dynamic_bones");
    (r.rows, r.counts)
}

fn row<'a>(rows: &'a [Row], slot: &str) -> &'a Row {
    rows.iter()
        .find(|r| r.slot == slot)
        .unwrap_or_else(|| panic!("no row on {slot}: {rows:#?}"))
}

fn kinds(plan: &Plan) -> Vec<ChangeKind> {
    plan.changes.iter().map(|c| c.kind).collect()
}

#[test]
fn the_writers_own_tree_compares_all_same() {
    let t = tree(&base());
    let mut w = World::of(&t);
    let live = w.read();
    let (rows, counts) = rows_of(&t, &live);
    assert!(counts.all_same(), "{rows:#?}");
    assert_eq!(counts.same, 2);
    assert_eq!(row(&rows, TAIL).subject, "Tail");
    assert!(rows.iter().all(|r| r.notes.is_empty()), "{rows:#?}");
    // nothing to do
    let mut ids = IdAlloc::new("t");
    let plan = DynamicBones.plan(
        &Context {
            project: &t,
            world: &live,
            matching: &Default::default(),
        },
        &Pick::All,
        &mut ids,
    );
    assert!(plan.is_empty() && plan.changes.is_empty(), "{plan:#?}");
}

#[test]
fn a_changed_value_a_missing_and_an_extra_chain_show_as_their_kinds() {
    // the world: the tail with the old elasticity, the left hand; the project: a new elasticity, the right
    // hand instead of the left
    let world = tree(&base());
    let mut c = base();
    c.physbones.chains = vec![
        with_elasticity(c.physbones.chains[0].clone(), 150.0),
        chain("Hand.R"),
    ];
    let project = tree(&c);
    let mut w = World::of(&world);
    let (rows, counts) = rows_of(&project, &w.read());
    assert_eq!(
        (counts.differs, counts.only_in_project, counts.only_in_world),
        (1, 1, 1),
        "{rows:#?}"
    );
    let tail = row(&rows, TAIL);
    let elasticity = tail
        .fields
        .iter()
        .find(|f| f.field == FieldName::named("link-field-member", "Elasticity"))
        .unwrap();
    assert_eq!(elasticity.project, Shown::Text("150.0000".into()));
    assert_eq!(row(&rows, HAND_R).kind, RowKind::OnlyInProject);
    assert_eq!(row(&rows, HAND_L).kind, RowKind::OnlyInWorld);
}

#[test]
fn sync_writes_the_planned_operations_in_one_batch_then_all_compares_same() {
    let world = tree(&base());
    let mut c = base();
    c.physbones.chains[0] = with_elasticity(c.physbones.chains[0].clone(), 150.0);
    c.physbones.chains.push(chain("Hand.R"));
    let project = tree(&c);
    let mut w = World::of(&world);
    let (plan, report, after) = w.sync(&project, &Pick::All);
    assert_eq!(
        kinds(&plan),
        [ChangeKind::Set, ChangeKind::Add],
        "{plan:#?}"
    );
    assert!(report.all_written(), "{report:#?}");
    // exactly the planned operations, in one batch
    let batches = w.batches();
    assert_eq!(batches.len(), 1);
    // (as the fake read it: through the JSON text)
    let sent = crate::write::batch::request(&plan.op_list()).to_json("m");
    let sent = Request::from_value(&serde_json::from_str(&sent).unwrap()).unwrap();
    assert_eq!(batches[0], sent);
    // the set writes the values that differ: the chain's own values replace all the mapped ones
    let Op::UpdateComponent { members, .. } = &plan.ops[0].op else {
        panic!("{:?}", plan.ops[0]);
    };
    let mut differing: Vec<String> = plan.changes[0]
        .fields
        .iter()
        .filter_map(|f| f.field.name.clone())
        .collect();
    assert!(differing.contains(&"Elasticity".to_owned()));
    differing.sort();
    assert_eq!(members.keys().cloned().collect::<Vec<_>>(), differing);
    // read again: all same; the added chain moves its bones (they read driven)
    let (rows, counts) = rows_of(&project, &after);
    assert!(counts.all_same(), "{rows:#?}");
    assert_eq!(counts.same, 3);
    let thumb = format!("{HAND_R}/Thumb1.R");
    assert!(after.is_driven(&field_key(&thumb, "Position")));
    // the "left hand" chain the world had is untouched
    assert!(after.components_of(CHAIN).count() == 3);
}

#[test]
fn an_added_chain_has_every_value_the_package_writes() {
    let world = tree(&config(vec![], vec![]));
    let project = tree(&config(vec![chain("Tail")], vec![]));
    let mut w = World::of(&world);
    let (plan, report, after) = w.sync(&project, &Pick::All);
    assert!(report.all_written(), "{report:#?}");
    // the add, then its enum values
    let ops: Vec<&str> = plan
        .ops
        .iter()
        .map(|p| match p.op {
            Op::AddComponent { .. } => "add",
            Op::UpdateComponent { .. } => "update",
            _ => "other",
        })
        .collect();
    assert_eq!(ops, ["add", "update"]);
    let p = project
        .slot(TAIL)
        .unwrap()
        .components_of(CHAIN)
        .next()
        .unwrap();
    let a = after
        .tree
        .slot(TAIL)
        .unwrap()
        .components_of(CHAIN)
        .next()
        .unwrap();
    for (m, t) in &p.members {
        // an empty list sent is no change (Resonite's component has it empty already; the fake has nothing)
        if RUN_TIME.contains(&m.as_str())
            || !t.ty.as_ref().is_none_or(|ty| ty.comparable())
            || t.value == Val::Count(0)
        {
            continue;
        }
        let r = a.member(m).unwrap_or_else(|| panic!("{m} not written"));
        assert!(same_value(t, r), "{m}: {t:?} / {r:?}");
    }
}

#[test]
fn the_guard_refuses_a_target_outside_the_avatar_and_nothing_is_sent() {
    let t = tree(&base());
    let mut w = World::of(&t);
    // a second copy of the avatar beside it: its ids are not the picked avatar's
    let other: Value =
        serde_json::from_str(&avatar_slot(&t).to_string().replace("Fake_", "Copy_")).unwrap();
    let outside = other["children"][1]["id"].as_str().unwrap().to_owned();
    w.fake.edit_world(|world| {
        let mut other = other.clone();
        other["id"] = "Other".into();
        world["children"].as_array_mut().unwrap().push(other);
    });
    let live = w.read();
    let op = Op::UpdateSlot {
        id: outside.clone(),
        position: vec![0.0; 3],
        rotation: vec![0.0, 0.0, 0.0, 1.0],
    };
    let err = guard::check(&[op], &live).unwrap_err();
    assert!(matches!(&err[0], crate::write::Violation::Outside { id, .. } if *id == outside));
    // a planned sync never names anything outside the avatar
    let mut c = base();
    c.physbones.chains[0] = with_elasticity(c.physbones.chains[0].clone(), 10.0);
    let (_, report, _) = w.sync(&tree(&c), &Pick::All);
    assert!(
        report.refused.is_empty() && report.all_written(),
        "{report:#?}"
    );
    assert_eq!(w.batches().len(), 1);
}

#[test]
fn a_failed_write_is_reported_with_what_was_and_was_not_written() {
    let world = tree(&base());
    let mut c = base();
    c.physbones.chains[0] = with_elasticity(c.physbones.chains[0].clone(), 150.0);
    c.physbones.chains.push(chain("Hand.R"));
    let project = tree(&c);
    let mut w = World::of(&world);
    w.fake.refuse_operations_with(
        "\"Elasticity\":{\"$type\":\"float\",\"value\":150",
        "Access denied.",
    );
    let (plan, report, after) = w.sync(&project, &Pick::All);
    assert!(!report.all_written());
    let set = plan
        .changes
        .iter()
        .position(|c| c.kind == ChangeKind::Set)
        .unwrap();
    let add = plan
        .changes
        .iter()
        .position(|c| c.kind == ChangeKind::Add)
        .unwrap();
    match &report.statuses[set] {
        ChangeStatus::Failed { errors, mismatches } => {
            assert_eq!(errors, &["Access denied."]);
            assert!(mismatches.iter().any(|(what, _, _)| what == "Elasticity"));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(report.statuses[add], ChangeStatus::Written);
    // the comparison after still shows the value
    let (rows, _) = rows_of(&project, &after);
    assert_eq!(row(&rows, TAIL).kind, RowKind::Differs);
    assert_eq!(row(&rows, HAND_R).kind, RowKind::Same);
}

#[test]
fn a_refused_enum_leaves_the_added_chain_in() {
    let project = tree(&config(vec![chain("Tail")], vec![]));
    let mut w = World::of(&tree(&config(vec![], vec![])));
    w.fake
        .refuse_operations_with("\"enumType\"", "Type not found: VibratePreset");
    let (_, report, after) = w.sync(&project, &Pick::All);
    assert!(
        matches!(&report.statuses[0], ChangeStatus::Failed { errors, .. } if errors.len() == 1)
    );
    let (rows, counts) = rows_of(&project, &after);
    assert!(counts.all_same(), "{rows:#?}");
}

#[test]
fn a_chain_whose_bones_changed_is_replaced_in_the_same_batch() {
    let world = tree(&base());
    let mut c = base();
    c.physbones.chains[0].ignored_bones = vec!["Tail.002".into()];
    let project = tree(&c);
    let mut w = World::of(&world);
    let (rows, _) = rows_of(&project, &w.read());
    let tail = row(&rows, TAIL);
    assert_eq!(tail.kind, RowKind::Differs);
    assert!(tail.notes.contains(&Note::new(NOTE_REPLACE)), "{tail:#?}");
    let (plan, report, after) = w.sync(&project, &Pick::All);
    assert_eq!(kinds(&plan), [ChangeKind::Replace, ChangeKind::RestPose]);
    assert_eq!(plan.changes[1].subject, "Tail.002");
    assert!(matches!(plan.ops[0].op, Op::RemoveComponent { .. }));
    assert!(report.all_written(), "{report:#?}");
    assert_eq!(w.batches().len(), 1);
    let (rows, counts) = rows_of(&project, &after);
    assert!(counts.all_same(), "{rows:#?}");
    // the bone the chain no longer moves is free again
    assert!(!after.is_driven(&field_key(&format!("{TAIL}/Tail.001/Tail.002"), "Position")));
}

#[test]
fn sync_all_replaces_the_old_root_chain_after_switching_to_one_chain_per_child() {
    let world = tree(&base());
    let mut c = base();
    c.physbones.chains[1].resonite_per_child = true;
    let project = tree(&c);
    let mut w = World::of(&world);
    let live = w.read();
    let (rows, counts) = rows_of(&project, &live);
    assert_eq!(
        (counts.only_in_project, counts.only_in_world),
        (5, 1),
        "{rows:#?}"
    );
    let old = row(&rows, HAND_L);
    assert!(old.notes.contains(&Note::new(NOTE_REPLACED_BY_PROJECT)));
    // one child's row alone can't be added while the old chain moves its bones
    let index = rows
        .iter()
        .position(|r| r.slot == format!("{HAND_L}/Index1.L"))
        .unwrap();
    let mut ids = IdAlloc::new("t");
    let one = DynamicBones.plan(
        &Context {
            project: &project,
            world: &live,
            matching: &Default::default(),
        },
        &Pick::row(index),
        &mut ids,
    );
    assert!(one.is_empty());
    assert_eq!(
        one.skipped,
        [Skipped {
            row: index,
            subject: "Index1.L".into(),
            note: Note::named(NOTE_SHARED, "Hand.L")
        }]
    );
    // "Sync all" removes it (listed) and adds the five in one batch
    let (plan, report, after) = w.sync(&project, &Pick::All);
    let removes: Vec<&Change> = plan
        .changes
        .iter()
        .filter(|c| c.kind == ChangeKind::Remove)
        .collect();
    assert_eq!(removes.len(), 1);
    assert_eq!(removes[0].notes, [Note::new(NOTE_REPLACED_BY_PROJECT)]);
    assert_eq!(
        plan.changes
            .iter()
            .filter(|c| c.kind == ChangeKind::Add)
            .count(),
        5
    );
    assert!(report.all_written(), "{report:#?}");
    let (rows, counts) = rows_of(&project, &after);
    assert!(counts.all_same(), "{rows:#?}");
    assert_eq!(counts.same, 6);
}

#[test]
fn sync_all_never_removes_a_chain_built_in_the_world_alone() {
    let world = tree(&base());
    let project = tree(&config(vec![chain("Hand.R")], vec![]));
    let mut w = World::of(&world);
    let (plan, report, after) = w.sync(&project, &Pick::All);
    assert_eq!(kinds(&plan), [ChangeKind::Add]);
    assert!(report.all_written());
    let (_, counts) = rows_of(&project, &after);
    assert_eq!((counts.same, counts.only_in_world), (1, 2));
}

#[test]
fn a_picked_world_only_chain_is_removed_and_its_bones_go_back_to_rest() {
    let world = tree(&config(vec![chain("Tail")], vec![]));
    let project = tree(&config(vec![], vec![]));
    let mut w = World::of(&world);
    // the swing left the tail bent
    let tail1 = format!("{TAIL}/Tail.001");
    w.edit_slot(&tail1, |s| {
        s["position"]["value"] = serde_json::json!({"x": 0.3, "y": 0.1, "z": 0.0});
        s["rotation"]["value"] =
            serde_json::json!({"x": 0.0, "y": 0.0, "z": 0.38268343, "w": 0.92387953});
    });
    let live = w.read();
    let (rows, _) = rows_of(&project, &live);
    assert_eq!(rows[0].kind, RowKind::OnlyInWorld);
    let (plan, report, after) = w.sync(&project, &Pick::row(0));
    assert_eq!(
        kinds(&plan),
        [
            ChangeKind::Remove,
            ChangeKind::RestPose,
            ChangeKind::RestPose
        ]
    );
    assert!(report.all_written(), "{report:#?}");
    let pose = |t: &KeyedTree| {
        t.slot(&tail1)
            .unwrap()
            .field("Position")
            .unwrap()
            .value
            .clone()
    };
    assert!(same_value(
        &Typed {
            ty: None,
            value: pose(&project)
        },
        &Typed {
            ty: None,
            value: pose(&after.tree)
        }
    ));
    assert_eq!(after.components_of(CHAIN).count(), 0);
}

#[test]
fn a_collider_the_world_lacks_is_noted_and_left_out() {
    // the world was built without the Ball collider; the project's tail names it
    let world = tree(&config(vec![], vec![]));
    let project = tree(&base());
    let mut w = World::of(&world);
    let (rows, _) = rows_of(&project, &w.read());
    let tail = row(&rows, TAIL);
    assert_eq!(tail.kind, RowKind::OnlyInProject);
    assert_eq!(tail.notes, [Note::named(NOTE_COLLIDER_MISSING, "Hips")]);
    let (plan, report, after) = w.sync(&project, &Pick::All);
    assert!(report.all_written(), "{report:#?}");
    let add = plan.changes.iter().find(|c| c.slot == TAIL).unwrap();
    assert_eq!(add.notes, [Note::named(NOTE_COLLIDER_MISSING, "Hips")]);
    let Op::AddComponent { members, .. } = &plan.ops[0].op else {
        panic!()
    };
    assert!(!members.contains_key("StaticColliders"));
    // still noted, nothing more to do
    let (rows, counts) = rows_of(&project, &after);
    assert!(counts.all_same(), "{rows:#?}");
    assert_eq!(row(&rows, TAIL).notes.len(), 1);
}

#[test]
fn a_value_the_world_drives_is_left_alone() {
    let t = tree(&base());
    let mut w = World::of(&t);
    // the user's own drive on the tail's elasticity
    let live = w.read();
    let tail_chain = live
        .tree
        .slot(TAIL)
        .unwrap()
        .components_of(CHAIN)
        .next()
        .unwrap()
        .key
        .clone();
    let elasticity = Ids::of(&live)
        .id(&Key {
            slot: TAIL.into(),
            component: Some(tail_chain),
            member: "Elasticity".into(),
        })
        .unwrap()
        .to_owned();
    w.edit_slot(TAIL, |s| {
        s["components"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
            "id": "Reso_COPY", "isReferenceOnly": false,
            "componentType": "[FrooxEngine]FrooxEngine.ValueCopy<float>",
            "members": {"Target": {"$type": "reference", "id": "Reso_COPYT", "targetId": elasticity,
                "targetType": "[FrooxEngine]FrooxEngine.IField<float>"}}}));
    });
    let mut c = base();
    c.physbones.chains[0] = with_elasticity(c.physbones.chains[0].clone(), 150.0);
    let project = tree(&c);
    let (rows, _) = rows_of(&project, &w.read());
    let tail = row(&rows, TAIL);
    assert!(
        tail.driven
            .contains(&FieldName::named("link-field-member", "Elasticity"))
    );
    assert!(
        !tail
            .fields
            .iter()
            .any(|f| f.field.name.as_deref() == Some("Elasticity")),
        "{tail:#?}"
    );
    let (plan, report, _) = w.sync(&project, &Pick::All);
    assert!(report.all_written());
    for p in &plan.ops {
        if let Op::UpdateComponent { members, .. } = &p.op {
            assert!(!members.contains_key("Elasticity"));
        }
    }
}

#[test]
fn colliders_lists_are_reshaped_in_place() {
    let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let t = |v: &[&str]| v.iter().map(|s| Some(s.to_string())).collect::<Vec<_>>();
    let r = reshape(&ids(&["e0", "e1", "e2"]), t(&["a"]));
    assert_eq!(r, [(Some("e2".into()), W::Ref(Some("a".into())))]);
    let r = reshape(&ids(&["e0"]), t(&["a", "b"]));
    assert_eq!(
        r,
        [
            (Some("e0".into()), W::Ref(Some("a".into()))),
            (None, W::Ref(Some("b".into())))
        ]
    );
    assert_eq!(
        reshape(&ids(&["e0", "e1"]), vec![]),
        [(Some("e1".into()), W::Ref(None))]
    );
}

#[test]
fn the_collider_list_is_written_when_it_differs() {
    // the world's tail names no collider, the project's the Ball, which the world has
    let mut wc = base();
    wc.physbones.chains[0].colliders.clear();
    wc.physbones.chains[1].colliders = vec!["Ball".into()];
    let world = tree(&wc);
    let project = tree(&base());
    let mut w = World::of(&world);
    let (rows, _) = rows_of(&project, &w.read());
    assert!(
        row(&rows, TAIL)
            .fields
            .iter()
            .any(|f| f.field.key == "link-field-db-colliders")
    );
    let (_, report, after) = w.sync(&project, &Pick::All);
    assert!(report.all_written(), "{report:#?}");
    let (rows, counts) = rows_of(&project, &after);
    assert!(counts.all_same(), "{rows:#?}");
}

#[test]
fn nothing_is_owned_twice_with_chains() {
    let trees = [tree(&base()), {
        let mut c = base();
        c.physbones.chains[1].resonite_per_child = true;
        tree(&c)
    }];
    let modules = crate::compare::modules();
    for t in &trees {
        let mut owners: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        for (k, _) in t.entries() {
            for m in &modules {
                if m.owns(&k, t) {
                    owners.entry(k.to_string()).or_default().push(m.id());
                }
            }
        }
        assert!(owners.values().all(|o| o.len() == 1), "{owners:#?}");
        // every chain member is the module's, and the bones' transforms
        assert!(
            owners
                .iter()
                .any(|(k, o)| k.contains("DynamicBoneChain") && o == &["dynamic_bones"])
        );
        assert_eq!(
            owners
                .get(&format!("{TAIL}/Tail.001.Position"))
                .map(Vec::as_slice),
            Some(&["dynamic_bones"][..])
        );
    }
}

/// Task 132: the module API the Bones page uses: each world chain by its root bone with its in-game values, Take
/// writing them into core's settings, the chains only in the project.
#[test]
fn the_in_game_values_of_a_chain_are_taken_into_the_settings() {
    let mut world_config = base();
    world_config.physbones.chains[0] =
        with_elasticity(world_config.physbones.chains[0].clone(), 40.0);
    world_config.physbones.chains.push(chain("Hand.R"));
    let mut w = World::of(&tree(&world_config));
    let live = w.read();
    let project_config = config(
        vec![with_elasticity(chain("Tail"), 150.0), chain("Head")],
        vec![ball()],
    );
    let project = tree(&project_config);
    let cx = Context {
        project: &project,
        world: &live,
        matching: &Default::default(),
    };
    let (chains, only) = in_game(&cx);
    let (rows, _) = rows_of(&project, &live);
    let tail = chains.iter().find(|c| c.root == "Tail").expect("the tail");
    assert_eq!(rows[tail.row].subject, "Tail");
    assert_eq!(tail.kind, RowKind::Differs);
    assert!(matches!(
        tail.value("elasticity"),
        Some(InGame::Value(t)) if same(t, &AppValue::Num(40.0))
    ));
    // the chains only in the world and only in the project, by their rows
    assert!(
        chains
            .iter()
            .any(|c| c.kind == RowKind::OnlyInWorld && c.root == "Hand.R")
    );
    assert!(
        only.iter()
            .any(|p| p.root == "Head" && rows[p.row].kind == RowKind::OnlyInProject)
    );
    // Take: the value and the bones where they differ; nothing left to take after it
    let mut d = DynamicBoneSettings {
        elasticity: 150.0,
        ..DynamicBoneSettings::default()
    };
    let bones: Vec<(String, avipack_core::config::DynamicBoneBone)> = tail
        .bones
        .iter()
        .map(|b| {
            (
                b.name.clone(),
                avipack_core::config::DynamicBoneBone {
                    radius_modifier: 0.5,
                    collide: true,
                },
            )
        })
        .collect();
    assert!(tail.differs(&d, &bones));
    assert!(tail.take(&mut d, &bones));
    assert_eq!(d.elasticity, 40.0);
    assert!(
        !d.bones.is_empty(),
        "the radius 1 of the world is stored over 0.5"
    );
    let now: Vec<_> = bones.iter().map(|(n, _)| (n.clone(), d.bones[n])).collect();
    assert!(!tail.differs(&d, &now));
    // one field alone
    let mut one = DynamicBoneSettings::default();
    assert!(tail.take_field("elasticity", &mut one));
    assert_eq!(one.elasticity, 40.0);
    assert!(!tail.take_field("elasticity", &mut one));
}

// ---------------------------------------------------------------- matching after renames (task 135)

/// `t` with every slot path changed by `f` (`None` drops the slot; a slot whose last name changed is renamed),
/// references following.
fn rekeyed(t: &KeyedTree, f: impl Fn(&str) -> Option<String>) -> KeyedTree {
    fn val(v: &mut Val, f: &dyn Fn(&str) -> Option<String>) {
        match v {
            Val::Ref(k) => {
                if let Some(p) = f(&k.slot) {
                    k.slot = p;
                }
            }
            Val::Struct(parts) => parts.iter_mut().for_each(|(_, v)| val(v, f)),
            _ => {}
        }
    }
    let mut out = t.clone();
    out.slots
        .retain(|s| s.path.is_empty() || f(&s.path).is_some());
    for s in &mut out.slots {
        if s.path.is_empty() {
            continue;
        }
        let new = f(&s.path).unwrap();
        let last = new.rsplit('/').next().unwrap().to_owned();
        if s.path.rsplit('/').next() != Some(last.as_str()) {
            s.name = last.clone();
            for (n, t) in &mut s.fields {
                if n == "Name" {
                    t.value = Val::Text(last.clone());
                }
            }
        }
        s.path = new;
        s.parent = s.parent.as_ref().map(|p| {
            if p.is_empty() {
                String::new()
            } else {
                f(p).unwrap_or_default()
            }
        });
        for (_, t) in &mut s.fields {
            val(&mut t.value, &f);
        }
        for c in &mut s.components {
            for (_, t) in &mut c.members {
                val(&mut t.value, &f);
            }
        }
    }
    out
}

/// A plain slot (no components) at `path` under `parent`, put before the slot at `before`.
fn insert_slot(t: &mut KeyedTree, path: &str, before: &str) {
    let parent = path.rsplit_once('/').map_or("", |(p, _)| p).to_owned();
    let name = path.rsplit('/').next().unwrap().to_owned();
    let at = t.slots.iter().position(|s| s.path == before).unwrap();
    t.slots.insert(
        at,
        avipack_core::resonite::expected::KeyedSlot {
            path: path.into(),
            name: name.clone(),
            parent: Some(parent),
            fields: vec![(
                "Name".into(),
                Typed {
                    ty: Some(avipack_core::resonite::expected::Ty::String),
                    value: Val::Text(name),
                },
            )],
            components: vec![],
        },
    );
}

/// Replaces a path prefix.
fn prefix(from: &'static str, to: &'static str) -> impl Fn(&str) -> Option<String> {
    move |p: &str| {
        Some(if p == from {
            to.to_owned()
        } else if let Some(rest) = p.strip_prefix(&format!("{from}/")) {
            if to.is_empty() {
                rest.to_owned()
            } else {
                format!("{to}/{rest}")
            }
        } else {
            p.to_owned()
        })
    }
}

fn scores(rows: &[Row]) -> Vec<Score> {
    rows.iter().filter_map(|r| r.score).collect()
}

#[test]
fn a_renamed_content_root_still_matches_every_chain_and_mesh() {
    let t = tree(&base());
    let mut w = World::of(&rekeyed(&t, prefix("Model", "ContentRoot")));
    let live = w.read();
    assert!(live.tree.slot("ContentRoot/Armature/Hips/Tail").is_some());
    // by path alone nothing lines up (the report)
    let (_, by_path) = rows_of(&t, &live);
    assert_eq!((by_path.same, by_path.only_in_project), (0, 2));
    // matched: every chain and mesh, at a high score, guessed
    let results = compare_all(&t, &live);
    for m in &results {
        assert!(m.counts.all_same(), "{}: {:#?}", m.id, m.rows);
        assert!(m.counts.same > 0, "{}", m.id);
        let s = scores(&m.rows);
        assert_eq!(s.len(), m.rows.len());
        assert!(
            s.iter()
                .all(|s| s.how == crate::compare::How::Guessed && s.percent >= 95),
            "{}: {s:?}",
            m.id
        );
        assert!(m.score.unwrap() >= 95, "{}: {:?}", m.id, m.score);
    }
    // a Send writes onto the renamed avatar; read again it all compares the same
    let mut changed = base();
    changed.physbones.chains[0] = with_elasticity(changed.physbones.chains[0].clone(), 150.0);
    let p = tree(&changed);
    let (plan, report, after) = w.sync(&p, &Pick::All);
    assert_eq!(kinds(&plan), vec![ChangeKind::Set]);
    assert!(!plan.changes[0].score.unwrap().flagged());
    assert!(report.all_written(), "{report:#?}");
    let db = compare_all(&p, &after).remove(1);
    assert!(db.counts.all_same(), "{:#?}", db.rows);
}

// the toggle logic's slots (task 147). The trees are laid out by hand, whatever layout the writer has.

/// Adds a slot at `path` (its parent is there already) with components of these types.
fn add_slot(t: &mut KeyedTree, path: &str, types: &[&str]) {
    use avipack_core::resonite::expected::{ComponentKey, KeyedComponent};
    let end = t.slots.last().unwrap().path.clone();
    insert_slot(t, path, &end);
    // behind everything, so also behind its parent
    let last = t.slots.len() - 1;
    t.slots.swap(last - 1, last);
    t.slots[last].components = types
        .iter()
        .map(|ty| KeyedComponent {
            key: ComponentKey {
                ty: format!("[FrooxEngine]FrooxEngine.{ty}"),
                index: 0,
            },
            members: vec![],
        })
        .collect();
}

/// `base` as older packages have it: the proxies on the root, the states on the menu items, one logic slot.
fn old_layout() -> KeyedTree {
    let mut t = tree(&base());
    for proxy in ["Head Proxy", "Hips Proxy"] {
        add_slot(&mut t, proxy, &["AvatarPoseNode"]);
        add_slot(&mut t, &format!("{proxy}/Target"), &[]);
    }
    add_slot(&mut t, "Context menu", &["ContextMenuSubmenu"]);
    for name in ["Tail", "Hat"] {
        add_slot(
            &mut t,
            &format!("Context menu/{name}"),
            &["ContextMenuItemSource", "ValueField<bool>"],
        );
    }
    add_slot(
        &mut t,
        "Toggle logic",
        &["BooleanValueDriver<bool>", "ValueCopy<bool>"],
    );
    t
}

/// `base` with a slot per toggle. The toggles are named like the tail and its bones, a mesh and a bone of the
/// hand's chain; the folder `Neck` like a bone, with a toggle named like that bone's child.
fn new_layout() -> KeyedTree {
    let old = old_layout();
    let is_proxy = |p: &str| p.split('/').next().unwrap().ends_with(" Proxy");
    let mut t = rekeyed(&old, |p| match p {
        "Toggle logic" => None,
        p if is_proxy(p) => Some(format!("Proxies/{p}")),
        p => Some(p.to_owned()),
    });
    insert_slot(&mut t, "Proxies", "Proxies/Head Proxy");
    for s in &mut t.slots {
        if s.path.starts_with("Context menu/") {
            s.components.pop();
        }
    }
    add_slot(&mut t, "Toggles", &[]);
    add_slot(&mut t, "Toggles/Neck", &[]);
    let below_tail = format!("{TAIL}/");
    let mut toggles: Vec<String> = old
        .slots
        .iter()
        .filter(|s| s.path.starts_with(&below_tail))
        .map(|s| s.name.clone())
        .collect();
    assert!(!toggles.is_empty(), "the tail has bones below it");
    toggles.extend(["Tail", "Hat", "Hand.L", "Neck/Head"].map(str::to_owned));
    for name in toggles {
        add_slot(
            &mut t,
            &format!("Toggles/{name}"),
            &[
                "ValueField<bool>",
                "BooleanValueDriver<bool>",
                "ValueCopy<bool>",
            ],
        );
    }
    t
}

/// Every mesh and chain is the same on both sides; every slot of the model is matched to the slot at its path with
/// `Model` renamed to `model`.
fn assert_model_matches(project: &KeyedTree, world: &KeyedTree, model: &'static str) {
    let mut w = World::of(world);
    let live = w.read();
    let aligned = align(project, &live, &[], &modules());
    let place = prefix("Model", model);
    for s in &project.slots {
        if s.path == "Model" || s.path.starts_with("Model/") {
            assert!(aligned.matching.score(&s.path).is_some(), "{}", s.path);
            assert_eq!(aligned.matching.read_path(&s.path), place(&s.path).unwrap());
        }
    }
    for m in compare_all(project, &live) {
        assert!(m.counts.all_same(), "{}: {:#?}", m.id, m.rows);
        assert!(m.counts.same > 0, "{}", m.id);
    }
}

#[test]
fn an_avatar_in_the_old_layout_gives_no_new_differences() {
    assert_model_matches(&new_layout(), &old_layout(), "Model");
}

/// The writer's own tree with toggles named like a mesh, a bone and a chain's bone, against the same avatar in the
/// old layout: all the logic on one slot.
#[test]
fn the_writers_toggles_match_an_avatar_in_the_old_layout() {
    use avipack_core::config::{Toggle, ToggleAction, key_toggles};
    let toggle = |label: &str, menu: &str, group: &str, mesh: &str| Toggle {
        label: label.into(),
        menu: menu.into(),
        exclusive_groups: avipack_core::config::split_groups(group),
        actions: vec![ToggleAction::Mesh {
            mesh: mesh.into(),
            on: true,
        }],
        ..key_toggles::new_toggle("Body", "Blink", None, &[])
    };
    let mut c = base();
    c.toggles = vec![
        toggle("Tail", "", "Hips", "Hat"),
        toggle("Hat", "Neck", "Hips", "Glasses"),
    ];
    let project = tree(&c);
    for path in ["Toggles/Tail", "Toggles/Neck/Hat", "Toggles/Hips"] {
        assert!(project.slot(path).is_some(), "{path}");
    }
    let mut old = rekeyed(&project, |p| match p {
        "Toggles" => Some("Toggle logic".to_owned()),
        p if p.starts_with("Toggles/") => None,
        p => Some(p.to_owned()),
    });
    let logic = project
        .slots
        .iter()
        .filter(|s| s.path.starts_with("Toggles/"));
    let logic: Vec<_> = logic.flat_map(|s| s.components.clone()).collect();
    let slot = old.slots.iter_mut().find(|s| s.path == "Toggle logic");
    let slot = slot.unwrap();
    // one of each type: enough for the matching, and the keys stay unique
    for k in logic {
        if !slot.components.iter().any(|x| x.key.ty == k.key.ty) {
            slot.components.push(k);
        }
    }
    assert_model_matches(&project, &old, "Model");
    let renamed = rekeyed(&old, prefix("Model", "ContentRoot"));
    assert_model_matches(&project, &renamed, "ContentRoot");
}

#[test]
fn toggle_logic_does_not_take_the_place_of_the_bone_or_mesh_it_is_named_like() {
    let project = new_layout();
    for world in [old_layout(), new_layout()] {
        let world = rekeyed(&world, prefix("Model", "ContentRoot"));
        assert_model_matches(&project, &world, "ContentRoot");
    }
}

/// The logic's own slots still follow a rename: `Toggles` renamed, its folder and its toggles are found.
#[test]
fn toggle_logic_matches_toggle_logic() {
    let project = new_layout();
    let mut w = World::of(&rekeyed(&project, prefix("Toggles", "My toggles")));
    let aligned = align(&project, &w.read(), &[], &modules());
    for (p, world) in [
        ("Toggles", "My toggles"),
        ("Toggles/Neck", "My toggles/Neck"),
        ("Toggles/Neck/Head", "My toggles/Neck/Head"),
        ("Toggles/Tail", "My toggles/Tail"),
    ] {
        assert!(aligned.matching.score(p).is_some(), "{p}");
        assert_eq!(aligned.matching.read_path(p), world);
    }
}

#[test]
fn an_inserted_and_a_removed_slot_still_match() {
    let t = tree(&base());
    // an extra slot between the armature and the hips
    let mut inserted = rekeyed(
        &t,
        prefix("Model/Armature/Hips", "Model/Armature/Extra/Hips"),
    );
    insert_slot(
        &mut inserted,
        "Model/Armature/Extra",
        "Model/Armature/Extra/Hips",
    );
    // the content root gone: its children straight under the avatar
    let removed = rekeyed(&t, |p| match p {
        "Model" => None,
        p => prefix("Model", "")(p),
    });
    assert!(removed.slot("Armature/Hips/Tail").is_some());
    for world in [inserted, removed] {
        let mut w = World::of(&world);
        let live = w.read();
        for m in compare_all(&t, &live) {
            assert!(m.counts.all_same(), "{}: {:#?}", m.id, m.rows);
            assert!(m.score.unwrap() >= 90, "{}: {:?}", m.id, m.score);
        }
    }
}

#[test]
fn of_two_candidates_the_better_one_wins_and_the_score_shows() {
    let t = tree(&base());
    // renamed root, plus a second "Tail" (no chain, elsewhere)
    let mut world = rekeyed(&t, prefix("Model", "ContentRoot"));
    let after_root = world
        .slots
        .iter()
        .position(|s| s.path == "ContentRoot")
        .unwrap();
    let next = world.slots[after_root + 1].path.clone();
    insert_slot(&mut world, "ContentRoot/Tail", &next);
    let mut w = World::of(&world);
    let live = w.read();
    let aligned = align(&t, &live, &[], &modules());
    // the tail under the hips is the tail; the other one stays the world's own
    assert_eq!(
        aligned.matching.read_path(TAIL),
        "ContentRoot/Armature/Hips/Tail"
    );
    let decoy = aligned.matching.candidate(TAIL, "ContentRoot/Tail");
    let s = aligned.matching.score(TAIL).unwrap();
    assert!(s.percent > decoy && s.percent < 100, "{s:?} vs {decoy}");
    let (rows, counts) = {
        let r = compare(&Context::of(&t, &aligned), &[&DynamicBones]).remove(0);
        (r.rows, r.counts)
    };
    assert!(counts.all_same(), "{rows:#?}");
    assert_eq!(row(&rows, TAIL).score, Some(s));
}

#[test]
fn a_guess_below_the_threshold_is_flagged_in_the_plan() {
    let t = tree(&base());
    // the tail's slot renamed: found by its chain, its place and its children, not its name
    let world = rekeyed(&t, prefix(TAIL, "Model/Armature/Hips/Tail_old"));
    let mut w = World::of(&world);
    let mut changed = base();
    changed.physbones.chains[0] = with_elasticity(changed.physbones.chains[0].clone(), 150.0);
    let p = tree(&changed);
    let (plan, report, _) = w.sync(&p, &Pick::All);
    assert_eq!(kinds(&plan), vec![ChangeKind::Set], "{plan:#?}");
    let s = plan.changes[0].score.unwrap();
    assert!(s.flagged() && s.percent >= 60, "{s:?}");
    // sent all the same
    assert!(report.all_written(), "{report:#?}");
}

#[test]
fn a_manual_link_overrides_the_match() {
    let t = tree(&base());
    let mut w = World::of(&t);
    let live = w.read();
    let aligned = align(&t, &live, &[], &modules());
    let cx = Context::of(&t, &aligned);
    let rows = DynamicBones.compare(&cx);
    let tail = rows.iter().position(|r| r.slot == TAIL).unwrap();
    let hand = rows.iter().position(|r| r.slot == HAND_L).unwrap();
    // by hand: the project's tail is the world's left hand
    let links = links_for(&DynamicBones, &cx, tail, hand);
    assert_eq!(links[0].project, TAIL);
    assert_eq!(links[0].world, HAND_L);
    let linked = align(&t, &live, &links, &modules());
    let rows = compare(&Context::of(&t, &linked), &[&DynamicBones])
        .remove(0)
        .rows;
    let r = row(&rows, TAIL);
    assert_eq!(r.kind, RowKind::Differs, "{rows:#?}");
    assert_eq!(r.score, Some(Score::BY_HAND));
    // the dropdown: the world's chains, the linked one first at 100 %
    let c = crate::compare::candidates(
        &DynamicBones,
        &rows,
        &Context::of(&t, &linked),
        rows.iter().position(|r| r.slot == TAIL).unwrap(),
    );
    assert_eq!(c[0].1, 100);
}

/// Task 136: showing a chain re-reads only its `DynamicBoneChain` and the bone slots it lists, in one batch; what
/// changed in the world there shows, what changed elsewhere waits for a full read; the driven bones stay marked. A
/// gone id asks for a full read, a failed one keeps the read as it was.
#[test]
fn a_targeted_reread_reads_only_the_chains_ids_and_patches_the_read() {
    use crate::live::{PatchError, PatchReader, Target};
    let project = tree(&config(
        vec![with_elasticity(chain("Tail"), 150.0), chain("Hand.L")],
        vec![],
    ));
    let mut w = World::of(&tree(&config(vec![chain("Tail"), chain("Hand.L")], vec![])));
    let live = w.read();
    let aligned = align(&project, &live, &[], &modules());
    let cx = Context::of(&project, &aligned);
    let (chains, _) = in_game(&cx);
    let tail = chains.iter().find(|c| c.root == "Tail").unwrap();
    let targets = DynamicBones.ids_for(&cx, tail.row);
    let bones = tail.bones.len();
    assert!(bones > 1);
    assert_eq!(targets.len(), 1 + bones, "{targets:?}");
    assert!(matches!(targets[0], Target::Component(_)));
    assert!(targets[1..].iter().all(|t| matches!(t, Target::Slot(_))));
    let elasticity = |l: &LiveAvatar, root: &str| {
        let aligned = align(&project, l, &[], &modules());
        let (chains, _) = in_game(&Context::of(&project, &aligned));
        match chains
            .iter()
            .find(|c| c.root == root)
            .unwrap()
            .value("elasticity")
        {
            Some(InGame::Value(t)) => t.value.clone(),
            v => panic!("{v:?}"),
        }
    };
    let set = |w: &World, path: &str, e: f64| {
        w.edit_slot(path, |s| {
            for c in s["components"].as_array_mut().unwrap() {
                if c["componentType"].as_str().unwrap().ends_with(CHAIN) {
                    c["members"]["Elasticity"]["value"] = e.into();
                }
            }
        })
    };
    // changed in Resonite: the tail's elasticity and the left hand's
    set(&w, TAIL, 55.0);
    set(&w, HAND_L, 77.0);
    let before = w.fake.request_log().len();
    let mut reader = PatchReader::new(targets.clone());
    assert_eq!(run(&mut reader, &mut w.c), 1);
    let log = w.fake.request_log();
    assert_eq!(log.len(), before + 1);
    let Request::DataModelOperationBatch { operations } = &log[before] else {
        panic!("{:?}", log[before]);
    };
    assert_eq!(operations.len(), targets.len());
    assert_eq!(operations[0]["$type"], "getComponent");
    assert!(operations[1..].iter().all(|o| o["$type"] == "getSlot"));
    let patches = reader.into_result().unwrap().unwrap();
    let patched = live.patched(&patches).unwrap();
    assert_eq!(elasticity(&patched, "Tail"), Val::Float(55.0));
    // the left hand was not shown: its value is the last read's
    assert_eq!(elasticity(&patched, "Hand.L"), elasticity(&live, "Hand.L"));
    assert_eq!(patched.driven, live.driven);
    assert_eq!(patched.ids.len(), live.ids.len());
    // a full read agrees for the tail
    assert_eq!(elasticity(&w.read(), "Tail"), Val::Float(55.0));

    // a gone id: a full read
    let Target::Component(chain_id) = &targets[0] else {
        unreachable!()
    };
    w.fake.set_gone(chain_id);
    let mut reader = PatchReader::new(targets.clone());
    run(&mut reader, &mut w.c);
    assert_eq!(reader.into_result().unwrap(), Err(PatchError::Gone));
    // a failed read: nothing to patch with
    let (fake, mut c) = (w.fake.clone(), w.c);
    fake.set_failing(Some("Something broke."));
    let mut reader = PatchReader::new(targets);
    run(&mut reader, &mut c);
    assert!(
        matches!(reader.into_result().unwrap(), Err(PatchError::Failed(e)) if e.contains("Something broke")),
    );
}
