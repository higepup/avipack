//! The rest pose in the ModelImporter's `humanDescription.skeleton`.
//!
//! Unity builds a humanoid avatar only from the transforms listed there, with their poses as the avatar's
//! reference pose: an empty list fails ("Transform 'Armature' not found in HumanDescription"), and wrong poses give
//! a valid avatar with a broken T-pose (checked in Unity 2022.3, task 028). So the list holds the model root, the
//! armature and every bone, each with its local transform as Unity imports it from the FBX.
//!
//! How Unity sees the exported FBX (doc/generation/model_file.md, export; checked against the transforms Unity reported):
//! - the model root is named after the file; the skeleton names it `<file name>(Clone)`, like Unity's own
//! - the armature object gets the FBX exporter's axis conversion (Blender Z up / -Y forward to Y up / -Z forward:
//!   -90° about X) on top of its world matrix
//! - bones keep Blender's rest matrices (bone Y along the bone): a root bone relative to the armature, the others
//!   relative to their parent bone
//! - Unity mirrors every transform from the FBX's right-handed space into its left-handed one: position
//!   `(-x, y, z)`, rotation quaternion `(x, -y, -z, w)`

use crate::model::export::ExportedArmature;

/// One transform of the skeleton, local to its parent, in Unity's space.
#[derive(Debug, Clone, PartialEq)]
pub struct SkeletonBone {
    pub name: String,
    /// Empty for the model root.
    pub parent: String,
    pub position: [f32; 3],
    /// Quaternion `x, y, z, w`.
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
}

type Mat = [[f64; 4]; 4];

/// The skeleton of the FBX `file_stem` (its file name without `.fbx`, as it is in the Unity project) from the
/// exported armature. Empty when the export did not report rest matrices.
pub fn rest_pose(file_stem: &str, armature: &ExportedArmature) -> Vec<SkeletonBone> {
    if armature.rest.is_empty() {
        return Vec::new();
    }
    let root = format!("{file_stem}(Clone)");
    let mut out = vec![SkeletonBone {
        name: root.clone(),
        parent: String::new(),
        position: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
    }];
    // Blender Z up, -Y forward -> FBX Y up, -Z forward: (x, y, z) -> (x, z, -y).
    let axis: Mat = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let object = armature.object.map_or(IDENTITY, widen);
    out.push(bone(&armature.name, &root, &mul(&axis, &object)));
    let rest = |name: &str| {
        armature
            .rest
            .iter()
            .find(|r| r.name == name)
            .map(|r| widen(r.matrix))
    };
    for b in &armature.bones {
        let Some(m) = rest(&b.name) else { continue };
        let (parent, local) = match b.parent.as_deref().and_then(|p| Some((p, rest(p)?))) {
            Some((p, pm)) => (p.to_owned(), mul(&inverse(&pm), &m)),
            None => (armature.name.clone(), m),
        };
        out.push(bone(&b.name, &parent, &local));
    }
    out
}

const IDENTITY: Mat = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

fn widen(m: [[f32; 4]; 4]) -> Mat {
    m.map(|r| r.map(f64::from))
}

fn mul(a: &Mat, b: &Mat) -> Mat {
    let mut m = [[0.0; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = (0..4).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    m
}

/// Inverse of an affine matrix (last row 0 0 0 1).
fn inverse(m: &Mat) -> Mat {
    let a = |i: usize, j: usize| m[i][j];
    let c = [
        [
            a(1, 1) * a(2, 2) - a(1, 2) * a(2, 1),
            a(0, 2) * a(2, 1) - a(0, 1) * a(2, 2),
            a(0, 1) * a(1, 2) - a(0, 2) * a(1, 1),
        ],
        [
            a(1, 2) * a(2, 0) - a(1, 0) * a(2, 2),
            a(0, 0) * a(2, 2) - a(0, 2) * a(2, 0),
            a(0, 2) * a(1, 0) - a(0, 0) * a(1, 2),
        ],
        [
            a(1, 0) * a(2, 1) - a(1, 1) * a(2, 0),
            a(0, 1) * a(2, 0) - a(0, 0) * a(2, 1),
            a(0, 0) * a(1, 1) - a(0, 1) * a(1, 0),
        ],
    ];
    let det = a(0, 0) * c[0][0] + a(0, 1) * c[1][0] + a(0, 2) * c[2][0];
    let det = if det.abs() < 1e-12 { 1.0 } else { det };
    let mut out = IDENTITY;
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = c[i][j] / det;
        }
        out[i][3] = -(0..3).map(|k| out[i][k] * m[k][3]).sum::<f64>();
    }
    out
}

/// Position, rotation (x, y, z, w) and scale of an affine matrix without shear.
fn decompose(m: &Mat) -> ([f64; 3], [f64; 4], [f64; 3]) {
    let t = [m[0][3], m[1][3], m[2][3]];
    let col = |j: usize| [m[0][j], m[1][j], m[2][j]];
    let len = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let mut s = [len(col(0)), len(col(1)), len(col(2))];
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    if det < 0.0 {
        s[0] = -s[0];
    }
    let r = |i: usize, j: usize| if s[j] == 0.0 { 0.0 } else { m[i][j] / s[j] };
    let trace = r(0, 0) + r(1, 1) + r(2, 2);
    let q = if trace > 0.0 {
        let k = 0.5 / (trace + 1.0).sqrt();
        [
            (r(2, 1) - r(1, 2)) * k,
            (r(0, 2) - r(2, 0)) * k,
            (r(1, 0) - r(0, 1)) * k,
            0.25 / k,
        ]
    } else if r(0, 0) > r(1, 1) && r(0, 0) > r(2, 2) {
        let k = 2.0 * (1.0 + r(0, 0) - r(1, 1) - r(2, 2)).sqrt();
        [
            0.25 * k,
            (r(0, 1) + r(1, 0)) / k,
            (r(0, 2) + r(2, 0)) / k,
            (r(2, 1) - r(1, 2)) / k,
        ]
    } else if r(1, 1) > r(2, 2) {
        let k = 2.0 * (1.0 + r(1, 1) - r(0, 0) - r(2, 2)).sqrt();
        [
            (r(0, 1) + r(1, 0)) / k,
            0.25 * k,
            (r(1, 2) + r(2, 1)) / k,
            (r(0, 2) - r(2, 0)) / k,
        ]
    } else {
        let k = 2.0 * (1.0 + r(2, 2) - r(0, 0) - r(1, 1)).sqrt();
        [
            (r(0, 2) + r(2, 0)) / k,
            (r(1, 2) + r(2, 1)) / k,
            0.25 * k,
            (r(1, 0) - r(0, 1)) / k,
        ]
    };
    // One sign for the same rotation: w >= 0.
    let q = if q[3] < 0.0 { q.map(|v| -v) } else { q };
    (t, q, s)
}

/// Rounds to 6 decimals, so float noise from the matrices doesn't show up in the `.meta`.
fn clean(v: f64) -> f32 {
    let r = (v * 1e6).round() / 1e6;
    if r == 0.0 { 0.0 } else { r as f32 }
}

/// A transform in Unity's space from a local matrix in the FBX's.
fn bone(name: &str, parent: &str, local: &Mat) -> SkeletonBone {
    let (t, q, s) = decompose(local);
    SkeletonBone {
        name: name.to_owned(),
        parent: parent.to_owned(),
        position: [clean(-t[0]), clean(t[1]), clean(t[2])],
        rotation: [clean(q[0]), clean(-q[1]), clean(-q[2]), clean(q[3])],
        scale: s.map(clean),
    }
}
