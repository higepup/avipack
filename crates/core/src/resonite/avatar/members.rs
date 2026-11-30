//! Every member of the avatar components, in the order and with the values Resonite's Avatar Creator wrote for
//! the reference avatar (`tests/fixtures/resonite/avatar/humanoid-creator.resonitepackage`, Resonite
//! 2026.11.26.1331). References are null here; [`super`] fills them in and sets what it derives from the model
//! through [`Members::set`]. Written once from the reference's dump; a test compares every member key and shape
//! with the reference, so a new Resonite version that adds a member shows up there.

use crate::resonite::bson::{Doc, Value};
pub use crate::resonite::record::{M, Members};

pub fn v(x: Value) -> M {
    M::V(x)
}
pub fn obj(m: Vec<(&str, M)>) -> M {
    M::Obj(m.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}
pub fn list(m: Vec<M>) -> M {
    M::List(m)
}
pub fn dict(m: Vec<(&str, M)>) -> M {
    M::Dict(m.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}
pub fn np() -> M {
    M::NonPersistent
}
pub fn n() -> Value {
    Value::Null
}
pub fn b(x: bool) -> Value {
    Value::Bool(x)
}
pub fn i(x: i32) -> Value {
    Value::Int32(x)
}
pub fn fv(x: f32) -> Value {
    Value::float(x)
}
pub fn s(x: &str) -> Value {
    Value::str(x)
}
pub fn fa(x: &[f32]) -> Value {
    Value::floats(x)
}
pub fn col(c: [f32; 4], profile: &str) -> Value {
    let mut v: Vec<Value> = c.iter().map(|f| Value::float(*f)).collect();
    v.push(Value::str(profile));
    Value::Array(v)
}
pub fn arr(x: Vec<Value>) -> Value {
    Value::Array(x)
}
pub fn doc(x: Vec<(&str, Value)>) -> Value {
    let mut d = Doc::new();
    for (k, v) in x {
        d.push(k, v);
    }
    Value::Document(d)
}

/// `VRIK` as the Avatar Creator writes it (UpdateOrder -5000).
pub fn vrik() -> Members {
    Members::new(
        -5000,
        true,
        vec![
            ("AutoUpdate", v(b(false))),
            ("FixTransformsEnabled", v(b(true))),
            (
                "Solver",
                obj(vec![
                    ("IKPosition", v(fa(&[0.0, 0.0, 0.0]))),
                    ("IKPositionWeight", v(fv(1.0))),
                    ("SimulationSpace", v(n())),
                    ("OffsetSpace", v(n())),
                    ("_initiated", v(b(true))),
                    ("OnPreInitiate", v(doc(vec![("Target", n())]))),
                    ("OnPostInitiate", v(doc(vec![("Target", n())]))),
                    (
                        "OnPreUpdate",
                        v(doc(vec![("Target", n()), ("Method", s("OnPreSolve"))])),
                    ),
                    (
                        "OnPostUpdate",
                        v(doc(vec![("Target", n()), ("Method", s("OnPostSolve"))])),
                    ),
                    ("root", v(n())),
                    (
                        "BoneReferences",
                        obj(vec![
                            ("root", v(n())),
                            ("pelvis", v(n())),
                            ("spine", v(n())),
                            ("chest", v(n())),
                            ("neck", v(n())),
                            ("head", v(n())),
                            ("leftShoulder", v(n())),
                            ("leftUpperArm", v(n())),
                            ("leftForearm", v(n())),
                            ("leftHand", v(n())),
                            ("rightShoulder", v(n())),
                            ("rightUpperArm", v(n())),
                            ("rightForearm", v(n())),
                            ("rightHand", v(n())),
                            ("leftThigh", v(n())),
                            ("leftCalf", v(n())),
                            ("leftFoot", v(n())),
                            ("leftToes", v(n())),
                            ("rightThigh", v(n())),
                            ("rightCalf", v(n())),
                            ("rightFoot", v(n())),
                            ("rightToes", v(n())),
                        ]),
                    ),
                    ("defaultLocalPositions", v(arr(vec![]))),
                    ("defaultLocalRotations", v(arr(vec![]))),
                    ("DebugVisuals", v(b(false))),
                    ("PlantFeet", v(b(false))),
                    (
                        "spine",
                        obj(vec![
                            ("Initiated", v(b(true))),
                            ("HeadTarget", v(n())),
                            ("PelvisTarget", v(n())),
                            ("PositionWeight", v(fv(1.0))),
                            ("RotationWeight", v(fv(1.0))),
                            ("PelvisPositionWeight", v(fv(0.0))),
                            ("PelvisRotationWeight", v(fv(0.0))),
                            ("ChestGoal", v(n())),
                            ("ChestGoalWeight", v(fv(0.0))),
                            ("MinHeadHeight", v(fv(0.47900003))),
                            ("BodyPosStiffness", v(fv(1.0))),
                            ("BodyRotStiffness", v(fv(0.1))),
                            ("NeckStiffness", v(fv(0.2))),
                            ("RotateChestByHands", v(fv(1.0))),
                            ("ChestClampWeight", v(fv(0.5))),
                            ("HeadClampWeight", v(fv(0.4))),
                            ("MoveBodyBackWhenCrouching", v(fv(0.5))),
                            ("MaintainPelvisPosition", v(fv(0.2))),
                            ("MaxRootAngle", v(fv(25.0))),
                            (
                                "IKPositionHead",
                                v(fa(&[-2.3841858e-07, 1.5500011, 4.7683716e-07])),
                            ),
                            ("IKRotationHead", v(fa(&[0.0, 1.937151e-06, 0.0, 1.0]))),
                            (
                                "IKPositionPelvis",
                                v(fa(&[-1.8912046, 3.1364331, -3.6712515])),
                            ),
                            ("IKRotationPelvis", v(fa(&[0.0, 1.0, 0.0, -4.3711395e-08]))),
                            (
                                "GoalPositionChest",
                                v(fa(&[-1.8912047, 3.2673233, -4.6712513])),
                            ),
                            ("headHeight", v(fv(1.5500002))),
                            (
                                "anchorRelativeToHead",
                                v(fa(&[0.0, -7.1054274e-15, 0.0, 1.0])),
                            ),
                            ("pelvisRelativeRotation", v(fa(&[0.0, 0.0, 0.0, 1.0]))),
                            ("chestRelativeRotation", v(fa(&[0.0, 0.0, 0.0, 1.0]))),
                            ("chestForward", v(fa(&[-1.4210855e-14, 0.0, 1.0]))),
                            ("pelvisForward", v(fa(&[-1.4210855e-14, 0.0, 1.0]))),
                        ]),
                    ),
                    (
                        "leftArm",
                        obj(vec![
                            ("Initiated", v(b(true))),
                            ("Target", v(n())),
                            ("BendGoal", v(n())),
                            ("PositionWeight", v(fv(1.0))),
                            ("RotationWeight", v(fv(1.0))),
                            ("ShoulderRotationModeSetting", v(s("YawPitch"))),
                            ("ShoulderRotationWeight", v(fv(0.3333))),
                            ("BendGoalWeight", v(fv(0.0))),
                            ("SwivelOffset", v(fv(0.0))),
                            ("WristToPalmAxis", v(fa(&[0.0, 1.0, 0.0]))),
                            ("PalmToThumbAxis", v(fa(&[-1.0, -0.0, -0.0]))),
                            ("ArmLengthMlp", v(fv(1.0))),
                            (
                                "StretchCurve",
                                v(arr(vec![
                                    doc(vec![
                                        ("Time", fv(0.0)),
                                        ("Value", fv(0.0)),
                                        ("LeftTangent", fv(0.0)),
                                        ("RightTangent", fv(0.0)),
                                    ]),
                                    doc(vec![
                                        ("Time", fv(0.9)),
                                        ("Value", fv(0.0)),
                                        ("LeftTangent", fv(0.0)),
                                        ("RightTangent", fv(0.5)),
                                    ]),
                                    doc(vec![
                                        ("Time", fv(1.1)),
                                        ("Value", fv(0.1)),
                                        ("LeftTangent", fv(-0.5)),
                                        ("RightTangent", fv(0.0)),
                                    ]),
                                ])),
                            ),
                            ("IKPosition", v(fa(&[-0.6207521, 1.4386768, 0.010147572]))),
                            (
                                "IKRotation",
                                v(fa(&[-0.49999997, 0.4999999, 0.50000006, 0.49999994])),
                            ),
                            ("BendGoalPosition", v(fa(&[0.0, 0.0, 0.0]))),
                            ("TwistRelaxWeight", v(fv(1.0))),
                            ("TwistCrossfade", v(fv(0.5))),
                            ("TwistAngleOffset", v(fv(0.0))),
                            ("chestForwardAxis", v(fa(&[-1.4210855e-14, 0.0, 1.0]))),
                            ("chestUpAxis", v(fa(&[0.0, 1.0, 0.0]))),
                            (
                                "forearmTwistAxis",
                                v(fa(&[-1.1920929e-07, 1.0, 8.940697e-08])),
                            ),
                            ("forearmAxis", v(fa(&[1.0, 8.940697e-08, -1.1920929e-07]))),
                            (
                                "axisRelativeToUpperArm",
                                v(fa(&[0.99999994, 2.9802301e-08, 0.0])),
                            ),
                            (
                                "axisRelativeToHand",
                                v(fa(&[1.0, -5.960466e-08, -5.960466e-08])),
                            ),
                        ]),
                    ),
                    (
                        "rightArm",
                        obj(vec![
                            ("Initiated", v(b(true))),
                            ("Target", v(n())),
                            ("BendGoal", v(n())),
                            ("PositionWeight", v(fv(1.0))),
                            ("RotationWeight", v(fv(1.0))),
                            ("ShoulderRotationModeSetting", v(s("YawPitch"))),
                            ("ShoulderRotationWeight", v(fv(0.3333))),
                            ("BendGoalWeight", v(fv(0.0))),
                            ("SwivelOffset", v(fv(0.0))),
                            ("WristToPalmAxis", v(fa(&[0.0, 1.0, 0.0]))),
                            ("PalmToThumbAxis", v(fa(&[1.0, 0.0, 0.0]))),
                            ("ArmLengthMlp", v(fv(1.0))),
                            (
                                "StretchCurve",
                                v(arr(vec![
                                    doc(vec![
                                        ("Time", fv(0.0)),
                                        ("Value", fv(0.0)),
                                        ("LeftTangent", fv(0.0)),
                                        ("RightTangent", fv(0.0)),
                                    ]),
                                    doc(vec![
                                        ("Time", fv(0.9)),
                                        ("Value", fv(0.0)),
                                        ("LeftTangent", fv(0.0)),
                                        ("RightTangent", fv(0.5)),
                                    ]),
                                    doc(vec![
                                        ("Time", fv(1.1)),
                                        ("Value", fv(0.1)),
                                        ("LeftTangent", fv(-0.5)),
                                        ("RightTangent", fv(0.0)),
                                    ]),
                                ])),
                            ),
                            ("IKPosition", v(fa(&[0.60480833, 1.4386773, 0.010146618]))),
                            (
                                "IKRotation",
                                v(fa(&[0.4999998, 0.49999997, 0.5000001, -0.4999999])),
                            ),
                            ("BendGoalPosition", v(fa(&[0.0, 0.0, 0.0]))),
                            ("TwistRelaxWeight", v(fv(1.0))),
                            ("TwistCrossfade", v(fv(0.5))),
                            ("TwistAngleOffset", v(fv(0.0))),
                            ("chestForwardAxis", v(fa(&[-1.4210855e-14, 0.0, 1.0]))),
                            ("chestUpAxis", v(fa(&[0.0, 1.0, 0.0]))),
                            (
                                "forearmTwistAxis",
                                v(fa(&[1.1920929e-07, 1.0, 2.9802322e-08])),
                            ),
                            ("forearmAxis", v(fa(&[1.0, 2.9802322e-08, 1.1920929e-07]))),
                            (
                                "axisRelativeToUpperArm",
                                v(fa(&[1.0, -8.940695e-08, 2.9802308e-08])),
                            ),
                            (
                                "axisRelativeToHand",
                                v(fa(&[1.0000001, 1.4901161e-07, 3.874302e-07])),
                            ),
                        ]),
                    ),
                    (
                        "leftLeg",
                        obj(vec![
                            ("Initiated", v(b(true))),
                            ("Target", v(n())),
                            ("BendGoalPosition", v(fa(&[0.0, 0.0, 0.0]))),
                            ("BendGoal", v(n())),
                            ("PositionWeight", v(fv(1.0))),
                            ("RotationWeight", v(fv(1.0))),
                            ("BendGoalWeight", v(fv(0.0))),
                            ("SwivelOffset", v(fv(0.0))),
                            ("CalfBendNormal", v(fa(&[1.0, 0.0, -2.3849758e-08]))),
                            ("IKPosition", v(fa(&[-0.24326424, 0.0860896, -0.005983843]))),
                            (
                                "IKRotation",
                                v(fa(&[-0.029954802, -0.6001023, -0.7992372, -0.014132295])),
                            ),
                        ]),
                    ),
                    (
                        "rightLeg",
                        obj(vec![
                            ("Initiated", v(b(true))),
                            ("Target", v(n())),
                            ("BendGoalPosition", v(fa(&[0.0, 0.0, 0.0]))),
                            ("BendGoal", v(n())),
                            ("PositionWeight", v(fv(1.0))),
                            ("RotationWeight", v(fv(1.0))),
                            ("BendGoalWeight", v(fv(0.0))),
                            ("SwivelOffset", v(fv(0.0))),
                            ("CalfBendNormal", v(fa(&[1.0, 0.0, -2.3849758e-08]))),
                            ("IKPosition", v(fa(&[0.09485641, 0.21260926, 0.09589694]))),
                            (
                                "IKRotation",
                                v(fa(&[0.018582528, -0.5670494, -0.82066983, 0.06790113])),
                            ),
                        ]),
                    ),
                    (
                        "locomotion",
                        obj(vec![
                            ("Weight", v(fv(1.0))),
                            ("FootDistance", v(fv(0.2999999))),
                            ("StepThreshold", v(fv(0.39989984))),
                            ("AngleThreshold", v(fv(60.0))),
                            ("ComAngleMlp", v(fv(1.0))),
                            ("MaxVelocity", v(fv(0.4))),
                            ("VelocityFactor", v(fv(0.4))),
                            ("MaxLegStretch", v(fv(1.0))),
                            ("RootSpeed", v(fv(20.0))),
                            ("StepSpeed", v(fv(3.0))),
                            (
                                "StepHeight",
                                v(arr(vec![
                                    doc(vec![
                                        ("Time", fv(0.0)),
                                        ("Value", fv(0.0)),
                                        ("LeftTangent", fv(0.0)),
                                        ("RightTangent", fv(0.0)),
                                    ]),
                                    doc(vec![
                                        ("Time", fv(0.5)),
                                        ("Value", fv(0.03)),
                                        ("LeftTangent", fv(-0.06)),
                                        ("RightTangent", fv(0.03)),
                                    ]),
                                    doc(vec![
                                        ("Time", fv(1.0)),
                                        ("Value", fv(0.0)),
                                        ("LeftTangent", fv(0.06)),
                                        ("RightTangent", fv(0.0)),
                                    ]),
                                ])),
                            ),
                            (
                                "HeelHeight",
                                v(arr(vec![
                                    doc(vec![
                                        ("Time", fv(0.0)),
                                        ("Value", fv(0.0)),
                                        ("LeftTangent", fv(0.0)),
                                        ("RightTangent", fv(0.0)),
                                    ]),
                                    doc(vec![
                                        ("Time", fv(0.5)),
                                        ("Value", fv(0.03)),
                                        ("LeftTangent", fv(-0.06)),
                                        ("RightTangent", fv(0.03)),
                                    ]),
                                    doc(vec![
                                        ("Time", fv(1.0)),
                                        ("Value", fv(0.0)),
                                        ("LeftTangent", fv(0.06)),
                                        ("RightTangent", fv(0.0)),
                                    ]),
                                ])),
                            ),
                            ("RelaxLegTwistMinAngle", v(fv(20.0))),
                            ("RelaxLegTwistSpeed", v(fv(400.0))),
                            ("StepInterpolation", v(s("InOutSine"))),
                            ("Offset", v(fa(&[0.0, 0.0, 0.0]))),
                            ("LeftFootOffset", v(fa(&[0.0, 0.0, 0.0]))),
                            ("RightFootOffset", v(fa(&[0.0, 0.0, 0.0]))),
                            ("OnLeftFootstep", v(doc(vec![("Target", n())]))),
                            ("OnRightFootstep", v(doc(vec![("Target", n())]))),
                            (
                                "_leftFootstep",
                                obj(vec![
                                    ("_initialized", v(b(true))),
                                    (
                                        "footRelativeToRoot",
                                        v(fa(&[
                                            -4.0917396e-08,
                                            -0.70710695,
                                            -0.70710677,
                                            -4.09174e-08,
                                        ])),
                                    ),
                                    ("footGroundHeight", v(fv(0.01999998))),
                                ]),
                            ),
                            (
                                "_rightFootstep",
                                obj(vec![
                                    ("_initialized", v(b(true))),
                                    (
                                        "footRelativeToRoot",
                                        v(fa(&[
                                            -4.0917396e-08,
                                            -0.70710695,
                                            -0.70710677,
                                            -4.09174e-08,
                                        ])),
                                    ),
                                    ("footGroundHeight", v(fv(0.020000458))),
                                ]),
                            ),
                        ]),
                    ),
                    ("ForwardFlipped", v(b(false))),
                    ("ForceRootHeight", v(fv(0.0))),
                    ("LocomotionPositionOffset", v(fa(&[0.0, 0.0, 0.0]))),
                    ("DefaultRootPosition", v(fa(&[0.0, 0.0, 0.0]))),
                    ("DefaultRootRotation", v(fa(&[0.0, 0.0, 0.0, 1.0]))),
                ]),
            ),
            ("componentInitiated", v(b(true))),
            (
                "_drives",
                list(vec![
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                    obj(vec![("Position", v(n())), ("Rotation", v(n()))]),
                ]),
            ),
        ],
    )
}

/// `ObjectRoot` as the Avatar Creator writes it (UpdateOrder 0).
pub fn object_root() -> Members {
    Members::new(0, true, vec![])
}

/// `Rig` as the Avatar Creator writes it (UpdateOrder 0).
pub fn rig() -> Members {
    Members::new(0, true, vec![("Bones", list(vec![]))])
}

/// `MeshRendererMaterialRelay` as the Avatar Creator writes it (UpdateOrder 0).
pub fn mesh_renderer_material_relay() -> Members {
    Members::new(
        0,
        true,
        vec![("Renderers", list(vec![])), ("_renderer", np())],
    )
}

/// `LocomotionAnimationFeetMetrics` as the Avatar Creator writes it (UpdateOrder 0).
pub fn locomotion_animation_feet_metrics() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("Space", v(s("Local"))),
            ("FeetSeparation", v(fv(0.19999981))),
            ("FeetBackwardsOffset", v(n())),
            ("FootHeight", v(n())),
            ("FootFrontOffset", v(n())),
            ("FootBackOffset", v(n())),
        ],
    )
}

/// `BipedRig` as the Avatar Creator writes it (UpdateOrder 0).
pub fn biped_rig() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("ForwardAxis", v(fa(&[8.742278e-08, 0.0, -0.99999994]))),
            (
                "Bones",
                dict(vec![
                    ("Hips", v(n())),
                    ("Spine", v(n())),
                    ("Chest", v(n())),
                    ("Neck", v(n())),
                    ("Head", v(n())),
                    ("LeftEye", v(n())),
                    ("RightEye", v(n())),
                    ("LeftShoulder", v(n())),
                    ("LeftUpperArm", v(n())),
                    ("LeftLowerArm", v(n())),
                    ("LeftHand", v(n())),
                    ("LeftThumb_Distal", v(n())),
                    ("LeftThumb_Proximal", v(n())),
                    ("LeftThumb_Metacarpal", v(n())),
                    ("RightShoulder", v(n())),
                    ("RightUpperArm", v(n())),
                    ("RightLowerArm", v(n())),
                    ("RightHand", v(n())),
                    ("LeftUpperLeg", v(n())),
                    ("LeftLowerLeg", v(n())),
                    ("LeftFoot", v(n())),
                    ("LeftToes", v(n())),
                    ("RightUpperLeg", v(n())),
                    ("RightLowerLeg", v(n())),
                    ("RightFoot", v(n())),
                    ("RightToes", v(n())),
                    ("LeftIndexFinger_Proximal", v(n())),
                    ("LeftIndexFinger_Intermediate", v(n())),
                    ("LeftIndexFinger_Distal", v(n())),
                    ("LeftMiddleFinger_Proximal", v(n())),
                    ("LeftMiddleFinger_Intermediate", v(n())),
                    ("LeftMiddleFinger_Distal", v(n())),
                    ("LeftRingFinger_Proximal", v(n())),
                    ("LeftRingFinger_Intermediate", v(n())),
                    ("LeftRingFinger_Distal", v(n())),
                    ("LeftPinky_Proximal", v(n())),
                    ("LeftPinky_Intermediate", v(n())),
                    ("LeftPinky_Distal", v(n())),
                    ("RightThumb_Metacarpal", v(n())),
                    ("RightThumb_Proximal", v(n())),
                    ("RightThumb_Distal", v(n())),
                    ("RightIndexFinger_Proximal", v(n())),
                    ("RightIndexFinger_Intermediate", v(n())),
                    ("RightIndexFinger_Distal", v(n())),
                    ("RightMiddleFinger_Proximal", v(n())),
                    ("RightMiddleFinger_Intermediate", v(n())),
                    ("RightMiddleFinger_Distal", v(n())),
                    ("RightRingFinger_Proximal", v(n())),
                    ("RightRingFinger_Intermediate", v(n())),
                    ("RightRingFinger_Distal", v(n())),
                    ("RightPinky_Proximal", v(n())),
                    ("RightPinky_Intermediate", v(n())),
                    ("RightPinky_Distal", v(n())),
                ]),
            ),
        ],
    )
}

/// `VRIKAvatar` as the Avatar Creator writes it (UpdateOrder -5000).
pub fn vrik_avatar() -> Members {
    Members::new(
        -5000,
        true,
        vec![
            ("IK", v(n())),
            ("HeightCompensation", v(fv(0.95))),
            ("AvatarHeight", v(fv(1.8207117))),
            ("UserResizeThreshold", v(fv(0.2))),
            ("FeetIgnoreOtherPlayers", v(b(false))),
            ("FeetCollisionListMode", v(s("Whitelist"))),
            ("FeetCollisionList", list(vec![])),
            ("HeadMaxFixDistance", v(fv(0.025))),
            ("ForceUseFeetProxies", v(b(false))),
            ("ForceUsePelvisProxy", v(b(false))),
            ("ForceUseChestProxy", v(b(false))),
            ("ForceUseElbowProxies", v(b(false))),
            ("ForceUseKneeProxies", v(b(false))),
            ("FeetCalibrated", v(b(true))),
            ("PelvisCalibrated", v(b(true))),
            ("GroundCheckHeightRatio", v(fv(0.35))),
            ("FeetHoverHeight", v(fv(0.05))),
            ("FeetHoverSmoothSpeed", v(fv(2.0))),
            ("MinFeetTransitionSpeed", v(fv(1.5))),
            ("MaxFeetTransitionSpeed", v(fv(1.7))),
            ("GaitFeetTransitionSpeedMultiplier", v(fv(3.0))),
            ("FeetHoverTilt", v(fv(20.0))),
            (
                "LeftFootFloatOffset",
                v(fa(&[-890.56506, 1919.6482, 1223.7566])),
            ),
            (
                "RightFootFloatOffset",
                v(fa(&[606.62476, 225.29248, 1396.1287])),
            ),
            ("LeftFootRootHeight", v(fv(0.01999998))),
            ("RightFootRootHeight", v(fv(0.020000458))),
            ("FootFloatSpeed", v(fv(0.3))),
            ("FootFloatAngleMagnitude", v(fv(10.0))),
            ("FootFloatOffsetMagnitude", v(fv(0.1))),
            ("FeetFloatVelocityForce", v(fv(20.0))),
            ("FeetFloatVelocityDampeningSpeed", v(fv(5.0))),
            ("MaxFeetVelocityOffset", v(fv(0.5))),
            ("VelocityAverageRate", v(fv(10.0))),
            ("HoverVelocityThreshold", v(fv(1.0))),
            ("HorizontalBodyAngle", v(fv(30.0))),
            ("SupressWalkAnimationWhenHorizontal", v(b(true))),
            ("AlwaysUseTrackersWhenHorizontal", v(b(true))),
            (
                "Gaits",
                list(vec![
                    obj(vec![
                        ("MinimumVelocity", v(fv(0.35))),
                        ("FeetRange", v(fa(&[0.15, 0.05]))),
                        ("CycleHeightBias", v(fv(0.0))),
                        ("CycleFeetSeparation", v(fv(180.0))),
                        ("CycleGroundRatio", v(fv(0.55))),
                        ("FootRaiseBeginHeight", v(fv(-0.2))),
                        ("FootRaiseEndHeight", v(fv(-0.2))),
                        ("FootRestAngle", v(fv(0.0))),
                        ("FootRaiseAngle", v(fv(10.0))),
                        ("FeetAlignmentOffset", v(fv(0.1))),
                        ("SpeedRatio", v(fv(1.0))),
                        ("FeetSlipRatio", v(fv(0.2))),
                        ("ForwardOffset", v(fv(-0.07))),
                    ]),
                    obj(vec![
                        ("MinimumVelocity", v(fv(3.0))),
                        ("FeetRange", v(fa(&[0.2, 0.1]))),
                        ("CycleHeightBias", v(fv(0.0))),
                        ("CycleFeetSeparation", v(fv(140.0))),
                        ("CycleGroundRatio", v(fv(0.3))),
                        ("FootRaiseBeginHeight", v(fv(-0.5))),
                        ("FootRaiseEndHeight", v(fv(-0.5))),
                        ("FootRestAngle", v(fv(15.0))),
                        ("FootRaiseAngle", v(fv(40.0))),
                        ("FeetAlignmentOffset", v(fv(0.1))),
                        ("SpeedRatio", v(fv(0.75))),
                        ("FeetSlipRatio", v(fv(0.8))),
                        ("ForwardOffset", v(fv(-0.1))),
                    ]),
                    obj(vec![
                        ("MinimumVelocity", v(fv(8.0))),
                        ("FeetRange", v(fa(&[0.2, 0.15]))),
                        ("CycleHeightBias", v(fv(0.0))),
                        ("CycleFeetSeparation", v(fv(100.0))),
                        ("CycleGroundRatio", v(fv(0.15))),
                        ("FootRaiseBeginHeight", v(fv(-0.5))),
                        ("FootRaiseEndHeight", v(fv(-0.5))),
                        ("FootRestAngle", v(fv(15.0))),
                        ("FootRaiseAngle", v(fv(40.0))),
                        ("FeetAlignmentOffset", v(fv(0.1))),
                        ("SpeedRatio", v(fv(0.5))),
                        ("FeetSlipRatio", v(fv(0.9))),
                        ("ForwardOffset", v(fv(-0.1))),
                    ]),
                ]),
            ),
            ("GaitTransitionSpeed", v(fv(4.0))),
            ("GaitMovementDirectionSmoothSpeed", v(fv(4.0))),
            ("RigCollidersRadiusRatio", v(fv(4.0))),
            (
                "LeftHandRotationOffset",
                v(fa(&[-0.052126933, -0.70902604, -0.7023415, -0.035797417])),
            ),
            (
                "RightHandRotationOffset",
                v(fa(&[-0.05212733, 0.7090258, 0.7023417, -0.03579706])),
            ),
            ("CurrentAverageVelocity", v(n())),
            ("CurrentOnGround", v(n())),
            ("CurrentGaitIndex", v(n())),
            ("_locomotionController", v(n())),
            ("_leftHandNode", v(n())),
            ("_rightHandNode", v(n())),
            ("_leftElbowNode", v(n())),
            ("_rightElbowNode", v(n())),
            ("_leftFootNode", v(n())),
            ("_rightFootNode", v(n())),
            ("_leftKneeNode", v(n())),
            ("_rightKneeNode", v(n())),
            ("_headNode", v(n())),
            ("_pelvisNode", v(n())),
            ("_chestNode", v(n())),
            ("_headProxy", v(n())),
            ("_pelvisProxy", v(n())),
            ("_chestProxy", v(n())),
            ("_leftHandProxy", v(n())),
            ("_rightHandProxy", v(n())),
            ("_leftElbowProxy", v(n())),
            ("_rightElbowProxy", v(n())),
            ("_leftFootProxy", v(n())),
            ("_rightFootProxy", v(n())),
            ("_leftKneeProxy", v(n())),
            ("_rightKneeProxy", v(n())),
            ("_leftKneeDefaultProxy", v(n())),
            ("_rightKneeDefaultProxy", v(n())),
            ("_headTargetPos", v(n())),
            ("_headTargetRot", v(n())),
            ("_pelvisTargetPos", v(n())),
            ("_pelvisTargetRot", v(n())),
            ("_chestTargetPos", v(n())),
            ("_leftHandTargetPos", v(n())),
            ("_leftHandTargetRot", v(n())),
            ("_rightHandTargetPos", v(n())),
            ("_rightHandTargetRot", v(n())),
            ("_leftElbowTargetPos", v(n())),
            ("_rightElbowTargetPos", v(n())),
            ("_leftFootTargetPos", v(n())),
            ("_leftFootTargetRot", v(n())),
            ("_rightFootTargetPos", v(n())),
            ("_rightFootTargetRot", v(n())),
            ("_leftKneeTargetPos", v(n())),
            ("_rightKneeTargetPos", v(n())),
            ("_pelvisPositionWeight", v(n())),
            ("_pelvisRotationWeight", v(n())),
            ("_chestWeight", v(n())),
            ("_locomotionWeight", v(n())),
            ("_leftLegPositionWeight", v(n())),
            ("_leftLegRotationWeight", v(n())),
            ("_rightLegPositionWeight", v(n())),
            ("_rightLegRotationWeight", v(n())),
            ("_leftKneeBendWeight", v(n())),
            ("_rightKneeBendWeight", v(n())),
            ("_leftElbowBendWeight", v(n())),
            ("_rightElbowBendWeight", v(n())),
            ("_leftFootOffset", v(n())),
            ("_rightFootOffset", v(n())),
            (
                "_leftFootRelativeToRoot",
                v(fa(&[
                    -4.0917385e-08,
                    -0.7071069,
                    -0.70710665,
                    -4.0917392e-08,
                ])),
            ),
            (
                "_rightFootRelativeToRoot",
                v(fa(&[
                    -4.0917385e-08,
                    -0.7071069,
                    -0.70710665,
                    -4.0917392e-08,
                ])),
            ),
            ("_locomotionOffset", v(n())),
            ("_simplifiedColliderEnabled", v(n())),
            ("_rigCollidersEnabledStates", list(vec![])),
            ("_horizontalTrackingLocked", v(b(false))),
        ],
    )
}

/// `Grabbable` as the Avatar Creator writes it (UpdateOrder 0).
pub fn grabbable() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("ReparentOnRelease", v(b(true))),
            ("PreserveUserSpace", v(b(true))),
            ("DestroyOnRelease", v(b(false))),
            ("GrabPriority", v(i(0))),
            ("GrabPriorityWhenGrabbed", v(n())),
            (
                "CustomCanGrabCheck",
                v(doc(vec![
                    ("Target", n()),
                    ("Method", s("UserRootGrabCheck")),
                    ("Type", i(7)),
                ])),
            ),
            ("EditModeOnly", v(b(false))),
            ("AllowSteal", v(b(false))),
            ("DropOnDisable", v(b(true))),
            ("ActiveUserFilter", v(s("Disabled"))),
            ("OnlyUsers", list(vec![])),
            ("Scalable", v(b(false))),
            ("Receivable", v(b(true))),
            ("AllowOnlyPhysicalGrab", v(b(false))),
            ("_grabber", v(n())),
            ("_lastParent", v(n())),
            ("_lastParentIsUserSpace", v(b(false))),
            ("__legacyActiveUserRootOnly", np()),
        ],
    )
}

/// `AvatarRoot` as the Avatar Creator writes it (UpdateOrder 0).
pub fn avatar_root() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("Scale", v(fa(&[0.5235602, 0.5235602, 0.5235602]))),
            ("_originalParent", v(n())),
        ],
    )
}

/// `AvatarUserPositioner` as the Avatar Creator writes it (UpdateOrder 0).
pub fn avatar_user_positioner() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("PositionNode", v(s("Feet"))),
            ("RotationNode", v(s("Feet"))),
            ("PositionReference", v(n())),
            ("RotationReference", v(n())),
            ("PreserveUp", v(b(true))),
            ("OnManualEquipOnly", v(b(true))),
        ],
    )
}

/// `LocomotionAnimationHandMetrics` as the Avatar Creator writes it (UpdateOrder 0).
pub fn locomotion_animation_hand_metrics() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("Space", v(s("Local"))),
            ("ShoulderSeparation", v(fv(0.24000001))),
            ("ShoulderHeight", v(fv(1.404985))),
            ("ShoulderOffset", v(fv(-7.1054274e-15))),
            ("HandOffset", v(fv(0.100000024))),
            ("ArmLength", v(fv(0.52999985))),
            ("HandPalmDistance", v(n())),
        ],
    )
}

/// `AvatarGroup` as the Avatar Creator writes it (UpdateOrder 0).
pub fn avatar_group() -> Members {
    Members::new(0, true, vec![("OriginalParent", v(n()))])
}

/// `SimpleAvatarProtection` as the Avatar Creator writes it (UpdateOrder 0).
pub fn simple_avatar_protection() -> Members {
    Members::new(
        0,
        true,
        vec![
            (
                "User",
                obj(vec![("User", v(n())), ("_userId", v(s("U-Avipack1")))]),
            ),
            ("ReassignUserOnPackageImport", v(b(true))),
        ],
    )
}

/// `FresnelMaterial` as the Avatar Creator writes it (UpdateOrder 0).
pub fn fresnel_material() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("HighPriorityIntegration", v(b(false))),
            ("_shader", np()),
            ("Exponent", v(fv(1.0))),
            ("GammaCurve", v(fv(1.0))),
            ("FarColor", v(col([0.1, 0.1, 0.1, 1.0], "sRGB"))),
            ("NearColor", v(col([0.0, 0.0, 0.0, 1.0], "sRGB"))),
            ("FarTexture", v(n())),
            ("NearTexture", v(n())),
            ("FarTextureScale", v(fa(&[1.0, 1.0]))),
            ("FarTextureOffset", v(fa(&[0.0, 0.0]))),
            ("NearTextureScale", v(fa(&[1.0, 1.0]))),
            ("NearTextureOffset", v(fa(&[0.0, 0.0]))),
            ("NormalMap", v(n())),
            ("NormalScale", v(fv(1.0))),
            ("UseVertexColors", v(b(false))),
            ("VertexColorInterpolationSpace", v(s("Linear"))),
            ("BlendMode", v(s("Opaque"))),
            ("AlphaCutoff", v(fv(0.5))),
            ("MaskTexture", v(n())),
            ("MaskScale", v(fa(&[1.0, 1.0]))),
            ("MaskOffset", v(fa(&[0.0, 0.0]))),
            ("MaskMode", v(s("MultiplyAlpha"))),
            ("Sidedness", v(s("Front"))),
            ("ZWrite", v(s("Auto"))),
            ("ZTest", v(s("LessOrEqual"))),
            ("OffsetFactor", v(fv(0.0))),
            ("OffsetUnits", v(fv(0.0))),
            ("RenderQueue", v(i(-1))),
            ("PolarUVmapping", v(b(false))),
            ("PolarPower", v(fv(1.0))),
        ],
    )
}

/// `CapsuleCollider` as the Avatar Creator writes it (UpdateOrder 1000000).
pub fn capsule_collider() -> Members {
    Members::new(
        1000000,
        false,
        vec![
            ("Offset", v(fa(&[0.0, 0.8249998, -0.12000036]))),
            ("Type", v(s("Static"))),
            ("Mass", v(fv(1.0))),
            ("CharacterCollider", v(b(false))),
            ("IgnoreRaycasts", v(b(false))),
            ("Height", v(fv(2.1750002))),
            ("Radius", v(fv(0.54375005))),
        ],
    )
}

/// `SimpleAwayIndicator` as the Avatar Creator writes it (UpdateOrder 0).
pub fn simple_away_indicator() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("User", v(n())),
            ("AwayMaterial", v(n())),
            ("Renderer", v(n())),
            ("_oldMaterials", list(vec![])),
        ],
    )
}

/// `LocomotionAnimationBodyCollider` as the Avatar Creator writes it (UpdateOrder 0).
pub fn locomotion_animation_body_collider() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("IgnoreForLeftHand", v(b(false))),
            ("IgnoreForRightHand", v(b(false))),
        ],
    )
}

/// `SphereCollider` as the Avatar Creator writes it (UpdateOrder 1000000).
pub fn sphere_collider() -> Members {
    Members::new(
        1000000,
        true,
        vec![
            ("Offset", v(fa(&[0.0, 0.14500006, 0.0]))),
            ("Type", v(s("Static"))),
            ("Mass", v(fv(1.0))),
            ("CharacterCollider", v(b(false))),
            ("IgnoreRaycasts", v(b(false))),
            ("Radius", v(fv(0.14500004))),
        ],
    )
}

/// `AvatarUserViewHeadOverride` as the Avatar Creator writes it (UpdateOrder 0).
pub fn avatar_user_view_head_override() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("RenderTransformOverride", v(n())),
            (
                "PoseFilter",
                v(doc(vec![
                    ("Target", n()),
                    ("Method", s("FilterAvatarHeadPose")),
                ])),
            ),
            ("_overrideEnabled", v(n())),
            ("_posOverride", v(n())),
            ("_rotOverride", v(n())),
            ("_equippingSlot", v(n())),
        ],
    )
}

/// `RenderTransformOverride` as the Avatar Creator writes it (UpdateOrder 0).
pub fn render_transform_override() -> Members {
    Members::new(
        0,
        false,
        vec![
            ("Context", v(s("UserView"))),
            ("PositionOverride", v(n())),
            ("RotationOverride", v(n())),
            ("ScaleOverride", v(n())),
            ("SkinnedMeshRenderers", list(vec![])),
        ],
    )
}

/// `HeadHapticPointMapper` as the Avatar Creator writes it (UpdateOrder 0).
pub fn head_haptic_point_mapper() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("Priority", v(i(0))),
            ("ShowDebugVisuals", v(b(false))),
            ("HeadSize", v(fa(&[0.16, 0.22, 0.17999999]))),
            ("HeadCenter", v(fa(&[0.0, 0.035591677, -0.0031153373]))),
            ("_debugVisual", v(n())),
        ],
    )
}

/// `LocomotionAnimationColliderBlock` as the Avatar Creator writes it (UpdateOrder 0).
pub fn locomotion_animation_collider_block() -> Members {
    Members::new(0, true, vec![])
}

/// `HandPoser` as the Avatar Creator writes it (UpdateOrder 0).
pub fn hand_poser() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("PoseSource", v(n())),
            ("Side", v(s("Left"))),
            ("PoseMetacarpals", v(b(true))),
            ("HandRoot", v(n())),
            ("HandForward", v(fa(&[-4.9807173e-08, 1.0, 2.2225086e-07]))),
            ("HandUp", v(fa(&[-2.858601e-07, -1.6532826e-07, 1.0]))),
            (
                "HandRight",
                v(fa(&[-0.99999994, 1.6365196e-07, -1.008622e-07])),
            ),
            (
                "Thumb",
                obj(vec![
                    (
                        "Metacarpal",
                        obj(vec![
                            (
                                "CoordinateCompensation",
                                v(fa(&[0.49999803, -0.50000197, -0.49999797, 0.500002])),
                            ),
                            ("Root", v(n())),
                            (
                                "OriginalRotation",
                                v(fa(&[3.1650284e-08, -2.4732977e-08, 0.49647757, 0.86804956])),
                            ),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                    (
                        "Proximal",
                        obj(vec![
                            (
                                "CoordinateCompensation",
                                v(fa(&[-0.50000393, 0.49999607, 0.5000039, -0.49999613])),
                            ),
                            ("Root", v(n())),
                            (
                                "OriginalRotation",
                                v(fa(&[2.3283069e-09, -1.8626449e-09, 1.4901163e-07, 1.0])),
                            ),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                    (
                        "Intermediate",
                        obj(vec![
                            ("CoordinateCompensation", v(fa(&[0.0, 0.0, 0.0, 1.0]))),
                            ("Root", v(n())),
                            ("OriginalRotation", v(fa(&[0.0, 0.0, 0.0, 1.0]))),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                    (
                        "Distal",
                        obj(vec![
                            (
                                "CoordinateCompensation",
                                v(fa(&[-0.50000393, 0.49999607, 0.5000039, -0.4999962])),
                            ),
                            ("Root", v(n())),
                            (
                                "OriginalRotation",
                                v(fa(&[2.7939673e-09, 7.4505797e-09, -4.4703484e-08, 1.0])),
                            ),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                ]),
            ),
            (
                "Index",
                obj(vec![
                    (
                        "Metacarpal",
                        obj(vec![
                            ("CoordinateCompensation", v(fa(&[0.0, 0.0, 0.0, 1.0]))),
                            ("Root", v(n())),
                            ("OriginalRotation", v(fa(&[0.0, 0.0, 0.0, 1.0]))),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                    (
                        "Proximal",
                        obj(vec![
                            (
                                "CoordinateCompensation",
                                v(fa(&[1.160421e-07, -0.70710665, -0.7071069, 7.028642e-08])),
                            ),
                            ("Root", v(n())),
                            (
                                "OriginalRotation",
                                v(fa(&[0.0, -1.1175871e-08, -7.450581e-09, 1.0])),
                            ),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                    (
                        "Intermediate",
                        obj(vec![
                            (
                                "CoordinateCompensation",
                                v(fa(&[1.1357256e-07, -0.70710665, -0.7071069, 6.781687e-08])),
                            ),
                            ("Root", v(n())),
                            ("OriginalRotation", v(fa(&[0.0, -3.4924597e-09, -0.0, 1.0]))),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                    (
                        "Distal",
                        obj(vec![
                            (
                                "CoordinateCompensation",
                                v(fa(&[1.1110302e-07, -0.70710665, -0.7071069, 6.534733e-08])),
                            ),
                            ("Root", v(n())),
                            ("OriginalRotation", v(fa(&[0.0, -3.4924597e-09, -0.0, 1.0]))),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                ]),
            ),
            (
                "Middle",
                obj(vec![
                    (
                        "Metacarpal",
                        obj(vec![
                            ("CoordinateCompensation", v(fa(&[0.0, 0.0, 0.0, 1.0]))),
                            ("Root", v(n())),
                            ("OriginalRotation", v(fa(&[0.0, 0.0, 0.0, 1.0]))),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                    (
                        "Proximal",
                        obj(vec![
                            (
                                "CoordinateCompensation",
                                v(fa(&[1.160421e-07, -0.70710665, -0.7071069, 7.028642e-08])),
                            ),
                            ("Root", v(n())),
                            (
                                "OriginalRotation",
                                v(fa(&[0.0, -1.1175871e-08, -7.450581e-09, 1.0])),
                            ),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                    (
                        "Intermediate",
                        obj(vec![
                            (
                                "CoordinateCompensation",
                                v(fa(&[1.1357256e-07, -0.70710665, -0.7071069, 6.781687e-08])),
                            ),
                            ("Root", v(n())),
                            ("OriginalRotation", v(fa(&[0.0, -3.4924597e-09, -0.0, 1.0]))),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                    (
                        "Distal",
                        obj(vec![
                            (
                                "CoordinateCompensation",
                                v(fa(&[1.1110302e-07, -0.70710665, -0.7071069, 6.534733e-08])),
                            ),
                            ("Root", v(n())),
                            ("OriginalRotation", v(fa(&[0.0, -3.4924597e-09, -0.0, 1.0]))),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                ]),
            ),
            (
                "Ring",
                obj(vec![
                    (
                        "Metacarpal",
                        obj(vec![
                            ("CoordinateCompensation", v(fa(&[0.0, 0.0, 0.0, 1.0]))),
                            ("Root", v(n())),
                            ("OriginalRotation", v(fa(&[0.0, 0.0, 0.0, 1.0]))),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                    (
                        "Proximal",
                        obj(vec![
                            (
                                "CoordinateCompensation",
                                v(fa(&[1.160421e-07, -0.70710665, -0.7071069, 7.028642e-08])),
                            ),
                            ("Root", v(n())),
                            (
                                "OriginalRotation",
                                v(fa(&[0.0, -1.1175871e-08, -7.450581e-09, 1.0])),
                            ),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                    (
                        "Intermediate",
                        obj(vec![
                            (
                                "CoordinateCompensation",
                                v(fa(&[1.1357256e-07, -0.70710665, -0.7071069, 6.781688e-08])),
                            ),
                            ("Root", v(n())),
                            ("OriginalRotation", v(fa(&[0.0, -3.4924597e-09, -0.0, 1.0]))),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                    (
                        "Distal",
                        obj(vec![
                            (
                                "CoordinateCompensation",
                                v(fa(&[1.1110302e-07, -0.70710665, -0.7071069, 6.5347336e-08])),
                            ),
                            ("Root", v(n())),
                            ("OriginalRotation", v(fa(&[0.0, -3.4924597e-09, -0.0, 1.0]))),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                ]),
            ),
            (
                "Pinky",
                obj(vec![
                    (
                        "Metacarpal",
                        obj(vec![
                            ("CoordinateCompensation", v(fa(&[0.0, 0.0, 0.0, 1.0]))),
                            ("Root", v(n())),
                            ("OriginalRotation", v(fa(&[0.0, 0.0, 0.0, 1.0]))),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                    (
                        "Proximal",
                        obj(vec![
                            (
                                "CoordinateCompensation",
                                v(fa(&[1.160421e-07, -0.70710665, -0.7071069, 7.028642e-08])),
                            ),
                            ("Root", v(n())),
                            (
                                "OriginalRotation",
                                v(fa(&[0.0, -1.1175871e-08, -7.450581e-09, 1.0])),
                            ),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                    (
                        "Intermediate",
                        obj(vec![
                            (
                                "CoordinateCompensation",
                                v(fa(&[1.1357256e-07, -0.70710665, -0.7071069, 6.781688e-08])),
                            ),
                            ("Root", v(n())),
                            ("OriginalRotation", v(fa(&[0.0, -3.4924597e-09, -0.0, 1.0]))),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                    (
                        "Distal",
                        obj(vec![
                            (
                                "CoordinateCompensation",
                                v(fa(&[1.1110302e-07, -0.70710665, -0.7071069, 6.5347336e-08])),
                            ),
                            ("Root", v(n())),
                            ("OriginalRotation", v(fa(&[0.0, -3.4924597e-09, -0.0, 1.0]))),
                            ("RotationDrive", v(n())),
                        ]),
                    ),
                ]),
            ),
            ("DebugFingers", v(b(false))),
        ],
    )
}

/// `AvatarHandDataAssigner` as the Avatar Creator writes it (UpdateOrder 0).
pub fn avatar_hand_data_assigner() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("TargetReference", v(n())),
            ("TouchSource", v(n())),
            ("VibrationRelay", v(n())),
            ("Chirality", v(s("Left"))),
            ("_equippingSlot", np()),
        ],
    )
}

/// `TipTouchSource` as the Avatar Creator writes it (UpdateOrder 0).
pub fn tip_touch_source() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("AutoUpdateUser", v(n())),
            ("OutOfSightAngle", v(fv(70.0))),
            ("MaxTouchPenetrationDistance", v(fv(0.05))),
            ("CustomFilter", v(doc(vec![("Target", n())]))),
            ("UseUserSpaceForDistance", v(b(true))),
            ("TouchDistance", v(fv(0.05))),
            ("MaxDistance", v(fv(0.1))),
            ("Offset", v(fa(&[0.0, 0.0, 0.0]))),
            (
                "Direction",
                v(fa(&[-6.4708324e-08, 0.99999994, 2.2225085e-07])),
            ),
        ],
    )
}

/// `AvatarUserReferenceAssigner` as the Avatar Creator writes it (UpdateOrder 0).
pub fn avatar_user_reference_assigner() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("AssignMode", v(s("Whitelist"))),
            ("References", list(vec![])),
        ],
    )
}

/// `VibrationDeviceRelay` as the Avatar Creator writes it (UpdateOrder 0).
pub fn vibration_device_relay() -> Members {
    Members::new(
        0,
        true,
        vec![("TargetComponent", v(n())), ("DynamicLookupTarget", v(n()))],
    )
}

/// `AvatarToolAnchor` as the Avatar Creator writes it (UpdateOrder 0).
pub fn avatar_tool_anchor() -> Members {
    Members::new(0, true, vec![("AnchorPoint", v(s("Tool")))])
}

/// `BoxCollider` as the Avatar Creator writes it (UpdateOrder 1000000).
pub fn box_collider() -> Members {
    Members::new(
        1000000,
        true,
        vec![
            ("Offset", v(fa(&[0.0, -0.015458345, 0.08124006]))),
            ("Type", v(s("Static"))),
            ("Mass", v(fv(1.0))),
            ("CharacterCollider", v(b(false))),
            ("IgnoreRaycasts", v(b(false))),
            ("Size", v(fa(&[0.006869316, 0.19555306, 0.16248012]))),
        ],
    )
}

/// `AvatarFacetAnchor` as the Avatar Creator writes it (UpdateOrder 0).
pub fn avatar_facet_anchor() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("FacetAnchorPoint", v(s("LeftHandTop"))),
            ("OverrideState", v(n())),
        ],
    )
}

/// `ArmHapticPointMapper` as the Avatar Creator writes it (UpdateOrder 0).
pub fn arm_haptic_point_mapper() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("Priority", v(i(0))),
            ("ShowDebugVisuals", v(b(false))),
            ("BoneChain", list(vec![])),
            ("NormalizedStart", v(fv(0.0))),
            ("NormalizedEnd", v(fv(1.0))),
            ("Side", v(s("Left"))),
            ("UpAxis", v(fa(&[0.0, 0.0, 1.0]))),
            ("ForwardAxis", v(fa(&[0.0, 1.0, 0.0]))),
            ("HandRadius", v(fv(0.04))),
        ],
    )
}

/// `LegHapticPointMapper` as the Avatar Creator writes it (UpdateOrder 0).
pub fn leg_haptic_point_mapper() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("Priority", v(i(0))),
            ("ShowDebugVisuals", v(b(false))),
            ("BoneChain", list(vec![])),
            ("NormalizedStart", v(fv(0.0))),
            ("NormalizedEnd", v(fv(1.0))),
            ("Side", v(s("Left"))),
            ("UpAxis", v(fa(&[0.0, -1.0, 0.0]))),
            ("ForwardAxis", v(fa(&[0.0, 0.0, 1.0]))),
            ("UpperLegRadius", v(fv(0.1))),
            ("KneeRadius", v(fv(0.075))),
            ("AnkleRadius", v(fv(0.05))),
        ],
    )
}

/// `TorsoHapticPointMapper` as the Avatar Creator writes it (UpdateOrder 0).
pub fn torso_haptic_point_mapper() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("Priority", v(i(0))),
            ("ShowDebugVisuals", v(b(false))),
            ("BoneChain", list(vec![])),
            ("NormalizedStart", v(fv(0.1))),
            ("NormalizedEnd", v(fv(0.95))),
            ("LowerWidth", v(fv(0.2))),
            ("UpperWidth", v(fv(0.25))),
            ("FrontOffset", v(fv(0.1))),
            ("BackOffset", v(fv(0.05))),
        ],
    )
}

/// `AvatarPoseNode` as the Avatar Creator writes it (UpdateOrder -7500).
pub fn avatar_pose_node() -> Members {
    Members::new(
        -7500,
        true,
        vec![
            ("Node", v(s("Head"))),
            ("EquipOrderPriority", v(i(0))),
            ("RunAfterInputUpdate", v(b(false))),
            ("MutuallyExclusiveNodes", list(vec![])),
            ("IsTracking", v(n())),
            ("SourceIsTracking", v(n())),
            ("SourceIsActive", v(n())),
            ("SourceIsSimulated", v(n())),
            ("_objectSlot", v(n())),
            ("_source", v(n())),
            ("_position", v(n())),
            ("_rotation", v(n())),
            ("_scale", v(n())),
            ("_active", v(n())),
        ],
    )
}

/// `AvatarObjectComponentProxy` as the Avatar Creator writes it (UpdateOrder 0).
pub fn avatar_object_component_proxy() -> Members {
    Members::new(0, true, vec![("Target", v(n()))])
}

/// `TagHapticPointMapper` as the Avatar Creator writes it (UpdateOrder 0).
pub fn tag_haptic_point_mapper() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("Priority", v(i(0))),
            ("ShowDebugVisuals", v(b(false))),
            ("HapticPoints", list(vec![])),
        ],
    )
}

/// `DirectVisemeDriver` as the Avatar Creator writes it (UpdateOrder 0).
pub fn direct_viseme_driver() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("Source", v(n())),
            ("MouthTrackingSource", v(n())),
            ("StrengthMultiplier", v(fv(1.0))),
            ("VoiceMouthSupressWeight", v(fv(0.9))),
            ("LaughThreshold", v(fv(0.75))),
            ("LaughBeginSpeed", v(fv(4.0))),
            ("LaughEndSpeed", v(fv(1.0))),
            ("Silence", v(n())),
            ("PP", v(n())),
            ("FF", v(n())),
            ("TH", v(n())),
            ("DD", v(n())),
            ("kk", v(n())),
            ("CH", v(n())),
            ("SS", v(n())),
            ("nn", v(n())),
            ("RR", v(n())),
            ("aa", v(n())),
            ("E", v(n())),
            ("ih", v(n())),
            ("oh", v(n())),
            ("ou", v(n())),
            ("Laugh", v(n())),
        ],
    )
}

/// `EyeManager` as the Avatar Creator writes it (UpdateOrder 0).
pub fn eye_manager() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("TargetPoint", v(n())),
            ("LeftEyeTargetPoint", v(n())),
            ("RightEyeTargetPoint", v(n())),
            ("LeftEyeClose", v(n())),
            ("RightEyeClose", v(n())),
            ("CombinedEyeClose", v(n())),
            ("LeftEyePupilSizeMillimeters", v(n())),
            ("RightEyePupilSizeMillimeters", v(n())),
            ("CombinedEyePupilSizeMillimeters", v(n())),
            ("LeftEyeWiden", v(n())),
            ("RightEyeWiden", v(n())),
            ("CombinedEyeWiden", v(n())),
            ("LeftEyeSqueeze", v(n())),
            ("RightEyeSqueeze", v(n())),
            ("CombinedEyeSqueeze", v(n())),
            ("LeftEyeFrown", v(n())),
            ("RightEyeFrown", v(n())),
            ("CombinedEyeFrown", v(n())),
            ("LeftEyeInnerBrowVertical", v(n())),
            ("RightEyeInnerBrowVertical", v(n())),
            ("CombinedEyeInnerBrowVertical", v(n())),
            ("LeftEyeOuterBrowVertical", v(n())),
            ("RightEyeOuterBrowVertical", v(n())),
            ("CombinedEyeOuterBrowVertical", v(n())),
            ("EyeDataSource", v(n())),
            ("SimulatingUser", v(n())),
            ("SimulateOnHost", v(b(false))),
            ("IgnoreLocalUserHead", v(b(true))),
            ("UserHeadWeight", v(fv(1.0))),
            ("UserHandWeight", v(fv(0.5))),
            ("GrippingHandWeight", v(fv(1.5))),
            ("CameraWeight", v(fv(1.0))),
            ("ForcedCameraWeight", v(fv(10.0))),
            ("EyeReference", v(n())),
            ("EyeSeparation", v(fv(0.065))),
            ("SaccadeSpeed", v(fv(25.0))),
            ("LookTargetRoot", v(n())),
            ("LookTargetLocalPoint", v(fa(&[0.0, 0.0, 0.0]))),
            ("LeftEyeTargetOffset", v(fa(&[0.0, 0.0, 0.0]))),
            ("RightEyeTargetOffset", v(fa(&[0.0, 0.0, 0.0]))),
            ("LookTargetOffset", v(fa(&[0.0, 0.0, 0.0]))),
            ("MinRandomSaccadeInterval", v(fv(0.25))),
            ("MaxRandomSaccadeInterval", v(fv(2.0))),
            ("MinTargetSaccadeInterval", v(fv(2.0))),
            ("MaxTargetSaccadeInterval", v(fv(5.0))),
            ("MaxRandomSaccadeOffset", v(fv(0.1))),
            ("DefaultAcceptAngle", v(fv(15.0))),
            ("DefaultBreakAngle", v(fv(20.0))),
            ("HeadAcceptAngle", v(fv(60.0))),
            ("HeadBreakAngle", v(fv(75.0))),
            ("CameraAcceptAngle", v(fv(60.0))),
            ("CameraBreakAngle", v(fv(75.0))),
            ("HandAcceptAngle", v(fv(30.0))),
            ("HandBreakAngle", v(fv(40.0))),
            ("DistanceCompensationExp", v(fv(1.0))),
            ("LeftEyeCloseOverride", v(fv(0.0))),
            ("RightEyeCloseOverride", v(fv(0.0))),
            ("MinBlinkInterval", v(fv(2.0))),
            ("MaxBlinkInterval", v(fv(8.0))),
            ("BlinkMinSpeed", v(fv(15.0))),
            ("BlinkMaxSpeed", v(fv(20.0))),
            ("BlinkSpeedSpread", v(fv(0.5))),
            ("MinPupilSize", v(fv(2.0))),
            ("MaxPupilSize", v(fv(8.0))),
            ("PupilSizeNoiseSpeed", v(fv(0.2))),
            ("PupilSizeNoiseOffset", v(fv(0.05))),
            ("EyeTrackingPupilSizeSmoothSpeed", v(fv(5.0))),
            ("MiniExpressionProbability", v(fv(0.02))),
            ("MiniExpressionInterval", v(fv(0.25))),
            (
                "MiniExpressions",
                list(vec![
                    obj(vec![
                        ("Weight", v(fv(2.0))),
                        ("Direction", v(fa(&[-1.0, 1.0, 1.0]))),
                        ("MinDuration", v(fv(0.5))),
                        ("MaxDuration", v(fv(2.0))),
                    ]),
                    obj(vec![
                        ("Weight", v(fv(0.5))),
                        ("Direction", v(fa(&[1.0, 1.0, 1.0]))),
                        ("MinDuration", v(fv(0.5))),
                        ("MaxDuration", v(fv(2.0))),
                    ]),
                    obj(vec![
                        ("Weight", v(fv(1.0))),
                        ("Direction", v(fa(&[1.0, -1.0, 1.0]))),
                        ("MinDuration", v(fv(0.5))),
                        ("MaxDuration", v(fv(2.0))),
                    ]),
                ]),
            ),
        ],
    )
}

/// `AvatarEyeDataSourceAssigner` as the Avatar Creator writes it (UpdateOrder 0).
pub fn avatar_eye_data_source_assigner() -> Members {
    Members::new(0, true, vec![("TargetReference", v(n()))])
}

/// `EyeRotationDriver` as the Avatar Creator writes it (UpdateOrder 0).
pub fn eye_rotation_driver() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("EyeManager", v(n())),
            ("EyeMotionScale", v(fv(1.0))),
            ("EyeMotionExp", v(fv(1.0))),
            ("MaxSwing", v(fv(15.0))),
            (
                "Eyes",
                list(vec![
                    obj(vec![
                        ("Side", v(s("Left"))),
                        ("Root", v(n())),
                        ("Up", v(fa(&[-7.719138e-07, 0.9925379, 0.12193654]))),
                        (
                            "ForwardDirection",
                            v(fa(&[-3.5303055e-06, -0.12193654, 0.9925379])),
                        ),
                        ("Rotation", v(n())),
                    ]),
                    obj(vec![
                        ("Side", v(s("Right"))),
                        ("Root", v(n())),
                        ("Up", v(fa(&[-7.719138e-07, 0.9925379, 0.12193654]))),
                        (
                            "ForwardDirection",
                            v(fa(&[-3.5303055e-06, -0.12193654, 0.9925379])),
                        ),
                        ("Rotation", v(n())),
                    ]),
                ]),
            ),
        ],
    )
}

/// `EyeLinearDriver` as the Avatar Creator writes it (UpdateOrder 0).
pub fn eye_linear_driver() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("EyeManager", v(n())),
            ("ProjectionPlaneSize", v(fa(&[0.05, 0.05]))),
            ("ProjectionPointDistance", v(fv(0.025))),
            ("PositionOffsetCenter", v(fa(&[0.5, 0.5]))),
            ("PositionOffsetRange", v(fa(&[0.5, 0.5]))),
            ("MinimumTargetPointDistance", v(fv(0.05))),
            ("PositionClampMode", v(s("Circle"))),
            ("LeftCloseSubtractLimits", list(vec![])),
            ("RightCloseSubtractLimits", list(vec![])),
            ("CombinedCloseSubtractLimits", list(vec![])),
            (
                "Eyes",
                list(vec![obj(vec![
                    ("Side", v(s("Combined"))),
                    ("ProjectionPlanePoint", v(n())),
                    ("PositionOffset", v(n())),
                    ("LookLeft", v(n())),
                    ("LookUp", v(n())),
                    ("LookRight", v(n())),
                    ("LookDown", v(n())),
                    ("OpenCloseTarget", v(n())),
                    ("PupilSizeTarget", v(n())),
                    ("WidenTarget", v(n())),
                    ("SqueezeTarget", v(n())),
                    ("FrownTarget", v(n())),
                    ("InnerBrowRaiseTarget", v(n())),
                    ("InnerBrowLowerTarget", v(n())),
                    ("OuterBrowRaiseTarget", v(n())),
                    ("OuterBrowLowerTarget", v(n())),
                    ("MinInputCloseness", v(fv(0.0))),
                    ("MaxInputCloseness", v(fv(1.0))),
                    ("OpenState", v(fv(0.0))),
                    ("ClosedState", v(fv(1.0))),
                    ("MinInputPupilSize", v(fv(2.0))),
                    ("MaxInputPupilSize", v(fv(8.0))),
                    ("MinOutputPupilSize", v(fv(0.0))),
                    ("MaxOutputPupilSize", v(fv(1.0))),
                    ("MinInputWiden", v(fv(0.0))),
                    ("MaxInputWiden", v(fv(1.0))),
                    ("MinOutputWiden", v(fv(0.0))),
                    ("MaxOutputWiden", v(fv(1.0))),
                    ("MinInputSqueeze", v(fv(0.0))),
                    ("MaxInputSqueeze", v(fv(1.0))),
                    ("MinOutputSqueeze", v(fv(0.0))),
                    ("MaxOutputSqueeze", v(fv(1.0))),
                    ("MinInputFrown", v(fv(0.0))),
                    ("MaxInputFrown", v(fv(1.0))),
                    ("MinOutputFrown", v(fv(0.0))),
                    ("MaxOutputFrown", v(fv(1.0))),
                    ("MinInputInnerBrowRaise", v(fv(0.0))),
                    ("MaxInputInnerBrowRaise", v(fv(1.0))),
                    ("MinOutputInnerBrowRaise", v(fv(0.0))),
                    ("MaxOutputInnerBrowRaise", v(fv(1.0))),
                    ("MinInputInnerBrowLower", v(fv(0.0))),
                    ("MaxInputInnerBrowLower", v(fv(1.0))),
                    ("MinOutputInnerBrowLower", v(fv(0.0))),
                    ("MaxOutputInnerBrowLower", v(fv(1.0))),
                    ("MinInputOuterBrowRaise", v(fv(0.0))),
                    ("MaxInputOuterBrowRaise", v(fv(1.0))),
                    ("MinOutputOuterBrowRaise", v(fv(0.0))),
                    ("MaxOutputOuterBrowRaise", v(fv(1.0))),
                    ("MinInputOuterBrowLower", v(fv(0.0))),
                    ("MaxInputOuterBrowLower", v(fv(1.0))),
                    ("MinOutputOuterBrowLower", v(fv(0.0))),
                    ("MaxOutputOuterBrowLower", v(fv(1.0))),
                    ("LookMultiply", v(fv(1.0))),
                    ("LookPower", v(fv(1.0))),
                ])]),
            ),
        ],
    )
}

/// `AvatarVoiceSourceAssigner` as the Avatar Creator writes it (UpdateOrder 0).
pub fn avatar_voice_source_assigner() -> Members {
    Members::new(0, true, vec![("TargetReference", v(n()))])
}

/// `AvatarAudioOutputManager` as the Avatar Creator writes it (UpdateOrder 0).
pub fn avatar_audio_output_manager() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("AudioOutput", v(n())),
            ("IsViewVoice", v(b(false))),
            (
                "WhisperConfig",
                obj(vec![
                    ("Volume", v(fv(0.75))),
                    ("MinDistance", v(fv(1.125))),
                    ("MaxDistance", v(fv(1.25))),
                    ("RollOffMode", v(s("Linear"))),
                    ("DistanceSpace", v(s("Global"))),
                    ("MinScale", v(fv(1.0))),
                    ("MaxScale", v(n())),
                    ("Spatialize", v(b(true))),
                    ("SpatialBlend", v(fv(1.0))),
                    ("Doppler", v(fv(0.0))),
                    ("IgnoreAudioEffects", v(b(false))),
                    ("AllowLocallyIgnoringAudioEffects", v(b(true))),
                ]),
            ),
            (
                "NormalConfig",
                obj(vec![
                    ("Volume", v(fv(1.0))),
                    ("MinDistance", v(fv(1.0))),
                    ("MaxDistance", v(fv(500.0))),
                    ("RollOffMode", v(s("LogarithmicFadeOff"))),
                    ("DistanceSpace", v(s("Local"))),
                    ("MinScale", v(fv(1.0))),
                    ("MaxScale", v(n())),
                    ("Spatialize", v(b(true))),
                    ("SpatialBlend", v(fv(1.0))),
                    ("Doppler", v(fv(0.0))),
                    ("IgnoreAudioEffects", v(b(false))),
                    ("AllowLocallyIgnoringAudioEffects", v(b(true))),
                ]),
            ),
            (
                "ShoutConfig",
                obj(vec![
                    ("Volume", v(fv(1.0))),
                    ("MinDistance", v(fv(1.0))),
                    ("MaxDistance", v(fv(100.0))),
                    ("RollOffMode", v(s("Linear"))),
                    ("DistanceSpace", v(s("Local"))),
                    ("MinScale", v(fv(1.0))),
                    ("MaxScale", v(n())),
                    ("Spatialize", v(b(true))),
                    ("SpatialBlend", v(fv(1.0))),
                    ("Doppler", v(fv(0.0))),
                    ("IgnoreAudioEffects", v(b(false))),
                    ("AllowLocallyIgnoringAudioEffects", v(b(true))),
                ]),
            ),
            (
                "BroadcastConfig",
                obj(vec![
                    ("Volume", v(fv(1.0))),
                    ("MinDistance", v(fv(100000.0))),
                    ("MaxDistance", v(fv(100000.0))),
                    ("RollOffMode", v(s("Linear"))),
                    ("DistanceSpace", v(s("Global"))),
                    ("MinScale", v(fv(1.0))),
                    ("MaxScale", v(n())),
                    ("Spatialize", v(b(false))),
                    ("SpatialBlend", v(fv(0.0))),
                    ("Doppler", v(fv(0.0))),
                    ("IgnoreAudioEffects", v(b(false))),
                    ("AllowLocallyIgnoringAudioEffects", v(b(true))),
                ]),
            ),
            ("__legacyWhisperVolume", np()),
            ("__legacyNormalVolume", np()),
            ("__legacyShoutVolume", np()),
            ("__legacyBroadcastVolume", np()),
            ("__legacyNormalDopplerLevel", np()),
            ("__legacyShoutDopplerLevel", np()),
            ("__legacyWhisperRange", np()),
            ("_activeUser", v(n())),
            ("_enabled", v(n())),
            ("_volume", v(n())),
            ("_doppler", v(n())),
            ("_spatialize", v(n())),
            ("_spatialBlend", v(n())),
            ("_ignoreAudioEffects", v(n())),
            ("_minDistance", v(n())),
            ("_maxDistance", v(n())),
            ("_rollOffMode", v(n())),
            ("_distanceSpace", v(n())),
            ("_minScale", v(n())),
            ("_maxScale", v(n())),
            ("_scaleCompensation", v(fv(0.0))),
            ("_audioConfiguration", v(n())),
        ],
    )
}

/// `AudioOutput` as the Avatar Creator writes it (UpdateOrder 0).
pub fn audio_output() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("Volume", v(fv(1.0))),
            ("Source", v(n())),
            ("SpatialBlend", v(fv(1.0))),
            ("Spatialize", v(b(true))),
            ("SpatializationStartDistance", v(fv(0.01))),
            ("SpatializationTransitionRange", v(fv(0.01))),
            ("DopplerLevel", v(fv(1.0))),
            ("Pitch", v(fv(1.0))),
            ("Global", v(n())),
            ("RolloffMode", v(s("LogarithmicFadeOff"))),
            ("MinDistance", v(fv(1.0))),
            ("MaxDistance", v(fv(500.0))),
            ("Priority", v(i(128))),
            ("AudioTypeGroup", v(s("Voice"))),
            ("DistanceSpace", v(s("Local"))),
            ("MinScale", v(fv(0.0))),
            ("MaxScale", v(n())),
            ("IgnoreAudioEffects", v(b(false))),
            ("ExcludedListeners", list(vec![])),
            ("excludedUsers", list(vec![])),
        ],
    )
}

/// `AvatarVoiceRangeVisualizer` as the Avatar Creator writes it (UpdateOrder 0).
pub fn avatar_voice_range_visualizer() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("VolumeSource", v(n())),
            ("AudioOutput", v(n())),
            ("WhisperColorMin", v(col([0.05, 0.0, 0.1, 1.0], "sRGB"))),
            ("WhisperColorMax", v(col([0.125, 0.0, 0.25, 1.0], "sRGB"))),
            (
                "WhisperColorRecordingMessage",
                v(col([0.0, 0.0, 0.0, 1.0], "sRGB")),
            ),
            ("VisualRoot", v(n())),
            ("_activeUser", v(n())),
            ("_visualSize", v(n())),
            ("_visualColor", v(n())),
        ],
    )
}

/// `VisemeAnalyzer` as the Avatar Creator writes it (UpdateOrder 0).
pub fn viseme_analyzer() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("Source", v(n())),
            ("RemoteSource", v(n())),
            ("PreferredAnalyzer", v(s("OVRLipSync"))),
            ("Smoothing", v(fv(0.7))),
            ("Silence", v(n())),
            ("PP", v(n())),
            ("FF", v(n())),
            ("TH", v(n())),
            ("DD", v(n())),
            ("kk", v(n())),
            ("CH", v(n())),
            ("SS", v(n())),
            ("nn", v(n())),
            ("RR", v(n())),
            ("aa", v(n())),
            ("E", v(n())),
            ("ih", v(n())),
            ("oh", v(n())),
            ("ou", v(n())),
            ("LaughterProbability", v(n())),
        ],
    )
}

/// `MeshRenderer` as the Avatar Creator writes it (UpdateOrder 0).
pub fn mesh_renderer() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("Mesh", v(n())),
            ("Materials", list(vec![v(n())])),
            ("MaterialPropertyBlocks", list(vec![])),
            ("ShadowCastMode", v(s("On"))),
            ("MotionVectorMode", v(s("Object"))),
            ("SortingOrder", v(i(0))),
        ],
    )
}

/// `PBS_IntersectMetallic` as the Avatar Creator writes it (UpdateOrder 0).
pub fn pbs_intersect_metallic() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("HighPriorityIntegration", v(b(false))),
            ("_shader", np()),
            ("BeginTransitionStart", v(fv(0.0))),
            ("BeginTransitionEnd", v(fv(0.0))),
            ("EndTransitionStart", v(fv(0.01))),
            ("EndTransitionEnd", v(fv(0.01))),
            ("TextureScale", v(fa(&[1.0, 1.0]))),
            ("TextureOffset", v(fa(&[0.0, 0.0]))),
            ("AlbedoColor", v(col([0.0, 0.0, 0.0, 0.0], "sRGB"))),
            ("IntersectAlbedoColor", v(col([1.0, 1.0, 1.0, 1.0], "sRGB"))),
            ("AlbedoTexture", v(n())),
            ("EmissiveColor", v(col([0.0, 0.0, 0.0, 1.0], "sRGB"))),
            (
                "IntersectEmissiveColor",
                v(col([1.0, 0.5, 1.5, 1.5], "sRGB")),
            ),
            ("EmissiveMap", v(n())),
            ("NormalMap", v(n())),
            ("NormalScale", v(fv(1.0))),
            ("OcclusionMap", v(n())),
            ("Culling", v(s("Off"))),
            ("OffsetFactor", v(fv(0.0))),
            ("OffsetUnits", v(fv(0.0))),
            ("RenderQueue", v(i(-1))),
            ("Metallic", v(fv(0.0))),
            ("Smoothness", v(fv(0.0))),
            ("MetallicMap", v(n())),
        ],
    )
}

/// `SphereMesh` as the Avatar Creator writes it (UpdateOrder 0).
pub fn sphere_mesh() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("HighPriorityIntegration", v(b(false))),
            ("OverrideBoundingBox", v(b(false))),
            (
                "OverridenBoundingBox",
                v(doc(vec![
                    ("Min", fa(&[0.0, 0.0, 0.0])),
                    ("Max", fa(&[0.0, 0.0, 0.0])),
                ])),
            ),
            ("Profile", v(s("Linear"))),
            ("Radius", v(fv(1.0))),
            ("Segments", v(i(32))),
            ("Rings", v(i(16))),
            ("Shading", v(s("Smooth"))),
            ("UVScale", v(fa(&[2.0, 1.0]))),
            ("DualSided", v(b(false))),
        ],
    )
}

/// `AvatarExpressionDriver`: not in the reference (the Avatar Creator adds none to a model without face tracking
/// keys). Members from the Resonite wiki (Component:AvatarExpressionDriver, 2026-05); the values are guesses: no
/// data source (filled at run time, like `DirectVisemeDriver.MouthTrackingSource`), strength 1, no volume or
/// silence source, the entries from [`expression_entry`].
pub fn avatar_expression_driver() -> Members {
    Members::new(
        0,
        true,
        vec![
            ("DataSource", v(n())),
            ("StrengthMultiplier", v(fv(1.0))),
            ("VolumeSource", v(n())),
            ("SilenceSource", v(n())),
            ("ExpressionDrivers", list(vec![])),
        ],
    )
}

/// One `AvatarExpressionDriver.ExpressionDrivers` entry: `target` drives the blend shape weight with `expression`
/// over 0-1, not estimated when the expression is not tracked, not suppressed while speaking.
pub fn expression_entry(target: &str, expression: &str) -> M {
    obj(vec![
        ("Target", v(s(target))),
        ("Expression", v(s(expression))),
        ("EstimateIfNotTracked", v(b(false))),
        ("Min", v(fv(0.0))),
        ("Max", v(fv(1.0))),
        ("VolumeSupressionStrength", v(fv(0.0))),
    ])
}
