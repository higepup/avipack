//! The Bones preview's dances (task 117, doc/ui/bones_preview.md, Bones preview): slow procedural dances played on the avatar's
//! humanoid bones, and the model's lines moved with them by their bone weights, so a chain's settings can be judged
//! on a moving avatar.
//!
//! A dance gives a few humanoid bones (found by [`humanoid_bones`]) a rotation about their head, in the rest pose's
//! world axes (Blender's: X the character's left, Y behind it, Z up), and the hips a shift. [`pose`] turns them into
//! a transform per bone, parents first (a bone carries its children). [`skin`] moves points by their four weights,
//! as the targets do (linear blend). A rig without humanoid bones still plays: nothing moves but the shift.
//!
//! Besides the procedural dances there are motion-capture clips (task 120, [`super::clip`]), played through the same
//! [`pose`].

use crate::derived::Armature;
use crate::unity::meta::{HumanBone, HumanoidMap, Limb, Side, humanoid_bones};

use super::Weights;
use super::clip;

/// A rigid transform: `r` (rows) then `t`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Affine {
    pub r: [[f32; 3]; 3],
    pub t: [f32; 3],
}

impl Affine {
    pub const IDENTITY: Affine = Affine {
        r: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        t: [0.0; 3],
    };

    pub fn apply(&self, p: [f32; 3]) -> [f32; 3] {
        let mut out = self.t;
        for (i, o) in out.iter_mut().enumerate() {
            *o += self.r[i][0] * p[0] + self.r[i][1] * p[1] + self.r[i][2] * p[2];
        }
        out
    }

    /// Turns a direction (no move).
    pub fn rotate(&self, v: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|i| self.r[i][0] * v[0] + self.r[i][1] * v[1] + self.r[i][2] * v[2])
    }

    /// `self` after `other` (`other` first).
    pub fn then_after(&self, other: &Affine) -> Affine {
        let r = std::array::from_fn(|i| {
            std::array::from_fn(|j| (0..3).map(|k| self.r[i][k] * other.r[k][j]).sum())
        });
        Affine {
            r,
            t: self.apply(other.t),
        }
    }

    /// A turn by `angle` (radians) about the unit `axis` through `centre`.
    pub fn about(axis: [f32; 3], angle: f32, centre: [f32; 3]) -> Affine {
        let r = rotation(axis, angle);
        let turned = Affine { r, t: [0.0; 3] }.apply(centre);
        Affine {
            r,
            t: std::array::from_fn(|i| centre[i] - turned[i]),
        }
    }

    /// A turn by the rotation `r` (rows) about `centre`.
    pub fn turn(r: [[f32; 3]; 3], centre: [f32; 3]) -> Affine {
        let turned = Affine { r, t: [0.0; 3] }.apply(centre);
        Affine {
            r,
            t: std::array::from_fn(|i| centre[i] - turned[i]),
        }
    }

    pub fn shift(t: [f32; 3]) -> Affine {
        Affine {
            t,
            ..Affine::IDENTITY
        }
    }
}

/// The rotation by `angle` about the unit `axis` (Rodrigues).
pub fn rotation(axis: [f32; 3], angle: f32) -> [[f32; 3]; 3] {
    let (s, c) = angle.sin_cos();
    let [x, y, z] = axis;
    let k = 1.0 - c;
    [
        [c + x * x * k, x * y * k - z * s, x * z * k + y * s],
        [y * x * k + z * s, c + y * y * k, y * z * k - x * s],
        [z * x * k - y * s, z * y * k + x * s, c + z * z * k],
    ]
}

/// The slow dances there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Dance {
    /// Side to side, the hips rolling, the head following.
    #[default]
    Sway,
    /// A small step from side to side, knees bending, arms swinging.
    Step,
    /// The hips and the chest turning against each other.
    Twist,
    /// The arms rising and falling in turn.
    Wave,
    /// A motion-capture clip: its index in [`clip::ASSETS`].
    Clip(usize),
}

impl Dance {
    pub const PROCEDURAL: [Dance; 4] = [Dance::Sway, Dance::Step, Dance::Twist, Dance::Wave];

    /// Every dance: the procedural ones, then the clips.
    pub fn all() -> Vec<Dance> {
        Self::PROCEDURAL
            .into_iter()
            .chain((0..clip::ASSETS.len()).map(Dance::Clip))
            .collect()
    }

    /// One loop, seconds.
    pub fn period(self) -> f32 {
        match self {
            Dance::Sway => 3.2,
            Dance::Step => 2.4,
            Dance::Twist => 3.0,
            Dance::Wave => 4.0,
            Dance::Clip(i) => clip::clips().get(i).map_or(1.0, clip::Clip::duration),
        }
    }

    /// The string key of its name.
    pub fn key(self) -> &'static str {
        match self {
            Dance::Sway => "physbone-dance-sway",
            Dance::Step => "physbone-dance-step",
            Dance::Twist => "physbone-dance-twist",
            Dance::Wave => "physbone-dance-wave",
            Dance::Clip(i) => clip::ASSETS.get(i).map_or("physbone-dance-sway", |a| a.key),
        }
    }
}

const X: [f32; 3] = [1.0, 0.0, 0.0];
const Y: [f32; 3] = [0.0, 1.0, 0.0];
const Z: [f32; 3] = [0.0, 0.0, 1.0];

/// What a dance does at one moment: per humanoid bone its turns (axis, radians), and the hips' shift.
struct Moves {
    turns: Vec<(HumanBone, [f32; 3], f32)>,
    shift: [f32; 3],
}

fn moves(dance: Dance, time: f32) -> Moves {
    let w = std::f32::consts::TAU / dance.period();
    let s = (w * time).sin();
    let c = (w * time).cos();
    let deg = |d: f32| d.to_radians();
    let limb = |side, l| HumanBone::Limb(side, l);
    // +1 for the character's left (its +X), -1 for the right
    let sides = [(Side::Left, 1.0f32), (Side::Right, -1.0f32)];
    let mut turns = Vec::new();
    let mut shift = [0.0; 3];
    match dance {
        Dance::Sway => {
            shift[0] = 0.035 * s;
            turns.push((HumanBone::Hips, Y, deg(4.0) * s));
            turns.push((HumanBone::Spine, Y, deg(-3.0) * s));
            turns.push((HumanBone::Chest, Y, deg(-2.0) * s));
            turns.push((HumanBone::Head, Y, deg(5.0) * c));
            for (side, k) in sides {
                // arms hang a little lower and swing with the sway
                turns.push((limb(side, Limb::UpperArm), Y, -k * deg(-8.0 + 6.0 * s * k)));
                turns.push((limb(side, Limb::LowerArm), X, deg(-12.0)));
            }
        }
        Dance::Step => {
            let bob = (1.0 - (2.0 * w * time).cos()) / 2.0;
            shift = [0.05 * s, 0.0, -0.035 * bob];
            turns.push((HumanBone::Head, X, deg(5.0) * (2.0 * w * time).sin()));
            turns.push((HumanBone::Hips, Y, deg(3.0) * s));
            for (side, k) in sides {
                let bend = deg(14.0) * bob;
                turns.push((limb(side, Limb::UpperLeg), X, -bend));
                turns.push((limb(side, Limb::LowerLeg), X, 2.0 * bend));
                turns.push((limb(side, Limb::Foot), X, -bend));
                turns.push((limb(side, Limb::UpperArm), Y, -k * deg(-10.0)));
                turns.push((limb(side, Limb::UpperArm), X, deg(15.0) * s * k));
                turns.push((limb(side, Limb::LowerArm), X, deg(-20.0)));
            }
        }
        Dance::Twist => {
            turns.push((HumanBone::Hips, Z, deg(12.0) * s));
            turns.push((HumanBone::Chest, Z, deg(-10.0) * s));
            turns.push((HumanBone::Spine, Z, deg(-4.0) * s));
            turns.push((HumanBone::Head, Z, deg(6.0) * s));
            for (side, k) in sides {
                turns.push((limb(side, Limb::UpperArm), Y, -k * deg(-12.0)));
                turns.push((limb(side, Limb::UpperArm), Z, deg(10.0) * s));
                turns.push((limb(side, Limb::LowerArm), X, deg(-25.0)));
            }
        }
        Dance::Wave => {
            turns.push((HumanBone::Spine, Y, deg(3.0) * s));
            turns.push((HumanBone::Head, Y, deg(-4.0) * s));
            for (side, k) in sides {
                // the left arm up while the right one is down
                turns.push((limb(side, Limb::UpperArm), Y, -k * deg(25.0) * s * k));
                turns.push((limb(side, Limb::LowerArm), Y, -k * deg(15.0) * s * k));
            }
        }
        Dance::Clip(_) => {}
    }
    Moves { turns, shift }
}

/// The humanoid bones of `armature`, worked out once (they don't change while it plays).
pub fn humanoid(armature: &Armature) -> HumanoidMap {
    humanoid_bones(armature)
}

/// Per bone of `armature`, its transform at `time` in `dance` (rest pose to posed), parents first.
pub fn pose(armature: &Armature, map: &HumanoidMap, dance: Dance, time: f32) -> Vec<Affine> {
    if let Dance::Clip(i) = dance
        && let Some(c) = clip::clips().get(i)
    {
        return clip::pose(armature, map, c, time);
    }
    let m = moves(dance, time);
    let index = |name: &str| armature.bones.iter().position(|b| b.name == name);
    let mut local = vec![Affine::IDENTITY; armature.bones.len()];
    for (bone, axis, angle) in &m.turns {
        let Some(i) = map.get(*bone).and_then(index) else {
            continue;
        };
        let turn = Affine::about(*axis, *angle, armature.bones[i].head);
        local[i] = local[i].then_after(&turn);
    }
    if let Some(i) = map.get(HumanBone::Hips).and_then(index) {
        local[i] = Affine::shift(m.shift).then_after(&local[i]);
    }
    let mut out: Vec<Option<Affine>> = vec![None; armature.bones.len()];
    fn resolve(
        i: usize,
        armature: &Armature,
        local: &[Affine],
        out: &mut [Option<Affine>],
        depth: usize,
    ) -> Affine {
        if let Some(a) = out[i] {
            return a;
        }
        let parent = armature.bones[i]
            .parent
            .as_deref()
            .and_then(|p| armature.bones.iter().position(|b| b.name == p))
            .filter(|_| depth < 512);
        let a = match parent {
            Some(p) => resolve(p, armature, local, out, depth + 1).then_after(&local[i]),
            None => local[i],
        };
        out[i] = Some(a);
        a
    }
    for i in 0..armature.bones.len() {
        resolve(i, armature, &local, &mut out, 0);
    }
    out.into_iter()
        .map(|a| a.unwrap_or(Affine::IDENTITY))
        .collect()
}

/// For each of `weights`' bones, its index in `armature` (none for a bone it doesn't have).
pub fn bone_indices(weights: &Weights, armature: &Armature) -> Vec<Option<usize>> {
    weights
        .bones
        .iter()
        .map(|n| armature.bones.iter().position(|b| &b.name == n))
        .collect()
}

/// `positions` moved by `pose` through their weights (linear blend of the four); a point with no weight on a known
/// bone stays. `bones` maps the weights' bones to the pose's ([`bone_indices`]).
pub fn skin(
    positions: &[[f32; 3]],
    weights: &Weights,
    bones: &[Option<usize>],
    pose: &[Affine],
    out: &mut Vec<[f32; 3]>,
) {
    out.clear();
    out.reserve(positions.len());
    for (i, p) in positions.iter().enumerate() {
        let mut acc = [0.0f32; 3];
        let mut total = 0.0f32;
        for (b, w) in weights.point(i) {
            let Some(a) = bones
                .get(b as usize)
                .copied()
                .flatten()
                .and_then(|k| pose.get(k))
            else {
                continue;
            };
            let w = w as f32 / 255.0;
            if w <= 0.0 {
                continue;
            }
            let q = a.apply(*p);
            for k in 0..3 {
                acc[k] += q[k] * w;
            }
            total += w;
        }
        out.push(if total > 0.0 {
            acc.map(|v| v / total)
        } else {
            *p
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::derived::Bone;

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4)
    }

    #[test]
    fn a_turn_about_a_point_keeps_the_point() {
        let a = Affine::about(Z, 0.7, [1.0, 2.0, 3.0]);
        assert!(close(a.apply([1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]));
        // a quarter turn about Z: X becomes Y
        let q = Affine::about(Z, std::f32::consts::FRAC_PI_2, [0.0; 3]);
        assert!(close(q.apply(X), Y));
        let both = q.then_after(&Affine::shift([1.0, 0.0, 0.0]));
        assert!(close(both.apply([0.0; 3]), Y));
    }

    fn rig() -> Armature {
        let bone = |name: &str, parent: Option<&str>, head: [f32; 3]| Bone {
            name: name.into(),
            parent: parent.map(Into::into),
            head,
            axes: None,
        };
        Armature {
            name: "Armature".into(),
            bones: vec![
                bone("Hips", None, [0.0, 0.0, 1.0]),
                bone("Spine", Some("Hips"), [0.0, 0.0, 1.15]),
                bone("Chest", Some("Spine"), [0.0, 0.0, 1.3]),
                bone("Neck", Some("Chest"), [0.0, 0.0, 1.45]),
                bone("Head", Some("Neck"), [0.0, 0.0, 1.55]),
                bone("Hair", Some("Head"), [0.0, 0.05, 1.7]),
                bone("UpperLeg.L", Some("Hips"), [0.1, 0.0, 0.95]),
                bone("LowerLeg.L", Some("UpperLeg.L"), [0.1, 0.0, 0.5]),
                bone("Foot.L", Some("LowerLeg.L"), [0.1, 0.0, 0.08]),
                bone("UpperLeg.R", Some("Hips"), [-0.1, 0.0, 0.95]),
                bone("LowerLeg.R", Some("UpperLeg.R"), [-0.1, 0.0, 0.5]),
                bone("Foot.R", Some("LowerLeg.R"), [-0.1, 0.0, 0.08]),
                bone("Shoulder.L", Some("Chest"), [0.05, 0.0, 1.42]),
                bone("UpperArm.L", Some("Shoulder.L"), [0.18, 0.0, 1.42]),
                bone("LowerArm.L", Some("UpperArm.L"), [0.45, 0.0, 1.42]),
                bone("Hand.L", Some("LowerArm.L"), [0.7, 0.0, 1.42]),
                bone("Shoulder.R", Some("Chest"), [-0.05, 0.0, 1.42]),
                bone("UpperArm.R", Some("Shoulder.R"), [-0.18, 0.0, 1.42]),
                bone("LowerArm.R", Some("UpperArm.R"), [-0.45, 0.0, 1.42]),
                bone("Hand.R", Some("LowerArm.R"), [-0.7, 0.0, 1.42]),
            ],
            added_bones: Default::default(),
        }
    }

    #[test]
    fn every_dance_moves_the_rig_and_children_follow() {
        let a = rig();
        let map = humanoid(&a);
        assert!(map.get(HumanBone::Hips).is_some());
        for dance in Dance::all() {
            let t = dance.period() / 4.0;
            let p = pose(&a, &map, dance, t);
            let moved = a
                .bones
                .iter()
                .zip(&p)
                .filter(|(b, x)| !close(x.apply(b.head), b.head))
                .count();
            assert!(moved > 0, "{dance:?}");
        }
        // the hair (not humanoid) goes where the head takes it
        let p = pose(&a, &map, Dance::Sway, 0.0);
        let head = 4;
        let hair = 5;
        let carried = p[head].apply(a.bones[hair].head);
        assert!(close(p[hair].apply(a.bones[hair].head), carried));
    }

    #[test]
    fn skinning_blends_by_the_weights() {
        let a = rig();
        let pose = vec![Affine::IDENTITY, Affine::shift([1.0, 0.0, 0.0])];
        let w = Weights {
            bones: vec!["Hips".into(), "Spine".into(), "Nope".into()],
            points: vec![
                [
                    (0, 255),
                    (super::super::NO_BONE, 0),
                    (super::super::NO_BONE, 0),
                    (super::super::NO_BONE, 0),
                ],
                [
                    (0, 128),
                    (1, 127),
                    (super::super::NO_BONE, 0),
                    (super::super::NO_BONE, 0),
                ],
                [
                    (2, 255),
                    (super::super::NO_BONE, 0),
                    (super::super::NO_BONE, 0),
                    (super::super::NO_BONE, 0),
                ],
            ],
        };
        let bones = bone_indices(&w, &a);
        assert_eq!(bones, [Some(0), Some(1), None]);
        let mut out = Vec::new();
        skin(&[[0.0; 3]; 3], &w, &bones, &pose, &mut out);
        assert!(close(out[0], [0.0; 3]));
        assert!(close(out[1], [127.0 / 255.0, 0.0, 0.0]));
        // weighted only to a bone the rig doesn't have: stays
        assert!(close(out[2], [0.0; 3]));
    }
}
