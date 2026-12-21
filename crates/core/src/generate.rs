//! The generation step: turns a derived project and its config into the output files (doc/generation.md,
//! generation; task 026).
//!
//! [`outputs`] lists what a run writes (before running it, so the UI can show the files and ask before replacing
//! existing ones); [`run`] does it:
//!
//! 1. the Blender export (FBX for Unity, GLB for Resonite; decimation, clones, UV discard), into the project cache
//! 2. texture repacking into the cache (`textures::repack`)
//! 3. Unity: the `.unitypackage` with the FBX and its `.meta`, the Poiyomi materials with their textures, and the
//!    Base / variant prefabs
//! 4. Resonite: one `.resonitepackage` per package of `resonite::plan`
//! 5. optionally (`textures.output.writeLooseFiles`) the exported model files and the repacked PNGs
//! 6. the cache files the run made are removed (the Painter export is kept: derive reuses it)
//!
//! Only the targets that are on get files. Every file is written through a temp file and a rename. An existing
//! file is only replaced when the request allows it ([`Request::replace`]); otherwise the run stops before writing
//! anything ([`GenerateError::WouldReplace`]).

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::config::{AvatarConfig, Platform};
use crate::derived::{DerivedData, ExportedMeshCount, MeshDecimation, Warning};
use crate::model::{ModelError, export};
use crate::resonite;
use crate::storage::fsutil;
use crate::textures::{assign, repack};
use crate::tools::RunOptions;
use crate::tools::blender::Blender;
use crate::unity::meta::{self, ModelImport};
use crate::unity::model_ids::{FbxObjects, unity_names};
use crate::unity::{AvatarPackage, UnityGuid, poiyomi, prefab};

/// The folder of a project's cache the run works in (removed at the end).
pub const WORK_FOLDER: &str = "generate";
/// The folder the loose PNG textures go to inside the output folder.
pub const LOOSE_TEXTURES_FOLDER: &str = "Textures";
/// The `.unitypackage` extension.
pub const UNITY_EXTENSION: &str = "unitypackage";

/// What a file is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputKind {
    /// The `.unitypackage` (model, textures, materials, prefabs).
    UnityPackage,
    /// A `.resonitepackage`: the base avatar (`None`) or a variant.
    ResonitePackage { variant: Option<String> },
    /// A loose model file (FBX / GLB) next to the packages.
    Model,
    /// A loose repacked PNG.
    Texture,
}

/// A file a run writes, relative to the output folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub path: PathBuf,
    pub kind: OutputKind,
}

/// A written file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// Absolute path.
    pub path: PathBuf,
    pub kind: OutputKind,
    /// Bytes.
    pub size: u64,
}

/// The files a run of `config` writes, in the order [`run`] writes them. The loose textures are the repacking
/// plan's files (a file none of whose sources can be read is left out by the run).
pub fn outputs(derived: &DerivedData, config: &AvatarConfig) -> Vec<Output> {
    let mut out = Vec::new();
    if config.targets.has(Platform::Unity) {
        out.push(Output {
            path: PathBuf::from(unity_package_name(config)),
            kind: OutputKind::UnityPackage,
        });
    }
    for p in resonite::plan(config) {
        out.push(Output {
            path: PathBuf::from(&p.file_name),
            kind: OutputKind::ResonitePackage {
                variant: p.variant.map(|v| v.name.clone()),
            },
        });
    }
    if config.textures.output.write_loose_files {
        for t in export::Target::for_config(config) {
            let file = export::file_path(Path::new(""), config, t);
            out.push(Output {
                path: file,
                kind: OutputKind::Model,
            });
        }
        let plan = repack::plan(derived, config);
        for f in &plan.files {
            out.push(Output {
                path: Path::new(LOOSE_TEXTURES_FOLDER).join(&f.file_name),
                kind: OutputKind::Texture,
            });
        }
    }
    out
}

/// The `.unitypackage`'s file name: the Base prefab's name.
pub fn unity_package_name(config: &AvatarConfig) -> String {
    format!("{}.{UNITY_EXTENSION}", prefab::base_name(config))
}

/// The files of [`outputs`] that already exist in `out_dir`.
pub fn existing(out_dir: &Path, outputs: &[Output]) -> Vec<PathBuf> {
    outputs
        .iter()
        .map(|o| out_dir.join(&o.path))
        .filter(|p| p.exists())
        .collect()
}

/// What to generate.
#[derive(Debug, Clone)]
pub struct Request<'a> {
    /// The model input (only read).
    pub model: &'a Path,
    /// `derived.json` as stored; must be derived from `model` as it is now.
    pub derived: &'a DerivedData,
    pub config: &'a AvatarConfig,
    /// The folder the user picked.
    pub out_dir: &'a Path,
    /// The project's cache folder.
    pub cache_dir: &'a Path,
    /// Blender from the settings; `None` = auto-detect.
    pub blender: Option<&'a Path>,
    /// Existing files in `out_dir` may be replaced (the user agreed).
    pub replace: bool,
    /// The time written into the Resonite records (`resonite::package::iso_time`).
    pub time: String,
}

/// The piece of work being done, for the progress display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    FindingBlender,
    /// The Blender export.
    Export,
    /// Repacking the textures.
    Textures,
    /// Building the `.unitypackage`.
    UnityPackage,
    /// Building the `.resonitepackage` files.
    ResonitePackages,
    /// Writing the loose model and texture files.
    LooseFiles,
    /// Removing the run's cache files.
    Cleaning,
}

/// What a run made.
#[derive(Debug, Clone, Default)]
pub struct Outcome {
    /// Every written file, in [`outputs`] order.
    pub files: Vec<Written>,
    /// Warnings of the export, repacking and the writers, each once.
    pub warnings: Vec<Warning>,
    /// For `derived.json`'s `decimation`.
    pub decimation: Vec<MeshDecimation>,
    /// For `derived.json`'s `exportedMeshes`.
    pub exported_meshes: Vec<ExportedMeshCount>,
}

/// Why a run stopped. Nothing in the output folder is half written: every file goes through a temp file.
#[derive(Debug, thiserror::Error)]
pub enum GenerateError {
    #[error("cancelled")]
    Cancelled,
    #[error("the project has no derived model")]
    NoModel,
    #[error("{0}")]
    Blender(#[from] crate::derive::DeriveError),
    #[error("export: {0}")]
    Export(#[from] ModelError),
    #[error("the export wrote no {0} file")]
    ExportMissing(&'static str),
    #[error("textures: {0}")]
    Repack(#[from] repack::RepackError),
    #[error("unity package: {0}")]
    Unity(String),
    #[error("resonite package: {0}")]
    Resonite(#[from] resonite::ResoniteError),
    /// Files exist that the request may not replace.
    #[error("would replace {} files", .0.len())]
    WouldReplace(Vec<PathBuf>),
    #[error("{}: {source}", path.display())]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
}

impl From<crate::unity::PackageError> for GenerateError {
    fn from(e: crate::unity::PackageError) -> Self {
        Self::Unity(e.to_string())
    }
}

impl From<poiyomi::MaterialError> for GenerateError {
    fn from(e: poiyomi::MaterialError) -> Self {
        Self::Unity(e.to_string())
    }
}

/// Runs the generation. `progress` gets a fraction (0-1) and the step; `cancel` stops it between steps and kills
/// a running Blender. The run's cache files are removed afterwards, also when it fails.
pub fn run(
    req: &Request<'_>,
    cancel: &Arc<AtomicBool>,
    progress: &mut dyn FnMut(f32, Step),
) -> Result<Outcome, GenerateError> {
    progress(0.0, Step::FindingBlender);
    let blender = crate::derive::find_blender(req.blender)?;
    let result = run_with(&blender, req, cancel, progress);
    progress(0.99, Step::Cleaning);
    clean_cache(req.cache_dir);
    result
}

/// [`run`] with a given Blender, without the cleanup.
pub fn run_with(
    blender: &Blender,
    req: &Request<'_>,
    cancel: &Arc<AtomicBool>,
    progress: &mut dyn FnMut(f32, Step),
) -> Result<Outcome, GenerateError> {
    let check = || {
        if cancel.load(Ordering::Relaxed) {
            Err(GenerateError::Cancelled)
        } else {
            Ok(())
        }
    };
    let config = req.config;
    let model = req.derived.model.as_ref().ok_or(GenerateError::NoModel)?;
    let planned = outputs(req.derived, config);
    if !req.replace {
        let exists = existing(req.out_dir, &planned);
        if !exists.is_empty() {
            return Err(GenerateError::WouldReplace(exists));
        }
    }
    let mut out = Outcome::default();
    let warn = |out: &mut Outcome, ws: &[Warning]| {
        for w in ws {
            if !out.warnings.contains(w) {
                out.warnings.push(w.clone());
            }
        }
    };

    // 1. the export
    check()?;
    progress(0.05, Step::Export);
    let work = req.cache_dir.join(WORK_FOLDER);
    let _ = fsutil::remove_dir_all(&work);
    let blender_work = work.join("blender");
    std::fs::create_dir_all(&blender_work).map_err(|source| GenerateError::Write {
        path: blender_work.clone(),
        source,
    })?;
    let targets = export::Target::for_config(config);
    let options = RunOptions {
        cancel: Some(cancel.clone()),
        ..Default::default()
    };
    let exported = export::export(
        blender,
        &export::Request {
            model: req.model,
            derived: model,
            config,
            out_dir: &export::export_dir(req.cache_dir),
            targets: &targets,
            additional: &req.derived.additional_models,
        },
        &blender_work,
        &options,
    )
    .map_err(|e| {
        if cancel.load(Ordering::Relaxed) {
            GenerateError::Cancelled
        } else {
            e.into()
        }
    })?;
    warn(&mut out, &exported.warnings);
    out.decimation = exported.decimation.clone();
    out.exported_meshes = exported
        .exported
        .meshes
        .iter()
        .map(|m| ExportedMeshCount {
            mesh: m.name.clone(),
            vertices: m.vertices,
            triangles: m.triangles,
        })
        .collect();

    // 2. textures
    check()?;
    progress(0.5, Step::Textures);
    let mut derived = req.derived.clone();
    assign::apply(&mut derived, &config.textures);
    derived.decimation = exported.decimation.clone();
    let plan = repack::plan(&derived, config);
    let repacked = repack::run(
        &plan,
        &repack::cache_dir(req.cache_dir),
        Some(cancel),
        &mut |f| progress(0.5 + 0.15 * f, Step::Textures),
    )
    .map_err(|e| match e {
        repack::RepackError::Cancelled => GenerateError::Cancelled,
        e => e.into(),
    })?;
    warn(&mut out, &repacked.warnings);
    // the menu's icons and colours (both platforms)
    warn(&mut out, &crate::menu::check(config));

    std::fs::create_dir_all(req.out_dir).map_err(|source| GenerateError::Write {
        path: req.out_dir.to_owned(),
        source,
    })?;

    // 3. Unity
    if config.targets.has(Platform::Unity) {
        check()?;
        progress(0.65, Step::UnityPackage);
        let fbx = &exported
            .file(export::Target::Unity)
            .ok_or(GenerateError::ExportMissing("FBX"))?
            .path;
        let (pkg, warnings) = unity_package(&derived, config, &exported, fbx, &repacked)?;
        warn(&mut out, &warnings);
        let path = req.out_dir.join(unity_package_name(config));
        let bytes = pkg.to_bytes()?;
        write_file(&path, &bytes)?;
        out.files.push(Written {
            size: bytes.len() as u64,
            path,
            kind: OutputKind::UnityPackage,
        });
    }

    // 4. Resonite
    if config.targets.has(Platform::Resonite) {
        check()?;
        progress(0.8, Step::ResonitePackages);
        let glb = &exported
            .file(export::Target::Resonite)
            .ok_or(GenerateError::ExportMissing("GLB"))?
            .path;
        let written = resonite::write_all(
            glb,
            config,
            resonite::Sources {
                derived: &derived,
                repack: &repacked,
            },
            req.out_dir,
            &req.time,
            Some(cancel),
        )
        .map_err(|e| match e {
            resonite::ResoniteError::Cancelled => GenerateError::Cancelled,
            e => e.into(),
        })?;
        warn(&mut out, &written.warnings);
        let plan = resonite::plan(config);
        for (path, p) in written.paths.into_iter().zip(plan) {
            out.files.push(Written {
                size: file_size(&path),
                path,
                kind: OutputKind::ResonitePackage {
                    variant: p.variant.map(|v| v.name.clone()),
                },
            });
        }
    }

    // 5. loose files
    if config.textures.output.write_loose_files {
        check()?;
        progress(0.95, Step::LooseFiles);
        for t in &targets {
            let Some(f) = exported.file(*t) else { continue };
            let path = export::file_path(req.out_dir, config, *t);
            copy_file(&f.path, &path)?;
            out.files.push(Written {
                size: file_size(&path),
                path,
                kind: OutputKind::Model,
            });
        }
        let dir = req.out_dir.join(LOOSE_TEXTURES_FOLDER);
        for f in &repacked.files {
            let path = dir.join(&f.file_name);
            copy_file(&f.path, &path)?;
            out.files.push(Written {
                size: file_size(&path),
                path,
                kind: OutputKind::Texture,
            });
        }
    }
    progress(0.98, Step::Cleaning);
    Ok(out)
}

/// The `.unitypackage` of `derived` (with the user's texture overrides applied) and the exported FBX.
pub fn unity_package(
    derived: &DerivedData,
    config: &AvatarConfig,
    exported: &export::Outcome,
    fbx: &Path,
    repacked: &repack::Repack,
) -> Result<(AvatarPackage, Vec<Warning>), GenerateError> {
    let model = derived.model.as_ref().ok_or(GenerateError::NoModel)?;
    let mut warnings = Vec::new();
    let guids: HashMap<String, UnityGuid> = derived
        .unity_project
        .iter()
        .flat_map(|p| &p.guids)
        .filter_map(|(path, g)| Some((path.clone(), g.parse().ok()?)))
        .collect();
    let mut pkg = AvatarPackage::new(&config.name).with_project_guids(guids);

    let stem = prefab::base_name(config);
    let (import, w) = ModelImport::for_model(model);
    warnings.extend(w);
    let objects = FbxObjects::new(&exported.exported, &unity_names(model, config));
    let mut import = import.with_name_table(&objects);
    if let Some(mut armature) = exported.exported.armature.clone() {
        if let Some(n) = objects.armature_name() {
            armature.name = n.to_owned();
        }
        import = import.with_rest_pose(&stem, &armature);
    }
    let bytes = std::fs::read(fbx).map_err(|source| GenerateError::Write {
        path: fbx.to_owned(),
        source,
    })?;
    let fbx_guid = pkg.add_asset(&format!("{stem}.fbx"), bytes, meta::model_meta(&import))?;

    let mats = poiyomi::add_to_package(&mut pkg, derived, config, repacked)?;
    warnings.extend(mats.warnings.iter().cloned());
    let quest = crate::unity::quest::add_to_package(&mut pkg, config, &mats)?;
    warnings.extend(quest.warnings.iter().cloned());
    let menu_icons = prefab::add_menu_icons(&mut pkg, config)?;
    let input = prefab::Input {
        derived,
        config,
        exported: &exported.exported,
        fbx_guid,
        materials: &mats.guids,
        quest_materials: &quest.guids,
        menu_icons: &menu_icons,
        clip_guids: &std::collections::BTreeMap::new(),
    };
    if let Some(made) = prefab::add_to_package(&mut pkg, &input)? {
        warnings.extend(made.warnings);
    }
    Ok((pkg, warnings))
}

fn file_size(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |m| m.len())
}

/// Writes `bytes` to `path` through a temp file next to it and a rename.
fn write_file(path: &Path, bytes: &[u8]) -> Result<(), GenerateError> {
    let err = |p: &Path| {
        let p = p.to_owned();
        move |source| GenerateError::Write { path: p, source }
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(err(parent))?;
    }
    let tmp = tmp_path(path);
    let mut f = std::fs::File::create(&tmp).map_err(err(&tmp))?;
    f.write_all(bytes).map_err(err(&tmp))?;
    f.sync_all().map_err(err(&tmp))?;
    drop(f);
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        GenerateError::Write {
            path: path.to_owned(),
            source: e,
        }
    })
}

/// Copies `from` to `to` through a temp file next to `to` and a rename.
fn copy_file(from: &Path, to: &Path) -> Result<(), GenerateError> {
    let err = |p: &Path| {
        let p = p.to_owned();
        move |source| GenerateError::Write { path: p, source }
    };
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(err(parent))?;
    }
    let tmp = tmp_path(to);
    std::fs::copy(from, &tmp).map_err(err(&tmp))?;
    std::fs::rename(&tmp, to).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        GenerateError::Write {
            path: to.to_owned(),
            source: e,
        }
    })
}

fn tmp_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".tmp");
    PathBuf::from(s)
}

/// Removes what a run leaves in the project cache: its work folder, the export files and the repacked textures.
/// The Painter export stays (derive reuses it while the `.spp` is unchanged, doc/storage.md).
pub fn clean_cache(cache_dir: &Path) {
    for dir in [
        cache_dir.join(WORK_FOLDER),
        export::export_dir(cache_dir),
        repack::cache_dir(cache_dir),
    ] {
        let _ = fsutil::remove_dir_all(&dir);
    }
}
