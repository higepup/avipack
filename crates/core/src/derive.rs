//! The derive step: reads every input and builds `derived.json` and `inputs.json` (doc/generation.md,
//! doc/storage.md).
//!
//! - model (required): through headless Blender ([`crate::model`]); skipped when its hash is unchanged and the
//!   previous `derived.json` has its data, in which case the earlier model data and `warn-blender-*` warnings are
//!   kept (the "open in Blender" check runs again)
//! - texture files and folders: [`crate::textures::ingest`]; `.spp` files are not read yet (task 010) and get a
//!   notice
//! - Unity project folder (optional): [`crate::unity::project::read`]
//!
//! Runs on the caller's thread; the UI calls it from a job thread and passes its cancel flag and a progress
//! callback. The Blender work folder is `<cache>/derive`, emptied before the run and removed after it.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::derived::{DerivedData, Severity, Warning};
use crate::model::{self, ModelError};
use crate::storage::{self, InputRecord, Inputs, StorageError};
use crate::tools::blender::Blender;
use crate::tools::{RunOptions, SearchEnv, Support, Tool, ToolError, discover};

/// Notice for a `.spp` input until Painter is driven (task 010).
pub const WARN_SPP_NOT_READ: &str = "warn-painter-spp-not-read";
/// Notice when no Unity project is given.
pub const WARN_NO_UNITY_PROJECT: &str = "warn-no-unity-project";
/// The Unity project folder could not be read at all.
pub const WARN_UNITY_PROJECT_UNREADABLE: &str = "warn-unity-project-unreadable";

/// What to derive.
#[derive(Debug, Clone, Default)]
pub struct Request {
    /// The model file (required).
    pub model: Option<PathBuf>,
    /// Texture files, folders and `.spp` files.
    pub textures: Vec<PathBuf>,
    /// Unity project folder.
    pub unity_project: Option<PathBuf>,
    /// The avatar's name, to find it in the Unity project (the project's display name).
    pub avatar_name: String,
    /// `inputs.json` from the last derive.
    pub previous_inputs: Inputs,
    /// `derived.json` from the last derive, if any.
    pub previous: Option<DerivedData>,
    /// Blender from the settings; `None` = auto-detect.
    pub blender: Option<PathBuf>,
    /// The project's cache folder.
    pub cache_dir: PathBuf,
}

/// The piece of work being done, for the progress display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Hashing an input.
    Hashing(PathBuf),
    /// Looking for Blender.
    FindingBlender,
    /// Reading the model in Blender.
    Model(PathBuf),
    /// The model is unchanged; its earlier data is kept.
    ModelUnchanged(PathBuf),
    /// Reading texture inputs.
    Textures,
    /// Reading the Unity project.
    UnityProject(PathBuf),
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
    let paths: Vec<&PathBuf> = std::iter::once(&model_path)
        .chain(&req.textures)
        .chain(&req.unity_project)
        .collect();

    // Hash first: the model's hash decides whether Blender runs.
    let mut inputs = Inputs::default();
    let hash_share = 0.1 / paths.len() as f32;
    for (i, path) in paths.iter().enumerate() {
        check()?;
        progress(i as f32 * hash_share, Step::Hashing((*path).clone()));
        let record = InputRecord::from_path(path).map_err(|source| DeriveError::Input {
            path: (*path).clone(),
            source,
        })?;
        inputs.upsert(record);
    }
    check()?;

    let mut derived = DerivedData::default();
    let model_kind = model::kind_of(&model_path);
    let reuse = req.previous.as_ref().and_then(|prev| {
        let unchanged = match (
            inputs.get(&model_path),
            req.previous_inputs.get(&model_path),
        ) {
            (Some(now), Some(before)) => now.hash == before.hash && now.kind == before.kind,
            _ => false,
        };
        let model = prev.model.as_ref()?;
        (unchanged && Some(model.kind) == model_kind).then(|| (model.clone(), prev))
    });
    let model_read = reuse.is_none();
    match reuse {
        Some((model_data, prev)) => {
            progress(0.1, Step::ModelUnchanged(model_path.clone()));
            derived.model = Some(model_data);
            derived.warnings.extend(
                prev.warnings
                    .iter()
                    .filter(|w| {
                        w.code.starts_with(model::WARNING_PREFIX) && w.code != model::WARN_FILE_OPEN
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
            let blender = find_blender(req.blender.as_deref())?;
            check()?;
            progress(0.15, Step::Model(model_path.clone()));
            let work = req.cache_dir.join("derive");
            storage::fsutil::clear_dir(&work)?;
            std::fs::create_dir_all(&work).map_err(|e| StorageError::io(&work, e))?;
            let options = RunOptions {
                cancel: Some(cancel.clone()),
                ..RunOptions::default()
            };
            let result = model::derive(&blender, &model_path, &work, &options);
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

    progress(0.8, Step::Textures);
    let (spp, files): (Vec<&PathBuf>, Vec<&PathBuf>) = req
        .textures
        .iter()
        .partition(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("spp")));
    for p in spp {
        derived
            .warnings
            .push(file_warning(Severity::Info, WARN_SPP_NOT_READ, p));
    }
    if !files.is_empty() {
        let ingest = crate::textures::ingest(&files);
        derived.texture_sets = ingest.texture_sets;
        derived.texture_files = ingest.texture_files;
        derived.warnings.extend(ingest.warnings);
    }
    check()?;

    match &req.unity_project {
        Some(root) => {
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
        None => derived.warnings.push(Warning {
            severity: Severity::Info,
            code: WARN_NO_UNITY_PROJECT.into(),
            args: Default::default(),
            subject: None,
        }),
    }
    check()?;
    Ok(Outcome {
        derived,
        inputs,
        model_read,
    })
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
    WARN_SPP_NOT_READ,
    WARN_NO_UNITY_PROJECT,
    WARN_UNITY_PROJECT_UNREADABLE,
];
