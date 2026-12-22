//! Known input pixels -> expected output pixels, per target layout.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use image::{DynamicImage, ImageBuffer, Luma, Rgb, Rgb32FImage, Rgba};

use super::pixels::{to_linear, to_srgb};
use super::*;
use crate::config::{AvatarConfig, ResoniteShader, Targets};
use crate::derived::{Material, Mesh, ModelData, ModelKind, RenderMethod};

fn rgb8(px: &[[u8; 3]]) -> DynamicImage {
    let raw = px.iter().flatten().copied().collect();
    DynamicImage::ImageRgb8(ImageBuffer::<Rgb<u8>, _>::from_raw(px.len() as u32, 1, raw).unwrap())
}

fn rgba8(px: &[[u8; 4]]) -> DynamicImage {
    let raw = px.iter().flatten().copied().collect();
    DynamicImage::ImageRgba8(ImageBuffer::<Rgba<u8>, _>::from_raw(px.len() as u32, 1, raw).unwrap())
}

fn l8(px: &[u8]) -> DynamicImage {
    DynamicImage::ImageLuma8(
        ImageBuffer::<Luma<u8>, _>::from_raw(px.len() as u32, 1, px.to_vec()).unwrap(),
    )
}

fn l16(px: &[u16]) -> DynamicImage {
    DynamicImage::ImageLuma16(
        ImageBuffer::<Luma<u16>, _>::from_raw(px.len() as u32, 1, px.to_vec()).unwrap(),
    )
}

/// Writes the images into `<dir>/in`, ingests the folder and makes a model with the given materials
/// (name, double-sided), one mesh each.
fn setup(dir: &Path, files: &[(&str, DynamicImage)], materials: &[(&str, bool)]) -> DerivedData {
    let input = dir.join("in");
    std::fs::create_dir_all(&input).unwrap();
    for (name, img) in files {
        img.save(input.join(name)).unwrap();
    }
    let ing = crate::textures::ingest(&[&input]);
    DerivedData {
        model: Some(ModelData {
            glb: None,
            kind: ModelKind::Blend,
            armature: None,
            meshes: materials
                .iter()
                .map(|(m, _)| Mesh {
                    name: format!("{m}Mesh"),
                    parent: None,
                    hidden: false,
                    material_slots: vec![Some((*m).to_owned())],
                    shape_keys: Vec::new(),
                    uv_layers: Vec::new(),
                    vertices: 0,
                    triangles: 0,
                })
                .collect(),
            materials: materials
                .iter()
                .map(|(m, ds)| Material {
                    name: (*m).to_owned(),
                    double_sided: *ds,
                    render_method: RenderMethod::Unknown,
                })
                .collect(),
            skipped_objects: Vec::new(),
            collections: Vec::new(),
        }),
        texture_sets: ing.texture_sets,
        texture_files: ing.texture_files,
        warnings: ing.warnings,
        ..Default::default()
    }
}

fn config(unity: bool, resonite: bool, shader: ResoniteShader) -> AvatarConfig {
    let mut c = AvatarConfig {
        targets: Targets::new(unity, resonite).unwrap(),
        ..Default::default()
    };
    c.resonite.shader = shader;
    c
}

fn repack(dir: &Path, derived: &DerivedData, config: &AvatarConfig) -> Repack {
    let plan = plan(derived, config);
    run(&plan, &cache_dir(dir), None, &mut |_| {}).unwrap()
}

/// The file in a material's slot, decoded.
fn slot(r: &Repack, material: &str, platform: Platform, slot: Slot) -> (OutputFile, DynamicImage) {
    let m = r
        .material(material, platform)
        .unwrap_or_else(|| panic!("no {material} for {platform:?}"));
    let name = m
        .slots
        .get(&slot)
        .unwrap_or_else(|| panic!("{material} has no {slot:?}: {:?}", m.slots));
    let f = r.file(name).unwrap().clone();
    let img = image::open(&f.path).unwrap();
    (f, img)
}

fn codes(r: &Repack) -> Vec<&str> {
    r.warnings.iter().map(|w| w.code.as_str()).collect()
}

/// Every map role, two pixels each (single-colour maps are not assigned).
fn full_set() -> Vec<(&'static str, DynamicImage)> {
    vec![
        ("Body_BaseColor.png", rgb8(&[[200, 100, 50], [10, 20, 30]])),
        ("Body_Opacity.png", l8(&[255, 64])),
        ("Body_Normal_DX.png", rgb8(&[[128, 200, 255], [0, 10, 20]])),
        ("Body_Metallic.png", l8(&[0, 255])),
        ("Body_Roughness.png", l8(&[51, 204])),
        ("Body_Emission.png", rgb8(&[[255, 0, 0], [0, 0, 0]])),
        ("Body_AO.png", l8(&[255, 128])),
        // not used anywhere
        ("Body_Height.png", l8(&[10, 20])),
        ("Body_OutlineMask.png", l8(&[255, 0])),
        ("Body_ShadowRampMask.png", l8(&[1, 2])),
    ]
}

#[test]
fn poiyomi_layouts() {
    let dir = tempfile::tempdir().unwrap();
    let d = setup(dir.path(), &full_set(), &[("Body", false)]);
    let r = repack(
        dir.path(),
        &d,
        &config(true, false, ResoniteShader::XiexeToon),
    );
    assert!(
        r.material("Body", Platform::Resonite).is_none(),
        "Resonite is off"
    );

    let (f, img) = slot(&r, "Body", Platform::Unity, Slot::BaseColor);
    assert_eq!(f.file_name, "Body_BaseColor.png");
    assert_eq!((f.channels, f.bit_depth, f.alpha_used), (4, 8, true));
    assert_eq!(img, rgba8(&[[200, 100, 50, 255], [10, 20, 30, 64]]));

    // DirectX normal: green flipped
    let (_, img) = slot(&r, "Body", Platform::Unity, Slot::Normal);
    assert_eq!(img, rgb8(&[[128, 55, 255], [0, 245, 20]]));

    // _MochieMetallicMaps: R metallic, G smoothness (1 - roughness), B reflection mask, A specular mask
    let (f, img) = slot(&r, "Body", Platform::Unity, Slot::Metallic);
    assert_eq!(f.layout, Layout::PoiyomiPacked);
    assert_eq!(img, rgba8(&[[0, 204, 255, 255], [255, 51, 255, 255]]));

    assert_eq!(
        slot(&r, "Body", Platform::Unity, Slot::Emission).1,
        rgb8(&[[255, 0, 0], [0, 0, 0]])
    );
    assert_eq!(
        slot(&r, "Body", Platform::Unity, Slot::Occlusion).1,
        l8(&[255, 128])
    );
    assert_eq!(
        slot(&r, "Body", Platform::Unity, Slot::OutlineMask).1,
        l8(&[255, 0])
    );

    // Poiyomi has no shadow ramp mask
    let m = r.material("Body", Platform::Unity).unwrap();
    assert!(!m.slots.contains_key(&Slot::ShadowRampMask));
    let w = r
        .warnings
        .iter()
        .find(|w| w.code == codes::NO_SLOT)
        .unwrap();
    assert_eq!(w.args["role"], "shadowRampMask");
    assert_eq!(w.args["shader"], "poiyomi");
    assert_eq!(
        Shader::Poiyomi.property(Slot::Metallic),
        Some("_MochieMetallicMaps")
    );

    // only the files Unity needs; inputs untouched
    let mut names: Vec<_> = r.files.iter().map(|f| f.file_name.as_str()).collect();
    names.sort();
    assert_eq!(
        names,
        [
            "Body_BaseColor.png",
            "Body_Emission.png",
            "Body_Normal.png",
            "Body_Occlusion.png",
            "Body_OutlineMask.png",
            "Body_PoiyomiPacked.png"
        ]
    );
    assert!(
        r.files
            .iter()
            .all(|f| f.path.starts_with(cache_dir(dir.path())))
    );
    assert_eq!(
        std::fs::read_dir(dir.path().join("in")).unwrap().count(),
        10
    );
}

#[test]
fn xiexe_layouts() {
    let dir = tempfile::tempdir().unwrap();
    let d = setup(dir.path(), &full_set(), &[("Body", false)]);
    let r = repack(
        dir.path(),
        &d,
        &config(false, true, ResoniteShader::XiexeToon),
    );
    assert!(
        r.material("Body", Platform::Unity).is_none(),
        "Unity is off"
    );
    let m = r.material("Body", Platform::Resonite).unwrap();
    assert_eq!(m.shader, Shader::XiexeToon);

    let (_, img) = slot(&r, "Body", Platform::Resonite, Slot::BaseColor);
    assert_eq!(img, rgba8(&[[200, 100, 50, 255], [10, 20, 30, 64]]));
    assert_eq!(
        slot(&r, "Body", Platform::Resonite, Slot::Normal).1,
        rgb8(&[[128, 55, 255], [0, 245, 20]])
    );
    // MetallicGlossMap: R metallic, A smoothness
    let (f, img) = slot(&r, "Body", Platform::Resonite, Slot::Metallic);
    assert_eq!(f.file_name, "Body_MetallicGloss.png");
    assert_eq!(img, rgba8(&[[0, 0, 0, 204], [255, 0, 0, 51]]));
    assert_eq!(
        slot(&r, "Body", Platform::Resonite, Slot::Occlusion).1,
        l8(&[255, 128])
    );
    assert_eq!(
        slot(&r, "Body", Platform::Resonite, Slot::OutlineMask).1,
        l8(&[255, 0])
    );
    assert_eq!(
        slot(&r, "Body", Platform::Resonite, Slot::ShadowRampMask).1,
        l8(&[1, 2])
    );
    assert_eq!(
        Shader::XiexeToon.property(Slot::Metallic),
        Some("MetallicGlossMap")
    );

    // nothing of Poiyomi is written, and nothing is said about the height map
    assert_eq!(m.slots.len(), 7);
    assert!(!codes(&r).contains(&codes::NO_SLOT));
    assert!(r.file("Body_PoiyomiPacked.png").is_none());
}

#[test]
fn pbs_metallic_layouts_and_shared_files() {
    let dir = tempfile::tempdir().unwrap();
    let mut files = full_set();
    files.push(("Hat_BaseColor.png", rgb8(&[[1, 2, 3], [4, 5, 6]])));
    // Hat and Hat.001 share the Hat set
    let d = setup(
        dir.path(),
        &files,
        &[("Body", true), ("Hat", false), ("Hat.001", false)],
    );
    let r = repack(
        dir.path(),
        &d,
        &config(true, true, ResoniteShader::PbsMetallic),
    );

    let unity = slot(&r, "Body", Platform::Unity, Slot::BaseColor).0;
    let reso = slot(&r, "Body", Platform::Resonite, Slot::BaseColor).0;
    assert_eq!(
        unity.file_name, reso.file_name,
        "the same layout is one file"
    );
    let (f, img) = slot(&r, "Body", Platform::Resonite, Slot::Metallic);
    assert_eq!(f.layout, Layout::MetallicGloss);
    assert_eq!(img, rgba8(&[[0, 0, 0, 204], [255, 0, 0, 51]]));
    assert_eq!(
        slot(&r, "Body", Platform::Resonite, Slot::Emission).1,
        rgb8(&[[255, 0, 0], [0, 0, 0]])
    );
    assert_eq!(
        Shader::PbsMetallic.property(Slot::Metallic),
        Some("MetallicMap")
    );

    let m = r.material("Body", Platform::Resonite).unwrap();
    assert!(!m.slots.contains_key(&Slot::OutlineMask));

    // opaque base colour: RGB, no alpha; one file for both Hat materials
    let (f, img) = slot(&r, "Hat", Platform::Resonite, Slot::BaseColor);
    assert_eq!((f.channels, f.alpha_used), (3, false));
    assert_eq!(img, rgb8(&[[1, 2, 3], [4, 5, 6]]));
    assert_eq!(
        slot(&r, "Hat.001", Platform::Unity, Slot::BaseColor)
            .0
            .file_name,
        f.file_name
    );
}

#[test]
fn pbs_specular_layouts() {
    let dir = tempfile::tempdir().unwrap();
    let d = setup(dir.path(), &full_set(), &[("Body", false)]);
    let mut c = config(false, true, ResoniteShader::XiexeToon);
    c.resonite
        .material_shaders
        .insert("Body".into(), ResoniteShader::PbsSpecular);
    let r = repack(dir.path(), &d, &c);
    assert_eq!(
        r.material("Body", Platform::Resonite).unwrap().shader,
        Shader::PbsSpecular
    );

    let near = |a: &DynamicImage, b: &[[u8; 4]]| {
        let a = a.to_rgba8();
        for (p, e) in a.pixels().zip(b) {
            for (x, y) in p.0.iter().zip(e) {
                assert!(x.abs_diff(*y) <= 1, "{:?} vs {e:?}", p.0);
            }
        }
    };
    // albedo x (1 - metallic): pixel 0 non-metal unchanged, pixel 1 full metal black
    let (f, img) = slot(&r, "Body", Platform::Resonite, Slot::BaseColor);
    assert_eq!(f.layout, Layout::BaseColorSpecular);
    near(&img, &[[200, 100, 50, 255], [0, 0, 0, 64]]);
    // specular: dielectric 0.04 (linear) for the non-metal, the albedo for the metal; A smoothness
    let d04 = (to_srgb(0.04) * 255.0).round() as u8;
    assert_eq!(d04, 56);
    let (f, img) = slot(&r, "Body", Platform::Resonite, Slot::Metallic);
    assert_eq!(f.layout, Layout::SpecularGloss);
    assert_eq!(f.channels, 4);
    near(&img, &[[d04, d04, d04, 204], [10, 20, 30, 51]]);
    assert_eq!(
        Shader::PbsSpecular.property(Slot::Metallic),
        Some("SpecularMap")
    );
    assert!(to_linear(to_srgb(0.3)) - 0.3 < 1e-5);
}

#[test]
fn bit_depth_exr_and_sizes() {
    let dir = tempfile::tempdir().unwrap();
    let exr = |px: &[[f32; 3]]| {
        let raw = px.iter().flatten().copied().collect();
        DynamicImage::ImageRgb32F(Rgb32FImage::from_raw(px.len() as u32, 1, raw).unwrap())
    };
    let files = vec![
        // 16-bit roughness + 8-bit metallic -> 16-bit packed map
        ("Body_Roughness.png", l16(&[1000, 60000])),
        ("Body_Metallic.png", l8(&[0, 255])),
        // EXR colour map: clamped, encoded to sRGB, 16-bit
        (
            "Body_BaseColor.exr",
            exr(&[[2.0, 0.5, 0.0], [0.0, 1.0, 0.25]]),
        ),
        // EXR data map: clamped, not encoded
        ("Body_AO.exr", exr(&[[0.5, 0.5, 0.5], [1.5, 1.5, 1.5]])),
        // the same size as the base colour: nothing is scaled
        ("Body_Opacity.png", l8(&[255, 0])),
        (
            "Body_Emission.png",
            rgb8(&[[255, 0, 0], [0, 255, 0], [0, 0, 255], [9, 9, 9]]),
        ),
        ("Body_OutlineMask.png", l8(&[0, 255])),
    ];
    let d = setup(dir.path(), &files, &[("Body", false)]);
    assert!(
        d.warnings
            .iter()
            .any(|w| w.code == crate::textures::ingest::codes::VALUES_CLIPPED),
        "ingest warns about the clipped EXR values"
    );
    let r = repack(
        dir.path(),
        &d,
        &config(true, false, ResoniteShader::XiexeToon),
    );

    let (f, img) = slot(&r, "Body", Platform::Unity, Slot::Metallic);
    assert_eq!(f.bit_depth, 16);
    let DynamicImage::ImageRgba16(b) = img else {
        panic!("{:?}", img.color())
    };
    assert_eq!(
        b.as_raw(),
        &[0, 64535, 65535, 65535, 65535, 5535, 65535, 65535]
    );

    let (f, img) = slot(&r, "Body", Platform::Unity, Slot::BaseColor);
    assert_eq!((f.bit_depth, f.channels), (16, 4));
    let q = |v: f32| (to_srgb(v) * 65535.0).round() as u16;
    let DynamicImage::ImageRgba16(b) = img else {
        panic!()
    };
    assert_eq!(b.as_raw(), &[65535, q(0.5), 0, 65535, 0, 65535, q(0.25), 0]);

    let (f, img) = slot(&r, "Body", Platform::Unity, Slot::Occlusion);
    assert_eq!((f.bit_depth, f.channels), (16, 1));
    let DynamicImage::ImageLuma16(b) = img else {
        panic!()
    };
    assert_eq!(b.as_raw(), &[32768, 65535]);

    // 8-bit stays 8-bit
    let (f, _) = slot(&r, "Body", Platform::Unity, Slot::OutlineMask);
    assert_eq!(f.bit_depth, 8);
    assert!(!codes(&r).contains(&codes::RESIZED));
}

/// Task 080: a file larger than its max size is written at that size (every target), its own size before the size
/// for all; scaling down is not a "scaled up" warning.
#[test]
fn files_are_scaled_down_to_their_max_size() {
    let dir = tempfile::tempdir().unwrap();
    let big = |w: u32, h: u32| {
        DynamicImage::ImageRgb8(ImageBuffer::from_fn(w, h, |x, y| {
            Rgb([(x % 256) as u8, (y % 256) as u8, 7])
        }))
    };
    let files = vec![
        ("Body_BaseColor.png", big(256, 128)),
        ("Body_Normal.png", big(128, 128)),
        ("Body_Emission.png", big(64, 64)),
    ];
    let d = setup(dir.path(), &files, &[("Body", false)]);
    let mut c = config(true, true, ResoniteShader::PbsMetallic);
    c.textures.output.max_size = 64;
    c.textures
        .output
        .max_size_per_texture
        .insert("Body_BaseColor.png".into(), 32);
    let p = plan(&d, &c);
    let job = p
        .files
        .iter()
        .find(|f| f.file_name == "Body_BaseColor.png")
        .unwrap();
    assert_eq!(job.max_size, 32);
    let r = repack(dir.path(), &d, &c);
    for platform in [Platform::Unity, Platform::Resonite] {
        let (f, img) = slot(&r, "Body", platform, Slot::BaseColor);
        assert_eq!((f.width, f.height), (32, 16));
        assert_eq!((img.width(), img.height()), (32, 16));
        let (f, _) = slot(&r, "Body", platform, Slot::Normal);
        assert_eq!((f.width, f.height), (64, 64));
        let (f, _) = slot(&r, "Body", platform, Slot::Emission);
        assert_eq!((f.width, f.height), (64, 64));
    }
    assert!(!codes(&r).contains(&codes::RESIZED), "{:?}", codes(&r));
}

#[test]
fn smaller_maps_are_scaled_up() {
    let dir = tempfile::tempdir().unwrap();
    let base =
        DynamicImage::ImageRgb8(ImageBuffer::from_fn(4, 2, |x, _| Rgb([x as u8 * 50, 0, 0])));
    let files = vec![
        ("Body_BaseColor.png", base),
        ("Body_Opacity.png", l8(&[255, 0])),
    ];
    let d = setup(dir.path(), &files, &[("Body", false)]);
    let r = repack(
        dir.path(),
        &d,
        &config(true, false, ResoniteShader::XiexeToon),
    );
    let (f, img) = slot(&r, "Body", Platform::Unity, Slot::BaseColor);
    assert_eq!((f.width, f.height), (4, 2));
    let a: Vec<u8> = img.to_rgba8().pixels().map(|p| p.0[3]).collect();
    assert_eq!((a[0], a[3]), (255, 0), "{a:?}");
    let w = r
        .warnings
        .iter()
        .find(|w| w.code == codes::RESIZED)
        .unwrap();
    assert_eq!(
        (w.args["file"].as_str(), w.args["width"].as_str()),
        ("Body_Opacity.png", "4")
    );
}

#[test]
fn smoothness_defaults_and_packed_metallic_smoothness() {
    let dir = tempfile::tempdir().unwrap();
    let files = vec![
        ("Body_Metallic.png", l8(&[0, 255])),
        (
            "Hat_MetallicSmoothness.png",
            rgba8(&[[255, 0, 0, 10], [0, 0, 0, 200]]),
        ),
    ];
    let d = setup(dir.path(), &files, &[("Body", false), ("Hat", false)]);
    let r = repack(
        dir.path(),
        &d,
        &config(true, true, ResoniteShader::XiexeToon),
    );
    assert_eq!(
        slot(&r, "Body", Platform::Unity, Slot::Metallic).1,
        rgba8(&[[0, 128, 255, 255], [255, 128, 255, 255]])
    );
    assert_eq!(
        slot(&r, "Body", Platform::Resonite, Slot::Metallic).1,
        rgba8(&[[0, 0, 0, 128], [255, 0, 0, 128]])
    );
    assert_eq!(
        codes(&r)
            .iter()
            .filter(|c| **c == codes::SMOOTHNESS_DEFAULT)
            .count(),
        1
    );
    assert!(
        !r.material("Body", Platform::Unity)
            .unwrap()
            .slots
            .contains_key(&Slot::BaseColor)
    );

    assert_eq!(
        slot(&r, "Hat", Platform::Unity, Slot::Metallic).1,
        rgba8(&[[255, 10, 255, 255], [0, 200, 255, 255]])
    );
    assert_eq!(
        slot(&r, "Hat", Platform::Resonite, Slot::Metallic).1,
        rgba8(&[[255, 0, 0, 10], [0, 0, 0, 200]])
    );
}

#[test]
fn overrides_are_applied() {
    let dir = tempfile::tempdir().unwrap();
    let files = vec![
        ("Body_BaseColor.png", rgb8(&[[1, 1, 1], [2, 2, 2]])),
        ("Other_Normal.png", rgb8(&[[128, 128, 255], [0, 0, 255]])),
    ];
    let d = setup(dir.path(), &files, &[("Body", false), ("Hat", false)]);
    let mut c = config(true, false, ResoniteShader::XiexeToon);
    let normal = dir.path().join("in").join("Other_Normal.png");
    c.textures.assignments.insert(
        "Hat".into(),
        crate::config::TextureAssignment {
            maps: BTreeMap::from([(TextureRole::Normal, normal.to_string_lossy().into_owned())]),
            ..Default::default()
        },
    );
    let r = repack(dir.path(), &d, &c);
    assert_eq!(
        slot(&r, "Hat", Platform::Unity, Slot::Normal).1,
        rgb8(&[[128, 128, 255], [0, 0, 255]])
    );
}

#[test]
fn unreadable_sources_cancel_and_stale_files() {
    let dir = tempfile::tempdir().unwrap();
    let out = cache_dir(dir.path());
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("stale.png"), b"x").unwrap();
    let missing = dir
        .path()
        .join("gone_BaseColor.png")
        .to_string_lossy()
        .into_owned();
    let plan = Plan {
        files: vec![FileJob {
            file_name: "Body_BaseColor.png".into(),
            layout: Layout::BaseColor,
            sources: BTreeMap::from([(TextureRole::BaseColor, missing)]),
            material: "Body".into(),
            max_size: 2048,
        }],
        materials: vec![MaterialTextures {
            material: "Body".into(),
            shader: Shader::Poiyomi,
            slots: BTreeMap::from([(Slot::BaseColor, "Body_BaseColor.png".into())]),
        }],
        warnings: Vec::new(),
    };
    let mut steps = Vec::new();
    let r = run(&plan, &out, None, &mut |f| steps.push(f)).unwrap();
    assert_eq!(steps, [1.0]);
    assert!(r.files.is_empty());
    assert!(r.materials[0].slots.is_empty());
    assert_eq!(codes(&r), [codes::UNREADABLE]);
    assert!(
        !out.join("stale.png").exists(),
        "the folder is emptied first"
    );

    let cancel = Arc::new(AtomicBool::new(true));
    assert!(matches!(
        run(&plan, &out, Some(&cancel), &mut |_| {}),
        Err(RepackError::Cancelled)
    ));
}

#[test]
fn warning_keys_are_translated() {
    let ftl = include_str!("../../../../../locales/en/textures.ftl");
    for key in codes::ALL {
        assert!(key.starts_with(codes::PREFIX));
        assert!(
            ftl.lines().any(|l| l.starts_with(&format!("{key} ="))),
            "{key} missing from locales/en/textures.ftl"
        );
    }
}

/// A texture made only of single-colour maps is still assigned and written, as a 4 x 4 image of its colour; a map
/// with content next to it keeps its size.
#[test]
fn single_colour_maps_are_written_small() {
    let dir = tempfile::tempdir().unwrap();
    let flat = DynamicImage::ImageRgb8(ImageBuffer::from_pixel(256, 256, Rgb([5, 5, 5])));
    let detailed = DynamicImage::ImageRgb8(ImageBuffer::from_fn(128, 128, |x, y| {
        Rgb([(x % 256) as u8, (y % 256) as u8, 7])
    }));
    let files = vec![("Body_BaseColor.png", flat), ("Body_Normal.png", detailed)];
    let d = setup(dir.path(), &files, &[("Body", false)]);
    let c = config(true, true, ResoniteShader::PbsMetallic);
    let r = repack(dir.path(), &d, &c);
    for platform in [Platform::Unity, Platform::Resonite] {
        let (f, img) = slot(&r, "Body", platform, Slot::BaseColor);
        assert_eq!((f.width, f.height), (4, 4));
        assert_eq!(img.to_rgb8().get_pixel(1, 1).0, [5, 5, 5]);
        let (f, _) = slot(&r, "Body", platform, Slot::Normal);
        assert_eq!((f.width, f.height), (128, 128));
    }
    // the sizes table says so: read at 256, written at 4
    let used = crate::textures::size::used(&d, &c, &plan(&d, &c));
    let base = used
        .iter()
        .find(|u| u.file_name == "Body_BaseColor.png")
        .unwrap();
    assert_eq!(base.source_size, (256, 256));
    assert_eq!(base.output_size, (4, 4));
}

/// Task 156: the UI's preview of a planned file is the written file, pixel for pixel, and shrinks without losing the
/// channels; a source two files share is decoded once.
#[test]
fn previews_are_the_written_files() {
    let dir = tempfile::tempdir().unwrap();
    let gradient = |f: fn(u8, u8) -> [u8; 4]| {
        DynamicImage::ImageRgba8(ImageBuffer::from_fn(64, 32, |x, y| {
            Rgba(f(x as u8, y as u8))
        }))
    };
    let d = setup(
        dir.path(),
        &[
            // one see-through pixel
            (
                "Body_BaseColor.png",
                gradient(|x, y| [x * 4, y * 8, 90, if (x, y) == (0, 0) { 0 } else { 255 }]),
            ),
            // smoothness 0 everywhere
            (
                "Body_MetallicSmoothness.png",
                gradient(|x, y| [x * 4, y, 7, 0]),
            ),
            (
                "Body_Normal_DX.png",
                gradient(|x, y| [x * 4, y * 8, 255, 255]),
            ),
            ("Hair_Metallic.png", gradient(|x, _| [x * 4, 0, 0, 255])),
            ("Hair_Roughness.png", gradient(|_, y| [y * 8, 0, 0, 255])),
        ],
        &[("Body", false), ("Hair", false)],
    );
    for shader in [ResoniteShader::XiexeToon, ResoniteShader::PbsSpecular] {
        let mut c = config(true, true, shader);
        c.textures.output.max_size = 32;
        let plan = plan(&d, &c);
        let written = run(&plan, &cache_dir(dir.path()), None, &mut |_| {}).unwrap();
        let sources = SourceCache::default();
        for job in &plan.files {
            let f = written.file(&job.file_name).unwrap();
            let file = image::open(&f.path).unwrap();
            let p = preview(job, 4096, &sources).unwrap();
            assert_eq!(p.source, [f.width, f.height], "{}", job.file_name);
            assert_eq!(p.alpha, f.channels == 4, "{}", job.file_name);
            assert_eq!(p.image, file.to_rgba8(), "{}", job.file_name);
            let small = preview(job, 8, &sources).unwrap();
            assert_eq!(small.image.dimensions(), (8, 4));
            assert_eq!((small.source, small.alpha), (p.source, p.alpha));
        }
        assert_eq!(sources.len(), 5, "each source held once");
    }
    // The two engines' looks of a map with smoothness 0: Poiyomi's solid, Resonite's see-through.
    let plan = plan(&d, &config(true, true, ResoniteShader::XiexeToon));
    let alpha = |layout| {
        let job = plan.files.iter().find(|f| f.layout == layout).unwrap();
        let p = preview(job, 16, &SourceCache::default()).unwrap();
        p.image.pixels().map(|p| p.0[3]).max().unwrap()
    };
    assert_eq!(alpha(Layout::PoiyomiPacked), 255);
    assert_eq!(alpha(Layout::MetallicGloss), 0);

    // A file with no readable source would not be written.
    let mut job = plan.files[0].clone();
    for path in job.sources.values_mut() {
        *path = dir.path().join("gone.png").display().to_string();
    }
    let e = preview(&job, 16, &SourceCache::default()).err().unwrap();
    assert!(e.starts_with("gone.png: "), "{e}");
}
