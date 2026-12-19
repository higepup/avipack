//! The Bones preview's swing (task 115, doc/ui.md, Bones preview): a Resonite dynamic bone chain simulated while
//! the avatar sways side to side, so its settings can be judged by eye. Only Resonite's chains are simulated: VRChat's
//! PhysBones are not (doc/ui.md says why).
//!
//! The step follows how Resonite's `DynamicBoneChain` behaves (studied from the game's own build, written here from
//! scratch): bones in order parents first; the root follows the avatar; every other bone is carried along by
//! `Inertia` of the root's movement, pulled to its goal (its rest offset from its parent, held rigid in the root's
//! frame, at the parent's new place) by `Elasticity`, slowed by `Damping` (never past a stop), pushed by
//! `InertiaForce` times the root's velocity, by gravity and the local force; then kept within the `Stiffness`
//! distance of its goal, out of the colliders' spheres, at its length from its parent, and its speed at most twice
//! what it really moved. With `SimulateTerminalBones` each leaf gets a virtual tip bone that continues it.
//!
//! Space: the preview's (world, metres, Blender axes, Z up). Resonite's vectors (Y up, X mirrored, +Z forward) turn
//! into it as `(x, y, z) -> (-x, -z, y)`. The avatar only moves, never turns, so the root's frame stays the rest
//! frame. Fixed steps of [`DT`].

use crate::config::{DynamicBoneSettings, PhysBoneChain, PhysBoneCollider};
use crate::derived::Armature;
use crate::resonite::bones::{bone_values, chain_settings, collider_spheres};

use super::MaterialWire;
use super::rig::{Frame, STUB};

/// One simulation step, seconds (Resonite steps once a frame; 60 frames a second here).
pub const DT: f32 = 1.0 / 60.0;
/// How far the avatar sways each way, metres, and how long one sway there and back takes, seconds.
pub const SWAY: f32 = 0.08;
pub const PERIOD: f32 = 1.6;

/// A Resonite vector in the preview's space.
pub fn from_resonite(v: [f32; 3]) -> [f32; 3] {
    [-v[0], -v[2], v[1]]
}

/// Where the swaying avatar is moved at `time`.
pub fn sway(time: f32) -> [f32; 3] {
    [
        SWAY * (time * std::f32::consts::TAU / PERIOD).sin(),
        0.0,
        0.0,
    ]
}

#[derive(Debug, Clone)]
struct Bone {
    /// Index of the parent bone (the root's own index for the root).
    parent: usize,
    /// The rest offset from the parent.
    rest: [f32; 3],
    length: f32,
    pos: [f32; 3],
    prev: [f32; 3],
    vel: [f32; 3],
    radius: f32,
    collide: bool,
}

/// A chain being simulated.
#[derive(Debug, Clone)]
pub struct Swing {
    bones: Vec<Bone>,
    /// The root's rest place.
    root: [f32; 3],
    settings: DynamicBoneSettings,
    gravity: [f32; 3],
    /// The colliders' spheres at rest: centre and radius.
    spheres: Vec<([f32; 3], f32)>,
    /// Simulated time, seconds.
    time: f32,
    /// Where the avatar was moved in the last step.
    at: [f32; 3],
}

impl Swing {
    /// The chain `chain` of `armature` (its root and the bones below it, without the left-out ones and what is
    /// under them), with its Resonite settings and colliders; none when the armature has no such root.
    pub fn new(
        armature: &Armature,
        chain: &PhysBoneChain,
        colliders: &[&PhysBoneCollider],
    ) -> Option<Swing> {
        let find = |name: &str| armature.bones.iter().position(|b| b.name == name);
        let root = find(&chain.root_bone)?;
        // the chain's bones, parents first (breadth first from the root), with their depth
        let mut order = vec![(root, usize::MAX, 0usize)];
        let mut k = 0;
        while k < order.len() {
            let (at, _, depth) = order[k];
            let name = &armature.bones[at].name;
            for (i, b) in armature.bones.iter().enumerate() {
                if b.parent.as_deref() == Some(name.as_str())
                    && !chain.ignored_bones.contains(&b.name)
                {
                    order.push((i, k, depth + 1));
                }
            }
            k += 1;
        }
        let deepest = order.iter().map(|o| o.2).max().unwrap_or(0).max(1) as f32;
        let settings = chain_settings(chain);
        let mut bones: Vec<Bone> = Vec::with_capacity(order.len() * 2);
        for (k, &(i, parent, depth)) in order.iter().enumerate() {
            let b = &armature.bones[i];
            let parent = if k == 0 { 0 } else { parent };
            let (modifier, collide) = if k == 0 {
                (1.0, true)
            } else {
                bone_values(chain, &b.name, depth as f32 / deepest)
            };
            let rest = sub(b.head, bones.get(parent).map_or(b.head, |p| p.pos));
            bones.push(Bone {
                parent,
                rest,
                length: len(rest),
                pos: b.head,
                prev: b.head,
                vel: [0.0; 3],
                radius: settings.base_bone_radius * modifier,
                collide,
            });
        }
        if settings.simulate_terminal_bones {
            let count = bones.len();
            for k in 0..count {
                if (1..count).any(|j| bones[j].parent == k) {
                    continue;
                }
                // continue the leaf straight on, as long as it is; a lone root along its own axis
                let leaf = &bones[k];
                let offset = if k == 0 {
                    let bone = &armature.bones[root];
                    let (f, _) = Frame::of(bone);
                    let up = bone
                        .parent
                        .as_deref()
                        .and_then(find)
                        .map(|p| sub(bone.head, armature.bones[p].head))
                        .filter(|d| len(*d) > 1e-6);
                    up.unwrap_or_else(|| sub(f.local([0.0, STUB, 0.0]), f.origin))
                } else {
                    leaf.rest
                };
                let pos = add(leaf.pos, offset);
                let tip = Bone {
                    parent: k,
                    rest: offset,
                    length: len(offset),
                    pos,
                    prev: pos,
                    vel: [0.0; 3],
                    radius: leaf.radius,
                    collide: true,
                };
                bones.push(tip);
            }
        }
        let find_bone = |name: &str| armature.bones.iter().find(|b| b.name == name);
        let spheres = colliders
            .iter()
            .filter_map(|c| find_bone(&c.bone).map(|b| (Frame::of(b).0, c)))
            .flat_map(|(f, c)| {
                collider_spheres(c)
                    .into_iter()
                    .map(move |s| (f.local(s.offset), s.radius))
            })
            .collect();
        let gravity = add(
            from_resonite(settings.gravity),
            from_resonite(settings.local_force),
        );
        Some(Swing {
            root: bones[0].pos,
            bones,
            settings,
            gravity,
            spheres,
            time: 0.0,
            at: [0.0; 3],
        })
    }

    /// Simulated time, seconds.
    pub fn time(&self) -> f32 {
        self.time
    }

    /// Where the avatar is moved now (by the sway).
    pub fn offset(&self) -> [f32; 3] {
        self.at
    }

    /// Whether the bones have come to rest (nothing to step while the avatar stands).
    pub fn settled(&self) -> bool {
        self.at == [0.0; 3] && self.bones.iter().skip(1).all(|b| len(b.vel) < 1e-4)
    }

    /// The colliders' spheres where they are now (centre, radius), for the tests.
    pub fn spheres(&self) -> Vec<([f32; 3], f32)> {
        self.spheres
            .iter()
            .map(|(c, r)| (add(*c, self.at), *r))
            .collect()
    }

    /// One step of [`DT`], the avatar swaying when `swaying` (else standing at its rest place).
    pub fn step(&mut self, swaying: bool) {
        let dt = DT;
        let idt = 1.0 / dt;
        if swaying {
            self.time += dt;
        }
        let s = &self.settings;
        let (k, c, stiffness, inertia, force) = (
            s.elasticity,
            s.damping,
            s.stiffness,
            s.inertia,
            s.inertia_force,
        );
        let stretch = s.global_stretch;
        let offset = if swaying { sway(self.time) } else { [0.0; 3] };
        self.at = offset;
        let spheres: Vec<([f32; 3], f32)> = self
            .spheres
            .iter()
            .map(|(centre, r)| (add(*centre, offset), *r))
            .collect();
        // the root follows the avatar
        let root = &mut self.bones[0];
        root.prev = root.pos;
        root.pos = add(self.root, offset);
        let moved = sub(root.pos, root.prev);
        for b in self.bones.iter_mut().skip(1) {
            b.pos = add(b.pos, scale(moved, inertia));
            b.prev = b.pos;
        }
        for i in 1..self.bones.len() {
            let parent = self.bones[self.bones[i].parent].pos;
            let b = &mut self.bones[i];
            let goal = add(parent, scale(b.rest, stretch));
            let spring = scale(sub(goal, b.pos), k);
            let mut damp = scale(b.vel, -c);
            let most = len(b.vel) * idt;
            if len(damp) > most {
                damp = scale(norm(damp), most);
            }
            let acc = add(
                add(spring, damp),
                add(scale(moved, idt * force), self.gravity),
            );
            b.vel = add(b.vel, scale(acc, dt));
            b.pos = add(b.pos, scale(b.vel, dt));
            // kept near its goal
            if stiffness > 0.0 {
                let most = 2.0 * (1.0 - stiffness) * b.length * stretch;
                let away = sub(b.pos, goal);
                if len(away) > most {
                    b.pos = add(goal, scale(norm(away), most));
                }
            }
            // out of the colliders
            if b.collide {
                for (centre, r) in &spheres {
                    let d = sub(b.pos, *centre);
                    let reach = r + b.radius;
                    let l = len(d);
                    if l < reach && l > 1e-9 {
                        b.pos = add(*centre, scale(d, reach / l));
                    }
                }
            }
            // its length from its parent
            let d = sub(b.pos, parent);
            let l = len(d);
            if l > 1e-9 {
                b.pos = add(parent, scale(d, b.length * stretch / l));
            }
            // no faster than twice what it moved
            let real = len(sub(b.pos, b.prev)) * idt;
            let speed = len(b.vel);
            if speed > 2.0 * real && speed > 0.0 {
                b.vel = scale(b.vel, 2.0 * real / speed);
            }
        }
    }

    /// The chain's lines where the bones are now: parent to bone, virtual tips included.
    pub fn lines(&self) -> MaterialWire {
        let mut w = MaterialWire {
            name: "swing".into(),
            ..Default::default()
        };
        for (i, b) in self.bones.iter().enumerate().skip(1) {
            let at = w.positions.len() as u32;
            w.positions.push(self.bones[b.parent].pos);
            w.positions.push(self.bones[i].pos);
            w.edges.push([at, at + 1]);
        }
        w
    }

    /// The bones' places now, the root first (virtual tips last), for the tests.
    pub fn positions(&self) -> Vec<[f32; 3]> {
        self.bones.iter().map(|b| b.pos).collect()
    }
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn len(a: [f32; 3]) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn norm(a: [f32; 3]) -> [f32; 3] {
    let l = len(a);
    if l > 0.0 { scale(a, 1.0 / l) } else { a }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ColliderShape, PhysBoneChain};
    use crate::derived::Bone as ArmBone;

    /// Hips at 1 m, a tail going back (+Y) in three bones of 0.1 m.
    fn armature() -> Armature {
        let bone = |name: &str, parent: Option<&str>, head: [f32; 3]| ArmBone {
            name: name.into(),
            parent: parent.map(Into::into),
            head,
            axes: Some([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]),
        };
        Armature {
            name: "Armature".into(),
            bones: vec![
                bone("Hips", None, [0.0, 0.0, 1.0]),
                bone("Tail", Some("Hips"), [0.0, 0.1, 1.0]),
                bone("Tail2", Some("Tail"), [0.0, 0.2, 1.0]),
                bone("Tail3", Some("Tail2"), [0.0, 0.3, 1.0]),
            ],
            added_bones: Default::default(),
        }
    }

    fn chain(edit: impl FnOnce(&mut DynamicBoneSettings)) -> PhysBoneChain {
        let mut d = DynamicBoneSettings::default();
        edit(&mut d);
        PhysBoneChain {
            root_bone: "Tail".into(),
            ignored_bones: Vec::new(),
            kind: Default::default(),
            origin: Default::default(),
            settings: Default::default(),
            colliders: Vec::new(),
            resonite_per_child: false,
            dynamic_bone: Some(d),
            dynamic_bone_off: false,
        }
    }

    fn close(a: [f32; 3], b: [f32; 3], e: f32) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < e)
    }

    #[test]
    fn a_still_chain_without_gravity_stays_at_rest() {
        let a = armature();
        let mut s = Swing::new(&a, &chain(|_| {}), &[]).unwrap();
        let rest = s.positions();
        // root, two bones and a virtual tip after Tail3
        assert_eq!(rest.len(), 4);
        assert!(close(rest[3], [0.0, 0.4, 1.0], 1e-6));
        for _ in 0..120 {
            s.step(false);
        }
        for (p, r) in s.positions().iter().zip(&rest) {
            assert!(close(*p, *r, 1e-5), "{p:?} {r:?}");
        }
        assert_eq!(s.lines().edges.len(), 3);
    }

    #[test]
    fn gravity_bends_the_chain_down_and_lengths_hold() {
        let a = armature();
        // Resonite's gravity is -Y: down here
        let mut s = Swing::new(
            &a,
            &chain(|d| {
                d.gravity = [0.0, -9.81, 0.0];
                d.stiffness = 0.0;
            }),
            &[],
        )
        .unwrap();
        for _ in 0..600 {
            s.step(false);
        }
        let p = s.positions();
        assert!(p[3][2] < 1.0 - 0.01, "the tip sank: {:?}", p[3]);
        for i in 1..p.len() {
            assert!((len(sub(p[i], p[i - 1])) - 0.1).abs() < 1e-4);
        }
    }

    #[test]
    fn stiffness_one_holds_the_rest_shape() {
        let a = armature();
        let mut s = Swing::new(
            &a,
            &chain(|d| {
                d.gravity = [0.0, -9.81, 0.0];
                d.stiffness = 1.0;
            }),
            &[],
        )
        .unwrap();
        let rest = s.positions();
        for _ in 0..120 {
            s.step(true);
        }
        let at = s.offset();
        assert_eq!(at, sway(s.time()));
        for (p, r) in s.positions().iter().zip(&rest) {
            assert!(close(*p, add(*r, at), 1e-4), "{p:?}");
        }
    }

    #[test]
    fn swaying_makes_the_tip_lag() {
        let a = armature();
        let mut s = Swing::new(&a, &chain(|d| d.inertia = 0.0), &[]).unwrap();
        let mut lagged = 0.0f32;
        for _ in 0..90 {
            s.step(true);
            let p = s.positions();
            lagged = lagged.max((p[3][0] - p[0][0]).abs());
        }
        assert!(lagged > 0.005, "{lagged}");
        // still the right lengths
        let p = s.positions();
        assert!((len(sub(p[1], p[0])) - 0.1).abs() < 1e-4);
    }

    #[test]
    fn a_collider_pushes_the_bones_out() {
        let a = armature();
        // a weak spring: the chain hangs from the Hips; a ball in its way, a little to the front
        let ball = PhysBoneCollider {
            name: "Ball".into(),
            bone: "Hips".into(),
            shape: ColliderShape::Sphere { radius: 0.05 },
            offset: [0.0, -0.03, -0.25],
            resonite_spheres: None,
            resonite_spheres_off: false,
        };
        let mut ch = chain(|d| {
            d.gravity = [0.0, -9.81, 0.0];
            d.stiffness = 0.0;
            d.elasticity = 0.5;
            d.base_bone_radius = 0.0;
        });
        ch.root_bone = "Hips".into();
        let mut s = Swing::new(&a, &ch, &[&ball]).unwrap();
        let (centre, r) = s.spheres()[0];
        assert!(close(centre, [0.0, -0.03, 0.75], 1e-6), "{centre:?}");
        for _ in 0..900 {
            s.step(false);
        }
        let p = s.positions();
        // it hangs down, kept (about: the length fix comes after the push) out of the ball, behind it
        assert!(p[4][2] < 0.7, "{p:?}");
        for q in p.iter().skip(1) {
            assert!(len(sub(*q, centre)) > 0.9 * r, "{q:?}");
        }
        assert!(p[3][1] > 0.0, "{p:?}");
    }

    #[test]
    fn left_out_bones_are_not_simulated() {
        let a = armature();
        let mut ch = chain(|d| d.simulate_terminal_bones = false);
        ch.ignored_bones = vec!["Tail3".into()];
        let s = Swing::new(&a, &ch, &[]).unwrap();
        assert_eq!(s.positions().len(), 2);
        assert!(Swing::new(&a, &chain(|_| {}).with_root("Nope"), &[]).is_none());
    }

    trait WithRoot {
        fn with_root(self, root: &str) -> Self;
    }

    impl WithRoot for PhysBoneChain {
        fn with_root(mut self, root: &str) -> Self {
            self.root_bone = root.into();
            self
        }
    }
}
