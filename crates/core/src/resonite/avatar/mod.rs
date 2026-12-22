//! The avatar setup (task 038; doc/resonite_avatar.md): what Resonite's model importer and Avatar Creator add to
//! a model so it can be worn, derived from the humanoid mapping and the bones' rest pose.
//!
//! - on the package root: `VRIK` (bone references, rest pose, not initiated: Resonite sets the solver up on
//!   equip), `ObjectRoot`, `Rig` (every bone), `MeshRendererMaterialRelay`, locomotion metrics, `BipedRig`
//!   (`BodyNode` -> bone), `VRIKAvatar`, `Grabbable`, two `AvatarRoot`s, `AvatarUserPositioner`, `AvatarGroup`,
//!   `SimpleAvatarProtection` (re-assigned to whoever imports the package) and the away material
//! - the `Model` slot plays the part of the importer's `CenteredRoot`: VRIK's root, with the disabled capsule
//!   around the avatar
//! - per mesh `SimpleAvatarProtection` and `SimpleAwayIndicator`
//! - on the bones: capsule colliders (hips, chest, arms, legs, feet), the head's sphere and its first-person
//!   override, haptics, and on the hands the `HandPoser`, touch source, tool anchors, facet anchors and collider
//! - proxies under the slot picked for them (`Proxies` by default, [`super::assets`]): head (at the view
//!   position, [`crate::rules::avatar_setup`]), hips, chest, hands (at the hand bones, oriented like a
//!   controller: forward along the fingers, up the back of the hand), elbows, feet (target at the toes), knees
//!
//! Every component has every member the Avatar Creator wrote ([`members`]); what is not derived keeps the
//! creator's value. The rules and what is still to tune are in doc/resonite_avatar.md.

pub mod face;
pub mod math;
pub mod members;

use std::collections::{BTreeMap, BTreeSet};

use math::{
    IDENTITY, Pose, Q, V3, cross, distance, from_axes, inverse, look_rotation, mul, normalize,
    normalize_q, rotate, scale, sub,
};
use members::{Members, doc, list, n, obj, s, v};

use super::bson::Value;
use super::record::{ComponentIds, M, SlotId, Tree};
use super::{Built, assets, codes, warning};
use crate::config::{AvatarConfig, Eyelid, ShapeKeyPurpose, Variant};
use crate::derived::{DerivedData, Severity, Warning};
use crate::unity::meta::{Finger, HumanBone, HumanoidMap, Limb, Side, map_humanoid};

/// The model's forward in the package (glTF +Z, Resonite's forward).
pub const FORWARD: V3 = [0.0, 0.0, 1.0];
/// Up in the package.
pub const UP: V3 = [0.0, 1.0, 0.0];

/// Collider radius as a share of the bone's length (the Avatar Creator's, read from the reference).
pub const RADIUS_TORSO: f32 = 0.5;
pub const RADIUS_LIMB: f32 = 0.15;
pub const RADIUS_FOOT: f32 = 0.25;
/// Head sphere radius as a share of the distance from the head bone to the view position.
pub const HEAD_RADIUS: f32 = 0.93;

/// Hand length the hand constants below were measured at (the reference's hand to the middle fingertip, m).
const REF_HAND_LENGTH: f32 = 0.18;
/// Tool anchors in the controller frame (x mirrored for the right hand), at [`REF_HAND_LENGTH`].
const TOOL_ANCHORS: [(&str, &str, V3); 3] = [
    ("Tool Anchor", "Tool", [0.0115, 0.017, 0.132]),
    ("GrabArea Anchor", "GrabArea", [0.0115, -0.0057, 0.047]),
    ("Toolshelf Anchor", "Toolshelf", [0.0115, 0.051, -0.004]),
];
/// Leg length the knee target was measured at (hips to foot, m) and the knee target in the foot target's frame.
const REF_LEG_LENGTH: f32 = 0.85;
const KNEE_TARGET: V3 = [0.0, 0.835, 1.035];

/// `VRIKAvatar`'s links to the VRIK solver fields it drives: `(VRIKAvatar member, path under VRIK.Solver)`.
const VRIK_AVATAR_DRIVES: [(&str, &str); 32] = [
    ("_headTargetPos", "spine.IKPositionHead"),
    ("_headTargetRot", "spine.IKRotationHead"),
    ("_pelvisTargetPos", "spine.IKPositionPelvis"),
    ("_pelvisTargetRot", "spine.IKRotationPelvis"),
    ("_chestTargetPos", "spine.GoalPositionChest"),
    ("_leftHandTargetPos", "leftArm.IKPosition"),
    ("_leftHandTargetRot", "leftArm.IKRotation"),
    ("_rightHandTargetPos", "rightArm.IKPosition"),
    ("_rightHandTargetRot", "rightArm.IKRotation"),
    ("_leftElbowTargetPos", "leftArm.BendGoalPosition"),
    ("_rightElbowTargetPos", "rightArm.BendGoalPosition"),
    ("_leftFootTargetPos", "leftLeg.IKPosition"),
    ("_leftFootTargetRot", "leftLeg.IKRotation"),
    ("_rightFootTargetPos", "rightLeg.IKPosition"),
    ("_rightFootTargetRot", "rightLeg.IKRotation"),
    ("_leftKneeTargetPos", "leftLeg.BendGoalPosition"),
    ("_rightKneeTargetPos", "rightLeg.BendGoalPosition"),
    ("_pelvisPositionWeight", "spine.PelvisPositionWeight"),
    ("_pelvisRotationWeight", "spine.PelvisRotationWeight"),
    ("_chestWeight", "spine.ChestGoalWeight"),
    ("_locomotionWeight", "locomotion.Weight"),
    ("_leftLegPositionWeight", "leftLeg.PositionWeight"),
    ("_leftLegRotationWeight", "leftLeg.RotationWeight"),
    ("_rightLegPositionWeight", "rightLeg.PositionWeight"),
    ("_rightLegRotationWeight", "rightLeg.RotationWeight"),
    ("_leftKneeBendWeight", "leftLeg.BendGoalWeight"),
    ("_rightKneeBendWeight", "rightLeg.BendGoalWeight"),
    ("_leftElbowBendWeight", "leftArm.BendGoalWeight"),
    ("_rightElbowBendWeight", "rightArm.BendGoalWeight"),
    ("_leftFootOffset", "locomotion.LeftFootOffset"),
    ("_rightFootOffset", "locomotion.RightFootOffset"),
    ("_locomotionOffset", "LocomotionPositionOffset"),
];

/// The `BodyNode` name of a Unity human bone (`Renderite.Shared.BodyNode`). Unity's three thumb bones are
/// Resonite's metacarpal, proximal and distal; the other fingers keep their names.
pub fn body_node(bone: HumanBone) -> String {
    let side = |s: Side| match s {
        Side::Left => "Left",
        Side::Right => "Right",
    };
    match bone {
        HumanBone::Hips => "Hips".into(),
        HumanBone::Spine => "Spine".into(),
        HumanBone::Chest => "Chest".into(),
        HumanBone::UpperChest => "UpperChest".into(),
        HumanBone::Neck => "Neck".into(),
        HumanBone::Head => "Head".into(),
        HumanBone::Jaw => "Jaw".into(),
        HumanBone::Limb(s, l) => format!("{}{l:?}", side(s)),
        HumanBone::Finger(s, f, p) => {
            let (name, phalanx) = finger_names(f, p);
            format!("{}{name}_{phalanx}", side(s))
        }
    }
}

/// The `BodyNode` finger name and phalanx of a Unity finger bone (`IndexFinger`, `Proximal`).
fn finger_names(f: Finger, p: u8) -> (&'static str, &'static str) {
    let name = match f {
        Finger::Thumb => "Thumb",
        Finger::Index => "IndexFinger",
        Finger::Middle => "MiddleFinger",
        Finger::Ring => "RingFinger",
        Finger::Little => "Pinky",
    };
    (name, phalanx(f, p))
}

/// The `HandPoser` phalanx of a Unity finger bone.
fn phalanx(f: Finger, p: u8) -> &'static str {
    match (f, p) {
        (Finger::Thumb, 0) => "Metacarpal",
        (Finger::Thumb, 1) => "Proximal",
        (_, 0) => "Proximal",
        (_, 1) => "Intermediate",
        _ => "Distal",
    }
}

/// The slots and their rest poses in the package root's space.
struct Rig {
    map: HumanoidMap,
    bones: BTreeMap<String, SlotId>,
    poses: BTreeMap<SlotId, Pose>,
}

impl Rig {
    fn slot(&self, bone: HumanBone) -> Option<SlotId> {
        self.map.get(bone).and_then(|n| self.bones.get(n)).copied()
    }

    fn pose(&self, slot: SlotId) -> Pose {
        self.poses.get(&slot).copied().unwrap_or(Pose::IDENTITY)
    }

    fn pos(&self, bone: HumanBone) -> Option<V3> {
        self.slot(bone).map(|s| self.pose(s).position)
    }

    fn limb(&self, side: Side, limb: Limb) -> Option<SlotId> {
        self.slot(HumanBone::Limb(side, limb))
    }

    fn limb_pos(&self, side: Side, limb: Limb) -> Option<V3> {
        self.pos(HumanBone::Limb(side, limb))
    }

    /// The phalanges of a finger that are mapped, first to last.
    fn finger(&self, side: Side, f: Finger) -> Vec<(u8, SlotId)> {
        (0..3)
            .filter_map(|p| self.slot(HumanBone::Finger(side, f, p)).map(|s| (p, s)))
            .collect()
    }

    /// Every mapped bone of a finger for the `HandPoser`, with its phalanx name: the metacarpal (of a finger
    /// other than the thumb) when mapped, then the phalanges.
    fn finger_with_metacarpal(&self, side: Side, f: Finger) -> Vec<(&'static str, SlotId)> {
        let meta = self
            .map
            .metacarpal(side, f)
            .and_then(|name| self.bones.get(name).copied())
            .map(|s| ("Metacarpal", s));
        meta.into_iter()
            .chain(
                self.finger(side, f)
                    .into_iter()
                    .map(|(p, s)| (phalanx(f, p), s)),
            )
            .collect()
    }
}

/// The rest poses of every slot below `from`, in root space.
fn poses(tree: &Tree, from: SlotId, base: Pose, out: &mut BTreeMap<SlotId, Pose>) {
    for c in tree.children(from) {
        let (p, r, _) = tree.transform(c);
        let pose = base.then(Pose {
            position: p,
            rotation: r,
        });
        out.insert(c, pose);
        poses(tree, c, pose, out);
    }
}

/// The hand's frame as a tracked controller holds it: forward along the fingers, up the back of the hand.
#[derive(Debug, Clone, Copy)]
pub struct HandFrame {
    pub forward: V3,
    pub up: V3,
    /// Hand to the middle fingertip (m).
    pub length: f32,
}

impl HandFrame {
    /// The controller's rotation in root space (`LookRotation(forward, up)`).
    pub fn rotation(&self) -> Q {
        look_rotation(self.forward, self.up)
    }

    /// `cross(up, forward)`: towards the thumb on the left hand, away from it on the right.
    pub fn right(&self) -> V3 {
        normalize(cross(self.up, self.forward))
    }
}

fn hand_frame(rig: &Rig, side: Side, avatar_scale: f32) -> Option<HandFrame> {
    let hand = rig.limb_pos(side, Limb::Hand)?;
    let root = |f: Finger| rig.pos(HumanBone::Finger(side, f, 0));
    // towards the middle of the finger roots (the thumb left out)
    let roots: Vec<V3> = [Finger::Index, Finger::Middle, Finger::Ring, Finger::Little]
        .into_iter()
        .filter_map(root)
        .collect();
    let forward = if roots.is_empty() {
        sub(hand, rig.limb_pos(side, Limb::LowerArm)?)
    } else {
        let sum = roots.iter().fold([0.0; 3], |a, p| math::add(a, *p));
        sub(scale(sum, 1.0 / roots.len() as f32), hand)
    };
    let forward = normalize(forward);
    // across the knuckles, from the little finger to the index finger
    let across = match (
        root(Finger::Index),
        root(Finger::Little).or_else(|| root(Finger::Ring)),
    ) {
        (Some(i), Some(l)) => Some(normalize(sub(i, l))),
        _ => None,
    };
    let up = match across {
        Some(a) => match side {
            Side::Left => cross(forward, a),
            Side::Right => cross(a, forward),
        },
        None => UP,
    };
    // keep up square to forward
    let up = normalize(sub(up, scale(forward, math::dot(up, forward))));
    let up = if math::length(up) < 0.5 { UP } else { up };
    // length: to the middle fingertip (the last phalanx counted twice for the part past its bone)
    let middle = rig.finger(side, Finger::Middle);
    let length = match middle.as_slice() {
        [.., (_, a), (_, b)] => {
            let (pa, pb) = (rig.pose(*a).position, rig.pose(*b).position);
            distance(hand, pb) + distance(pa, pb)
        }
        _ => REF_HAND_LENGTH * avatar_scale,
    };
    Some(HandFrame {
        forward,
        up,
        length: length.max(1e-3),
    })
}

/// Adds the avatar setup to a built package; returns its warnings. Nothing (and `warn-resonite-no-humanoid`)
/// when the rig doesn't map to a humanoid. The face ([`face`]) takes the config's visemes, blink keys and face
/// tracking keys, without the keys `driven` (mesh, key) by a toggle or slider.
pub fn add(
    built: &mut Built,
    config: &AvatarConfig,
    variant: Option<&Variant>,
    derived: &DerivedData,
    driven: &BTreeSet<(String, String)>,
) -> Vec<Warning> {
    let no_humanoid = || vec![warning(Severity::Warning, codes::NO_HUMANOID, &[], None)];
    let Some(model) = derived.model.as_ref() else {
        return Vec::new();
    };
    let Some(map) = humanoid(model) else {
        return no_humanoid();
    };
    let mut pose_map = BTreeMap::new();
    poses(
        &built.builder.tree,
        built.builder.tree.root(),
        Pose::IDENTITY,
        &mut pose_map,
    );
    let rig = Rig {
        map,
        bones: built.bones.clone(),
        poses: pose_map,
    };
    use HumanBone as H;
    if REQUIRED.iter().any(|b| rig.slot(*b).is_none()) {
        return no_humanoid();
    }
    let setup = crate::rules::avatar_setup(model, None).0;
    let head = rig.pos(H::Head).unwrap_or_default();
    // Blender armature space (Z up, facing -Y) -> the package (Y up, facing +Z, X mirrored)
    let view = setup.view_position.map(|[x, y, z]| [-x, z, -y]).unwrap_or([
        head[0],
        head[1] + 0.08,
        head[2] + 0.08,
    ]);
    let keys = face::FaceKeys::of(config, variant, built, driven);
    let settings = Settings {
        protection: config.resonite.avatar_protection,
        shown_in_first_person: built
            .meshes
            .iter()
            .map(|m| config.shown_in_first_person(&m.name))
            .collect(),
    };
    let (proxies, w) = assets::slot(
        &mut built.builder.tree,
        &built.bones,
        assets::Kind::Proxies,
        &config.resonite.assets.proxies,
    );
    Writer::new(built, rig, view, keys, settings).write(proxies);
    w.into_iter().collect()
}

/// The human bones a wearable avatar needs mapped (VRIK's).
const REQUIRED: [HumanBone; 15] = {
    use HumanBone as H;
    use Limb as L;
    use Side::{Left, Right};
    [
        H::Hips,
        H::Spine,
        H::Head,
        H::Limb(Left, L::UpperArm),
        H::Limb(Left, L::LowerArm),
        H::Limb(Left, L::Hand),
        H::Limb(Left, L::UpperLeg),
        H::Limb(Left, L::LowerLeg),
        H::Limb(Left, L::Foot),
        H::Limb(Right, L::UpperArm),
        H::Limb(Right, L::LowerArm),
        H::Limb(Right, L::Hand),
        H::Limb(Right, L::UpperLeg),
        H::Limb(Right, L::LowerLeg),
        H::Limb(Right, L::Foot),
    ]
};

/// The model's humanoid mapping when it has every bone [`add`] needs.
fn humanoid(model: &crate::derived::ModelData) -> Option<HumanoidMap> {
    let map = model.armature.as_ref().and_then(|a| map_humanoid(a).0)?;
    REQUIRED
        .iter()
        .all(|b| map.get(*b).is_some())
        .then_some(map)
}

/// What a Resonite package is missing to be a full avatar (doc/resonite_avatar.md, what the package gets), for the
/// Validation tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// The bones don't map to a humanoid: no avatar setup at all, the package can't be worn.
    Humanoid,
    /// No eye bones: the eyes don't look around.
    EyeBones,
    /// No viseme keys in the package: no lip sync.
    Visemes,
    /// No blink keys: no blinking.
    BlinkKeys,
}

/// What the package of `variant` (the base for `None`) is missing, in [`Missing`]'s order. Empty: a full avatar.
/// [`Missing::Humanoid`] alone means it can't be worn; the others only leave out a part of the face.
pub fn missing(
    config: &AvatarConfig,
    variant: Option<&Variant>,
    derived: &DerivedData,
) -> Vec<Missing> {
    let Some(model) = derived.model.as_ref() else {
        return vec![Missing::Humanoid];
    };
    let Some(map) = humanoid(model) else {
        return vec![Missing::Humanoid];
    };
    let mut out = Vec::new();
    let eye = |s| map.get(HumanBone::Limb(s, Limb::Eye)).is_some();
    if !eye(Side::Left) && !eye(Side::Right) {
        out.push(Missing::EyeBones);
    }
    // a key counts when its mesh (or the copy shown in its place) is in the package
    let removed = config.removed_for(crate::config::Platform::Resonite, variant);
    let in_package = |mesh: &str| {
        model.meshes.iter().any(|m| m.name == mesh)
            && !config.excluded_meshes.iter().any(|m| m == mesh)
            && config
                .acted_on(mesh, variant)
                .iter()
                .any(|m| !removed.contains(m))
    };
    let has = |f: &dyn Fn(&ShapeKeyPurpose) -> bool| {
        config
            .shape_keys
            .iter()
            .any(|k| f(&k.purpose) && in_package(&k.mesh))
    };
    if !has(&|p| matches!(p, ShapeKeyPurpose::Viseme { .. })) {
        out.push(Missing::Visemes);
    }
    if !has(&|p| {
        matches!(
            p,
            ShapeKeyPurpose::Eyelid {
                eyelid: Eyelid::Blink | Eyelid::BlinkLeft | Eyelid::BlinkRight
            }
        )
    }) {
        out.push(Missing::BlinkKeys);
    }
    out
}

/// The user's choices for the avatar setup (doc/config/resonite.md, Resonite).
struct Settings {
    /// `SimpleAvatarProtection` on the root and every mesh.
    protection: bool,
    /// Per built mesh whether it stays whole on the wearer's head in first person.
    shown_in_first_person: Vec<bool>,
}

/// A proxy's slot and its `Target`.
struct Proxy {
    slot: SlotId,
    target: SlotId,
    node: &'static str,
}

struct Writer<'a> {
    built: &'a mut Built,
    rig: Rig,
    view: V3,
    avatar_scale: f32,
    /// The body colliders' `Enabled` IDs by the bone they belong to (`VRIKAvatar._rigCollidersEnabledStates`).
    colliders: BTreeMap<SlotId, String>,
    /// The blend shape weights the face drives.
    face: face::FaceKeys,
    /// The voice parts' IDs.
    voice: face::Voice,
    /// The user's choices.
    settings: Settings,
    /// The parts the avatar standard points at (`Built::avatar`).
    parts: super::AvatarParts,
}

fn reference(id: &str) -> M {
    M::V(Value::str(id))
}

fn refs<'x>(ids: impl IntoIterator<Item = &'x str>) -> M {
    list(ids.into_iter().map(reference).collect())
}

fn floats(f: &[f32]) -> Value {
    Value::floats(f)
}

impl<'a> Writer<'a> {
    fn new(
        built: &'a mut Built,
        rig: Rig,
        view: V3,
        face: face::FaceKeys,
        settings: Settings,
    ) -> Self {
        // the reference humanoid's view height
        let avatar_scale = (view[1] / 1.66).max(0.05);
        let analyzer = built.builder.tree.id();
        Writer {
            built,
            rig,
            view,
            avatar_scale,
            colliders: BTreeMap::new(),
            face,
            voice: face::Voice::new(analyzer),
            settings,
            parts: super::AvatarParts::default(),
        }
    }

    fn tree(&mut self) -> &mut Tree {
        &mut self.built.builder.tree
    }

    fn comp(&mut self, slot: SlotId, ty: &str, m: Members) -> ComponentIds {
        self.tree().component(slot, ty).members(m).finish()
    }

    fn slot_id(&self, slot: SlotId) -> String {
        self.built.builder.tree.fields(slot).id.clone()
    }

    /// A child slot at a pose given in root space.
    fn child_at(&mut self, parent: SlotId, name: &str, pose: Pose) -> SlotId {
        let parent_pose = self.rig.pose(parent);
        let local = parent_pose.local(pose);
        let s = self.tree().add_slot(parent, name);
        self.tree()
            .set_transform(s, local.position, local.rotation, [1.0; 3]);
        self.rig.poses.insert(s, pose);
        s
    }

    /// Writes the setup, the proxies under `proxies_slot`: the root, `Systems` or a path below them, so a slot at
    /// identity, and a proxy's own transform is its pose in root space.
    fn write(mut self, proxies_slot: SlotId) {
        use HumanBone as H;
        let root = self.tree().root();
        let model = self.built.model;
        let rig_bones = self.rig_bones();
        let hands = [Side::Left, Side::Right]
            .map(|s| hand_frame(&self.rig, s, self.avatar_scale).expect("hands are required"));

        // ---- proxies (slots first: the root's components refer to them)
        let head_pos = self.rig.pos(H::Head).unwrap_or_default();
        let head_rot = self.rig.pose(self.rig.slot(H::Head).unwrap()).rotation;
        let mut proxies: Vec<Proxy> = Vec::new();
        let mut proxy = |w: &mut Self, name: &str, node: &'static str, at: Pose, target: Pose| {
            let slot = w.tree().add_slot(proxies_slot, name);
            w.tree()
                .set_transform(slot, at.position, at.rotation, [1.0; 3]);
            w.rig.poses.insert(slot, at);
            let target = w.child_at(slot, "Target", at.then(target));
            proxies.push(Proxy { slot, target, node });
            target
        };
        let head_proxy = Pose {
            position: self.view,
            rotation: IDENTITY,
        };
        let head_target = proxy(
            &mut self,
            "Head Proxy",
            "Head",
            head_proxy,
            head_proxy.local(Pose {
                position: head_pos,
                rotation: head_rot,
            }),
        );
        let hips = self.rig.slot(H::Hips).unwrap();
        let hips_pose = self.rig.pose(hips);
        let at = Pose {
            position: hips_pose.position,
            rotation: IDENTITY,
        };
        proxy(&mut self, "Hips Proxy", "Hips", at, at.local(hips_pose));
        proxy(
            &mut self,
            "Chest Proxy",
            "Chest",
            Pose::IDENTITY,
            Pose::IDENTITY,
        );
        let mut hand_offsets = [IDENTITY; 2];
        for (i, side) in [Side::Left, Side::Right].into_iter().enumerate() {
            let hand = self.rig.pose(self.rig.limb(side, Limb::Hand).unwrap());
            let at = Pose {
                position: hand.position,
                rotation: hands[i].rotation(),
            };
            let local = at.local(hand);
            hand_offsets[i] = local.rotation;
            let name = format!("{} Hand Proxy", side_name(side));
            let node = if side == Side::Left {
                "LeftHand"
            } else {
                "RightHand"
            };
            proxy(&mut self, &name, node, at, local);
        }
        for side in [Side::Left, Side::Right] {
            let (name, node) = match side {
                Side::Left => ("Left Elbow Proxy", "LeftLowerArm"),
                Side::Right => ("Right Elbow Proxy", "RightLowerArm"),
            };
            proxy(&mut self, name, node, Pose::IDENTITY, Pose::IDENTITY);
        }
        let foot_frame = from_axes(cross(FORWARD, UP), FORWARD, UP);
        let mut knee_targets = Vec::new();
        let mut foot_heights = [0.0f32; 2];
        for (i, side) in [Side::Left, Side::Right].into_iter().enumerate() {
            let foot = self.rig.limb_pos(side, Limb::Foot).unwrap();
            let toes = self.rig.limb_pos(side, Limb::Toes).unwrap_or(foot);
            foot_heights[i] = toes[1];
            // VRIK gives the leg's last bone the target's rotation. Toes rest pointing forward, up being up (the
            // creator's frame); without toes the last bone is the foot, which points down from the ankle and has
            // to keep its own rest rotation (the toe frame turned the paws upside down; live test, Dergal)
            let target_rotation = match self.rig.limb(side, Limb::Toes) {
                Some(_) => foot_frame,
                None => {
                    self.rig
                        .pose(self.rig.limb(side, Limb::Foot).unwrap())
                        .rotation
                }
            };
            let at = Pose {
                position: foot,
                rotation: IDENTITY,
            };
            let (name, node) = match side {
                Side::Left => ("Left Foot Proxy", "LeftFoot"),
                Side::Right => ("Right Foot Proxy", "RightFoot"),
            };
            let target = proxy(
                &mut self,
                name,
                node,
                at,
                Pose {
                    position: sub(toes, foot),
                    rotation: target_rotation,
                },
            );
            let leg = self.rig.limb_pos(side, Limb::UpperLeg).unwrap();
            let k = (distance(leg, foot) / REF_LEG_LENGTH).max(0.05);
            // the knee target is up and in front of the foot (the creator's frame), whatever the target's rotation:
            // in the foot's own rest frame (no toes) it lay below the floor and the knees flipped as soon as a
            // tracked foot turned (live test, Cryoniz Keyrin)
            let target_pose = self.rig.pose(target);
            let knee = self.child_at(
                target,
                "KneeTarget",
                Pose {
                    position: math::add(
                        target_pose.position,
                        rotate(foot_frame, scale(KNEE_TARGET, k)),
                    ),
                    rotation: target_pose.rotation,
                },
            );
            knee_targets.push(knee);
        }
        for side in [Side::Left, Side::Right] {
            let (name, node) = match side {
                Side::Left => ("Left Knee Proxy", "LeftLowerLeg"),
                Side::Right => ("Right Knee Proxy", "RightLowerLeg"),
            };
            proxy(&mut self, name, node, Pose::IDENTITY, Pose::IDENTITY);
        }
        let tag_haptics = self.tree().add_slot(root, "Tag Haptics");

        // ---- the root
        let vrik_id = self.tree().id();
        let vrik_avatar_id = self.tree().id();
        let root_id = self.slot_id(root);
        let vrik = self.vrik(root, model, &vrik_id, &vrik_avatar_id);
        self.comp(root, "ObjectRoot", members::object_root());
        let mut m = members::rig();
        m.set(
            "Bones",
            refs(
                rig_bones
                    .iter()
                    .map(|s| self.built.builder.tree.fields(*s).id.as_str()),
            ),
        );
        self.comp(root, "Rig", m);
        let renderers: Vec<String> = self
            .built
            .meshes
            .iter()
            .map(|m| m.renderer.id.clone())
            .collect();
        let mut m = members::mesh_renderer_material_relay();
        m.set("Renderers", refs(renderers.iter().map(String::as_str)));
        self.comp(root, "MeshRendererMaterialRelay", m);
        let (lf, rf) = (
            self.rig.limb_pos(Side::Left, Limb::Foot).unwrap(),
            self.rig.limb_pos(Side::Right, Limb::Foot).unwrap(),
        );
        let mut m = members::locomotion_animation_feet_metrics();
        m.val("FeetSeparation", distance(lf, rf));
        self.comp(root, "LocomotionAnimationFeetMetrics", m);
        let mut m = members::biped_rig();
        m.val("ForwardAxis", floats(&self.forward_axis()));
        let entries: Vec<(String, M)> = HumanBone::all()
            .into_iter()
            .filter_map(|b| {
                let s = self.rig.slot(b)?;
                Some((body_node(b), reference(&self.slot_id(s))))
            })
            .collect();
        m.set("Bones", M::Dict(entries));
        self.comp(root, "BipedRig", m);
        // VRIKAvatar goes here; it is built last, when everything it links to exists
        let vrik_avatar_index = self.tree().component_count(root);
        // the grab check names a method of the Grabbable type itself, by its index in this package's types
        let grabbable_type = self.tree().type_index("Grabbable") as i32;
        let mut m = members::grabbable();
        m.val(
            "CustomCanGrabCheck",
            doc(vec![
                ("Target", n()),
                ("Method", s("UserRootGrabCheck")),
                ("Type", members::i(grabbable_type)),
            ]),
        );
        self.comp(root, "Grabbable", m);
        let mut m = members::avatar_root();
        m.val("Scale", floats(&[1.0; 3]));
        self.comp(root, "CommonAvatar.AvatarRoot", m.clone());
        let mut aup = members::avatar_user_positioner();
        aup.set("RotationReference", reference(&self.slot_id(head_target)));
        self.comp(root, "CommonAvatar.AvatarUserPositioner", aup);
        self.hand_metrics(root);
        self.comp(root, "CommonAvatar.AvatarGroup", members::avatar_group());
        self.comp(root, "CommonAvatar.AvatarRoot", m);
        if self.settings.protection {
            self.comp(root, "CommonAvatar.SimpleAvatarProtection", protection());
        }
        let fresnel = self.comp(root, "FresnelMaterial", members::fresnel_material());

        // ---- the model slot (the importer's CenteredRoot): the disabled capsule around the avatar
        let height = self.view[1] * 1.2;
        let simplified =
            self.capsule_at(model, [0.0, height / 2.0, 0.0], height, height / 4.0, false);

        // ---- meshes: protection and the away indicator
        let mut away_users = Vec::new();
        for i in 0..self.built.meshes.len() {
            let (slot, renderer) = (
                self.built.meshes[i].slot,
                self.built.meshes[i].renderer.id.clone(),
            );
            if self.settings.protection {
                self.comp(slot, "CommonAvatar.SimpleAvatarProtection", protection());
            }
            self.viseme_driver(i);
            let mut m = members::simple_away_indicator();
            m.set("AwayMaterial", reference(&fresnel.id))
                .set("Renderer", reference(&renderer));
            let ids = self.comp(slot, "SimpleAwayIndicator", m);
            away_users.push(ids.member("User").unwrap_or_default().to_owned());
            self.expression_driver(i);
        }

        // ---- bones
        self.torso();
        self.head(&vrik_avatar_id);
        for (i, side) in [Side::Left, Side::Right].into_iter().enumerate() {
            self.arm(side, hands[i]);
        }
        for side in [Side::Left, Side::Right] {
            self.leg(side);
        }
        self.torso_haptics();

        // ---- the voice range visual under the head proxy (its away indicator's user is assigned like the meshes')
        let head_proxy_slot = proxies
            .iter()
            .find(|p| p.node == "Head")
            .map(|p| p.slot)
            .expect("the head proxy");
        let user = self.voice_visual(head_proxy_slot, &fresnel.id);
        away_users.push(user);

        // ---- proxy components
        let mut pose_nodes = BTreeMap::new();
        for p in &proxies {
            let mut m = members::avatar_pose_node();
            m.val("Node", p.node);
            let ids = self.comp(p.slot, "CommonAvatar.AvatarPoseNode", m);
            pose_nodes.insert(p.node, (ids.id, self.slot_id(p.target)));
            match p.node {
                "Head" => {
                    let mut m = members::avatar_user_reference_assigner();
                    m.set("References", refs(away_users.iter().map(String::as_str)));
                    self.comp(p.slot, "CommonAvatar.AvatarUserReferenceAssigner", m);
                }
                "LeftHand" | "RightHand" => {
                    let side = if p.node == "LeftHand" {
                        Side::Left
                    } else {
                        Side::Right
                    };
                    let hand = self.rig.limb(side, Limb::Hand).unwrap();
                    let mut m = members::avatar_object_component_proxy();
                    m.set("Target", reference(&self.slot_id(hand)));
                    self.comp(p.slot, "CommonAvatar.AvatarObjectComponentProxy", m);
                }
                _ => {}
            }
        }
        self.voice(head_proxy_slot);
        self.parts.head_proxy = head_proxy_slot;
        self.parts.proxies = proxies
            .iter()
            .map(|p| (p.node.to_owned(), p.slot))
            .collect();
        self.comp(
            tag_haptics,
            "TagHapticPointMapper",
            members::tag_haptic_point_mapper(),
        );
        let _ = root_id;

        // ---- VRIKAvatar: the IK, the proxies (pose node and target), the solver fields it drives and the
        // colliders it switches
        let mut m = members::vrik_avatar();
        m.set("IK", reference(&vrik_id))
            .val("AvatarHeight", self.view[1])
            .val("LeftFootFloatOffset", floats(&[0.0; 3]))
            .val("RightFootFloatOffset", floats(&[0.0; 3]))
            .val("LeftFootRootHeight", foot_heights[0])
            .val("RightFootRootHeight", foot_heights[1])
            .val("LeftHandRotationOffset", floats(&hand_offsets[0]))
            .val("RightHandRotationOffset", floats(&hand_offsets[1]));
        for (field, node) in [
            ("leftHand", "LeftHand"),
            ("rightHand", "RightHand"),
            ("leftElbow", "LeftLowerArm"),
            ("rightElbow", "RightLowerArm"),
            ("leftFoot", "LeftFoot"),
            ("rightFoot", "RightFoot"),
            ("leftKnee", "LeftLowerLeg"),
            ("rightKnee", "RightLowerLeg"),
            ("head", "Head"),
            ("pelvis", "Hips"),
            ("chest", "Chest"),
        ] {
            let (node_id, target_id) = &pose_nodes[node];
            m.set(&format!("_{field}Node"), reference(node_id))
                .set(&format!("_{field}Proxy"), reference(target_id));
        }
        m.set(
            "_leftKneeDefaultProxy",
            reference(&self.slot_id(knee_targets[0])),
        )
        .set(
            "_rightKneeDefaultProxy",
            reference(&self.slot_id(knee_targets[1])),
        );
        for (field, member) in VRIK_AVATAR_DRIVES {
            let id = vrik
                .member(&format!("Solver.{member}"))
                .unwrap_or_else(|| panic!("VRIK has no Solver.{member}"));
            m.set(field, reference(id));
        }
        m.set(
            "_simplifiedColliderEnabled",
            reference(simplified.member("Enabled").unwrap()),
        );
        let rig_colliders = self.rig_colliders();
        self.parts.simplified_collider = simplified.member("Enabled").unwrap().to_owned();
        self.parts.rig_collider = rig_colliders.first().cloned();
        m.set(
            "_rigCollidersEnabledStates",
            refs(rig_colliders.iter().map(String::as_str)),
        );
        self.tree()
            .component_with_id(root, "FinalIK.VRIKAvatar", vrik_avatar_id.clone())
            .members(m)
            .finish_at(vrik_avatar_index);
        self.built.avatar = Some(std::mem::take(&mut self.parts));
    }

    /// The body colliders' `Enabled` IDs in the creator's order: head, torso, arms (upper, lower, hand), legs.
    fn rig_colliders(&self) -> Vec<String> {
        use HumanBone as H;
        let mut order = vec![
            self.rig.slot(H::Head),
            self.rig.slot(H::Hips),
            self.rig.slot(H::Chest).or(self.rig.slot(H::UpperChest)),
        ];
        for side in [Side::Left, Side::Right] {
            order.extend(
                [Limb::UpperArm, Limb::LowerArm, Limb::Hand].map(|l| self.rig.limb(side, l)),
            );
        }
        for side in [Side::Left, Side::Right] {
            order.extend(
                [Limb::UpperLeg, Limb::LowerLeg, Limb::Foot].map(|l| self.rig.limb(side, l)),
            );
        }
        order
            .into_iter()
            .flatten()
            .filter_map(|s| self.colliders.get(&s).cloned())
            .collect()
    }

    /// Every bone slot, depth first from the model.
    fn rig_bones(&self) -> Vec<SlotId> {
        let bone_slots: std::collections::BTreeSet<SlotId> =
            self.built.bones.values().copied().collect();
        let mut out = Vec::new();
        let mut stack = vec![self.built.model];
        while let Some(s) = stack.pop() {
            if bone_slots.contains(&s) {
                out.push(s);
            }
            let mut c = self.built.builder.tree.children(s);
            c.reverse();
            stack.extend(c);
        }
        out
    }

    /// `BipedRig.ForwardAxis`: the avatar's back (-Z) in the spine bone's frame (checked on the reference and on
    /// an FBX import whose spine leans 9 degrees: (0, 0.159, -0.987)).
    fn forward_axis(&self) -> V3 {
        let spine = self.rig.pose(self.rig.slot(HumanBone::Spine).unwrap());
        normalize(spine.local_dir([0.0, 0.0, -1.0]))
    }

    fn vrik(&mut self, root: SlotId, model: SlotId, id: &str, vrik_avatar: &str) -> ComponentIds {
        use HumanBone as H;
        use Limb::*;
        use Side::*;
        let chest = self.rig.slot(H::Chest).or(self.rig.slot(H::UpperChest));
        let refs: [(&str, Option<SlotId>); 21] = [
            ("pelvis", self.rig.slot(H::Hips)),
            ("spine", self.rig.slot(H::Spine)),
            ("chest", chest),
            ("neck", self.rig.slot(H::Neck)),
            ("head", self.rig.slot(H::Head)),
            ("leftShoulder", self.rig.limb(Left, Shoulder)),
            ("leftUpperArm", self.rig.limb(Left, UpperArm)),
            ("leftForearm", self.rig.limb(Left, LowerArm)),
            ("leftHand", self.rig.limb(Left, Hand)),
            ("rightShoulder", self.rig.limb(Right, Shoulder)),
            ("rightUpperArm", self.rig.limb(Right, UpperArm)),
            ("rightForearm", self.rig.limb(Right, LowerArm)),
            ("rightHand", self.rig.limb(Right, Hand)),
            ("leftThigh", self.rig.limb(Left, UpperLeg)),
            ("leftCalf", self.rig.limb(Left, LowerLeg)),
            ("leftFoot", self.rig.limb(Left, Foot)),
            ("leftToes", self.rig.limb(Left, Toes)),
            ("rightThigh", self.rig.limb(Right, UpperLeg)),
            ("rightCalf", self.rig.limb(Right, LowerLeg)),
            ("rightFoot", self.rig.limb(Right, Foot)),
            ("rightToes", self.rig.limb(Right, Toes)),
        ];
        let root_id = self.slot_id(root);
        let mut m = members::vrik();
        m.set("Solver.SimulationSpace", reference(&root_id))
            .set("Solver.OffsetSpace", reference(&root_id))
            .val(
                "Solver.OnPreUpdate",
                doc(vec![
                    ("Target", s(vrik_avatar)),
                    ("Method", s("OnPreSolve")),
                ]),
            )
            .val(
                "Solver.OnPostUpdate",
                doc(vec![
                    ("Target", s(vrik_avatar)),
                    ("Method", s("OnPostSolve")),
                ]),
            )
            .set("Solver.root", reference(&root_id))
            .set(
                "Solver.BoneReferences.root",
                reference(&self.slot_id(model)),
            );
        let mut positions = Vec::new();
        let mut rotations = Vec::new();
        let mut drives = Vec::new();
        let tree = &self.built.builder.tree;
        let drive = |slot: SlotId| {
            let f = tree.fields(slot);
            obj(vec![
                ("Position", reference(&f.position)),
                ("Rotation", reference(&f.rotation)),
            ])
        };
        drives.push(drive(model));
        for (name, slot) in refs {
            match slot {
                Some(s) => {
                    m.set(
                        &format!("Solver.BoneReferences.{name}"),
                        reference(&tree.fields(s).id),
                    );
                    let (p, r, _) = tree.transform(s);
                    positions.push(floats(&p));
                    rotations.push(floats(&r));
                    drives.push(drive(s));
                }
                // FinalIK indexes these lists by the bone's place among all references, so a missing bone (most
                // often the toes) keeps its entry: left out, every later bone took the rest pose of the one after
                // it (the right thigh pointed up into the body; live test, Dergal without toes)
                None => {
                    m.set(&format!("Solver.BoneReferences.{name}"), v(n()));
                    positions.push(floats(&[0.0; 3]));
                    rotations.push(floats(&IDENTITY));
                    drives.push(obj(vec![("Position", v(n())), ("Rotation", v(n()))]));
                }
            }
        }
        m.val("Solver.defaultLocalPositions", Value::Array(positions))
            .val("Solver.defaultLocalRotations", Value::Array(rotations))
            .set("_drives", list(drives));
        // the solver's state as VRIK's start-up (FinalIK's `OnRead`) leaves it: Resonite doesn't start a VRIK
        // saved without it, the avatar then stays in its rest pose when worn (live test of task 038)
        self.vrik_state(&mut m, chest);
        self.tree()
            .component_with_id(root, "FinalIK.VRIK", id.to_owned())
            .members(m)
            .finish()
    }

    /// VRIK's solver state after its start-up, in root space (the root's rotation is the identity): the start
    /// targets at the bones, the spine's and arms' reference axes, the forearm twist axes (FinalIK's twist
    /// relaxer), the knee bend normal and the footsteps. What VRIKAvatar drives every frame (the targets) only
    /// needs to be sane.
    fn vrik_state(&self, m: &mut Members, chest: Option<SlotId>) {
        use HumanBone as H;
        let rig = &self.rig;
        let pose = |s: SlotId| rig.pose(s);
        let f3 = |v: V3| floats(&v);
        let q4 = |q: Q| floats(&normalize_q(q));
        let hips = pose(rig.slot(H::Hips).unwrap());
        let head = pose(rig.slot(H::Head).unwrap());
        let chest = chest.map_or(hips, pose);
        let root_rot = IDENTITY;
        m.val("Solver.spine.IKPositionHead", f3(head.position))
            .val("Solver.spine.IKRotationHead", q4(head.rotation))
            .val("Solver.spine.IKPositionPelvis", f3(hips.position))
            .val("Solver.spine.IKRotationPelvis", q4(hips.rotation))
            .val(
                "Solver.spine.GoalPositionChest",
                f3(math::add(chest.position, rotate(root_rot, FORWARD))),
            )
            .val("Solver.spine.headHeight", head.position[1])
            .val(
                "Solver.spine.anchorRelativeToHead",
                q4(mul(inverse(head.rotation), root_rot)),
            )
            .val(
                "Solver.spine.pelvisRelativeRotation",
                q4(mul(inverse(head.rotation), hips.rotation)),
            )
            .val(
                "Solver.spine.chestRelativeRotation",
                q4(mul(inverse(head.rotation), chest.rotation)),
            )
            .val(
                "Solver.spine.chestForward",
                f3(normalize(chest.local_dir(FORWARD))),
            )
            .val(
                "Solver.spine.pelvisForward",
                f3(normalize(hips.local_dir(FORWARD))),
            );
        for side in [Side::Left, Side::Right] {
            let arm = match side {
                Side::Left => "leftArm",
                Side::Right => "rightArm",
            };
            let upper = pose(rig.limb(side, Limb::UpperArm).unwrap());
            let fore = pose(rig.limb(side, Limb::LowerArm).unwrap());
            let hand = pose(rig.limb(side, Limb::Hand).unwrap());
            // wrist to palm: the hand's axis nearest the direction away from the forearm
            let along = sub(hand.position, fore.position);
            let wrist_to_palm = nearest_axis(hand, along);
            // palm to thumb: across the hand towards the thumb
            let thumb = rig
                .finger(side, Finger::Thumb)
                .first()
                .map(|(_, s)| pose(*s).position)
                .unwrap_or_else(|| {
                    let k = if side == Side::Left { -1.0 } else { 1.0 };
                    math::add(hand.position, scale(cross(along, UP), k))
                });
            let normal = cross(along, sub(thumb, hand.position));
            let to_thumb = cross(normal, along);
            let palm_to_thumb = nearest_axis(hand, to_thumb);
            // the forearm's twist relaxer: twist axis towards the hand, its cross axis in each bone's frame
            let twist = normalize(fore.local_dir(along));
            let axis = [twist[1], twist[2], twist[0]];
            let world_axis = rotate(fore.rotation, axis);
            m.val(&format!("Solver.{arm}.IKPosition"), f3(hand.position))
                .val(&format!("Solver.{arm}.IKRotation"), q4(hand.rotation))
                .val(&format!("Solver.{arm}.WristToPalmAxis"), f3(wrist_to_palm))
                .val(&format!("Solver.{arm}.PalmToThumbAxis"), f3(palm_to_thumb))
                .val(
                    &format!("Solver.{arm}.chestForwardAxis"),
                    f3(normalize(chest.local_dir(FORWARD))),
                )
                .val(
                    &format!("Solver.{arm}.chestUpAxis"),
                    f3(normalize(chest.local_dir(UP))),
                )
                .val(&format!("Solver.{arm}.forearmTwistAxis"), f3(twist))
                .val(&format!("Solver.{arm}.forearmAxis"), f3(axis))
                .val(
                    &format!("Solver.{arm}.axisRelativeToUpperArm"),
                    f3(normalize(upper.local_dir(world_axis))),
                )
                .val(
                    &format!("Solver.{arm}.axisRelativeToHand"),
                    f3(normalize(hand.local_dir(world_axis))),
                );
        }
        for side in [Side::Left, Side::Right] {
            let (leg, step) = match side {
                Side::Left => ("leftLeg", "_leftFootstep"),
                Side::Right => ("rightLeg", "_rightFootstep"),
            };
            let thigh = pose(rig.limb(side, Limb::UpperLeg).unwrap());
            let calf = pose(rig.limb(side, Limb::LowerLeg).unwrap());
            let foot = pose(rig.limb(side, Limb::Foot).unwrap());
            // the leg's last bone: the toes when mapped (the footsteps and the foot target are on it)
            let last = rig.limb(side, Limb::Toes).map_or(foot, pose);
            // the knee bends forward: the bend normal points right (a straight leg uses the root's right)
            let bend = cross(
                sub(calf.position, thigh.position),
                sub(foot.position, calf.position),
            );
            let bend = if math::length(bend) > 1e-4 && math::dot(bend, [1.0, 0.0, 0.0]) > 0.0 {
                bend
            } else {
                [1.0, 0.0, 0.0]
            };
            m.val(&format!("Solver.{leg}.IKPosition"), f3(last.position))
                .val(&format!("Solver.{leg}.IKRotation"), q4(last.rotation))
                .val(
                    &format!("Solver.{leg}.CalfBendNormal"),
                    f3(normalize(calf.local_dir(bend))),
                )
                .val(&format!("Solver.locomotion.{step}._initialized"), true)
                .val(
                    &format!("Solver.locomotion.{step}.footRelativeToRoot"),
                    q4(mul(inverse(root_rot), last.rotation)),
                )
                .val(
                    &format!("Solver.locomotion.{step}.footGroundHeight"),
                    last.position[1],
                );
        }
    }

    fn hand_metrics(&mut self, root: SlotId) {
        let l = self.rig.limb_pos(Side::Left, Limb::UpperArm).unwrap();
        let r = self.rig.limb_pos(Side::Right, Limb::UpperArm).unwrap();
        let hips = self.rig.pos(HumanBone::Hips).unwrap();
        let arm = |side: Side| {
            let u = self.rig.limb_pos(side, Limb::UpperArm).unwrap();
            let lo = self.rig.limb_pos(side, Limb::LowerArm).unwrap();
            let h = self.rig.limb_pos(side, Limb::Hand).unwrap();
            distance(u, lo) + distance(lo, h)
        };
        let mut m = members::locomotion_animation_hand_metrics();
        m.val("ShoulderSeparation", distance(l, r))
            .val("ShoulderHeight", (l[1] + r[1]) / 2.0)
            .val("ShoulderOffset", (l[2] + r[2]) / 2.0 - hips[2])
            .val("ArmLength", (arm(Side::Left) + arm(Side::Right)) / 2.0);
        self.comp(root, "LocomotionAnimationHandMetrics", m);
    }

    /// A capsule on `slot` from the slot to `to` (root space): offset half way, as long as the bone.
    fn capsule(&mut self, slot: SlotId, to: V3, radius_share: f32) -> f32 {
        let pose = self.rig.pose(slot);
        let local = pose.local_dir(sub(to, pose.position));
        let len = math::length(local);
        let ids = self.capsule_at(slot, scale(local, 0.5), len, len * radius_share, true);
        self.collider(slot, &ids);
        len
    }

    fn capsule_at(
        &mut self,
        slot: SlotId,
        offset: V3,
        height: f32,
        radius: f32,
        enabled: bool,
    ) -> ComponentIds {
        let mut m = members::capsule_collider();
        m.enabled = enabled;
        m.val("Offset", floats(&offset))
            .val("Height", height)
            .val("Radius", radius);
        self.comp(slot, "CapsuleCollider", m)
    }

    /// Records a body collider of `bone` for `VRIKAvatar`, which switches them.
    fn collider(&mut self, bone: SlotId, ids: &ComponentIds) {
        let enabled = ids
            .member("Enabled")
            .expect("a collider has Enabled")
            .to_owned();
        self.colliders.insert(bone, enabled);
    }

    fn body_collider(&mut self, slot: SlotId, left: bool, right: bool) {
        let mut m = members::locomotion_animation_body_collider();
        m.val("IgnoreForLeftHand", left)
            .val("IgnoreForRightHand", right);
        self.comp(slot, "LocomotionAnimationBodyCollider", m);
    }

    fn torso(&mut self) {
        use HumanBone as H;
        let hips = self.rig.slot(H::Hips).unwrap();
        let chest = self.rig.slot(H::Chest).or(self.rig.slot(H::UpperChest));
        let head = self.rig.pos(H::Head).unwrap();
        let hips_to = chest
            .map(|c| self.rig.pose(c).position)
            .or(self.rig.pos(H::Spine))
            .unwrap();
        self.capsule(hips, hips_to, RADIUS_TORSO);
        self.body_collider(hips, false, false);
        if let Some(c) = chest {
            self.capsule(c, head, RADIUS_TORSO);
        }
    }

    fn head(&mut self, vrik_avatar: &str) {
        let head = self.rig.slot(HumanBone::Head).unwrap();
        let pose = self.rig.pose(head);
        let r = distance(self.view, pose.position) * HEAD_RADIUS;
        let mut m = members::sphere_collider();
        m.val("Offset", floats(&scale(pose.local_dir(UP), r)))
            .val("Radius", r);
        let ids = self.comp(head, "SphereCollider", m);
        self.collider(head, &ids);
        // first person: the meshes that move with the head, except the ones the user wants to see. Being listed only
        // lets a mesh follow the head bone's scale below (Unity's `forceMatrixRecalculationPerRender`)
        let head_bones = self.below(head);
        let renderers: Vec<String> = self
            .built
            .meshes
            .iter()
            .zip(&self.settings.shown_in_first_person)
            .filter(|(m, shown)| !**shown && m.bones.iter().any(|b| head_bones.contains(b)))
            .map(|(m, _)| m.renderer.id.clone())
            .collect();
        let mut rto = members::render_transform_override();
        rto.set(
            "SkinnedMeshRenderers",
            refs(renderers.iter().map(String::as_str)),
        )
        // the head scaled to nothing in the wearer's own view: the Avatar Creator leaves it unset, and the head then
        // stays in front of the camera in first person (found in the live test of task 038)
        .val("ScaleOverride", floats(&[0.0; 3]));
        // on by itself, not driven by the head override below: that one turns it off whenever the user is in VR
        // (it is a desktop view helper), which left the head showing in VR (task 048). A `UserView` override only
        // renders for the user wearing the avatar, so the others still see the head
        rto.enabled = true;
        let index = self.tree().component_count(head);
        let rto = self.comp(head, "RenderTransformOverride", rto);
        // kept for the desktop view (it places the head at the view's head pose there); `_overrideEnabled` stays empty
        let mut m = members::avatar_user_view_head_override();
        m.set("RenderTransformOverride", reference(&rto.id))
            .val(
                "PoseFilter",
                doc(vec![
                    ("Target", s(vrik_avatar)),
                    ("Method", s("FilterAvatarHeadPose")),
                ]),
            )
            .set(
                "_posOverride",
                reference(rto.member("PositionOverride").unwrap()),
            )
            .set(
                "_rotOverride",
                reference(rto.member("RotationOverride").unwrap()),
            );
        self.tree()
            .component(head, "CommonAvatar.AvatarUserViewHeadOverride")
            .members(m)
            .finish_at(index);
        self.eyes(head);
        let haptics = self.child_at(head, "Head Haptics", pose);
        self.comp(
            haptics,
            "HeadHapticPointMapper",
            members::head_haptic_point_mapper(),
        );
    }

    /// `slot` and every slot below it.
    fn below(&self, slot: SlotId) -> std::collections::BTreeSet<SlotId> {
        let mut out = std::collections::BTreeSet::new();
        let mut stack = vec![slot];
        while let Some(s) = stack.pop() {
            out.insert(s);
            stack.extend(self.built.builder.tree.children(s));
        }
        out
    }

    fn arm(&mut self, side: Side, frame: HandFrame) {
        let upper = self.rig.limb(side, Limb::UpperArm).unwrap();
        let lower = self.rig.limb(side, Limb::LowerArm).unwrap();
        let hand = self.rig.limb(side, Limb::Hand).unwrap();
        let (lower_pos, hand_pos) = (self.rig.pose(lower).position, self.rig.pose(hand).position);
        self.capsule(upper, lower_pos, RADIUS_LIMB);
        self.body_collider(upper, side == Side::Left, side == Side::Right);
        let forearm = self.capsule(lower, hand_pos, RADIUS_LIMB);
        let controller = frame.rotation();
        let k = frame.length / REF_HAND_LENGTH;
        let x = if side == Side::Left { 1.0 } else { -1.0 };

        // the index fingertip: touch source and vibration (on the last index phalanx, else the hand)
        let index = self.rig.finger(side, Finger::Index);
        let tip = index.last().map_or(hand, |(_, s)| *s);
        let tip_pose = self.rig.pose(tip);
        let tip_dir = match index.as_slice() {
            [.., (_, a), (_, b)] => sub(self.rig.pose(*b).position, self.rig.pose(*a).position),
            [(_, a)] => sub(self.rig.pose(*a).position, hand_pos),
            [] => frame.forward,
        };
        let mut m = members::tip_touch_source();
        m.val("Direction", floats(&normalize(tip_pose.local_dir(tip_dir))));
        let touch = self.comp(tip, "TipTouchSource", m);
        let mut m = members::avatar_user_reference_assigner();
        m.set(
            "References",
            refs([touch.member("AutoUpdateUser").unwrap()]),
        );
        self.comp(tip, "CommonAvatar.AvatarUserReferenceAssigner", m);
        let vibration = self.comp(
            tip,
            "VibrationDeviceRelay",
            members::vibration_device_relay(),
        );

        // the hand
        self.comp(
            hand,
            "LocomotionAnimationColliderBlock",
            members::locomotion_animation_collider_block(),
        );
        let poser = self.hand_poser(side, frame);
        let poser = self.comp(hand, "HandPoser", poser);
        let mut m = members::avatar_hand_data_assigner();
        m.set(
            "TargetReference",
            reference(poser.member("PoseSource").unwrap()),
        )
        .set("TouchSource", reference(&touch.id))
        .set("VibrationRelay", reference(&vibration.id))
        .val("Chirality", side_name(side));
        self.comp(hand, "CommonAvatar.AvatarHandDataAssigner", m);
        let at = |offset: V3, rot: Q| Pose {
            position: math::add(hand_pos, rotate(controller, offset)),
            rotation: normalize_q(mul(controller, rot)),
        };
        for (name, point, o) in TOOL_ANCHORS {
            let s = self.child_at(hand, name, at(scale([o[0] * x, o[1], o[2]], k), IDENTITY));
            let mut m = members::avatar_tool_anchor();
            m.val("AnchorPoint", point);
            self.comp(s, "CommonAvatar.AvatarToolAnchor", m);
            self.parts
                .anchors
                .push((point.to_owned(), side_name(side).to_owned(), s));
        }
        let collider = self.child_at(hand, "Collider", at([0.0; 3], IDENTITY));
        let len = frame.length;
        let mut m = members::box_collider();
        m.val("Offset", floats(&[0.0, 0.0, 0.45 * len]))
            .val("Size", floats(&[1.09 * len, 0.038 * len, 0.9 * len]));
        let ids = self.comp(collider, "BoxCollider", m);
        self.collider(hand, &ids);
        let h = std::f32::consts::FRAC_1_SQRT_2;
        let facets: [(&str, &str, V3, Q); 2] = [
            (
                "Facet Anchor Top",
                "HandTop",
                [0.0, 0.0593, 0.1235],
                [h, 0.0, 0.0, h],
            ),
            (
                "Facet Anchor Bottom",
                "HandBottom",
                [0.0, -0.0741, 0.1235],
                [0.0, h, h, 0.0],
            ),
        ];
        for (name, point, o, r) in facets {
            let s = self.child_at(hand, name, at(scale(o, k), r));
            self.facet(s, &format!("{}{point}", side_name(side)));
        }
        // the forearm's facets: half way along it, above and below
        let mid = scale(math::add(lower_pos, hand_pos), 0.5);
        let off = 0.29 * forearm;
        let forearm_facets: [(&str, &str, f32, Q); 2] = match side {
            Side::Left => [
                ("Facet Anchor Top", "ForearmTop", off, [0.5, -0.5, 0.5, 0.5]),
                (
                    "Facet Anchor Bottom",
                    "ForearmBottom",
                    -off,
                    [0.5, 0.5, 0.5, -0.5],
                ),
            ],
            Side::Right => [
                ("Facet Anchor Top", "ForearmTop", off, [0.5, 0.5, -0.5, 0.5]),
                (
                    "Facet Anchor Bottom",
                    "ForearmBottom",
                    -off,
                    [-0.5, 0.5, 0.5, 0.5],
                ),
            ],
        };
        for (name, point, up, r) in forearm_facets {
            let pose = Pose {
                position: math::add(mid, scale(frame.up, up)),
                rotation: normalize_q(mul(controller, r)),
            };
            let s = self.child_at(lower, name, pose);
            self.facet(s, &format!("{}{point}", side_name(side)));
        }
        // haptics along the arm
        let haptics = self.child_at(upper, "Arm Haptics", self.rig.pose(upper));
        let mut m = members::arm_haptic_point_mapper();
        m.set(
            "BoneChain",
            refs([upper, lower, hand].map(|s| self.built.builder.tree.fields(s).id.as_str())),
        )
        .val("Side", side_name(side));
        self.comp(haptics, "ArmHapticPointMapper", m);
    }

    fn facet(&mut self, slot: SlotId, point: &str) {
        let mut m = members::avatar_facet_anchor();
        m.val("FacetAnchorPoint", point);
        self.comp(slot, "AvatarFacetAnchor", m);
    }

    /// The `HandPoser`: per phalanx its bone, rest rotation, rotation drive and the compensation from the
    /// poser's finger frame (Z along the finger, Y the back of the hand; the thumb's X against its direction) to
    /// the bone's frame.
    fn hand_poser(&self, side: Side, frame: HandFrame) -> Members {
        let hand = self.rig.pose(self.rig.limb(side, Limb::Hand).unwrap());
        let mut m = members::hand_poser();
        m.val("Side", side_name(side))
            .val(
                "HandForward",
                floats(&normalize(hand.local_dir(frame.forward))),
            )
            .val("HandUp", floats(&normalize(hand.local_dir(frame.up))))
            .val(
                "HandRight",
                floats(&normalize(hand.local_dir(frame.right()))),
            );
        let tree = &self.built.builder.tree;
        for f in [
            Finger::Thumb,
            Finger::Index,
            Finger::Middle,
            Finger::Ring,
            Finger::Little,
        ] {
            let key = match f {
                Finger::Thumb => "Thumb",
                Finger::Index => "Index",
                Finger::Middle => "Middle",
                Finger::Ring => "Ring",
                Finger::Little => "Pinky",
            };
            for ph in ["Metacarpal", "Proximal", "Intermediate", "Distal"] {
                m.set(
                    &format!("{key}.{ph}"),
                    obj(vec![
                        ("CoordinateCompensation", v(floats(&IDENTITY))),
                        ("Root", v(n())),
                        ("OriginalRotation", v(floats(&IDENTITY))),
                        ("RotationDrive", v(n())),
                    ]),
                );
            }
            let bones = self.rig.finger_with_metacarpal(side, f);
            for (i, (ph, slot)) in bones.iter().enumerate() {
                let pose = self.rig.pose(*slot);
                let dir = match (bones.get(i + 1), i.checked_sub(1).map(|j| bones[j])) {
                    (Some((_, next)), _) => sub(self.rig.pose(*next).position, pose.position),
                    (None, Some((_, prev))) => sub(pose.position, self.rig.pose(prev).position),
                    (None, None) => sub(pose.position, hand.position),
                };
                let dir = normalize(dir);
                let up = normalize(sub(frame.up, scale(dir, math::dot(frame.up, dir))));
                // The poser's frame of a finger bone: Z along the finger; Y the back of the hand, but for the thumb
                // X is the back of the right hand / the palm side of the left one. The compensation is the bone's
                // rest rotation seen from that frame (frame^-1 * bone). Read the other way (bone^-1 * frame, with a
                // thumb frame fitted to it) it matched the creator's humanoid too, whose finger compensations are
                // half turns and so their own inverse, but a hand whose are not (Dergal: 120 degree turns) had its
                // worn fingers turned by twice that (live test, 2026-12-01)
                let canonical = if f == Finger::Thumb {
                    let back = scale(up, if side == Side::Left { -1.0 } else { 1.0 });
                    from_axes(back, cross(dir, back), dir)
                } else {
                    look_rotation(dir, up)
                };
                let comp = normalize_q(mul(inverse(canonical), pose.rotation));
                let (_, r, _) = tree.transform(*slot);
                let fields = tree.fields(*slot);
                m.set(
                    &format!("{key}.{ph}"),
                    obj(vec![
                        ("CoordinateCompensation", v(floats(&comp))),
                        ("Root", reference(&fields.id)),
                        ("OriginalRotation", v(floats(&r))),
                        ("RotationDrive", reference(&fields.rotation)),
                    ]),
                );
            }
        }
        m
    }

    fn leg(&mut self, side: Side) {
        let upper = self.rig.limb(side, Limb::UpperLeg).unwrap();
        let lower = self.rig.limb(side, Limb::LowerLeg).unwrap();
        let foot = self.rig.limb(side, Limb::Foot).unwrap();
        let (lower_pos, foot_pos) = (self.rig.pose(lower).position, self.rig.pose(foot).position);
        self.capsule(upper, lower_pos, RADIUS_LIMB);
        self.capsule(lower, foot_pos, RADIUS_LIMB);
        if let Some(toes) = self.rig.limb_pos(side, Limb::Toes) {
            self.capsule(foot, toes, RADIUS_FOOT);
        }
        let haptics = self.child_at(upper, "Leg Haptics", self.rig.pose(upper));
        let mut m = members::leg_haptic_point_mapper();
        m.set(
            "BoneChain",
            refs([upper, lower, foot].map(|s| self.built.builder.tree.fields(s).id.as_str())),
        )
        .val("Side", side_name(side));
        self.comp(haptics, "LegHapticPointMapper", m);
    }

    fn torso_haptics(&mut self) {
        use HumanBone as H;
        let hips = self.rig.slot(H::Hips).unwrap();
        let chain: Vec<SlotId> = [H::Hips, H::Spine, H::Chest, H::Neck]
            .into_iter()
            .filter_map(|b| self.rig.slot(b))
            .collect();
        let haptics = self.child_at(hips, "Torso Haptics", self.rig.pose(hips));
        let mut m = members::torso_haptic_point_mapper();
        m.set(
            "BoneChain",
            refs(
                chain
                    .iter()
                    .map(|s| self.built.builder.tree.fields(*s).id.as_str()),
            ),
        );
        self.comp(haptics, "TorsoHapticPointMapper", m);
    }
}

/// The local axis of `pose` (X, Y or Z, signed) nearest the root-space direction `dir` (FinalIK's
/// `AxisTools.GetAxisToDirection`, with the sign towards `dir`).
fn nearest_axis(pose: Pose, dir: V3) -> V3 {
    let local = pose.local_dir(dir);
    let i = (0..3)
        .max_by(|a, b| local[*a].abs().total_cmp(&local[*b].abs()))
        .unwrap_or(0);
    let mut axis = [0.0; 3];
    axis[i] = local[i].signum();
    axis
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::Left => "Left",
        Side::Right => "Right",
    }
}

/// `SimpleAvatarProtection` with no user: `ReassignUserOnPackageImport` makes whoever imports the package its
/// owner.
fn protection() -> Members {
    let mut m = members::simple_avatar_protection();
    m.set("User", obj(vec![("User", v(n())), ("_userId", v(n()))]));
    m
}
