use super::*;
use crate::avatars::tests::{connected, find};
use crate::compare::{Counts, compare, compare_all, modules};
use crate::drives::Definitions;
use crate::fake::{avatar_slot, world_with};
use crate::live::{AvatarReader, Collected, Hints, ReadStats, Structure};
use crate::step::run;
use avipack_core::config::{AvatarConfig, Variant};
use avipack_core::derived::DerivedData;
use avipack_core::resonite::expected::{self, ComponentKey, Ty};
use avipack_core::resonite::{Sources, glb};
use avipack_core::textures::repack::Repack;
use std::collections::{BTreeMap, BTreeSet, HashMap};

const MESHES: &[&str] = &["Model/Body", "Model/Glasses", "Model/Hat"];

fn model() -> glb::Model {
    glb::Model::read(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../core/tests/fixtures/resonite/avatar/humanoid.glb"
    )))
    .unwrap()
}

/// The humanoid with a "No hat" variant built for Resonite.
fn config() -> AvatarConfig {
    AvatarConfig {
        name: "Avipack Humanoid".into(),
        variants: vec![Variant {
            name: "No hat".into(),
            removed: ["Hat".to_owned()].into(),
            toggle_defaults: Default::default(),
            unity: true,
            resonite: true,
            quest: false,
        }],
        ..AvatarConfig::default()
    }
}

/// The project's side: the writer's tree for `variant`.
fn tree(variant: Option<&str>) -> KeyedTree {
    let derived = DerivedData::default();
    let repack = Repack::default();
    expected::expected(
        &model(),
        &config(),
        variant,
        Sources {
            derived: &derived,
            repack: &repack,
        },
    )
    .unwrap()
}

/// A world side holding `tree` as read, nothing driven, nothing outside.
fn live(tree: KeyedTree) -> LiveAvatar {
    LiveAvatar {
        root_id: "Reso_1".into(),
        tree,
        outside: Vec::new(),
        driven: BTreeSet::new(),
        ids: HashMap::new(),
        hints: Hints::default(),
        stats: ReadStats::default(),
        drive_paths: HashMap::new(),
    }
}

fn run_on(project: &KeyedTree, world: &LiveAvatar) -> (Vec<Row>, Counts) {
    let r = compare(
        &Context {
            project,
            world,
            matching: &Default::default(),
        },
        &[&Meshes],
    )
    .remove(0);
    assert_eq!(r.id, "meshes");
    (r.rows, r.counts)
}

fn run_trees(project: &KeyedTree, world: &KeyedTree) -> (Vec<Row>, Counts) {
    run_on(project, &live(world.clone()))
}

/// Removes the slot at `path` and everything below it.
fn remove_slot(t: &mut KeyedTree, path: &str) {
    let below = format!("{path}/");
    t.slots
        .retain(|s| s.path != path && !s.path.starts_with(&below));
}

/// Gives the first component of type `from` on `slot` the type `to`, and every reference to it.
fn retype(t: &mut KeyedTree, slot: &str, from: &str, to: &str) {
    let old = ComponentKey {
        ty: format!("[FrooxEngine]FrooxEngine.{from}"),
        index: 0,
    };
    let new = ComponentKey {
        ty: format!("[FrooxEngine]FrooxEngine.{to}"),
        index: 0,
    };
    for s in &mut t.slots {
        if s.path == slot {
            for c in &mut s.components {
                if c.key == old {
                    c.key = new.clone();
                }
            }
        }
        for c in &mut s.components {
            for (_, m) in &mut c.members {
                if let Val::Ref(k) = &mut m.value
                    && k.slot == slot
                    && k.component.as_ref() == Some(&old)
                {
                    k.component = Some(new.clone());
                }
            }
        }
    }
}

fn set_active(t: &mut KeyedTree, path: &str, on: bool) {
    let s = t.slots.iter_mut().find(|s| s.path == path).unwrap();
    for (n, f) in &mut s.fields {
        if n == "Active" {
            f.value = Val::Bool(on);
        }
    }
}

#[test]
fn the_writers_own_tree_compares_all_same() {
    let t = tree(None);
    let (rows, counts) = run_trees(&t, &t);
    let slots: Vec<&str> = rows.iter().map(|r| r.slot.as_str()).collect();
    assert_eq!(slots, MESHES, "{rows:#?}");
    assert!(counts.all_same(), "{rows:#?}");
    assert_eq!(counts.same, 3);
}

#[test]
fn a_removed_mesh_is_only_in_the_project() {
    let t = tree(None);
    let mut world = t.clone();
    remove_slot(&mut world, "Model/Hat");
    let (rows, counts) = run_trees(&t, &world);
    assert_eq!(counts.only_in_project, 1);
    assert_eq!(counts.same, 2);
    let r = rows
        .iter()
        .find(|r| r.kind == RowKind::OnlyInProject)
        .unwrap();
    assert_eq!((r.slot.as_str(), r.subject.as_str()), ("Model/Hat", "Hat"));
}

#[test]
fn a_changed_shader_differs() {
    let t = tree(None);
    let mut world = t.clone();
    let mat = "Assets/Materials/Glasses";
    let shader = world.slot(mat).unwrap().components[0]
        .key
        .short_type()
        .to_owned();
    retype(&mut world, mat, &shader, "PBS_Metallic");
    let (rows, counts) = run_trees(&t, &world);
    assert_eq!(counts.differs, 1, "{rows:#?}");
    let r = rows.iter().find(|r| r.kind == RowKind::Differs).unwrap();
    assert_eq!(r.slot, "Model/Glasses");
    assert_eq!(r.fields.len(), 1, "{r:#?}");
    assert_eq!(r.fields[0].field, FieldName::nth("link-field-shader", 0));
    assert_eq!(r.fields[0].project, Shown::Text(shader));
    assert_eq!(r.fields[0].world, Shown::Text("PBS_Metallic".into()));
}

#[test]
fn an_inactive_mesh_differs() {
    let t = tree(None);
    let mut world = t.clone();
    set_active(&mut world, "Model/Body", false);
    let (rows, _) = run_trees(&t, &world);
    let r = rows.iter().find(|r| r.kind == RowKind::Differs).unwrap();
    assert_eq!(r.fields[0].field, FieldName::new("link-field-active"));
    assert_eq!(
        (&r.fields[0].project, &r.fields[0].world),
        (&Shown::Yes, &Shown::No)
    );
}

#[test]
fn a_driven_active_is_no_difference() {
    let t = tree(None);
    let mut world = t.clone();
    set_active(&mut world, "Model/Hat", false);
    let mut world = live(world);
    world.driven.insert(Key {
        slot: "Model/Hat".into(),
        component: None,
        member: "Active".into(),
    });
    let (rows, counts) = run_on(&t, &world);
    assert!(counts.all_same(), "{rows:#?}");
    let hat = rows.iter().find(|r| r.slot == "Model/Hat").unwrap();
    assert_eq!(hat.kind, RowKind::Same);
    assert_eq!(hat.driven, [FieldName::new("link-field-active")]);
}

#[test]
fn an_extra_mesh_slot_is_only_in_the_world() {
    let t = tree(None);
    let mut world = t.clone();
    let mut extra = world.slot("Model/Hat").unwrap().clone();
    extra.path = "Model/Extra".into();
    extra.name = "Extra".into();
    world.slots.push(extra);
    let (rows, counts) = run_trees(&t, &world);
    assert_eq!(counts.only_in_world, 1, "{rows:#?}");
    assert_eq!(counts.same, 3);
}

#[test]
fn an_unreadable_material_is_not_comparable() {
    let t = tree(None);
    let mut world = t.clone();
    remove_slot(&mut world, "Assets/Materials/Hat");
    let (rows, counts) = run_trees(&t, &world);
    assert_eq!(counts.not_comparable, 1, "{rows:#?}");
    let r = rows.iter().find(|r| r.slot == "Model/Hat").unwrap();
    assert_eq!(r.note, Some(NOTE_MATERIAL_UNREADABLE));
}

#[test]
fn a_variant_compares_against_its_own_tree() {
    let base = tree(None);
    let no_hat = tree(Some("No hat"));
    assert!(no_hat.slot("Model/Hat").is_none());
    let (_, counts) = run_trees(&no_hat, &no_hat);
    assert!(counts.all_same());
    assert_eq!(counts.same, 2);
    // the base project against a world that has the variant: the hat is missing there
    let (_, counts) = run_trees(&base, &no_hat);
    assert_eq!(counts.only_in_project, 1);
    // and the variant's project against a world with the base: the hat is extra there
    let (_, counts) = run_trees(&no_hat, &base);
    assert_eq!(counts.only_in_world, 1);
}

#[test]
fn an_outside_material_compares_by_its_slot_name() {
    let t = tree(None);
    let mut world = t.clone();
    // the glasses' material sits outside the avatar, on a slot of the same name
    let mat = world.slot("Assets/Materials/Glasses").unwrap().clone();
    let component = mat.components[0].clone();
    let outside_slot = format!("{OUTSIDE}Root/Assets/Humanoid - Assets/Glasses");
    for s in &mut world.slots {
        for c in &mut s.components {
            for (_, m) in &mut c.members {
                if let Val::Ref(k) = &mut m.value
                    && k.slot == mat.path
                {
                    k.slot = outside_slot.clone();
                }
            }
        }
    }
    remove_slot(&mut world, &mat.path);
    let mut world = live(world);
    world.outside.push(OutsideAsset {
        slot: outside_slot,
        component,
    });
    let (rows, counts) = run_on(&t, &world);
    assert!(counts.all_same(), "{rows:#?}");
    assert_eq!(last_name("a/b\\/c[2]"), "b/c");
}

/// Loads `tree` into the fake as the only avatar of the world and reads it back.
fn through_the_fake(
    tree: &KeyedTree,
) -> (
    crate::fake::FakeResonite,
    crate::connection::Connection,
    String,
    LiveAvatar,
) {
    let (fake, mut c) = connected();
    let slot = avatar_slot(tree);
    let id = slot["id"].as_str().unwrap().to_owned();
    fake.set_world(world_with(slot));
    let live = read_id(&mut c, &id);
    (fake, c, id, live)
}

fn read_id(c: &mut crate::connection::Connection, id: &str) -> LiveAvatar {
    let mut reader = AvatarReader::new(id, Structure::default(), Definitions::new());
    run(&mut reader, c);
    Collected::build(reader.into_parts().0.unwrap().unwrap())
}

/// The fake holding the writer's own tree: read back, every value is the project's, and the meshes compare all
/// same; a change made in Resonite shows after the next read.
#[test]
fn the_writers_tree_read_through_the_fake_compares_all_same() {
    let project = tree(None);
    let (fake, mut c, id, world) = through_the_fake(&project);
    // the whole read is the writer's tree again, value for value
    let read: BTreeMap<String, &Typed> = world
        .tree
        .entries()
        .into_iter()
        .map(|(k, t)| (k.to_string(), t))
        .collect();
    for (k, t) in project.entries() {
        if !t.ty.as_ref().is_none_or(|ty| ty.comparable()) {
            continue;
        }
        let w = read
            .get(&k.to_string())
            .unwrap_or_else(|| panic!("{k} not read"));
        assert!(crate::compare::same_value(t, w), "{k}: {t:?} / {w:?}");
    }
    let results = compare_all(&project, &world);
    let meshes = &results[0];
    assert!(meshes.counts.all_same(), "{:#?}", meshes.rows);
    assert_eq!(meshes.counts.same, 3);

    // changes made in Resonite: the hat switched off, the glasses' material another shader
    fake.edit_world(|w| {
        fn find<'a>(s: &'a mut serde_json::Value, name: &str) -> Option<&'a mut serde_json::Value> {
            if s["name"]["value"] == name {
                return Some(s);
            }
            s["children"]
                .as_array_mut()?
                .iter_mut()
                .find_map(|c| find(c, name))
        }
        let model = find(w, "Model").unwrap();
        find(model, "Hat").unwrap()["isActive"]["value"] = false.into();
        let materials = find(w, "Materials").unwrap();
        let glasses = find(materials, "Glasses").unwrap();
        glasses["components"][0]["componentType"] = "[FrooxEngine]FrooxEngine.PBS_Metallic".into();
    });
    let world = read_id(&mut c, &id);
    let rows = compare_all(&project, &world).remove(0).rows;
    let hat = rows.iter().find(|r| r.slot == "Model/Hat").unwrap();
    assert_eq!(hat.kind, RowKind::Differs, "{hat:#?}");
    assert_eq!(hat.fields[0].field, FieldName::new("link-field-active"));
    let glasses = rows.iter().find(|r| r.slot == "Model/Glasses").unwrap();
    assert_eq!(
        glasses.fields[0].field,
        FieldName::nth("link-field-shader", 0),
        "{glasses:#?}"
    );
    assert_eq!(glasses.fields[0].world, Shown::Text("PBS_Metallic".into()));
}

/// A world built from a variant compares all same with that variant's tree, not with the base's.
#[test]
fn a_variant_read_through_the_fake_compares_against_its_own_tree() {
    let no_hat = tree(Some("No hat"));
    let (_fake, _c, _id, world) = through_the_fake(&no_hat);
    let counts = compare_all(&no_hat, &world)[0].counts;
    assert!(counts.all_same());
    assert_eq!(counts.same, 2);
    let counts = compare_all(&tree(None), &world)[0].counts;
    assert_eq!(counts.only_in_project, 1);
}

/// Every field has at most one owner, over the writer's trees and a read of the fixture world's avatars
/// (doc/resonite_link.md, rules: "each module secluded").
#[test]
fn nothing_is_owned_twice() {
    let (_fake, mut c) = connected();
    let (list, _, root) = find(&mut c);
    let structure = Structure::of(&root.unwrap());
    let mut trees = vec![tree(None), tree(Some("No hat"))];
    for a in &list.avatars {
        let mut reader = AvatarReader::new(&a.slot_id, structure.clone(), Definitions::new());
        run(&mut reader, &mut c);
        trees.push(reader.into_parts().0.unwrap().unwrap().build().tree);
    }
    let modules = modules();
    for t in &trees {
        let mut owners: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        for (k, _) in t.entries() {
            for m in &modules {
                if m.owns(&k, t) {
                    owners.entry(k.to_string()).or_default().push(m.id());
                }
            }
        }
        let twice: Vec<_> = owners.iter().filter(|(_, o)| o.len() > 1).collect();
        assert!(twice.is_empty(), "{twice:#?}");
    }
}

#[test]
fn meshes_own_active_materials_and_shaders_only() {
    let t = tree(None);
    let owned: Vec<String> = t
        .entries()
        .into_iter()
        .filter(|(k, _)| Meshes.owns(k, &t))
        .map(|(k, _)| k.to_string())
        .collect();
    assert!(
        owned.contains(&"Model/Body.Active".to_owned()),
        "{owned:#?}"
    );
    assert!(
        owned
            .iter()
            .any(|k| k.ends_with("SkinnedMeshRenderer[0].Materials[0]"))
    );
    assert!(!owned.iter().any(|k| k.contains("BlendShapeWeights")));
    assert!(!owned.iter().any(|k| k.contains("Bones")));
    assert!(!owned.iter().any(|k| k.contains(".Mesh")));
    // a material component itself (its type) is owned; its values are not
    let mat = t.slot("Assets/Materials/Body").unwrap();
    let comp = Key {
        slot: mat.path.clone(),
        component: Some(mat.components[0].key.clone()),
        member: String::new(),
    };
    assert!(Meshes.owns(&comp, &t));
    let value = Key {
        member: "Enabled".into(),
        ..comp
    };
    assert!(!Meshes.owns(&value, &t));
    assert_eq!(
        mat.components[0].member("Enabled").unwrap().ty,
        Some(Ty::Bool)
    );
}

/// Task 132: the module API the Meshes & variants page uses, per mesh by name.
#[test]
fn the_in_game_state_of_each_mesh_by_name() {
    let t = tree(None);
    let mut world = t.clone();
    set_active(&mut world, "Model/Body", false);
    remove_slot(&mut world, "Model/Hat");
    let mat = "Assets/Materials/Glasses";
    let shader = world.slot(mat).unwrap().components[0]
        .key
        .short_type()
        .to_owned();
    retype(&mut world, mat, &shader, "PBS_Metallic");
    let mut extra = world.slot("Model/Glasses").unwrap().clone();
    extra.path = "Model/Extra".into();
    extra.name = "Extra".into();
    world.slots.push(extra);
    let mut world = live(world);
    world.driven.insert(Key {
        slot: "Model/Glasses".into(),
        component: None,
        member: "Active".into(),
    });
    let meshes = in_game(&Context {
        project: &t,
        world: &world,
        matching: &Default::default(),
    });
    let by = |n: &str| meshes.iter().find(|m| m.name == n).unwrap();
    assert_eq!(by("Body").visible, Some(false));
    assert!(!by("Body").visible_driven);
    assert!(by("Body").details.is_empty());
    assert!(!by("Hat").in_world && by("Hat").visible.is_none());
    assert!(by("Glasses").visible_driven);
    assert_eq!(by("Glasses").details.len(), 1);
    assert!(by("Extra").in_world && !by("Extra").in_project);
}

/// Task 136: a mesh's targeted re-read reads its slot, its renderer and its materials; the hat switched off in
/// Resonite shows off after it; a renamed slot asks for a full read.
#[test]
fn a_meshs_targeted_reread_reads_its_slot_renderer_and_materials() {
    use crate::live::{PatchError, PatchReader, Target};
    let project = tree(None);
    let (fake, mut c, _, world) = through_the_fake(&project);
    let aligned = crate::compare::align(&project, &world, &[], &modules());
    let cx = Context::of(&project, &aligned);
    let rows = Meshes.compare(&cx);
    let hat = rows.iter().position(|r| r.slot == "Model/Hat").unwrap();
    let targets = Meshes.ids_for(&cx, hat);
    assert!(matches!(targets[0], Target::Slot(_)));
    assert!(matches!(targets[1], Target::Component(_)));
    let materials = slot_count(renderer(world.tree.slot("Model/Hat").unwrap()).unwrap());
    assert_eq!(targets.len(), 2 + materials, "{targets:?}");
    let off = |w: &mut serde_json::Value, field: &str, v: serde_json::Value| {
        fn find<'a>(s: &'a mut serde_json::Value, name: &str) -> Option<&'a mut serde_json::Value> {
            if s["name"]["value"] == name {
                return Some(s);
            }
            s["children"]
                .as_array_mut()?
                .iter_mut()
                .find_map(|c| find(c, name))
        }
        let model = find(w, "Model").unwrap();
        find(model, "Hat").unwrap()[field]["value"] = v;
    };
    fake.edit_world(|w| off(w, "isActive", false.into()));
    let mut reader = PatchReader::new(targets.clone());
    run(&mut reader, &mut c);
    let patched = world
        .patched(&reader.into_result().unwrap().unwrap())
        .unwrap();
    let aligned = crate::compare::align(&project, &patched, &[], &modules());
    let meshes = in_game(&Context::of(&project, &aligned));
    let hat_now = meshes.iter().find(|m| m.name == "Hat").unwrap();
    assert_eq!(hat_now.visible, Some(false));
    // renamed in Resonite: the paths no longer fit, a full read
    fake.edit_world(|w| off(w, "name", "Cap".into()));
    let mut reader = PatchReader::new(targets);
    run(&mut reader, &mut c);
    assert_eq!(
        world.patched(&reader.into_result().unwrap().unwrap()),
        Err(PatchError::Changed)
    );
}
