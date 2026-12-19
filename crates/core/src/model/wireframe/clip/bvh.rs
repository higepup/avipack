//! BVH motion capture files and their conversion into dance clips (task 120). Used only by the dev tool that makes
//! the clips (`cargo run -p avipack-core --example dance_clips`); the app plays the finished clips.
//!
//! A BVH file is read as text only: the joint hierarchy (offsets, channels, end sites), then the frames' numbers.
//! The file's axes are taken as BVH's usual ones: Y up, the character facing +Z, its left at +X; they turn into the
//! rest pose's Blender axes as `(x, y, z) -> (x, -z, y)`. A joint's rotation channels apply in the order listed.

use crate::derived::{Armature, Bone};
use crate::unity::meta::{HumanBone, Limb, humanoid_bones};

use super::quat::{self, Quat};
use super::{BONES, Clip, ClipBone, Frame};

/// A joint's place and rotation.
pub type Placed = ([f32; 3], Quat);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// A position along an axis (0 X, 1 Y, 2 Z).
    Position(usize),
    /// A rotation about an axis, degrees.
    Rotation(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Joint {
    pub name: String,
    pub parent: Option<usize>,
    pub offset: [f32; 3],
    pub channels: Vec<Channel>,
    /// The end site's offset, for a joint with one.
    pub end: Option<[f32; 3]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bvh {
    /// Parents before children.
    pub joints: Vec<Joint>,
    /// Seconds per frame.
    pub frame_time: f32,
    /// Per frame, every channel's value in the joints' order.
    pub frames: Vec<Vec<f32>>,
}

impl Bvh {
    pub fn parse(text: &str) -> Result<Bvh, String> {
        let mut t = text.split_whitespace();
        let mut next = || t.next().ok_or_else(|| "the file ends early".to_string());
        fn num(s: &str) -> Result<f32, String> {
            s.parse::<f32>().map_err(|_| format!("not a number: {s}"))
        }
        if next()? != "HIERARCHY" {
            return Err("no HIERARCHY".into());
        }
        let mut joints: Vec<Joint> = Vec::new();
        let mut stack: Vec<Option<usize>> = Vec::new();
        loop {
            match next()? {
                "ROOT" | "JOINT" => {
                    let name = next()?.to_string();
                    if next()? != "{" {
                        return Err(format!("no {{ after {name}"));
                    }
                    joints.push(Joint {
                        name,
                        parent: stack.iter().rev().flatten().next().copied(),
                        offset: [0.0; 3],
                        channels: Vec::new(),
                        end: None,
                    });
                    stack.push(Some(joints.len() - 1));
                }
                "End" => {
                    if next()? != "Site" || next()? != "{" || next()? != "OFFSET" {
                        return Err("a broken End Site".into());
                    }
                    let o = [num(next()?)?, num(next()?)?, num(next()?)?];
                    if next()? != "}" {
                        return Err("a broken End Site".into());
                    }
                    if let Some(j) = stack.iter().rev().flatten().next() {
                        joints[*j].end.get_or_insert(o);
                    }
                }
                "OFFSET" => {
                    let o = [num(next()?)?, num(next()?)?, num(next()?)?];
                    let j = stack
                        .last()
                        .copied()
                        .flatten()
                        .ok_or("OFFSET outside a joint")?;
                    joints[j].offset = o;
                }
                "CHANNELS" => {
                    let n: usize = next()?.parse().map_err(|_| "a bad channel count")?;
                    let j = stack
                        .last()
                        .copied()
                        .flatten()
                        .ok_or("CHANNELS outside a joint")?;
                    for _ in 0..n {
                        let c = next()?;
                        let axis = match c.as_bytes().first() {
                            Some(b'X' | b'x') => 0,
                            Some(b'Y' | b'y') => 1,
                            Some(b'Z' | b'z') => 2,
                            _ => return Err(format!("unknown channel {c}")),
                        };
                        let ch = if c.to_lowercase().ends_with("position") {
                            Channel::Position(axis)
                        } else if c.to_lowercase().ends_with("rotation") {
                            Channel::Rotation(axis)
                        } else {
                            return Err(format!("unknown channel {c}"));
                        };
                        joints[j].channels.push(ch);
                    }
                }
                "}" => {
                    stack.pop().ok_or("an extra }")?;
                }
                "MOTION" => break,
                other => return Err(format!("unexpected {other}")),
            }
        }
        if joints.is_empty() {
            return Err("no joints".into());
        }
        if next()? != "Frames:" {
            return Err("no Frames:".into());
        }
        let count: usize = next()?.parse().map_err(|_| "a bad frame count")?;
        if next()? != "Frame" || next()? != "Time:" {
            return Err("no Frame Time:".into());
        }
        let frame_time = num(next()?)?;
        if frame_time <= 0.0 {
            return Err("a frame time of 0".into());
        }
        let width: usize = joints.iter().map(|j| j.channels.len()).sum();
        let mut frames = Vec::with_capacity(count);
        for _ in 0..count {
            let mut f = Vec::with_capacity(width);
            for _ in 0..width {
                f.push(num(next()?)?);
            }
            frames.push(f);
        }
        Ok(Bvh {
            joints,
            frame_time,
            frames,
        })
    }

    /// Per joint its place and rotation in the file's axes at `frame` (none: the rest pose, every channel 0), and
    /// the end sites' places.
    pub fn world(&self, frame: Option<usize>) -> (Vec<Placed>, Vec<[f32; 3]>) {
        let values = frame.and_then(|f| self.frames.get(f));
        let mut out: Vec<Placed> = Vec::with_capacity(self.joints.len());
        let mut ends = Vec::new();
        let mut at = 0;
        for j in &self.joints {
            let mut t = j.offset;
            let mut r = quat::IDENTITY;
            for c in &j.channels {
                let v = values.map_or(0.0, |f| f.get(at).copied().unwrap_or(0.0));
                at += 1;
                match *c {
                    Channel::Position(a) => t[a] += v,
                    Channel::Rotation(a) => {
                        let mut axis = [0.0; 3];
                        axis[a] = 1.0;
                        r = quat::mul(r, quat::axis_angle(axis, v.to_radians()));
                    }
                }
            }
            let w = match j.parent {
                Some(p) => {
                    let (pp, pr) = out[p];
                    let o = quat::rotate(pr, t);
                    ([pp[0] + o[0], pp[1] + o[1], pp[2] + o[2]], quat::mul(pr, r))
                }
                None => (t, r),
            };
            if let Some(e) = j.end {
                let o = quat::rotate(w.1, e);
                ends.push([w.0[0] + o[0], w.0[1] + o[1], w.0[2] + o[2]]);
            }
            out.push(w);
        }
        (out, ends)
    }

    /// The rest pose as an armature in Blender's axes (to find the humanoid bones by their names).
    pub fn armature(&self) -> Armature {
        let (rest, _) = self.world(None);
        Armature {
            name: "BVH".into(),
            bones: self
                .joints
                .iter()
                .zip(&rest)
                .map(|(j, (p, _))| Bone {
                    name: j.name.clone(),
                    parent: j.parent.map(|p| self.joints[p].name.clone()),
                    head: to_blender(*p),
                    axes: None,
                })
                .collect(),
            added_bones: Default::default(),
        }
    }
}

/// The file's axes (Y up, facing +Z) to Blender's (Z up, facing -Y).
pub fn to_blender(v: [f32; 3]) -> [f32; 3] {
    [v[0], -v[2], v[1]]
}

fn quat_to_blender(q: Quat) -> Quat {
    let v = to_blender([q[0], q[1], q[2]]);
    [v[0], v[1], v[2], q[3]]
}

/// Seconds over which the hips' travel is taken out of a clip ([`Motion::clip`]).
pub const TRAVEL: f32 = 1.5;

/// A whole BVH file at a clip's frame rate, in Blender's axes.
#[derive(Debug, Clone)]
pub struct Motion {
    pub fps: f32,
    pub bones: Vec<ClipBone>,
    /// Per frame, per bone its world turn from the rest pose.
    pub turns: Vec<Vec<Quat>>,
    /// Per frame, the hips' place in hips heights.
    pub hips: Vec<[f32; 3]>,
    /// Per frame, the lowest foot joint's (ankle, toes) height in hips heights.
    pub low: Vec<f32>,
}

fn length(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

impl Motion {
    /// Reads `bvh` at `fps` frames a second; the humanoid bones are found by their names as the avatar's are.
    pub fn from_bvh(bvh: &Bvh, fps: f32) -> Result<Motion, String> {
        let map = humanoid_bones(&bvh.armature());
        let index = |name: &str| bvh.joints.iter().position(|j| j.name == name);
        let mapped: Vec<(HumanBone, usize)> = BONES
            .iter()
            .filter_map(|b| Some((*b, map.get(*b).and_then(index)?)))
            .collect();
        let hips = mapped
            .iter()
            .find(|(b, _)| *b == HumanBone::Hips)
            .map(|(_, j)| *j)
            .ok_or("no hips found")?;
        // the hips height: above the feet's joints (ankles, toes), as for the avatar
        let feet: Vec<usize> = mapped
            .iter()
            .filter(|(b, _)| matches!(b, HumanBone::Limb(_, Limb::Foot | Limb::Toes)))
            .map(|(_, j)| *j)
            .collect();
        if feet.is_empty() {
            return Err("no feet found".into());
        }
        let (rest, _) = bvh.world(None);
        let rest: Vec<[f32; 3]> = rest.iter().map(|(p, _)| to_blender(*p)).collect();
        let lowest = feet.iter().map(|j| rest[*j][2]).fold(f32::MAX, f32::min);
        let height = rest[hips][2] - lowest;
        if height <= 1e-4 {
            return Err("the hips are not above the feet".into());
        }
        let scaled = |p: [f32; 3]| p.map(|v| v / height);
        let bones = mapped
            .iter()
            .map(|(b, j)| ClipBone {
                bone: *b,
                rest: scaled(std::array::from_fn(|k| rest[*j][k] - rest[hips][k])),
                tip: if *b == HumanBone::Hips {
                    [0.0; 3]
                } else {
                    tip(bvh, *j)
                },
            })
            .collect();
        let count = bvh.frames.len();
        if count == 0 {
            return Err("no frames".into());
        }
        let duration = count as f32 * bvh.frame_time;
        let n = (duration * fps).floor() as usize;
        let mut motion = Motion {
            fps,
            bones,
            turns: Vec::with_capacity(n),
            hips: Vec::with_capacity(n),
            low: Vec::with_capacity(n),
        };
        for k in 0..n {
            let f = k as f32 / fps / bvh.frame_time;
            let i0 = (f.floor() as usize).min(count - 1);
            let i1 = (i0 + 1).min(count - 1);
            let w = f - i0 as f32;
            let (a, _) = bvh.world(Some(i0));
            let (b, _) = bvh.world(Some(i1));
            motion.turns.push(
                mapped
                    .iter()
                    .map(|(_, j)| quat_to_blender(quat::slerp(a[*j].1, b[*j].1, w)))
                    .collect(),
            );
            let p: [f32; 3] =
                std::array::from_fn(|i| a[hips].0[i] + (b[hips].0[i] - a[hips].0[i]) * w);
            motion.hips.push(scaled(to_blender(p)));
            let low = feet.iter().map(|j| a[*j].0[1]).fold(f32::MAX, f32::min);
            motion.low.push(low / height);
        }
        Ok(motion)
    }

    /// Seconds to a frame.
    pub fn frame(&self, seconds: f32) -> usize {
        ((seconds * self.fps).round().max(0.0) as usize).min(self.turns.len())
    }

    /// The mean turning speed of the bones between two frames, radians a second (how lively it is).
    pub fn liveliness(&self, start: usize, end: usize) -> f32 {
        let end = end.min(self.turns.len());
        if end <= start + 1 {
            return 0.0;
        }
        let mut total = 0.0;
        for f in start + 1..end {
            for (a, b) in self.turns[f - 1].iter().zip(&self.turns[f]) {
                total += quat::angle(*a, *b);
            }
        }
        total * self.fps / ((end - start - 1) * self.bones.len().max(1)) as f32
    }

    /// How far frame `a` is from frame `b`: the bones' turns, the hips' height and their sideways speed.
    fn distance(&self, a: usize, b: usize) -> f32 {
        let turns: f32 = self.turns[a]
            .iter()
            .zip(&self.turns[b])
            .map(|(x, y)| quat::angle(*x, *y))
            .sum();
        let height = (self.hips[a][2] - self.hips[b][2]).abs();
        let speed = |f: usize| {
            let g = (f + 1).min(self.hips.len() - 1);
            [
                self.hips[g][0] - self.hips[f][0],
                self.hips[g][1] - self.hips[f][1],
            ]
        };
        let (sa, sb) = (speed(a), speed(b));
        let dv = ((sa[0] - sb[0]).powi(2) + (sa[1] - sb[1]).powi(2)).sqrt() * self.fps;
        turns + 4.0 * height + dv
    }

    /// The loop between `from` and `to` (seconds) of `min`..=`max` seconds whose end best runs into its start;
    /// returns its first frame and the frame after its last. Leaves `fade` frames before the start for
    /// [`Motion::clip`].
    pub fn find_loop(&self, from: f32, to: f32, min: f32, max: f32, fade: usize) -> (usize, usize) {
        let first = self.frame(from).max(fade + 2);
        let last = self.frame(to).min(self.turns.len().saturating_sub(3));
        let (lmin, lmax) = (self.frame(min).max(1), self.frame(max));
        let mut best = (f32::MAX, first, (first + lmin).min(last));
        let mut s = first;
        while s + lmin <= last {
            let mut e = s + lmin;
            while e <= (s + lmax).min(last) {
                let cost = self.distance(s, e)
                    + 0.5 * self.distance(s - 2, e - 2)
                    + 0.5 * self.distance(s + 2, e + 2);
                if cost < best.0 {
                    best = (cost, s, e);
                }
                e += 1;
            }
            s += 2;
        }
        (best.1, best.2)
    }

    /// The frames `start..end` as a looping clip: the last `fade` frames run into those before `start` (so the end
    /// meets the start), turned to face forward on average, the hips centred sideways and 0 for standing.
    pub fn clip(&self, start: usize, end: usize, fade: usize) -> Clip {
        assert!(start >= fade && end > start + fade && end <= self.turns.len());
        let n = end - start;
        let hips_bone = self.bones.iter().position(|b| b.bone == HumanBone::Hips);
        let ground = self.low[start - fade..end]
            .iter()
            .copied()
            .fold(f32::MAX, f32::min);
        let mut frames: Vec<Frame> = (0..n)
            .map(|i| {
                let src = start + i;
                let (turns, hips) = if i + fade >= n {
                    let other = start + i - n;
                    let w = (i + fade + 1 - n) as f32 / (fade + 1) as f32;
                    (
                        self.turns[src]
                            .iter()
                            .zip(&self.turns[other])
                            .map(|(a, b)| quat::slerp(*a, *b, w))
                            .collect(),
                        std::array::from_fn(|k| {
                            self.hips[src][k] + (self.hips[other][k] - self.hips[src][k]) * w
                        }),
                    )
                } else {
                    (self.turns[src].clone(), self.hips[src])
                };
                Frame { hips, turns }
            })
            .collect();
        // face forward (-Y) on average
        let mut sum = [0.0f32; 2];
        if let Some(h) = hips_bone {
            for f in &frames {
                let fw = quat::rotate(f.turns[h], [0.0, -1.0, 0.0]);
                sum[0] += fw[0];
                sum[1] += fw[1];
            }
        }
        let yaw = if length([sum[0], sum[1], 0.0]) > 1e-3 {
            let angle = sum[1].atan2(sum[0]);
            quat::axis_angle([0.0, 0.0, 1.0], -std::f32::consts::FRAC_PI_2 - angle)
        } else {
            quat::IDENTITY
        };
        for f in &mut frames {
            for t in &mut f.turns {
                *t = quat::mul(yaw, *t);
            }
            f.hips = quat::rotate(yaw, f.hips);
        }
        // sideways: only the sway stays, the travel (the mean over TRAVEL seconds about each frame, round the loop)
        // goes, so the dancer stays in the view
        let half = ((TRAVEL * self.fps / 2.0) as usize).min(n / 2);
        let around: Vec<[f32; 2]> = (0..n)
            .map(|i| {
                let mut s = [0.0f32; 2];
                for d in 0..=2 * half {
                    let f = &frames[(i + n + d - half) % n];
                    s[0] += f.hips[0];
                    s[1] += f.hips[1];
                }
                s.map(|v| v / (2 * half + 1) as f32)
            })
            .collect();
        for (f, m) in frames.iter_mut().zip(&around) {
            f.hips = [f.hips[0] - m[0], f.hips[1] - m[1], f.hips[2] - ground - 1.0];
        }
        Clip {
            fps: self.fps,
            bones: self.bones.clone(),
            frames,
        }
    }
}

/// The direction joint `j` points at rest, in Blender's axes: to its first child that is not on it, else its end site.
fn tip(bvh: &Bvh, j: usize) -> [f32; 3] {
    let (rest, _) = bvh.world(None);
    let mut queue: Vec<usize> = (0..bvh.joints.len())
        .filter(|&c| bvh.joints[c].parent == Some(j))
        .collect();
    while let Some(c) = (!queue.is_empty()).then(|| queue.remove(0)) {
        let d: [f32; 3] = std::array::from_fn(|k| rest[c].0[k] - rest[j].0[k]);
        if length(d) > 1e-4 {
            let l = length(d);
            return to_blender(d.map(|v| v / l));
        }
        queue.extend((0..bvh.joints.len()).filter(|&g| bvh.joints[g].parent == Some(c)));
    }
    match bvh.joints[j].end {
        Some(e) if length(e) > 1e-4 => to_blender(e.map(|v| v / length(e))),
        _ => [0.0; 3],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unity::meta::{Limb, Side};

    /// A tiny skeleton: hips, spine, head, both arms and legs, three frames at 10 fps; the left arm goes down in the
    /// last frame, the hips rise.
    const TINY: &str = "HIERARCHY
ROOT Hips
{
  OFFSET 0 0 0
  CHANNELS 6 Xposition Yposition Zposition Zrotation Yrotation Xrotation
  JOINT Spine
  {
    OFFSET 0 2 0
    CHANNELS 3 Zrotation Yrotation Xrotation
    JOINT Head
    {
      OFFSET 0 3 0
      CHANNELS 3 Zrotation Yrotation Xrotation
      End Site
      {
        OFFSET 0 1 0
      }
    }
    JOINT LeftArm
    {
      OFFSET 1 2 0
      CHANNELS 3 Zrotation Yrotation Xrotation
      JOINT LeftForeArm
      {
        OFFSET 2 0 0
        CHANNELS 3 Zrotation Yrotation Xrotation
        JOINT LeftHand
        {
          OFFSET 2 0 0
          CHANNELS 3 Zrotation Yrotation Xrotation
          End Site
          {
            OFFSET 1 0 0
          }
        }
      }
    }
    JOINT RightArm
    {
      OFFSET -1 2 0
      CHANNELS 3 Zrotation Yrotation Xrotation
      JOINT RightForeArm
      {
        OFFSET -2 0 0
        CHANNELS 3 Zrotation Yrotation Xrotation
        JOINT RightHand
        {
          OFFSET -2 0 0
          CHANNELS 3 Zrotation Yrotation Xrotation
          End Site
          {
            OFFSET -1 0 0
          }
        }
      }
    }
  }
  JOINT LeftUpLeg
  {
    OFFSET 1 0 0
    CHANNELS 3 Zrotation Yrotation Xrotation
    JOINT LeftLeg
    {
      OFFSET 0 -4 0
      CHANNELS 3 Zrotation Yrotation Xrotation
      JOINT LeftFoot
      {
        OFFSET 0 -4 0
        CHANNELS 3 Zrotation Yrotation Xrotation
        End Site
        {
          OFFSET 0 -1 1
        }
      }
    }
  }
  JOINT RightUpLeg
  {
    OFFSET -1 0 0
    CHANNELS 3 Zrotation Yrotation Xrotation
    JOINT RightLeg
    {
      OFFSET 0 -4 0
      CHANNELS 3 Zrotation Yrotation Xrotation
      JOINT RightFoot
      {
        OFFSET 0 -4 0
        CHANNELS 3 Zrotation Yrotation Xrotation
        End Site
        {
          OFFSET 0 -1 1
        }
      }
    }
  }
}
MOTION
Frames: 3
Frame Time: 0.1
0 9 0 0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0
0 9 0 0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0
0 9.9 0 0 0 0  0 0 0  0 0 0  -90 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0  0 0 0
";

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4)
    }

    #[test]
    fn a_tiny_bvh_is_read() {
        let bvh = Bvh::parse(TINY).unwrap();
        assert_eq!(bvh.joints.len(), 15);
        assert_eq!(bvh.frames.len(), 3);
        assert_eq!(bvh.frame_time, 0.1);
        assert_eq!(bvh.joints[0].channels.len(), 6);
        assert_eq!(bvh.joints[0].channels[3], Channel::Rotation(2));
        assert_eq!(bvh.joints[2].name, "Head");
        assert_eq!(bvh.joints[2].parent, Some(1));
        assert_eq!(bvh.joints[2].end, Some([0.0, 1.0, 0.0]));
        assert_eq!(bvh.joints[3].parent, Some(1));
        // the left arm turned -90 degrees about Z points down; the rest pose has every channel 0
        let (w, _) = bvh.world(Some(2));
        let (shoulder, elbow) = (w[3].0, w[4].0);
        assert!(close(shoulder, [1.0, 13.9, 0.0]), "{shoulder:?}");
        assert!(close(elbow, [1.0, 11.9, 0.0]), "{elbow:?}");
        let (rest, ends) = bvh.world(None);
        assert!(close(rest[4].0, [3.0, 4.0, 0.0]));
        assert_eq!(ends.len(), 5);
        assert!(Bvh::parse("HIERARCHY ROOT Hips { OFFSET 0 0 }").is_err());
        assert!(Bvh::parse("nope").is_err());
    }

    #[test]
    fn a_bvh_becomes_a_clip() {
        let bvh = Bvh::parse(TINY).unwrap();
        let m = Motion::from_bvh(&bvh, 10.0).unwrap();
        assert_eq!(m.turns.len(), 3);
        let bones: Vec<HumanBone> = m.bones.iter().map(|b| b.bone).collect();
        let upper = HumanBone::Limb(Side::Left, Limb::UpperArm);
        assert!(bones.contains(&HumanBone::Hips) && bones.contains(&upper));
        // hips height 8 (to the ankles): the left upper arm's head is 4/8 above the hips, 1/8 to the left
        let b = &m.bones[bones.iter().position(|b| *b == upper).unwrap()];
        assert!(close(b.rest, [1.0 / 8.0, 0.0, 4.0 / 8.0]), "{:?}", b.rest);
        // the head points up (Blender's Z)
        let head = &m.bones[bones.iter().position(|b| *b == HumanBone::Head).unwrap()];
        assert!(close(head.tip, [0.0, 0.0, 1.0]));
        // in the last frame the left arm points down: its turn takes +X to -Z
        let k = bones.iter().position(|b| *b == upper).unwrap();
        assert!(close(
            quat::rotate(m.turns[2][k], [1.0, 0.0, 0.0]),
            [0.0, 0.0, -1.0]
        ));
        assert!(close(m.hips[2], [0.0, 0.0, 9.9 / 8.0]));
        // a clip of the frames 1..3 with no fade: standing is 0, raised 0.9 / 8
        let c = m.clip(1, 3, 0);
        assert!((c.frames[0].hips[2]).abs() < 1e-4, "{:?}", c.frames[0].hips);
        assert!((c.frames[1].hips[2] - 0.9 / 8.0).abs() < 1e-4);
        let back = Clip::decode(&c.encode()).unwrap();
        assert_eq!(back.frames.len(), 2);
    }
}
