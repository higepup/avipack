//! Dynamic bones (task 023; doc/mapping.md, physbones): one `DynamicBoneChain` per PhysBone chain on its root
//! bone, `Bones` the bones below it in depth-first order (ignored bones and what is below them left out), and
//! `DynamicBoneSphereCollider`s for the colliders the chains use.
//!
//! - a chain root without bones below it (a single breast bone) gets its chain on the root's parent bone with the
//!   root as its only bone, so the root itself can move
//! - colliders sit on their bone, or on a child slot named after the collider at its offset; a capsule becomes
//!   spheres spaced about one radius apart along its Y axis; a plane is dropped (warning)

use std::collections::BTreeMap;

use super::bson::Value;
use super::record::SlotId;
use super::{Built, codes, warning};
use crate::config::{AvatarConfig, ColliderShape, PhysBoneChain, PhysBoneSettings};
use crate::derived::{DerivedData, Severity, Subject, Warning};

/// `Gravity = (0, -gravity * GRAVITY_SCALE, 0)`: PhysBone gravity 1 is a full earth gravity (a starting value,
/// tune by testing).
pub const GRAVITY_SCALE: f32 = 9.81;

/// The chain's values from the PhysBone settings (doc/mapping.md formulas).
#[derive(Debug, Clone, PartialEq)]
pub struct ChainValues {
    pub inertia: f32,
    pub damping: f32,
    pub elasticity: f32,
    pub stiffness: f32,
    pub gravity: f32,
    pub radius: f32,
    pub max_stretch_ratio: f32,
    pub grabbable: bool,
    pub collide_with_own_body: bool,
}

impl ChainValues {
    pub fn of(s: &PhysBoneSettings) -> Self {
        let c = |v: f32| v.clamp(0.0, 1.0);
        ChainValues {
            inertia: c(s.spring) * 0.4,
            damping: (1.0 - c(s.spring)) * 10.0,
            elasticity: c(s.pull) * 200.0,
            stiffness: c(s.stiffness),
            gravity: -c(s.gravity) * GRAVITY_SCALE,
            radius: s.radius.max(0.0),
            max_stretch_ratio: 1.0 + s.max_stretch.max(0.0),
            grabbable: s.allow_grabbing,
            collide_with_own_body: s.allow_self_collision,
        }
    }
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
    let mut colliders: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for chain in config.built_chains(derived) {
        let Some(&root) = built.bones.get(&chain.root_bone) else {
            warnings.push(warning(
                Severity::Warning,
                codes::BONE_MISSING,
                &[("bone", &chain.root_bone)],
                Some(Subject::Bone {
                    name: chain.root_bone.clone(),
                }),
            ));
            continue;
        };
        let mut bones = Vec::new();
        below(built, &bone_slots, root, chain, &mut bones);
        let (host, bones) = if bones.is_empty() {
            match parent.get(&root) {
                Some(p) => (*p, vec![root]),
                None => {
                    warnings.push(warning(
                        Severity::Warning,
                        codes::CHAIN_EMPTY,
                        &[("bone", &chain.root_bone)],
                        Some(Subject::Bone {
                            name: chain.root_bone.clone(),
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
        write_chain(
            built,
            host,
            &bones,
            &ChainValues::of(&chain.settings),
            &statics,
        );
    }
    warnings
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
    // sphere centres along the collider's Y axis, and the radius
    let (centres, radius): (Vec<f32>, f32) = match c.shape {
        ColliderShape::Sphere { radius } => (vec![0.0], radius),
        ColliderShape::Capsule { radius, height } => {
            let half = (height / 2.0 - radius).max(0.0);
            let n = if radius > 0.0 {
                (2.0 * half / radius).ceil() as usize + 1
            } else {
                1
            };
            let centres = (0..n)
                .map(|i| {
                    if n == 1 {
                        0.0
                    } else {
                        -half + 2.0 * half * i as f32 / (n - 1) as f32
                    }
                })
                .collect();
            (centres, radius)
        }
        ColliderShape::Plane => {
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
    };
    let tree = &mut built.builder.tree;
    let mut ids = Vec::new();
    let several = centres.len() > 1;
    for (i, y) in centres.iter().enumerate() {
        let pos = [c.offset[0], c.offset[1] + y, c.offset[2]];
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
        ids.push(b.finish().id);
    }
    ids
}

fn write_chain(
    built: &mut Built,
    host: SlotId,
    bones: &[SlotId],
    v: &ChainValues,
    statics: &[String],
) {
    let tree = &mut built.builder.tree;
    let elements: Vec<Vec<(&str, Value)>> = bones
        .iter()
        .map(|b| {
            let (pos, rot, _) = tree.transform(*b);
            let f = tree.fields(*b);
            vec![
                ("BoneSlot", Value::str(f.id.as_str())),
                ("OrigPosition", Value::floats(&pos)),
                ("OrigRotation", Value::floats(&rot)),
                ("RadiusModifier", Value::float(1.0)),
                ("GrabOverride", Value::Null),
                ("Collide", Value::Bool(true)),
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
        .value("InertiaForce", 2.0f32)
        .value("Damping", v.damping)
        .value("Elasticity", v.elasticity)
        .value("Stiffness", v.stiffness)
        .value("SimulateTerminalBones", true)
        .value("BaseBoneRadius", v.radius)
        .value("DynamicPlayerCollision", true)
        .value("CollideWithOwnBody", v.collide_with_own_body)
        .value("HandCollisionVibration", "None")
        .value("CollideWithHead", true)
        .value("CollideWithBody", true)
        .value("CollideWithLeftHand", true)
        .value("CollideWithRightHand", true)
        .value("Gravity", Value::floats(&[0.0, v.gravity, 0.0]))
        .sync_object("GravitySpace", space())
        .value("UseUserGravityDirection", false)
        .value("LocalForce", Value::floats(&[0.0, 0.0, 0.0]))
        .value("GlobalStretch", 1.0f32)
        .value("MaxStretchRatio", v.max_stretch_ratio)
        .value("CurrentStretchRatio", Value::Null)
        .value("StretchRestoreSpeed", 6.0f32)
        .value("UseLocalUserSpace", true)
        .sync_object("SimulationSpace", space())
        .list(
            "StaticColliders",
            statics.iter().map(|s| Value::str(s.as_str())).collect(),
        )
        .non_persistent("VisualizeColliders")
        .non_persistent("VisualizeBones")
        .value("IsGrabbable", v.grabbable)
        .value("ActiveUserRootOnly", false)
        .value("AllowSteal", true)
        .value("GrabPriority", 0)
        .value("IgnoreGrabOnFirstBone", false)
        .value("GrabRadiusTolerance", 1.25f32)
        .value("GrabReleaseDistance", 1.0f32)
        .value("GrabSlipping", false)
        .value("GrabTerminalBones", false)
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
