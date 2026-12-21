//! The Bones preview's simulation (task 115, doc/ui/bones_preview.md, Bones preview): a Resonite dynamic bone chain simulated
//! while the avatar stands or dances ([`super::dance`], task 117), so its settings can be judged by eye. Only Resonite's chains are simulated: VRChat's
//! PhysBones are not (doc/ui/bones_preview.md says why).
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
//! into it as `(x, y, z) -> (-x, -z, y)`. The avatar's pose is a transform per bone ([`Affine`], rest to posed): the
//! root follows its bone's, the goals turn with the root's rotation, a collider moves with its bone. The chain's own
//! bones are posed by the simulation instead ([`Swing::transforms`]). Fixed steps of [`DT`].

use crate::config::{DynamicBoneSettings, PhysBoneChain, PhysBoneCollider};
use crate::derived::Armature;
use crate::resonite::bones::{bone_values, chain_settings, collider_spheres};

use super::MaterialWire;
use super::dance::Affine;
use super::rig::{Frame, STUB};

/// One simulation step, seconds (Resonite steps once a frame; 60 frames a second here).
pub const DT: f32 = 1.0 / 60.0;

/// A Resonite vector in the preview's space.
pub fn from_resonite(v: [f32; 3]) -> [f32; 3] {
    [-v[0], -v[2], v[1]]
}

#[derive(Debug, Clone)]
struct Bone {
    /// The armature's bone (none for a virtual tip).
    bone: Option<usize>,
    /// Its rest place.
    head: [f32; 3],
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
    settings: DynamicBoneSettings,
    gravity: [f32; 3],
    /// The colliders' spheres: their bone, centre at rest and radius.
    spheres: Vec<(usize, [f32; 3], f32)>,
    /// The spheres where they were in the last step.
    placed: Vec<([f32; 3], f32)>,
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
                bone: Some(i),
                head: b.head,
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
                    bone: None,
                    head: pos,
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
        let spheres: Vec<(usize, [f32; 3], f32)> = colliders
            .iter()
            .filter_map(|c| find(&c.bone).map(|i| (i, Frame::of(&armature.bones[i]).0, c)))
            .flat_map(|(i, f, c)| {
                collider_spheres(c)
                    .into_iter()
                    .map(move |s| (i, f.local(s.offset), s.radius))
            })
            .collect();
        let gravity = add(
            from_resonite(settings.gravity),
            from_resonite(settings.local_force),
        );
        let placed = spheres.iter().map(|(_, c, r)| (*c, *r)).collect();
        Some(Swing {
            bones,
            settings,
            gravity,
            spheres,
            placed,
        })
    }

    /// Whether the bones have come to rest (nothing to step while the avatar stands still).
    pub fn settled(&self) -> bool {
        self.bones.iter().skip(1).all(|b| len(b.vel) < 1e-4)
    }

    /// The colliders' spheres where they were in the last step (centre, radius).
    pub fn spheres(&self) -> &[([f32; 3], f32)] {
        &self.placed
    }

    /// One step of [`DT`], the avatar in `pose` (a transform per armature bone; empty: the rest pose).
    pub fn step(&mut self, pose: &[Affine]) {
        let dt = DT;
        let idt = 1.0 / dt;
        let at = |i: usize| pose.get(i).copied().unwrap_or(Affine::IDENTITY);
        let s = &self.settings;
        let (k, c, stiffness, inertia, force) = (
            s.elasticity,
            s.damping,
            s.stiffness,
            s.inertia,
            s.inertia_force,
        );
        let stretch = s.global_stretch;
        self.placed = self
            .spheres
            .iter()
            .map(|(bone, centre, r)| (at(*bone).apply(*centre), *r))
            .collect();
        let spheres = &self.placed;
        // the root follows the avatar, and the goals turn with it
        let root_pose = at(self.bones[0].bone.unwrap_or(0));
        let root = &mut self.bones[0];
        root.prev = root.pos;
        root.pos = root_pose.apply(root.head);
        let moved = sub(root.pos, root.prev);
        for b in self.bones.iter_mut().skip(1) {
            b.pos = add(b.pos, scale(moved, inertia));
            b.prev = b.pos;
        }
        for i in 1..self.bones.len() {
            let parent = self.bones[self.bones[i].parent].pos;
            let b = &mut self.bones[i];
            let goal = add(parent, scale(root_pose.rotate(b.rest), stretch));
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
                for (centre, r) in spheres {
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

    /// Per real bone of the chain (armature index), its transform now (rest to simulated), to move the model by:
    /// the root as the pose has it; a bone with one child (a tip counts) aimed at it, as Resonite turns a bone toward
    /// its only child; any other bone turned as its parent.
    pub fn transforms(&self, pose: &[Affine]) -> Vec<(usize, Affine)> {
        let at = |i: usize| pose.get(i).copied().unwrap_or(Affine::IDENTITY);
        let root_pose = at(self.bones[0].bone.unwrap_or(0));
        let mut rot: Vec<[[f32; 3]; 3]> = vec![root_pose.r; self.bones.len()];
        let mut out = Vec::new();
        for i in 0..self.bones.len() {
            if i > 0 {
                rot[i] = rot[self.bones[i].parent];
            }
            let children: Vec<usize> = (1..self.bones.len())
                .filter(|&j| self.bones[j].parent == i)
                .collect();
            if let [only] = children[..] {
                let child = &self.bones[only];
                let from = root_pose.rotate(child.rest);
                let to = sub(child.pos, self.bones[i].pos);
                rot[i] = matmul(arc(from, to), root_pose.r);
            }
            let b = &self.bones[i];
            if let Some(index) = b.bone {
                let turned = Affine {
                    r: rot[i],
                    t: [0.0; 3],
                }
                .apply(b.head);
                out.push((
                    index,
                    Affine {
                        r: rot[i],
                        t: sub(b.pos, turned),
                    },
                ));
            }
        }
        out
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

    /// The bones' collision spheres where they are now (`BaseBoneRadius` times each bone's `RadiusModifier`),
    /// virtual tips included (task 119).
    pub fn bone_spheres(&self) -> Vec<([f32; 3], f32)> {
        self.bones.iter().map(|b| (b.pos, b.radius)).collect()
    }

    /// The bones' places now, the root first (virtual tips last), for the tests.
    pub fn positions(&self) -> Vec<[f32; 3]> {
        self.bones.iter().map(|b| b.pos).collect()
    }
}

/// The shortest rotation turning the direction of `from` onto that of `to`.
fn arc(from: [f32; 3], to: [f32; 3]) -> [[f32; 3]; 3] {
    let (a, b) = (norm(from), norm(to));
    let axis = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let sin = len(axis);
    let cos = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    if sin < 1e-7 {
        return Affine::IDENTITY.r;
    }
    super::dance::rotation(scale(axis, 1.0 / sin), sin.atan2(cos))
}

fn matmul(a: [[f32; 3]; 3], b: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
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
    fn each_bone_has_its_radius_tips_included() {
        let ch = chain(|d| {
            d.base_bone_radius = 0.02;
            d.simulate_terminal_bones = true;
        });
        let s = Swing::new(&armature(), &ch, &[]).unwrap();
        let spheres = s.bone_spheres();
        // Tail, Tail2, Tail3 and the tip after Tail3
        assert_eq!(spheres.len(), 4);
        assert!(spheres.iter().all(|(_, r)| (*r - 0.02).abs() < 1e-6));
        assert!(close(spheres[0].0, [0.0, 0.1, 1.0], 1e-6));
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
            s.step(&[]);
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
            s.step(&[]);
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
        let at = [0.05, 0.0, 0.0];
        let pose = vec![Affine::shift(at); a.bones.len()];
        for _ in 0..120 {
            s.step(&pose);
        }
        for (p, r) in s.positions().iter().zip(&rest) {
            assert!(close(*p, add(*r, at), 1e-4), "{p:?}");
        }
    }

    #[test]
    fn swaying_makes_the_tip_lag() {
        let a = armature();
        let mut s = Swing::new(&a, &chain(|d| d.inertia = 0.0), &[]).unwrap();
        let mut lagged = 0.0f32;
        for k in 0..90 {
            let x = 0.08 * (k as f32 * DT * std::f32::consts::TAU / 1.6).sin();
            s.step(&vec![Affine::shift([x, 0.0, 0.0]); a.bones.len()]);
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
        s.step(&[]);
        assert_eq!(s.spheres()[0], (centre, r));
        assert!(close(centre, [0.0, -0.03, 0.75], 1e-6), "{centre:?}");
        for _ in 0..900 {
            s.step(&[]);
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
    fn the_goals_turn_with_the_root_and_bones_aim_at_their_child() {
        let a = armature();
        // the whole avatar a quarter turn about Z through the Hips: the tail (going +Y) now goes -X
        let turn = Affine::about(
            [0.0, 0.0, 1.0],
            std::f32::consts::FRAC_PI_2,
            [0.0, 0.0, 1.0],
        );
        let pose = vec![turn; a.bones.len()];
        let mut s = Swing::new(&a, &chain(|d| d.stiffness = 1.0), &[]).unwrap();
        s.step(&pose);
        let p = s.positions();
        assert!(close(p[1], [-0.2, 0.0, 1.0], 1e-4), "{p:?}");
        // the model moves with the chain: Tail's transform takes its rest head to its place
        let t = s.transforms(&pose);
        assert_eq!(t[0].0, 1);
        assert!(close(t[1].1.apply(a.bones[2].head), p[1], 1e-4), "{t:?}");
        // and a point along the bone with it
        assert!(close(
            t[1].1.apply([0.0, 0.25, 1.0]),
            [-0.25, 0.0, 1.0],
            1e-4
        ));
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
