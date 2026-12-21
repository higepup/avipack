//! What the Avatar Descriptor gets outside the config (doc/generation/build.md, avatar setup): eye bones for eye
//! look, the view position, the face mesh for lip sync and eyelids. Nothing to configure; recomputed from the
//! derived data whenever needed.
//!
//! - eye and head bones come from the humanoid mapping (`unity::meta::map_humanoid`); a rig that doesn't map
//!   has none
//! - view position, armature space in metres (Blender axes, Z up, the avatar facing -Y): between the eye
//!   bones' heads, moved forward by 3 cm × scale. Without eyes: the head bone's head moved up by 8 cm and
//!   forward by 8 cm × scale. Scale = head bone height / 1.5 m (a 1.6 m human's head joint), 1 without a head.
//!   These are starting values to tune by testing.

use crate::derived::{Bone, ModelData, Severity, Warning};
use crate::unity::meta::{HumanBone, Limb, Side, map_humanoid};

use super::{codes, warning};

/// Where the view position came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewSource {
    /// Between the eye bones.
    Eyes,
    /// Estimated from the head bone.
    Head,
}

/// Descriptor settings guessed from the model.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AvatarSetup {
    /// Mesh with the visemes and eyelid shapes (lip sync, eyelids).
    pub face_mesh: Option<String>,
    /// Head bone.
    pub head: Option<String>,
    /// Left eye bone (eye look).
    pub eye_left: Option<String>,
    /// Right eye bone (eye look).
    pub eye_right: Option<String>,
    /// View position, armature space in metres (Blender axes).
    pub view_position: Option<[f32; 3]>,
    /// How the view position was found.
    pub view_source: Option<ViewSource>,
}

const HEAD_HEIGHT: f32 = 1.5;

/// The descriptor setup for the model; `face_mesh` comes from the shape key rules.
pub fn avatar_setup(model: &ModelData, face_mesh: Option<String>) -> (AvatarSetup, Vec<Warning>) {
    let mut setup = AvatarSetup {
        face_mesh,
        ..AvatarSetup::default()
    };
    let mut warnings = Vec::new();
    let map = model.armature.as_ref().and_then(|a| map_humanoid(a).0);
    let bone = |name: Option<&str>| -> Option<&Bone> {
        let name = name?;
        model
            .armature
            .as_ref()?
            .bones
            .iter()
            .find(|b| b.name == name)
    };
    if let Some(map) = &map {
        setup.head = map.get(HumanBone::Head).map(str::to_owned);
        setup.eye_left = map
            .get(HumanBone::Limb(Side::Left, Limb::Eye))
            .map(str::to_owned);
        setup.eye_right = map
            .get(HumanBone::Limb(Side::Right, Limb::Eye))
            .map(str::to_owned);
    }
    let head = bone(setup.head.as_deref());
    let scale = head
        .map(|h| h.head[2] / HEAD_HEIGHT)
        .filter(|s| *s > 0.0)
        .unwrap_or(1.0);

    match (
        bone(setup.eye_left.as_deref()),
        bone(setup.eye_right.as_deref()),
    ) {
        (Some(l), Some(r)) => {
            let mid = [
                (l.head[0] + r.head[0]) / 2.0,
                (l.head[1] + r.head[1]) / 2.0,
                (l.head[2] + r.head[2]) / 2.0,
            ];
            setup.view_position = Some([mid[0], mid[1] - 0.03 * scale, mid[2]]);
            setup.view_source = Some(ViewSource::Eyes);
        }
        _ => {
            warnings.push(warning(Severity::Info, codes::NO_EYE_BONES, &[], None));
            match head {
                Some(h) => {
                    setup.view_position = Some([
                        h.head[0],
                        h.head[1] - 0.08 * scale,
                        h.head[2] + 0.08 * scale,
                    ]);
                    setup.view_source = Some(ViewSource::Head);
                    warnings.push(warning(Severity::Info, codes::VIEW_FROM_HEAD, &[], None));
                }
                None => warnings.push(warning(
                    Severity::Warning,
                    codes::NO_VIEW_POSITION,
                    &[],
                    None,
                )),
            }
        }
    }
    (setup, warnings)
}
