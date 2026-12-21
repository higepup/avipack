//! The performance rank estimate (task 020) against the VRChat SDK's own numbers for the reference avatar:
//! `tests/fixtures/unity2022-reference/performance.json`, made by `test/unity2022/performance_check.py`
//! (SDK 3.10.6, Unity 2022.3.22, Poiyomi Toon 10.0.31; doc/testing/unity.md). The inputs are rebuilt from the
//! fixtures: meshes and bones as Unity imported them, the PhysBones as the Unity project reader reads them, the
//! textures as ingest reads them.

use std::path::{Path, PathBuf};

use avipack_core::config::{AvatarConfig, Platform, Targets, TextureAssignment, Variant};
use avipack_core::derived::{
    Armature, Bone, DerivedData, Material, Mesh, ModelData, ModelKind, RenderMethod, TextureRole,
};
use avipack_core::performance::{Rank, Stat, estimate};
use avipack_core::textures::{ingest, repack};
use serde_json::Value;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/unity2022-reference")
}

fn json(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture().join(name)).unwrap()).unwrap()
}

/// The SDK's category name of a stat.
fn category(stat: Stat) -> &'static str {
    match stat {
        Stat::Triangles => "PolyCount",
        Stat::TextureMemory => "TextureMegabytes",
        Stat::SkinnedMeshes => "SkinnedMeshCount",
        Stat::BasicMeshes => "MeshCount",
        Stat::MaterialSlots => "MaterialCount",
        Stat::PhysBoneComponents => "PhysBoneComponentCount",
        Stat::PhysBoneTransforms => "PhysBoneTransformCount",
        Stat::PhysBoneColliders => "PhysBoneColliderCount",
        Stat::PhysBoneCollisionChecks => "PhysBoneCollisionCheckCount",
        Stat::Animators => "AnimatorCount",
        Stat::Bones => "BoneCount",
    }
}

fn sdk_rank(name: &str) -> Rank {
    match name {
        "Excellent" => Rank::Excellent,
        "Good" => Rank::Good,
        "Medium" => Rank::Medium,
        "Poor" => Rank::Poor,
        "VeryPoor" => Rank::VeryPoor,
        other => panic!("unknown rating {other}"),
    }
}

fn sdk_value(stats: &Value, stat: Stat) -> f64 {
    let v = match stat {
        Stat::Triangles => &stats["polyCount"],
        Stat::TextureMemory => &stats["textureMegabytes"],
        Stat::SkinnedMeshes => &stats["skinnedMeshCount"],
        Stat::BasicMeshes => &stats["meshCount"],
        Stat::MaterialSlots => &stats["materialCount"],
        Stat::PhysBoneComponents => &stats["physBone"]["componentCount"],
        Stat::PhysBoneTransforms => &stats["physBone"]["transformCount"],
        Stat::PhysBoneColliders => &stats["physBone"]["colliderCount"],
        Stat::PhysBoneCollisionChecks => &stats["physBone"]["collisionCheckCount"],
        Stat::Animators => &stats["animatorCount"],
        Stat::Bones => &stats["boneCount"],
    };
    v.as_f64().unwrap()
}

/// The reference avatar's inputs and config: the base prefab's renderers, the FBX's bones, the generation 1
/// avatar's PhysBones, the fixture's textures (the mask is Body's outline mask, as in the reference material).
fn inputs(perf: &Value) -> (DerivedData, AvatarConfig) {
    let reference = json("reference.json");
    let bones: Vec<Bone> = reference["fbx"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["type"] == "Transform")
        .filter_map(|o| {
            let path = o["path"].as_str()?;
            let rest = path.split_once("/Armature/")?.1;
            let mut parts: Vec<&str> = rest.split('/').collect();
            let name = parts.pop()?.to_owned();
            Some(Bone {
                name,
                parent: parts.last().map(|p| (*p).to_owned()),
                head: [0.0; 3],
                axes: None,
            })
        })
        .collect();
    let base = &perf["prefabs"][0];
    assert!(
        base["path"]
            .as_str()
            .unwrap()
            .ends_with("AvipackReference.prefab")
    );
    let meshes: Vec<Mesh> = base["renderers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| Mesh {
            name: r["path"].as_str().unwrap().to_owned(),
            parent: Some("Armature".to_owned()),
            hidden: false,
            material_slots: r["materials"]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| m.as_str().map(str::to_owned))
                .collect(),
            shape_keys: Vec::new(),
            uv_layers: Vec::new(),
            vertices: 0,
            triangles: r["triangles"].as_u64().unwrap() as u32,
        })
        .collect();
    let materials = meshes
        .iter()
        .flat_map(|m| m.material_slots.iter().flatten())
        .map(|m| Material {
            name: m.clone(),
            double_sided: false,
            render_method: RenderMethod::Unknown,
        })
        .collect();
    let textures = fixture().join("Assets/Avipack/AvipackReference/Textures");
    let ing = ingest(&[&textures]);
    let derived = DerivedData {
        model: Some(ModelData {
            glb: None,
            kind: ModelKind::Fbx,
            armature: Some(Armature {
                added_bones: Default::default(),
                name: "Armature".to_owned(),
                bones,
            }),
            meshes,
            materials,
            skipped_objects: Vec::new(),
            collections: Vec::new(),
        }),
        texture_sets: ing.texture_sets,
        texture_files: ing.texture_files,
        ..Default::default()
    };

    let (project, _) =
        avipack_core::unity::project::read(&fixture(), "AvipackReferenceGen1").unwrap();
    let mut config = AvatarConfig {
        targets: Targets::only(Platform::Unity),
        physbones: project.avatar.unwrap().physbones,
        ..Default::default()
    };
    let mask = std::path::absolute(textures.join("Body_Mask.png")).unwrap();
    config.textures.assignments.insert(
        "Body".to_owned(),
        TextureAssignment {
            maps: [(
                TextureRole::OutlineMask,
                mask.to_string_lossy().into_owned(),
            )]
            .into(),
            ..Default::default()
        },
    );
    config.variants.push(Variant {
        name: "Variant".to_owned(),
        removed: ["Glasses".to_owned()].into(),
        toggle_defaults: Default::default(),
        unity: true,
        resonite: true,
        quest: false,
    });
    (derived, config)
}

#[test]
fn the_estimate_matches_the_sdk_for_the_reference_avatar() {
    let perf = json("performance.json");
    let (derived, config) = inputs(&perf);
    let plan = repack::plan(&derived, &config);
    // Body uses its four textures in Poiyomi's slots, as the reference material does
    let body = plan
        .materials
        .iter()
        .find(|m| m.material == "Body")
        .expect("Body has textures");
    assert_eq!(body.slots.len(), 4, "{:?}", body.slots);

    for (i, variant) in [None, Some(&config.variants[0])].into_iter().enumerate() {
        let sdk = &perf["prefabs"][i];
        let e = estimate(&derived, &config, &plan, variant);
        for s in &e.stats {
            let want = sdk_value(&sdk["stats"], s.stat);
            let got = if s.stat == Stat::TextureMemory {
                s.value as f64 / (1024.0 * 1024.0)
            } else {
                s.value as f64
            };
            let tolerance = if s.stat == Stat::TextureMemory {
                0.01
            } else {
                0.0
            };
            assert!(
                (got - want).abs() <= tolerance,
                "{} {:?}: estimate {got}, SDK {want}",
                sdk["path"],
                s.stat
            );
            assert_eq!(
                s.rank,
                sdk_rank(sdk["ratings"][category(s.stat)].as_str().unwrap()),
                "{:?}",
                s.stat
            );
        }
        assert_eq!(
            e.rank,
            sdk_rank(sdk["ratings"]["Overall"].as_str().unwrap())
        );
        let limiting: Vec<Stat> = e.limiting().map(|s| s.stat).collect();
        assert_eq!(limiting, vec![Stat::SkinnedMeshes]);
    }
}
