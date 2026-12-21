//! The components the prefabs add, written as the VRChat SDK 3.10.6 and VRCFury 1.1526.0 serialize them
//! (doc/unity_formats.md, components; the field lists are copied from the reference avatar Unity wrote,
//! `tests/fixtures/unity2022-reference`).

use std::fmt::Write as _;

use super::{Obj, Target, num};
use crate::config::{ColliderShape, PbCurve, PbCurveField, PhysBoneSettings};
use crate::unity::UnityGuid;
use crate::unity::meta::yaml_str;
use crate::unity::poiyomi::MATERIAL_FILE_ID;

/// A MonoBehaviour's script (`m_Script`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Script {
    pub file_id: i64,
    pub guid: &'static str,
}

impl Script {
    /// `{fileID: .., guid: .., type: 3}`.
    pub fn reference(&self) -> String {
        format!("{{fileID: {}, guid: {}, type: 3}}", self.file_id, self.guid)
    }
}

/// `VRC.SDK3.Avatars.Components.VRCAvatarDescriptor` in `VRCSDK3A.dll`.
pub const DESCRIPTOR_SCRIPT: Script = Script {
    file_id: 542108242,
    guid: "67cc4cb7839cd3741b63733d5adf0442",
};
/// `VRC.SDK3.Dynamics.PhysBone.Components.VRCPhysBone` in `VRC.SDK3.Dynamics.PhysBone.dll`.
pub const PHYSBONE_SCRIPT: Script = Script {
    file_id: 1661641543,
    guid: "2a2c05204084d904aa4945ccff20d8e5",
};
/// `VRC.SDK3.Dynamics.PhysBone.Components.VRCPhysBoneCollider`, same DLL.
pub const COLLIDER_SCRIPT: Script = Script {
    file_id: -1631200402,
    guid: "2a2c05204084d904aa4945ccff20d8e5",
};
/// `VF.Model.VRCFury` in `VRCFury.cs`.
pub const VRCFURY_SCRIPT: Script = Script {
    file_id: 11500000,
    guid: "d9e94e501a2d4c95bff3d5601013d923",
};
/// The VRCFury version the components are written for (`vrcfuryVersion`).
pub const VRCFURY_VERSION: &str = "1.1526.0";
/// The Unity version VRCFury records (`unityVersion`); one package serves 2022.3 and Unity 6.
pub const SCRIPT_UNITY_VERSION: &str = "2022.3.22f1";

/// One component of a prefab, compared between the Base and a variant by its content.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Component {
    /// What the component is (its id is made from it).
    pub key: String,
    /// The GameObject it sits on.
    pub owner: Obj,
    pub data: Data,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Data {
    Descriptor(Box<Descriptor>),
    PhysBone(Box<PhysBone>),
    Collider(Collider),
    Toggle(VrcToggle),
    Menu(MenuFeature),
}

/// A VRCFury feature that changes the menu VRCFury built from the toggles (applied after them, at
/// `FeatureOrder.MoveMenuItems` / `FinalizeMenu`; paths match menu names with rich text tags ignored).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum MenuFeature {
    /// `SetIcon` (Override Menu Icon): the icon of the menu button at `path`.
    SetIcon { path: String, texture: UnityGuid },
    /// `MoveMenuItem`: renames (moves) the button at `from` to `to` (a colour as rich text).
    Move { from: String, to: String },
    /// `ReorderMenuItem`: puts the button at `path` at `position` in its menu.
    Reorder { path: String, position: i32 },
}

/// The fileID of a texture's `Texture2D` in its asset.
pub(crate) const TEXTURE_FILE_ID: i64 = 2800000;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Descriptor {
    /// View position in the root's space.
    pub view: [f32; 3],
    /// Face mesh and the 15 viseme keys (`None` = not set).
    pub visemes: Option<(String, [Option<String>; 15])>,
    /// Left and right eye bones.
    pub eyes: Option<(String, String)>,
    /// Mesh with the eyelid keys and the blendshape indices of blink, looking up, looking down (-1 = none).
    pub eyelids: Option<(String, [i32; 3])>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PhysBone {
    pub root: String,
    pub ignored: Vec<String>,
    pub settings: PhysBoneSettings,
    /// Keys of the collider components.
    pub colliders: Vec<String>,
    pub endpoint: [f32; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Collider {
    pub shape: ColliderShape,
    pub offset: [f32; 3],
}

/// A VRCFury Toggle (a slider is a toggle with `slider: 1`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct VrcToggle {
    /// Menu path.
    pub name: String,
    /// The submenu path below the top menu (not written; the menu features and the toggle's object are made from
    /// it).
    pub menu: Vec<String>,
    /// The last part of `name`, the name of the toggle's object.
    pub label: String,
    pub saved: bool,
    pub slider: bool,
    pub default_on: bool,
    pub default_slider: f32,
    pub exclusive: Option<String>,
    /// VRCFury's "exclusive off state": on whenever every other toggle of its exclusive tag is off (a cycler's
    /// start option, task 078).
    pub exclusive_off_state: bool,
    /// `hasExitTime`: set on a takeover's toggle (task 128), which keeps VRCFury's direct blend tree optimizer from
    /// merging its layer into the tree on top of every layer (the takeover must stay a layer of its own, after the
    /// toggles').
    pub exit_time: bool,
    pub actions: Vec<Action>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Action {
    /// `ObjectToggleAction`: turn the mesh on (or off) while the toggle is on.
    Object { mesh: String, on: bool },
    /// `BlendShapeAction` on one renderer, weight 0-100.
    BlendShape {
        mesh: String,
        key: String,
        value: f32,
    },
    /// `MaterialAction`: swap one slot.
    Material {
        mesh: String,
        index: usize,
        guid: UnityGuid,
    },
    /// `MaterialPropertyAction`, a float (Poiyomi UV tile discard).
    Property {
        mesh: String,
        property: String,
        value: f32,
    },
    /// `AnimationClipAction`: play an animation clip of the package (a takeover's, task 128).
    Clip { guid: UnityGuid },
}

/// The fileID of an `AnimationClip` in its `.anim` asset.
pub(crate) const CLIP_FILE_ID: i64 = 7400000;

type Refs<'r> = dyn FnMut(&Target) -> String + 'r;

const CURVE_EMPTY: &str = "    serializedVersion: 2\n    m_Curve: []\n    m_PreInfinity: 2\n    m_PostInfinity: 2\n    m_RotationOrder: 4\n";

/// A field's `<name>Curve` body: empty without a used curve, else Unity's AnimationCurve: each key's slopes as its
/// tangent modes give them (`PbCurve::slopes`; Linear the neighbouring segments', task 113) and its `tangentMode`.
fn curve(c: Option<&PbCurve>) -> String {
    let Some(c) = c.filter(|c| !c.keys.is_empty()) else {
        return CURVE_EMPTY.to_owned();
    };
    // a Constant side's slope is infinite, which Unity writes as `Infinity`
    let slope = |m: f32| {
        if m.is_infinite() {
            if m > 0.0 { "Infinity" } else { "-Infinity" }.to_owned()
        } else {
            num(m)
        }
    };
    let mut s = String::from("    serializedVersion: 2\n    m_Curve:\n");
    for (i, key) in c.keys.iter().enumerate() {
        let (inner, outer) = c.slopes(i);
        let _ = write!(
            s,
            "    - serializedVersion: 3\n      time: {}\n      value: {}\n      inSlope: {}\n      outSlope: {}\n      \
             tangentMode: {}\n      weightedMode: 0\n      inWeight: 0.33333334\n      outWeight: 0.33333334\n",
            num(key.time),
            num(key.value),
            slope(inner),
            slope(outer),
            tangent_mode(c, i)
        );
    }
    s.push_str("    m_PreInfinity: 2\n    m_PostInfinity: 2\n    m_RotationOrder: 4\n");
    s
}

/// Unity's `tangentMode` of key `i` (task 116): bit 0 broken, the left mode from bit 1, the right from bit 5. As
/// Unity's editor does, a key with a Linear or Constant side or two different sides is written broken.
fn tangent_mode(c: &PbCurve, i: usize) -> u32 {
    let (left, right) = c.modes(i);
    let broken = c.keys[i].broken || left != right || !left.smooth() || !right.smooth();
    u32::from(broken) | (left.unity() << 1) | (right.unity() << 5)
}

impl Component {
    pub fn script(&self) -> Script {
        match self.data {
            Data::Descriptor(_) => DESCRIPTOR_SCRIPT,
            Data::PhysBone(_) => PHYSBONE_SCRIPT,
            Data::Collider(_) => COLLIDER_SCRIPT,
            Data::Toggle(_) | Data::Menu(_) => VRCFURY_SCRIPT,
        }
    }

    /// The fields after `m_EditorClassIdentifier`. `r` gives the `{fileID: ..}` of a target in the file; `rid`
    /// is the first VRCFury reference id.
    pub fn yaml(&self, r: &mut Refs<'_>, rid: i64) -> String {
        match &self.data {
            Data::Descriptor(d) => descriptor(d, r),
            Data::PhysBone(p) => physbone(p, r),
            Data::Collider(c) => collider(c),
            Data::Toggle(t) => toggle(t, r, rid),
            Data::Menu(m) => menu_feature(m, rid),
        }
    }
}

/// The start of a VRCFury component holding one feature (`content`), up to its `data:` line.
fn vrcfury_header(rid: i64, class: &str) -> String {
    format!(
        "  version: 3\n  unityVersion: {SCRIPT_UNITY_VERSION}\n  vrcfuryVersion: {VRCFURY_VERSION}\n  \
         somethingIsBroken: 0\n  config:\n    features: []\n  content:\n    rid: {rid}\n  references:\n    \
         version: 2\n    RefIds:\n    - rid: {rid}\n      type: {{class: {class}, ns: VF.Model.Feature, asm: VRCFury}}\n      \
         data:\n"
    )
}

/// A menu feature; `version` the feature's latest (`GetLatestVersion` in VRCFury 1.1526.0: SetIcon 1,
/// MoveMenuItem 3, ReorderMenuItem 0), so VRCFury upgrades nothing.
fn menu_feature(m: &MenuFeature, rid: i64) -> String {
    match m {
        MenuFeature::SetIcon { path, texture } => format!(
            "{}        version: 1\n        path: {}\n        icon:\n          version: 1\n          fileID: 0\n          \
             guid: \n          id: \n          objRef: {{fileID: {TEXTURE_FILE_ID}, guid: {texture}, type: 3}}\n",
            vrcfury_header(rid, "SetIcon"),
            yaml_str(path)
        ),
        MenuFeature::Move { from, to } => format!(
            "{}        version: 3\n        fromPath: {}\n        toPath: {}\n",
            vrcfury_header(rid, "MoveMenuItem"),
            yaml_str(from),
            yaml_str(to)
        ),
        MenuFeature::Reorder { path, position } => format!(
            "{}        version: 0\n        path: {}\n        position: {position}\n",
            vrcfury_header(rid, "ReorderMenuItem"),
            yaml_str(path)
        ),
    }
}

fn vec3(v: [f32; 3]) -> String {
    format!("{{x: {}, y: {}, z: {}}}", num(v[0]), num(v[1]), num(v[2]))
}

fn bool01(b: bool) -> u8 {
    u8::from(b)
}

fn descriptor(d: &Descriptor, r: &mut Refs<'_>) -> String {
    let mut s = String::new();
    let (lip_sync, viseme_mesh) = match &d.visemes {
        Some((mesh, _)) => (3, r(&Target::Renderer(mesh.clone()))),
        None => (0, "{fileID: 0}".to_owned()),
    };
    let _ = write!(
        s,
        "  Name: \n  ViewPosition: {}\n  Animations: 0\n  ScaleIPD: 1\n  lipSync: {lip_sync}\n  \
         lipSyncJawBone: {{fileID: 0}}\n  lipSyncJawClosed: {{x: 0, y: 0, z: 0, w: 1}}\n  \
         lipSyncJawOpen: {{x: 0, y: 0, z: 0, w: 1}}\n  VisemeSkinnedMesh: {viseme_mesh}\n  \
         MouthOpenBlendShapeName: Facial_Blends.Jaw_Down\n",
        vec3(d.view)
    );
    match &d.visemes {
        Some((_, names)) => {
            s.push_str("  VisemeBlendShapes:\n");
            for n in names {
                let _ = writeln!(s, "  - {}", yaml_str(n.as_deref().unwrap_or("-none-")));
            }
        }
        None => s.push_str("  VisemeBlendShapes: []\n"),
    }
    let (left, right) = match &d.eyes {
        Some((l, rr)) => (
            r(&Target::Transform(Obj::Bone(l.clone()))),
            r(&Target::Transform(Obj::Bone(rr.clone()))),
        ),
        None => ("{fileID: 0}".to_owned(), "{fileID: 0}".to_owned()),
    };
    let _ = write!(
        s,
        "  unityVersion: \n  portraitCameraPositionOffset: {{x: 0, y: 0, z: 0}}\n  \
         portraitCameraRotationOffset: {{x: 0, y: 1, z: 0, w: -0.00000004371139}}\n  networkIDs: []\n  \
         customExpressions: 0\n  expressionsMenu: {{fileID: 0}}\n  expressionParameters: {{fileID: 0}}\n  \
         enableEyeLook: {}\n  customEyeLookSettings:\n    eyeMovement:\n      confidence: 0.5\n      excitement: 0.5\n    \
         eyeGazeMode: 0\n    leftEye: {left}\n    rightEye: {right}\n",
        bool01(d.eyes.is_some())
    );
    let pair = "      linked: 1\n      left: {x: 0, y: 0, z: 0, w: 0}\n      right: {x: 0, y: 0, z: 0, w: 0}\n";
    for k in [
        "eyesLookingStraight",
        "eyesLookingUp",
        "eyesLookingDown",
        "eyesLookingLeft",
        "eyesLookingRight",
    ] {
        let _ = write!(s, "    {k}:\n{pair}");
    }
    let (eyelid_type, eyelid_mesh, packed) = match &d.eyelids {
        Some((mesh, idx)) => (
            2,
            r(&Target::Renderer(mesh.clone())),
            idx.iter()
                .map(|i| {
                    i.to_le_bytes()
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect::<String>()
                })
                .collect::<String>(),
        ),
        None => (0, "{fileID: 0}".to_owned(), String::new()),
    };
    let _ = write!(
        s,
        "    eyelidType: {eyelid_type}\n    upperLeftEyelid: {{fileID: 0}}\n    upperRightEyelid: {{fileID: 0}}\n    \
         lowerLeftEyelid: {{fileID: 0}}\n    lowerRightEyelid: {{fileID: 0}}\n"
    );
    let lid = "        linked: 1\n        left: {x: 0, y: 0, z: 0, w: 0}\n        right: {x: 0, y: 0, z: 0, w: 0}\n";
    for k in [
        "eyelidsDefault",
        "eyelidsClosed",
        "eyelidsLookingUp",
        "eyelidsLookingDown",
    ] {
        let _ = write!(s, "    {k}:\n      upper:\n{lid}      lower:\n{lid}");
    }
    let _ = write!(
        s,
        "    eyelidsSkinnedMesh: {eyelid_mesh}\n    eyelidsBlendshapes: {packed}\n  customizeAnimationLayers: 0\n  \
         baseAnimationLayers: []\n  specialAnimationLayers: []\n  AnimationPreset: {{fileID: 0}}\n  \
         animationHashSet: []\n  autoFootsteps: 1\n  autoLocomotion: 1\n"
    );
    for c in [
        "head",
        "torso",
        "footR",
        "footL",
        "handR",
        "handL",
        "fingerIndexL",
        "fingerMiddleL",
        "fingerRingL",
        "fingerLittleL",
        "fingerIndexR",
        "fingerMiddleR",
        "fingerRingR",
        "fingerLittleR",
    ] {
        let _ = write!(
            s,
            "  collider_{c}:\n    isMirrored: 1\n    state: 0\n    transform: {{fileID: 0}}\n    radius: 0\n    \
             height: 0\n    position: {{x: 0, y: 0, z: 0}}\n    rotation: {{x: 0, y: 0, z: 0, w: 1}}\n"
        );
    }
    s.push_str(
        "  enableFaceTracking: 0\n  useAllTrackingKeys: 0\n  faceTrackingMeshes: []\n  \
         faceTrackingBlendshapesSetList: []\n  faceTrackingParameterBehaviors: []\n  visemeDampenMode: 0\n  \
         visemeDampenAmount: 0\n",
    );
    s
}

fn physbone(p: &PhysBone, r: &mut Refs<'_>) -> String {
    let v = &p.settings;
    let mut s = String::from(
        "  foldout_transforms: 1\n  foldout_forces: 1\n  foldout_collision: 1\n  foldout_stretchsquish: 1\n  \
         foldout_limits: 1\n  foldout_grabpose: 1\n  foldout_options: 1\n  foldout_gizmos: 0\n  version: 1\n",
    );
    let _ = writeln!(s, "  integrationType: {}", v.integration as u8);
    let _ = writeln!(
        s,
        "  rootTransform: {}",
        r(&Target::Transform(Obj::Bone(p.root.clone())))
    );
    if p.ignored.is_empty() {
        s.push_str("  ignoreTransforms: []\n");
    } else {
        s.push_str("  ignoreTransforms:\n");
        for b in &p.ignored {
            let _ = writeln!(s, "  - {}", r(&Target::Transform(Obj::Bone(b.clone()))));
        }
    }
    let _ = write!(
        s,
        "  ignoreOtherPhysBones: 1\n  endpointPosition: {}\n  multiChildType: {}\n",
        vec3(p.endpoint),
        v.multi_child as u8
    );
    let value = |s: &mut String, f: PbCurveField, x: f32| {
        let name = f.unity_name();
        let _ = write!(
            s,
            "  {name}: {}\n  {name}Curve:\n{}",
            num(x),
            curve(v.curves.used(f))
        );
    };
    value(&mut s, PbCurveField::Pull, v.pull);
    value(&mut s, PbCurveField::Spring, v.spring);
    value(&mut s, PbCurveField::Stiffness, v.stiffness);
    value(&mut s, PbCurveField::Gravity, v.gravity);
    value(&mut s, PbCurveField::GravityFalloff, v.gravity_falloff);
    let _ = writeln!(s, "  immobileType: {}", v.immobile_type as u8);
    value(&mut s, PbCurveField::Immobile, v.immobile);
    // hands: the wearer's (self) and others'; both: on, neither: off, else by the filter; colliders always act
    let (me, them) = (v.allow_self_collision, v.allow_others_collision);
    let collision = match (me, them) {
        (true, true) => 1,
        (false, false) => 0,
        _ => 2,
    };
    let _ = write!(
        s,
        "  allowCollision: {collision}\n  collisionFilter:\n    allowSelf: {}\n    allowOthers: {}\n    \
         contentTypes: -1\n",
        bool01(me),
        bool01(them)
    );
    value(&mut s, PbCurveField::Radius, v.radius);
    if p.colliders.is_empty() {
        s.push_str("  colliders: []\n");
    } else {
        s.push_str("  colliders:\n");
        for c in &p.colliders {
            let _ = writeln!(s, "  - {}", r(&Target::Component(c.clone())));
        }
    }
    let _ = writeln!(s, "  limitType: {}", v.limit as u8);
    value(&mut s, PbCurveField::MaxAngleX, v.max_angle_x);
    value(&mut s, PbCurveField::MaxAngleZ, v.max_angle_z);
    let _ = write!(
        s,
        "  limitRotation: {}\n  limitRotationXCurve:\n{}  limitRotationYCurve:\n{}  limitRotationZCurve:\n{}",
        vec3(v.limit_rotation),
        curve(v.curves.used(PbCurveField::LimitRotationX)),
        curve(v.curves.used(PbCurveField::LimitRotationY)),
        curve(v.curves.used(PbCurveField::LimitRotationZ))
    );
    let _ = write!(
        s,
        "  allowGrabbing: {}\n  grabFilter:\n    allowSelf: 1\n    allowOthers: 1\n    contentTypes: -1\n  \
         allowPosing: {}\n  poseFilter:\n    allowSelf: 1\n    allowOthers: 1\n    contentTypes: -1\n  \
         snapToHand: {}\n  grabMovement: {}\n",
        bool01(v.allow_grabbing),
        bool01(v.allow_posing),
        bool01(v.snap_to_hand),
        num(v.grab_movement)
    );
    value(&mut s, PbCurveField::MaxStretch, v.max_stretch);
    value(&mut s, PbCurveField::MaxSquish, v.max_squish);
    value(&mut s, PbCurveField::StretchMotion, v.stretch_motion);
    let _ = write!(
        s,
        "  isAnimated: {}\n  resetWhenDisabled: {}\n  parameter: {}\n  showGizmos: 1\n  boneOpacity: 0.5\n  \
         limitOpacity: 0.5\n",
        bool01(v.is_animated),
        bool01(v.reset_when_disabled),
        // empty as Unity writes it, not quoted
        if v.parameter.is_empty() {
            String::new()
        } else {
            yaml_str(&v.parameter)
        }
    );
    s
}

fn collider(c: &Collider) -> String {
    let (shape, radius, height) = match c.shape {
        ColliderShape::Sphere { radius } => (0, radius, 0.0),
        ColliderShape::Capsule { radius, height } => (1, radius, height),
        ColliderShape::Plane => (2, 0.0, 0.0),
    };
    format!(
        "  rootTransform: {{fileID: 0}}\n  shapeType: {shape}\n  insideBounds: 0\n  radius: {}\n  height: {}\n  \
         position: {}\n  rotation: {{x: 0, y: 0, z: 0, w: 1}}\n  bonesAsSpheres: 0\n  globalCollision: 0\n  \
         globalCollisionAllowSelf: 1\n  globalCollisionAllowOthers: 1\n  globalCollisionFlags: 0\n  \
         _globalCollisionSerializationVersion: 1\n",
        num(radius),
        num(height),
        vec3(c.offset)
    )
}

const ACTION_FLAGS: &str = "        desktopActive: 0\n        androidActive: 0\n        localOnly: 0\n        remoteOnly: 0\n";

fn toggle(t: &VrcToggle, r: &mut Refs<'_>, rid: i64) -> String {
    let mut s = format!(
        "  version: 3\n  unityVersion: {SCRIPT_UNITY_VERSION}\n  vrcfuryVersion: {VRCFURY_VERSION}\n  \
         somethingIsBroken: 0\n  config:\n    features: []\n  content:\n    rid: {rid}\n  references:\n    \
         version: 2\n    RefIds:\n    - rid: {rid}\n      type: {{class: Toggle, ns: VF.Model.Feature, asm: VRCFury}}\n      \
         data:\n        version: 3\n        name: {}\n        state:\n          actions:\n",
        yaml_str(&t.name)
    );
    for i in 0..t.actions.len() {
        let _ = writeln!(s, "          - rid: {}", rid + 1 + i as i64);
    }
    let (enable_tag, tag) = match &t.exclusive {
        Some(tag) => (1, yaml_str(tag)),
        None => (0, String::new()),
    };
    let _ = write!(
        s,
        "        saved: {}\n        slider: {}\n        sliderBitWidthOverride: 0\n        sliderInactiveAtZero: 0\n        \
         securityEnabled: 0\n        defaultOn: {}\n        includeInRest: 0\n        exclusiveOffState: {}\n        \
         enableExclusiveTag: {enable_tag}\n        exclusiveTag: {tag}\n        resetPhysbones: []\n        \
         hasExitTime: {}\n        enableIcon: 0\n        icon:\n          version: 1\n          fileID: 0\n          \
         guid: \n          id: \n          objRef: {{fileID: 0}}\n        enableDriveGlobalParam: 0\n        \
         driveGlobalParam: \n        separateLocal: 0\n        localState:\n          actions: []\n        \
         hasTransition: 0\n        transitionStateIn:\n          actions: []\n        transitionStateOut:\n          \
         actions: []\n        transitionTimeIn: 0\n        transitionTimeOut: 0\n        localTransitionStateIn:\n          \
         actions: []\n        localTransitionStateOut:\n          actions: []\n        localTransitionTimeIn: 0\n        \
         localTransitionTimeOut: 0\n        simpleOutTransition: 1\n        defaultSliderValue: {}\n        \
         useGlobalParam: 0\n        globalParam: \n        holdButton: 0\n        invertRestLogic: 0\n        \
         expandIntoTransition: 1\n",
        bool01(t.saved),
        bool01(t.slider),
        bool01(t.default_on),
        bool01(t.exclusive_off_state),
        bool01(t.exit_time),
        num(t.default_slider),
    );
    for (i, a) in t.actions.iter().enumerate() {
        let id = rid + 1 + i as i64;
        let (class, version, fields) = match a {
            Action::Object { mesh, on } => (
                "ObjectToggleAction",
                1,
                format!(
                    "        obj: {}\n        mode: {}\n",
                    r(&Target::Go(Obj::Mesh(mesh.clone()))),
                    if *on { 0 } else { 1 }
                ),
            ),
            Action::BlendShape { mesh, key, value } => (
                "BlendShapeAction",
                0,
                format!(
                    "        blendShape: {}\n        blendShapeValue: {}\n        renderer: {}\n        allRenderers: 0\n",
                    yaml_str(key),
                    num(*value),
                    r(&Target::Renderer(mesh.clone()))
                ),
            ),
            Action::Material { mesh, index, guid } => (
                "MaterialAction",
                1,
                format!(
                    "        obj: {{fileID: 0}}\n        renderer: {}\n        materialIndex: {index}\n        mat:\n          \
                     version: 1\n          fileID: 0\n          guid: \n          id: \n          objRef: {{fileID: \
                     {MATERIAL_FILE_ID}, guid: {guid}, type: 2}}\n",
                    r(&Target::Renderer(mesh.clone()))
                ),
            ),
            Action::Clip { guid } => (
                "AnimationClipAction",
                0,
                format!(
                    "        clip:\n          version: 1\n          fileID: 0\n          guid: \n          id: \n          \
                     objRef: {{fileID: {CLIP_FILE_ID}, guid: {guid}, type: 2}}\n"
                ),
            ),
            Action::Property {
                mesh,
                property,
                value,
            } => (
                "MaterialPropertyAction",
                2,
                format!(
                    "        renderer: {{fileID: 0}}\n        renderer2: {}\n        affectAllMeshes: 0\n        \
                     propertyName: {property}\n        propertyType: 0\n        value: {}\n        \
                     valueVector: {{x: 0, y: 0, z: 0, w: 0}}\n        valueColor: {{r: 1, g: 1, b: 1, a: 1}}\n",
                    r(&Target::Go(Obj::Mesh(mesh.clone()))),
                    num(*value)
                ),
            ),
        };
        let _ = write!(
            s,
            "    - rid: {id}\n      type: {{class: {class}, ns: VF.Model.StateAction, asm: VRCFury}}\n      data:\n        \
             version: {version}\n{ACTION_FLAGS}{fields}"
        );
    }
    s
}
