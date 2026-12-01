//! The generation step: writes the packages into the output folder (doc/generation.md; `avipack_core::generate`).
//!
//! **Seam**: the UI only knows [`Generator`]. [`CoreGenerator`] runs `avipack_core::generate::run` with the job's
//! progress and cancel; tests use [`StubGenerator`], which writes small stand-in files without Blender.

use std::path::{Path, PathBuf};

use avipack_core::config::AvatarConfig;
use avipack_core::derive::DeriveError;
use avipack_core::derived::{DerivedData, ExportedMeshCount, MeshDecimation, Warning};
use avipack_core::generate::{self, GenerateError, Step, Written};

use crate::jobs::{JobContext, JobError, Message};

/// Everything a run needs, copied so it can run on its own thread.
#[derive(Clone, Debug)]
pub struct GenerateRequest {
    pub model: PathBuf,
    pub derived: DerivedData,
    pub config: AvatarConfig,
    /// The folder the user picked.
    pub out_dir: PathBuf,
    /// This project's cache folder.
    pub cache_dir: PathBuf,
    /// Blender from the settings; `None` = auto-detect.
    pub blender: Option<PathBuf>,
    /// The user agreed to replace existing files.
    pub replace: bool,
}

/// What a run made.
#[derive(Clone, Debug, PartialEq)]
pub struct GenerateResult {
    pub out_dir: PathBuf,
    pub files: Vec<Written>,
    pub warnings: Vec<Warning>,
    /// For `derived.json`.
    pub decimation: Vec<MeshDecimation>,
    pub exported_meshes: Vec<ExportedMeshCount>,
    /// When the run finished (the Build tab shows it in local time).
    pub finished: std::time::SystemTime,
}

pub trait Generator: Send + Sync {
    /// Runs on a worker thread; reports progress and stops on cancel through `ctx`.
    fn generate(&self, req: &GenerateRequest, ctx: &JobContext)
    -> Result<GenerateResult, JobError>;
}

/// The generator the app uses.
pub fn default_generator() -> std::sync::Arc<dyn Generator> {
    std::sync::Arc::new(CoreGenerator)
}

/// Runs `avipack_core::generate`.
pub struct CoreGenerator;

impl Generator for CoreGenerator {
    fn generate(
        &self,
        req: &GenerateRequest,
        ctx: &JobContext,
    ) -> Result<GenerateResult, JobError> {
        ctx.check_cancel()?;
        let time = avipack_core::resonite::package::iso_time(std::time::SystemTime::now());
        let core = generate::Request {
            model: &req.model,
            derived: &req.derived,
            config: &req.config,
            out_dir: &req.out_dir,
            cache_dir: &req.cache_dir,
            blender: req.blender.as_deref(),
            replace: req.replace,
            time,
        };
        let cancel = ctx.cancel_flag();
        let out = generate::run(&core, &cancel, &mut |f, step| {
            ctx.progress(Some(f), step_message(&step));
        })
        .map_err(job_error)?;
        Ok(GenerateResult {
            out_dir: req.out_dir.clone(),
            files: out.files,
            warnings: out.warnings,
            decimation: out.decimation,
            exported_meshes: out.exported_meshes,
            finished: std::time::SystemTime::now(),
        })
    }
}

fn step_message(step: &Step) -> Message {
    Message::new(match step {
        Step::FindingBlender => "derive-step-finding-blender",
        Step::Export => "build-step-export",
        Step::Textures => "build-step-textures",
        Step::UnityPackage => "build-step-unity",
        Step::ResonitePackages => "build-step-resonite",
        Step::LooseFiles => "build-step-loose",
        Step::Cleaning => "build-step-cleaning",
    })
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

fn job_error(e: GenerateError) -> JobError {
    JobError::Failed(match e {
        GenerateError::Cancelled => return JobError::Cancelled,
        GenerateError::NoModel => Message::new("build-error-no-model"),
        GenerateError::Blender(DeriveError::NoBlender) => Message::new("derive-error-no-blender"),
        GenerateError::Blender(DeriveError::UnsupportedBlender { exe, version }) => {
            Message::new("derive-error-blender-unsupported")
                .arg("version", version)
                .arg("file", exe.display().to_string())
        }
        GenerateError::WouldReplace(files) => {
            Message::new("build-error-exists").arg("count", files.len().to_string())
        }
        GenerateError::Write { path, source } => Message::new("build-error-write")
            .arg("file", file_name(&path))
            .arg("detail", source.to_string()),
        other => Message::new("build-error").arg("detail", other.to_string()),
    })
}

/// A fake generator for tests: writes each planned file with a few bytes, no Blender needed. Fails with
/// [`GenerateError::WouldReplace`] like the real one.
#[cfg(test)]
pub struct StubGenerator {
    /// Pause per file, so progress and cancel can be seen.
    pub step: std::time::Duration,
}

#[cfg(test)]
impl Generator for StubGenerator {
    fn generate(
        &self,
        req: &GenerateRequest,
        ctx: &JobContext,
    ) -> Result<GenerateResult, JobError> {
        use avipack_core::derived::{Severity, Warning};
        let planned = generate::outputs(&req.derived, &req.config);
        if !req.replace {
            let exists = generate::existing(&req.out_dir, &planned);
            if !exists.is_empty() {
                return Err(job_error(GenerateError::WouldReplace(exists)));
            }
        }
        let mut files = Vec::new();
        for (i, o) in planned.iter().enumerate() {
            ctx.check_cancel()?;
            ctx.progress(
                Some(i as f32 / planned.len().max(1) as f32),
                Message::new("build-step-unity"),
            );
            std::thread::sleep(self.step);
            let path = req.out_dir.join(&o.path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, b"stub package").unwrap();
            files.push(Written {
                path,
                kind: o.kind.clone(),
                size: 12,
            });
        }
        let exported_meshes = req
            .derived
            .model
            .iter()
            .flat_map(|m| &m.meshes)
            .map(|m| ExportedMeshCount {
                mesh: m.name.clone(),
                vertices: m.vertices,
                triangles: m.triangles,
            })
            .collect();
        Ok(GenerateResult {
            out_dir: req.out_dir.clone(),
            files,
            warnings: vec![Warning {
                severity: Severity::Warning,
                code: "warn-resonite-collider-plane".into(),
                args: [("collider".to_owned(), "Floor".to_owned())].into(),
                subject: None,
            }],
            decimation: Vec::new(),
            exported_meshes,
            finished: std::time::SystemTime::now(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_and_error_keys_are_translated() {
        let i18n = avipack_i18n::Localizer::new("en");
        let steps = [
            Step::FindingBlender,
            Step::Export,
            Step::Textures,
            Step::UnityPackage,
            Step::ResonitePackages,
            Step::LooseFiles,
            Step::Cleaning,
        ];
        for s in &steps {
            let k = step_message(s).key;
            assert!(i18n.has(k), "{k}");
        }
        let errors = [
            GenerateError::NoModel,
            GenerateError::WouldReplace(vec![]),
            GenerateError::ExportMissing("FBX"),
            GenerateError::Write {
                path: "a".into(),
                source: std::io::Error::other("x"),
            },
            GenerateError::Blender(DeriveError::NoBlender),
        ];
        for e in errors {
            let JobError::Failed(m) = job_error(e) else {
                panic!()
            };
            assert!(i18n.has(m.key), "{}", m.key);
        }
    }
}
