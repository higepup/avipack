//! Running the app's scripts in headless Blender.
//!
//! ```text
//! blender -b --factory-startup -Y --python-exit-code 1 [<file.blend>] --python avipack_bootstrap.py
//!         -- <script.py> <args.json> <result.json>
//! ```
//!
//! `--factory-startup` ignores the user's preferences and add-ons, `-Y` (`--disable-autoexec`) keeps scripts
//! stored in a downloaded `.blend` from running. The blend is never saved by the runner; FBX / glTF inputs are
//! imported by the script itself on the empty factory scene.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::version::{Version, parse_blender_version_output};
use super::{
    ResultEnvelope, RunOptions, Script, ScriptOutput, ToolError, process, remove_stale,
    write_work_file,
};

/// The wrapper that runs a script's `main(args)` and writes the result file.
pub const BOOTSTRAP: Script<'static> = Script {
    name: "avipack_bootstrap.py",
    code: include_str!("../../../../scripts/blender/avipack_bootstrap.py"),
};

/// File names the runner uses inside the work folder.
pub const ARGS_FILE: &str = "args.json";
pub const RESULT_FILE: &str = "result.json";

/// A Blender executable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blender {
    exe: PathBuf,
}

impl Blender {
    pub fn new(exe: impl Into<PathBuf>) -> Self {
        Self { exe: exe.into() }
    }

    pub fn exe(&self) -> &Path {
        &self.exe
    }

    /// Runs `blender --version` and parses it.
    pub fn version(&self, timeout: Duration) -> Result<Version, ToolError> {
        let mut command = Command::new(&self.exe);
        command.arg("--version");
        let finished = process::run(command, &RunOptions::with_timeout(timeout))?;
        parse_blender_version_output(&finished.log).ok_or_else(|| ToolError::BadResult {
            message: "no version in `blender --version` output".into(),
            log: finished.log,
        })
    }

    /// Runs `script` in headless Blender, optionally with `blend` opened, and returns what its `main(args)`
    /// returned.
    ///
    /// `work_dir` must exist and belong to this run (a fresh folder in the cache): the script, the bootstrap,
    /// `args.json` and `result.json` are written there.
    pub fn run<A: Serialize + ?Sized, R: DeserializeOwned>(
        &self,
        script: &Script<'_>,
        blend: Option<&Path>,
        args: &A,
        work_dir: &Path,
        options: &RunOptions,
    ) -> Result<ScriptOutput<R>, ToolError> {
        self.run_with_modules(script, &[], blend, args, work_dir, options)
    }

    /// [`run`](Self::run), with `modules` (shared Python modules such as `avipack_scene.py`) written next to the
    /// script, where it can import them (the bootstrap puts the work folder on `sys.path`).
    pub fn run_with_modules<A: Serialize + ?Sized, R: DeserializeOwned>(
        &self,
        script: &Script<'_>,
        modules: &[Script<'_>],
        blend: Option<&Path>,
        args: &A,
        work_dir: &Path,
        options: &RunOptions,
    ) -> Result<ScriptOutput<R>, ToolError> {
        for module in modules {
            write_work_file(work_dir, module.name, module.code)?;
        }
        let args_json = serde_json::to_string(args).map_err(|e| ToolError::BadResult {
            message: format!("arguments can't be written as JSON: {e}"),
            log: String::new(),
        })?;
        let bootstrap = write_work_file(work_dir, BOOTSTRAP.name, BOOTSTRAP.code)?;
        let script_path = write_work_file(work_dir, script.name, script.code)?;
        let args_path = write_work_file(work_dir, ARGS_FILE, &args_json)?;
        let result_path = work_dir.join(RESULT_FILE);
        remove_stale(&result_path)?;

        let mut command = Command::new(&self.exe);
        command.current_dir(work_dir).args([
            "-b",
            "--factory-startup",
            "-Y",
            "--python-exit-code",
            "1",
        ]);
        if let Some(blend) = blend {
            command.arg(blend);
        }
        command
            .arg("--python")
            .arg(&bootstrap)
            .arg("--")
            .arg(&script_path)
            .arg(&args_path)
            .arg(&result_path);

        let finished = process::run(command, options)?;
        match ResultEnvelope::read(&result_path, &finished.log)? {
            Some(envelope) => envelope.into_output(finished.log),
            None => Err(ToolError::NoResult {
                exit_code: finished.status.code(),
                log: finished.log,
            }),
        }
    }
}
