//! Sample images are generated into temp folders; no binaries are checked in.

use std::fs;
use std::path::{Path, PathBuf};

use image::{DynamicImage, ImageBuffer, Luma, Rgb, Rgb32FImage, Rgba, Rgba32FImage};

use super::ingest::{codes, color_space, format_of, ingest, read_image, thumbnail};
use super::psd;
use super::{NameInfo, parse_name};
use crate::derived::{ColorSpace, ImageFormat, Severity, TextureRole, TextureRole::*};

// ---------------------------------------------------------------- sample files

fn gradient_rgba(w: u32, h: u32, alpha: u8) -> DynamicImage {
    DynamicImage::ImageRgba8(ImageBuffer::from_fn(w, h, |x, y| {
        Rgba([(x * 30) as u8, (y * 30) as u8, 128, alpha])
    }))
}

fn gradient_rgb(w: u32, h: u32) -> DynamicImage {
    DynamicImage::ImageRgb8(ImageBuffer::from_fn(w, h, |x, y| {
        Rgb([(x * 30) as u8, (y * 30) as u8, 128])
    }))
}

fn flat_rgb(w: u32, h: u32) -> DynamicImage {
    DynamicImage::ImageRgb8(ImageBuffer::from_pixel(w, h, Rgb([10, 20, 30])))
}

fn save(dir: &Path, name: &str, image: &DynamicImage) -> PathBuf {
    let path = dir.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    image.save(&path).unwrap();
    path
}

/// PackBits: runs for repeated bytes, literals otherwise.
fn pack_bits(row: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < row.len() {
        let mut run = 1;
        while i + run < row.len() && run < 128 && row[i + run] == row[i] {
            run += 1;
        }
        if run >= 2 {
            out.push((257 - run) as u8);
            out.push(row[i]);
            i += run;
        } else {
            let start = i;
            while i < row.len() && i - start < 128 && (i + 1 >= row.len() || row[i + 1] != row[i]) {
                i += 1;
            }
            if i == start {
                i += 1;
            }
            out.push((i - start - 1) as u8);
            out.extend_from_slice(&row[start..i]);
        }
    }
    out
}

/// A minimal PSD: header, empty sections, composite image. `planes` are per channel, big-endian samples.
fn psd_bytes(w: u32, h: u32, depth: u16, mode: u16, planes: &[Vec<u8>], rle: bool) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(b"8BPS");
    b.extend_from_slice(&1u16.to_be_bytes());
    b.extend_from_slice(&[0; 6]);
    b.extend_from_slice(&(planes.len() as u16).to_be_bytes());
    b.extend_from_slice(&h.to_be_bytes());
    b.extend_from_slice(&w.to_be_bytes());
    b.extend_from_slice(&depth.to_be_bytes());
    b.extend_from_slice(&mode.to_be_bytes());
    for _ in 0..3 {
        b.extend_from_slice(&0u32.to_be_bytes());
    }
    let row = planes[0].len() / h as usize;
    if rle {
        b.extend_from_slice(&1u16.to_be_bytes());
        let rows: Vec<Vec<u8>> = planes
            .iter()
            .flat_map(|p| p.chunks(row).map(pack_bits))
            .collect();
        for r in &rows {
            b.extend_from_slice(&(r.len() as u16).to_be_bytes());
        }
        for r in &rows {
            b.extend_from_slice(r);
        }
    } else {
        b.extend_from_slice(&0u16.to_be_bytes());
        for p in planes {
            b.extend_from_slice(p);
        }
    }
    b
}

/// 8-bit RGBA planes: gradient colour, alpha `alpha`.
fn planes8(w: u32, h: u32, alpha: Option<u8>) -> Vec<Vec<u8>> {
    let n = (w * h) as usize;
    let mut planes = vec![
        (0..n).map(|i| (i * 7) as u8).collect(),
        vec![50; n],
        (0..n).map(|i| (i % 3) as u8).collect(),
    ];
    if let Some(a) = alpha {
        planes.push(vec![a; n]);
    }
    planes
}

// ---------------------------------------------------------------- names

fn role(name: &str) -> Option<TextureRole> {
    parse_name(name).role
}

#[test]
fn suffix_styles() {
    let cases: &[(&str, TextureRole)] = &[
        ("Body_BaseColor", BaseColor),
        ("Body_Base_Color", BaseColor),
        ("body-basecolour", BaseColor),
        ("Body_Albedo", BaseColor),
        ("Body_AlbedoTransparency", BaseColor),
        ("Body_Diffuse", BaseColor),
        ("T_Body_D", BaseColor),
        ("Body_Color", BaseColor),
        ("Body_MainTex", BaseColor),
        ("Body_BaseMap", BaseColor),
        ("Body_N", Normal),
        ("Body_Normal", Normal),
        ("Body_Normal_OpenGL", Normal),
        ("body_nrm", Normal),
        ("Body_NormalMap", Normal),
        ("Body_Normal_DirectX", NormalDirectX),
        ("Body_Normal_DX", NormalDirectX),
        ("Body_MetallicSmoothness", MetallicSmoothness),
        ("Body_Metallic_Smoothness", MetallicSmoothness),
        ("Body_MetallicGlossMap", MetallicSmoothness),
        ("Body_XiexeMetallicGloss", MetallicSmoothness),
        ("Body_Metallic", Metallic),
        ("Body_Metalness", Metallic),
        ("Body_Roughness", Roughness),
        ("Body_Smoothness", Smoothness),
        ("Body_Glossiness", Smoothness),
        ("Body_Emission", Emission),
        ("Body_Emissive", Emission),
        ("Body_AO", Occlusion),
        ("Body_Mixed_AO", Occlusion),
        ("Body_AmbientOcclusion", Occlusion),
        ("Body_Occlusion", Occlusion),
        ("Body_Height", Height),
        ("Body_Displacement", Height),
        ("Body_Opacity", Opacity),
        ("Body_Alpha", Opacity),
        ("Body_OutlineMask", OutlineMask),
        ("Body_ShadowRampMask", ShadowRampMask),
        ("Body_PoiyomiMasks", Mask),
        ("Body_Mask", Mask),
        ("Body BaseColor", BaseColor),
        ("Body.normal", Normal),
        ("BODY_NORMAL", Normal),
    ];
    for (name, want) in cases {
        assert_eq!(role(name), Some(*want), "{name}");
    }
}

#[test]
fn set_name_is_the_rest() {
    assert_eq!(
        parse_name("T_Body_Normal"),
        NameInfo {
            role: Some(Normal),
            set_name: "T_Body".into()
        }
    );
    assert_eq!(parse_name("Hair-Clip_base_color").set_name, "Hair-Clip");
    assert_eq!(parse_name("Normal").set_name, "");
    assert_eq!(
        parse_name("Body"),
        NameInfo {
            role: None,
            set_name: "Body".into()
        }
    );
}

#[test]
fn trailing_numbers_and_sizes_are_skipped() {
    assert_eq!(parse_name("Body_Normal_1001").role, Some(Normal));
    assert_eq!(parse_name("Body_Normal_1001").set_name, "Body");
    assert_eq!(parse_name("Body_BaseColor_2k").role, Some(BaseColor));
    assert_eq!(parse_name("Body_BaseColor.4096").role, Some(BaseColor));
    assert_eq!(parse_name("Body_01").role, None);
    assert_eq!(parse_name("Body_01").set_name, "Body_01");
}

#[test]
fn unknown_suffixes_have_no_role() {
    for name in [
        "Body",
        "Body_Specular",
        "Body_ORM",
        "Body_Normalish",
        "Body_Thing",
    ] {
        assert_eq!(role(name), None, "{name}");
    }
}

// ---------------------------------------------------------------- formats

#[test]
fn every_format_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let files = [
        save(d, "a_BaseColor.png", &gradient_rgba(8, 4, 255)),
        save(d, "b_Albedo.jpg", &gradient_rgb(16, 16)),
        save(d, "c_BaseColor.tga", &gradient_rgba(8, 4, 100)),
        save(d, "d_BaseColor.tiff", &gradient_rgb(8, 4)),
        save(
            d,
            "e_Emission.exr",
            &DynamicImage::ImageRgb32F(Rgb32FImage::from_fn(4, 4, |x, _| {
                Rgb([x as f32 * 0.5, 0.0, 0.0])
            })),
        ),
    ];
    let psd = d.join("f_BaseColor.psd");
    fs::write(&psd, psd_bytes(4, 3, 8, 3, &planes8(4, 3, None), true)).unwrap();

    let want = [
        (ImageFormat::Png, 8, 4, false),
        (ImageFormat::Jpg, 16, 16, false),
        (ImageFormat::Tga, 8, 4, true),
        (ImageFormat::Tiff, 8, 4, false),
        (ImageFormat::Exr, 4, 4, false),
        (ImageFormat::Psd, 4, 3, false),
    ];
    for (path, (format, w, h, alpha)) in files.iter().chain([&psd]).zip(want) {
        assert_eq!(format_of(path), Some(format));
        let img = read_image(path, format).unwrap_or_else(|| panic!("{}", path.display()));
        assert_eq!((img.width, img.height), (w, h), "{}", path.display());
        assert_eq!(img.alpha_used, alpha, "{}", path.display());
        assert!(img.has_content, "{}", path.display());
        assert_eq!(img.format, format);
    }
    let exr = read_image(&files[4], ImageFormat::Exr).unwrap();
    assert_eq!(exr.bit_depth, 32);
    assert_eq!(exr.color_space, ColorSpace::Linear);
    assert!(exr.values_above_one);
}

#[test]
fn thumbnails_shrink_keep_aspect_and_report_errors() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let wide = save(d, "wide.png", &gradient_rgba(200, 50, 255));
    let t = thumbnail(&wide, 64).unwrap();
    assert_eq!((t.width(), t.height()), (64, 16));
    // Never enlarged.
    let small = save(d, "small.tga", &gradient_rgb(8, 4));
    let t = thumbnail(&small, 64).unwrap();
    assert_eq!((t.width(), t.height()), (8, 4));
    let psd = d.join("p.psd");
    fs::write(&psd, psd_bytes(4, 3, 8, 3, &planes8(4, 3, None), true)).unwrap();
    assert_eq!(thumbnail(&psd, 64).unwrap().dimensions(), (4, 3));
    // Unreadable and unsupported files give an error, not a panic.
    let broken = d.join("broken.png");
    fs::write(&broken, b"not a png").unwrap();
    assert!(thumbnail(&broken, 64).is_err());
    assert!(thumbnail(&d.join("missing.png"), 64).is_err());
    assert!(thumbnail(&d.join("notes.txt"), 64).is_err());
}

#[test]
fn extensions_are_case_insensitive() {
    assert_eq!(format_of(Path::new("a.PNG")), Some(ImageFormat::Png));
    assert_eq!(format_of(Path::new("a.JPEG")), Some(ImageFormat::Jpg));
    assert_eq!(format_of(Path::new("a.tif")), Some(ImageFormat::Tiff));
    assert_eq!(format_of(Path::new("a.spp")), None);
    assert_eq!(format_of(Path::new("a")), None);
}

#[test]
fn bit_depth_and_empty_maps() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let p16 = save(
        d,
        "x_Height.png",
        &DynamicImage::ImageLuma16(ImageBuffer::from_fn(4, 4, |x, _| Luma([x as u16 * 1000]))),
    );
    let img = read_image(&p16, ImageFormat::Png).unwrap();
    assert_eq!(img.bit_depth, 16);
    assert!(img.has_content);
    assert_eq!(img.color_space, ColorSpace::Linear);

    let flat = save(d, "x_Metallic.png", &flat_rgb(4, 4));
    let img = read_image(&flat, ImageFormat::Png).unwrap();
    assert_eq!(img.bit_depth, 8);
    assert!(!img.has_content);

    // single colour but varying alpha is content
    let mut alpha = gradient_rgba(4, 4, 255).to_rgba8();
    for (i, p) in alpha.pixels_mut().enumerate() {
        *p = Rgba([1, 2, 3, (i * 10) as u8]);
    }
    let path = save(d, "x_BaseColor.png", &DynamicImage::ImageRgba8(alpha));
    let img = read_image(&path, ImageFormat::Png).unwrap();
    assert!(img.has_content);
    assert!(img.alpha_used);

    // full alpha is not "used"
    let path = save(d, "y_BaseColor.png", &gradient_rgba(4, 4, 255));
    assert!(!read_image(&path, ImageFormat::Png).unwrap().alpha_used);

    // float alpha
    let path = save(
        d,
        "z_BaseColor.exr",
        &DynamicImage::ImageRgba32F(Rgba32FImage::from_fn(2, 2, |x, _| {
            Rgba([0.2, 0.2, 0.2, 1.0 - x as f32 * 0.5])
        })),
    );
    let img = read_image(&path, ImageFormat::Exr).unwrap();
    assert!(img.alpha_used);
    assert!(!img.values_above_one);
}

#[test]
fn colour_space_by_role() {
    assert_eq!(
        color_space(ImageFormat::Png, Some(BaseColor)),
        ColorSpace::Srgb
    );
    assert_eq!(
        color_space(ImageFormat::Png, Some(Emission)),
        ColorSpace::Srgb
    );
    assert_eq!(color_space(ImageFormat::Png, None), ColorSpace::Srgb);
    assert_eq!(
        color_space(ImageFormat::Png, Some(Normal)),
        ColorSpace::Linear
    );
    assert_eq!(
        color_space(ImageFormat::Tga, Some(MetallicSmoothness)),
        ColorSpace::Linear
    );
    assert_eq!(
        color_space(ImageFormat::Exr, Some(BaseColor)),
        ColorSpace::Linear
    );
}

// ---------------------------------------------------------------- psd

#[test]
fn psd_raw_and_rle_give_the_same_pixels() {
    let planes = planes8(5, 3, Some(128));
    let (raw, d1) = psd::decode(&psd_bytes(5, 3, 8, 3, &planes, false)).unwrap();
    let (rle, d2) = psd::decode(&psd_bytes(5, 3, 8, 3, &planes, true)).unwrap();
    assert_eq!((d1, d2), (8, 8));
    assert_eq!(raw, rle);
    let rgba = raw.to_rgba8();
    assert_eq!(rgba.get_pixel(1, 0).0, [7, 50, 1, 128]);
    assert_eq!(rgba.get_pixel(4, 2).0, [(14 * 7) as u8, 50, 2, 128]);
}

#[test]
fn psd_gray_16_and_32_bit() {
    // 16-bit gray, RLE
    let n = 6;
    let plane: Vec<u8> = (0..n as u16)
        .flat_map(|i| (i * 1000).to_be_bytes())
        .collect();
    let (img, depth) = psd::decode(&psd_bytes(3, 2, 16, 1, &[plane], true)).unwrap();
    assert_eq!(depth, 16);
    let DynamicImage::ImageLuma16(g) = &img else {
        panic!("{:?}", img.color())
    };
    assert_eq!(g.get_pixel(2, 1).0, [5000]);

    // 32-bit RGB, raw, one value above 1
    let planes: Vec<Vec<u8>> = (0..3)
        .map(|c| {
            (0..4)
                .flat_map(|i| (if c == 0 && i == 3 { 2.5f32 } else { 0.25 }).to_be_bytes())
                .collect()
        })
        .collect();
    let (img, depth) = psd::decode(&psd_bytes(2, 2, 32, 3, &planes, false)).unwrap();
    assert_eq!(depth, 32);
    let info = super::pixels::analyse(&img);
    assert!(info.values_above_one);
    assert!(info.has_content);
}

#[test]
fn bad_psds_are_refused() {
    assert!(psd::decode(b"").is_err());
    assert!(psd::decode(b"not a psd at all, really not").is_err());
    let mut psb = psd_bytes(2, 2, 8, 3, &planes8(2, 2, None), false);
    psb[5] = 2;
    assert!(psd::decode(&psb).is_err());
    let mut cmyk = psd_bytes(2, 2, 8, 3, &planes8(2, 2, Some(1)), false);
    cmyk[25] = 4;
    assert!(psd::decode(&cmyk).is_err());
    let cut = psd_bytes(4, 4, 8, 3, &planes8(4, 4, None), true);
    assert!(psd::decode(&cut[..cut.len() - 3]).is_err());
}

// ---------------------------------------------------------------- ingest

fn codes_for<'a>(warnings: &'a [crate::derived::Warning], file: &str) -> Vec<&'a str> {
    warnings
        .iter()
        .filter(|w| w.args.get("file").map(String::as_str) == Some(file))
        .map(|w| w.code.as_str())
        .collect()
}

#[test]
fn folder_is_grouped_into_sets() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    save(d, "Body_BaseColor.png", &gradient_rgba(4, 4, 200));
    save(d, "Body_Normal.png", &gradient_rgb(4, 4));
    save(d, "body_MetallicSmoothness.tga", &gradient_rgba(4, 4, 50));
    save(d, "sub/Hair_Albedo.jpg", &gradient_rgb(8, 8));
    save(d, "sub/Hair_N.tiff", &gradient_rgb(4, 4));
    save(d, "Eyes/Normal.png", &gradient_rgb(4, 4));
    save(d, "Mystery.png", &gradient_rgb(4, 4));
    save(d, "Body_Emission.png", &flat_rgb(4, 4));
    save(d, "Body_Nrm.png", &gradient_rgb(4, 4));
    fs::write(d.join("readme.txt"), "hi").unwrap();
    fs::write(d.join("Body_BaseColor.png.meta"), "guid").unwrap();
    fs::write(d.join(".hidden.png"), "x").unwrap();
    fs::write(d.join("Thumbs.db"), "x").unwrap();
    fs::write(d.join("Broken_Normal.png"), "not a png").unwrap();
    let before = listing(d);

    let out = ingest(&[d]);

    let names: Vec<&str> = out.texture_sets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Body", "Eyes", "Hair"]);
    let body = &out.texture_sets[0];
    let roles: Vec<_> = body.maps.iter().map(|m| m.role.unwrap()).collect();
    assert_eq!(roles, [BaseColor, Normal, MetallicSmoothness, Emission]);
    assert!(body.maps[0].image.alpha_used);
    assert_eq!(body.maps[1].image.color_space, ColorSpace::Linear);
    assert!(Path::new(&body.maps[0].image.path).is_absolute());
    assert_eq!(out.texture_sets[2].maps.len(), 2);

    // unknown role and the second normal of Body are loose files
    let loose: Vec<_> = out
        .texture_files
        .iter()
        .map(|f| {
            let p = Path::new(&f.image.path);
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                f.role,
            )
        })
        .collect();
    assert_eq!(
        loose,
        [
            ("Body_Nrm.png".to_owned(), Some(Normal)),
            ("Mystery.png".to_owned(), None)
        ]
    );

    let w = &out.warnings;
    assert_eq!(codes_for(w, "Mystery.png"), [codes::UNKNOWN_ROLE]);
    assert_eq!(codes_for(w, "Body_Nrm.png"), [codes::DUPLICATE_ROLE]);
    let dup = w.iter().find(|w| w.code == codes::DUPLICATE_ROLE).unwrap();
    assert_eq!(dup.args["set"], "Body");
    assert_eq!(dup.args["role"], "normal");
    assert_eq!(codes_for(w, "Body_Emission.png"), [codes::EMPTY]);
    assert_eq!(codes_for(w, "Broken_Normal.png"), [codes::UNREADABLE]);
    assert_eq!(codes_for(w, "readme.txt"), [codes::UNSUPPORTED_FILE]);
    assert!(codes_for(w, "Body_BaseColor.png.meta").is_empty());
    assert!(codes_for(w, ".hidden.png").is_empty());
    assert!(codes_for(w, "Thumbs.db").is_empty());
    let txt = w
        .iter()
        .find(|w| w.code == codes::UNSUPPORTED_FILE)
        .unwrap();
    assert_eq!(txt.severity, Severity::Info);

    // nothing was written into the input folder
    assert_eq!(listing(d), before);
}

#[test]
fn single_files_and_missing_inputs() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let a = save(d, "Skin_BaseColor.png", &gradient_rgb(4, 4));
    let txt = d.join("notes.txt");
    fs::write(&txt, "x").unwrap();
    let missing = d.join("gone.png");

    // the same file directly and inside its folder is read once
    let out = ingest(&[a.clone(), txt, missing, d.to_path_buf()]);
    assert_eq!(out.texture_sets.len(), 1);
    assert_eq!(out.texture_sets[0].maps.len(), 1);
    let w = &out.warnings;
    assert_eq!(codes_for(w, "gone.png"), [codes::INPUT_MISSING]);
    assert_eq!(codes_for(w, "notes.txt"), [codes::UNSUPPORTED_FILE]);
    let txt = w
        .iter()
        .find(|w| w.code == codes::UNSUPPORTED_FILE)
        .unwrap();
    assert_eq!(txt.severity, Severity::Warning);
    let gone = w.iter().find(|w| w.code == codes::INPUT_MISSING).unwrap();
    assert_eq!(gone.severity, Severity::Error);
}

#[test]
fn exr_values_above_one_warn() {
    let dir = tempfile::tempdir().unwrap();
    let path = save(
        dir.path(),
        "Glow_Emission.exr",
        &DynamicImage::ImageRgb32F(Rgb32FImage::from_fn(2, 2, |x, _| {
            Rgb([x as f32 * 3.0, 0.0, 0.0])
        })),
    );
    let out = ingest(&[path]);
    assert_eq!(
        codes_for(&out.warnings, "Glow_Emission.exr"),
        [codes::VALUES_CLIPPED]
    );
}

#[test]
fn many_files_keep_their_order_in_parallel() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..37 {
        save(
            dir.path(),
            &format!("Set{i:02}_BaseColor.png"),
            &gradient_rgb(2, 2),
        );
    }
    let out = ingest(&[dir.path()]);
    assert_eq!(out.texture_sets.len(), 37);
    for (i, set) in out.texture_sets.iter().enumerate() {
        assert_eq!(set.name, format!("Set{i:02}"));
        assert!(
            set.maps[0]
                .image
                .path
                .ends_with(&format!("Set{i:02}_BaseColor.png"))
        );
    }
}

#[test]
fn warning_keys_are_translated() {
    let ftl = include_str!("../../../../locales/en/textures.ftl");
    for key in codes::ALL {
        assert!(
            ftl.lines().any(|l| l.starts_with(&format!("{key} ="))),
            "{key} missing from locales/en/textures.ftl"
        );
    }
}

fn listing(dir: &Path) -> Vec<(PathBuf, u64)> {
    let mut out = Vec::new();
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            out.extend(listing(&p));
        } else {
            out.push((p.clone(), fs::metadata(&p).unwrap().len()));
        }
    }
    out.sort();
    out
}

/// Height maps are left out: not read from folders, dropped from what an earlier app version derived and from a
/// user's choices, with the warnings about them.
#[test]
fn height_maps_are_left_out() {
    use crate::derived::{Subject, TextureFile, TextureImage, TextureMap, Warning};
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    save(d, "Body_BaseColor.png", &gradient_rgba(4, 4, 255));
    save(d, "Body_Height.png", &gradient_rgba(4, 4, 255));
    save(d, "Rock_Displacement.png", &flat_rgb(4, 4));
    let r = ingest(&[d]);
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert!(r.texture_files.is_empty());
    assert_eq!(r.texture_sets.len(), 1);
    assert_eq!(r.texture_sets[0].maps.len(), 1);
    assert!(ingest(&[d.join("Body_Height.png")]).texture_sets.is_empty());

    // derived.json of an earlier version
    let mut old = crate::derived::DerivedData {
        texture_sets: r.texture_sets.clone(),
        ..Default::default()
    };
    let image = |path: &str| TextureImage {
        path: path.into(),
        ..r.texture_sets[0].maps[0].image.clone()
    };
    let map = |path: &str| TextureMap {
        role: Some(Height),
        channel: String::new(),
        image: image(path),
    };
    old.texture_sets[0].maps.push(map("/t/Body_Height.png"));
    let mut only = r.texture_sets[0].clone();
    only.name = "Rock".into();
    only.maps = vec![map("/t/Rock_Height.png")];
    old.texture_sets.push(only);
    old.texture_files.push(TextureFile {
        role: Some(Height),
        image: image("/t/h.png"),
    });
    let about = |path: &str| Warning {
        severity: Severity::Info,
        code: codes::EMPTY.into(),
        args: Default::default(),
        subject: Some(Subject::Texture { path: path.into() }),
    };
    old.warnings = vec![about("/t/h.png"), about("/t/other.png")];
    let new = crate::derived::DerivedData::from_json(&old.to_json()).unwrap();
    assert_eq!(new.texture_sets, r.texture_sets);
    assert!(new.texture_files.is_empty());
    assert_eq!(new.warnings, [about("/t/other.png")]);

    let config = crate::config::AvatarConfig::from_json(
        r#"{"formatVersion": 1, "textures": {"assignments": {"Body": {"maps":
            {"height": "/t/h.png", "normal": "/t/n.png"}}}}}"#,
    )
    .unwrap();
    let maps = &config.textures.assignments["Body"].maps;
    assert_eq!(maps.keys().copied().collect::<Vec<_>>(), [Normal]);
}
