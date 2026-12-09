//! Dev tool: builds `.resonitepackage` files from a model for the in-Resonite check (tasks 022, 023).
//!
//! ```text
//! cargo run -p avipack-core --example resonite_test_package -- <model> <out dir> [--name <avatar>]
//!     [--textures <file or folder>]... [--shader xiexe|metallic|specular] [--config <avatar.json>]
//!     [--glb <path>]
//! ```
//!
//! Derives the model and the texture inputs like the app (Blender for the model; `.spp` files need Painter, plain
//! images and folders don't), fills the config from the default rules (or reads `--config`), repacks the
//! textures, exports the Resonite GLB (all in a temp folder; the inputs are only read) and writes the packages
//! into `<out dir>` (`--glb` also keeps a copy of the exported GLB, e.g. to import it with Resonite's own importer). Prints each package with its meshes, menu items and warnings. Needs Blender 5.x
//! (`AVIPACK_BLENDER` to pick one).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use avipack_core::config::{AvatarConfig, ResoniteShader};
use avipack_core::derive;
use avipack_core::model::export;
use avipack_core::resonite::{self, glb};
use avipack_core::textures::repack;
use avipack_core::tools::RunOptions;

type Error = Box<dyn std::error::Error>;

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Error> {
    let mut args = std::env::args().skip(1);
    let (mut input, mut out, mut name, mut shader, mut config_path, mut keep_glb) =
        (None, None, None, None, None, None);
    let mut textures = Vec::new();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--name" => name = Some(args.next().ok_or("--name needs a value")?),
            "--textures" => {
                textures.push(PathBuf::from(args.next().ok_or("--textures needs a path")?))
            }
            "--glb" => keep_glb = Some(PathBuf::from(args.next().ok_or("--glb needs a path")?)),
            "--config" => {
                config_path = Some(PathBuf::from(args.next().ok_or("--config needs a path")?))
            }
            "--shader" => {
                shader = Some(match args.next().as_deref() {
                    Some("xiexe") => ResoniteShader::XiexeToon,
                    Some("metallic") => ResoniteShader::PbsMetallic,
                    Some("specular") => ResoniteShader::PbsSpecular,
                    _ => return Err("--shader is xiexe, metallic or specular".into()),
                })
            }
            _ if input.is_none() => input = Some(PathBuf::from(a)),
            _ if out.is_none() => out = Some(PathBuf::from(a)),
            _ => return Err(format!("unexpected argument {a}").into()),
        }
    }
    let input = input.ok_or("usage: resonite_test_package <model> <out dir> [options]")?;
    let out = out.ok_or("missing <out dir>")?;
    let name = name.unwrap_or_else(|| {
        input
            .file_stem()
            .map_or("Avatar".into(), |s| s.to_string_lossy().into_owned())
    });

    let tmp = tempfile::tempdir()?;
    let cache = tmp.path().join("cache");
    std::fs::create_dir_all(&cache)?;
    let cancel = Arc::new(AtomicBool::new(false));
    let outcome = derive::run(
        &derive::Request {
            model: Some(input.clone()),
            model_collections: Default::default(),
            textures,
            additional_models: Default::default(),
            unity_project: None,
            targets: Default::default(),
            avatar_name: name.clone(),
            previous_inputs: Default::default(),
            previous: None,
            blender: std::env::var_os("AVIPACK_BLENDER").map(PathBuf::from),
            painter: None,
            painter_launch: None,
            never_launch_painter: false,
            confirm_painter: None,
            cache_dir: cache.clone(),
            only: None,
        },
        &cancel,
        &mut |_, step| eprintln!("derive: {step:?}"),
    )?;
    let derived = outcome.derived;
    for w in &derived.warnings {
        eprintln!("derive warning: {} {:?}", w.code, w.args);
    }
    let mut config: AvatarConfig = match &config_path {
        Some(p) => serde_json::from_str(&std::fs::read_to_string(p)?)?,
        None => avipack_core::rules::defaults(&name, &derived).config,
    };
    if let Some(s) = shader {
        config.resonite.shader = s;
    }

    let plan = repack::plan(&derived, &config);
    let repacked = repack::run(&plan, &repack::cache_dir(&cache), None, &mut |_| {})?;
    for w in plan.warnings.iter().chain(&repacked.warnings) {
        eprintln!("repack warning: {} {:?}", w.code, w.args);
    }

    let model = derived.model.as_ref().ok_or("no model derived")?;
    let blender = derive::find_blender(
        std::env::var_os("AVIPACK_BLENDER")
            .map(PathBuf::from)
            .as_deref(),
    )?;
    let work = cache.join("work");
    std::fs::create_dir_all(&work)?;
    let exported = export::export(
        &blender,
        &export::Request {
            model: &input,
            derived: model,
            config: &config,
            out_dir: &export::export_dir(&cache),
            targets: &[export::Target::Resonite],
            additional: &[],
        },
        &work,
        &RunOptions::default(),
    )?;
    for w in &exported.warnings {
        eprintln!("export warning: {} {:?}", w.code, w.args);
    }
    let glb_path = &exported
        .file(export::Target::Resonite)
        .ok_or("no GLB written")?
        .path;
    if let Some(keep) = &keep_glb {
        std::fs::copy(glb_path, keep)?;
    }
    let started = std::time::Instant::now();
    let time = resonite::package::iso_time(std::time::SystemTime::now());
    let written = resonite::write_all(
        glb_path,
        &config,
        resonite::Sources {
            derived: &derived,
            repack: &repacked,
        },
        &out,
        &time,
        None,
    )?;
    eprintln!("written in {:?}", started.elapsed());
    for w in &written.warnings {
        eprintln!("package warning: {} {:?}", w.code, w.args);
    }
    for p in &written.paths {
        println!("{} ({} bytes)", p.display(), std::fs::metadata(p)?.len());
    }
    let glb_model = glb::Model::read(glb_path)?;
    for m in &glb_model.meshes {
        println!(
            "  mesh {}: {} triangles, {} submeshes, {} bones, {} shape keys",
            m.name,
            m.mesh.triangle_count(),
            m.mesh.submeshes.len(),
            m.mesh.bones.len(),
            m.mesh.blendshapes.len()
        );
    }
    for p in resonite::plan(&config) {
        println!(
            "  {}: {} menu items",
            p.file_name,
            resonite::toggles::menu_items(&config, &derived, p.variant)
        );
    }
    println!(
        "  {} textures, {} PhysBone chains",
        repacked.files.len(),
        config.physbones.chains.len()
    );
    Ok(())
}
