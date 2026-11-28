//! Finding Blender and Substance Painter, and running the app's Python scripts in them
//! (doc/app_control.md, Blender and Painter rows).
//!
//! - [`discover`]: install detection (override from the settings, `PATH`, standard folders, Windows registry,
//!   Steam libraries) and the version check.
//! - [`blender`]: runs a script in headless Blender with JSON arguments and a JSON result.
//! - [`painter`]: runs a script in a Painter that listens for remote scripts.
//! - [`painter_session`]: launches the app's own Painter instance, opens a copy of a `.spp`, closes it without
//!   saving.
//!
//! Both runners use the same script contract: the script defines `main(args)`, gets the JSON arguments as a
//! Python value and returns a JSON-serialisable value. A wrapper (`scripts/blender/avipack_bootstrap.py`,
//! `scripts/painter/avipack_bootstrap.py`) runs it in fresh globals and writes the result or the traceback to
//! a file, which the runner reads back.

pub mod blender;
pub mod discover;
pub mod painter;
pub mod painter_session;
mod process;
pub mod version;

use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub use discover::{Discovery, Install, SearchEnv, Support};
pub use version::Version;

/// An external app the tool drives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tool {
    Blender,
    Painter,
}

impl Tool {
    /// Whether this version is one the app is built for: Blender 5.x, Painter 11 or newer.
    pub fn support(self, version: Option<Version>) -> Support {
        match (self, version) {
            (_, None) => Support::Unknown,
            (Tool::Blender, Some(v)) if v.major == 5 => Support::Supported,
            (Tool::Painter, Some(v)) if v.major >= 11 => Support::Supported,
            _ => Support::Unsupported,
        }
    }
}

impl fmt::Display for Tool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Tool::Blender => "Blender",
            Tool::Painter => "Substance 3D Painter",
        })
    }
}

/// A Python script the app ships (usually `include_str!` of a file in `scripts/`).
#[derive(Debug, Clone, Copy)]
pub struct Script<'a> {
    /// File name, used for the copy in the work folder and in tracebacks, e.g. `derive.py`.
    pub name: &'a str,
    /// The script source. It defines `main(args)`.
    pub code: &'a str,
}

/// Limits for one script run.
#[derive(Debug, Clone)]
pub struct RunOptions {
    /// The run is stopped (Blender is killed) after this long.
    pub timeout: Duration,
    /// Set to `true` to stop the run early (Blender only; a Painter request can't be interrupted).
    pub cancel: Option<Arc<AtomicBool>>,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(30 * 60),
            cancel: None,
        }
    }
}

impl RunOptions {
    pub fn with_timeout(timeout: Duration) -> Self {
        Self {
            timeout,
            ..Self::default()
        }
    }
}

/// What a successful script run returned.
#[derive(Debug, Clone)]
pub struct ScriptOutput<R> {
    /// The value `main(args)` returned.
    pub result: R,
    /// Process id of the app that ran the script (Painter: checked against the app's own instance).
    pub pid: u32,
    /// Version string the app reported (`bpy.app.version_string`), if it reports one.
    pub app_version: Option<String>,
    /// The end of the app's console output (Blender) or the HTTP reply (Painter), for logs.
    pub log: String,
}

/// Why finding or running a tool failed.
#[derive(Debug)]
pub enum ToolError {
    /// Reading or writing the work files failed.
    Io { context: String, source: io::Error },
    /// The executable could not be started.
    Spawn { exe: PathBuf, source: io::Error },
    /// The run took longer than [`RunOptions::timeout`] and was stopped.
    Timeout { after: Duration, log: String },
    /// The run was cancelled through [`RunOptions::cancel`].
    Cancelled { log: String },
    /// The script raised an exception; `traceback` is Python's formatted traceback.
    ScriptFailed {
        error: String,
        traceback: String,
        log: String,
    },
    /// The app exited without writing a result (crash, file that can't be opened, ...).
    NoResult { exit_code: Option<i32>, log: String },
    /// The result file or the script's return value is not what was expected.
    BadResult { message: String, log: String },
    /// The HTTP request to Painter's remote-scripting server failed.
    Remote { message: String },
    /// The script ran in another process than the expected Painter instance.
    WrongInstance { expected: u32, actual: u32 },
    /// Something already answers on Painter's remote-scripting port (the user's Painter with remote scripting
    /// on), so the app does not launch its own instance.
    PortInUse { port: u16 },
    /// The app's Painter instance exited by itself.
    Exited { code: Option<i32>, log: String },
}

impl ToolError {
    pub(crate) fn io(context: impl Into<String>, source: io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }

    /// The app's console output or reply, when there is one.
    pub fn log(&self) -> Option<&str> {
        match self {
            Self::Timeout { log, .. }
            | Self::Cancelled { log }
            | Self::ScriptFailed { log, .. }
            | Self::NoResult { log, .. }
            | Self::BadResult { log, .. }
            | Self::Exited { log, .. } => Some(log),
            _ => None,
        }
    }

    /// Fluent key of the message for the UI (`locales/en/tools.ftl`); see [`codes`].
    pub fn code(&self) -> &'static str {
        match self {
            Self::Io { .. } => codes::IO,
            Self::Spawn { .. } => codes::SPAWN,
            Self::Timeout { .. } => codes::TIMEOUT,
            Self::Cancelled { .. } => codes::CANCELLED,
            Self::ScriptFailed { .. } => codes::SCRIPT_FAILED,
            Self::NoResult { .. } => codes::NO_RESULT,
            Self::BadResult { .. } => codes::BAD_RESULT,
            Self::Remote { .. } => codes::REMOTE,
            Self::WrongInstance { .. } => codes::WRONG_INSTANCE,
            Self::PortInUse { .. } => codes::PORT_IN_USE,
            Self::Exited { .. } => codes::EXITED,
        }
    }

    /// The Fluent variables of [`ToolError::code`]'s message. `detail` is the English technical detail (for a
    /// details box), never the main text; `app` is filled by the UI from the identity.
    pub fn args(&self) -> BTreeMap<String, String> {
        let mut args = BTreeMap::new();
        match self {
            Self::Spawn { exe, .. } => {
                args.insert("exe".into(), exe.display().to_string());
            }
            Self::Timeout { after, .. } => {
                args.insert("seconds".into(), after.as_secs().to_string());
            }
            Self::PortInUse { port } => {
                args.insert("port".into(), port.to_string());
            }
            _ => {}
        }
        args.insert("detail".into(), self.to_string());
        args
    }
}

/// Fluent keys of [`ToolError`] messages (`locales/en/tools.ftl`).
pub mod codes {
    pub const IO: &str = "error-tool-io";
    /// Args: `exe`.
    pub const SPAWN: &str = "error-tool-spawn";
    /// Args: `seconds`.
    pub const TIMEOUT: &str = "error-tool-timeout";
    pub const CANCELLED: &str = "error-tool-cancelled";
    pub const SCRIPT_FAILED: &str = "error-tool-script-failed";
    pub const NO_RESULT: &str = "error-tool-no-result";
    pub const BAD_RESULT: &str = "error-tool-bad-result";
    pub const REMOTE: &str = "error-painter-remote";
    pub const WRONG_INSTANCE: &str = "error-painter-wrong-instance";
    /// Args: `port`.
    pub const PORT_IN_USE: &str = "error-painter-port-in-use";
    pub const EXITED: &str = "error-painter-exited";

    /// Every key, for the translation test.
    pub const ALL: &[&str] = &[
        IO,
        SPAWN,
        TIMEOUT,
        CANCELLED,
        SCRIPT_FAILED,
        NO_RESULT,
        BAD_RESULT,
        REMOTE,
        WRONG_INSTANCE,
        PORT_IN_USE,
        EXITED,
    ];
}

impl fmt::Display for ToolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { context, source } => write!(f, "{context}: {source}"),
            Self::Spawn { exe, source } => write!(f, "can't start {}: {source}", exe.display()),
            Self::Timeout { after, .. } => {
                write!(f, "stopped after {}s (timeout)", after.as_secs())
            }
            Self::Cancelled { .. } => f.write_str("cancelled"),
            Self::ScriptFailed {
                error, traceback, ..
            } => write!(f, "script failed: {error}\n{traceback}"),
            Self::NoResult { exit_code, log } => {
                write!(f, "exited (code {exit_code:?}) without a result\n{log}")
            }
            Self::BadResult { message, .. } => write!(f, "bad script result: {message}"),
            Self::Remote { message } => write!(f, "Painter remote scripting: {message}"),
            Self::WrongInstance { expected, actual } => write!(
                f,
                "script ran in process {actual}, not in the app's Painter instance {expected}"
            ),
            Self::PortInUse { port } => write!(
                f,
                "something already answers on localhost:{port} (a Painter with remote scripting on)"
            ),
            Self::Exited { code, .. } => write!(f, "Painter exited (code {code:?})"),
        }
    }
}

impl std::error::Error for ToolError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } | Self::Spawn { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// The file both script wrappers write: `{"ok", "pid", "app", "result" | "error" + "traceback"}`.
#[derive(Debug, Deserialize)]
struct ResultEnvelope {
    ok: bool,
    #[serde(default)]
    pid: u32,
    #[serde(default)]
    app: Option<String>,
    #[serde(default)]
    result: serde_json::Value,
    #[serde(default)]
    error: String,
    #[serde(default)]
    traceback: String,
}

impl ResultEnvelope {
    /// Reads the result file; `Ok(None)` when it was not written.
    fn read(path: &std::path::Path, log: &str) -> Result<Option<Self>, ToolError> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(ToolError::io(format!("reading {}", path.display()), e)),
        };
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|e| ToolError::BadResult {
                message: format!("{}: {e}", path.display()),
                log: log.to_owned(),
            })
    }

    fn into_output<R: serde::de::DeserializeOwned>(
        self,
        log: String,
    ) -> Result<ScriptOutput<R>, ToolError> {
        if !self.ok {
            return Err(ToolError::ScriptFailed {
                error: self.error,
                traceback: self.traceback,
                log,
            });
        }
        match serde_json::from_value(self.result) {
            Ok(result) => Ok(ScriptOutput {
                result,
                pid: self.pid,
                app_version: self.app,
                log,
            }),
            Err(e) => Err(ToolError::BadResult {
                message: format!("unexpected return value: {e}"),
                log,
            }),
        }
    }
}

/// Writes `contents` to `dir/name` and returns the path.
fn write_work_file(
    dir: &std::path::Path,
    name: &str,
    contents: &str,
) -> Result<PathBuf, ToolError> {
    let path = dir.join(name);
    std::fs::write(&path, contents)
        .map_err(|e| ToolError::io(format!("writing {}", path.display()), e))?;
    Ok(path)
}

/// Removes a stale file from an earlier run, so it can't be taken for this run's result.
fn remove_stale(path: &std::path::Path) -> Result<(), ToolError> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            Err(ToolError::io(format!("removing {}", path.display()), e))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_support() {
        let v = |s| Version::parse(s);
        assert_eq!(Tool::Blender.support(v("5.1.2")), Support::Supported);
        assert_eq!(Tool::Blender.support(v("4.5.0")), Support::Unsupported);
        assert_eq!(Tool::Blender.support(v("6.0")), Support::Unsupported);
        assert_eq!(Tool::Painter.support(v("11.0.2")), Support::Supported);
        assert_eq!(Tool::Painter.support(v("12.1")), Support::Supported);
        assert_eq!(Tool::Painter.support(v("10.1")), Support::Unsupported);
        assert_eq!(Tool::Painter.support(None), Support::Unknown);
    }

    #[test]
    fn every_error_code_is_translated() {
        let ftl = include_str!("../../../../locales/en/tools.ftl");
        for key in codes::ALL.iter().chain(painter_session::codes::ALL) {
            assert!(
                ftl.lines().any(|l| l.starts_with(&format!("{key} ="))),
                "{key} missing from locales/en/tools.ftl"
            );
        }
    }

    #[test]
    fn envelope_to_output() {
        let ok: ResultEnvelope =
            serde_json::from_str(r#"{"ok":true,"pid":7,"app":"5.1.2","result":{"a":1}}"#).unwrap();
        let out: ScriptOutput<serde_json::Value> = ok.into_output(String::new()).unwrap();
        assert_eq!(out.result["a"], 1);
        assert_eq!(out.pid, 7);

        let failed: ResultEnvelope = serde_json::from_str(
            r#"{"ok":false,"error":"ValueError: x","traceback":"Traceback ..."}"#,
        )
        .unwrap();
        let err = failed
            .into_output::<serde_json::Value>(String::new())
            .unwrap_err();
        assert!(
            matches!(err, ToolError::ScriptFailed { ref error, .. } if error == "ValueError: x")
        );
    }
}
