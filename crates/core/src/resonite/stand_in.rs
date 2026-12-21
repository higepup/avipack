//! The live comparison's stand-in for the export's Resonite GLB (task 134; doc/resonite_link.md, the project's
//! side): a [`glb::Model`] built from the derived data and the config, with the names, hierarchy, material slots,
//! morph target names and bone rest transforms the export's GLB would have, and no geometry. [`super::build`]
//! reads nothing else from the GLB but the MeshX for `StaticMesh.URL`, so the tree is the package's but for that
//! URL (and for what the textures decide: the materials take their shader and texture slots from the repack plan,
//! no file is read).
//!
//! What it mirrors of the export (doc/generation/model_file.md) and Blender's glTF exporter (seen on test scenes):
//! - the exported meshes are derive's pick minus the excluded ones plus the clones ([`decimate::Plan::exported`]),
//!   sorted by name as Blender sorts objects (ASCII case-insensitive, not natural); a clone is its source's copy;
//!   baked shape keys are gone ([`AvatarConfig::baked_keys`])
//! - one skin with every bone, parents before children, siblings in Blender's order (the derived list's order:
//!   an additional model's added bones come after the bones already there); a skinned vertex without a weight adds
//!   a `neutral_bone` joint, last, below the armature
//! - a bone's rest transform: Blender's bone-local transform (Y along the bone); a root bone also takes the axis
//!   change to Y up. The export turns a model facing +Y around the up axis first ([`GlbShape::turned`])
//! - one primitive per material slot with faces, in slot order ([`GlbMesh::slots`])

use std::collections::BTreeSet;
use std::path::PathBuf;

use super::Sources;
use super::expected::{self, KeyedTree};
use super::glb::{MeshObject, Model, Node};
use super::meshx::{self, BlendShape};
use crate::config::AvatarConfig;
use crate::derived::{DerivedData, GlbShape, ModelData};
use crate::model::decimate;
use crate::textures::{assign, repack};

/// Why the stand-in can't be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StandInError {
    /// No model was read.
    NotRead,
    /// The model was read before task 134 (no [`GlbShape`], or a mesh or bone missing from it): read the files
    /// again.
    Stale,
}

/// The name of the joint Blender's glTF exporter adds for vertices without a weight.
pub const NEUTRAL_BONE: &str = "neutral_bone";

type Quat = [f64; 4];

fn mul(a: Quat, b: Quat) -> Quat {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

fn conj(q: Quat) -> Quat {
    [-q[0], -q[1], -q[2], q[3]]
}

fn rotate(q: Quat, v: [f64; 3]) -> [f64; 3] {
    let r = mul(mul(q, [v[0], v[1], v[2], 0.0]), conj(q));
    [r[0], r[1], r[2]]
}

fn normalised(q: [f32; 4]) -> Quat {
    let q = q.map(f64::from);
    let n = q.iter().map(|c| c * c).sum::<f64>().sqrt();
    if n < 1e-12 {
        [0.0, 0.0, 0.0, 1.0]
    } else {
        q.map(|c| c / n)
    }
}

/// Blender's Z up to glTF's Y up: `(x, y, z)` -> `(x, z, -y)`, -90 degrees about X.
const Y_UP: Quat = [
    -std::f64::consts::FRAC_1_SQRT_2,
    0.0,
    0.0,
    std::f64::consts::FRAC_1_SQRT_2,
];
/// The export's turn-around: 180 degrees about Z.
const TURN: Quat = [0.0, 0.0, 1.0, 0.0];

/// A glTF transform (Y up, right-handed) as the GLB reader gives it, in Resonite's space (X mirrored). The
/// rotation with `w >= 0`, as Blender turns a matrix into a quaternion.
fn node(name: &str, parent: Option<usize>, t: [f64; 3], q: Quat) -> Node {
    let q = if q[3] < 0.0 { q.map(|c| -c) } else { q };
    Node {
        name: name.to_owned(),
        parent,
        children: Vec::new(),
        translation: [-t[0] as f32, t[1] as f32, t[2] as f32],
        rotation: [q[0] as f32, -q[1] as f32, -q[2] as f32, q[3] as f32],
        scale: [1.0; 3],
    }
}

/// Blender's order of object names: byte by byte, ASCII letters without case.
fn blender_name_order(a: &str, b: &str) -> std::cmp::Ordering {
    a.bytes()
        .map(|c| c.to_ascii_lowercase())
        .cmp(b.bytes().map(|c| c.to_ascii_lowercase()))
        .then_with(|| a.cmp(b))
}

/// The stand-in GLB of `data` (the merged model) for `config`.
pub fn model(data: &ModelData, config: &AvatarConfig) -> Result<Model, StandInError> {
    let glb: &GlbShape = data.glb.as_ref().ok_or(StandInError::Stale)?;
    let baked: BTreeSet<(String, String)> = config
        .baked_keys()
        .into_iter()
        .map(|k| (k.mesh, k.key))
        .collect();
    let mut exported = decimate::plan(data, config).0.exported(data, config);
    exported.sort_by(|a, b| blender_name_order(&a.0, &b.0));
    let mut shapes = Vec::new();
    for (name, source) in &exported {
        let g = glb.meshes.get(&source.name).ok_or(StandInError::Stale)?;
        shapes.push((name, source, g));
    }

    let mut model = Model::default();
    let mut joints = Vec::new();
    if let Some(arm) = &data.armature {
        model
            .nodes
            .push(node(&arm.name, None, [0.0; 3], [0.0, 0.0, 0.0, 1.0]));
        // parents before children, siblings in the derived order
        let mut order = Vec::new();
        let mut stack: Vec<usize> = (0..arm.bones.len())
            .rev()
            .filter(|i| arm.bones[*i].parent.is_none())
            .collect();
        while let Some(i) = stack.pop() {
            order.push(i);
            let name = &arm.bones[i].name;
            stack.extend(
                (0..arm.bones.len())
                    .rev()
                    .filter(|c| arm.bones[*c].parent.as_ref() == Some(name)),
            );
        }
        let turn = |q: Quat| if glb.turned { mul(TURN, q) } else { q };
        // world rest (Blender axes, the turn-around applied) and node index per bone
        let mut world: Vec<Option<(Quat, [f64; 3], usize)>> = vec![None; arm.bones.len()];
        for i in order {
            let b = &arm.bones[i];
            let rest = glb.rest.get(&b.name).ok_or(StandInError::Stale)?;
            let q = turn(normalised(*rest));
            let mut h = b.head.map(f64::from);
            if glb.turned {
                h = rotate(TURN, h);
            }
            let parent = b
                .parent
                .as_ref()
                .and_then(|p| arm.bones.iter().position(|x| &x.name == p))
                .and_then(|p| world[p]);
            let (t, local, parent_node) = match parent {
                Some((pq, ph, pn)) => {
                    let inv = conj(pq);
                    let d = [h[0] - ph[0], h[1] - ph[1], h[2] - ph[2]];
                    (rotate(inv, d), mul(inv, q), pn)
                }
                None => (rotate(Y_UP, h), mul(Y_UP, q), 0),
            };
            let index = model.nodes.len();
            model.nodes.push(node(&b.name, Some(parent_node), t, local));
            model.nodes[parent_node].children.push(index);
            world[i] = Some((q, h, index));
            joints.push(index);
        }
        if shapes.iter().any(|(_, _, g)| g.skinned && g.unweighted) {
            let index = model.nodes.len();
            model
                .nodes
                .push(node(NEUTRAL_BONE, Some(0), [0.0; 3], Y_UP));
            model.nodes[0].children.push(index);
            joints.push(index);
        }
    }

    for (name, source, g) in shapes {
        if g.slots.is_empty() {
            continue; // no faces: no glTF mesh
        }
        let mesh = meshx::Mesh {
            blendshapes: g
                .targets
                .iter()
                .filter(|k| !baked.contains(&(source.name.clone(), (*k).clone())))
                .map(|k| BlendShape {
                    name: k.clone(),
                    ..BlendShape::default()
                })
                .collect(),
            ..meshx::Mesh::default()
        };
        model.meshes.push(MeshObject {
            name: name.clone(),
            mesh,
            materials: g
                .slots
                .iter()
                .map(|i| source.material_slots.get(*i as usize).cloned().flatten())
                .collect(),
            joints: if g.skinned && data.armature.is_some() {
                joints.clone()
            } else {
                Vec::new()
            },
        });
    }
    Ok(model)
}

/// What the package writer reads, from the read data alone: the stand-in GLB, the derived data with the texture
/// assignments applied, and the repack plan as a repack with no files (shaders and texture slots, no textures).
pub struct Project {
    pub model: Model,
    pub derived: DerivedData,
    pub repack: repack::Repack,
}

impl Project {
    pub fn new(derived: &DerivedData, config: &AvatarConfig) -> Result<Self, StandInError> {
        let data = derived.model.as_ref().ok_or(StandInError::NotRead)?;
        Self::with_model(derived, config, model(data, config)?)
    }

    /// The same with `model` instead of the stand-in (tests: a real export's GLB).
    pub fn with_model(
        derived: &DerivedData,
        config: &AvatarConfig,
        model: Model,
    ) -> Result<Self, StandInError> {
        if derived.model.is_none() {
            return Err(StandInError::NotRead);
        }
        let mut derived = derived.clone();
        assign::apply(&mut derived, &config.textures);
        let plan = repack::plan(&derived, config);
        let repack = repack::Repack {
            dir: PathBuf::new(),
            files: Vec::new(),
            materials: plan.materials,
            warnings: plan.warnings,
        };
        Ok(Self {
            model,
            derived,
            repack,
        })
    }

    /// The keyed tree of `variant`'s package (`None`: the base avatar); `None` when that variant is not built for
    /// Resonite.
    pub fn expected(&self, config: &AvatarConfig, variant: Option<&str>) -> Option<KeyedTree> {
        expected::expected(
            &self.model,
            config,
            variant,
            Sources {
                derived: &self.derived,
                repack: &self.repack,
            },
        )
    }
}
