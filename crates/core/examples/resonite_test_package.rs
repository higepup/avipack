//! Dev tool: builds `.resonitepackage` files from a model for the in-Resonite check (task 022).
//!
//! ```text
//! cargo run -p avipack-core --example resonite_test_package -- <model> <out dir> [--name <avatar>]
//! ```
//!
//! Derives the model and exports its Resonite GLB like the app (005 / 006, in a temp folder; the model is only
//! read), fills the config from the default rules (014) and writes the packages (022) into `<out dir>`. Prints
//! each package with its meshes, shape keys and bones. Needs Blender 5.x (`AVIPACK_BLENDER` to pick one).

use std::path::PathBuf;

use avipack_core::derived::DerivedData;
use avipack_core::model::{self, export};
use avipack_core::resonite::{self, glb};
use avipack_core::tools::blender::Blender;
use avipack_core::tools::{RunOptions, SearchEnv, Support, Tool, discover};

type Error = Box<dyn std::error::Error>;

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Error> {
    let mut args = std::env::args().skip(1);
    let (mut input, mut out, mut name) = (None, None, None);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--name" => name = Some(args.next().ok_or("--name needs a value")?),
            _ if input.is_none() => input = Some(PathBuf::from(a)),
            _ if out.is_none() => out = Some(PathBuf::from(a)),
            _ => return Err(format!("unexpected argument {a}").into()),
        }
    }
    let input = input.ok_or("usage: resonite_test_package <model> <out dir> [--name <avatar>]")?;
    let out = out.ok_or("missing <out dir>")?;
    let name = name.unwrap_or_else(|| {
        input
            .file_stem()
            .map_or("Avatar".into(), |s| s.to_string_lossy().into_owned())
    });

    let override_path = std::env::var_os("AVIPACK_BLENDER").map(PathBuf::from);
    let exe = discover::discover(
        Tool::Blender,
        &SearchEnv::current(),
        override_path.as_deref(),
    )
    .chosen()
    .filter(|i| i.support == Support::Supported)
    .map(|i| i.exe.clone())
    .ok_or("no Blender 5.x found")?;
    let blender = Blender::new(exe);
    let tmp = tempfile::tempdir()?;
    let options = RunOptions::default();

    let derive_dir = tmp.path().join("derive");
    std::fs::create_dir_all(&derive_dir)?;
    let derived_model = model::derive(&blender, &input, &derive_dir, &options)?.model;
    let derived = DerivedData {
        model: Some(derived_model.clone()),
        ..DerivedData::default()
    };
    let config = avipack_core::rules::defaults(&name, &derived).config;

    let cache = tmp.path().join("cache");
    let work = cache.join("work");
    std::fs::create_dir_all(&work)?;
    let out_dir = export::export_dir(&cache);
    let outcome = export::export(
        &blender,
        &export::Request {
            model: &input,
            derived: &derived_model,
            config: &config,
            out_dir: &out_dir,
            targets: &[export::Target::Resonite],
        },
        &work,
        &options,
    )?;
    for w in &outcome.warnings {
        eprintln!("export warning: {} {:?}", w.code, w.args);
    }
    let glb_path = &outcome
        .file(export::Target::Resonite)
        .ok_or("no GLB written")?
        .path;
    let started = std::time::Instant::now();
    let time = resonite::package::iso_time(std::time::SystemTime::now());
    let written = resonite::write_all(glb_path, &config, &out, &time)?;
    eprintln!("written in {:?}", started.elapsed());

    // where the time goes (doc/resonite_package.md, writer: templates or code)
    let t = std::time::Instant::now();
    let model = glb::Model::read(glb_path)?;
    let read = t.elapsed();
    let t = std::time::Instant::now();
    let meshes: usize = model
        .meshes
        .iter()
        .map(|m| resonite::meshx::encode(&m.mesh).len())
        .sum();
    let encode = t.elapsed();
    let planned = resonite::plan(&config);
    let t = std::time::Instant::now();
    let built = resonite::build(
        &model,
        &config,
        &planned[0],
        &mut resonite::PlaceholderMaterials,
    );
    let build = t.elapsed();
    let t = std::time::Instant::now();
    let bson = resonite::bson::encode(&built.builder.tree.to_doc()).len();
    let tree = t.elapsed();
    let t = std::time::Instant::now();
    let main = resonite::package::data_tree(&built.builder.tree).len();
    let tree_brotli = t.elapsed();
    let reference = include_str!("../tests/fixtures/resonite/avipack-references.dump.txt");
    let reference = &reference[..reference.find("\n# MeshX").unwrap_or(reference.len())];
    let t = std::time::Instant::now();
    let parsed: serde_json::Value = serde_json::from_str(reference)?;
    let template = t.elapsed();
    drop(parsed);
    eprintln!(
        "GLB read {read:?}; MeshX encode {encode:?} ({meshes} bytes); build (incl. MeshX) {build:?}; \
         tree to BSON {tree:?} ({bson} bytes); tree to BSON + Brotli {tree_brotli:?} ({main} bytes); \
         parsing the reference tree as a template {template:?} ({} bytes)",
        reference.len()
    );
    for p in &written {
        println!("{} ({} bytes)", p.display(), std::fs::metadata(p)?.len());
    }
    for m in &model.meshes {
        println!(
            "  mesh {}: {} vertices, {} triangles, {} submeshes, {} bones, {} shape keys",
            m.name,
            m.mesh.vertex_count(),
            m.mesh.triangle_count(),
            m.mesh.submeshes.len(),
            m.mesh.bones.len(),
            m.mesh.blendshapes.len()
        );
    }
    Ok(())
}
