//! The derive step: reads every input and builds `derived.json` and `inputs.json` (doc/generation.md,
//! doc/storage.md).
//!
//! - model (required): through headless Blender ([`crate::model`]), which also writes the material preview
//!   ([`crate::model::wireframe`], `<cache>/preview/<hash>.wire`); skipped when its hash is unchanged, the previous
//!   `derived.json` has its data and its preview file is still there, in which case the earlier model data and `warn-blender-*` warnings are
//!   kept (the "open in Blender" check runs again)
//! - `.spp` files: exported in the app's own Painter instance ([`crate::painter::export`], one session for all of
//!   them); skipped when the project's hash is unchanged and every map of its earlier export is still in the
//!   cache, in which case the earlier texture sets and their warnings are kept. Painter problems (not installed,
//!   port taken by the user's Painter, a failed export) become error warnings on that `.spp`, so the rest is
//!   still derived
//! - texture files and folders: [`crate::textures::ingest`]; skipped when the same files and folders are given
//!   and none changed, in which case the earlier loose texture sets, files and `warn-texture-*` warnings are kept
//! - Unity project folder (optional): [`crate::unity::project::read`]; its `inputs.json` hash is
//!   [`crate::unity::project::fingerprint`] (only what the reader reads, not `Library/`, `Temp/` or binary
//!   assets); skipped when that is unchanged, keeping the earlier data and `warn-unity-*` warnings. Not read at
//!   all (not hashed, no notice) when the project is not built for Unity ([`Request::targets`]): its
//!   `inputs.json` record is kept as it was, so it is read again once Unity is turned back on
//! - earlier results are only reused from a `derived.json` written by this app version
//! - additional models (task 043): each read by Blender like the model (skipped when unchanged, keeping its data
//!   and warnings), then merged into the model ([`crate::model::additional::merge`], every run: the user's mode
//!   and bone are inputs too). One that can't be read is an error warning, the rest is still derived
//! - then texture assignment ([`crate::textures::assign`]): roles of raw Painter channels, and which textures feed
//!   each material (automatic, without the user's overrides); recomputed on every run
//!
//! Runs on the caller's thread; the UI calls it from a job thread and passes its cancel flag and a progress
//! callback. The Blender work folder is `<cache>/derive`, emptied before the run and removed after it. Painter
//! works in `<cache>/painter/session` (removed after the run) and exports to `<cache>/painter/export/<key>`, one
//! folder per `.spp` (key from its path), kept as long as the cache: later steps read the maps from there.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::config::{Platform, Targets};
use crate::derived::{AdditionalModel, AttachMode};
use crate::derived::{DerivedData, Severity, Subject, TextureSet, TextureSetSource, Warning};
use crate::model::additional;
use crate::model::collections;
use crate::model::{self, ModelError};
use crate::painter;
use crate::storage::{
    self, AdditionalModelInput, CollectionPicks, InputRecord, Inputs, StorageError,
};
use crate::tools::blender::Blender;
use crate::tools::painter_session::{self, PainterLaunch, PainterSession};
use crate::tools::{RunOptions, SearchEnv, Support, Tool, ToolError, discover};

/// The app version written into `derived.json` (see [`DerivedData::app_version`]).
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Warnings of the Unity project reader start with this.
const UNITY_WARNING_PREFIX: &str = "warn-unity-";

/// Notice when no Unity project is given.
pub const WARN_NO_UNITY_PROJECT: &str = "warn-no-unity-project";
/// The Unity project folder could not be read at all.
pub const WARN_UNITY_PROJECT_UNREADABLE: &str = "warn-unity-project-unreadable";

/// What to derive.
#[derive(Debug, Clone, Default)]
pub struct Request {
    /// The model file (required).
    pub model: Option<PathBuf>,
    /// The model's collections the user picked or left out (task 071; `.blend` only).
    pub model_collections: CollectionPicks,
    /// Additional models (task 043), in the user's order.
    pub additional_models: Vec<AdditionalRequest>,
    /// Texture files, folders and `.spp` files.
    pub textures: Vec<PathBuf>,
    /// Unity project folder.
    pub unity_project: Option<PathBuf>,
    /// The platforms the project is built for: without Unity, the Unity project is not read.
    pub targets: Targets,
    /// The avatar's name, to find it in the Unity project (the project's display name).
    pub avatar_name: String,
    /// `inputs.json` from the last derive.
    pub previous_inputs: Inputs,
    /// `derived.json` from the last derive, if any.
    pub previous: Option<DerivedData>,
    /// Blender from the settings; `None` = auto-detect.
    pub blender: Option<PathBuf>,
    /// Painter from the settings; `None` = auto-detect.
    pub painter: Option<PathBuf>,
    /// A ready Painter launch (tests use a stand-in); overrides `painter`.
    pub painter_launch: Option<PainterLaunch>,
    /// The setting "never launch Painter": `.spp` files that would need a Painter run are skipped (info
    /// warning); an unchanged one whose earlier export is still cached is used as before.
    pub never_launch_painter: bool,
    /// Asked once, right before Painter would be started, with the `.spp` files it would export; `false` skips
    /// them for this run (info warning). None = start without asking.
    pub confirm_painter: Option<PainterConfirm>,
    /// The project's cache folder.
    pub cache_dir: PathBuf,
    /// Read only these inputs (task 060): each is read even when its file is unchanged; every other input keeps
    /// its earlier result and its earlier `inputs.json` record (old hash, so a later read still sees a change),
    /// unless it has no earlier result to keep ([`WARN_READ_TOO`]). A loose texture file or folder reads all of
    /// them (ingest groups across them). None = read whatever changed.
    pub only: Option<Vec<PathBuf>>,
}

/// An additional model to read and merge (task 043).
#[derive(Debug, Clone, Default)]
pub struct AdditionalRequest {
    pub path: PathBuf,
    /// The user's mode and bone (kept in its `inputs.json` record).
    pub settings: AdditionalModelInput,
    /// Its collections the user picked or left out (task 071; `.blend` only).
    pub collections: CollectionPicks,
}

/// The question asked before Painter opens (see [`Request::confirm_painter`]). It runs on the derive thread
/// and may block until the user answers; it should return `false` when the run is cancelled meanwhile.
#[derive(Clone)]
pub struct PainterConfirm(pub Arc<ConfirmFn>);

/// Gets the `.spp` files Painter would export; `true` = go on.
pub type ConfirmFn = dyn Fn(&[PathBuf]) -> bool + Send + Sync;

impl std::fmt::Debug for PainterConfirm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PainterConfirm")
    }
}

/// Which file of how many a step is at, for the progress display: `n` counts from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Count {
    pub n: usize,
    pub total: usize,
}

impl Count {
    /// The `i`th (from 0) of `total`.
    pub fn of(i: usize, total: usize) -> Self {
        Self { n: i + 1, total }
    }
}

/// The piece of work being done, for the progress display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Hashing an input (of all inputs).
    Hashing(PathBuf, Count),
    /// Looking for Blender.
    FindingBlender,
    /// Reading a model in Blender (of the main and additional models).
    Model(PathBuf, Count),
    /// A model is unchanged; its earlier data is kept.
    ModelUnchanged(PathBuf, Count),
    /// Looking for Substance 3D Painter.
    FindingPainter,
    /// Exporting a Painter project's textures (of the projects exported).
    Painter(PathBuf, Count),
    /// Reading texture inputs.
    Textures,
    /// A texture file has been read (of the image files found in the texture inputs).
    Texture(PathBuf, Count),
    /// Reading the Unity project.
    UnityProject(PathBuf),
    /// The Unity project is unchanged; its earlier data is kept.
    UnityProjectUnchanged(PathBuf),
    /// Matching textures to materials.
    Assigning,
}

/// The result: what goes into `derived.json` and `inputs.json`.
#[derive(Debug, Clone)]
pub struct Outcome {
    pub derived: DerivedData,
    pub inputs: Inputs,
    /// The model was read again (false: unchanged, earlier data kept).
    pub model_read: bool,
}

/// Why the derive step stopped.
#[derive(Debug, thiserror::Error)]
pub enum DeriveError {
    #[error("no model file given")]
    NoModel,
    #[error("cancelled")]
    Cancelled,
    #[error("{}: {source}", path.display())]
    Input { path: PathBuf, source: StorageError },
    #[error("no Blender found")]
    NoBlender,
    #[error("Blender {version} at {} is not supported (Blender 5.x is)", exe.display())]
    UnsupportedBlender { exe: PathBuf, version: String },
    #[error("{}: {source}", path.display())]
    Model { path: PathBuf, source: ModelError },
    #[error("{0}")]
    Storage(#[from] StorageError),
}

/// Runs the derive step. `progress` gets a fraction (0-1) and the step; `cancel` stops it between steps and kills
/// a running Blender.
pub fn run(
    req: &Request,
    cancel: &Arc<AtomicBool>,
    progress: &mut dyn FnMut(f32, Step),
) -> Result<Outcome, DeriveError> {
    let check = || {
        if cancel.load(Ordering::Relaxed) {
            Err(DeriveError::Cancelled)
        } else {
            Ok(())
        }
    };
    let model_path = req.model.clone().ok_or(DeriveError::NoModel)?;
    // The Unity project only matters for Unity.
    let unity_project = req
        .unity_project
        .as_ref()
        .filter(|_| req.targets.has(Platform::Unity));
    let paths: Vec<&PathBuf> = std::iter::once(&model_path)
        .chain(req.additional_models.iter().map(|a| &a.path))
        .chain(&req.textures)
        .chain(unity_project)
        .collect();
    // Earlier results, if this app version made them.
    let previous = req
        .previous
        .as_ref()
        .filter(|prev| prev.app_version == APP_VERSION);
    let model_kind = model::kind_of(&model_path);
    let (spp, files): (Vec<&PathBuf>, Vec<&PathBuf>) =
        req.textures.iter().partition(|p| p.is_file() && is_spp(p));
    let plan = read_plan(req, previous, &model_path, unity_project, &spp, &files);
    // What the reuse checks compare with: a forced input has no earlier record, so it is read.
    let mut before = req.previous_inputs.clone();
    for path in &plan.forced {
        before.remove(path);
    }

    // Hash first: the hashes decide which inputs are read again. A kept input keeps its earlier record.
    let mut inputs = Inputs::default();
    let hash_share = 0.1 / paths.len() as f32;
    for (i, path) in paths.iter().enumerate() {
        check()?;
        let kept = plan
            .kept
            .contains(&absolute(path))
            .then(|| req.previous_inputs.get(path).cloned())
            .flatten();
        if let Some(mut record) = kept {
            record.additional_model = req
                .additional_models
                .iter()
                .find(|a| a.path == **path)
                .map(|a| a.settings.clone());
            record.collections = req.picks(path).clone();
            inputs.upsert(record);
            continue;
        }
        progress(
            i as f32 * hash_share,
            Step::Hashing((*path).clone(), Count::of(i, paths.len())),
        );
        let record = if unity_project == Some(*path) {
            unity_record(path, &req.avatar_name)
        } else {
            InputRecord::from_path(path)
        };
        let mut record = record.map_err(|source| DeriveError::Input {
            path: (*path).clone(),
            source,
        })?;
        record.additional_model = req
            .additional_models
            .iter()
            .find(|a| a.path == **path)
            .map(|a| a.settings.clone());
        record.collections = req.picks(path).clone();
        inputs.upsert(record);
    }
    // A Unity project that is not read keeps its earlier record (hash included), so the input stays listed.
    if let Some(root) = req
        .unity_project
        .as_ref()
        .filter(|_| unity_project.is_none())
    {
        inputs.upsert(unread_record(&req.previous_inputs, root));
    }
    check()?;

    let mut derived = DerivedData {
        app_version: APP_VERSION.to_owned(),
        ..DerivedData::default()
    };
    // Inputs read although only others were asked for: nothing earlier to keep.
    derived.warnings.extend(
        plan.too
            .iter()
            .map(|p| file_warning(Severity::Info, WARN_READ_TOO, p)),
    );
    let mut blender = LazyBlender::default();
    let model_preview = preview_path(req, &inputs, &model_path);
    let reuse = previous.and_then(|prev| {
        let unchanged = match (inputs.get(&model_path), before.get(&model_path)) {
            (Some(now), Some(before)) => now.hash == before.hash && now.kind == before.kind,
            _ => false,
        };
        // The material preview's file is part of the result: gone (cache cleared) = read again.
        // An older format's file (no surfaces, task 051) too.
        let unchanged = unchanged
            && model_preview
                .as_ref()
                .is_some_and(|p| model::wireframe::is_current(p));
        // the main model alone (the merged one holds the additional models too)
        let model = prev.main_model.as_ref().or(prev.model.as_ref())?;
        // read with other collections than picked now: read again (task 071)
        let unchanged =
            unchanged && collections::same_picks(&model.collections, &req.model_collections);
        // read before the GLB's shape was derived (task 134): read again
        let unchanged = unchanged && model.glb.is_some();
        (unchanged && Some(model.kind) == model_kind).then(|| (model.clone(), prev))
    });
    let model_read = reuse.is_none();
    // the main model is the first of the models
    let models = Count::of(0, req.additional_models.len() + 1);
    match reuse {
        Some((model_data, prev)) => {
            progress(0.1, Step::ModelUnchanged(model_path.clone(), models));
            derived.model = Some(model_data);
            derived.warnings.extend(
                prev.warnings
                    .iter()
                    .filter(|w| {
                        w.code.starts_with(model::WARNING_PREFIX)
                            && w.code != model::WARN_FILE_OPEN
                            && !w.args.contains_key(ADDITIONAL_ARG)
                    })
                    .cloned(),
            );
            if model_kind == Some(crate::derived::ModelKind::Blend)
                && model::open_in_blender(&model_path)
            {
                derived
                    .warnings
                    .insert(0, model::file_open_warning(&model_path));
            }
        }
        None => {
            progress(0.1, Step::FindingBlender);
            let blender = blender.get_or_init(req)?;
            check()?;
            progress(0.15, Step::Model(model_path.clone(), models));
            let work = req.cache_dir.join("derive");
            storage::fsutil::clear_dir(&work)?;
            std::fs::create_dir_all(&work).map_err(|e| StorageError::io(&work, e))?;
            let options = RunOptions {
                cancel: Some(cancel.clone()),
                ..RunOptions::default()
            };
            let result = model::derive_with_preview(
                &blender,
                &model_path,
                &work,
                &options,
                model_preview.as_deref(),
                &req.model_collections,
            );
            match result {
                Ok(m) => {
                    let _ = storage::fsutil::remove_dir_all(&work);
                    derived.model = Some(m.model);
                    derived.warnings.extend(m.warnings);
                }
                Err(ModelError::Tool(ToolError::Cancelled { .. })) => {
                    return Err(DeriveError::Cancelled);
                }
                // The work folder is kept on failure (args, script, result) for the error report.
                Err(source) => {
                    return Err(DeriveError::Model {
                        path: model_path,
                        source,
                    });
                }
            }
        }
    }
    check()?;
    if !req.additional_models.is_empty() {
        additional_models(
            req,
            (&inputs, &before),
            previous,
            &mut blender,
            cancel,
            progress,
            &mut derived,
        )?;
    }
    check()?;

    if !spp.is_empty() {
        painter_textures(
            req,
            (&inputs, &before),
            &spp,
            cancel,
            progress,
            &mut derived,
        )?;
    }
    check()?;

    progress(0.88, Step::Textures);
    if !files.is_empty() {
        match previous.filter(|_| files_unchanged(req, (&inputs, &before), &files)) {
            Some(prev) => {
                derived.texture_sets.extend(
                    prev.texture_sets
                        .iter()
                        .filter(|s| matches!(s.source, TextureSetSource::Files))
                        .cloned(),
                );
                derived
                    .texture_files
                    .extend(prev.texture_files.iter().cloned());
                derived.warnings.extend(
                    prev.warnings
                        .iter()
                        .filter(|w| is_ingest_warning(w))
                        .cloned(),
                );
            }
            None => {
                let ingest = crate::textures::ingest::ingest_with(&files, &mut |i, total, path| {
                    progress(
                        0.88 + 0.02 * i as f32 / total as f32,
                        Step::Texture(path.to_path_buf(), Count::of(i, total)),
                    );
                });
                derived.texture_sets.extend(ingest.texture_sets);
                derived.texture_files.extend(ingest.texture_files);
                derived.warnings.extend(ingest.warnings);
            }
        }
    }
    check()?;

    let unity_reuse = unity_project.and_then(|root| {
        let prev = previous?;
        let data = prev.unity_project.as_ref()?;
        same_hash(&inputs, &before, root).then_some((data, prev))
    });
    match (unity_project, unity_reuse) {
        (Some(root), Some((data, prev))) => {
            progress(0.9, Step::UnityProjectUnchanged(root.clone()));
            derived.unity_project = Some(data.clone());
            derived.warnings.extend(
                prev.warnings
                    .iter()
                    .filter(|w| w.code.starts_with(UNITY_WARNING_PREFIX))
                    .cloned(),
            );
        }
        (Some(root), None) => {
            progress(0.9, Step::UnityProject(root.clone()));
            match crate::unity::project::read(root, &req.avatar_name) {
                Ok((data, warnings)) => {
                    derived.unity_project = Some(data);
                    derived.warnings.extend(warnings);
                }
                Err(e) => {
                    let mut w = file_warning(Severity::Error, WARN_UNITY_PROJECT_UNREADABLE, root);
                    w.args.insert("detail".into(), e.to_string());
                    derived.warnings.push(w);
                }
            }
        }
        (None, _) if req.targets.has(Platform::Unity) => derived.warnings.push(Warning {
            severity: Severity::Info,
            code: WARN_NO_UNITY_PROJECT.into(),
            args: Default::default(),
            subject: None,
        }),
        (None, _) => {}
    }
    check()?;

    // Texture assignment last: it needs the model, every texture and the Unity project's materials. Stored without
    // the user's overrides; the UI and the generation apply those (textures::assign::apply).
    progress(0.98, Step::Assigning);
    let channel_warnings =
        crate::textures::assign::resolve_channel_roles(&mut derived.texture_sets);
    derived.warnings.extend(channel_warnings);
    crate::textures::drop_height_maps(&mut derived);
    crate::textures::assign::apply(&mut derived, &Default::default());
    // Picks of collections the models no longer have (task 071).
    drop_gone_collections(&mut inputs, &model_path, &mut derived);
    // Material previews of models that are no longer inputs (or changed since).
    model::wireframe::prune(&req.cache_dir, &inputs);
    Ok(Outcome {
        derived,
        inputs,
        model_read,
    })
}

/// The argument that marks a warning of an additional model's Blender read (its file name), so an unchanged main
/// model's warnings are told apart.
pub const ADDITIONAL_ARG: &str = "additionalModel";
/// An additional model could not be read in Blender.
pub const WARN_ADDITIONAL_UNREADABLE: &str = "warn-additional-unreadable";
/// Only other inputs were to be read ([`Request::only`]), but this one had no earlier result to keep (never read,
/// its cache cleared, or read by another app version), so it was read too.
pub const WARN_READ_TOO: &str = "warn-read-too";

/// The user picked or left out collections that the model no longer has (task 071): the picks are dropped.
pub const WARN_COLLECTIONS_GONE: &str = "warn-collections-gone";

impl Request {
    /// The collection picks of the model input `path` (the main model or an additional one); none for the others.
    fn picks(&self, path: &Path) -> &CollectionPicks {
        static NONE: CollectionPicks = CollectionPicks::new();
        if self.model.as_deref() == Some(path) {
            return &self.model_collections;
        }
        self.additional_models
            .iter()
            .find(|a| a.path == path)
            .map_or(&NONE, |a| &a.collections)
    }
}

/// Drops the picks of collections the models read no longer have, with an info message per model. A model that was
/// not read (an additional model Blender could not read) keeps its picks.
fn drop_gone_collections(inputs: &mut Inputs, model_path: &Path, derived: &mut DerivedData) {
    let main = derived.main_model.as_ref().or(derived.model.as_ref());
    let mut trees: Vec<(PathBuf, &[crate::derived::ModelCollection])> = Vec::new();
    if let Some(m) = main {
        trees.push((absolute(model_path), &m.collections));
    }
    for m in &derived.additional_models {
        trees.push((absolute(Path::new(&m.path)), &m.data.collections));
    }
    let mut warnings = Vec::new();
    for (path, tree) in trees {
        let Some(record) = inputs.inputs.iter_mut().find(|r| r.path == path) else {
            continue;
        };
        let gone = collections::drop_gone(&mut record.collections, tree);
        if !gone.is_empty() {
            let mut w = file_warning(Severity::Info, WARN_COLLECTIONS_GONE, &path);
            w.args.insert("names".into(), gone.join(", "));
            warnings.push(w);
        }
    }
    derived.warnings.extend(warnings);
}

/// Where the material preview of the model input `path` goes ([`model::wireframe::file_path`], by its hash).
fn preview_path(req: &Request, inputs: &Inputs, path: &Path) -> Option<PathBuf> {
    inputs
        .get(path)
        .map(|r| model::wireframe::file_path(&req.cache_dir, &r.hash))
}

/// Blender, looked for once and only when a model has to be read.
#[derive(Default)]
struct LazyBlender(Option<Blender>);

impl LazyBlender {
    fn get_or_init(&mut self, req: &Request) -> Result<Blender, DeriveError> {
        if let Some(b) = &self.0 {
            return Ok(b.clone());
        }
        let b = find_blender(req.blender.as_deref())?;
        self.0 = Some(b.clone());
        Ok(b)
    }
}

/// Reads every additional model (or keeps an unchanged one's earlier data) and merges them into `derived.model`.
fn additional_models(
    req: &Request,
    (inputs, before): (&Inputs, &Inputs),
    previous: Option<&DerivedData>,
    blender: &mut LazyBlender,
    cancel: &Arc<AtomicBool>,
    progress: &mut dyn FnMut(f32, Step),
    derived: &mut DerivedData,
) -> Result<(), DeriveError> {
    let mut models = Vec::new();
    let share = 0.6 / req.additional_models.len() as f32;
    for (i, add) in req.additional_models.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(DeriveError::Cancelled);
        }
        let path = std::path::absolute(&add.path).unwrap_or_else(|_| add.path.clone());
        let path_text = path.to_string_lossy().into_owned();
        let kind = model::kind_of(&path);
        let preview = preview_path(req, inputs, &path);
        let earlier = previous
            .filter(|_| same_hash(inputs, before, &path))
            .filter(|_| {
                preview
                    .as_ref()
                    .is_some_and(|p| model::wireframe::is_current(p))
            })
            .and_then(|prev| {
                prev.additional_models.iter().find(|m| {
                    m.path == path_text
                        && Some(m.data.kind) == kind
                        && collections::same_picks(&m.data.collections, &add.collections)
                        && m.data.glb.is_some()
                })
            });
        let fraction = 0.15 + i as f32 * share;
        // the main model is the first
        let count = Count::of(i + 1, req.additional_models.len() + 1);
        let (data, scene, mut warnings) = match earlier {
            Some(m) => {
                progress(fraction, Step::ModelUnchanged(path.clone(), count));
                (m.data.clone(), m.scene.clone(), m.warnings.clone())
            }
            None => {
                let b = blender.get_or_init(req)?;
                progress(fraction, Step::Model(path.clone(), count));
                let work = req.cache_dir.join("derive");
                storage::fsutil::clear_dir(&work)?;
                std::fs::create_dir_all(&work).map_err(|e| StorageError::io(&work, e))?;
                let options = RunOptions {
                    cancel: Some(cancel.clone()),
                    ..RunOptions::default()
                };
                let picks = &add.collections;
                match model::derive_with_preview(
                    &b,
                    &path,
                    &work,
                    &options,
                    preview.as_deref(),
                    picks,
                ) {
                    Ok(m) => {
                        let _ = storage::fsutil::remove_dir_all(&work);
                        (m.model, m.scene, m.warnings)
                    }
                    Err(ModelError::Tool(ToolError::Cancelled { .. })) => {
                        return Err(DeriveError::Cancelled);
                    }
                    Err(e) => {
                        let mut w =
                            file_warning(Severity::Error, WARN_ADDITIONAL_UNREADABLE, &path);
                        w.args.insert("detail".into(), e.to_string());
                        derived.warnings.push(w);
                        continue;
                    }
                }
            }
        };
        // The "open in Blender" check runs every time; a parented piece needs no armature of its own.
        warnings.retain(|w| {
            w.code != model::WARN_FILE_OPEN
                && !(add.settings.mode == AttachMode::Parented && w.code == model::WARN_NO_ARMATURE)
        });
        let name = additional::label(&path_text);
        for w in &mut warnings {
            w.args.insert(ADDITIONAL_ARG.to_owned(), name.clone());
        }
        let stored = warnings.clone();
        if kind == Some(crate::derived::ModelKind::Blend) && model::open_in_blender(&path) {
            let mut w = model::file_open_warning(&path);
            w.args.insert(ADDITIONAL_ARG.to_owned(), name.clone());
            warnings.insert(0, w);
        }
        derived.warnings.extend(warnings);
        models.push(AdditionalModel {
            path: path_text,
            mode: add.settings.mode,
            bone: add.settings.bone.clone(),
            attached_to: None,
            offset: add.settings.offset,
            scene,
            data,
            warnings: stored,
            meshes: Default::default(),
            materials: Default::default(),
            bones: Default::default(),
            added_bones: Vec::new(),
            humanoid_bones: Default::default(),
            placed_bones: Default::default(),
        });
    }
    let Some(main) = derived.model.take() else {
        return Ok(());
    };
    if models.is_empty() {
        derived.model = Some(main);
        return Ok(());
    }
    let (merged, warnings) = additional::merge(&main, &mut models);
    derived.warnings.extend(warnings);
    derived.model = Some(merged);
    derived.main_model = Some(main);
    derived.additional_models = models;
    Ok(())
}

/// The Blender to use: the one from the settings, else the newest supported install.
pub fn find_blender(override_path: Option<&Path>) -> Result<Blender, DeriveError> {
    let found = discover::discover(Tool::Blender, &SearchEnv::current(), override_path);
    let install = found.chosen().ok_or(DeriveError::NoBlender)?;
    if install.support == Support::Unsupported {
        return Err(DeriveError::UnsupportedBlender {
            exe: install.exe.clone(),
            version: install
                .version
                .map_or_else(|| "?".to_owned(), |v| v.to_string()),
        });
    }
    Ok(Blender::new(&install.exe))
}

/// Exports every `.spp` (or keeps an unchanged one's earlier export) into `derived`.
fn painter_textures(
    req: &Request,
    (inputs, before): (&Inputs, &Inputs),
    spps: &[&PathBuf],
    cancel: &Arc<AtomicBool>,
    progress: &mut dyn FnMut(f32, Step),
    derived: &mut DerivedData,
) -> Result<(), DeriveError> {
    progress(0.8, Step::FindingPainter);
    let launch = painter_launch(req);
    let exe_name = launch
        .as_ref()
        .ok()
        .and_then(|l| l.exe.file_name().map(|n| n.to_string_lossy().into_owned()));

    let mut todo = Vec::new();
    for spp in spps {
        match reusable_export(req, (inputs, before), spp) {
            Some((sets, warnings)) => {
                if let Some(exe) = &exe_name {
                    derived.warnings.extend(
                        painter_session::original_open_warnings(spp, exe, 0)
                            .into_iter()
                            .map(|w| painter::tag(w, spp)),
                    );
                }
                derived.texture_sets.extend(sets);
                derived.warnings.extend(warnings);
            }
            None => todo.push(*spp),
        }
    }
    if todo.is_empty() {
        return Ok(());
    }
    let skip = |code: &str, derived: &mut DerivedData| {
        for spp in &todo {
            derived
                .warnings
                .push(painter::warning(Severity::Info, code, spp, None, &[]));
        }
    };
    if req.never_launch_painter {
        skip(painter::codes::DISABLED, derived);
        return Ok(());
    }
    let launch = match launch {
        Ok(l) => l,
        Err((code, args)) => {
            let args: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
            for spp in &todo {
                derived
                    .warnings
                    .push(painter::warning(Severity::Error, code, spp, None, &args));
            }
            return Ok(());
        }
    };

    // The user is told that Painter opens in its own window, on a copy, and closes by itself; they may skip.
    if let Some(confirm) = &req.confirm_painter {
        let files: Vec<PathBuf> = todo.iter().map(|p| (*p).clone()).collect();
        let go = (confirm.0)(&files);
        if cancel.load(Ordering::Relaxed) {
            return Err(DeriveError::Cancelled);
        }
        if !go {
            skip(painter::codes::SKIPPED, derived);
            return Ok(());
        }
    }
    let work = req.cache_dir.join("painter");
    let session_dir = work.join("session");
    storage::fsutil::clear_dir(&session_dir)?;
    let options = RunOptions {
        cancel: Some(cancel.clone()),
        ..RunOptions::default()
    };
    progress(
        0.8,
        Step::Painter(todo[0].clone(), Count::of(0, todo.len())),
    );
    let mut session = match PainterSession::start(&launch, &session_dir, Some(cancel.clone())) {
        Ok(s) => s,
        Err(ToolError::Cancelled { .. }) => return Err(DeriveError::Cancelled),
        Err(e) => {
            for spp in &todo {
                derived.warnings.push(tool_warning(&e, spp));
            }
            return Ok(());
        }
    };
    let share = 0.08 / todo.len() as f32;
    for (i, spp) in todo.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(DeriveError::Cancelled);
        }
        progress(
            0.8 + i as f32 * share,
            Step::Painter((*spp).clone(), Count::of(i, todo.len())),
        );
        let out = work.join("export").join(export_key(spp));
        match painter::export(&mut session, spp, &out, &options) {
            Ok(r) => {
                derived.texture_sets.extend(r.texture_sets);
                derived.warnings.extend(r.warnings);
            }
            Err(ToolError::Cancelled { .. }) => return Err(DeriveError::Cancelled),
            Err(e) => derived.warnings.push(tool_warning(&e, spp)),
        }
    }
    // The copy is closed without saving; if Painter does not quit, the app ends its own process.
    let _ = session.close();
    let _ = storage::fsutil::remove_dir_all(&session_dir);
    Ok(())
}

/// A warning code and its arguments.
type CodeArgs = (&'static str, Vec<(&'static str, String)>);

/// The Painter to launch, or the warning when there is none to use.
fn painter_launch(req: &Request) -> Result<PainterLaunch, CodeArgs> {
    if let Some(launch) = &req.painter_launch {
        return Ok(launch.clone());
    }
    let found = discover::discover(Tool::Painter, &SearchEnv::current(), req.painter.as_deref());
    let install = found
        .chosen()
        .ok_or((painter::codes::NOT_FOUND, Vec::new()))?;
    if install.support == Support::Unsupported {
        let version = install
            .version
            .map_or_else(|| "?".to_owned(), |v| v.to_string());
        return Err((painter::codes::UNSUPPORTED, vec![("version", version)]));
    }
    Ok(PainterLaunch::new(&install.exe))
}

/// The earlier export of `spp`, when the project is unchanged and every map is still in the cache.
fn reusable_export(
    req: &Request,
    (inputs, before): (&Inputs, &Inputs),
    spp: &Path,
) -> Option<(Vec<TextureSet>, Vec<Warning>)> {
    let prev = req
        .previous
        .as_ref()
        .filter(|prev| prev.app_version == APP_VERSION)?;
    let (now, before) = (inputs.get(spp)?, before.get(spp)?);
    if now.hash != before.hash {
        return None;
    }
    earlier_export(prev, spp)
}

/// The earlier export of `spp` in `prev`, when every map of it is still in the cache.
fn earlier_export(prev: &DerivedData, spp: &Path) -> Option<(Vec<TextureSet>, Vec<Warning>)> {
    let path = spp.to_string_lossy();
    let sets: Vec<TextureSet> = prev
        .texture_sets
        .iter()
        .filter(|s| matches!(&s.source, TextureSetSource::Painter { spp, .. } if *spp == path))
        .cloned()
        .collect();
    let complete = !sets.is_empty()
        && sets
            .iter()
            .flat_map(|s| &s.maps)
            .all(|m| Path::new(&m.image.path).is_file());
    complete.then(|| {
        let warnings = painter::warnings_of(&prev.warnings, spp).cloned().collect();
        (sets, warnings)
    })
}

/// The `inputs.json` record of the Unity project folder: its [`crate::unity::project::fingerprint`].
fn unity_record(root: &Path, avatar_name: &str) -> Result<InputRecord, StorageError> {
    let path = std::path::absolute(root).map_err(|e| StorageError::io(root, e))?;
    let hash = crate::unity::project::fingerprint(&path, avatar_name)
        .map_err(|e| StorageError::io(&path, e))?;
    Ok(InputRecord {
        path,
        kind: storage::InputKind::Directory,
        hash,
        additional_model: None,
        collections: Default::default(),
    })
}

/// The `inputs.json` record of a Unity project that is not read: the earlier one, else one without a hash.
fn unread_record(previous: &Inputs, root: &Path) -> InputRecord {
    let path = std::path::absolute(root).unwrap_or_else(|_| root.to_owned());
    previous.get(&path).cloned().unwrap_or(InputRecord {
        path,
        kind: storage::InputKind::Directory,
        hash: String::new(),
        additional_model: None,
        collections: Default::default(),
    })
}

/// Whether `path` has the same recorded hash now as in the last derive.
fn same_hash(now: &Inputs, before: &Inputs, path: &Path) -> bool {
    match (now.get(path), before.get(path)) {
        (Some(n), Some(b)) => n.hash == b.hash && n.kind == b.kind,
        _ => false,
    }
}

/// Whether the texture files and folders are the same ones as last time and none changed. Ingest groups files
/// across inputs, so its results are only reused as a whole. Earlier inputs that are neither the model, the Unity
/// project nor a `.spp` count as earlier texture inputs; when the model was swapped, the old one counts too,
/// which only means ingest runs again.
fn files_unchanged(
    req: &Request,
    (inputs, before): (&Inputs, &Inputs),
    files: &[&PathBuf],
) -> bool {
    same_loose_files(req, files) && files.iter().all(|f| same_hash(inputs, before, f))
}

/// Whether the texture files and folders are the same ones as in the last derive (see [`files_unchanged`]).
fn same_loose_files(req: &Request, files: &[&PathBuf]) -> bool {
    let skip: Vec<PathBuf> = req
        .model
        .iter()
        .chain(req.additional_models.iter().map(|a| &a.path))
        .chain(&req.unity_project)
        .filter_map(|p| std::path::absolute(p).ok())
        .collect();
    let mut before: Vec<&PathBuf> = req
        .previous_inputs
        .inputs
        .iter()
        .filter(|r| r.additional_model.is_none())
        .map(|r| &r.path)
        .filter(|p| !skip.contains(p) && !is_spp(p))
        .collect();
    let mut now: Vec<PathBuf> = files
        .iter()
        .filter_map(|p| std::path::absolute(p).ok())
        .collect();
    before.sort();
    now.sort();
    before.len() == now.len() && before.iter().zip(&now).all(|(b, n)| *b == n)
}

/// Which inputs a derive with [`Request::only`] reads, keeps or reads too (all empty without it).
#[derive(Debug, Default)]
struct ReadPlan {
    /// Read whatever their hash (absolute paths).
    forced: Vec<PathBuf>,
    /// Keep their earlier result and `inputs.json` record.
    kept: Vec<PathBuf>,
    /// Not asked for, but read: nothing earlier to keep.
    too: Vec<PathBuf>,
}

impl ReadPlan {
    fn consider(&mut self, path: PathBuf, keepable: bool) {
        if self.forced.contains(&path) {
        } else if keepable {
            self.kept.push(path);
        } else {
            self.too.push(path);
        }
    }
}

fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The [`ReadPlan`] of `req`. An input can be kept when the earlier result has what its reuse needs (the same
/// checks as for an unchanged one, without the hash) and it has an earlier record.
fn read_plan(
    req: &Request,
    previous: Option<&DerivedData>,
    model_path: &Path,
    unity_project: Option<&PathBuf>,
    spp: &[&PathBuf],
    files: &[&PathBuf],
) -> ReadPlan {
    let Some(only) = &req.only else {
        return ReadPlan::default();
    };
    let mut plan = ReadPlan {
        forced: only.iter().map(|p| absolute(p)).collect(),
        ..ReadPlan::default()
    };
    // Ingest groups across the loose files and folders: one read is all of them read.
    let loose: Vec<PathBuf> = files.iter().map(|p| absolute(p)).collect();
    if loose.iter().any(|p| plan.forced.contains(p)) {
        plan.forced.extend(loose.iter().cloned());
    }
    let recorded = |p: &Path| {
        req.previous_inputs
            .get(p)
            .is_some_and(|r| !r.hash.is_empty())
    };
    let preview_current = |p: &Path| {
        req.previous_inputs.get(p).is_some_and(|r| {
            model::wireframe::is_current(&model::wireframe::file_path(&req.cache_dir, &r.hash))
        })
    };
    let Some(prev) = previous else {
        let all = std::iter::once(model_path)
            .chain(req.additional_models.iter().map(|a| a.path.as_path()))
            .chain(req.textures.iter().map(PathBuf::as_path))
            .chain(unity_project.map(PathBuf::as_path));
        for p in all {
            plan.consider(absolute(p), false);
        }
        return plan;
    };

    let path = absolute(model_path);
    let kind = model::kind_of(&path);
    let keep = prev
        .main_model
        .as_ref()
        .or(prev.model.as_ref())
        .is_some_and(|m| {
            Some(m.kind) == kind
                && collections::same_picks(&m.collections, &req.model_collections)
                && m.glb.is_some()
        })
        && recorded(&path)
        && preview_current(&path);
    plan.consider(path, keep);

    for add in &req.additional_models {
        let path = absolute(&add.path);
        let text = path.to_string_lossy().into_owned();
        let kind = model::kind_of(&path);
        let keep = prev.additional_models.iter().any(|m| {
            m.path == text
                && Some(m.data.kind) == kind
                && collections::same_picks(&m.data.collections, &add.collections)
                && m.data.glb.is_some()
        }) && recorded(&path)
            && preview_current(&path);
        plan.consider(path, keep);
    }
    for s in spp {
        let path = absolute(s);
        let keep = recorded(&path) && earlier_export(prev, &path).is_some();
        plan.consider(path, keep);
    }
    let keep = same_loose_files(req, files) && loose.iter().all(|p| recorded(p));
    for path in loose {
        plan.consider(path, keep);
    }
    if let Some(root) = unity_project {
        let path = absolute(root);
        let keep = prev.unity_project.is_some() && recorded(&path);
        plan.consider(path, keep);
    }
    plan
}

fn is_spp(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("spp"))
}

/// A warning made by texture ingest (not one about a Painter export, which carries an `spp` argument).
fn is_ingest_warning(w: &Warning) -> bool {
    crate::textures::ingest::codes::ALL.contains(&w.code.as_str()) && !w.args.contains_key("spp")
}

/// The export folder name for a `.spp`: from its path, so two projects with the same name don't share one.
fn export_key(spp: &Path) -> String {
    let stem = spp
        .file_stem()
        .map(|s| storage::fsutil::safe_file_name(&s.to_string_lossy()))
        .unwrap_or_default();
    let hash = blake3::hash(spp.to_string_lossy().as_bytes()).to_hex();
    format!("{stem}-{}", &hash[..12])
}

/// A Painter failure as an error warning on `spp`: the tool error's message key and arguments.
/// `tool = painter` lets the shared tool messages add what to do instead (export the textures by hand).
fn tool_warning(e: &ToolError, spp: &Path) -> Warning {
    let mut args = e.args();
    args.insert("tool".to_owned(), "painter".to_owned());
    painter::tag(
        Warning {
            severity: Severity::Error,
            code: e.code().to_owned(),
            args,
            subject: Some(Subject::Texture {
                path: spp.to_string_lossy().into_owned(),
            }),
        },
        spp,
    )
}

fn file_warning(severity: Severity, code: &str, path: &Path) -> Warning {
    let file = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    Warning {
        severity,
        code: code.to_owned(),
        args: [("file".to_owned(), file)].into(),
        subject: None,
    }
}

/// Every warning code this module adds itself (keys in `locales/en`).
pub const WARNING_CODES: &[&str] = &[
    WARN_NO_UNITY_PROJECT,
    WARN_COLLECTIONS_GONE,
    WARN_UNITY_PROJECT_UNREADABLE,
    WARN_ADDITIONAL_UNREADABLE,
    WARN_READ_TOO,
];
