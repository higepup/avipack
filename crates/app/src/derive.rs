//! The derive step: reads the inputs and produces `derived.json` (doc/generation.md).
//!
//! **Seam**: the UI only knows [`Deriver`]. The real implementation (Blender derive, task 005; Painter export,
//! task 010; texture ingest, task 011; Unity project reader, task 015) lives in `avipack-core` and replaces
//! [`StubDeriver`] in [`default_deriver`]. Until then the stub hashes the inputs for real, pretends to run the
//! tools and returns sample warnings, so the progress, cancel and warning display can be used.

use std::path::PathBuf;
use std::time::Duration;

use avipack_core::derived::{DerivedData, Severity, Subject, Warning};
use avipack_core::storage::{InputRecord, Inputs};

use crate::inputs::InputSet;
use crate::jobs::{JobContext, JobError, Message};

/// Everything the derive step needs, copied so it can run on its own thread.
#[derive(Clone, Debug)]
#[allow(dead_code)] // the stub only reads the inputs; the real deriver (task 005) uses the rest
pub struct DeriveRequest {
    pub inputs: InputSet,
    /// `inputs.json` from the last derive: unchanged inputs can be skipped.
    pub previous: Inputs,
    /// Tool paths from the settings; `None` = auto-detect.
    pub blender: Option<PathBuf>,
    pub painter: Option<PathBuf>,
    /// This project's cache folder (doc/storage.md), for intermediate files.
    pub cache_dir: PathBuf,
}

#[derive(Clone, Debug)]
pub struct DeriveResult {
    pub derived: DerivedData,
    /// The inputs with their hashes, written to `inputs.json`.
    pub inputs: Inputs,
}

pub trait Deriver: Send + Sync {
    /// Runs on a worker thread; reports progress and stops on cancel through `ctx`.
    fn derive(&self, req: &DeriveRequest, ctx: &JobContext) -> Result<DeriveResult, JobError>;
}

/// The deriver the app uses.
pub fn default_deriver() -> std::sync::Arc<dyn Deriver> {
    std::sync::Arc::new(StubDeriver {
        tool_step: Duration::from_millis(80),
    })
}

/// Placeholder until task 005 (see the module docs).
pub struct StubDeriver {
    /// Pause per pretend tool step, so progress and cancel can be seen.
    pub tool_step: Duration,
}

impl Deriver for StubDeriver {
    fn derive(&self, req: &DeriveRequest, ctx: &JobContext) -> Result<DeriveResult, JobError> {
        let model = req
            .inputs
            .model
            .clone()
            .ok_or(JobError::Failed(Message::new("derive-error-no-model")))?;
        let paths: Vec<PathBuf> = req.inputs.paths().cloned().collect();
        let total = paths.len() as f32 + 1.0;

        let mut inputs = Inputs::default();
        for (i, path) in paths.iter().enumerate() {
            ctx.check_cancel()?;
            ctx.progress(
                Some(i as f32 / total * 0.5),
                Message::new("derive-step-hashing").arg("file", file_name(path)),
            );
            let record = InputRecord::from_path(path).map_err(|e| {
                JobError::Failed(
                    Message::new("derive-error-input")
                        .arg("file", path.display().to_string())
                        .arg("detail", e.to_string()),
                )
            })?;
            inputs.upsert(record);
        }

        const TOOL_STEPS: u32 = 20;
        for i in 0..TOOL_STEPS {
            ctx.check_cancel()?;
            ctx.progress(
                Some(0.5 + i as f32 / TOOL_STEPS as f32 * 0.5),
                Message::new("derive-step-model").arg("file", file_name(&model)),
            );
            std::thread::sleep(self.tool_step);
        }
        ctx.check_cancel()?;

        let derived = DerivedData {
            warnings: sample_warnings(&req.inputs),
            ..Default::default()
        };
        Ok(DeriveResult { derived, inputs })
    }
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

fn warning(
    severity: Severity,
    code: &str,
    args: &[(&str, String)],
    subject: Option<Subject>,
) -> Warning {
    Warning {
        severity,
        code: code.to_owned(),
        args: args
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
        subject,
    }
}

/// Sample warnings, one of each severity, so the display can be checked. Their keys are in `locales/en`.
fn sample_warnings(inputs: &InputSet) -> Vec<Warning> {
    let mut out = vec![warning(Severity::Info, "warn-stub-derive", &[], None)];
    for t in &inputs.textures {
        out.push(warning(
            Severity::Warning,
            "warn-texture-unassigned",
            &[("file", file_name(t))],
            None,
        ));
    }
    if inputs.unity_project.is_none() {
        out.push(warning(Severity::Info, "warn-no-unity-project", &[], None));
    }
    out.push(warning(
        Severity::Error,
        "warn-sample-error",
        &[("mesh", "Body".to_owned())],
        Some(Subject::Mesh {
            name: "Body".to_owned(),
        }),
    ));
    out
}

/// Fluent keys the stub's warnings use (checked against `locales/en` in the tests).
#[cfg(test)]
pub const SAMPLE_WARNING_KEYS: &[&str] = &[
    "warn-stub-derive",
    "warn-texture-unassigned",
    "warn-no-unity-project",
    "warn-sample-error",
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::Job;
    use std::time::Instant;

    fn run(req: DeriveRequest) -> Result<DeriveResult, JobError> {
        let stub = StubDeriver {
            tool_step: Duration::ZERO,
        };
        let mut job = Job::spawn(Message::new("job-derive"), None, move |ctx| {
            stub.derive(&req, ctx)
        });
        let start = Instant::now();
        loop {
            if let Some(r) = job.poll() {
                return r;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn stub_hashes_inputs_and_warns() {
        let dir = tempfile::tempdir().unwrap();
        let model = dir.path().join("a.blend");
        let tex = dir.path().join("t.png");
        std::fs::write(&model, b"m").unwrap();
        std::fs::write(&tex, b"t").unwrap();
        let mut inputs = InputSet::default();
        inputs.add(model);
        inputs.add(tex);
        let r = run(DeriveRequest {
            inputs,
            previous: Inputs::default(),
            blender: None,
            painter: None,
            cache_dir: dir.path().join("cache"),
        })
        .unwrap();
        assert_eq!(r.inputs.inputs.len(), 2);
        assert!(
            r.inputs
                .inputs
                .iter()
                .all(|i| i.hash.starts_with("blake3:"))
        );
        let codes: Vec<_> = r.derived.warnings.iter().map(|w| w.code.as_str()).collect();
        assert!(codes.contains(&"warn-texture-unassigned"));
        for c in codes {
            assert!(SAMPLE_WARNING_KEYS.contains(&c), "{c}");
        }
    }

    #[test]
    fn sample_warning_keys_are_translated() {
        let i18n = avipack_i18n::Localizer::new("en");
        for k in SAMPLE_WARNING_KEYS {
            assert!(i18n.has(k), "{k} missing from locales/en");
        }
    }

    #[test]
    fn stub_needs_a_model() {
        let r = run(DeriveRequest {
            inputs: InputSet::default(),
            previous: Inputs::default(),
            blender: None,
            painter: None,
            cache_dir: PathBuf::new(),
        });
        assert_eq!(
            r.unwrap_err(),
            JobError::Failed(Message::new("derive-error-no-model"))
        );
    }
}
