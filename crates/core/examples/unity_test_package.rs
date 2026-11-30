//! Dev tool: builds the `.unitypackage` the Unity import checks use (doc/testing/unity.md).
//!
//! ```text
//! cargo run -p avipack-core --example unity_test_package -- <out dir> [--variant 1|2] [--reference]
//! ```
//!
//! Makes a small humanoid model in Blender (`test/unity/make_humanoid.py`), derives and exports it like the app
//! (005 / 006), and packs the FBX with its ModelImporter `.meta`, three textures with TextureImporter `.meta`s and
//! a text file with a default `.meta` (016 / 017). The textures go through the app's texture steps (ingest,
//! assignment, repacking: 011-013) into Poiyomi materials for Body (cutout, UV tile discard on `Blink`) and Hat
//! (opaque, every texture section), task 018; a mask texture is added as it is. Variant 2 has the same paths with
//! other contents (other text, other pixels), for the reimport check. Writes `<out>/avipack-test-v<variant>.unitypackage` and
//! `<out>/avipack-test-v<variant>.expected.json` (every asset's project path and GUID, the expected fileIDs and
//! texture settings) and prints the package path. Needs Blender 5.x (`AVIPACK_BLENDER` to pick one).
//!
//! `--reference` builds the input of the Unity reference avatar instead (task 036,
//! `test/unity2022/reference_build.py`): avatar `AvipackReference`, the model with a tail chain, all visemes, eyelid
//! keys and a Glasses mesh, small textures incl. an emission map; `<out>/avipack-reference.unitypackage`.

use std::path::PathBuf;

use avipack_core::config::{
    AvatarConfig, ShapeKeyConfig, ShapeKeyPurpose, ShapeKeyToggle, TextureOutput,
};
use avipack_core::derived::{DerivedData, TextureRole};
use avipack_core::model::{self, export};
use avipack_core::textures::repack::{self, Shader, Slot};
use avipack_core::textures::{self, assign};
use avipack_core::tools::blender::Blender;
use avipack_core::tools::{RunOptions, Script, SearchEnv, Support, Tool, discover};
use avipack_core::unity::meta::{
    self, MODEL_AVATAR_FILE_ID, MODEL_PREFAB_FILE_ID, ModelImport, Rig, TextureImport,
};
use avipack_core::unity::poiyomi;
use avipack_core::unity::{AvatarPackage, Meta, UnityGuid};
use image::{GrayImage, Luma, Rgb, RgbImage, Rgba, RgbaImage};
use serde_json::json;

const AVATAR: &str = "AvipackTest";
const REFERENCE_AVATAR: &str = "AvipackReference";

const MAKE_HUMANOID: Script<'static> = Script {
    name: "make_humanoid.py",
    code: include_str!("../../../test/unity/make_humanoid.py"),
};

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

type Error = Box<dyn std::error::Error>;

fn run() -> Result<(), Error> {
    let mut args = std::env::args().skip(1);
    let mut out = None;
    let mut variant = 1u32;
    let mut reference = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--reference" => reference = true,
            "--variant" => variant = args.next().ok_or("--variant needs a value")?.parse()?,
            _ if out.is_none() => out = Some(PathBuf::from(a)),
            _ => return Err(format!("unexpected argument {a}").into()),
        }
    }
    let out = std::path::absolute(
        out.ok_or("usage: unity_test_package <out dir> [--variant 1|2] [--reference]")?,
    )?;
    let avatar = if reference { REFERENCE_AVATAR } else { AVATAR };
    if !(1..=2).contains(&variant) {
        return Err("--variant is 1 or 2".into());
    }
    std::fs::create_dir_all(&out)?;

    let override_path = std::env::var_os("AVIPACK_BLENDER").map(PathBuf::from);
    let found = discover::discover(
        Tool::Blender,
        &SearchEnv::current(),
        override_path.as_deref(),
    );
    let exe = found
        .chosen()
        .filter(|i| i.support == Support::Supported)
        .ok_or("no Blender 5.x found (set AVIPACK_BLENDER)")?;
    let blender = Blender::new(exe.exe.clone());
    let opts = RunOptions::default();

    let work = out.join("work");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work)?;
    let made: serde_json::Value = blender
        .run(
            &MAKE_HUMANOID,
            None,
            &json!({"dir": work.join("model"), "reference": reference}),
            &work,
            &opts,
        )?
        .result;
    let blend = PathBuf::from(
        made["blend"]
            .as_str()
            .ok_or("make_humanoid.py returned no path")?,
    );

    let derived = model::derive(&blender, &blend, &work, &opts)?;
    print_warnings("derive", &derived.warnings);
    let mut output = TextureOutput::default();
    output
        .unity_max_size_per_texture
        .insert("Body_Mask.png".into(), 512);
    let mut config = AvatarConfig {
        name: avatar.to_owned(),
        ..Default::default()
    };
    config.textures.output = output.clone();
    if !reference {
        // hidden by UV tile discard while the toggle is off (key at 1): tile (0, 1) discarded at rest
        config.shape_keys.push(ShapeKeyConfig {
            mesh: "Body".into(),
            key: "Blink".into(),
            purpose: ShapeKeyPurpose::Toggle(ShapeKeyToggle {
                off_value: 1.0,
                on_value: 0.0,
                uv_discard: true,
                ..Default::default()
            }),
        });
    }
    let outcome = export::export(
        &blender,
        &export::Request {
            model: &blend,
            derived: &derived.model,
            config: &config,
            out_dir: &export::export_dir(&work),
            targets: &[export::Target::Unity],
        },
        &work,
        &opts,
    )?;
    print_warnings("export", &outcome.warnings);
    let fbx = &outcome.files.first().ok_or("export wrote no FBX")?.path;

    let (import, warnings) = ModelImport::for_model(&derived.model);
    let armature = outcome
        .exported
        .armature
        .as_ref()
        .ok_or("the export has no armature")?;
    let import = import.with_rest_pose(avatar, armature);
    print_warnings("model import", &warnings);
    let human: Vec<_> = match &import.rig {
        Rig::Humanoid(map) => map
            .iter()
            .map(|(b, n)| json!({"human": b.unity_name(), "bone": n}))
            .collect(),
        _ => return Err("the test model did not map as a humanoid".into()),
    };

    let mut pkg = AvatarPackage::new(avatar);
    let fbx_rel = format!("{avatar}.fbx");
    let fbx_guid = pkg.add_asset(&fbx_rel, std::fs::read(fbx)?, meta::model_meta(&import))?;

    let size = if reference { 64 } else { 256 };
    let mut expected_textures = Vec::new();
    let mut expected_materials = Vec::new();
    let mut add_texture = |pkg: &mut AvatarPackage,
                           name: &str,
                           role: TextureRole,
                           png: Vec<u8>,
                           alpha: bool|
     -> Result<(), Error> {
        let t = TextureImport::new(role, name, &output, alpha);
        let rel = format!("Textures/{name}");
        let guid = pkg.add_asset(&rel, png, meta::texture_meta(&t))?;
        expected_textures.push(texture_expectation(pkg.unity_path(&rel)?, guid, &t));
        Ok(())
    };
    if reference {
        let textures = [
            (
                "Body_BaseColor.png",
                TextureRole::BaseColor,
                base_color(variant, size),
                true,
            ),
            (
                "Body_Normal.png",
                TextureRole::Normal,
                normal(variant, size),
                false,
            ),
            (
                "Body_Mask.png",
                TextureRole::Mask,
                mask(variant, size * 4),
                false,
            ),
            (
                "Body_Emission.png",
                TextureRole::Emission,
                emission(size),
                false,
            ),
        ];
        for (name, role, png, alpha) in textures {
            add_texture(&mut pkg, name, role, png, alpha)?;
        }
    } else {
        add_texture(
            &mut pkg,
            "Body_Mask.png",
            TextureRole::Mask,
            mask(variant, size * 4),
            false,
        )?;
        let src = work.join("textures");
        std::fs::create_dir_all(&src)?;
        let sources = [
            ("Body_BaseColor.png", base_color(variant, size)),
            ("Body_Normal.png", normal(variant, size)),
            ("Hat_BaseColor.png", gradient(size, [200, 60, 60])),
            ("Hat_Metallic.png", gray(size, 200)),
            ("Hat_Roughness.png", gray(size, 80)),
            ("Hat_AO.png", gray(size, 180)),
            ("Hat_Height.png", gray(size, 128)),
            ("Hat_OutlineMask.png", gray(size, 255)),
            ("Hat_Emission.png", emission(size)),
        ];
        for (name, png) in sources {
            std::fs::write(src.join(name), png)?;
        }
        let ing = textures::ingest(&[&src]);
        print_warnings("ingest", &ing.warnings);
        let mut d = DerivedData {
            model: Some(derived.model.clone()),
            texture_sets: ing.texture_sets,
            texture_files: ing.texture_files,
            ..Default::default()
        };
        assign::apply(&mut d, &config.textures);
        let plan = repack::plan(&d, &config);
        let repacked = repack::run(&plan, &work.join("repacked"), None, &mut |_| {})?;
        print_warnings("repack", &repacked.warnings);
        let mats = poiyomi::add_to_package(&mut pkg, &d, &config, &repacked)?;
        print_warnings("materials", &mats.warnings);
        for (file, guid) in &mats.textures {
            let f = repacked.file(file).ok_or("repacked file missing")?;
            let t = TextureImport::new(f.layout.role(), file, &output, f.alpha_used);
            let path = pkg.unity_path(&format!("{}/{file}", poiyomi::TEXTURES_FOLDER))?;
            expected_textures.push(texture_expectation(path, *guid, &t));
        }
        for m in &mats.materials {
            let textures: serde_json::Map<_, _> = m
                .slots
                .iter()
                .filter_map(|(slot, file)| {
                    Some((
                        Shader::Poiyomi.property(*slot)?.to_owned(),
                        json!(mats.textures.get(file)?.to_string()),
                    ))
                })
                .collect();
            let values = m.preset.values();
            expected_materials.push(json!({
                "path": pkg.unity_path(&format!("{}/{}.mat", poiyomi::MATERIALS_FOLDER, m.file_stem))?,
                "guid": mats.guids[&m.name].to_string(),
                "shader": poiyomi::SHADER_NAME,
                "renderQueue": values.render_queue,
                "renderType": values.render_type,
                "keywords": m.keywords(),
                "floats": m.floats(),
                "textures": textures,
            }));
        }
        let hat = mats.materials.iter().find(|m| m.name == "Hat");
        if hat.is_none_or(|m| m.slots.len() < 6 || !m.slots.contains_key(&Slot::Height)) {
            return Err(format!("the Hat material misses slots: {hat:?}").into());
        }
    }
    let text = format!("Avipack import check, variant {variant}.\n");
    let text_guid = pkg.add_asset("notes.txt", text.clone(), Meta::Default)?;

    let name = if reference {
        "avipack-reference".to_owned()
    } else {
        format!("avipack-test-v{variant}")
    };
    let package = out.join(format!("{name}.unitypackage"));
    pkg.write_to_file(&package)?;
    let assets: Vec<_> = pkg
        .entries()?
        .into_iter()
        .map(|e| json!({"path": e.pathname, "guid": e.guid.to_string(), "folder": e.is_folder()}))
        .collect();
    let expected = json!({
        "package": package,
        "variant": variant,
        "root": pkg.folder(),
        "assets": assets,
        "model": {
            "path": pkg.unity_path(&fbx_rel)?,
            "guid": fbx_guid.to_string(),
            "animationType": "Human",
            "prefabFileId": MODEL_PREFAB_FILE_ID,
            "avatarFileId": MODEL_AVATAR_FILE_ID,
            "meshes": derived.model.meshes.iter().map(|m| json!({"name": m.name, "shapeKeys": m.shape_keys.iter().map(|k| &k.name).collect::<Vec<_>>()})).collect::<Vec<_>>(),
            "human": human,
        },
        "textures": expected_textures,
        "materials": expected_materials,
        "text": {"path": pkg.unity_path("notes.txt")?, "guid": text_guid.to_string(), "contents": text},
    });
    std::fs::write(
        out.join(format!("{name}.expected.json")),
        serde_json::to_string_pretty(&expected)?,
    )?;
    let _ = std::fs::remove_dir_all(&work);
    println!("{}", package.display());
    Ok(())
}

fn texture_expectation(path: String, guid: UnityGuid, t: &TextureImport) -> serde_json::Value {
    json!({
        "path": path,
        "guid": guid.to_string(),
        "sRGB": t.kind == meta::TextureKind::Color,
        "textureType": if t.kind == meta::TextureKind::Normal { "NormalMap" } else { "Default" },
        "maxTextureSize": t.max_size,
        "alphaIsTransparency": t.alpha_is_transparency,
        "mipmapEnabled": true,
        "streamingMipmaps": true,
        "crunchedCompression": false,
        "isReadable": false,
    })
}

fn print_warnings(step: &str, warnings: &[avipack_core::derived::Warning]) {
    for w in warnings {
        eprintln!("{step}: {:?} {} {:?}", w.severity, w.code, w.args);
    }
}

fn encode(img: impl Into<image::DynamicImage>) -> Vec<u8> {
    let mut bytes = Vec::new();
    img.into()
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .expect("PNG encoding");
    bytes
}

/// RGBA, alpha used (a transparent stripe), colour by variant.
fn base_color(variant: u32, size: u32) -> Vec<u8> {
    let tint = if variant == 1 {
        [220, 120, 90]
    } else {
        [90, 160, 220]
    };
    let img = RgbaImage::from_fn(size, size, |x, y| {
        let a = if (size * 3 / 8..size * 5 / 8).contains(&y) {
            0
        } else {
            255
        };
        Rgba([
            tint[0],
            tint[1],
            (tint[2] as u32 + x / 4) as u8,
            a.max((x % 2) as u8),
        ])
    });
    encode(img)
}

/// Flat-ish OpenGL normal map with a bump pattern.
fn normal(variant: u32, size: u32) -> Vec<u8> {
    let img = RgbImage::from_fn(size, size, |x, y| {
        let d = ((x + y * variant) % 32) as u8;
        Rgb([128 + d, 128, 255 - d])
    });
    encode(img)
}

/// Grey mask (1024 px for the import check; the config caps it at 512 in Unity).
fn mask(variant: u32, size: u32) -> Vec<u8> {
    let img = GrayImage::from_fn(size, size, |x, y| {
        Luma([((x ^ y) as u8).wrapping_mul(variant as u8)])
    });
    encode(img)
}

/// RGB with a horizontal gradient.
fn gradient(size: u32, tint: [u8; 3]) -> Vec<u8> {
    let img = RgbImage::from_fn(size, size, |x, _| {
        let f = x * 255 / size.max(1);
        Rgb(tint.map(|c| ((c as u32 * (128 + f / 2)) / 255) as u8))
    });
    encode(img)
}

/// Gray around `value`, with a small pattern so it is not a single colour (single-colour maps are not used).
fn gray(size: u32, value: u8) -> Vec<u8> {
    let img = GrayImage::from_fn(size, size, |x, y| {
        Luma([value.saturating_sub(((x + y) % 16) as u8)])
    });
    encode(img)
}

/// RGB emission: a bright square in the middle, black elsewhere.
fn emission(size: u32) -> Vec<u8> {
    let inner = size / 4..size * 3 / 4;
    let img = RgbImage::from_fn(size, size, |x, y| {
        if inner.contains(&x) && inner.contains(&y) {
            Rgb([255, 200, 80])
        } else {
            Rgb([0, 0, 0])
        }
    });
    encode(img)
}
