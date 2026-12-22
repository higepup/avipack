//! The avatar setup (task 038, doc/resonite_avatar.md) against the reference Resonite made: the test humanoid's
//! GLB (`fixtures/resonite/avatar/humanoid.glb`) imported by Resonite and set up by its Avatar Creator
//! (`humanoid-creator.resonitepackage`; `humanoid-import.resonitepackage` is the same model after the import
//! only). The package written from the same GLB must have the creator's components with every member, wired the
//! same way, with the values the rules derive (colliders, hand poser, proxies, metrics).

use crate::resonite;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use avipack_core::config::{
    AvatarConfig, CustomSpace, CustomValue, CustomVariable, Eyelid, FaceExpression, FirstPerson,
    ShapeKeyConfig, ShapeKeyPurpose, SlotRef, Toggle, ToggleAction, Variant, Viseme,
};
use avipack_core::derived::{Armature, Bone, DerivedData, Mesh, ModelData, ModelKind};
use avipack_core::resonite::avatar::math::{Pose, Q, rotate};
use avipack_core::resonite::package::RecordInfo;
use avipack_core::resonite::{self as writer, glb};
use avipack_core::textures::repack::Repack;
use resonite::{Bson, decode_data_tree, read_package};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/resonite/avatar")
        .join(name)
}

/// A decoded package tree with every slot by path and every ID by what holds it.
pub(crate) struct Item {
    pub(crate) types: Vec<String>,
    /// `TypeVersions`: full type name -> version.
    versions: BTreeMap<String, i32>,
    /// Slot path -> slot.
    pub(crate) slots: Vec<(String, Bson)>,
    /// Any ID -> the path of the slot or component (`<slot path>#<type>`) that holds it.
    pub(crate) ids: BTreeMap<String, String>,
}

fn short(t: &str) -> String {
    t.rsplit('.').next().unwrap_or(t).to_owned()
}

impl Item {
    fn of(path: &Path) -> Item {
        let pkg = read_package(path);
        let (_, _, doc) = decode_data_tree(&pkg.assets[&pkg.main_hash]);
        let types: Vec<String> = doc
            .at("Types")
            .arr()
            .iter()
            .map(|t| t.str().to_owned())
            .collect();
        let versions = match doc.at("TypeVersions") {
            Bson::Object(entries) => entries.iter().map(|(k, v)| (k.clone(), int(v))).collect(),
            _ => BTreeMap::new(),
        };
        let mut item = Item {
            types,
            versions,
            slots: Vec::new(),
            ids: BTreeMap::new(),
        };
        item.walk(doc.at("Object"), "");
        item
    }

    fn walk(&mut self, slot: &Bson, parent: &str) {
        let path = format!("{parent}/{}", slot.at("Name").data().str());
        self.ids
            .insert(slot.at("ID").str().to_owned(), path.clone());
        for k in ["Name", "Position", "Rotation", "Scale", "Active"] {
            self.ids
                .insert(slot.at(k).at("ID").str().to_owned(), format!("{path}.{k}"));
        }
        for c in slot.at("Components").data().arr() {
            let t = short(&self.types[int(c.at("Type")) as usize]);
            let cp = format!("{path}#{t}");
            let mut ids = Vec::new();
            collect_ids(c.at("Data"), "", &mut ids);
            for (id, member) in ids {
                let p = if member.is_empty() {
                    cp.clone()
                } else {
                    format!("{cp}.{member}")
                };
                self.ids.entry(id).or_insert(p);
            }
        }
        self.slots.push((path.clone(), slot.clone()));
        for c in slot.at("Children").arr() {
            self.walk(c, &path);
        }
    }

    /// The slot whose path ends with `suffix` (the first one).
    pub(crate) fn slot(&self, suffix: &str) -> &Bson {
        &self
            .slots
            .iter()
            .find(|(p, _)| p.ends_with(&format!("/{suffix}")))
            .unwrap_or_else(|| panic!("no slot {suffix}"))
            .1
    }

    pub(crate) fn components<'a>(&'a self, slot: &'a Bson) -> Vec<(String, &'a Bson)> {
        slot.at("Components")
            .data()
            .arr()
            .iter()
            .map(|c| (short(&self.types[int(c.at("Type")) as usize]), c.at("Data")))
            .collect()
    }

    pub(crate) fn component<'a>(&'a self, slot: &'a Bson, ty: &str) -> &'a Bson {
        self.components(slot)
            .into_iter()
            .find(|(t, _)| t == ty)
            .unwrap_or_else(|| panic!("no {ty}"))
            .1
    }

    /// What a raw reference (a delegate's `Target`) points at.
    fn target_raw(&self, v: &Bson) -> String {
        match v {
            Bson::Null => "null".into(),
            v => {
                let p = &self.ids[v.str()];
                p.rsplit('/').next().unwrap_or(p).to_owned()
            }
        }
    }

    /// What a reference member points at: the last slot name (and `#Type.member`).
    pub(crate) fn target(&self, member: &Bson) -> String {
        match member.data() {
            Bson::Null => "null".into(),
            v => {
                let p = &self.ids[v.str()];
                p.rsplit('/').next().unwrap_or(p).to_owned()
            }
        }
    }
}

/// Every `{"ID": …}` under `v` with its member path.
fn collect_ids(v: &Bson, path: &str, out: &mut Vec<(String, String)>) {
    match v {
        Bson::Object(_) => {
            if let Some(Bson::String(id)) = v.get("ID") {
                out.push((id.clone(), path.to_owned()));
            }
            for k in v.keys() {
                if k == "ID" || k == "Data" {
                    if k == "Data" {
                        collect_ids(v.at(k), path, out);
                    }
                    continue;
                }
                let p = if path.is_empty() {
                    k.to_owned()
                } else {
                    format!("{path}.{k}")
                };
                collect_ids(v.at(k), &p, out);
            }
        }
        Bson::Array(a) => {
            for (i, e) in a.iter().enumerate() {
                collect_ids(e, &format!("{path}[{i}]"), out);
            }
        }
        _ => {}
    }
}

/// Every string under `v` except the IDs members carry: the references (and plain text) a component holds.
fn collect_refs(v: &Bson, out: &mut Vec<String>) {
    match v {
        Bson::String(s) => out.push(s.clone()),
        Bson::Object(_) => {
            for k in v.keys() {
                if k != "ID" {
                    collect_refs(v.at(k), out);
                }
            }
        }
        Bson::Array(a) => a.iter().for_each(|e| collect_refs(e, out)),
        _ => {}
    }
}

fn num(v: &Bson) -> f64 {
    match v {
        Bson::Double(d) => *d,
        Bson::Int32(i) => f64::from(*i),
        other => panic!("not a number: {other:?}"),
    }
}

fn int(v: &Bson) -> i32 {
    match v {
        Bson::Int32(i) => *i,
        other => panic!("not an int: {other:?}"),
    }
}

pub(crate) fn floats(v: &Bson) -> Vec<f32> {
    v.data().arr().iter().map(|x| num(x) as f32).collect()
}

fn close(a: &[f32], b: &[f32], tol: f32) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tol)
}

/// The angle between two rotations, in degrees.
fn angle(a: &[f32], b: &[f32]) -> f32 {
    let d: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    2.0 * d.abs().min(1.0).acos().to_degrees()
}

/// `ours` has the same keys as `theirs` at every level, in order for components and sync objects (any order
/// for dictionaries and delegates, objects without an ID); lists compare their first elements.
fn assert_same_shape(ours: &Bson, theirs: &Bson, path: &str) {
    match (ours, theirs) {
        (Bson::Object(_), Bson::Object(_)) => {
            if theirs.get("ID").is_some() {
                assert_eq!(ours.keys(), theirs.keys(), "{path}");
            } else {
                let (a, b): (BTreeSet<_>, BTreeSet<_>) = (
                    ours.keys().into_iter().collect(),
                    theirs.keys().into_iter().collect(),
                );
                // a dictionary may have other keys (BipedRig.Bones); a delegate the same ones
                if !(path.ends_with("Bones.Data")) {
                    assert_eq!(a, b, "{path}");
                }
            }
            for k in ours.keys() {
                if let Some(t) = theirs.get(k) {
                    assert_same_shape(ours.at(k), t, &format!("{path}.{k}"));
                }
            }
        }
        (Bson::Array(a), Bson::Array(b)) if !a.is_empty() && !b.is_empty() => {
            assert_same_shape(&a[0], &b[0], &format!("{path}[0]"))
        }
        _ => {}
    }
}

/// The derived armature of a GLB: bone names, parents and heads in Blender's armature space.
fn armature(model: &glb::Model) -> Armature {
    let joints = model.joints();
    let mut world: BTreeMap<usize, Pose> = BTreeMap::new();
    fn pose_of(model: &glb::Model, i: usize, world: &mut BTreeMap<usize, Pose>) -> Pose {
        if let Some(p) = world.get(&i) {
            return *p;
        }
        let n = &model.nodes[i];
        let local = Pose {
            position: n.translation,
            rotation: n.rotation,
        };
        let p = match n.parent {
            Some(p) => pose_of(model, p, world).then(local),
            None => local,
        };
        world.insert(i, p);
        p
    }
    let mut order: Vec<usize> = joints.clone();
    order.sort_by_key(|j| {
        let mut d = 0;
        let mut n = model.nodes[*j].parent;
        while let Some(p) = n {
            d += 1;
            n = model.nodes[p].parent;
        }
        (d, *j)
    });
    let bones = order
        .iter()
        .map(|j| {
            let [x, y, z] = pose_of(model, *j, &mut world).position;
            let parent = model.nodes[*j]
                .parent
                .filter(|p| joints.contains(p))
                .map(|p| model.nodes[p].name.clone());
            Bone {
                name: model.nodes[*j].name.clone(),
                parent,
                // the package's space (Y up, +Z forward, X mirrored) -> Blender's (Z up, -Y forward)
                head: [-x, -z, y],
                axes: None,
            }
        })
        .collect();
    Armature {
        added_bones: Default::default(),
        name: "Armature".into(),
        bones,
    }
}

pub(crate) fn derived(model: &glb::Model) -> DerivedData {
    DerivedData {
        model: Some(ModelData {
            glb: None,
            kind: ModelKind::Glb,
            armature: Some(armature(model)),
            meshes: Vec::new(),
            materials: Vec::new(),
            skipped_objects: Vec::new(),
            collections: Vec::new(),
        }),
        ..Default::default()
    }
}

/// The test humanoid's config as the default rules leave it: the `vrc.v_*` keys are the visemes and `Blink` the
/// eyelid shape, on `Body` (the creator found the same keys by name). The avatar standard (task 087) is off: the
/// creator writes none of it.
pub(crate) fn config() -> AvatarConfig {
    let key = |key: &str, purpose: ShapeKeyPurpose| ShapeKeyConfig {
        bake: false,
        default_value: 0.0,
        mesh: "Body".into(),
        key: key.into(),
        purpose,
    };
    let codes = [
        "sil", "pp", "ff", "th", "dd", "kk", "ch", "ss", "nn", "rr", "aa", "e", "ih", "oh", "ou",
    ];
    let mut shape_keys: Vec<ShapeKeyConfig> = Viseme::ALL
        .iter()
        .zip(codes)
        .map(|(v, c)| {
            key(
                &format!("vrc.v_{c}"),
                ShapeKeyPurpose::Viseme { viseme: *v },
            )
        })
        .collect();
    shape_keys.push(key(
        "Blink",
        ShapeKeyPurpose::Eyelid {
            eyelid: Eyelid::Blink,
        },
    ));
    let mut config = AvatarConfig {
        name: "Avipack Humanoid".into(),
        shape_keys,
        ..Default::default()
    };
    config.resonite.standard = avipack_core::config::AvatarStandard::off();
    config
}

/// Writes the base package of `model` and reads it back; also returns the writer's warnings.
fn write(model: &glb::Model, derived: &DerivedData, dir: &Path) -> (Item, Vec<String>) {
    write_with(model, derived, &config(), dir)
}

/// [`write`] with another config.
pub(crate) fn write_with(
    model: &glb::Model,
    derived: &DerivedData,
    config: &AvatarConfig,
    dir: &Path,
) -> (Item, Vec<String>) {
    let config = config.clone();
    let planned = writer::plan(&config);
    let repack = Repack::default();
    let built = writer::build_avatar(
        model,
        &config,
        &planned[0],
        writer::Sources {
            derived,
            repack: &repack,
        },
    );
    let path = dir.join("humanoid.resonitepackage");
    built
        .builder
        .write(
            std::fs::File::create(&path).unwrap(),
            &RecordInfo {
                name: planned[0].name.clone(),
                time: "2026-11-30T00:00:00.0000000Z".into(),
            },
        )
        .unwrap();
    let warnings = built.warnings.iter().map(|w| w.code.clone()).collect();
    (Item::of(&path), warnings)
}

pub(crate) fn humanoid() -> glb::Model {
    glb::Model::read(&fixture("humanoid.glb")).unwrap()
}

/// Component types only the creator's export or only ours has: the creator keeps the voice range visual's sphere
/// and texture with the package's assets, ours sits on the visual's slot (doc/resonite_avatar.md, face).
const ASSET_TYPES: &[&str] = &["SphereMesh", "StaticTexture2D"];
#[test]
fn components_have_the_creators_members() {
    let dir = tempfile::tempdir().unwrap();
    let model = humanoid();
    let (ours, warnings) = write(&model, &derived(&model), dir.path());
    assert!(warnings.is_empty(), "{warnings:?}");
    let theirs = Item::of(&fixture("humanoid-creator.resonitepackage"));
    let mut their_first: BTreeMap<String, &Bson> = BTreeMap::new();
    for (_, s) in &theirs.slots {
        for (t, c) in theirs.components(s) {
            their_first.entry(t).or_insert(c);
        }
    }
    let mut written = BTreeSet::new();
    for (path, s) in &ours.slots {
        for (t, c) in ours.components(s) {
            if let Some(r) = their_first.get(&t) {
                assert_same_shape(c, r, &format!("{t} at {path}"));
            }
            written.insert(t);
        }
    }
    for t in their_first.keys() {
        if ASSET_TYPES.contains(&t.as_str()) || t == "PBS_Metallic" {
            continue;
        }
        assert!(written.contains(t), "{t} written");
    }
}

#[test]
fn setup_matches_the_creators() {
    let dir = tempfile::tempdir().unwrap();
    let model = humanoid();
    let (ours, _) = write(&model, &derived(&model), dir.path());
    let theirs = Item::of(&fixture("humanoid-creator.resonitepackage"));
    let (our_root, their_root) = (&ours.slots[0].1, &theirs.slots[0].1);
    let names = |item: &Item, s: &Bson| -> Vec<String> {
        item.components(s).into_iter().map(|(t, _)| t).collect()
    };
    // the root's components, in order
    assert_eq!(names(&ours, our_root), names(&theirs, their_root));
    // the proxies, in order, with their nodes
    let children = |s: &Bson| -> Vec<String> {
        s.at("Children")
            .arr()
            .iter()
            .map(|c| c.at("Name").data().str().to_owned())
            .collect()
    };
    // ours on a slot of their own (task 147), Tag Haptics on the root
    let mut ours_proxies = children(ours.slot("Proxies"));
    ours_proxies.extend(
        children(our_root)
            .into_iter()
            .filter(|n| n.contains("Proxy") || n == "Tag Haptics"),
    );
    let their_proxies: Vec<String> = children(their_root)
        .into_iter()
        .filter(|n| n != "CenteredRoot")
        .collect();
    assert_eq!(ours_proxies, their_proxies);
    for p in &ours_proxies {
        let (a, b) = (ours.slot(p), theirs.slot(p));
        let face = |item: &Item, s: &Bson| -> Vec<String> {
            names(item, s)
                .into_iter()
                .filter(|t| !ASSET_TYPES.contains(&t.as_str()))
                .collect()
        };
        assert_eq!(face(&ours, a), face(&theirs, b), "{p}");
        if p != "Tag Haptics" {
            assert_eq!(
                ours.component(a, "AvatarPoseNode").at("Node").data(),
                theirs.component(b, "AvatarPoseNode").at("Node").data(),
                "{p}"
            );
        }
    }
    for side in ["Left", "Right"] {
        let p = ours.slot(&format!("{side} Hand Proxy"));
        let t = ours.target(ours.component(p, "AvatarObjectComponentProxy").at("Target"));
        assert_eq!(t, format!("Hand.{}", &side[..1]));
    }

    // every bone has the creator's components and helper slots (the face's left out)
    let bones: Vec<String> = model
        .joints()
        .iter()
        .map(|j| model.nodes[*j].name.clone())
        .collect();
    for bone in &bones {
        let (a, b) = (ours.slot(bone), theirs.slot(bone));
        assert_eq!(
            names(&ours, a),
            names(&theirs, b)
                .into_iter()
                .filter(|t| !ASSET_TYPES.contains(&t.as_str()))
                .collect::<Vec<_>>(),
            "{bone}"
        );
        let helpers = |s: &Bson| -> Vec<String> {
            children(s)
                .into_iter()
                .filter(|n| !bones.contains(n))
                .collect()
        };
        assert_eq!(helpers(a), helpers(b), "{bone}");
    }

    // BipedRig: the same body nodes on the same bones
    let rig = |item: &Item| -> BTreeMap<String, String> {
        let c = item.component(&item.slots[0].1, "BipedRig");
        let bones = c.at("Bones").data();
        bones
            .keys()
            .into_iter()
            .map(|k| (k.to_owned(), item.target(bones.at(k))))
            .collect()
    };
    assert_eq!(rig(&ours), rig(&theirs));
    let axis = |item: &Item| {
        floats(
            item.component(&item.slots[0].1, "BipedRig")
                .at("ForwardAxis"),
        )
    };
    assert!(
        close(&axis(&ours), &axis(&theirs), 1e-4),
        "{:?}",
        axis(&ours)
    );
    // VRIK: the same bone references (root: our Model, the creator's CenteredRoot), the rest pose of each
    let vrik = |item: &Item| -> Vec<(String, String)> {
        let refs = item
            .component(&item.slots[0].1, "VRIK")
            .at("Solver")
            .at("BoneReferences");
        refs.keys()
            .into_iter()
            .filter(|k| *k != "ID")
            .map(|k| (k.to_owned(), item.target(refs.at(k))))
            .collect()
    };
    let (a, b) = (vrik(&ours), vrik(&theirs));
    assert_eq!(a[0], ("root".to_owned(), "Model".to_owned()));
    assert_eq!(b[0], ("root".to_owned(), "CenteredRoot".to_owned()));
    assert_eq!(a[1..], b[1..]);
    let our_vrik = ours.component(our_root, "VRIK");
    let their_vrik = theirs.component(their_root, "VRIK");
    for k in ["defaultLocalPositions", "defaultLocalRotations"] {
        let (x, y) = (
            our_vrik.at("Solver").at(k).data().arr(),
            their_vrik.at("Solver").at(k).data().arr(),
        );
        assert_eq!(x.len(), y.len());
        for (p, q) in x.iter().zip(y) {
            let p: Vec<f32> = p.arr().iter().map(|v| num(v) as f32).collect();
            let q: Vec<f32> = q.arr().iter().map(|v| num(v) as f32).collect();
            assert!(close(&p, &q, 1e-4), "{k}: {p:?} {q:?}");
        }
    }
    // its drives: the model and each bone's Position and Rotation
    let drives = our_vrik.at("_drives").data().arr();
    assert_eq!(drives.len(), their_vrik.at("_drives").data().arr().len());
    assert_eq!(ours.target(drives[0].at("Position")), "Model.Position");
    assert_eq!(ours.target(drives[1].at("Rotation")), "Hips.Rotation");
    assert_eq!(
        ours.target_raw(our_vrik.at("Solver").at("OnPreUpdate").data().at("Target")),
        "Avipack Humanoid#VRIKAvatar"
    );
    // Rig: every bone, in the same order
    let rig_bones = |item: &Item| -> Vec<String> {
        item.component(&item.slots[0].1, "Rig")
            .at("Bones")
            .data()
            .arr()
            .iter()
            .map(|b| item.target(b))
            .collect()
    };
    assert_eq!(rig_bones(&ours), rig_bones(&theirs));
    let renderers = |item: &Item, c: &Bson, k: &str| -> BTreeSet<String> {
        c.at(k)
            .data()
            .arr()
            .iter()
            .map(|b| item.target(b))
            .collect()
    };
    assert_eq!(
        renderers(
            &ours,
            ours.component(our_root, "MeshRendererMaterialRelay"),
            "Renderers"
        ),
        renderers(
            &theirs,
            theirs.component(their_root, "MeshRendererMaterialRelay"),
            "Renderers"
        )
    );

    // metrics
    let metric = |item: &Item, c: &str, m: &str| -> f32 {
        num(item.component(&item.slots[0].1, c).at(m).data()) as f32
    };
    for (c, m) in [
        ("LocomotionAnimationFeetMetrics", "FeetSeparation"),
        ("LocomotionAnimationHandMetrics", "ShoulderSeparation"),
        ("LocomotionAnimationHandMetrics", "ArmLength"),
        ("LocomotionAnimationHandMetrics", "HandOffset"),
    ] {
        assert!(
            (metric(&ours, c, m) - metric(&theirs, c, m)).abs() < 1e-3,
            "{c}.{m}"
        );
    }

    // colliders: capsules from the bone lengths, the head's sphere
    for bone in &bones {
        let (a, b) = (ours.slot(bone), theirs.slot(bone));
        for ty in ["CapsuleCollider", "SphereCollider"] {
            let has = |item: &Item, s: &Bson| item.components(s).iter().any(|(t, _)| t == ty);
            if !has(&theirs, b) {
                continue;
            }
            let (x, y) = (ours.component(a, ty), theirs.component(b, ty));
            for m in ["Height", "Radius"] {
                if let Some(v) = y.get(m) {
                    let (p, q) = (num(x.at(m).data()), num(v.data()));
                    assert!((p - q).abs() < 2e-3, "{bone} {ty}.{m}: {p} vs {q}");
                }
            }
            assert!(
                close(&floats(x.at("Offset")), &floats(y.at("Offset")), 2e-3),
                "{bone} {ty}.Offset: {:?} vs {:?}",
                floats(x.at("Offset")),
                floats(y.at("Offset"))
            );
        }
        // the body colliders
        if names(&theirs, b).contains(&"LocomotionAnimationBodyCollider".to_owned()) {
            let (x, y) = (
                ours.component(a, "LocomotionAnimationBodyCollider"),
                theirs.component(b, "LocomotionAnimationBodyCollider"),
            );
            for m in ["IgnoreForLeftHand", "IgnoreForRightHand"] {
                assert_eq!(x.at(m).data(), y.at(m).data(), "{bone} {m}");
            }
        }
    }

    // hands: the poser, the touch source on the index tip, the data assigner
    for side in ["L", "R"] {
        let hand = format!("Hand.{side}");
        let (a, b) = (ours.slot(&hand), theirs.slot(&hand));
        let (x, y) = (
            ours.component(a, "HandPoser"),
            theirs.component(b, "HandPoser"),
        );
        assert_eq!(x.at("Side").data(), y.at("Side").data());
        for m in ["HandForward", "HandUp", "HandRight"] {
            assert!(
                close(&floats(x.at(m)), &floats(y.at(m)), 1e-3),
                "{hand} {m}: {:?} vs {:?}",
                floats(x.at(m)),
                floats(y.at(m))
            );
        }
        for f in ["Thumb", "Index", "Middle", "Ring", "Pinky"] {
            for ph in ["Metacarpal", "Proximal", "Intermediate", "Distal"] {
                let (p, q) = (x.at(f).at(ph), y.at(f).at(ph));
                let what = format!("{hand} {f}.{ph}");
                assert_eq!(
                    ours.target(p.at("Root")),
                    theirs.target(q.at("Root")),
                    "{what}"
                );
                assert_eq!(
                    ours.target(p.at("RotationDrive")),
                    theirs.target(q.at("RotationDrive")),
                    "{what}"
                );
                for m in ["CoordinateCompensation", "OriginalRotation"] {
                    let d = angle(&floats(p.at(m)), &floats(q.at(m)));
                    assert!(d < 0.1, "{what}.{m}: {d} degrees off");
                }
            }
        }
        let assigner = ours.component(a, "AvatarHandDataAssigner");
        assert_eq!(
            ours.target(assigner.at("TargetReference")),
            format!("{hand}#HandPoser.PoseSource")
        );
        assert_eq!(
            ours.target(assigner.at("TouchSource")),
            format!("Index3.{side}#TipTouchSource")
        );
        assert_eq!(
            ours.target(assigner.at("VibrationRelay")),
            format!("Index3.{side}#VibrationDeviceRelay")
        );
        let tip = format!("Index3.{side}");
        let d = |item: &Item| {
            floats(
                item.component(item.slot(&tip), "TipTouchSource")
                    .at("Direction"),
            )
        };
        assert!(close(&d(&ours), &d(&theirs), 1e-3));
        // the controller frame: within a few degrees of where the user held the controllers
        let offset = |item: &Item| {
            let m = if side == "L" {
                "LeftHandRotationOffset"
            } else {
                "RightHandRotationOffset"
            };
            floats(item.component(&item.slots[0].1, "VRIKAvatar").at(m))
        };
        let off = angle(&offset(&ours), &offset(&theirs));
        assert!(off < 10.0, "{side} hand rotation offset {off} degrees off");
    }

    // feet: the target at the toes, its knee target
    for side in ["Left", "Right"] {
        let p = format!("{side} Foot Proxy");
        let pose = |item: &Item, s: &Bson| -> (Vec<f32>, Vec<f32>) {
            let _ = item;
            (floats(s.at("Position")), floats(s.at("Rotation")))
        };
        let (a, b) = (ours.slot(&p), theirs.slot(&p));
        assert!(close(&pose(&ours, a).0, &pose(&theirs, b).0, 1e-3), "{p}");
        let target = |s: &Bson| s.at("Children").arr()[0].clone();
        let (ta, tb) = (target(a), target(b));
        assert!(
            close(&floats(ta.at("Position")), &floats(tb.at("Position")), 1e-3),
            "{p} target"
        );
        assert!(
            angle(&floats(ta.at("Rotation")), &floats(tb.at("Rotation"))) < 0.1,
            "{p} target"
        );
        let knee = |s: &Bson| floats(s.at("Children").arr()[0].at("Position"));
        assert!(
            close(&knee(&ta), &knee(&tb), 2e-2),
            "{p} knee: {:?} vs {:?}",
            knee(&ta),
            knee(&tb)
        );
    }
    let hips = |item: &Item| floats(item.slot("Hips Proxy").at("Position"));
    assert!(close(&hips(&ours), &hips(&theirs), 1e-3));
    let hips_target = |item: &Item| {
        let t = item.slot("Hips Proxy").at("Children").arr()[0].clone();
        (floats(t.at("Position")), floats(t.at("Rotation")))
    };
    let (ht, tt) = (hips_target(&ours), hips_target(&theirs));
    assert!(close(&ht.0, &tt.0, 1e-3), "hips target {ht:?} vs {tt:?}");
    assert!(angle(&ht.1, &tt.1) < 0.1, "hips target {ht:?} vs {tt:?}");

    // first person: the head's override hides the meshes on the head
    let head = |item: &Item| item.slot("Head").clone();
    let (ha, hb) = (head(&ours), head(&theirs));
    assert_eq!(
        renderers(
            &ours,
            ours.component(&ha, "RenderTransformOverride"),
            "SkinnedMeshRenderers"
        ),
        renderers(
            &theirs,
            theirs.component(&hb, "RenderTransformOverride"),
            "SkinnedMeshRenderers"
        ),
    );
    // ...scaled to nothing in the wearer's view (unset in the creator's: its head then blocks the first-person view)
    assert_eq!(
        floats(
            ours.component(&ha, "RenderTransformOverride")
                .at("ScaleOverride")
        ),
        [0.0; 3]
    );
    let ov = ours.component(&ha, "AvatarUserViewHeadOverride");
    assert_eq!(
        ours.target(ov.at("RenderTransformOverride")),
        "Head#RenderTransformOverride"
    );
    // ...on by itself: the head override turns its `Enabled` off in VR, and the head then shows (task 048). The
    // creator's is off and driven
    let enabled = |item: &Item, slot: &Bson| {
        item.component(slot, "RenderTransformOverride")
            .at("Enabled")
            .data()
            .clone()
    };
    assert_eq!(enabled(&ours, &ha), Bson::Bool(true));
    assert_eq!(ours.target(ov.at("_overrideEnabled")), "null");
    let ov_theirs = theirs.component(&hb, "AvatarUserViewHeadOverride");
    assert_eq!(enabled(&theirs, &hb), Bson::Bool(false));
    assert_eq!(
        theirs.target(ov_theirs.at("_overrideEnabled")),
        "Head#RenderTransformOverride.Enabled"
    );
    // nothing else drives it either
    let enabled_id = ours
        .component(&ha, "RenderTransformOverride")
        .at("Enabled")
        .at("ID")
        .str()
        .to_owned();
    let mut drivers = Vec::new();
    for (path, s) in &ours.slots {
        for (t, c) in ours.components(s) {
            let mut ids = Vec::new();
            collect_refs(c, &mut ids);
            if ids.contains(&enabled_id) {
                drivers.push(format!("{path}#{t}"));
            }
        }
    }
    assert!(drivers.is_empty(), "driven by {drivers:?}");
    assert_eq!(
        ours.target(ov.at("_posOverride")),
        "Head#RenderTransformOverride.PositionOverride"
    );
    assert_eq!(
        ours.target_raw(ov.at("PoseFilter").data().at("Target")),
        "Avipack Humanoid#VRIKAvatar"
    );

    // meshes: protection without a user, re-assigned on import; the away indicator on the root's material
    for mesh in ["Body", "Glasses", "Hat"] {
        let s = ours.slot(&format!("Model/{mesh}"));
        let p = ours.component(s, "SimpleAvatarProtection");
        assert_eq!(p.at("User").at("_userId").data(), &Bson::Null);
        assert_eq!(
            p.at("ReassignUserOnPackageImport").data(),
            &Bson::Bool(true)
        );
        let a = ours.component(s, "SimpleAwayIndicator");
        assert_eq!(
            ours.target(a.at("AwayMaterial")),
            "Avipack Humanoid#FresnelMaterial"
        );
        assert_eq!(
            ours.target(a.at("Renderer")),
            format!("{mesh}#SkinnedMeshRenderer")
        );
    }
    let users: BTreeSet<String> = ours
        .component(ours.slot("Head Proxy"), "AvatarUserReferenceAssigner")
        .at("References")
        .data()
        .arr()
        .iter()
        .map(|r| ours.target(r))
        .collect();
    assert_eq!(
        users,
        ["Body", "Glasses", "Hat", "Voice Range Visual"]
            .map(|m| format!("{m}#SimpleAwayIndicator.User"))
            .into_iter()
            .collect()
    );
    // the positioner turns the avatar by the head target
    assert_eq!(
        ours.target(
            ours.component(our_root, "AvatarUserPositioner")
                .at("RotationReference")
        ),
        "Target"
    );
    // haptics follow the same bones
    for (slot, ty) in [
        ("Torso Haptics", "TorsoHapticPointMapper"),
        ("Arm Haptics", "ArmHapticPointMapper"),
        ("Leg Haptics", "LegHapticPointMapper"),
    ] {
        let chain = |item: &Item| -> Vec<String> {
            item.component(item.slot(slot), ty)
                .at("BoneChain")
                .data()
                .arr()
                .iter()
                .map(|b| item.target(b))
                .collect()
        };
        assert_eq!(chain(&ours), chain(&theirs), "{slot}");
    }
}

/// Every type the package writes has the creator's version: a type written without its version loads as version
/// 0 and Resonite runs its upgrades (for `VRIKAvatar` they set the avatar up again and dropped the model).
#[test]
fn type_versions_match_the_creators() {
    let dir = tempfile::tempdir().unwrap();
    let (ours, _) = write(&humanoid(), &derived(&humanoid()), dir.path());
    let theirs = Item::of(&fixture("humanoid-creator.resonitepackage"));
    let mut wrong = Vec::new();
    // types the creator's package doesn't hold (the materials of 023) are 021's to check
    for t in ours.types.iter().filter(|t| theirs.types.contains(t)) {
        let want = theirs.versions.get(t).copied().unwrap_or(0);
        let got = ours.versions.get(t).copied().unwrap_or(0);
        if want != got {
            wrong.push(format!("{t}: ours {got}, creator {want}"));
        }
    }
    // nested types (VRIK's spine solver) are listed by version only
    for (t, want) in &theirs.versions {
        if !theirs.types.contains(t) && ours.versions.get(t) != Some(want) {
            wrong.push(format!(
                "{t} (nested): ours {:?}, creator {want}",
                ours.versions.get(t)
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "type versions differ:
{}",
        wrong.join(
            "
"
        )
    );
}

#[test]
fn every_reference_resolves() {
    let dir = tempfile::tempdir().unwrap();
    let model = humanoid();
    // with the avatar standard (tasks 087, 088), every variable on: its variables and drivers refer to slots,
    // members and list elements
    let config = config_with_every_variable();
    let (ours, _) = write_with(&model, &derived(&model), &config, dir.path());
    assert_references_resolve(&ours);
    let body_nodes = ours
        .slots
        .iter()
        .flat_map(|(_, s)| s.at("Components").data().arr())
        .filter(|c| {
            c.at("Data")
                .get("VariableName")
                .is_some_and(|n| n.data().str().starts_with("Avatar/BodyNode."))
        })
        .count();
    assert!(body_nodes >= 15, "{body_nodes} body nodes");
}

/// Every ID a component refers to is in the package.
pub(crate) fn assert_references_resolve(ours: &Item) {
    fn refs(v: &Bson, out: &mut Vec<String>) {
        match v {
            Bson::String(s) if s.len() == 36 && s.ends_with("-0000-0000-0000-000000000000") => {
                out.push(s.clone())
            }
            Bson::Object(_) => {
                for k in v.keys() {
                    if k != "ID"
                        && k != "persistent-ID"
                        && !k.ends_with("-ID")
                        && k != "ParentReference"
                    {
                        refs(v.at(k), out);
                    }
                }
            }
            Bson::Array(a) => a.iter().for_each(|e| refs(e, out)),
            _ => {}
        }
    }
    let mut all = Vec::new();
    for (_, s) in &ours.slots {
        for c in s.at("Components").data().arr() {
            refs(c.at("Data"), &mut all);
        }
    }
    let missing: Vec<&String> = all
        .iter()
        .filter(|id| !ours.ids.contains_key(*id))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

/// Every context's standard variables on the parts they point at, as before a new slot was the default: the tests
/// that look for a variable on its part.
fn each_on_its_part(s: &mut avipack_core::config::AvatarStandard) {
    for ctx in avipack_core::resonite::standard::Context::ALL {
        s.placement
            .insert(ctx.id().to_owned(), avipack_core::config::Placement::Own);
    }
}

/// [`config`] with the avatar standard on and every variable switched on or given a value (task 088).
pub(crate) fn config_with_every_variable() -> AvatarConfig {
    let mut config = config();
    let s = &mut config.resonite.standard;
    *s = Default::default();
    each_on_its_part(s);
    s.on.extend(
        [
            "User",
            "HasUser",
            "Voice",
            "EyeData",
            "MouthData",
            "Renderers",
            "Visible",
            "Renderer.Body.Enabled",
        ]
        .map(String::from),
    );
    s.base = "Base".into();
    s.base_variant = "Variant".into();
    s.blendshape_keys.insert("Blink".into());
    // the proposals that can be set (task 094)
    s.slots.insert(
        "Booper".into(),
        avipack_core::config::SlotTarget::NewSlot {
            slot: SlotRef::Proxy {
                node: "Head".into(),
            },
            suffix: "Booper".into(),
            color: None,
            position: [0.0, 0.0, 0.1],
            rotation: [0.0; 3],
        },
    );
    s.slots.insert(
        "MenuToggles".into(),
        avipack_core::config::SlotTarget::Slot {
            slot: SlotRef::Systems,
        },
    );
    s.colors.insert("Color.Primary".into(), "#336699".into());
    config.resonite.custom_spaces = custom_spaces(&humanoid());
    config
}

/// A custom space with one variable of every kind (task 089), on the humanoid's parts.
fn custom_spaces(model: &glb::Model) -> Vec<CustomSpace> {
    let mesh = model.meshes.iter().find(|m| m.name == "Body").unwrap();
    let material = mesh.materials.iter().flatten().next().unwrap().clone();
    let hips = model.nodes[model.joints()[0]].name.clone();
    let var = |name: &str, value: CustomValue| CustomVariable {
        name: name.into(),
        value,
    };
    vec![CustomSpace {
        name: "AvatarExt".into(),
        // each on its part: the tests look for the variables there
        placement: Some(avipack_core::config::Placement::Own),
        variables: vec![
            var(
                "Root",
                CustomValue::Slot {
                    slot: SlotRef::Root,
                },
            ),
            var(
                "Head",
                CustomValue::Slot {
                    slot: SlotRef::Proxy {
                        node: "Head".into(),
                    },
                },
            ),
            var(
                "Tools",
                CustomValue::Slot {
                    slot: SlotRef::Systems,
                },
            ),
            var(
                "Attach.Hip",
                CustomValue::NewSlot {
                    slot: SlotRef::Bone { bone: hips },
                    suffix: "Attach.Hip".into(),
                    color: None,
                    position: [0.0, 0.1, 0.0],
                    rotation: [0.0, 90.0, 0.0],
                },
            ),
            var("Glow", CustomValue::Bool { value: true }),
            var("Size", CustomValue::Float { value: 1.5 }),
            var("Count", CustomValue::Int { value: 3 }),
            var(
                "Label",
                CustomValue::Text {
                    value: "Hello".into(),
                },
            ),
            var(
                "Tint",
                CustomValue::Color {
                    value: "#ff8000".into(),
                },
            ),
            var(
                "Body",
                CustomValue::Renderer {
                    mesh: "Body".into(),
                },
            ),
            var("Skin", CustomValue::Material { material }),
        ],
    }]
}

/// Task 089: a custom space is a `DynamicVariableSpace` of its own on the root, each variable on what it names.
#[test]
fn custom_spaces_are_written() {
    let dir = tempfile::tempdir().unwrap();
    let model = humanoid();
    let mut config = config();
    config.resonite.custom_spaces = custom_spaces(&model);
    let (item, _) = write_with(&model, &derived(&model), &config, dir.path());
    let root = &item.slots[0].1;
    let spaces: Vec<&str> = item
        .components(root)
        .into_iter()
        .filter(|(t, _)| t == "DynamicVariableSpace")
        .map(|(_, c)| c.at("SpaceName").data().str())
        .collect();
    assert_eq!(spaces, ["AvatarExt"], "the standard is off");
    let one = |name: &str| {
        let v = variables(&item, &format!("AvatarExt/{name}"));
        assert_eq!(v.len(), 1, "{name}");
        v.into_iter().next().unwrap()
    };
    let target = |name: &str| item.target(one(name).2.at("Reference"));
    assert_eq!(one("Root").0, item.slots[0].0);
    assert_eq!(target("Head"), "Head Proxy");
    assert_eq!(target("Tools"), "Systems");
    // the new slot: under the bone, at its pose, its variable on it
    let (path, _, v) = one("Attach.Hip");
    assert!(path.ends_with("/Attach.Hip"), "{path}");
    assert_eq!(item.target(v.at("Reference")), "Attach.Hip");
    let s = item.slot("Attach.Hip");
    assert!(close(&floats(s.at("Position")), &[0.0, 0.1, 0.0], 1e-6));
    let h = std::f32::consts::FRAC_1_SQRT_2;
    assert!(close(&floats(s.at("Rotation")), &[0.0, h, 0.0, h], 1e-5));
    // values on the root
    let value = |name: &str, ty: &str| {
        let (path, t, v) = one(name);
        assert_eq!(path, item.slots[0].0, "{name}");
        assert_eq!(
            t,
            format!("[FrooxEngine]FrooxEngine.DynamicValueVariable<{ty}>")
        );
        v.at("Value").data().clone()
    };
    assert_eq!(value("Glow", "bool"), Bson::Bool(true));
    assert_eq!(num(&value("Size", "float")), 1.5);
    assert_eq!(int(&value("Count", "int")), 3);
    assert_eq!(value("Label", "string").str(), "Hello");
    let tint: Vec<f32> = value("Tint", "colorX").arr()[..3]
        .iter()
        .map(|x| num(x) as f32)
        .collect();
    assert!(
        close(&tint[..3], &[1.0, 128.0 / 255.0, 0.0], 1e-6),
        "{tint:?}"
    );
    assert!(target("Body").ends_with("#SkinnedMeshRenderer"));
    let (skin_path, _, _) = one("Skin");
    assert!(skin_path.contains("/Assets/Materials/"), "{skin_path}");
}

/// Task 109: a custom space's variables go where its "Add to" says: by default on the new slot `Variables` under
/// the root (values and references alike, still pointing at their parts), or on a slot of the avatar. The space
/// stays on the root.
#[test]
fn a_custom_space_puts_its_variables_where_picked() {
    use avipack_core::config::{Placement, SlotRef};
    let model = humanoid();
    let write = |placement: Option<Placement>| {
        let dir = tempfile::tempdir().unwrap();
        let mut config = config();
        config.resonite.custom_spaces = custom_spaces(&model);
        config.resonite.custom_spaces[0].placement = placement;
        write_with(&model, &derived(&model), &config, dir.path()).0
    };
    let item = write(None);
    let root = &item.slots[0].0;
    let vars = format!("{root}/Variables");
    for name in ["Root", "Head", "Glow", "Body", "Skin"] {
        let v = variables(&item, &format!("AvatarExt/{name}"));
        assert_eq!(v.len(), 1, "{name}");
        assert_eq!(v[0].0, vars, "{name}");
    }
    let head = variables(&item, "AvatarExt/Head");
    assert_eq!(item.target(head[0].2.at("Reference")), "Head Proxy");
    let spaces = item
        .components(&item.slots[0].1)
        .into_iter()
        .filter(|(t, _)| t == "DynamicVariableSpace")
        .count();
    assert_eq!(spaces, 1, "the space on the root");

    let item = write(Some(Placement::Slot(avipack_core::config::SlotPick {
        slot: SlotRef::Systems,
        ..Default::default()
    })));
    let glow = variables(&item, "AvatarExt/Glow");
    assert!(glow[0].0.ends_with("/Systems"), "{}", glow[0].0);
    assert!(!item.slots.iter().any(|(p, _)| p.ends_with("/Variables")));
}

/// The variable components named `name`: the slot path, the short type and the data.
pub(crate) fn variables<'a>(item: &'a Item, name: &str) -> Vec<(&'a str, String, &'a Bson)> {
    let mut out = Vec::new();
    for (path, slot) in &item.slots {
        for c in slot.at("Components").data().arr() {
            let data = c.at("Data");
            if data
                .get("VariableName")
                .is_some_and(|n| n.data().str() == name)
            {
                let ty = item.types[int(c.at("Type")) as usize].clone();
                out.push((path.as_str(), ty, data));
            }
        }
    }
    out
}

/// Task 088: the standard's variables that point at the avatar setup's parts (proxies, tool anchors, colliders,
/// the voice) and the ones Resonite fills on equip, with their assigners.
#[test]
fn the_standard_points_at_the_avatar_setup() {
    let dir = tempfile::tempdir().unwrap();
    let model = humanoid();
    let (item, _) = write_with(
        &model,
        &derived(&model),
        &config_with_every_variable(),
        dir.path(),
    );
    let one = |name: &str| {
        let v = variables(&item, name);
        assert_eq!(
            v.len(),
            1,
            "{name}: {:?}",
            v.iter().map(|x| &x.1).collect::<Vec<_>>()
        );
        v.into_iter().next().unwrap()
    };
    let target = |name: &str, member: &str| item.target(one(name).2.at(member));
    assert_eq!(target("Avatar/Proxy.Head", "Reference"), "Head Proxy");
    assert_eq!(
        target("Avatar/Proxy.LeftLowerArm", "Reference"),
        "Left Elbow Proxy"
    );
    assert_eq!(
        target("Avatar/Proxy.RightLowerLeg", "Reference"),
        "Right Knee Proxy"
    );
    for side in ["Left", "Right"] {
        for (point, slot) in [
            ("Tool", "Tool Anchor"),
            ("GrabArea", "GrabArea Anchor"),
            ("Toolshelf", "Toolshelf Anchor"),
        ] {
            let (path, _, v) = one(&format!("Avatar/Anchor.{point}.{side}"));
            assert_eq!(item.target(v.at("Reference")), slot);
            // on the anchor itself, one per hand
            assert!(path.ends_with(&format!("/{slot}")), "{path}");
            let _ = side;
        }
    }
    assert!(
        target("Avatar/SimplifiedColliderEnabled", "TargetField")
            .ends_with("#CapsuleCollider.Enabled")
    );
    assert!(
        target("Avatar/RigCollidersEnabled", "TargetField").ends_with("#SphereCollider.Enabled")
    );
    assert_eq!(
        target("Avatar/VisemeAnalyzer", "Reference"),
        "Head Proxy#VisemeAnalyzer"
    );
    assert_eq!(
        target("Avatar/VisemeAnalyzer.Silence", "Reference"),
        "Head Proxy#VisemeAnalyzer.Silence"
    );
    assert_eq!(
        target("Avatar/Volume", "Reference"),
        "Head Proxy#VolumeMeter.Volume"
    );
    let head = item.slot("Head Proxy");
    let meter = item.component(head, "VolumeMeter");
    assert_eq!(item.target(meter.at("Source")), "Head Proxy#AudioOutput");
    // the strength: a value of 1 and a driver per viseme driver
    let strength = variables(&item, "Avatar/VisemeAnalyzer.Strength");
    let types: Vec<&str> = strength
        .iter()
        .map(|(_, t, _)| short(t).leak() as &str)
        .collect();
    assert_eq!(
        types,
        [
            "DynamicValueVariable<float>",
            "DynamicValueVariableDriver<float>"
        ],
        "the value and Body's viseme driver's"
    );
    assert_eq!(num(strength[0].2.at("Value").data()), 1.0);
    assert!(
        item.target(strength[1].2.at("Target"))
            .ends_with("#DirectVisemeDriver.StrengthMultiplier")
    );

    // filled on equip: a variable each, an assigner pointing at it
    let root_path = item.slots[0].0.clone();
    let root = &item.slots[0].1;
    let user = one("Avatar/User");
    assert_eq!(user.0, root_path);
    let user_ref = id(user.2.at("Reference"));
    let comps: Vec<(String, &Bson)> = root
        .at("Components")
        .data()
        .arr()
        .iter()
        .map(|c| (item.types[int(c.at("Type")) as usize].clone(), c.at("Data")))
        .collect();
    let assigned = |ty: &str| -> Vec<String> {
        comps
            .iter()
            .filter(|(t, _)| t.ends_with(&format!(".{ty}")))
            .flat_map(|(_, c)| {
                let mut out = Vec::new();
                collect_refs(c, &mut out);
                out
            })
            .collect()
    };
    assert!(assigned("AvatarUserReferenceAssigner").contains(&user_ref.to_owned()));
    for (name, ty) in [
        ("Avatar/Voice", "AvatarVoiceSourceAssigner"),
        ("Avatar/EyeData", "AvatarEyeDataSourceAssigner"),
        ("Avatar/MouthData", "AvatarMouthDataSourceAssigner"),
    ] {
        let r = id(one(name).2.at("Reference")).to_owned();
        assert!(assigned(ty).contains(&r), "{name}");
    }
    // HasUser: driven by whether User is null
    let has_user = one("Avatar/HasUser").2;
    let eq = comps
        .iter()
        .find(|(t, _)| t.contains("ReferenceEqualityDriver<"))
        .map(|(_, c)| *c)
        .expect("ReferenceEqualityDriver");
    assert_eq!(eq.at("TargetReference").data().str(), user_ref);
    assert_eq!(eq.at("Target").data().str(), id(has_user.at("Value")));
    assert_eq!(eq.at("Invert").data(), &Bson::Bool(true));
    // Blink is moved by the eyes: no Blendshape variable
    assert!(variables(&item, "Avatar/Blendshape.Blink").is_empty());
    // not written: IsAway
    assert!(variables(&item, "Avatar/IsAway").is_empty());
}

fn id(v: &Bson) -> &str {
    v.at("ID").str()
}

/// A rig without toes: VRIK's rest poses and drives keep one entry per reference (FinalIK indexes them by the
/// bone's place), so the right leg gets its own rest pose. Left out, the right thigh took the calf's pose and
/// pointed up into the body (live test, an avatar without toe bones).
#[test]
fn vrik_lists_keep_a_place_for_missing_toes() {
    let dir = tempfile::tempdir().unwrap();
    let model = humanoid();
    let mut d = derived(&model);
    if let Some(a) = d.model.as_mut().and_then(|m| m.armature.as_mut()) {
        a.bones.retain(|b| !b.name.starts_with("Toes"));
    }
    let (ours, _) = write(&model, &d, dir.path());
    let vrik = ours.component(&ours.slots[0].1, "VRIK");
    let solver = vrik.at("Solver");
    let refs = solver.at("BoneReferences");
    assert!(matches!(refs.at("leftToes").data(), Bson::Null));
    let positions = solver.at("defaultLocalPositions").data().arr();
    let rotations = solver.at("defaultLocalRotations").data().arr();
    let drives = vrik.at("_drives").data().arr();
    // pelvis .. rightToes without the root; the drives add the root (the model) in front
    assert_eq!(
        (positions.len(), rotations.len(), drives.len()),
        (21, 21, 22)
    );
    let vec = |v: &Bson| -> Vec<f32> { v.arr().iter().map(|x| num(x) as f32).collect() };
    // leftToes (16) is empty, rightThigh (17) is the right thigh's own pose
    assert!(matches!(drives[17].at("Position").data(), Bson::Null));
    assert_eq!(
        ours.target(drives[18].at("Position")),
        "UpperLeg.R.Position"
    );
    assert_eq!(
        ours.target(drives[19].at("Rotation")),
        "LowerLeg.R.Rotation"
    );
    let thigh = ours.slot("UpperLeg.R");
    assert!(close(
        &vec(&positions[17]),
        &vec(thigh.at("Position").data()),
        1e-6
    ));
    assert!(close(
        &vec(&rotations[17]),
        &vec(thigh.at("Rotation").data()),
        1e-6
    ));
    let calf = ours.slot("LowerLeg.R");
    assert!(close(
        &vec(&positions[18]),
        &vec(calf.at("Position").data()),
        1e-6
    ));

    // the foot is the leg's last bone: its target keeps the foot's rest rotation (the toes' forward frame turned
    // the paws upside down; live test, Dergal)
    for (side, bone) in [("Left", "Foot.L"), ("Right", "Foot.R")] {
        let mut rest = Pose::IDENTITY;
        let mut n = model.nodes.iter().position(|n| n.name == bone);
        while let Some(i) = n {
            let node = &model.nodes[i];
            let local = Pose {
                position: node.translation,
                rotation: node.rotation,
            };
            rest = local.then(rest);
            n = node.parent;
        }
        let proxy = ours.slot(&format!("{side} Foot Proxy"));
        let target = proxy.at("Children").arr()[0].clone();
        let off = angle(&floats(target.at("Rotation")), &rest.rotation);
        assert!(
            off < 0.1,
            "{side} foot target {off} degrees off the foot's rest rotation"
        );
        // the knee target is still up and in front of the foot (avatar space), not in the foot's frame: there it
        // lay below the floor and the knees flipped when a tracked foot turned (live test, Cryoniz Keyrin)
        let knee = floats(target.at("Children").arr()[0].at("Position"));
        let r = q(&floats(target.at("Rotation")));
        let k = rotate(r, [knee[0], knee[1], knee[2]]);
        assert!(
            k[0].abs() < 0.01 && k[1] > 0.5 && k[2] > 0.4,
            "{side} knee target {k:?} (avatar space)"
        );
    }
}

#[test]
fn no_humanoid_no_setup() {
    let dir = tempfile::tempdir().unwrap();
    let model = humanoid();
    let mut d = derived(&model);
    // a rig without arms doesn't map
    if let Some(a) = d.model.as_mut().and_then(|m| m.armature.as_mut()) {
        a.bones
            .retain(|b| !b.name.contains("Arm") && !b.name.starts_with("Hand"));
    }
    let (ours, warnings) = write(&model, &d, dir.path());
    assert_eq!(warnings, ["warn-resonite-no-humanoid"]);
    assert!(ours.components(&ours.slots[0].1).is_empty());
    assert!(ours.slots.iter().all(|(p, _)| !p.contains("Proxy")));
}

fn q(v: &[f32]) -> Q {
    [v[0], v[1], v[2], v[3]]
}

/// `VRIKAvatar` links the proxies (pose node and target), the VRIK solver fields it drives and the colliders it
/// switches. Left empty, its start-up fails on load and Resonite disables it: the avatar stays in its rest pose when
/// worn (found in the live test of task 038). Every link the creator fills points at the same place in ours.
#[test]
fn vrik_avatar_links_match_the_creators() {
    let dir = tempfile::tempdir().unwrap();
    let model = humanoid();
    let (ours, _) = write(&model, &derived(&model), dir.path());
    let theirs = Item::of(&fixture("humanoid-creator.resonitepackage"));
    // a link's target with the root's name, the creator's `CenteredRoot` (our `Model`) and our `Proxies` slot (the
    // creator's proxies are on the root) made the same
    let place = |item: &Item, id: &str| -> String {
        let root = &item.slots[0].0;
        match item.ids.get(id) {
            None => "outside".into(),
            Some(p) => p
                .strip_prefix(root.as_str())
                .unwrap_or(p)
                .replace("/CenteredRoot", "/Model")
                .replace("/Proxies/", "/"),
        }
    };
    let links = |item: &Item| -> BTreeMap<String, Vec<String>> {
        let c = item.component(&item.slots[0].1, "VRIKAvatar");
        let Bson::Object(members) = c else {
            panic!("VRIKAvatar is not a document")
        };
        members
            .iter()
            .filter(|(k, _)| k.starts_with('_') || k == "IK")
            .filter_map(|(k, m)| {
                let targets = match m.get("Data")? {
                    Bson::String(id) => vec![place(item, id)],
                    Bson::Array(list) => list
                        .iter()
                        .filter_map(|e| match e.get("Data") {
                            Some(Bson::String(id)) => Some(place(item, id)),
                            _ => None,
                        })
                        .collect(),
                    Bson::Null => vec!["null".into()],
                    _ => return None,
                };
                Some((k.clone(), targets))
            })
            .collect()
    };
    let (a, b) = (links(&ours), links(&theirs));
    assert!(b.len() > 50, "the creator's VRIKAvatar links: {b:?}");
    assert_eq!(b["_leftHandProxy"], ["/Left Hand Proxy/Target"]);
    assert_eq!(b["_rigCollidersEnabledStates"].len(), 15);
    let mut wrong = Vec::new();
    for (k, want) in &b {
        if a.get(k) != Some(want) {
            wrong.push(format!("{k}: ours {:?}, creator {want:?}", a.get(k)));
        }
    }
    assert!(
        wrong.is_empty(),
        "VRIKAvatar links differ:\n{}",
        wrong.join("\n")
    );
}

/// VRIK is saved started, with the solver state its start-up computes from the rest pose: a VRIK saved without it
/// is not started on equip and the worn avatar stays in its rest pose (live test of task 038). Every start-up value
/// is the creator's; the targets VRIKAvatar drives every frame (pelvis, chest goal, feet) are left out, the
/// creator saved them in world space, and the hands' positions as its solver left them.
#[test]
fn vrik_starts_like_the_creators() {
    let dir = tempfile::tempdir().unwrap();
    let model = humanoid();
    let (ours, _) = write(&model, &derived(&model), dir.path());
    let theirs = Item::of(&fixture("humanoid-creator.resonitepackage"));
    let vrik = |item: &Item| item.component(&item.slots[0].1, "VRIK").clone();
    let (a, b) = (vrik(&ours), vrik(&theirs));
    let at = |c: &Bson, path: &str| -> Bson {
        let mut cur = c;
        for p in path.split('.') {
            cur = cur.at(p);
        }
        cur.data().clone()
    };
    let mut paths = vec![
        "componentInitiated".to_owned(),
        "Solver._initiated".into(),
        "Solver.spine.Initiated".into(),
        "Solver.spine.IKPositionHead".into(),
        "Solver.spine.IKRotationHead".into(),
        "Solver.spine.headHeight".into(),
        "Solver.spine.anchorRelativeToHead".into(),
        "Solver.spine.pelvisRelativeRotation".into(),
        "Solver.spine.chestRelativeRotation".into(),
        "Solver.spine.chestForward".into(),
        "Solver.spine.pelvisForward".into(),
    ];
    for arm in ["leftArm", "rightArm"] {
        for m in [
            "Initiated",
            "IKRotation",
            "WristToPalmAxis",
            "PalmToThumbAxis",
            "chestForwardAxis",
            "chestUpAxis",
            "forearmTwistAxis",
            "forearmAxis",
            "axisRelativeToUpperArm",
            "axisRelativeToHand",
        ] {
            paths.push(format!("Solver.{arm}.{m}"));
        }
    }
    for leg in ["leftLeg", "rightLeg"] {
        paths.push(format!("Solver.{leg}.Initiated"));
        paths.push(format!("Solver.{leg}.CalfBendNormal"));
    }
    for step in ["_leftFootstep", "_rightFootstep"] {
        for m in ["_initialized", "footRelativeToRoot", "footGroundHeight"] {
            paths.push(format!("Solver.locomotion.{step}.{m}"));
        }
    }
    let mut wrong = Vec::new();
    for p in &paths {
        let (x, y) = (at(&a, p), at(&b, p));
        let same = match (&x, &y) {
            (Bson::Array(_), Bson::Array(_)) => {
                let raw =
                    |v: &Bson| -> Vec<f32> { v.arr().iter().map(|n| num(n) as f32).collect() };
                let (fx, fy) = (raw(&x), raw(&y));
                // a rotation and its negation are the same rotation
                let neg: Vec<f32> = fy.iter().map(|v| -v).collect();
                close(&fx, &fy, 2e-3) || (fx.len() == 4 && close(&fx, &neg, 2e-3))
            }
            (Bson::Double(_), Bson::Double(_)) => (num(&x) - num(&y)).abs() < 2e-3,
            _ => x == y,
        };
        if !same {
            wrong.push(format!(
                "{p}: ours {}, creator {}",
                x.to_json(),
                y.to_json()
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "VRIK start-up differs:\n{}",
        wrong.join("\n")
    );
}

/// Every reference of a component (any member, nested or in a list) by its member path, as the place it points at
/// (the last slot name, `#Type.member`).
fn component_refs(item: &Item, c: &Bson) -> BTreeMap<String, String> {
    let mut ids = Vec::new();
    fn walk(v: &Bson, path: &str, out: &mut Vec<(String, String)>) {
        match v {
            Bson::Object(_) => {
                for k in v.keys() {
                    if k == "ID" || k.ends_with("-ID") {
                        continue;
                    }
                    let p = if k == "Data" {
                        path.to_owned()
                    } else if path.is_empty() {
                        k.to_owned()
                    } else {
                        format!("{path}.{k}")
                    };
                    walk(v.at(k), &p, out);
                }
            }
            Bson::Array(a) => {
                for (i, e) in a.iter().enumerate() {
                    walk(e, &format!("{path}[{i}]"), out);
                }
            }
            Bson::String(s) if s.ends_with("-0000-0000-0000-000000000000") => {
                out.push((path.to_owned(), s.clone()))
            }
            _ => {}
        }
    }
    walk(c, "", &mut ids);
    ids.into_iter()
        .map(|(p, id)| {
            let target = match item.ids.get(&id) {
                Some(t) => t.rsplit('/').next().unwrap_or(t).to_owned(),
                None => "outside".to_owned(),
            };
            (p, target)
        })
        .collect()
}

/// Lip sync, voice and eyes (task 039): the Head Proxy's voice parts, the face mesh's `DirectVisemeDriver`, the
/// `Eye Manager` with its drivers and the eye pivots are the creator's, wired to the same places.
#[test]
fn face_matches_the_creators() {
    let dir = tempfile::tempdir().unwrap();
    let model = humanoid();
    let (ours, warnings) = write(&model, &derived(&model), dir.path());
    assert!(warnings.is_empty(), "{warnings:?}");
    let theirs = Item::of(&fixture("humanoid-creator.resonitepackage"));
    let names = |item: &Item, s: &Bson| -> Vec<String> {
        item.components(s)
            .into_iter()
            .map(|(t, _)| t)
            .filter(|t| !ASSET_TYPES.contains(&t.as_str()))
            .collect()
    };
    let mut wrong = Vec::new();
    // the face mesh: only the viseme driver (its mesh and materials are 022's / 023's)
    let only = |item: &Item, s: &Bson, all: bool| -> Vec<(String, Bson)> {
        item.components(s)
            .into_iter()
            .filter(|(t, _)| !ASSET_TYPES.contains(&t.as_str()))
            .filter(|(t, _)| all || t == "DirectVisemeDriver")
            .map(|(t, c)| (t, c.clone()))
            .collect()
    };
    for (slot, all) in [
        ("Head Proxy", true),
        ("Voice Range Visual", true),
        ("Eye Manager", true),
        ("Model/Body", false),
    ] {
        let their_slot = slot.replace("Model/", "Armature/");
        let (a, b) = (ours.slot(slot), theirs.slot(&their_slot));
        if all {
            assert_eq!(names(&ours, a), names(&theirs, b), "{slot}");
            assert_eq!(a.at("Active").data(), b.at("Active").data(), "{slot}");
        }
        // the same component twice (the voice source assigners): compare them in order
        let (ca, cb) = (only(&ours, a, all), only(&theirs, b, all));
        assert_eq!(ca.len(), cb.len(), "{slot}");
        for ((t, x), (_, y)) in ca.iter().zip(cb.iter()) {
            let (rx, ry) = (component_refs(&ours, x), component_refs(&theirs, y));
            let ry: BTreeMap<String, String> = ry
                .into_iter()
                .map(|(k, v)| (k, v.replace("Avipack Humanoid.glb", "Avipack Humanoid")))
                .collect();
            for (k, want) in &ry {
                let got = rx.get(k).map_or("missing", String::as_str);
                // the creator's sphere and ring texture are assets outside the slots; ours: the sphere on the
                // visual's slot, no texture
                let asset = matches!(
                    (t.as_str(), k.as_str()),
                    ("MeshRenderer", "Mesh") | ("PBS_IntersectMetallic", "EmissiveMap")
                );
                if asset {
                    continue;
                }
                if got != want {
                    wrong.push(format!("{slot}#{t}.{k}: ours {got}, creator {want}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "face links differ:\n{}", wrong.join("\n"));

    // the visual's sphere is on its own slot
    let visual = ours.slot("Voice Range Visual");
    assert_eq!(
        ours.target(ours.component(visual, "MeshRenderer").at("Mesh")),
        "Voice Range Visual#SphereMesh"
    );

    // the eye pivots sit at the eyes, the eye bones under them, keeping their pose
    let imported = Item::of(&fixture("humanoid-import.resonitepackage"));
    for (side, eye) in [("Left", "Eye.L"), ("Right", "Eye.R")] {
        let pivot = format!("{side} Eye Pivot");
        let (a, b) = (ours.slot(&pivot), theirs.slot(&pivot));
        assert!(
            close(&floats(a.at("Position")), &floats(b.at("Position")), 1e-3),
            "{pivot}: {:?} vs {:?}",
            floats(a.at("Position")),
            floats(b.at("Position"))
        );
        let child = a.at("Children").arr()[0].at("Name").data().str().to_owned();
        assert_eq!(child, eye);
        // the pivot is turned like the head, so the eye keeps its rest rotation in the head (the imported model's,
        // before the creator: the creator's pivot was saved turned by the look of the moment)
        let eye_local = floats(ours.slot(eye).at("Rotation"));
        let their_eye = floats(imported.slot(eye).at("Rotation"));
        let ours_in_head = {
            let p = q(&floats(a.at("Rotation")));
            avipack_core::resonite::avatar::math::mul(p, q(&eye_local)).to_vec()
        };
        let d = angle(&ours_in_head, &their_eye);
        assert!(d < 0.5, "{eye} rotation {d} degrees off");
    }
    // the rotation driver looks along the avatar's forward in the pivot's frame
    let driver = ours.component(ours.slot("Eye Manager"), "EyeRotationDriver");
    for e in driver.at("Eyes").data().arr() {
        let forward = floats(e.at("ForwardDirection"));
        let up = floats(e.at("Up"));
        assert!(close(&forward, &[0.0, 0.0, 1.0], 1e-3), "{forward:?}");
        assert!(close(&up, &[0.0, 1.0, 0.0], 1e-3), "{up:?}");
    }
}

/// The face takes the config's keys: per-eye blink keys give an entry per eye, a key a toggle drives is left out
/// of the viseme driver, and a face tracking key gets an `AvatarExpressionDriver` entry (Resonite's names).
#[test]
fn face_follows_the_config() {
    let dir = tempfile::tempdir().unwrap();
    let model = humanoid();
    let mut config = config();
    for k in &mut config.shape_keys {
        if k.key == "Blink" {
            k.key = "LookUp".into();
            k.purpose = ShapeKeyPurpose::Eyelid {
                eyelid: Eyelid::BlinkLeft,
            };
        }
    }
    config.shape_keys.push(ShapeKeyConfig {
        bake: false,
        default_value: 0.0,
        mesh: "Body".into(),
        key: "LookDown".into(),
        purpose: ShapeKeyPurpose::Eyelid {
            eyelid: Eyelid::BlinkRight,
        },
    });
    config.shape_keys.push(ShapeKeyConfig {
        bake: false,
        default_value: 0.0,
        mesh: "Body".into(),
        key: "Smile".into(),
        purpose: ShapeKeyPurpose::Expression {
            expression: FaceExpression::SmileLeft,
        },
    });
    config.shape_keys.push(ShapeKeyConfig {
        bake: false,
        default_value: 0.0,
        mesh: "Body".into(),
        key: "Cheeks".into(),
        purpose: ShapeKeyPurpose::Expression {
            expression: FaceExpression::CheekPuff,
        },
    });
    config.toggles.push(Toggle {
        label: "Open mouth".into(),
        menu: String::new(),
        default_on: false,
        exclusive_group: String::new(),
        options: Vec::new(),
        start_option: 0,
        takeover: None,
        saved: true,
        unity: true,
        resonite: true,
        actions: vec![ToggleAction::ShapeKey {
            mesh: "Body".into(),
            key: "vrc.v_aa".into(),
            off_value: 0.0,
            on_value: 1.0,
            uv_discard: false,
        }],
    });
    let (ours, warnings) = write_with(&model, &derived(&model), &config, dir.path());
    assert!(warnings.is_empty(), "{warnings:?}");
    let body = ours.slot("Model/Body");
    let weight = |i: usize| format!("Body#SkinnedMeshRenderer.BlendShapeWeights[{i}]");
    // vrc.v_aa (index 10) is the toggle's: no viseme drives it
    let visemes = ours.component(body, "DirectVisemeDriver");
    assert_eq!(ours.target(visemes.at("aa")), "null");
    assert_eq!(ours.target(visemes.at("oh")), weight(13));
    assert_eq!(
        ours.target(visemes.at("Source")),
        "Head Proxy#VisemeAnalyzer"
    );
    // blink per eye: LookUp (16) left, LookDown (17) right
    let linear = ours.component(ours.slot("Eye Manager"), "EyeLinearDriver");
    let eyes = linear.at("Eyes").data().arr();
    assert_eq!(eyes.len(), 2);
    for (e, (side, i)) in eyes.iter().zip([("Left", 16), ("Right", 17)]) {
        assert_eq!(e.at("Side").data().str(), side);
        assert_eq!(ours.target(e.at("OpenCloseTarget")), weight(i));
        assert_eq!(num(e.at("ClosedState").data()), 1.0);
    }
    // face tracking: Smile (18) and Cheeks (19)
    let names: Vec<String> = ours.components(body).into_iter().map(|(t, _)| t).collect();
    assert_eq!(
        names,
        [
            "StaticMesh",
            "SkinnedMeshRenderer",
            "DynamicBlendShapeDriver",
            "SimpleAvatarProtection",
            "DirectVisemeDriver",
            "SimpleAwayIndicator",
            "AvatarExpressionDriver"
        ]
    );
    let expressions = ours.component(body, "AvatarExpressionDriver");
    let entries = expressions.at("ExpressionDrivers").data().arr();
    let got: Vec<(String, String)> = entries
        .iter()
        .map(|e| {
            (
                ours.target(e.at("Target")),
                e.at("Expression").data().str().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (weight(18), "SmileLeft".to_owned()),
            (weight(19), "CheekPuff".to_owned())
        ]
    );
    for e in entries {
        assert_eq!(num(e.at("Min").data()), 0.0);
        assert_eq!(num(e.at("Max").data()), 1.0);
        assert_eq!(e.at("EstimateIfNotTracked").data(), &Bson::Bool(false));
    }
    // no face tracking keys, no driver on the other meshes
    assert!(
        ours.components(ours.slot("Model/Hat"))
            .iter()
            .all(|(t, _)| t != "AvatarExpressionDriver")
    );
}

/// Without eye bones and blink keys there is no Eye Manager; without visemes no viseme driver, but the voice stays.
#[test]
fn no_face_keys_no_face_drivers() {
    let dir = tempfile::tempdir().unwrap();
    let model = humanoid();
    let mut d = derived(&model);
    if let Some(a) = d.model.as_mut().and_then(|m| m.armature.as_mut()) {
        a.bones.retain(|b| !b.name.starts_with("Eye"));
    }
    let mut config = config();
    config.shape_keys.clear();
    let (ours, _) = write_with(&model, &d, &config, dir.path());
    assert!(ours.slots.iter().all(|(p, _)| !p.contains("Eye Manager")));
    assert!(ours.slots.iter().all(|(p, _)| !p.contains("Eye Pivot")));
    assert!(
        ours.components(ours.slot("Model/Body"))
            .iter()
            .all(|(t, _)| t != "DirectVisemeDriver")
    );
    let head_proxy: Vec<String> = ours
        .components(ours.slot("Head Proxy"))
        .into_iter()
        .map(|(t, _)| t)
        .collect();
    assert!(head_proxy.contains(&"VisemeAnalyzer".to_owned()));
}

/// The meshes the head's first person override lists (by slot name).
fn first_person(item: &Item) -> BTreeSet<String> {
    let c = item.component(item.slot("Head"), "RenderTransformOverride");
    c.at("SkinnedMeshRenderers")
        .data()
        .arr()
        .iter()
        .map(|r| item.target(r).split('#').next().unwrap().to_owned())
        .collect()
}

/// The Resonite avatar settings (task 040, doc/config/resonite.md): each one changes the written package.
#[test]
fn avatar_settings_change_the_package() {
    let dir = tempfile::tempdir().unwrap();
    let model = humanoid();
    let d = derived(&model);
    let (base, _) = write(&model, &d, dir.path());
    let types = |item: &Item| -> Vec<String> {
        item.slots
            .iter()
            .flat_map(|(_, s)| item.components(s).into_iter().map(|(t, _)| t))
            .collect()
    };

    // first person: by the rule the meshes on the head; the user's choice wins
    let rule = first_person(&base);
    assert!(rule.contains("Glasses") && rule.contains("Hat"), "{rule:?}");
    let mut c = config();
    c.resonite
        .first_person
        .insert("Glasses".into(), FirstPerson::Show);
    c.resonite
        .first_person
        .insert("Body".into(), FirstPerson::Hide);
    let (ours, _) = write_with(&model, &d, &c, dir.path());
    let mut expected = rule.clone();
    expected.remove("Glasses");
    expected.insert("Body".into());
    assert_eq!(first_person(&ours), expected);

    // avatar protection off: on neither the root nor the meshes
    assert!(types(&base).iter().any(|t| t == "SimpleAvatarProtection"));
    let mut c = config();
    c.resonite.avatar_protection = false;
    let (ours, warnings) = write_with(&model, &d, &c, dir.path());
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(types(&ours).iter().all(|t| t != "SimpleAvatarProtection"));
    assert!(types(&ours).iter().any(|t| t == "SimpleAwayIndicator"));

    // a file from before task 141 with "Eyes look around" off: the eyes are set up, the next save drops the field
    assert!(types(&base).iter().any(|t| t == "EyeRotationDriver"));
    let mut old: serde_json::Value = serde_json::from_str(&config().to_json()).unwrap();
    old["resonite"]["eyeLook"] = false.into();
    let read = AvatarConfig::from_json(&old.to_string()).unwrap();
    assert!(!read.to_json().contains("eyeLook"));
    let (ours, _) = write_with(&model, &d, &read, dir.path());
    assert!(types(&ours).iter().any(|t| t == "EyeRotationDriver"));
}

/// What Validation says about each package (task 040): wearable, and which face parts are missing.
#[test]
fn missing_parts_of_the_avatar() {
    use writer::avatar::{Missing, missing};
    let model = humanoid();
    let mut d = derived(&model);
    if let Some(m) = d.model.as_mut() {
        m.meshes = vec![Mesh {
            name: "Body".into(),
            parent: None,
            hidden: false,
            material_slots: Vec::new(),
            shape_keys: Vec::new(),
            uv_layers: Vec::new(),
            vertices: 3,
            triangles: 1,
        }];
    }
    let config = config();
    assert_eq!(missing(&config, None, &d), []);
    // a variant without Body has no visemes and no blink keys
    let mut light = config.clone();
    light.variants.push(Variant {
        name: "Light".into(),
        removed: BTreeSet::from(["Body".to_owned()]),
        toggle_defaults: BTreeMap::new(),
        unity: true,
        resonite: true,
        quest: false,
    });
    assert_eq!(
        missing(&light, Some(&light.variants[0]), &d),
        [Missing::Visemes, Missing::BlinkKeys]
    );
    // no eye bones
    let mut no_eyes = d.clone();
    if let Some(a) = no_eyes.model.as_mut().and_then(|m| m.armature.as_mut()) {
        a.bones.retain(|b| !b.name.starts_with("Eye"));
    }
    assert_eq!(missing(&config, None, &no_eyes), [Missing::EyeBones]);
    // no humanoid: nothing else counts
    let mut flat = d.clone();
    if let Some(a) = flat.model.as_mut().and_then(|m| m.armature.as_mut()) {
        a.bones.retain(|b| b.parent.is_none());
    }
    assert_eq!(missing(&config, None, &flat), [Missing::Humanoid]);
}

/// The `HandPoser` compensation is the bone's rest rotation seen from the poser's finger frame (Z along the
/// finger), whatever way the finger bones' own axes turn. The test humanoid's compensations are half turns (their
/// own inverse), so here every finger bone is turned 120 degrees about its own (1, 1, 1) axis, the children
/// counter-turned so nothing moves (like Dergal's bones, whose worn fingers came out turned by twice the turn when
/// the compensation was read the other way; live test, 2026-12-01).
#[test]
fn hand_poser_frames_run_along_the_fingers() {
    use avipack_core::resonite::avatar::math::{inverse, mul, rotate};
    let dir = tempfile::tempdir().unwrap();
    let mut model = humanoid();
    let turn: Q = [0.5, 0.5, 0.5, 0.5];
    let fingers: Vec<usize> = (0..model.nodes.len())
        .filter(|i| {
            let n = &model.nodes[*i].name;
            ["Thumb", "Index", "Middle", "Ring", "Little"]
                .iter()
                .any(|f| n.starts_with(f))
        })
        .collect();
    for &i in &fingers {
        model.nodes[i].rotation = mul(model.nodes[i].rotation, turn);
        for c in model.nodes[i].children.clone() {
            let node = &mut model.nodes[c];
            node.translation = rotate(inverse(turn), node.translation);
            node.rotation = mul(inverse(turn), node.rotation);
        }
    }
    let (ours, _) = write(&model, &derived(&model), dir.path());
    // root-space rest pose of a slot
    let pose = |suffix: &str| -> Pose {
        let (path, _) = ours
            .slots
            .iter()
            .find(|(p, _)| p.ends_with(&format!("/{suffix}")))
            .unwrap();
        let mut acc = String::new();
        let mut pose = Pose::IDENTITY;
        for part in path.split('/').filter(|p| !p.is_empty()) {
            acc = format!("{acc}/{part}");
            let s = &ours.slots.iter().find(|(p, _)| *p == acc).unwrap().1;
            let v = floats(s.at("Position"));
            pose = pose.then(Pose {
                position: [v[0], v[1], v[2]],
                rotation: q(&floats(s.at("Rotation"))),
            });
        }
        pose
    };
    let mut checked = 0;
    for side in ["L", "R"] {
        let poser = ours.component(ours.slot(&format!("Hand.{side}")), "HandPoser");
        for (f, name) in [
            ("Thumb", "Thumb"),
            ("Index", "Index"),
            ("Middle", "Middle"),
            ("Ring", "Ring"),
            ("Pinky", "Little"),
        ] {
            // the phalanges the humanoid has, first to last (the thumb's are metacarpal, proximal, distal)
            let phalanges: &[&str] = if f == "Thumb" {
                &["Metacarpal", "Proximal", "Distal"]
            } else {
                &["Proximal", "Intermediate", "Distal"]
            };
            for (k, ph) in phalanges.iter().enumerate() {
                let bone = format!("{name}{}.{side}", k + 1);
                let p = pose(&bone);
                let along = if k + 1 < phalanges.len() {
                    let next = pose(&format!("{name}{}.{side}", k + 2));
                    [
                        next.position[0] - p.position[0],
                        next.position[1] - p.position[1],
                        next.position[2] - p.position[2],
                    ]
                } else {
                    let prev = pose(&format!("{name}{}.{side}", k));
                    [
                        p.position[0] - prev.position[0],
                        p.position[1] - prev.position[1],
                        p.position[2] - prev.position[2],
                    ]
                };
                let len = (along[0].powi(2) + along[1].powi(2) + along[2].powi(2)).sqrt();
                let comp = q(&floats(poser.at(f).at(ph).at("CoordinateCompensation")));
                // the poser's frame: bone rotation = frame * compensation
                let frame = mul(p.rotation, inverse(comp));
                let z = rotate(frame, [0.0, 0.0, 1.0]);
                let cos = (z[0] * along[0] + z[1] * along[1] + z[2] * along[2]) / len;
                assert!(cos > 0.999, "{bone} {f}.{ph}: Z {z:?} vs along {along:?}");
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 30);
}

/// The project's side of the live comparison (doc/resonite_link.md): the whole avatar setup, the standard and the
/// custom spaces have a Resonite type for every value.
#[test]
fn every_value_of_the_expected_avatar_has_a_type() {
    let model = humanoid();
    let derived = derived(&model);
    let repack = Repack::default();
    for config in [config(), config_with_every_variable()] {
        let k = avipack_core::resonite::expected::expected(
            &model,
            &config,
            None,
            writer::Sources {
                derived: &derived,
                repack: &repack,
            },
        )
        .unwrap();
        let untyped: Vec<String> = k
            .entries()
            .into_iter()
            .filter(|(_, t)| t.ty.is_none())
            .map(|(key, t)| format!("{key} = {:?}", t.value))
            .collect();
        assert!(untyped.is_empty(), "{untyped:#?}");
        // references point into the tree, by key
        assert!(
            k.entries().iter().all(|(_, t)| !matches!(
                t.value,
                avipack_core::resonite::expected::Val::Dangling(_)
            ))
        );
    }
}
