use std::path::PathBuf;

use super::{Result, StorageError};
use crate::identity;

/// Operating system conventions for the storage folders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Windows,
    /// Linux and other XDG systems.
    Linux,
    MacOs,
}

impl Os {
    pub fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }
}

/// The OS's base folders for app files, as the `directories` crate reports them (`BaseDirs`):
///
/// | | Windows | Linux | macOS |
/// | --- | --- | --- | --- |
/// | config | `%APPDATA%` | `$XDG_CONFIG_HOME` | `~/Library/Application Support` |
/// | data | `%APPDATA%` | `$XDG_DATA_HOME` | `~/Library/Application Support` |
/// | cache | `%LOCALAPPDATA%` | `$XDG_CACHE_HOME` | `~/Library/Caches` |
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseFolders {
    pub config: PathBuf,
    pub data: PathBuf,
    pub cache: PathBuf,
}

impl BaseFolders {
    /// The base folders of the current user.
    pub fn from_os() -> Result<Self> {
        let b = directories::BaseDirs::new().ok_or(StorageError::NoHome)?;
        Ok(Self {
            config: b.config_dir().to_path_buf(),
            data: b.data_dir().to_path_buf(),
            cache: b.cache_dir().to_path_buf(),
        })
    }
}

/// The names the storage folders are built from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppNames {
    /// Windows folder name.
    pub display_name: String,
    /// Linux folder name.
    pub identifier: String,
    /// macOS folder name.
    pub bundle_id: String,
}

impl AppNames {
    /// The app's current names, from [`crate::identity`].
    pub fn current() -> Self {
        Self {
            display_name: identity::DISPLAY_NAME.to_owned(),
            identifier: identity::IDENTIFIER.to_owned(),
            bundle_id: identity::bundle_id(),
        }
    }

    /// The names of a previous identifier (see [`identity::PREVIOUS_IDENTIFIERS`]). Only the identifier is
    /// kept, so the Windows folder is looked up by the identifier; Windows paths ignore case, so this finds the
    /// old display-name folder as long as it only differed in case.
    pub fn previous(identifier: &str) -> Self {
        Self {
            display_name: identifier.to_owned(),
            identifier: identifier.to_owned(),
            bundle_id: format!("{}.{identifier}", identity::ORGANIZATION),
        }
    }
}

/// The app's own folders (doc/storage.md, folders).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    /// App settings.
    pub config: PathBuf,
    /// One folder per avatar project.
    pub data: PathBuf,
    /// Anything that can be rebuilt; may be deleted at any time.
    pub cache: PathBuf,
}

impl Folders {
    /// The folders for `os`, built from its base folders and the app names.
    pub fn for_os(os: Os, base: &BaseFolders, names: &AppNames) -> Self {
        match os {
            Os::Windows => Self {
                config: base.config.join(&names.display_name).join("config"),
                data: base.data.join(&names.display_name).join("data"),
                cache: base.cache.join(&names.display_name).join("cache"),
            },
            Os::Linux => Self {
                config: base.config.join(&names.identifier),
                data: base.data.join(&names.identifier),
                cache: base.cache.join(&names.identifier),
            },
            Os::MacOs => Self {
                config: base.config.join(&names.bundle_id),
                data: base.data.join(&names.bundle_id),
                cache: base.cache.join(&names.bundle_id),
            },
        }
    }
}
