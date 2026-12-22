//! Every integration test of avipack-core in one test binary (task 133): one link instead of one per file, so a
//! change to the crate rebuilds the tests faster. Each file under `tests/` is a module; run one with
//! `cargo test -p avipack-core --test integration <file>::` (add a test name to narrow it down).

mod resonite;
mod unity_reference;

#[path = "blender_additional.rs"]
mod blender_additional;
#[path = "blender_collections.rs"]
mod blender_collections;
#[path = "blender_decimate.rs"]
mod blender_decimate;
#[path = "blender_derive.rs"]
mod blender_derive;
#[path = "blender_export.rs"]
mod blender_export;
#[path = "blender_runner.rs"]
mod blender_runner;
#[path = "blender_uv_discard.rs"]
mod blender_uv_discard;
#[path = "derive_reuse.rs"]
mod derive_reuse;
#[path = "generate.rs"]
mod generate;
#[path = "model.rs"]
mod model;
#[path = "painter_export.rs"]
mod painter_export;
#[path = "painter_session.rs"]
mod painter_session;
#[path = "performance_reference.rs"]
mod performance_reference;
#[path = "resonite_assets.rs"]
mod resonite_assets;
#[path = "resonite_avatar.rs"]
mod resonite_avatar;
#[path = "resonite_blender.rs"]
mod resonite_blender;
#[path = "resonite_check.rs"]
mod resonite_check;
#[path = "resonite_reference.rs"]
mod resonite_reference;
#[path = "resonite_stand_in.rs"]
mod resonite_stand_in;
#[path = "resonite_writer.rs"]
mod resonite_writer;
#[path = "unity2022_import.rs"]
mod unity2022_import;
#[path = "unity2022_reference.rs"]
mod unity2022_reference;
#[path = "unity6_reference.rs"]
mod unity6_reference;
#[path = "unity_project.rs"]
mod unity_project;
