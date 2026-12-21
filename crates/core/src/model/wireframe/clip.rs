//! The Bones preview's motion-capture dance clips (task 120, doc/ui/bones_preview.md, Bones preview; the format and the
//! retargeting in doc/generation/material_preview.md, dance clips).
//!
//! A clip holds, at a fixed frame rate, a rotation per humanoid bone and the hips' shift. Each rotation is the
//! bone's **world** turn from the source's rest pose (rest to posed, the rest pose's world axes, Blender's: X the
//! character's left, Y behind it, Z up); the shift is in hips heights (the hips' height above the feet's joints in the
//! rest pose), centred sideways and 0 for standing, so it fits any avatar. With each bone the clip keeps where it sits in
//! the source's rest pose (relative to the hips, in hips heights) and for a bone at the end of a chain the direction
//! it points, so [`pose`] can make up for a rest pose other than the source's (an A-pose avatar playing a T-pose
//! capture): every bone is first turned so it points as the source's bone did at rest (the shortest turn from the
//! avatar's bone direction to the source's), then by the source's world turn.
//!
//! The clips are files in `assets/animations/` (made from BVH files by the dev tool
//! `cargo run -p avipack-core --example dance_clips`, [`bvh`]), embedded in the app ([`ASSETS`]). Stored compact
//! ([`Clip::encode`]): a rotation as the three smallest quaternion parts in 15 bits each (6 bytes), the shift as three
//! `i16`. Their sources and terms: `assets/animations/NOTICE.md`.

use std::sync::OnceLock;

use crate::derived::Armature;
use crate::unity::meta::{HumanBone, HumanoidMap, Limb, Side};

use super::dance::Affine;
use quat::Quat;

pub mod bvh;

/// The file's first bytes.
pub const MAGIC: &[u8; 4] = b"AVCL";
/// The format version after the magic.
pub const VERSION: u8 = 1;

/// The humanoid bones a clip can hold, parents first; a bone is stored by its index here.
pub const BONES: [HumanBone; 22] = {
    use HumanBone::Limb as L;
    use Limb::*;
    use Side::{Left as Lt, Right as Rt};
    [
        HumanBone::Hips,
        HumanBone::Spine,
        HumanBone::Chest,
        HumanBone::UpperChest,
        HumanBone::Neck,
        HumanBone::Head,
        L(Lt, Shoulder),
        L(Lt, UpperArm),
        L(Lt, LowerArm),
        L(Lt, Hand),
        L(Rt, Shoulder),
        L(Rt, UpperArm),
        L(Rt, LowerArm),
        L(Rt, Hand),
        L(Lt, UpperLeg),
        L(Lt, LowerLeg),
        L(Lt, Foot),
        L(Lt, Toes),
        L(Rt, UpperLeg),
        L(Rt, LowerLeg),
        L(Rt, Foot),
        L(Rt, Toes),
    ]
};

/// A clip embedded in the app.
pub struct Asset {
    /// The file's name without `.avclip`.
    pub id: &'static str,
    /// The string key of its name in the dance dropdown.
    pub key: &'static str,
    pub bytes: &'static [u8],
}

macro_rules! asset {
    ($id:literal) => {
        Asset {
            id: $id,
            key: concat!("physbone-dance-", $id),
            bytes: include_bytes!(concat!("../../../../../assets/animations/", $id, ".avclip")),
        }
    };
}

/// The clips there are (`assets/animations/NOTICE.md` says where each comes from).
pub const ASSETS: &[Asset] = &[
    asset!("slow-dance-1"),
    asset!("slow-dance-2"),
    asset!("lambada"),
    asset!("salsa"),
    asset!("chicken-dance"),
    asset!("bear-dance"),
    asset!("idle-sway"),
    asset!("waiting"),
];

/// The embedded clips, decoded once (in [`ASSETS`]' order).
pub fn clips() -> &'static [Clip] {
    static CLIPS: OnceLock<Vec<Clip>> = OnceLock::new();
    CLIPS.get_or_init(|| {
        ASSETS
            .iter()
            .map(|a| Clip::decode(a.bytes).unwrap_or_else(|e| panic!("{}: {e}", a.id)))
            .collect()
    })
}

/// A bone of a clip and where it was in the source's rest pose.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipBone {
    pub bone: HumanBone,
    /// Its head relative to the hips' head, in hips heights.
    pub rest: [f32; 3],
    /// The direction it points (to its child) for a bone at the end of a chain (head, hand, toes); zero if unknown.
    pub tip: [f32; 3],
}

/// One moment of a clip.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// The hips' shift in hips heights (sideways centred, 0 up and down for standing).
    pub hips: [f32; 3],
    /// Per bone of the clip, its world turn from the rest pose.
    pub turns: Vec<Quat>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    /// Frames a second.
    pub fps: f32,
    pub bones: Vec<ClipBone>,
    pub frames: Vec<Frame>,
}

/// The hips' shift: hips heights times this in an `i16`.
const HIPS_SCALE: f32 = 8192.0;
const QUAT_STEPS: f32 = 16383.0;

impl Clip {
    /// One loop, seconds.
    pub fn duration(&self) -> f32 {
        self.frames.len() as f32 / self.fps
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.push(VERSION);
        out.push(self.fps.round().clamp(1.0, 255.0) as u8);
        out.extend_from_slice(&(self.frames.len().min(u16::MAX as usize) as u16).to_le_bytes());
        out.push(self.bones.len() as u8);
        for b in &self.bones {
            let code = BONES
                .iter()
                .position(|x| *x == b.bone)
                .expect("a clip bone") as u8;
            out.push(code);
            for v in b.rest.iter().chain(&b.tip) {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        for f in self.frames.iter().take(u16::MAX as usize) {
            for v in f.hips {
                let q = (v * HIPS_SCALE)
                    .round()
                    .clamp(i16::MIN as f32, i16::MAX as f32) as i16;
                out.extend_from_slice(&q.to_le_bytes());
            }
            for q in &f.turns {
                out.extend_from_slice(&pack(*q));
            }
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Clip, String> {
        let mut r = Reader { bytes, at: 0 };
        if r.take(4)? != MAGIC {
            return Err("not a dance clip".into());
        }
        let version = r.u8()?;
        if version != VERSION {
            return Err(format!("clip version {version}"));
        }
        let fps = r.u8()? as f32;
        let frames = u16::from_le_bytes(r.take(2)?.try_into().expect("2")) as usize;
        let count = r.u8()? as usize;
        let mut bones = Vec::with_capacity(count);
        for _ in 0..count {
            let code = r.u8()? as usize;
            let bone = *BONES.get(code).ok_or("unknown bone")?;
            let mut v = [0.0f32; 6];
            for x in &mut v {
                *x = f32::from_le_bytes(r.take(4)?.try_into().expect("4"));
            }
            bones.push(ClipBone {
                bone,
                rest: [v[0], v[1], v[2]],
                tip: [v[3], v[4], v[5]],
            });
        }
        let mut out = Vec::with_capacity(frames);
        for _ in 0..frames {
            let mut hips = [0.0; 3];
            for h in &mut hips {
                *h = i16::from_le_bytes(r.take(2)?.try_into().expect("2")) as f32 / HIPS_SCALE;
            }
            let mut turns = Vec::with_capacity(count);
            for _ in 0..count {
                turns.push(unpack(r.take(6)?.try_into().expect("6")));
            }
            out.push(Frame { hips, turns });
        }
        if fps <= 0.0 || out.is_empty() {
            return Err("an empty clip".into());
        }
        Ok(Clip {
            fps,
            bones,
            frames: out,
        })
    }

    /// The clip at `time` (looping), between its frames.
    pub fn sample(&self, time: f32) -> Frame {
        let n = self.frames.len();
        let f = (time * self.fps).rem_euclid(n as f32);
        let i0 = (f.floor() as usize).min(n - 1);
        let i1 = (i0 + 1) % n;
        let w = f - i0 as f32;
        let (a, b) = (&self.frames[i0], &self.frames[i1]);
        Frame {
            hips: std::array::from_fn(|k| a.hips[k] + (b.hips[k] - a.hips[k]) * w),
            turns: a
                .turns
                .iter()
                .zip(&b.turns)
                .map(|(x, y)| quat::slerp(*x, *y, w))
                .collect(),
        }
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let s = self
            .bytes
            .get(self.at..self.at + n)
            .ok_or("the clip ends early")?;
        self.at += n;
        Ok(s)
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
}

/// A rotation in 6 bytes: the index of its largest part (2 bits), then the other three (made so the largest is
/// positive) in 15 bits each.
fn pack(q: Quat) -> [u8; 6] {
    let q = quat::normalize(q);
    let big = (0..4)
        .max_by(|&a, &b| q[a].abs().total_cmp(&q[b].abs()))
        .unwrap_or(3);
    let sign = if q[big] < 0.0 { -1.0 } else { 1.0 };
    let mut bits = big as u64;
    let mut shift = 2;
    for (k, v) in q.iter().enumerate() {
        if k == big {
            continue;
        }
        let v = (v * sign * std::f32::consts::SQRT_2).clamp(-1.0, 1.0);
        let n = ((v * QUAT_STEPS).round() + QUAT_STEPS) as u64;
        bits |= n << shift;
        shift += 15;
    }
    let b = bits.to_le_bytes();
    [b[0], b[1], b[2], b[3], b[4], b[5]]
}

fn unpack(b: [u8; 6]) -> Quat {
    let mut bytes = [0u8; 8];
    bytes[..6].copy_from_slice(&b);
    let bits = u64::from_le_bytes(bytes);
    let big = (bits & 3) as usize;
    let mut q = [0.0f32; 4];
    let mut shift = 2;
    let mut sum = 0.0;
    for (k, v) in q.iter_mut().enumerate() {
        if k == big {
            continue;
        }
        let n = ((bits >> shift) & 0x7fff) as f32;
        *v = (n - QUAT_STEPS) / QUAT_STEPS / std::f32::consts::SQRT_2;
        sum += *v * *v;
        shift += 15;
    }
    q[big] = (1.0 - sum).max(0.0).sqrt();
    quat::normalize(q)
}

/// The bones a bone points to, nearest first: its direction is toward the first of them both rigs have.
fn next_bones(bone: HumanBone) -> Vec<HumanBone> {
    use HumanBone as H;
    match bone {
        H::Spine => vec![H::Chest, H::UpperChest, H::Neck, H::Head],
        H::Chest => vec![H::UpperChest, H::Neck, H::Head],
        H::UpperChest => vec![H::Neck, H::Head],
        H::Neck => vec![H::Head],
        H::Limb(side, l) => {
            let next = match l {
                Limb::Shoulder => Limb::UpperArm,
                Limb::UpperArm => Limb::LowerArm,
                Limb::LowerArm => Limb::Hand,
                Limb::UpperLeg => Limb::LowerLeg,
                Limb::LowerLeg => Limb::Foot,
                Limb::Foot => Limb::Toes,
                _ => return Vec::new(),
            };
            vec![H::Limb(side, next)]
        }
        _ => Vec::new(),
    }
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

/// Per bone of `armature`, its transform at `time` in `clip` (rest pose to posed), parents first. A humanoid bone the
/// clip has turns as the source's did, made up for the rest pose (see the module); every other bone goes with its
/// parent; a bone the rig doesn't have is left out.
pub fn pose(armature: &Armature, map: &HumanoidMap, clip: &Clip, time: f32) -> Vec<Affine> {
    let frame = clip.sample(time);
    let n = armature.bones.len();
    let index = |name: &str| armature.bones.iter().position(|b| b.name == name);
    let target: Vec<Option<usize>> = clip
        .bones
        .iter()
        .map(|b| map.get(b.bone).and_then(index))
        .collect();
    let in_both = |bone: HumanBone| {
        clip.bones
            .iter()
            .position(|b| b.bone == bone)
            .filter(|&k| target[k].is_some())
    };
    let mut world: Vec<Option<Quat>> = vec![None; n];
    let mut aligned: Vec<(HumanBone, Quat)> = Vec::new();
    for (k, b) in clip.bones.iter().enumerate() {
        let Some(i) = target[k] else {
            continue;
        };
        let head = armature.bones[i].head;
        let align = match next_bones(b.bone).iter().find_map(|nb| in_both(*nb)) {
            Some(j) => {
                let t = target[j].expect("in both");
                quat::arc(
                    sub(armature.bones[t].head, head),
                    sub(clip.bones[j].rest, b.rest),
                )
            }
            None => match armature.bones[i].axes {
                Some([_, y]) if b.tip != [0.0; 3] => quat::arc(y, b.tip),
                // no direction: as the nearest parent was made up (a hand along its forearm)
                _ => {
                    let mut p = b.bone.parent();
                    let mut found = quat::IDENTITY;
                    while let Some(pb) = p {
                        if let Some((_, a)) = aligned.iter().find(|(x, _)| *x == pb) {
                            found = *a;
                            break;
                        }
                        p = pb.parent();
                    }
                    if b.bone == HumanBone::Hips {
                        quat::IDENTITY
                    } else {
                        found
                    }
                }
            },
        };
        aligned.push((b.bone, align));
        world[i] = Some(quat::mul(frame.turns[k], align));
    }
    let hips = map.get(HumanBone::Hips).and_then(index);
    // the hips height above the feet's joints (ankles, toes), as the clip's
    let feet = map
        .iter()
        .filter(|(b, _)| matches!(b, HumanBone::Limb(_, Limb::Foot | Limb::Toes)))
        .filter_map(|(_, name)| index(name))
        .map(|i| armature.bones[i].head[2])
        .fold(f32::MAX, f32::min);
    let height = hips.map_or(1.0, |h| {
        let z = armature.bones[h].head[2];
        (z - if feet < z { feet } else { 0.0 }).max(0.1)
    });
    let shift = frame.hips.map(|v| v * height);

    let mut out: Vec<Option<Affine>> = vec![None; n];
    fn resolve(
        i: usize,
        armature: &Armature,
        world: &[Option<Quat>],
        hips: (Option<usize>, [f32; 3]),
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
        let p = parent.map_or(Affine::IDENTITY, |p| {
            resolve(p, armature, world, hips, out, depth + 1)
        });
        let a = match world[i] {
            Some(q) => {
                let rest = armature.bones[i].head;
                let mut head = p.apply(rest);
                if hips.0 == Some(i) {
                    head = std::array::from_fn(|k| head[k] + hips.1[k]);
                }
                let turn = Affine::turn(quat::matrix(q), rest);
                Affine::shift(sub(head, rest)).then_after(&turn)
            }
            None => p,
        };
        out[i] = Some(a);
        a
    }
    for i in 0..n {
        resolve(i, armature, &world, (hips, shift), &mut out, 0);
    }
    out.into_iter()
        .map(|a| a.unwrap_or(Affine::IDENTITY))
        .collect()
}

/// Quaternions `[x, y, z, w]` (the clips' rotations).
pub mod quat {
    pub type Quat = [f32; 4];

    pub const IDENTITY: Quat = [0.0, 0.0, 0.0, 1.0];

    fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }

    fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    /// `a` after `b` (`b` first).
    pub fn mul(a: Quat, b: Quat) -> Quat {
        let [ax, ay, az, aw] = a;
        let [bx, by, bz, bw] = b;
        [
            aw * bx + ax * bw + ay * bz - az * by,
            aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw,
            aw * bw - ax * bx - ay * by - az * bz,
        ]
    }

    pub fn conj(q: Quat) -> Quat {
        [-q[0], -q[1], -q[2], q[3]]
    }

    pub fn dot(a: Quat, b: Quat) -> f32 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
    }

    pub fn normalize(q: Quat) -> Quat {
        let l = dot(q, q).sqrt();
        if l < 1e-12 {
            IDENTITY
        } else {
            q.map(|v| v / l)
        }
    }

    /// The turn by `angle` (radians) about the unit `axis`.
    pub fn axis_angle(axis: [f32; 3], angle: f32) -> Quat {
        let (s, c) = (angle / 2.0).sin_cos();
        [axis[0] * s, axis[1] * s, axis[2] * s, c]
    }

    pub fn rotate(q: Quat, v: [f32; 3]) -> [f32; 3] {
        let u = [q[0], q[1], q[2]];
        let t = cross(u, v).map(|x| 2.0 * x);
        let c = cross(u, t);
        std::array::from_fn(|i| v[i] + q[3] * t[i] + c[i])
    }

    /// As a matrix (rows).
    pub fn matrix(q: Quat) -> [[f32; 3]; 3] {
        let [x, y, z, w] = q;
        [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y - w * z),
                2.0 * (x * z + w * y),
            ],
            [
                2.0 * (x * y + w * z),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - w * x),
            ],
            [
                2.0 * (x * z - w * y),
                2.0 * (y * z + w * x),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ]
    }

    /// Between `a` and `b` by `t`, the short way round.
    pub fn slerp(a: Quat, b: Quat, t: f32) -> Quat {
        let mut d = dot(a, b);
        let b = if d < 0.0 {
            d = -d;
            b.map(|v| -v)
        } else {
            b
        };
        if d > 0.9995 {
            return normalize(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t));
        }
        let theta = d.clamp(-1.0, 1.0).acos();
        let s = theta.sin();
        let wa = ((1.0 - t) * theta).sin() / s;
        let wb = (t * theta).sin() / s;
        normalize(std::array::from_fn(|i| a[i] * wa + b[i] * wb))
    }

    /// The angle (radians) of the turn from `a` to `b`.
    pub fn angle(a: Quat, b: Quat) -> f32 {
        2.0 * dot(a, b).abs().min(1.0).acos()
    }

    /// The shortest turn taking the direction `from` to `to` (none if either is zero).
    pub fn arc(from: [f32; 3], to: [f32; 3]) -> Quat {
        let lf = dot3(from, from).sqrt();
        let lt = dot3(to, to).sqrt();
        if lf < 1e-6 || lt < 1e-6 {
            return IDENTITY;
        }
        let f = from.map(|v| v / lf);
        let t = to.map(|v| v / lt);
        let d = dot3(f, t);
        if d < -0.99999 {
            // half a turn about any axis square to it
            let side = if f[0].abs() < 0.9 {
                [1.0, 0.0, 0.0]
            } else {
                [0.0, 1.0, 0.0]
            };
            let c = cross(f, side);
            let l = dot3(c, c).sqrt();
            return [c[0] / l, c[1] / l, c[2] / l, 0.0];
        }
        let c = cross(f, t);
        normalize([c[0], c[1], c[2], 1.0 + d])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::derived::Bone;
    use crate::unity::meta::humanoid_bones;

    fn close(a: [f32; 3], b: [f32; 3], tol: f32) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < tol)
    }

    /// A T-pose rig (arms along X), or an A-pose one (arms 45 degrees down).
    fn rig(a_pose: bool) -> Armature {
        let bone = |name: &str, parent: Option<&str>, head: [f32; 3]| Bone {
            name: name.into(),
            parent: parent.map(Into::into),
            head,
            axes: None,
        };
        let arm = |side: f32, d: f32| {
            let (dx, dz) = if a_pose {
                (
                    d * std::f32::consts::FRAC_1_SQRT_2,
                    -d * std::f32::consts::FRAC_1_SQRT_2,
                )
            } else {
                (d, 0.0)
            };
            [side * (0.18 + dx), 0.0, 1.42 + dz]
        };
        Armature {
            name: "Armature".into(),
            bones: vec![
                bone("Hips", None, [0.0, 0.0, 1.0]),
                bone("Spine", Some("Hips"), [0.0, 0.0, 1.15]),
                bone("Chest", Some("Spine"), [0.0, 0.0, 1.3]),
                bone("Neck", Some("Chest"), [0.0, 0.0, 1.45]),
                bone("Head", Some("Neck"), [0.0, 0.0, 1.55]),
                bone("UpperLeg.L", Some("Hips"), [0.1, 0.0, 0.95]),
                bone("LowerLeg.L", Some("UpperLeg.L"), [0.1, 0.0, 0.5]),
                bone("Foot.L", Some("LowerLeg.L"), [0.1, 0.0, 0.08]),
                bone("UpperLeg.R", Some("Hips"), [-0.1, 0.0, 0.95]),
                bone("LowerLeg.R", Some("UpperLeg.R"), [-0.1, 0.0, 0.5]),
                bone("Foot.R", Some("LowerLeg.R"), [-0.1, 0.0, 0.08]),
                bone("Shoulder.L", Some("Chest"), [0.05, 0.0, 1.42]),
                bone("UpperArm.L", Some("Shoulder.L"), arm(1.0, 0.0)),
                bone("LowerArm.L", Some("UpperArm.L"), arm(1.0, 0.27)),
                bone("Hand.L", Some("LowerArm.L"), arm(1.0, 0.52)),
                bone("Shoulder.R", Some("Chest"), [-0.05, 0.0, 1.42]),
                bone("UpperArm.R", Some("Shoulder.R"), arm(-1.0, 0.0)),
                bone("LowerArm.R", Some("UpperArm.R"), arm(-1.0, 0.27)),
                bone("Hand.R", Some("LowerArm.R"), arm(-1.0, 0.52)),
            ],
            added_bones: Default::default(),
        }
    }

    /// A clip from a T-pose source: the left arm turned down by `down` (radians) about the forward axis, the
    /// hips shifted sideways and back.
    fn arm_clip(down: &[f32]) -> Clip {
        let t = rig(false);
        let map = humanoid_bones(&t);
        let hips = t.bones[0].head;
        let bones: Vec<ClipBone> = BONES
            .iter()
            .filter_map(|b| {
                let name = map.get(*b)?;
                let h = t.bones.iter().find(|x| x.name == name)?.head;
                Some(ClipBone {
                    bone: *b,
                    rest: sub(h, hips),
                    tip: [0.0; 3],
                })
            })
            .collect();
        let upper = bones
            .iter()
            .position(|b| b.bone == HumanBone::Limb(Side::Left, Limb::UpperArm))
            .unwrap();
        let frames = down
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let mut turns = vec![quat::IDENTITY; bones.len()];
                // a turn about +Y takes the left arm (+X) down; the turns are world turns, so the forearm and hand
                // (not bent) turn with it
                for t in &mut turns[upper..upper + 3] {
                    *t = quat::axis_angle([0.0, 1.0, 0.0], *a);
                }
                Frame {
                    hips: [0.01 * i as f32, 0.0, -0.02],
                    turns,
                }
            })
            .collect();
        Clip {
            fps: 30.0,
            bones,
            frames,
        }
    }

    #[test]
    fn a_clip_round_trips_through_its_file() {
        let clip = arm_clip(&[0.0, 0.3, 0.9, -1.2, 2.9]);
        let mut clip = clip;
        clip.bones[3].tip = [0.0, 0.0, 1.0];
        clip.frames[2].turns[5] = quat::normalize([0.3, -0.5, 0.1, -0.8]);
        let bytes = clip.encode();
        let back = Clip::decode(&bytes).unwrap();
        assert_eq!(back.bones, clip.bones);
        assert_eq!(back.frames.len(), clip.frames.len());
        assert_eq!(back.fps, 30.0);
        for (a, b) in clip.frames.iter().zip(&back.frames) {
            assert!(close(a.hips, b.hips, 1e-3));
            for (x, y) in a.turns.iter().zip(&b.turns) {
                assert!(quat::angle(*x, *y) < 1e-3, "{x:?} {y:?}");
            }
        }
        assert!(Clip::decode(&bytes[..bytes.len() - 1]).is_err());
        assert!(Clip::decode(b"nope").is_err());
    }

    #[test]
    fn retargeting_turns_the_arms_whatever_the_rest_pose() {
        const H: f32 = std::f32::consts::FRAC_1_SQRT_2;
        let down = std::f32::consts::FRAC_PI_4;
        let clip = arm_clip(&[down, down]);
        for a_pose in [false, true] {
            let a = rig(a_pose);
            let map = humanoid_bones(&a);
            let p = pose(&a, &map, &clip, 0.0);
            let upper = a.bones.iter().position(|b| b.name == "UpperArm.L").unwrap();
            let lower = upper + 1;
            let hand = upper + 2;
            let shoulder = p[upper].apply(a.bones[upper].head);
            let elbow = p[lower].apply(a.bones[lower].head);
            let wrist = p[hand].apply(a.bones[hand].head);
            // the upper arm points 45 degrees down, out to the left, as the source's did, also from an A-pose
            let d = sub(elbow, shoulder);
            let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            assert!(
                close(d.map(|v| v / l), [H, 0.0, -H], 1e-3),
                "{a_pose}: {d:?}"
            );
            // the forearm goes on straight (the source's is not bent)
            let e = sub(wrist, elbow);
            let le = (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt();
            assert!(close(e.map(|v| v / le), d.map(|v| v / l), 1e-3), "{a_pose}");
            // the right arm stays out as the source's (T-pose): from an A-pose it rises
            let ru = a.bones.iter().position(|b| b.name == "UpperArm.R").unwrap();
            let r = sub(
                p[ru + 1].apply(a.bones[ru + 1].head),
                p[ru].apply(a.bones[ru].head),
            );
            assert!(r[2].abs() < 1e-3 && r[0] < 0.0, "{a_pose}: {r:?}");
            // the hips are shifted by the hips height (above the ankles: 0.92)
            let hips = p[0].apply(a.bones[0].head);
            assert!(close(hips, [0.0, 0.0, 1.0 - 0.02 * 0.92], 1e-3), "{hips:?}");
        }
    }

    #[test]
    fn the_embedded_clips_loop_and_move_the_arms() {
        let a = rig(true);
        let map = humanoid_bones(&a);
        assert_eq!(clips().len(), ASSETS.len());
        for (clip, asset) in clips().iter().zip(ASSETS) {
            assert!(clip.duration() > 5.0, "{}", asset.id);
            assert!(clip.bones.len() >= 14, "{}", asset.id);
            // the end runs into the start
            let end = clip.sample(clip.duration() - 1e-4);
            let start = clip.sample(0.0);
            for (x, y) in end.turns.iter().zip(&start.turns) {
                assert!(quat::angle(*x, *y) < 0.12, "{}", asset.id);
            }
            assert!(close(end.hips, start.hips, 0.02), "{}", asset.id);
            // and the arms move on the test rig
            let hand = a.bones.iter().position(|b| b.name == "Hand.L").unwrap();
            let moved = (0..20)
                .map(|k| {
                    let p = pose(&a, &map, clip, clip.duration() * k as f32 / 20.0);
                    p[hand].apply(a.bones[hand].head)
                })
                .collect::<Vec<_>>();
            assert!(
                moved.iter().any(|m| !close(*m, moved[0], 0.02)),
                "{}",
                asset.id
            );
        }
    }

    #[test]
    fn quaternions_turn_as_matrices_do() {
        let q = quat::normalize([0.2, -0.4, 0.5, 0.7]);
        let m = quat::matrix(q);
        let v = [0.3, -1.0, 2.0];
        let by_m = Affine { r: m, t: [0.0; 3] }.apply(v);
        assert!(close(quat::rotate(q, v), by_m, 1e-5));
        let a = quat::arc([1.0, 0.0, 0.0], [0.0, 0.0, -1.0]);
        assert!(close(
            quat::rotate(a, [1.0, 0.0, 0.0]),
            [0.0, 0.0, -1.0],
            1e-5
        ));
        let flip = quat::arc([1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]);
        assert!(close(
            quat::rotate(flip, [1.0, 0.0, 0.0]),
            [-1.0, 0.0, 0.0],
            1e-5
        ));
        let half = quat::slerp(quat::IDENTITY, quat::axis_angle([0.0, 0.0, 1.0], 1.0), 0.5);
        assert!((quat::angle(quat::IDENTITY, half) - 0.5).abs() < 1e-4);
        assert!(quat::angle(quat::mul(q, quat::conj(q)), quat::IDENTITY) < 1e-4);
    }
}
