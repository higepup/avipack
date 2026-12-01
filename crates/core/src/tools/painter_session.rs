//! The app's own Substance 3D Painter instance (doc/app_control.md, Painter row).
//!
//! [`PainterSession::start`] refuses when anything already answers on the remote-scripting port (the user's
//! Painter with remote scripting on would get our requests), launches Painter with `--enable-remote-scripting`
//! and waits until it answers and is idle. Every request after that is checked against the child's process id
//! ([`PainterRemote::expect_pid`]); a mismatch ends the session, so nothing more is sent to a Painter the app
//! did not start. [`PainterSession::open_copy`] copies the user's `.spp` into the work folder and opens the copy;
//! the original is only read. [`PainterSession::close`] closes the copy without saving and quits Painter.
//!
//! Timeouts and cancellation stop the instance: a Painter request can't be interrupted, so the app ends its own
//! process instead. That never touches the user's file, only the copy.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::painter::PainterRemote;
use super::{RunOptions, Script, ScriptOutput, ToolError};
use crate::derived::{Severity, Subject, Warning};

/// Reports whether Painter is idle and which project is open (read-only).
pub const STATUS: Script<'static> = Script {
    name: "status.py",
    code: include_str!("../../../../scripts/painter/status.py"),
};

/// Opens the copy of a project.
pub const OPEN_PROJECT: Script<'static> = Script {
    name: "open_project.py",
    code: include_str!("../../../../scripts/painter/open_project.py"),
};

/// Closes the project without saving, optionally quits Painter.
pub const CLOSE_PROJECT: Script<'static> = Script {
    name: "close_project.py",
    code: include_str!("../../../../scripts/painter/close_project.py"),
};

/// Fluent keys of the warnings this module writes (`locales/en/tools.ftl`).
pub mod codes {
    /// The original `.spp` is open in another Painter; unsaved changes there are not in the copy. Args: `file`.
    pub const ORIGINAL_OPEN: &str = "warn-painter-original-open";

    /// Every key, for the translation test.
    pub const ALL: &[&str] = &[ORIGINAL_OPEN];
}

/// How to start Painter.
#[derive(Debug, Clone)]
pub struct PainterLaunch {
    /// The Painter executable.
    pub exe: PathBuf,
    /// Command-line arguments; `--enable-remote-scripting` by default.
    pub args: Vec<OsString>,
    /// Where the remote-scripting server will listen (`localhost:60041`; tests use another port).
    pub remote: PainterRemote,
    /// How long Painter may take to start and answer.
    pub startup_timeout: Duration,
    /// How long a status probe may take.
    pub probe_timeout: Duration,
    /// Pause between startup / idle checks.
    pub poll_interval: Duration,
    /// How long Painter gets to quit by itself after [`PainterSession::close`] before it is ended.
    pub quit_timeout: Duration,
}

impl PainterLaunch {
    pub fn new(exe: impl Into<PathBuf>) -> Self {
        Self {
            exe: exe.into(),
            args: vec!["--enable-remote-scripting".into()],
            remote: PainterRemote::new(),
            startup_timeout: Duration::from_secs(10 * 60),
            probe_timeout: Duration::from_secs(60),
            poll_interval: Duration::from_millis(500),
            quit_timeout: Duration::from_secs(30),
        }
    }
}

/// What [`STATUS`] reports.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PainterStatus {
    pub project_open: bool,
    pub file_path: Option<String>,
    pub busy: bool,
    /// Idle and, with a project open, ready to work with.
    pub ready: bool,
}

/// The copy [`PainterSession::open_copy`] opened.
#[derive(Debug, Clone)]
pub struct OpenedProject {
    /// The copy in the work folder.
    pub copy: PathBuf,
    /// E.g. the original is open in another Painter ([`codes::ORIGINAL_OPEN`]).
    pub warnings: Vec<Warning>,
}

/// A running Painter the app launched. Dropping it ends the process.
#[derive(Debug)]
pub struct PainterSession {
    child: Child,
    pid: u32,
    /// File name of the executable, to find other Painter processes.
    exe_name: String,
    remote: PainterRemote,
    work_dir: PathBuf,
    poll_interval: Duration,
    probe_timeout: Duration,
    quit_timeout: Duration,
    runs: u32,
    /// Projects opened so far; each copy gets its own `project/<n>/` folder.
    opened: u32,
    /// Set after a PID mismatch, a timeout or a cancel: no request is sent any more.
    stopped: bool,
}

impl PainterSession {
    /// Launches the app's own Painter and waits until it answers and is idle.
    ///
    /// `work_dir` (in the cache) holds the project copy, one folder per script run and `painter.log`. Fails with
    /// [`ToolError::PortInUse`] without launching anything when the port is already taken.
    pub fn start(
        launch: &PainterLaunch,
        work_dir: &Path,
        cancel: Option<Arc<AtomicBool>>,
    ) -> Result<Self, ToolError> {
        if launch.remote.is_listening(Duration::from_millis(500)) {
            return Err(ToolError::PortInUse {
                port: launch.remote.port(),
            });
        }
        std::fs::create_dir_all(work_dir)
            .map_err(|e| ToolError::io(format!("creating {}", work_dir.display()), e))?;
        let log_path = work_dir.join("painter.log");
        let log = std::fs::File::create(&log_path)
            .map_err(|e| ToolError::io(format!("creating {}", log_path.display()), e))?;
        let log_err = log
            .try_clone()
            .map_err(|e| ToolError::io(format!("opening {}", log_path.display()), e))?;
        let child = Command::new(&launch.exe)
            .args(&launch.args)
            .current_dir(work_dir)
            .stdin(Stdio::null())
            .stdout(log)
            .stderr(log_err)
            .spawn()
            .map_err(|source| ToolError::Spawn {
                exe: launch.exe.clone(),
                source,
            })?;
        let pid = child.id();
        let mut session = Self {
            child,
            pid,
            exe_name: launch
                .exe
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            remote: launch.remote.clone().expect_pid(pid),
            work_dir: work_dir.to_owned(),
            poll_interval: launch.poll_interval,
            probe_timeout: launch.probe_timeout,
            quit_timeout: launch.quit_timeout,
            runs: 0,
            opened: 0,
            stopped: false,
        };
        let options = RunOptions {
            timeout: launch.startup_timeout,
            cancel,
        };
        session.wait_until_answering(&options)?;
        session.wait_until_idle(&options)?;
        Ok(session)
    }

    /// Process id of the instance.
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Polls until the instance answers a status probe from its own process.
    fn wait_until_answering(&mut self, options: &RunOptions) -> Result<(), ToolError> {
        let deadline = Instant::now() + options.timeout;
        loop {
            self.check_alive_and_limits(options, deadline)?;
            if self.remote.is_listening(Duration::from_millis(500)) {
                match self.request::<_, PainterStatus>(&STATUS, &(), self.probe_timeout, options) {
                    Ok(_) => return Ok(()),
                    // Still starting: the port is open before the server answers.
                    Err(ToolError::Remote { .. } | ToolError::NoResult { .. }) => {}
                    Err(e) => return Err(e),
                }
            }
            thread::sleep(self.poll_interval);
        }
    }

    /// Polls [`STATUS`] until Painter is idle (and an open project is ready); returns the last status.
    pub fn wait_until_idle(&mut self, options: &RunOptions) -> Result<PainterStatus, ToolError> {
        let deadline = Instant::now() + options.timeout;
        loop {
            self.check_alive_and_limits(options, deadline)?;
            let status = self
                .request::<_, PainterStatus>(&STATUS, &(), self.probe_timeout, options)?
                .result;
            if status.ready {
                return Ok(status);
            }
            thread::sleep(self.poll_interval);
        }
    }

    /// Copies `spp` into the work folder, opens the copy and waits until it is ready. The original is only
    /// read.
    ///
    /// A project opened before is closed first (without saving), and every copy gets a folder of its own: Painter
    /// may still hold the earlier copy's files, which Windows does not let anyone delete. The whole work folder
    /// is removed once the session ends.
    pub fn open_copy(
        &mut self,
        spp: &Path,
        options: &RunOptions,
    ) -> Result<OpenedProject, ToolError> {
        if self.opened > 0 {
            self.run::<_, serde_json::Value>(
                &CLOSE_PROJECT,
                &serde_json::json!({"quit": false}),
                options,
            )?;
            self.wait_until_idle(options)?;
        }
        self.opened += 1;
        let dir = self.work_dir.join("project").join(self.opened.to_string());
        std::fs::create_dir_all(&dir)
            .map_err(|e| ToolError::io(format!("creating {}", dir.display()), e))?;
        let name = spp.file_name().map_or_else(
            || "project.spp".into(),
            |n| crate::storage::fsutil::safe_file_name(&n.to_string_lossy()),
        );
        let copy = dir.join(name);
        std::fs::copy(spp, &copy).map_err(|e| {
            ToolError::io(
                format!("copying {} to {}", spp.display(), copy.display()),
                e,
            )
        })?;
        let warnings = original_open_warnings(spp, &self.exe_name, self.pid);

        #[derive(Serialize)]
        struct Args<'a> {
            path: &'a str,
        }
        let path = copy.to_string_lossy().replace('\\', "/");
        self.run::<_, serde_json::Value>(&OPEN_PROJECT, &Args { path: &path }, options)?;
        let status = self.wait_until_idle(options)?;
        if !status.project_open {
            return Err(ToolError::BadResult {
                message: format!("Painter did not open {}", copy.display()),
                log: String::new(),
            });
        }
        Ok(OpenedProject { copy, warnings })
    }

    /// Runs `script` in the instance, in a fresh folder under the work folder. Timeout and cancel end the
    /// instance.
    pub fn run<A: Serialize + ?Sized + Sync, R: DeserializeOwned + Send>(
        &mut self,
        script: &Script<'_>,
        args: &A,
        options: &RunOptions,
    ) -> Result<ScriptOutput<R>, ToolError> {
        self.request(script, args, options.timeout, options)
    }

    /// Closes the open project without saving and quits Painter (ended if it does not quit in time).
    pub fn close(mut self) -> Result<(), ToolError> {
        let mut result = Ok(());
        if !self.stopped && self.child.try_wait().ok().flatten().is_none() {
            let options = RunOptions::with_timeout(self.probe_timeout);
            let reply = self.request::<_, serde_json::Value>(
                &CLOSE_PROJECT,
                &serde_json::json!({"quit": true}),
                self.probe_timeout,
                &options,
            );
            let quitting = matches!(&reply, Ok(out) if out.result["quitting"] == true);
            result = reply.map(|_| ());
            let deadline = Instant::now() + self.quit_timeout;
            while quitting && Instant::now() < deadline {
                if self.child.try_wait().ok().flatten().is_some() {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
        self.end();
        result
    }

    fn request<A: Serialize + ?Sized + Sync, R: DeserializeOwned + Send>(
        &mut self,
        script: &Script<'_>,
        args: &A,
        timeout: Duration,
        options: &RunOptions,
    ) -> Result<ScriptOutput<R>, ToolError> {
        if self.stopped {
            return Err(ToolError::Remote {
                message: "the app's Painter instance was stopped".into(),
            });
        }
        self.runs += 1;
        let run_dir = self.work_dir.join("runs").join(self.runs.to_string());
        std::fs::create_dir_all(&run_dir)
            .map_err(|e| ToolError::io(format!("creating {}", run_dir.display()), e))?;
        let deadline = Instant::now() + timeout.min(options.timeout);
        let remote = self.remote.clone();
        let outcome = thread::scope(|scope| {
            let (tx, rx) = mpsc::channel();
            let run_dir = &run_dir;
            // The HTTP timeout is a backstop; the loop below ends the request (and Painter) at the deadline.
            let http_timeout = timeout + Duration::from_secs(5);
            scope.spawn(move || {
                let _ = tx.send(remote.run::<A, R>(script, args, run_dir, http_timeout));
            });
            loop {
                match rx.recv_timeout(Duration::from_millis(50)) {
                    Ok(result) => return result,
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        return Err(ToolError::Remote {
                            message: "request thread ended without an answer".into(),
                        });
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
                let stop = if is_cancelled(options) {
                    Some(ToolError::Cancelled { log: String::new() })
                } else if Instant::now() >= deadline {
                    Some(ToolError::Timeout {
                        after: timeout.min(options.timeout),
                        log: String::new(),
                    })
                } else {
                    None
                };
                if let Some(stop) = stop {
                    // Ending our own process drops the connection, so the request thread returns.
                    self.end();
                    let _ = rx.recv();
                    return Err(stop);
                }
            }
        });
        if matches!(outcome, Err(ToolError::WrongInstance { .. })) {
            self.end();
        }
        outcome
    }

    fn check_alive_and_limits(
        &mut self,
        options: &RunOptions,
        deadline: Instant,
    ) -> Result<(), ToolError> {
        if let Ok(Some(status)) = self.child.try_wait() {
            self.stopped = true;
            return Err(ToolError::Exited {
                code: status.code(),
                log: self.log_tail(),
            });
        }
        if is_cancelled(options) {
            self.end();
            return Err(ToolError::Cancelled {
                log: self.log_tail(),
            });
        }
        if Instant::now() >= deadline {
            self.end();
            return Err(ToolError::Timeout {
                after: options.timeout,
                log: self.log_tail(),
            });
        }
        Ok(())
    }

    fn log_tail(&self) -> String {
        let text = std::fs::read(self.work_dir.join("painter.log")).unwrap_or_default();
        let start = text.len().saturating_sub(16 * 1024);
        String::from_utf8_lossy(&text[start..]).into_owned()
    }

    /// Ends the process; no request is sent afterwards.
    fn end(&mut self) {
        self.stopped = true;
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}

impl Drop for PainterSession {
    fn drop(&mut self) {
        self.end();
    }
}

fn is_cancelled(options: &RunOptions) -> bool {
    options
        .cancel
        .as_ref()
        .is_some_and(|c| c.load(Ordering::Relaxed))
}

/// Warns when another Painter has a project of the same name open: changes not saved there are not in the copy.
///
/// Windows only, from the window titles (`Adobe Substance 3D Painter - <project name>`) that `tasklist` lists;
/// Painter itself is not contacted. Elsewhere there is no cheap way to see it, so nothing is reported.
pub fn original_open_warnings(spp: &Path, image_name: &str, own_pid: u32) -> Vec<Warning> {
    let titles = window_titles(image_name, own_pid);
    let Some(stem) = spp.file_stem().map(|s| s.to_string_lossy().to_lowercase()) else {
        return Vec::new();
    };
    if !titles.iter().any(|t| title_names_project(t, &stem)) {
        return Vec::new();
    }
    let file = spp
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    vec![Warning {
        severity: Severity::Warning,
        code: codes::ORIGINAL_OPEN.into(),
        args: [("file".to_owned(), file)].into(),
        subject: Some(Subject::Texture {
            path: spp.to_string_lossy().into_owned(),
        }),
    }]
}

/// Whether a Painter window title shows the project `stem` (lowercase); a trailing `*` (unsaved) is ignored.
fn title_names_project(title: &str, stem: &str) -> bool {
    title
        .rsplit_once(" - ")
        .map(|(_, name)| name.trim().trim_end_matches('*').trim().to_lowercase())
        .is_some_and(|name| name == stem || name.strip_suffix(".spp") == Some(stem))
}

#[cfg(windows)]
fn window_titles(image_name: &str, own_pid: u32) -> Vec<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = Command::new("tasklist")
        .args(["/v", "/fo", "csv", "/nh", "/fi"])
        .arg(format!("imagename eq {image_name}"))
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .output();
    let Ok(output) = output else {
        return Vec::new();
    };
    parse_tasklist(&String::from_utf8_lossy(&output.stdout), own_pid)
}

#[cfg(not(windows))]
fn window_titles(_image_name: &str, _own_pid: u32) -> Vec<String> {
    Vec::new()
}

/// Window titles from `tasklist /v /fo csv /nh` lines (PID is field 2, the title the last one), without `own_pid`.
#[cfg_attr(not(windows), allow(dead_code))]
fn parse_tasklist(text: &str, own_pid: u32) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let fields = csv_fields(line);
            let pid: u32 = fields.get(1)?.parse().ok()?;
            (fields.len() >= 9 && pid != own_pid).then(|| fields.last().cloned())?
        })
        .collect()
}

#[cfg_attr(not(windows), allow(dead_code))]
fn csv_fields(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut chars = line.trim_end().chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                current.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => fields.push(std::mem::take(&mut current)),
            c => current.push(c),
        }
    }
    fields.push(current);
    fields
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_titles_from_tasklist() {
        let text = concat!(
            "\"Adobe Substance 3D Painter.exe\",\"48604\",\"Console\",\"1\",\"356,036 K\",\"Running\",",
            "\"PC\\user\",\"0:14:22\",\"Adobe Substance 3D Painter - Dergal*\"\r\n",
            "\"Adobe Substance 3D Painter.exe\",\"7\",\"Console\",\"1\",\"1 K\",\"Running\",\"PC\\user\",",
            "\"0:00:01\",\"Adobe Substance 3D Painter - Ours\"\r\n",
            "INFO: No tasks are running which match the specified criteria.\r\n",
        );
        assert_eq!(
            parse_tasklist(text, 7),
            vec!["Adobe Substance 3D Painter - Dergal*"]
        );
    }

    #[test]
    fn project_names_in_titles() {
        assert!(title_names_project(
            "Adobe Substance 3D Painter - Dergal",
            "dergal"
        ));
        assert!(title_names_project(
            "Adobe Substance 3D Painter - dergal.spp*",
            "dergal"
        ));
        assert!(!title_names_project(
            "Adobe Substance 3D Painter - Dergal2",
            "dergal"
        ));
        assert!(!title_names_project("Adobe Substance 3D Painter", "dergal"));
    }
}
