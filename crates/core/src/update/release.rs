//! GitHub release data and picking the release and asset for this OS / architecture.

use semver::Version;
use serde::Deserialize;

use crate::identity;

/// Archive formats a release asset may have, in order of preference.
pub(crate) const ARCHIVE_SUFFIXES: &[&str] = &[".zip", ".tar.gz", ".tgz"];

/// Suffix of the detached minisign signature published next to each asset.
pub const SIGNATURE_SUFFIX: &str = ".minisig";

/// One release from the GitHub releases API (only the fields the updater reads).
#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

/// One downloadable file of a release.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Asset {
    pub name: String,
    /// Size in bytes as reported by GitHub (0 if unknown).
    #[serde(default)]
    pub size: u64,
    pub browser_download_url: String,
}

/// The OS and architecture an asset is built for, as in [`std::env::consts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub os: &'static str,
    pub arch: &'static str,
}

impl Target {
    /// The target this binary was built for.
    pub fn current() -> Self {
        Self {
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
        }
    }

    fn os_tokens(&self) -> &'static [&'static str] {
        match self.os {
            "windows" => &["windows"],
            "macos" => &["macos", "darwin", "apple"],
            "linux" => &["linux"],
            _ => &[],
        }
    }

    fn arch_tokens(&self) -> &'static [&'static str] {
        match self.arch {
            "x86_64" => &["x86_64", "amd64", "x64"],
            "aarch64" => &["aarch64", "arm64"],
            _ => &[],
        }
    }

    /// Whether an asset file name is meant for this target.
    pub fn matches(&self, asset_name: &str) -> bool {
        let name = asset_name.to_ascii_lowercase();
        let os = self.os_tokens().iter().any(|t| name.contains(t));
        // A macOS universal binary runs on both architectures.
        let universal = self.os == "macos" && name.contains("universal");
        let arch = universal || self.arch_tokens().iter().any(|t| name.contains(t));
        os && arch
    }
}

impl std::fmt::Display for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}-{}", self.os, self.arch)
    }
}

/// The release's version from its tag (`v1.2.3` or `1.2.3`); `None` for tags that are not semver.
pub fn tag_version(tag: &str) -> Option<Version> {
    Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()
}

/// The newest release that is newer than `current`, skipping drafts, non-semver tags and (unless allowed)
/// pre-releases.
pub fn newest_release<'a>(
    releases: &'a [Release],
    current: &Version,
    allow_prerelease: bool,
) -> Option<(Version, &'a Release)> {
    releases
        .iter()
        .filter(|r| !r.draft && (allow_prerelease || !r.prerelease))
        .filter_map(|r| tag_version(&r.tag_name).map(|v| (v, r)))
        .filter(|(v, _)| allow_prerelease || v.pre.is_empty())
        .filter(|(v, _)| v > current)
        .max_by(|a, b| a.0.cmp(&b.0))
}

/// The archive for `target` among a release's assets, with its signature asset.
///
/// The archive name must start with the app identifier, contain the release version and the target, and end
/// in a supported archive suffix (see doc/distribution.md, release assets).
pub fn pick_asset<'a>(
    assets: &'a [Asset],
    version: &Version,
    target: Target,
) -> Option<(&'a Asset, Option<&'a Asset>)> {
    let version = version.to_string();
    let archive = ARCHIVE_SUFFIXES.iter().find_map(|suffix| {
        assets.iter().find(|a| {
            let lower = a.name.to_ascii_lowercase();
            lower.starts_with(identity::IDENTIFIER)
                && lower.ends_with(suffix)
                && a.name.contains(&version)
                && target.matches(&a.name)
        })
    })?;
    let signature_name = format!("{}{SIGNATURE_SUFFIX}", archive.name);
    let signature = assets.iter().find(|a| a.name == signature_name);
    Some((archive, signature))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str) -> Asset {
        Asset {
            name: name.to_owned(),
            size: 1,
            browser_download_url: format!("https://example.invalid/{name}"),
        }
    }

    fn release(tag: &str, draft: bool, prerelease: bool) -> Release {
        Release {
            tag_name: tag.to_owned(),
            name: None,
            body: None,
            draft,
            prerelease,
            html_url: String::new(),
            assets: vec![],
        }
    }

    #[test]
    fn tags_with_and_without_v() {
        assert_eq!(tag_version("v1.2.3"), Some(Version::new(1, 2, 3)));
        assert_eq!(tag_version("1.2.3"), Some(Version::new(1, 2, 3)));
        assert_eq!(tag_version("nightly"), None);
    }

    #[test]
    fn newest_skips_drafts_prereleases_and_older() {
        let current = Version::new(0, 2, 0);
        let releases = vec![
            release("v0.1.0", false, false),
            release("v0.3.0", false, false),
            release("v0.5.0", true, false),
            release("v0.4.0-beta.1", false, true),
            release("v0.4.0-rc.1", false, false),
            release("latest", false, false),
        ];
        let (v, _) = newest_release(&releases, &current, false).unwrap();
        assert_eq!(v, Version::new(0, 3, 0));
        let (v, _) = newest_release(&releases, &current, true).unwrap();
        assert_eq!(v, Version::parse("0.4.0-rc.1").unwrap());
        assert!(newest_release(&releases, &Version::new(0, 3, 0), false).is_none());
    }

    #[test]
    fn targets_match_their_assets_only() {
        let win = Target {
            os: "windows",
            arch: "x86_64",
        };
        let mac_arm = Target {
            os: "macos",
            arch: "aarch64",
        };
        let linux = Target {
            os: "linux",
            arch: "x86_64",
        };
        assert!(win.matches("avipack-1.0.0-x86_64-pc-windows-msvc.zip"));
        assert!(!win.matches("avipack-1.0.0-x86_64-apple-darwin.tar.gz"));
        assert!(!win.matches("avipack-1.0.0-aarch64-pc-windows-msvc.zip"));
        assert!(mac_arm.matches("avipack-1.0.0-aarch64-apple-darwin.tar.gz"));
        assert!(mac_arm.matches("avipack-1.0.0-universal-apple-darwin.tar.gz"));
        assert!(!mac_arm.matches("avipack-1.0.0-x86_64-apple-darwin.tar.gz"));
        assert!(linux.matches("avipack-1.0.0-x86_64-unknown-linux-gnu.tar.gz"));
        assert!(!linux.matches("avipack-1.0.0-aarch64-unknown-linux-gnu.tar.gz"));
    }

    #[test]
    fn picks_archive_and_signature() {
        let v = Version::new(1, 0, 0);
        let assets = vec![
            asset("avipack-1.0.0-x86_64-pc-windows-msvc.zip.minisig"),
            asset("avipack-1.0.0-x86_64-pc-windows-msvc.zip"),
            asset("avipack-1.0.0-x86_64-unknown-linux-gnu.tar.gz"),
            asset("avipack-0.9.0-x86_64-unknown-linux-gnu.tar.gz"),
            asset("other-1.0.0-x86_64-unknown-linux-gnu.tar.gz"),
        ];
        let win = Target {
            os: "windows",
            arch: "x86_64",
        };
        let (a, s) = pick_asset(&assets, &v, win).unwrap();
        assert_eq!(a.name, "avipack-1.0.0-x86_64-pc-windows-msvc.zip");
        assert_eq!(s.unwrap().name, format!("{}.minisig", a.name));

        let linux = Target {
            os: "linux",
            arch: "x86_64",
        };
        let (a, s) = pick_asset(&assets, &v, linux).unwrap();
        assert_eq!(a.name, "avipack-1.0.0-x86_64-unknown-linux-gnu.tar.gz");
        assert!(s.is_none());

        let mac = Target {
            os: "macos",
            arch: "x86_64",
        };
        assert!(pick_asset(&assets, &v, mac).is_none());
        // The asset must carry the release's version (an older signed archive can't pose as a new release).
        assert!(pick_asset(&assets, &Version::new(1, 1, 0), linux).is_none());
    }
}
