//! The PhysBones preview's lines (task 081, doc/ui/bones_preview.md, PhysBones preview): the bones and the colliders, as Unity or
//! Resonite gets them, in the material preview's space (world, metres, Blender axes) so they draw over its model.
//!
//! A bone's frame is its rest axes from the derive ([`Bone::axes`]: X, Y along the bone; Z = X × Y). Both targets
//! keep those axes (the FBX for Unity and the GLB for Resonite are written with Blender's bone axes, primary Y and
//! secondary X) and mirror X on import (right-handed to left-handed), so a collider's offset `(x, y, z)` in the
//! bone's local axes sits at `head - x X + y Y + z Z`, and a capsule runs along Y. A bone without axes (a derive
//! before task 081) gets the world's axes (X, Y up) and [`Rig::unplaced`] says so.
//!
//! Unity draws a capsule as a capsule and a plane as a square with its normal; Resonite has only sphere colliders for
//! dynamic bones, so a collider is the spheres the Resonite writer makes ([`collider_spheres`]; a plane none) and is
//! left out ([`Rig::dropped`]).

use super::MaterialWire;
use crate::config::{ColliderShape, PhysBoneCollider, Platform};
use crate::derived::{Armature, Bone};
use crate::resonite::bones::collider_spheres;

/// Segments of a full circle.
pub const CIRCLE: usize = 24;
/// Half the side of a plane collider's square, in metres.
pub const PLANE_HALF: f32 = 0.075;
/// The length of a plane's normal and of the stub drawn for a bone with no child, in metres.
pub const STUB: f32 = 0.05;

/// The lines of the preview.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rig {
    /// The bones not highlighted: a line from each bone's parent to it.
    pub bones: MaterialWire,
    /// The highlighted bones (the picked chain's, or the picked collider's bone).
    pub highlighted: MaterialWire,
    /// The colliders asked for.
    pub colliders: MaterialWire,
    /// Colliders the platform leaves out (a plane for Resonite), by name.
    pub dropped: Vec<String>,
    /// A collider was placed on a bone without rest axes (its offset or axis may point the wrong way).
    pub unplaced: bool,
}

/// A bone's frame: where it is and its axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub origin: [f32; 3],
    pub x: [f32; 3],
    pub y: [f32; 3],
    pub z: [f32; 3],
}

impl Frame {
    /// The bone's frame, and whether it had rest axes.
    pub fn of(bone: &Bone) -> (Frame, bool) {
        let ([x, y], known) = match bone.axes {
            Some(a) => (a, true),
            None => ([[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]], false),
        };
        let frame = Frame {
            origin: bone.head,
            x,
            y,
            z: cross(x, y),
        };
        (frame, known)
    }

    /// A point given in the bone's local axes as the targets read them (X mirrored).
    pub fn local(&self, p: [f32; 3]) -> [f32; 3] {
        [0, 1, 2].map(|i| self.origin[i] - p[0] * self.x[i] + p[1] * self.y[i] + p[2] * self.z[i])
    }
}

/// The bones of `armature` (`highlight` picks the ones to stand out) and `colliders` as `platform` gets them.
pub fn rig(
    armature: &Armature,
    highlight: impl Fn(&str) -> bool,
    colliders: &[&PhysBoneCollider],
    platform: Platform,
) -> Rig {
    let mut rig = Rig {
        bones: named("bones"),
        highlighted: named("highlighted"),
        colliders: named("colliders"),
        ..Default::default()
    };
    let find = |name: &str| armature.bones.iter().find(|b| b.name == name);
    let lit: Vec<bool> = armature.bones.iter().map(|b| highlight(&b.name)).collect();
    let single = lit.iter().filter(|l| **l).count() == 1;
    for (bone, &on) in armature.bones.iter().zip(&lit) {
        let parent = bone.parent.as_deref().and_then(find);
        // a line belongs to the highlighted ones when both ends are, or it leads to the one bone highlighted
        let parent_on = parent.is_some_and(|p| highlight(&p.name));
        let target = if on && (parent_on || single) {
            &mut rig.highlighted
        } else {
            &mut rig.bones
        };
        if let Some(p) = parent {
            segment(target, p.head, bone.head);
        }
        // a bone with no child: a short stub along its axis, so the chain's end shows
        let leaf = !armature
            .bones
            .iter()
            .any(|b| b.parent.as_deref() == Some(bone.name.as_str()));
        if leaf && bone.axes.is_some() {
            let (f, _) = Frame::of(bone);
            let stub_target = if on {
                &mut rig.highlighted
            } else {
                &mut rig.bones
            };
            segment(stub_target, f.origin, f.local([0.0, STUB, 0.0]));
        }
    }
    for c in colliders {
        let Some(bone) = find(&c.bone) else {
            continue;
        };
        let (f, known) = Frame::of(bone);
        let needs_axes = c.offset != [0.0; 3]
            || matches!(
                c.shape,
                ColliderShape::Capsule { .. } | ColliderShape::Plane
            );
        let wire = &mut rig.colliders;
        match (&c.shape, platform) {
            // Resonite: the spheres the writer makes, the user's own when set (task 110)
            (_, Platform::Resonite) => {
                let spheres = collider_spheres(c);
                if spheres.is_empty() {
                    rig.dropped.push(c.name.clone());
                    continue;
                }
                for s in spheres {
                    sphere(wire, &f, s.offset, s.radius);
                }
            }
            (ColliderShape::Sphere { radius }, Platform::Unity) => {
                sphere(wire, &f, c.offset, *radius)
            }
            (ColliderShape::Capsule { radius, height }, Platform::Unity) => {
                capsule(wire, &f, c.offset, *radius, *height)
            }
            (ColliderShape::Plane, Platform::Unity) => plane(wire, &f, c.offset),
        }
        rig.unplaced |= needs_axes && !known;
    }
    rig
}

/// The bones' collision radius as VRChat uses it (task 119): a capsule along each bone segment, from a bone of the
/// chain to each of its children in the chain, with the radius of the segment's first bone; a bone with no child in
/// the chain a sphere at its head. `radius` gives a bone's radius (none: not in the chain).
pub fn bone_capsules(armature: &Armature, radius: impl Fn(&str) -> Option<f32>) -> MaterialWire {
    let mut w = named("bone radius");
    for bone in &armature.bones {
        let Some(r) = radius(&bone.name) else {
            continue;
        };
        let mut child = false;
        for c in &armature.bones {
            if c.parent.as_deref() == Some(bone.name.as_str()) && radius(&c.name).is_some() {
                capsule_between(&mut w, bone.head, c.head, r);
                child = true;
            }
        }
        if !child {
            sphere_at(&mut w, bone.head, r);
        }
    }
    w
}

/// The bones' collision spheres as Resonite uses them (task 119): one sphere a bone, centre and radius.
pub fn bone_spheres(spheres: &[([f32; 3], f32)]) -> MaterialWire {
    let mut w = named("bone radius");
    for (c, r) in spheres {
        sphere_at(&mut w, *c, *r);
    }
    w
}

/// A sphere of radius `r` around the world point `c` (three circles in the world's planes).
pub fn sphere_at(w: &mut MaterialWire, c: [f32; 3], r: f32) {
    let f = Frame {
        origin: c,
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        z: [0.0, 0.0, 1.0],
    };
    sphere(w, &f, [0.0; 3], r);
}

/// A capsule of radius `r` whose end caps are centred on the world points `a` and `b`.
pub fn capsule_between(w: &mut MaterialWire, a: [f32; 3], b: [f32; 3], r: f32) {
    let d = [0, 1, 2].map(|i| b[i] - a[i]);
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if l < 1e-6 {
        sphere_at(w, a, r);
        return;
    }
    let y = d.map(|v| v / l);
    let helper = if y[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let x = cross(helper, y);
    let xl = (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt();
    let x = x.map(|v| v / xl);
    let f = Frame {
        origin: a,
        x,
        y,
        z: cross(x, y),
    };
    capsule(w, &f, [0.0, l / 2.0, 0.0], r, l + 2.0 * r);
}

fn named(name: &str) -> MaterialWire {
    MaterialWire {
        name: name.into(),
        ..Default::default()
    }
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn segment(w: &mut MaterialWire, a: [f32; 3], b: [f32; 3]) {
    let i = w.positions.len() as u32;
    w.positions.push(a);
    w.positions.push(b);
    w.edges.push([i, i + 1]);
}

/// An arc in the bone's local axes: around local `centre`, from angle `from` to `to` (radians) in the plane of the
/// local axes `u` and `v` (0 X, 1 Y, 2 Z), `segments` lines.
#[allow(clippy::too_many_arguments)]
fn arc(
    w: &mut MaterialWire,
    f: &Frame,
    centre: [f32; 3],
    r: f32,
    (u, v): (usize, usize),
    from: f32,
    to: f32,
    segments: usize,
) {
    let at = |a: f32| {
        let mut p = centre;
        p[u] += r * a.cos();
        p[v] += r * a.sin();
        f.local(p)
    };
    let start = w.positions.len() as u32;
    for k in 0..=segments {
        w.positions
            .push(at(from + (to - from) * k as f32 / segments as f32));
    }
    for k in 0..segments as u32 {
        w.edges.push([start + k, start + k + 1]);
    }
}

fn circle(w: &mut MaterialWire, f: &Frame, centre: [f32; 3], r: f32, plane: (usize, usize)) {
    arc(w, f, centre, r, plane, 0.0, std::f32::consts::TAU, CIRCLE);
}

/// Three circles, one in each plane of the bone's axes.
fn sphere(w: &mut MaterialWire, f: &Frame, centre: [f32; 3], r: f32) {
    for plane in [(0, 1), (1, 2), (2, 0)] {
        circle(w, f, centre, r, plane);
    }
}

/// A capsule along the bone's Y: its outline in the XY and ZY planes, and a circle at each end cap's centre.
fn capsule(w: &mut MaterialWire, f: &Frame, centre: [f32; 3], r: f32, height: f32) {
    use std::f32::consts::PI;
    let half = (height / 2.0 - r).max(0.0);
    let at = |dy: f32| [centre[0], centre[1] + dy, centre[2]];
    let (top, bottom) = (at(half), at(-half));
    for side in [0usize, 2] {
        // the angle runs from `side` towards Y: 0..π is the top cap, π..2π the bottom one
        arc(w, f, top, r, (side, 1), 0.0, PI, CIRCLE / 2);
        arc(w, f, bottom, r, (side, 1), PI, 2.0 * PI, CIRCLE / 2);
        for s in [-1.0, 1.0] {
            let mut a = top;
            let mut b = bottom;
            a[side] += s * r;
            b[side] += s * r;
            segment(w, f.local(a), f.local(b));
        }
    }
    circle(w, f, top, r, (2, 0));
    circle(w, f, bottom, r, (2, 0));
}

/// A plane through the collider, its normal along the bone's Y: a square in XZ and the normal.
fn plane(w: &mut MaterialWire, f: &Frame, centre: [f32; 3]) {
    let corner = |sx: f32, sz: f32| {
        f.local([
            centre[0] + sx * PLANE_HALF,
            centre[1],
            centre[2] + sz * PLANE_HALF,
        ])
    };
    let square = [
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    ];
    for k in 0..4 {
        segment(w, square[k], square[(k + 1) % 4]);
    }
    segment(
        w,
        f.local(centre),
        f.local([centre[0], centre[1] + STUB, centre[2]]),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resonite::bones::capsule_centres;

    fn bone(name: &str, parent: Option<&str>, head: [f32; 3], y: [f32; 3]) -> Bone {
        Bone {
            name: name.into(),
            parent: parent.map(Into::into),
            head,
            axes: Some([[1.0, 0.0, 0.0], y]),
        }
    }

    /// Hips up the world's Z, a tail going back (+Y) from it in two bones.
    fn armature() -> Armature {
        Armature {
            name: "Armature".into(),
            bones: vec![
                bone("Hips", None, [0.0, 0.0, 1.0], [0.0, 0.0, 1.0]),
                bone("Tail", Some("Hips"), [0.0, 0.1, 0.9], [0.0, 1.0, 0.0]),
                bone("Tail2", Some("Tail"), [0.0, 0.3, 0.9], [0.0, 1.0, 0.0]),
            ],
            added_bones: Default::default(),
        }
    }

    fn collider(bone: &str, shape: ColliderShape, offset: [f32; 3]) -> PhysBoneCollider {
        PhysBoneCollider {
            name: "C".into(),
            bone: bone.into(),
            shape,
            offset,
            resonite_spheres: None,
            resonite_spheres_off: false,
        }
    }

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4)
    }

    #[test]
    fn an_offset_is_in_the_bones_axes_with_x_mirrored() {
        let a = armature();
        // Hips: X world X, Y world up (Z), so Z = X × Y = world -Y (the front)
        let c = collider(
            "Hips",
            ColliderShape::Sphere { radius: 0.05 },
            [0.1, 0.2, 0.3],
        );
        let r = rig(&a, |_| false, &[&c], Platform::Unity);
        let centre = r.colliders.bounds().unwrap().center();
        assert!(close(centre, [-0.1, -0.3, 1.2]), "{centre:?}");
        assert_eq!(r.colliders.edges.len(), 3 * CIRCLE);
        assert!(!r.unplaced && r.dropped.is_empty());
        // the same on Resonite: a sphere is a sphere
        assert_eq!(
            rig(&a, |_| false, &[&c], Platform::Resonite).colliders,
            r.colliders
        );
    }

    #[test]
    fn a_capsule_runs_along_the_bone() {
        let a = armature();
        let c = collider(
            "Tail",
            ColliderShape::Capsule {
                radius: 0.05,
                height: 0.4,
            },
            [0.0; 3],
        );
        let b = rig(&a, |_| false, &[&c], Platform::Unity)
            .colliders
            .bounds()
            .unwrap();
        // the tail's Y is the world's +Y: 0.4 long that way, 0.1 wide across
        let size = [0, 1, 2].map(|i| b.max[i] - b.min[i]);
        assert!(close(size, [0.1, 0.4, 0.1]), "{size:?}");
        assert!(close(b.center(), [0.0, 0.1, 0.9]), "{:?}", b.center());
    }

    #[test]
    fn resonite_gets_the_writers_spheres_for_a_capsule() {
        let a = armature();
        let (radius, height) = (0.05, 0.4);
        let c = collider("Tail", ColliderShape::Capsule { radius, height }, [0.0; 3]);
        let r = rig(&a, |_| false, &[&c], Platform::Resonite);
        let n = capsule_centres(radius, height).len();
        assert!(n > 2);
        assert_eq!(r.colliders.edges.len(), n * 3 * CIRCLE);
        // as long as the capsule, end to end
        let b = r.colliders.bounds().unwrap();
        assert!((b.max[1] - b.min[1] - height).abs() < 1e-4);
    }

    #[test]
    fn a_plane_only_for_unity() {
        let a = armature();
        let c = collider("Hips", ColliderShape::Plane, [0.0; 3]);
        let unity = rig(&a, |_| false, &[&c], Platform::Unity);
        assert_eq!(unity.colliders.edges.len(), 5);
        assert!(unity.dropped.is_empty());
        let resonite = rig(&a, |_| false, &[&c], Platform::Resonite);
        assert!(resonite.colliders.edges.is_empty());
        assert_eq!(resonite.dropped, ["C"]);
    }

    #[test]
    fn the_chains_bones_are_highlighted() {
        let a = armature();
        let r = rig(&a, |b| b == "Tail" || b == "Tail2", &[], Platform::Unity);
        // Tail -> Tail2 and Tail2's stub; Hips -> Tail stays plain (the root stays put)
        assert_eq!(r.highlighted.edges.len(), 2);
        assert_eq!(r.bones.edges.len(), 1);
        // one bone alone: the line leading to it
        let r = rig(&a, |b| b == "Tail", &[], Platform::Unity);
        assert_eq!(r.highlighted.edges.len(), 1);
    }

    #[test]
    fn the_bone_radius_is_a_capsule_per_segment() {
        let a = armature();
        let w = bone_capsules(&a, |b| (b != "Hips").then_some(0.02));
        // Tail -> Tail2 a capsule; Tail2 has no child: a sphere
        let capsule_edges = 4 * (CIRCLE / 2) + 4 + 2 * CIRCLE;
        assert_eq!(w.edges.len(), capsule_edges + 3 * CIRCLE);
        let b = w.bounds().unwrap();
        // from Tail (y 0.1) to Tail2 (y 0.3), grown by the radius
        assert!(
            (b.min[1] - 0.08).abs() < 1e-4 && (b.max[1] - 0.32).abs() < 1e-4,
            "{b:?}"
        );
        assert!((b.max[0] - 0.02).abs() < 1e-4, "{b:?}");
        let s = bone_spheres(&[([0.0; 3], 0.1)]);
        assert_eq!(s.edges.len(), 3 * CIRCLE);
        assert!(close(s.bounds().unwrap().max, [0.1; 3]));
    }

    #[test]
    fn a_bone_without_axes_is_reported() {
        let mut a = armature();
        a.bones[0].axes = None;
        let offset = collider(
            "Hips",
            ColliderShape::Sphere { radius: 0.05 },
            [0.1, 0.0, 0.0],
        );
        assert!(rig(&a, |_| false, &[&offset], Platform::Unity).unplaced);
        // a sphere right on the bone needs no axes
        let plain = collider("Hips", ColliderShape::Sphere { radius: 0.05 }, [0.0; 3]);
        assert!(!rig(&a, |_| false, &[&plain], Platform::Unity).unplaced);
        // an unknown bone draws nothing
        let lost = collider("Nope", ColliderShape::Sphere { radius: 0.05 }, [0.0; 3]);
        assert!(
            rig(&a, |_| false, &[&lost], Platform::Unity)
                .colliders
                .edges
                .is_empty()
        );
    }
}
