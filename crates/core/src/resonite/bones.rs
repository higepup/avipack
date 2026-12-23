//! Dynamic bones (task 023; doc/mapping.md, physbones): one `DynamicBoneChain` per PhysBone chain on its root
//! bone, `Bones` the bones below it in depth-first order (ignored bones and what is below them left out), and
//! `DynamicBoneSphereCollider`s for the colliders the chains use.
//!
//! - a chain with `resonite_per_child` gives one chain per child of its root instead (task 076, [`chain_roots`])
//! - a chain root without bones below it (a single breast bone) gets its chain on the root's parent bone with the
//!   root as its only bone, so the root itself can move
//! - each value is taken at the chain start of its PhysBone curve; the Radius curve becomes the bones'
//!   `RadiusModifier` by depth ([`bone_values`]), unless the chain's own `bones` set them (task 113)
//! - colliders sit on their bone, or on a child slot named after the collider at its offset; a capsule becomes
//!   spheres spaced about one radius apart along its Y axis; a plane is dropped (warning)

use std::collections::BTreeMap;

use super::bson::Value;
use super::record::SlotId;
use super::{Built, codes, warning};
use crate::config::{
    AvatarConfig, ColliderShape, ColliderSphere, DynamicBoneSettings, PbCurveField, PhysBoneChain,
    PhysBoneCollider, PhysBoneSettings,
};
use crate::derived::{DerivedData, Severity, Subject, Warning};

/// `Gravity = (0, -gravity * GRAVITY_SCALE, 0)`: PhysBone gravity 1 is a full earth gravity (a starting value,
/// tune by testing).
pub const GRAVITY_SCALE: f32 = 9.81;

/// Resonite's chain values worked out from the PhysBone settings (doc/mapping.md formulas); a chain's own
/// [`DynamicBoneSettings`] replace them (task 110, [`chain_settings`]). Resonite has no curves: each value is
/// multiplied by its curve at the chain start (task 113); the Radius curve goes into the bones' radius modifiers
/// instead ([`bone_values`]).
pub fn mapped(s: &PhysBoneSettings) -> DynamicBoneSettings {
    let c = |v: f32| v.clamp(0.0, 1.0);
    let start = |f: PbCurveField, v: f32| v * s.curves.at(f, 0.0);
    let spring = c(start(PbCurveField::Spring, s.spring));
    DynamicBoneSettings {
        inertia: spring * 0.4,
        damping: (1.0 - spring) * 10.0,
        elasticity: c(start(PbCurveField::Pull, s.pull)) * 200.0,
        stiffness: c(start(PbCurveField::Stiffness, s.stiffness)),
        // 0 - x, not -x: no -0 shown for no gravity
        gravity: [
            0.0,
            0.0 - c(start(PbCurveField::Gravity, s.gravity)) * GRAVITY_SCALE,
            0.0,
        ],
        use_user_gravity_direction: false,
        base_bone_radius: s.radius.max(0.0),
        max_stretch_ratio: 1.0 + start(PbCurveField::MaxStretch, s.max_stretch).max(0.0),
        is_grabbable: s.allow_grabbing,
        collide_with_own_body: s.allow_self_collision,
        ..DynamicBoneSettings::default()
    }
}

/// The values a chain is written with in Resonite: its own, else mapped from its PhysBone settings.
pub fn chain_settings(chain: &PhysBoneChain) -> DynamicBoneSettings {
    chain
        .dynamic_bone_used()
        .cloned()
        .unwrap_or_else(|| mapped(&chain.settings))
}

/// One bone's `RadiusModifier` and `Collide` in a chain: the chain's own (`dynamicBone.bones`) while it has them,
/// else the Radius curve at `t` (the bone's depth below the chain root / the deepest depth) and true.
pub fn bone_values(chain: &PhysBoneChain, name: &str, t: f32) -> (f32, bool) {
    match chain.dynamic_bone_used().and_then(|d| d.bones.get(name)) {
        Some(b) => (b.radius_modifier, b.collide),
        None => (chain.settings.curves.at(PbCurveField::Radius, t), true),
    }
}

/// The spheres a collider is in Resonite, worked out from its shape: one for a sphere, a row along Y for a capsule
/// ([`capsule_centres`]), none for a plane.
pub fn mapped_spheres(c: &PhysBoneCollider) -> Vec<ColliderSphere> {
    let (centres, radius) = match c.shape {
        ColliderShape::Sphere { radius } => (vec![0.0], radius),
        ColliderShape::Capsule { radius, height } => (capsule_centres(radius, height), radius),
        ColliderShape::Plane => (Vec::new(), 0.0),
    };
    centres
        .into_iter()
        .map(|y| ColliderSphere {
            radius: radius.max(0.0),
            offset: [c.offset[0], c.offset[1] + y, c.offset[2]],
        })
        .collect()
}

/// The spheres a collider is written with in Resonite: its own, else mapped from its shape.
pub fn collider_spheres(c: &PhysBoneCollider) -> Vec<ColliderSphere> {
    c.spheres_used()
        .cloned()
        .unwrap_or_else(|| mapped_spheres(c))
}

/// Whether a collider's shape maps exactly to Resonite (a sphere): no override is offered otherwise.
pub fn maps_exactly(c: &PhysBoneCollider) -> bool {
    matches!(c.shape, ColliderShape::Sphere { .. })
}

/// Adds every chain the config builds ([`AvatarConfig::built_chains`]) whose root bone the package has; returns
/// the warnings.
pub fn add(built: &mut Built, config: &AvatarConfig, derived: &DerivedData) -> Vec<Warning> {
    let mut warnings = Vec::new();
    // bone slot -> its parent bone slot, and its child bone slots
    let bone_slots: BTreeMap<SlotId, String> =
        built.bones.iter().map(|(n, s)| (*s, n.clone())).collect();
    let mut parent: BTreeMap<SlotId, SlotId> = BTreeMap::new();
    for s in bone_slots.keys() {
        for c in built.builder.tree.children(*s) {
            if bone_slots.contains_key(&c) {
                parent.insert(c, *s);
            }
        }
    }
    let children = |name: &str| -> Vec<String> {
        built.bones.get(name).map_or_else(Vec::new, |s| {
            built
                .builder
                .tree
                .children(*s)
                .into_iter()
                .filter_map(|c| bone_slots.get(&c).cloned())
                .collect()
        })
    };
    // (PhysBone chain, root bone of one Resonite chain)
    let chains: Vec<(&PhysBoneChain, String)> = config
        .built_chains(derived)
        .into_iter()
        .flat_map(|c| chain_roots(c, children).into_iter().map(move |r| (c, r)))
        .collect();
    let mut colliders: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (chain, root_bone) in chains {
        let Some(&root) = built.bones.get(&root_bone) else {
            warnings.push(warning(
                Severity::Warning,
                codes::BONE_MISSING,
                &[("bone", &root_bone)],
                Some(Subject::Bone {
                    name: root_bone.clone(),
                }),
            ));
            continue;
        };
        let mut bones = Vec::new();
        below(built, &bone_slots, root, chain, &mut bones);
        // the depth of each bone below the root (the root on its parent alone: 0)
        let depth = |mut s: SlotId| {
            let mut d = 0u32;
            while s != root {
                match parent.get(&s) {
                    Some(p) => {
                        s = *p;
                        d += 1;
                    }
                    None => break,
                }
            }
            d
        };
        let (host, bones) = if bones.is_empty() {
            match parent.get(&root) {
                Some(p) => (*p, vec![root]),
                None => {
                    warnings.push(warning(
                        Severity::Warning,
                        codes::CHAIN_EMPTY,
                        &[("bone", &root_bone)],
                        Some(Subject::Bone {
                            name: root_bone.clone(),
                        }),
                    ));
                    continue;
                }
            }
        } else {
            (root, bones)
        };
        let mut statics = Vec::new();
        for name in &chain.colliders {
            if let Some(ids) = colliders.get(name) {
                statics.extend(ids.iter().cloned());
                continue;
            }
            let ids = collider(built, config, name, &mut warnings);
            statics.extend(ids.iter().cloned());
            colliders.insert(name.clone(), ids);
        }
        let depths: Vec<u32> = bones.iter().map(|b| depth(*b)).collect();
        let deepest = depths.iter().copied().max().unwrap_or(0);
        let per_bone: Vec<(SlotId, f32, bool)> = bones
            .iter()
            .zip(&depths)
            .map(|(b, d)| {
                let t = if deepest == 0 {
                    0.0
                } else {
                    *d as f32 / deepest as f32
                };
                let (radius, collide) = bone_values(chain, &bone_slots[b], t);
                (*b, radius, collide)
            })
            .collect();
        write_chain(built, host, &per_bone, &chain_settings(chain), &statics);
    }
    warnings
}

/// The root bones of the Resonite chains one PhysBone chain gives: its root, or with
/// [`PhysBoneChain::resonite_per_child`] each child of the root that is not ignored and has child bones of its own
/// (a child with none gets no chain; the root itself when no child is left). `children` lists a bone's child bones,
/// in order.
pub fn chain_roots(chain: &PhysBoneChain, children: impl Fn(&str) -> Vec<String>) -> Vec<String> {
    if chain.resonite_per_child {
        let kids: Vec<String> = children(&chain.root_bone)
            .into_iter()
            .filter(|c| !chain.ignored_bones.contains(c))
            .filter(|c| children(c).iter().any(|g| !chain.ignored_bones.contains(g)))
            .collect();
        if !kids.is_empty() {
            return kids;
        }
    }
    vec![chain.root_bone.clone()]
}

/// The bones below `slot` in depth-first order, ignored ones and their children left out.
fn below(
    built: &Built,
    bone_slots: &BTreeMap<SlotId, String>,
    slot: SlotId,
    chain: &PhysBoneChain,
    out: &mut Vec<SlotId>,
) {
    for c in built.builder.tree.children(slot) {
        let Some(name) = bone_slots.get(&c) else {
            continue;
        };
        if chain.ignored_bones.iter().any(|i| i == name) {
            continue;
        }
        out.push(c);
        below(built, bone_slots, c, chain, out);
    }
}

/// Where the spheres standing for a capsule sit along its Y axis (Resonite's dynamic bones have only sphere
/// colliders): from end cap centre to end cap centre (`height` counts the caps), at most one radius apart; one sphere
/// in the middle for a capsule no longer than its width. Shared with the PhysBones preview (task 081).
pub fn capsule_centres(radius: f32, height: f32) -> Vec<f32> {
    let half = (height / 2.0 - radius).max(0.0);
    let n = if radius > 0.0 {
        (2.0 * half / radius).ceil() as usize + 1
    } else {
        1
    };
    (0..n)
        .map(|i| {
            if n == 1 {
                0.0
            } else {
                -half + 2.0 * half * i as f32 / (n - 1) as f32
            }
        })
        .collect()
}

/// One sphere of a project's collider in the built tree.
#[derive(Debug, Clone, PartialEq)]
pub struct BuiltSphere {
    /// The collider's name in the config.
    pub collider: String,
    /// Which of its spheres ([`collider_spheres`]), of how many.
    pub sphere: usize,
    pub of: usize,
    /// The bone's slot.
    pub bone: SlotId,
    /// The `DynamicBoneSphereCollider`'s ID.
    pub component: String,
}

/// A named collider's sphere components (none for a plane or an unknown name, with a warning).
fn collider(
    built: &mut Built,
    config: &AvatarConfig,
    name: &str,
    warnings: &mut Vec<Warning>,
) -> Vec<String> {
    let Some(c) = config.physbones.colliders.iter().find(|c| c.name == name) else {
        warnings.push(warning(
            Severity::Warning,
            codes::COLLIDER_MISSING,
            &[("collider", name)],
            None,
        ));
        return Vec::new();
    };
    let Some(&bone) = built.bones.get(&c.bone) else {
        warnings.push(warning(
            Severity::Warning,
            codes::BONE_MISSING,
            &[("bone", &c.bone)],
            Some(Subject::Bone {
                name: c.bone.clone(),
            }),
        ));
        return Vec::new();
    };
    // a plane has no spheres unless the user placed some (task 110)
    if c.spheres_used().is_none() && matches!(c.shape, ColliderShape::Plane) {
        warnings.push(warning(
            Severity::Warning,
            codes::COLLIDER_PLANE,
            &[("collider", name)],
            Some(Subject::Bone {
                name: c.bone.clone(),
            }),
        ));
        return Vec::new();
    }
    let spheres = collider_spheres(c);
    let tree = &mut built.builder.tree;
    let mut ids = Vec::new();
    let several = spheres.len() > 1;
    let mut placed = Vec::new();
    for (i, sphere) in spheres.iter().enumerate() {
        let (pos, radius) = (sphere.offset, sphere.radius);
        let slot = if pos == [0.0; 3] {
            bone
        } else {
            let label = if several {
                format!("{name} {}", i + 1)
            } else {
                name.to_owned()
            };
            let s = tree.add_slot(bone, &label);
            tree.set_transform(s, pos, [0.0, 0.0, 0.0, 1.0], [1.0; 3]);
            s
        };
        let mut b = tree.component(slot, "DynamicBoneSphereCollider");
        b.value("Radius", radius.max(0.0));
        let id = b.finish().id;
        placed.push(BuiltSphere {
            collider: name.to_owned(),
            sphere: i,
            of: spheres.len(),
            bone,
            component: id.clone(),
        });
        ids.push(id);
    }
    built.colliders.extend(placed);
    ids
}

fn write_chain(
    built: &mut Built,
    host: SlotId,
    bones: &[(SlotId, f32, bool)],
    v: &DynamicBoneSettings,
    statics: &[String],
) {
    let tree = &mut built.builder.tree;
    let elements: Vec<Vec<(&str, Value)>> = bones
        .iter()
        .map(|(b, radius, collide)| {
            let (pos, rot, _) = tree.transform(*b);
            let f = tree.fields(*b);
            vec![
                ("BoneSlot", Value::str(f.id.as_str())),
                ("OrigPosition", Value::floats(&pos)),
                ("OrigRotation", Value::floats(&rot)),
                ("RadiusModifier", Value::float(*radius)),
                ("GrabOverride", Value::Null),
                ("Collide", Value::Bool(*collide)),
                // the chain moves a bone only through these drives on its Position / Rotation: Resonite does
                // not link them by itself (a chain with them null hangs still, checked 2026-11-30)
                ("_posDrive", Value::reference(Some(f.position.as_str()))),
                ("_rotDrive", Value::reference(Some(f.rotation.as_str()))),
            ]
        })
        .collect();
    let space = || {
        vec![
            ("LocalSpace", Value::Null),
            ("UseParentSpace", Value::Bool(false)),
            ("Default", Value::str("WorldRoot")),
            ("OverrideRootSpace", Value::Null),
        ]
    };
    let mut c = tree.component(host, "DynamicBoneChain");
    c.value("Inertia", v.inertia)
        .value("InertiaForce", v.inertia_force)
        .value("Damping", v.damping)
        .value("Elasticity", v.elasticity)
        .value("Stiffness", v.stiffness)
        .value("SimulateTerminalBones", v.simulate_terminal_bones)
        .value("BaseBoneRadius", v.base_bone_radius)
        .value("DynamicPlayerCollision", v.dynamic_player_collision)
        .value("CollideWithOwnBody", v.collide_with_own_body)
        .value("HandCollisionVibration", "None")
        .value("CollideWithHead", v.collide_with_head)
        .value("CollideWithBody", v.collide_with_body)
        .value("CollideWithLeftHand", v.collide_with_left_hand)
        .value("CollideWithRightHand", v.collide_with_right_hand)
        .value("Gravity", Value::floats(&v.gravity))
        .sync_object("GravitySpace", space())
        .value("UseUserGravityDirection", v.use_user_gravity_direction)
        .value("LocalForce", Value::floats(&v.local_force))
        .value("GlobalStretch", v.global_stretch)
        .value("MaxStretchRatio", v.max_stretch_ratio)
        .value("CurrentStretchRatio", Value::Null)
        .value("StretchRestoreSpeed", v.stretch_restore_speed)
        .value("UseLocalUserSpace", true)
        .sync_object("SimulationSpace", space())
        .list(
            "StaticColliders",
            statics.iter().map(|s| Value::str(s.as_str())).collect(),
        )
        .non_persistent("VisualizeColliders")
        .non_persistent("VisualizeBones")
        .value("IsGrabbable", v.is_grabbable)
        .value("ActiveUserRootOnly", false)
        .value("AllowSteal", v.allow_steal)
        .value("GrabPriority", 0)
        .value("IgnoreGrabOnFirstBone", v.ignore_grab_on_first_bone)
        .value("GrabRadiusTolerance", v.grab_radius_tolerance)
        .value("GrabReleaseDistance", v.grab_release_distance)
        .value("GrabSlipping", v.grab_slipping)
        .value("GrabTerminalBones", v.grab_terminal_bones)
        .value("GrabVibration", "None")
        .value("IgnoreOwnLeftHand", false)
        .value("IgnoreOwnRightHand", false)
        .reference("EffectorTarget", None)
        .value("EffectorBoneIndex", 0)
        .value("EffectorBoneOffset", Value::floats(&[0.0, 0.0, 0.0]))
        .reference("_activeGrabber", None);
    c.sync_list("Bones", elements);
    c.finish();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PhysBoneCollider;
    use crate::resonite::PackageBuilder;
    use crate::resonite::bson::Doc;

    /// Hips > Front > (HairA > HairA1 > HairA2, HairB > HairB1, HairC, Skip > Skip1); a Ball collider on Hips;
    /// one chain on Front with Skip left out.
    fn sample(per_child: bool) -> (Built, AvatarConfig) {
        let mut builder = PackageBuilder::new("Avatar");
        let model = builder.tree.add_slot(builder.tree.root(), "Model");
        let mut bones = BTreeMap::new();
        let mut add = |b: &mut PackageBuilder, parent: SlotId, name: &str| {
            let s = b.tree.add_slot(parent, name);
            bones.insert(name.to_owned(), s);
            s
        };
        let hips = add(&mut builder, model, "Hips");
        let front = add(&mut builder, hips, "Front");
        let a = add(&mut builder, front, "HairA");
        let a1 = add(&mut builder, a, "HairA1");
        add(&mut builder, a1, "HairA2");
        let b = add(&mut builder, front, "HairB");
        add(&mut builder, b, "HairB1");
        add(&mut builder, front, "HairC");
        let skip = add(&mut builder, front, "Skip");
        add(&mut builder, skip, "Skip1");
        let built = Built {
            builder,
            model,
            bones,
            meshes: Vec::new(),
            materials: BTreeMap::new(),
            material_slots: BTreeMap::new(),
            warnings: Vec::new(),
            menu_items: 0,
            menu_color: None,
            menu: None,
            avatar: None,
            colliders: Vec::new(),
        };
        let mut config = AvatarConfig::default();
        config.physbones.colliders = vec![PhysBoneCollider {
            name: "Ball".into(),
            bone: "Hips".into(),
            shape: ColliderShape::Sphere { radius: 0.1 },
            offset: [0.0; 3],
            resonite_spheres: None,
            resonite_spheres_off: false,
        }];
        config.physbones.chains = vec![PhysBoneChain {
            root_bone: "Front".into(),
            ignored_bones: vec!["Skip".into()],
            kind: Default::default(),
            origin: Default::default(),
            settings: PhysBoneSettings {
                pull: 0.5,
                ..Default::default()
            },
            colliders: vec!["Ball".into()],
            resonite_per_child: per_child,
            dynamic_bone: None,
            dynamic_bone_off: false,
        }];
        (built, config)
    }

    fn data<'a>(d: &'a Doc, key: &str) -> &'a Value {
        match d.get(key) {
            Some(Value::Document(m)) => m.get("Data").expect("Data"),
            other => panic!("{key}: {other:?}"),
        }
    }

    fn arr(v: &Value) -> &[Value] {
        match v {
            Value::Array(a) => a,
            other => panic!("not an array: {other:?}"),
        }
    }

    fn doc(v: &Value) -> &Doc {
        match v {
            Value::Document(d) => d,
            other => panic!("not a document: {other:?}"),
        }
    }

    fn string(v: &Value) -> &str {
        match v {
            Value::String(s) => s,
            other => panic!("not a string: {other:?}"),
        }
    }

    /// One written chain: host slot name, bone slot names, static collider count, elasticity.
    type Written = (String, Vec<String>, usize, f64);

    /// Every `DynamicBoneChain` in the tree, slots depth first.
    fn chains(built: &Built) -> Vec<Written> {
        let tree = &built.builder.tree;
        let name_of: BTreeMap<String, String> = built
            .bones
            .iter()
            .map(|(n, s)| (tree.fields(*s).id.clone(), n.clone()))
            .collect();
        let types = tree.types().to_vec();
        let mut out = Vec::new();
        let mut stack = vec![doc(tree.to_doc().get("Object").unwrap()).clone()];
        while let Some(slot) = stack.pop() {
            let name = string(data(&slot, "Name")).to_owned();
            for c in arr(data(&slot, "Components")) {
                let c = doc(c);
                let Some(Value::Int32(ty)) = c.get("Type") else {
                    panic!("type");
                };
                if !types[*ty as usize].ends_with(".DynamicBoneChain") {
                    continue;
                }
                let d = doc(c.get("Data").unwrap());
                let bones = arr(data(d, "Bones"))
                    .iter()
                    .map(|e| name_of[string(data(doc(e), "BoneSlot"))].clone())
                    .collect();
                let statics = arr(data(d, "StaticColliders")).len();
                let Value::Double(el) = data(d, "Elasticity") else {
                    panic!("elasticity");
                };
                out.push((name.clone(), bones, statics, *el));
            }
            let kids: Vec<Doc> = arr(slot.get("Children").expect("Children"))
                .iter()
                .map(|c| doc(c).clone())
                .collect();
            stack.extend(kids.into_iter().rev());
        }
        out
    }

    /// Every written bone of every chain: bone name, `RadiusModifier`, `Collide`, in chain order.
    fn bone_values_written(built: &Built) -> Vec<(String, f64, bool)> {
        let tree = &built.builder.tree;
        let name_of: BTreeMap<String, String> = built
            .bones
            .iter()
            .map(|(n, s)| (tree.fields(*s).id.clone(), n.clone()))
            .collect();
        let types = tree.types().to_vec();
        let mut out = Vec::new();
        let mut stack = vec![doc(tree.to_doc().get("Object").unwrap()).clone()];
        while let Some(slot) = stack.pop() {
            for c in arr(data(&slot, "Components")) {
                let c = doc(c);
                let Some(Value::Int32(ty)) = c.get("Type") else {
                    panic!("type");
                };
                if !types[*ty as usize].ends_with(".DynamicBoneChain") {
                    continue;
                }
                let d = doc(c.get("Data").unwrap());
                for e in arr(data(d, "Bones")) {
                    let e = doc(e);
                    let Value::Double(r) = data(e, "RadiusModifier") else {
                        panic!("radius modifier");
                    };
                    let Value::Bool(collide) = data(e, "Collide") else {
                        panic!("collide");
                    };
                    out.push((name_of[string(data(e, "BoneSlot"))].clone(), *r, *collide));
                }
            }
            let kids: Vec<Doc> = arr(slot.get("Children").expect("Children"))
                .iter()
                .map(|c| doc(c).clone())
                .collect();
            stack.extend(kids.into_iter().rev());
        }
        out
    }

    /// Task 113: a curve's value at the chain start multiplies the mapped value.
    #[test]
    fn mapped_values_take_the_curve_at_the_chain_start() {
        use crate::config::PbCurve;
        let mut s = PhysBoneSettings {
            pull: 0.5,
            ..PhysBoneSettings::default()
        };
        let plain = mapped(&s);
        s.curves.pull = Some(PbCurve::of(&[(0.0, 0.5), (1.0, 1.0)]));
        // the radius curve goes into the bones, not the base radius
        s.curves.radius = Some(PbCurve::of(&[(0.0, 0.2), (1.0, 1.0)]));
        let d = mapped(&s);
        assert!((d.elasticity - plain.elasticity / 2.0).abs() < 1e-4);
        assert_eq!(d.base_bone_radius, plain.base_bone_radius);
        // switched off: not used
        s.curves.pull.as_mut().unwrap().off = true;
        assert_eq!(mapped(&s).elasticity, plain.elasticity);
    }

    /// Task 113: the Radius curve gives each bone's radius modifier by its depth below the root (depth / deepest
    /// depth); per child, each chain's root counts as depth 0.
    #[test]
    fn the_radius_curve_rises_along_the_chain() {
        use crate::config::PbCurve;
        let (mut built, mut config) = sample(false);
        config.physbones.chains[0].settings.curves.radius =
            Some(PbCurve::of(&[(0.0, 0.0), (1.0, 1.0)]));
        add(&mut built, &config, &DerivedData::default());
        let got: Vec<(String, f64)> = bone_values_written(&built)
            .into_iter()
            .map(|(n, r, c)| {
                assert!(c);
                (n, (r * 1000.0).round() / 1000.0)
            })
            .collect();
        assert_eq!(
            got,
            [
                ("HairA".to_owned(), 0.333),
                ("HairA1".to_owned(), 0.667),
                ("HairA2".to_owned(), 1.0),
                ("HairB".to_owned(), 0.333),
                ("HairB1".to_owned(), 0.667),
                ("HairC".to_owned(), 0.333),
            ]
        );
        let (mut built, mut config) = sample(true);
        config.physbones.chains[0].settings.curves.radius =
            Some(PbCurve::of(&[(0.0, 0.0), (1.0, 1.0)]));
        add(&mut built, &config, &DerivedData::default());
        let mut got: Vec<(String, f64)> = bone_values_written(&built)
            .into_iter()
            .map(|(n, r, _)| (n, (r * 1000.0).round() / 1000.0))
            .collect();
        got.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            got,
            [
                ("HairA1".to_owned(), 0.5),
                ("HairA2".to_owned(), 1.0),
                ("HairB1".to_owned(), 1.0),
            ]
        );
        // without a curve: 1 everywhere
        let (mut built, config) = sample(false);
        add(&mut built, &config, &DerivedData::default());
        assert!(
            bone_values_written(&built)
                .iter()
                .all(|(_, r, c)| *r == 1.0 && *c)
        );
    }

    /// Task 113: the chain's own `bones` set a bone's radius modifier and collide, over the Radius curve; switched
    /// off, the curve again.
    #[test]
    fn a_chains_own_bones_override_the_curve() {
        use crate::config::{DynamicBoneBone, PbCurve};
        let (mut built, mut config) = sample(false);
        let chain = &mut config.physbones.chains[0];
        chain.settings.curves.radius = Some(PbCurve::of(&[(0.0, 0.0), (1.0, 1.0)]));
        let mut own = DynamicBoneSettings::default();
        own.bones.insert(
            "HairA1".into(),
            DynamicBoneBone {
                radius_modifier: 2.5,
                collide: false,
            },
        );
        chain.dynamic_bone = Some(own);
        add(&mut built, &config, &DerivedData::default());
        let got = bone_values_written(&built);
        let a1 = got.iter().find(|b| b.0 == "HairA1").unwrap();
        assert_eq!((a1.1, a1.2), (2.5, false));
        // the others follow the curve
        let a2 = got.iter().find(|b| b.0 == "HairA2").unwrap();
        assert_eq!((a2.1, a2.2), (1.0, true));
        let (mut built, mut config2) = (sample(false).0, config.clone());
        config2.physbones.chains[0].dynamic_bone_off = true;
        add(&mut built, &config2, &DerivedData::default());
        let a1 = bone_values_written(&built)
            .into_iter()
            .find(|b| b.0 == "HairA1")
            .unwrap();
        assert!((a1.1 - 2.0 / 3.0).abs() < 1e-4 && a1.2);
    }

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn one_chain_on_the_root_without_the_flag() {
        let (mut built, config) = sample(false);
        let warnings = add(&mut built, &config, &DerivedData::default());
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            chains(&built),
            [(
                "Front".to_owned(),
                names(&["HairA", "HairA1", "HairA2", "HairB", "HairB1", "HairC"]),
                1,
                100.0
            )]
        );
    }

    #[test]
    fn one_chain_per_child_with_the_flag() {
        let (mut built, config) = sample(true);
        let warnings = add(&mut built, &config, &DerivedData::default());
        assert!(warnings.is_empty(), "{warnings:?}");
        let mut got = chains(&built);
        got.sort_by(|a, b| a.1.cmp(&b.1));
        // Skip is left out; HairC has no bones below it, so it gets no chain; every chain has the settings and the
        // collider
        assert_eq!(
            got,
            [
                ("HairA".to_owned(), names(&["HairA1", "HairA2"]), 1, 100.0),
                ("HairB".to_owned(), names(&["HairB1"]), 1, 100.0),
            ]
        );
        // the collider is written once and shared
        assert_eq!(built.builder.tree.component_count(built.bones["Hips"]), 1);
    }

    /// Task 110: a chain's own Resonite values replace the mapped ones; a collider's own spheres replace the
    /// mapped ones, a plane with spheres included.
    #[test]
    fn a_chains_and_colliders_own_resonite_values_are_written() {
        use crate::config::{ColliderShape, ColliderSphere, DynamicBoneSettings};
        let (mut built, mut config) = sample(false);
        config.physbones.chains[0].dynamic_bone = Some(DynamicBoneSettings {
            elasticity: 42.0,
            ..DynamicBoneSettings::default()
        });
        config.physbones.colliders[0].shape = ColliderShape::Plane;
        config.physbones.colliders[0].resonite_spheres = Some(vec![
            ColliderSphere {
                radius: 0.1,
                offset: [0.0; 3],
            },
            ColliderSphere {
                radius: 0.1,
                offset: [0.0, 0.2, 0.0],
            },
        ]);
        let warnings = add(&mut built, &config, &DerivedData::default());
        assert!(warnings.is_empty(), "no plane warning: {warnings:?}");
        let got = chains(&built);
        assert_eq!(got[0].3, 42.0);
        assert_eq!(got[0].2, 2, "both spheres");
        // switched off: kept in the config, the mapped values written
        let (mut built, mut config) = sample(false);
        config.physbones.chains[0].dynamic_bone = Some(DynamicBoneSettings {
            elasticity: 42.0,
            ..DynamicBoneSettings::default()
        });
        config.physbones.chains[0].dynamic_bone_off = true;
        add(&mut built, &config, &DerivedData::default());
        assert_eq!(
            chains(&built)[0].3,
            f64::from(mapped(&config.physbones.chains[0].settings).elasticity)
        );
        // mapped without them
        let (mut built, config) = sample(false);
        add(&mut built, &config, &DerivedData::default());
        assert_eq!(
            chains(&built)[0].3,
            f64::from(mapped(&config.physbones.chains[0].settings).elasticity)
        );
    }

    #[test]
    fn mapped_values_follow_the_formulas() {
        let s = PhysBoneSettings {
            pull: 0.35,
            spring: 0.2,
            gravity: 0.1,
            radius: 0.02,
            ..PhysBoneSettings::default()
        };
        let d = mapped(&s);
        assert!((d.elasticity - 70.0).abs() < 1e-4);
        assert!((d.damping - 8.0).abs() < 1e-4);
        assert!((d.inertia - 0.08).abs() < 1e-4);
        assert!((d.gravity[1] + 0.981).abs() < 1e-4);
        assert!(!d.use_user_gravity_direction);
        assert_eq!(d.base_bone_radius, 0.02);
    }

    #[test]
    fn chain_roots_split_only_with_the_flag() {
        let (_, config) = sample(true);
        let mut chain = config.physbones.chains[0].clone();
        let kids = |b: &str| match b {
            "Front" => names(&["HairA", "Skip", "HairC"]),
            "HairA" => names(&["HairA1"]),
            _ => vec![],
        };
        // Skip is ignored, HairC has no child bones: neither gets a chain
        assert_eq!(chain_roots(&chain, kids), ["HairA"]);
        // nothing left to split: the root itself
        assert_eq!(chain_roots(&chain, |_| names(&["Skip"])), ["Front"]);
        chain.resonite_per_child = false;
        assert_eq!(chain_roots(&chain, kids), ["Front"]);
    }
}
