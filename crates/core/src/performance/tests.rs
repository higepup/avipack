use super::*;
use crate::config::{Decimation, MeshClone, PhysBoneChain, PhysBoneCollider, Targets, Toggle};
use crate::derived::{Armature, Bone, MeshDecimation, ModelData, ModelKind, ShapeKey};

fn mesh(name: &str, triangles: u32, materials: &[&str]) -> Mesh {
    Mesh {
        name: name.to_owned(),
        parent: None,
        hidden: false,
        material_slots: materials.iter().map(|m| Some((*m).to_owned())).collect(),
        shape_keys: Vec::new(),
        uv_layers: Vec::new(),
        vertices: 0,
        triangles,
    }
}

fn bone(name: &str, parent: Option<&str>) -> Bone {
    Bone {
        name: name.to_owned(),
        parent: parent.map(str::to_owned),
        head: [0.0; 3],
        axes: None,
    }
}

/// Hips with a tail of four bones and a hair bone with two children.
fn derived(meshes: Vec<Mesh>) -> DerivedData {
    let bones = vec![
        bone("Hips", None),
        bone("Tail", Some("Hips")),
        bone("Tail.001", Some("Tail")),
        bone("Tail.002", Some("Tail.001")),
        bone("Tail.003", Some("Tail.002")),
        bone("Hair", Some("Hips")),
        bone("Hair.L", Some("Hair")),
        bone("Hair.R", Some("Hair")),
    ];
    DerivedData {
        model: Some(ModelData {
            glb: None,
            kind: ModelKind::Blend,
            armature: Some(Armature {
                added_bones: Default::default(),
                name: "Armature".to_owned(),
                bones,
            }),
            meshes,
            materials: Vec::new(),
            skipped_objects: Vec::new(),
            collections: Vec::new(),
        }),
        ..Default::default()
    }
}

fn config() -> AvatarConfig {
    AvatarConfig {
        targets: Targets::only(Platform::Unity),
        ..Default::default()
    }
}

fn est(d: &DerivedData, c: &AvatarConfig, v: Option<&Variant>) -> Estimate {
    estimate(d, c, &Plan::default(), v)
}

#[test]
fn ranks_follow_the_pc_limits() {
    assert_eq!(Stat::Triangles.rank(0), Rank::Excellent);
    assert_eq!(Stat::Triangles.rank(32_000), Rank::Excellent);
    assert_eq!(Stat::Triangles.rank(32_001), Rank::Good);
    assert_eq!(Stat::Triangles.rank(70_000), Rank::Good);
    assert_eq!(Stat::Triangles.rank(70_001), Rank::VeryPoor);
    assert_eq!(Stat::SkinnedMeshes.rank(2), Rank::Good);
    assert_eq!(Stat::SkinnedMeshes.rank(3), Rank::Medium);
    assert_eq!(Stat::SkinnedMeshes.rank(16), Rank::Poor);
    assert_eq!(Stat::SkinnedMeshes.rank(17), Rank::VeryPoor);
    assert_eq!(Stat::TextureMemory.rank(40 * MIB), Rank::Excellent);
    assert_eq!(Stat::TextureMemory.rank(40 * MIB + 1), Rank::Good);
    assert_eq!(Stat::Bones.rank(400), Rank::Poor);
    for s in Stat::ALL {
        let l = s.limits();
        assert!(l.windows(2).all(|w| w[0] <= w[1]), "{s:?}");
    }
}

#[test]
fn the_worst_stat_sets_the_rank() {
    let d = derived(vec![
        mesh("Body", 20_000, &["Body"]),
        mesh("Hat", 100, &["Hat"]),
    ]);
    let e = est(&d, &config(), None);
    assert_eq!(e.get(Stat::Triangles).value, 20_100);
    assert_eq!(e.get(Stat::Triangles).rank, Rank::Excellent);
    assert_eq!(e.get(Stat::SkinnedMeshes).value, 2);
    assert_eq!(e.rank, Rank::Good);
    let limiting: Vec<Stat> = e.limiting().map(|s| s.stat).collect();
    assert_eq!(limiting, vec![Stat::SkinnedMeshes]);
    assert_eq!(e.get(Stat::Bones).value, 8);
    assert_eq!(e.get(Stat::Animators).value, 1);
    assert_eq!(e.get(Stat::MaterialSlots).value, 2);
}

#[test]
fn excellent_has_no_limiting_stat() {
    let mut d = derived(vec![mesh("Body", 1_000, &["Body"])]);
    d.model.as_mut().unwrap().armature = None;
    let e = est(&d, &config(), None);
    assert_eq!(e.rank, Rank::Excellent);
    assert_eq!(e.limiting().count(), 0);
    // no armature, no shape keys: a MeshRenderer, and no bones
    assert_eq!(e.get(Stat::BasicMeshes).value, 1);
    assert_eq!(e.get(Stat::SkinnedMeshes).value, 0);
    assert_eq!(e.get(Stat::Bones).value, 0);
    assert_eq!(
        e.get(Stat::TextureMemory).value,
        POIYOMI_DEFAULT_TEXTURE_BYTES
    );
}

#[test]
fn a_mesh_with_shape_keys_is_skinned_without_an_armature() {
    let mut d = derived(vec![mesh("Face", 1_000, &["Face"])]);
    let m = d.model.as_mut().unwrap();
    m.armature = None;
    m.meshes[0].shape_keys.push(ShapeKey {
        name: "Smile".to_owned(),
        separator: false,
        section: None,
        moves_vertices: true,
    });
    let e = est(&d, &config(), None);
    assert_eq!(e.get(Stat::SkinnedMeshes).value, 1);
    assert_eq!(e.get(Stat::BasicMeshes).value, 0);
}

#[test]
fn copies_count_in_the_base_and_removals_in_variants() {
    let d = derived(vec![mesh("Body", 60_000, &["Body", "Skin"])]);
    let mut c = config();
    c.clones.push(MeshClone {
        name: "Body_Light".to_owned(),
        source: "Body".to_owned(),
        decimation: Some(Decimation { ratio: 0.25 }),
        enabled: false,
    });
    let light = Variant {
        name: "Light".to_owned(),
        removed: ["Body".to_owned()].into(),
        toggle_defaults: Default::default(),
        unity: true,
        resonite: true,
        quest: false,
    };
    c.variants.push(light.clone());
    // the base holds the disabled copy too: the SDK counts disabled objects
    let base = est(&d, &c, None);
    assert_eq!(base.get(Stat::Triangles).value, 75_000);
    assert_eq!(base.get(Stat::Triangles).rank, Rank::VeryPoor);
    assert!(base.get(Stat::Triangles).estimate);
    assert_eq!(base.get(Stat::MaterialSlots).value, 4);
    let v = est(&d, &c, Some(&light));
    assert_eq!(v.get(Stat::Triangles).value, 15_000);
    assert_eq!(v.get(Stat::SkinnedMeshes).value, 1);
    assert_eq!(v.rank, Rank::Excellent);

    // the export's own count wins once there is one for this ratio
    let mut d = d;
    d.decimation.push(MeshDecimation {
        mesh: "Body_Light".to_owned(),
        source: Some("Body".to_owned()),
        ratio: 0.25,
        triangles_before: 60_000,
        triangles_after: 14_990,
    });
    let v = est(&d, &c, Some(&light));
    assert_eq!(v.get(Stat::Triangles).value, 14_990);
    assert!(!v.get(Stat::Triangles).estimate);
}

#[test]
fn excluded_meshes_and_their_copies_are_left_out() {
    let d = derived(vec![
        mesh("Body", 1_000, &["Body"]),
        mesh("Old", 500, &["Old"]),
    ]);
    let mut c = config();
    c.excluded_meshes.push("Old".to_owned());
    c.clones.push(MeshClone {
        name: "Old_Copy".to_owned(),
        source: "Old".to_owned(),
        decimation: None,
        enabled: false,
    });
    c.decimation
        .insert("Body".to_owned(), Decimation { ratio: 0.5 });
    let meshes = unity_meshes(&d, &c, None);
    assert_eq!(meshes.len(), 1);
    assert_eq!(meshes[0].triangles, 500);
    assert!(!meshes[0].triangles_exported);
}

#[test]
fn physbone_transforms_colliders_and_checks() {
    let d = derived(vec![mesh("Body", 1_000, &["Body"])]);
    let mut c = config();
    let collider = |name: &str, bone: &str| -> PhysBoneCollider {
        serde_json::from_value(serde_json::json!({
            "name": name, "bone": bone, "shape": {"type": "sphere", "radius": 0.1}
        }))
        .unwrap()
    };
    let chain = |root: &str, ignored: &[&str], colliders: &[&str]| -> PhysBoneChain {
        serde_json::from_value(serde_json::json!({
            "rootBone": root, "ignoredBones": ignored, "colliders": colliders
        }))
        .unwrap()
    };
    c.physbones.colliders = vec![
        collider("Hips", "Hips"),
        collider("Leg", "Leg"),
        collider("Head", "Hips"),
    ];
    c.physbones.chains = vec![
        chain("Tail", &["Tail.002"], &["Hips", "Head"]),
        chain("Hair", &[], &["Hips", "Missing"]),
        // a bone the model doesn't have: no component
        chain("Ear", &[], &[]),
    ];
    let e = est(&d, &c, None);
    assert_eq!(e.get(Stat::PhysBoneComponents).value, 2);
    // Tail, Tail.001 (Tail.002 and below ignored) + Hair, Hair.L, Hair.R
    assert_eq!(e.get(Stat::PhysBoneTransforms).value, 5);
    // the collider on a bone the model doesn't have is not written
    assert_eq!(e.get(Stat::PhysBoneColliders).value, 2);
    // (2 - 1) x 2 + (3 - 1) x 1
    assert_eq!(e.get(Stat::PhysBoneCollisionChecks).value, 4);
}

#[test]
fn compressed_sizes_follow_unity() {
    // 64 x 64 DXT5 / DXT1 with 7 mips: what Unity 2022.3 imported (performance.json), without its small overhead
    assert_eq!(compressed_bytes(64, 64, 2048, 16), 5_488);
    assert_eq!(compressed_bytes(64, 64, 2048, 8), 2_744);
    assert_eq!(compressed_bytes(256, 256, 2048, 8), 43_704);
    // to the nearest power of two, then down to the max size
    assert_eq!(nearest_power_of_two(1000), 1024);
    assert_eq!(nearest_power_of_two(700), 512);
    assert_eq!(nearest_power_of_two(1), 1);
    assert_eq!(
        compressed_bytes(4096, 4096, 2048, 8),
        compressed_bytes(2048, 2048, 4096, 8)
    );
    assert_eq!(
        compressed_bytes(4096, 1024, 2048, 8),
        compressed_bytes(2048, 512, 2048, 8)
    );
    // a full 2048 DXT5 chain is about 5.3 MiB
    let b = compressed_bytes(2048, 2048, 2048, 16);
    assert_eq!(b, 5_592_432);
}

#[test]
fn texture_memory_counts_each_file_of_the_kept_materials_once() {
    use crate::derived::{ColorSpace, ImageFormat, TextureFile};
    use crate::textures::repack::{FileJob, MaterialTextures, Slot};
    let image = |path: &str, size: u32, alpha: bool| TextureImage {
        path: path.to_owned(),
        format: ImageFormat::Png,
        width: size,
        height: size,
        bit_depth: 8,
        color_space: ColorSpace::Srgb,
        has_content: true,
        flat_color: None,
        alpha_used: alpha,
        values_above_one: false,
    };
    let mut d = derived(vec![
        mesh("Body", 100, &["Body"]),
        mesh("Hat", 10, &["Hat"]),
    ]);
    d.texture_files = vec![
        TextureFile {
            role: Some(TextureRole::BaseColor),
            image: image("a.png", 1024, true),
        },
        TextureFile {
            role: Some(TextureRole::Emission),
            image: image("e.png", 1024, false),
        },
        TextureFile {
            role: Some(TextureRole::BaseColor),
            image: image("h.png", 512, false),
        },
    ];
    let job = |name: &str, layout: Layout, role: TextureRole, path: &str| FileJob {
        file_name: name.to_owned(),
        layout,
        sources: [(role, path.to_owned())].into(),
        material: "Body".to_owned(),
        max_size: 2048,
    };
    let plan = Plan {
        files: vec![
            job(
                "Body_BaseColor.png",
                Layout::BaseColor,
                TextureRole::BaseColor,
                "a.png",
            ),
            job(
                "Body_Emission.png",
                Layout::Emission,
                TextureRole::Emission,
                "e.png",
            ),
            job(
                "Hat_BaseColor.png",
                Layout::BaseColor,
                TextureRole::BaseColor,
                "h.png",
            ),
        ],
        materials: vec![
            MaterialTextures {
                material: "Body".to_owned(),
                shader: Shader::Poiyomi,
                slots: [
                    (Slot::BaseColor, "Body_BaseColor.png".to_owned()),
                    (Slot::Emission, "Body_Emission.png".to_owned()),
                ]
                .into(),
            },
            // shares the emission file
            MaterialTextures {
                material: "Hat".to_owned(),
                shader: Shader::Poiyomi,
                slots: [
                    (Slot::BaseColor, "Hat_BaseColor.png".to_owned()),
                    (Slot::Emission, "Body_Emission.png".to_owned()),
                ]
                .into(),
            },
        ],
        warnings: vec![],
    };
    let mut c = config();
    let base = estimate(&d, &c, &plan, None).get(Stat::TextureMemory).value;
    assert_eq!(
        base,
        POIYOMI_DEFAULT_TEXTURE_BYTES
            + compressed_bytes(1024, 1024, 2048, 16)
            + compressed_bytes(1024, 1024, 2048, 8)
            + compressed_bytes(512, 512, 2048, 8)
    );
    let no_hat = Variant {
        name: "NoHat".to_owned(),
        removed: ["Hat".to_owned()].into(),
        toggle_defaults: Default::default(),
        unity: true,
        resonite: true,
        quest: false,
    };
    let v = estimate(&d, &c, &plan, Some(&no_hat))
        .get(Stat::TextureMemory)
        .value;
    assert_eq!(v, base - compressed_bytes(512, 512, 2048, 8));
    // the max size per file
    c.textures
        .output
        .max_size_per_texture
        .insert("Body_BaseColor.png".to_owned(), 512);
    let small = estimate(&d, &c, &plan, Some(&no_hat))
        .get(Stat::TextureMemory)
        .value;
    assert_eq!(
        small,
        v - compressed_bytes(1024, 1024, 2048, 16) + compressed_bytes(512, 512, 2048, 16)
    );
    // crunched (Small, or the crunch option) counts as its uncrunched format: the same memory (task 129)
    c.textures.output.compression = crate::config::TextureQuality::Small;
    let crunched = estimate(&d, &c, &plan, Some(&no_hat))
        .get(Stat::TextureMemory)
        .value;
    assert_eq!(crunched, small);
    // the compression per file and for all (tasks 080, 129): uncompressed is 4 bytes a pixel, high quality BC7
    c.textures.output.compression_per_texture.insert(
        "Body_BaseColor.png".to_owned(),
        crate::config::TextureQuality::Uncompressed,
    );
    c.textures.output.compression = crate::config::TextureQuality::HighQuality;
    let formats = estimate(&d, &c, &plan, Some(&no_hat))
        .get(Stat::TextureMemory)
        .value;
    assert_eq!(
        formats,
        POIYOMI_DEFAULT_TEXTURE_BYTES
            + uncompressed_bytes(512, 512, 2048, 4)
            + compressed_bytes(1024, 1024, 2048, 16)
    );
    // the UI's list: the same numbers per file, the size it is written at
    let used = crate::textures::size::used(&d, &c, &plan);
    let body = used
        .iter()
        .find(|u| u.file_name == "Body_BaseColor.png")
        .unwrap();
    assert_eq!(body.output_size, (512, 512));
    assert!(body.own_size && body.own_quality);
    assert_eq!(body.vram, Some(uncompressed_bytes(512, 512, 2048, 4)));
    let emission = used
        .iter()
        .find(|u| u.file_name == "Body_Emission.png")
        .unwrap();
    assert_eq!(emission.materials, ["Body", "Hat"]);
    assert!(!emission.own_size && !emission.own_quality);
    c.textures.output.compression_per_texture.clear();
    c.textures.output.compression = crate::config::TextureQuality::Auto;

    // a left-out toggle that swaps Body's slot to Hat at start keeps Hat's textures in the variant
    c.own_toggles.unity = true;
    let swap: Toggle = serde_json::from_value(serde_json::json!({
        "label": "Swap", "defaultOn": true,
        "actions": [{"type": "material", "mesh": "Body", "slot": 0, "material": "Hat"}]
    }))
    .unwrap();
    c.toggles.push(swap);
    let swapped = estimate(&d, &c, &plan, Some(&no_hat))
        .get(Stat::TextureMemory)
        .value;
    assert_eq!(
        swapped,
        POIYOMI_DEFAULT_TEXTURE_BYTES
            + compressed_bytes(512, 512, 2048, 8)
            + compressed_bytes(1024, 1024, 2048, 8)
    );
}

#[test]
fn ranks_follow_the_mobile_limits() {
    assert_eq!(Stat::Triangles.mobile_rank(7_500), Rank::Excellent);
    assert_eq!(Stat::Triangles.mobile_rank(7_501), Rank::Good);
    assert_eq!(Stat::Triangles.mobile_rank(15_001), Rank::Poor);
    assert_eq!(Stat::Triangles.mobile_rank(20_001), Rank::VeryPoor);
    assert_eq!(Stat::SkinnedMeshes.mobile_rank(1), Rank::Excellent);
    assert_eq!(Stat::SkinnedMeshes.mobile_rank(2), Rank::Medium);
    assert_eq!(Stat::SkinnedMeshes.mobile_rank(3), Rank::VeryPoor);
    assert_eq!(Stat::MaterialSlots.mobile_rank(4), Rank::Poor);
    // any PhysBone is Good at best on mobile
    assert_eq!(Stat::PhysBoneComponents.mobile_rank(0), Rank::Excellent);
    assert_eq!(Stat::PhysBoneComponents.mobile_rank(1), Rank::Good);
    assert_eq!(Stat::PhysBoneComponents.mobile_rank(9), Rank::VeryPoor);
    assert_eq!(Stat::TextureMemory.mobile_rank(10 * MIB + 1), Rank::Good);
    assert_eq!(Stat::Bones.mobile_rank(150), Rank::Medium);
    for s in Stat::ALL {
        let l = s.mobile_limits();
        assert!(l.windows(2).all(|w| w[0] <= w[1]), "{s:?}");
        // never above the PC limits
        assert!(l.iter().zip(s.limits()).all(|(m, p)| *m <= p), "{s:?}");
    }
    assert!(Stat::PhysBoneCollisionChecks.mobile_hard_limit());
    assert!(!Stat::Triangles.mobile_hard_limit());
}

#[test]
fn a_quest_variant_is_ranked_for_mobile() {
    let d = derived(vec![
        mesh("Body", 9_000, &["Body"]),
        mesh("Hat", 100, &["Hat"]),
    ]);
    let mut c = config();
    c.physbones.chains.push(PhysBoneChain {
        root_bone: "Tail".to_owned(),
        ignored_bones: vec![],
        kind: Default::default(),
        origin: Default::default(),
        settings: Default::default(),
        colliders: vec![],
        resonite_per_child: false,
        dynamic_bone: None,
        dynamic_bone_off: false,
    });
    let quest = Variant {
        name: "Quest".to_owned(),
        removed: Default::default(),
        toggle_defaults: Default::default(),
        unity: true,
        resonite: true,
        quest: true,
    };
    let pc = Variant {
        quest: false,
        ..quest.clone()
    };
    let e = est(&d, &c, Some(&quest));
    assert!(e.mobile);
    // 9 100 triangles: Good on mobile; 2 skinned meshes and 2 material slots: Medium; one PhysBone chain: Good
    assert_eq!(e.get(Stat::Triangles).rank, Rank::Good);
    assert_eq!(e.get(Stat::SkinnedMeshes).rank, Rank::Medium);
    assert_eq!(e.get(Stat::PhysBoneComponents).rank, Rank::Good);
    assert_eq!(e.get(Stat::MaterialSlots).rank, Rank::Medium);
    assert_eq!(e.rank, Rank::Medium);
    // no Poiyomi default textures on Toon Standard
    assert_eq!(e.get(Stat::TextureMemory).value, 0);
    let p = est(&d, &c, Some(&pc));
    assert!(!p.mobile);
    assert_eq!(p.rank, Rank::Good);
    assert!(!est(&d, &c, None).mobile);
}

#[test]
fn quest_texture_memory_is_the_android_import() {
    use crate::derived::{ColorSpace, ImageFormat, TextureFile};
    use crate::textures::repack::{FileJob, MaterialTextures, Slot};
    // ASTC 6x6: 16 bytes per 6 x 6 block, every mip level
    assert_eq!(astc_bytes(4, 4, 2048, 6), 16 * 3);
    assert_eq!(
        astc_bytes(1024, 1024, 2048, 6),
        (0..=10u32)
            .map(|i| u64::from((1024u32 >> i).div_ceil(6)).pow(2) * 16)
            .sum::<u64>()
    );
    assert_eq!(
        astc_bytes(2048, 2048, 1024, 6),
        astc_bytes(1024, 1024, 2048, 6)
    );
    assert_eq!(astc_bytes(0, 0, 1024, 6), 0);

    let image = |path: &str, size: u32| TextureImage {
        path: path.to_owned(),
        format: ImageFormat::Png,
        width: size,
        height: size,
        bit_depth: 8,
        color_space: ColorSpace::Srgb,
        has_content: true,
        flat_color: None,
        alpha_used: false,
        values_above_one: false,
    };
    let mut d = derived(vec![mesh("Body", 100, &["Body"])]);
    d.texture_files = vec![
        TextureFile {
            role: Some(TextureRole::BaseColor),
            image: image("a.png", 2048),
        },
        TextureFile {
            role: Some(TextureRole::OutlineMask),
            image: image("h.png", 2048),
        },
    ];
    let job = |name: &str, layout: Layout, role: TextureRole, path: &str| FileJob {
        file_name: name.to_owned(),
        layout,
        sources: [(role, path.to_owned())].into(),
        material: "Body".to_owned(),
        max_size: 2048,
    };
    let plan = Plan {
        files: vec![
            job(
                "Body_BaseColor.png",
                Layout::BaseColor,
                TextureRole::BaseColor,
                "a.png",
            ),
            job(
                "Body_OutlineMask.png",
                Layout::OutlineMask,
                TextureRole::OutlineMask,
                "h.png",
            ),
        ],
        materials: vec![MaterialTextures {
            material: "Body".to_owned(),
            shader: Shader::Poiyomi,
            slots: [
                (Slot::BaseColor, "Body_BaseColor.png".to_owned()),
                (Slot::OutlineMask, "Body_OutlineMask.png".to_owned()),
            ]
            .into(),
        }],
        warnings: vec![],
    };
    let mut c = config();
    let quest = Variant {
        name: "Quest".to_owned(),
        removed: Default::default(),
        toggle_defaults: Default::default(),
        unity: true,
        resonite: false,
        quest: true,
    };
    // the outline mask has no slot on Toon Standard; the base colour at Android's 1024
    let mem = |c: &AvatarConfig| {
        estimate(&d, c, &plan, Some(&quest))
            .get(Stat::TextureMemory)
            .value
    };
    assert_eq!(mem(&c), astc_bytes(1024, 1024, 1024, 6));
    c.textures.output.quest_max_size = 512;
    assert_eq!(mem(&c), astc_bytes(512, 512, 512, 6));
    // the PC max size caps it too
    c.textures.output.quest_max_size = 1024;
    c.textures
        .output
        .max_size_per_texture
        .insert("Body_BaseColor.png".to_owned(), 256);
    assert_eq!(mem(&c), astc_bytes(256, 256, 256, 6));
}
