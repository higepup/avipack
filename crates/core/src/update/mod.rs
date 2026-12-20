//! Self-update from GitHub releases (doc/distribution.md, updates).
//!
//! The flow, each step started by the UI:
//! 1. [`Updater::check`]: read the repo's releases, pick the newest one above this version with an archive for
//!    this OS / architecture, and return its version and release notes ([`UpdateInfo`]).
//! 2. [`Updater::download`] (after the user's click): download the archive and its `.minisig` signature,
//!    verify it with the public key built into the app, unpack the binary into a folder the caller gives.
//! 3. [`install`]: replace the running executable with the new binary; [`Restart::spawn`] starts it, then
//!    the caller exits.
//!
//! This is the app's only network access. All of it goes through [`HttpClient`], so tests use a local server.

mod archive;
mod http;
mod release;
mod verify;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::process::Command;

use semver::Version;

pub use archive::extract_binary;
pub use http::{HttpClient, UreqClient};
pub use release::{
    Asset, Release, SIGNATURE_SUFFIX, Target, newest_release, pick_asset, tag_version,
};
pub use verify::verify_signature;

use crate::identity;

/// The minisign public key release assets are signed with (the base64 key line of the `.pub` file).
///
/// PLACEHOLDER: no release key exists yet. It is created with the release builds (task 031); its secret key
/// never goes into the repository. Until it is set, [`UpdaterConfig::for_this_app`] fails with
/// [`UpdateError::NoReleaseKey`], so nothing can be installed unverified.
pub const RELEASE_PUBLIC_KEY: Option<&str> = None;

/// The GitHub REST API the releases are read from.
pub const GITHUB_API: &str = "https://api.github.com";

/// Largest release list / signature the updater reads.
const MAX_API_BYTES: u64 = 4 * 1024 * 1024;
const MAX_SIGNATURE_BYTES: u64 = 16 * 1024;
/// Largest archive the updater downloads.
const MAX_ARCHIVE_BYTES: u64 = 1024 * 1024 * 1024;

/// What can go wrong while updating. The UI maps these to translated messages; the `Display` text is for logs.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error("no release signing key is built into this app")]
    NoReleaseKey,
    #[error("invalid release public key: {0}")]
    InvalidPublicKey(String),
    #[error("{url}: HTTP status {status}")]
    Http { url: String, status: u16 },
    #[error("{url}: {message}")]
    Network { url: String, message: String },
    #[error("{url}: response larger than {limit} bytes")]
    TooLarge { url: String, limit: u64 },
    #[error("unreadable release data: {0}")]
    ReleaseData(String),
    #[error("release {version} has no download for {target}")]
    NoAssetForTarget { version: Version, target: Target },
    #[error("{asset} has no {SIGNATURE_SUFFIX} signature")]
    MissingSignature { asset: String },
    #[error("{asset}: downloaded {actual} bytes, the release lists {expected}")]
    SizeMismatch {
        asset: String,
        expected: u64,
        actual: u64,
    },
    #[error("signature check failed: {0}")]
    BadSignature(String),
    #[error("signature is for {signed:?}, not {expected}")]
    SignedNameMismatch {
        expected: String,
        signed: Option<String>,
    },
    #[error("archive: {0}")]
    Archive(String),
    #[error("{archive} does not contain {binary}")]
    BinaryNotFound { archive: String, binary: String },
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("cancelled")]
    Cancelled,
}

impl UpdateError {
    /// Whether the check failed only because no updates are published for this build: no release key is built
    /// in, or the repo's releases can't be found (HTTP 404, e.g. while the repo is private; doc/distribution.md,
    /// private phase). The UI shows this as a quiet notice, not an error.
    pub fn is_unavailable(&self) -> bool {
        matches!(
            self,
            UpdateError::NoReleaseKey | UpdateError::Http { status: 404, .. }
        )
    }
}

/// Where and how the updater looks for releases.
#[derive(Debug, Clone)]
pub struct UpdaterConfig {
    /// Base URL of the GitHub API (a local mock server in tests).
    pub api_base: String,
    pub owner: String,
    pub repo: String,
    pub current_version: Version,
    pub target: Target,
    /// minisign public key (base64 key line, or the whole `.pub` file).
    pub public_key: String,
    /// Whether pre-releases are offered.
    pub allow_prerelease: bool,
}

impl UpdaterConfig {
    /// The real configuration: the repo from [`identity`], this build's version and target, the built-in key.
    pub fn for_this_app() -> Result<Self, UpdateError> {
        let key = RELEASE_PUBLIC_KEY.ok_or(UpdateError::NoReleaseKey)?;
        Ok(Self {
            api_base: GITHUB_API.to_owned(),
            owner: identity::github_owner().to_owned(),
            repo: identity::github_repo().to_owned(),
            current_version: current_version(),
            target: Target::current(),
            public_key: key.to_owned(),
            allow_prerelease: false,
        })
    }
}

/// This build's version (the workspace version, shared by every crate).
pub fn current_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("the crate version is semver")
}

/// File name of the app's executable in release archives (`avipack` / `avipack.exe`).
pub fn binary_name() -> String {
    format!("{}{}", identity::IDENTIFIER, std::env::consts::EXE_SUFFIX)
}

/// A newer release that can be installed on this machine.
#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: Version,
    pub tag: String,
    /// Release title (falls back to the tag).
    pub title: String,
    /// Release notes (Markdown), shown before installing.
    pub notes: String,
    /// The release page, for a "more" link.
    pub page_url: String,
    pub archive: Asset,
    pub signature: Asset,
}

/// Checks for and downloads updates.
pub struct Updater<C: HttpClient> {
    config: UpdaterConfig,
    client: C,
}

impl Updater<UreqClient> {
    /// The updater the app uses: [`UpdaterConfig::for_this_app`] over HTTPS.
    pub fn for_this_app() -> Result<Self, UpdateError> {
        Ok(Self::new(UpdaterConfig::for_this_app()?, UreqClient::new()))
    }
}

impl<C: HttpClient> Updater<C> {
    pub fn new(config: UpdaterConfig, client: C) -> Self {
        Self { config, client }
    }

    pub fn config(&self) -> &UpdaterConfig {
        &self.config
    }

    /// The newest release above the current version, or `None` if this is the newest.
    ///
    /// A newer release without an archive or signature for this target is an error, so the UI can say an
    /// update exists but can't be installed here.
    pub fn check(&self) -> Result<Option<UpdateInfo>, UpdateError> {
        let c = &self.config;
        let url = format!(
            "{}/repos/{}/{}/releases?per_page=30",
            c.api_base.trim_end_matches('/'),
            c.owner,
            c.repo
        );
        let body = self
            .client
            .get(&url, "application/vnd.github+json", MAX_API_BYTES)?;
        let releases: Vec<Release> =
            serde_json::from_slice(&body).map_err(|e| UpdateError::ReleaseData(e.to_string()))?;
        let Some((version, release)) =
            newest_release(&releases, &c.current_version, c.allow_prerelease)
        else {
            return Ok(None);
        };
        let (archive, signature) =
            pick_asset(&release.assets, &version, c.target).ok_or_else(|| {
                UpdateError::NoAssetForTarget {
                    version: version.clone(),
                    target: c.target,
                }
            })?;
        let signature = signature.ok_or_else(|| UpdateError::MissingSignature {
            asset: archive.name.clone(),
        })?;
        Ok(Some(UpdateInfo {
            title: release
                .name
                .clone()
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| release.tag_name.clone()),
            tag: release.tag_name.clone(),
            notes: release.body.clone().unwrap_or_default(),
            page_url: release.html_url.clone(),
            archive: archive.clone(),
            signature: signature.clone(),
            version,
        }))
    }

    /// Downloads and verifies the update, then writes the new binary into `dir` and returns its path.
    ///
    /// Nothing is written unless the signature checks out. `dir` should be an app cache folder
    /// (doc/storage.md), never next to the user's files.
    pub fn download(&self, update: &UpdateInfo, dir: &Path) -> Result<PathBuf, UpdateError> {
        self.download_with_progress(update, dir, &mut |_, _| true)
    }

    /// [`Self::download`] that reports the archive's bytes received and its size (`None` when the release does
    /// not list it) while it comes in. `progress` returning `false` stops with [`UpdateError::Cancelled`],
    /// before anything is written.
    pub fn download_with_progress(
        &self,
        update: &UpdateInfo,
        dir: &Path,
        progress: &mut dyn FnMut(u64, Option<u64>) -> bool,
    ) -> Result<PathBuf, UpdateError> {
        let total = (update.archive.size > 0).then_some(update.archive.size);
        if !progress(0, total) {
            return Err(UpdateError::Cancelled);
        }
        let signature = self.client.get(
            &update.signature.browser_download_url,
            "application/octet-stream",
            MAX_SIGNATURE_BYTES,
        )?;
        let signature = String::from_utf8(signature)
            .map_err(|_| UpdateError::BadSignature("signature is not text".to_owned()))?;
        let limit = if update.archive.size > 0 {
            update.archive.size.min(MAX_ARCHIVE_BYTES)
        } else {
            MAX_ARCHIVE_BYTES
        };
        let archive = self.client.get_with_progress(
            &update.archive.browser_download_url,
            "application/octet-stream",
            limit,
            &mut |received| progress(received, total),
        )?;
        if update.archive.size > 0 && archive.len() as u64 != update.archive.size {
            return Err(UpdateError::SizeMismatch {
                asset: update.archive.name.clone(),
                expected: update.archive.size,
                actual: archive.len() as u64,
            });
        }
        verify_signature(
            &self.config.public_key,
            &archive,
            &signature,
            &update.archive.name,
        )?;
        let binary = extract_binary(&update.archive.name, &archive, &binary_name())?;

        std::fs::create_dir_all(dir)?;
        let path = dir.join(format!(
            "{}-{}{}",
            identity::IDENTIFIER,
            update.version,
            std::env::consts::EXE_SUFFIX
        ));
        std::fs::write(&path, binary)?;
        make_executable(&path)?;
        Ok(path)
    }
}

#[cfg(unix)]
fn make_executable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

/// Starts the updated app. Made by [`install`] before the executable is replaced, since afterwards the
/// running process can't reliably find its own path (Linux reports it as deleted).
#[derive(Debug)]
pub struct Restart {
    exe: PathBuf,
    args: Vec<std::ffi::OsString>,
}

impl Restart {
    /// Starts the new executable with the same arguments. The caller then closes the app.
    pub fn spawn(self) -> Result<(), UpdateError> {
        Command::new(&self.exe).args(&self.args).spawn()?;
        Ok(())
    }
}

/// Replaces the running executable with `new_binary` (a verified file from [`Updater::download`]).
///
/// Uses [`self_replace`], which also works on Windows while the app runs. On macOS the binary inside the
/// `.app` bundle is replaced; a signed bundle would need a new signature (doc/distribution.md, signing).
pub fn install(new_binary: &Path) -> Result<Restart, UpdateError> {
    let restart = Restart {
        exe: std::env::current_exe()?,
        args: std::env::args_os().skip(1).collect(),
    };
    self_replace::self_replace(new_binary)?;
    let _ = std::fs::remove_file(new_binary);
    Ok(restart)
}
