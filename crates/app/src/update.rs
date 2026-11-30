//! The seam where the updater plugs in (doc/distribution.md, updates) and what the UI keeps of it.
//!
//! The UI only knows the [`UpdateService`] trait: check for a newer release, download and verify it, install it.
//! [`CoreUpdates`] (the one [`default_updates`] returns) runs `avipack_core::update` against GitHub;
//! `StubUpdates` is a test-only fake with no network. Checks and downloads run off the UI thread as [`Job`]s, apart
//! from the project's own step (`AppState::job`), so a check on start never blocks reading or building.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use avipack_core::update::{self, Restart, UpdateError, UpdateInfo, Updater};
use eframe::egui;

use crate::jobs::{Job, JobError, Message};

/// Checks, downloads and installs updates. Runs on a worker thread.
pub trait UpdateService: Send + Sync {
    /// The newest release above this version, or `None` when this is the newest.
    fn check(&self) -> Result<Option<UpdateInfo>, UpdateError>;

    /// Downloads and verifies `update`, writes its binary into `dir` and returns its path. `progress` gets the
    /// bytes received and the size (when known); returning `false` stops with [`UpdateError::Cancelled`].
    fn download(
        &self,
        update: &UpdateInfo,
        dir: &Path,
        progress: &mut dyn FnMut(u64, Option<u64>) -> bool,
    ) -> Result<PathBuf, UpdateError>;

    /// Replaces the running executable with `binary`. The [`Restart`] starts the new one (`None`: nothing to
    /// start, the test fake).
    fn install(&self, binary: &Path) -> Result<Option<Restart>, UpdateError>;
}

/// The real updater: GitHub releases, the key built into the app.
pub struct CoreUpdates;

impl UpdateService for CoreUpdates {
    fn check(&self) -> Result<Option<UpdateInfo>, UpdateError> {
        Updater::for_this_app()?.check()
    }

    fn download(
        &self,
        update: &UpdateInfo,
        dir: &Path,
        progress: &mut dyn FnMut(u64, Option<u64>) -> bool,
    ) -> Result<PathBuf, UpdateError> {
        Updater::for_this_app()?.download_with_progress(update, dir, progress)
    }

    fn install(&self, binary: &Path) -> Result<Option<Restart>, UpdateError> {
        update::install(binary).map(Some)
    }
}

pub fn default_updates() -> Arc<dyn UpdateService> {
    Arc::new(CoreUpdates)
}

/// What the updater did last.
#[derive(Debug, Default)]
pub enum Phase {
    /// Nothing checked yet.
    #[default]
    Idle,
    Checking,
    /// The last check found nothing newer.
    UpToDate,
    /// No updates are published for this build (no release key, no public releases): a quiet notice.
    Unavailable(Message),
    /// The check failed.
    CheckFailed(Message),
    /// A newer release was found ([`Updates::available`]).
    Found,
    /// The user clicked install: downloading, verifying, replacing.
    Downloading,
    /// Downloading or installing failed; the found release can be tried again.
    InstallFailed(Message),
    /// Installed; the new version is starting and this one closes.
    Restarting,
}

/// What a finished update job hands back. Errors stay [`UpdateError`]s so the UI can tell a quiet one.
pub enum Outcome {
    Checked(Result<Option<UpdateInfo>, UpdateError>),
    Installed(Result<Option<Restart>, UpdateError>),
}

/// The updater's state in the UI.
pub struct Updates {
    pub phase: Phase,
    /// The newer release the last check found.
    pub available: Option<Box<UpdateInfo>>,
    /// The update dialog (release notes, install) is open.
    pub dialog_open: bool,
    /// The running check or download.
    pub job: Option<Job<Outcome>>,
    service: Arc<dyn UpdateService>,
    /// The check on start was considered (it runs once, if the setting is on).
    started: bool,
    /// Open the dialog when the running check finds a release (a check the user asked for).
    show_when_found: bool,
}

impl Updates {
    pub fn new(service: Arc<dyn UpdateService>) -> Self {
        Self {
            phase: Phase::Idle,
            available: None,
            dialog_open: false,
            job: None,
            service,
            started: false,
            show_when_found: false,
        }
    }

    #[cfg(test)]
    pub fn set_service(&mut self, service: Arc<dyn UpdateService>) {
        self.service = service;
    }

    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// The check on start: runs once per app start when `enabled` (the setting) is on. Its result is quiet: a found
    /// release shows in the top bar, a failure only in the settings.
    pub fn check_on_start(&mut self, enabled: bool, repaint: Option<egui::Context>) {
        if std::mem::replace(&mut self.started, true) || !enabled {
            return;
        }
        self.start_check(repaint, false);
    }

    /// "Check now": a found release opens the update dialog.
    pub fn check(&mut self, repaint: Option<egui::Context>) {
        self.start_check(repaint, true);
    }

    fn start_check(&mut self, repaint: Option<egui::Context>, show: bool) {
        if self.busy() {
            return;
        }
        self.phase = Phase::Checking;
        self.show_when_found = show;
        let service = self.service.clone();
        self.job = Some(Job::spawn(
            Message::new("job-update-check"),
            repaint,
            move |_| Ok(Outcome::Checked(service.check())),
        ));
    }

    /// Downloads, verifies and installs the found release into `dir` (the app cache); then the app restarts.
    pub fn install(&mut self, dir: PathBuf, repaint: Option<egui::Context>) {
        let Some(info) = self.available.clone() else {
            return;
        };
        if self.busy() {
            return;
        }
        self.phase = Phase::Downloading;
        let service = self.service.clone();
        self.job = Some(Job::spawn(
            Message::new("job-update-download"),
            repaint,
            move |ctx| {
                let downloaded = service.download(&info, &dir, &mut |received, total| {
                    let fraction = total.map(|t| (received as f32 / t.max(1) as f32).min(1.0));
                    let step = match total {
                        Some(t) => Message::new("update-downloading")
                            .arg("received", megabytes(received))
                            .arg("total", megabytes(t)),
                        None => Message::new("update-downloading-unknown")
                            .arg("received", megabytes(received)),
                    };
                    ctx.progress(fraction, step);
                    !ctx.is_cancelled()
                });
                let binary = match downloaded {
                    Err(UpdateError::Cancelled) => return Err(JobError::Cancelled),
                    Err(e) => return Ok(Outcome::Installed(Err(e))),
                    Ok(b) => b,
                };
                // Last chance to stop: after this the executable is replaced.
                if ctx.is_cancelled() {
                    let _ = std::fs::remove_file(&binary);
                    return Err(JobError::Cancelled);
                }
                ctx.progress(None, Message::new("update-installing"));
                Ok(Outcome::Installed(service.install(&binary)))
            },
        ));
    }

    pub fn cancel(&mut self) {
        if let Some(job) = &mut self.job {
            job.cancel();
        }
    }

    /// Called once per frame: takes the running job's result. After an install, starts the new version and asks
    /// the window (`ctx`) to close.
    pub fn poll(&mut self, ctx: Option<&egui::Context>) {
        let Some(job) = &mut self.job else {
            return;
        };
        let Some(result) = job.poll() else {
            return;
        };
        self.job = None;
        match result {
            Ok(Outcome::Checked(Ok(Some(info)))) => {
                self.available = Some(Box::new(info));
                self.phase = Phase::Found;
                if self.show_when_found {
                    self.dialog_open = true;
                }
            }
            Ok(Outcome::Checked(Ok(None))) => {
                self.available = None;
                self.phase = Phase::UpToDate;
            }
            Ok(Outcome::Checked(Err(e))) => {
                self.phase = if e.is_unavailable() {
                    Phase::Unavailable(error_message(&e))
                } else {
                    Phase::CheckFailed(error_message(&e))
                };
            }
            Ok(Outcome::Installed(Ok(restart))) => {
                self.phase = Phase::Restarting;
                if let Some(r) = restart {
                    match r.spawn() {
                        Ok(()) => {
                            if let Some(ctx) = ctx {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                        Err(e) => {
                            self.phase = Phase::InstallFailed(
                                Message::new("update-error-restart").arg("detail", e.to_string()),
                            );
                        }
                    }
                }
            }
            Ok(Outcome::Installed(Err(e))) => {
                self.phase = Phase::InstallFailed(error_message(&e));
            }
            Err(JobError::Cancelled) => {
                self.phase = if self.available.is_some() {
                    Phase::Found
                } else {
                    Phase::Idle
                };
            }
            Err(JobError::Failed(m)) => {
                self.phase = if matches!(self.phase, Phase::Checking) {
                    Phase::CheckFailed(m)
                } else {
                    Phase::InstallFailed(m)
                };
            }
        }
    }
}

/// Bytes as megabytes with one decimal, for the download progress.
fn megabytes(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / (1024.0 * 1024.0))
}

/// The translated message for an update error (doc/distribution.md, updates).
pub fn error_message(e: &UpdateError) -> Message {
    match e {
        UpdateError::NoReleaseKey => Message::new("update-error-no-key"),
        UpdateError::InvalidPublicKey(d) => {
            Message::new("update-error-invalid-key").arg("detail", d.clone())
        }
        UpdateError::Http { status: 404, .. } => Message::new("update-error-not-found"),
        UpdateError::Http { status, .. } => {
            Message::new("update-error-http").arg("status", status.to_string())
        }
        UpdateError::Network { message, .. } => {
            Message::new("update-error-network").arg("detail", message.clone())
        }
        UpdateError::TooLarge { .. } => Message::new("update-error-too-large"),
        UpdateError::ReleaseData(d) => {
            Message::new("update-error-release-data").arg("detail", d.clone())
        }
        UpdateError::NoAssetForTarget { version, target } => Message::new("update-error-no-asset")
            .arg("version", version.to_string())
            .arg("target", format!("{} {}", target.os, target.arch)),
        UpdateError::MissingSignature { asset } => {
            Message::new("update-error-no-signature").arg("file", asset.clone())
        }
        UpdateError::SizeMismatch { asset, .. } => {
            Message::new("update-error-size").arg("file", asset.clone())
        }
        UpdateError::BadSignature(d) => {
            Message::new("update-error-bad-signature").arg("detail", d.clone())
        }
        UpdateError::SignedNameMismatch { expected, .. } => {
            Message::new("update-error-signed-name").arg("file", expected.clone())
        }
        UpdateError::Archive(d) => Message::new("update-error-archive").arg("detail", d.clone()),
        UpdateError::BinaryNotFound { archive, binary } => Message::new("update-error-no-binary")
            .arg("file", archive.clone())
            .arg("binary", binary.clone()),
        UpdateError::Io(e) => Message::new("update-error-io").arg("detail", e.to_string()),
        UpdateError::Cancelled => Message::new("update-cancelled"),
    }
}

/// A fake updater for tests: no network, nothing replaced.
#[cfg(test)]
pub struct StubUpdates {
    /// What `check` answers: a release with this version, or the error made by the function.
    pub newer: Option<&'static str>,
    pub fail: Option<fn() -> UpdateError>,
    /// Pause per download step, so progress and cancel can be seen.
    pub step: std::time::Duration,
    /// Set by `install`.
    pub installed: std::sync::atomic::AtomicBool,
}

#[cfg(test)]
impl StubUpdates {
    pub fn none() -> Self {
        Self {
            newer: None,
            fail: None,
            step: std::time::Duration::ZERO,
            installed: Default::default(),
        }
    }

    pub fn info(version: &str) -> UpdateInfo {
        let asset = |name: String| update::Asset {
            browser_download_url: format!("https://example.invalid/{name}"),
            size: 4,
            name,
        };
        UpdateInfo {
            version: semver_version(version),
            tag: format!("v{version}"),
            title: format!("Release {version}"),
            notes: "- faster export\n- new toggles".to_owned(),
            page_url: format!("https://example.invalid/releases/v{version}"),
            archive: asset(format!("app-{version}.zip")),
            signature: asset(format!("app-{version}.zip.minisig")),
        }
    }
}

#[cfg(test)]
fn semver_version(v: &str) -> semver::Version {
    semver::Version::parse(v).unwrap()
}

#[cfg(test)]
impl UpdateService for StubUpdates {
    fn check(&self) -> Result<Option<UpdateInfo>, UpdateError> {
        if let Some(f) = self.fail {
            return Err(f());
        }
        Ok(self.newer.map(Self::info))
    }

    fn download(
        &self,
        update: &UpdateInfo,
        dir: &Path,
        progress: &mut dyn FnMut(u64, Option<u64>) -> bool,
    ) -> Result<PathBuf, UpdateError> {
        let total = update.archive.size;
        for received in 0..=total {
            if !progress(received, Some(total)) {
                return Err(UpdateError::Cancelled);
            }
            std::thread::sleep(self.step);
        }
        std::fs::create_dir_all(dir)?;
        let path = dir.join("new-binary");
        std::fs::write(&path, b"new")?;
        Ok(path)
    }

    fn install(&self, binary: &Path) -> Result<Option<Restart>, UpdateError> {
        std::fs::remove_file(binary)?;
        self.installed
            .store(true, std::sync::atomic::Ordering::Relaxed);
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait(u: &mut Updates) {
        let start = Instant::now();
        while u.busy() {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "update job hangs"
            );
            std::thread::sleep(Duration::from_millis(5));
            u.poll(None);
        }
    }

    #[test]
    fn every_error_has_a_translation() {
        let i18n = avipack_i18n::Localizer::new("en");
        let target = update::Target::current();
        let errors = [
            UpdateError::NoReleaseKey,
            UpdateError::InvalidPublicKey("x".into()),
            UpdateError::Http {
                url: "u".into(),
                status: 404,
            },
            UpdateError::Http {
                url: "u".into(),
                status: 500,
            },
            UpdateError::Network {
                url: "u".into(),
                message: "m".into(),
            },
            UpdateError::TooLarge {
                url: "u".into(),
                limit: 1,
            },
            UpdateError::ReleaseData("x".into()),
            UpdateError::NoAssetForTarget {
                version: semver_version("2.0.0"),
                target,
            },
            UpdateError::MissingSignature { asset: "a".into() },
            UpdateError::SizeMismatch {
                asset: "a".into(),
                expected: 1,
                actual: 2,
            },
            UpdateError::BadSignature("x".into()),
            UpdateError::SignedNameMismatch {
                expected: "a".into(),
                signed: None,
            },
            UpdateError::Archive("x".into()),
            UpdateError::BinaryNotFound {
                archive: "a".into(),
                binary: "b".into(),
            },
            UpdateError::Io(std::io::Error::other("x")),
            UpdateError::Cancelled,
        ];
        let mut keys = std::collections::HashSet::new();
        for e in &errors {
            let m = error_message(e);
            assert!(i18n.has(m.key), "{} missing from locales/en", m.key);
            keys.insert(m.key);
        }
        // One message per variant (and 404 on its own).
        assert_eq!(keys.len(), errors.len());
    }

    #[test]
    fn check_then_install() {
        let stub = Arc::new(StubUpdates {
            newer: Some("9.0.0"),
            ..StubUpdates::none()
        });
        let mut u = Updates::new(stub.clone());
        u.check_on_start(true, None);
        assert!(u.busy());
        wait(&mut u);
        assert!(matches!(u.phase, Phase::Found));
        // A check on start does not open the dialog, and runs only once.
        assert!(!u.dialog_open);
        u.check_on_start(true, None);
        assert!(!u.busy());

        let dir = tempfile::tempdir().unwrap();
        u.install(dir.path().join("update"), None);
        wait(&mut u);
        assert!(matches!(u.phase, Phase::Restarting));
        assert!(stub.installed.load(std::sync::atomic::Ordering::Relaxed));
    }

    #[test]
    fn a_missing_release_key_is_quiet() {
        let mut u = Updates::new(Arc::new(StubUpdates {
            fail: Some(|| UpdateError::NoReleaseKey),
            ..StubUpdates::none()
        }));
        u.check(None);
        wait(&mut u);
        assert!(matches!(u.phase, Phase::Unavailable(_)));
        // Turned off: no check on start.
        let mut u = Updates::new(Arc::new(StubUpdates::none()));
        u.check_on_start(false, None);
        assert!(!u.busy());
        assert!(matches!(u.phase, Phase::Idle));
    }
}
