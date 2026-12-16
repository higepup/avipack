//! The project file (doc/storage.md, project file): one JSON file the user keeps where they choose (their own project
//! folder under git, or a file they send to someone). It holds what is the user's to share: the project's name, its
//! inputs (with their settings, paths relative to the file's folder where they are inside it) and the generation
//! config. What only this computer needs (input hashes, derived data, caches, the output folder) stays in the app
//! folders.

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::inputs::{AdditionalModelInput, CollectionPicks, InputKind, InputRecord, Inputs};
use super::{Result, StorageError, fsutil};

/// Version of the project file's layout; a file from a newer app with a higher version is still read (unknown
/// fields are ignored).
pub const PROJECT_FILE_VERSION: u32 = 1;

/// The file name ending of a project file: `<name>.<identifier>.json`.
pub fn project_file_suffix() -> String {
    format!(".{}.json", crate::identity::IDENTIFIER)
}

/// The suggested file name of a project file for a project called `name`.
pub fn project_file_name(name: &str) -> String {
    format!("{}{}", fsutil::safe_file_name(name), project_file_suffix())
}

/// Whether `path` is named like a project file (the open-file and drop handlers check this).
pub fn is_project_file_name(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.to_ascii_lowercase().ends_with(&project_file_suffix()))
}

/// Contents of a project file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFile {
    /// Always present: marks the file as a project file ([`PROJECT_FILE_VERSION`]).
    pub project_file_version: u32,
    pub name: String,
    #[serde(default)]
    pub inputs: Vec<SharedInput>,
    /// `avatar.json`'s content, left out before there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<serde_json::Value>,
}

/// One input in a project file: an [`InputRecord`] without its hash, the path relative where it can be.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedInput {
    /// Relative to the project file's folder with `/` between the parts when the input is in that folder (or below
    /// it), else absolute.
    pub path: String,
    pub kind: InputKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub additional_model: Option<AdditionalModelInput>,
    #[serde(default, skip_serializing_if = "CollectionPicks::is_empty")]
    pub collections: CollectionPicks,
}

impl ProjectFile {
    /// The file for a project's name, inputs and config, written next to `base` (the project file's folder).
    pub fn new(
        name: &str,
        inputs: &Inputs,
        avatar: Option<serde_json::Value>,
        base: &Path,
    ) -> Self {
        Self {
            project_file_version: PROJECT_FILE_VERSION,
            name: name.to_owned(),
            inputs: inputs
                .inputs
                .iter()
                .map(|r| SharedInput {
                    path: shared_path(base, &r.path),
                    kind: r.kind,
                    additional_model: r.additional_model.clone(),
                    collections: r.collections.clone(),
                })
                .collect(),
            avatar,
        }
    }

    /// The inputs as `inputs.json` records with absolute paths (relative ones are taken from `base`), keeping the
    /// hashes `previous` has for the same path and kind; the others are not read yet (empty hash).
    pub fn records(&self, base: &Path, previous: &Inputs) -> Inputs {
        Inputs {
            inputs: self
                .inputs
                .iter()
                .map(|i| {
                    let path = resolve_path(base, &i.path);
                    let hash = previous
                        .inputs
                        .iter()
                        .find(|r| r.path == path && r.kind == i.kind)
                        .map(|r| r.hash.clone())
                        .unwrap_or_default();
                    InputRecord {
                        path,
                        kind: i.kind,
                        hash,
                        additional_model: i.additional_model.clone(),
                        collections: i.collections.clone(),
                    }
                })
                .collect(),
        }
    }

    /// Reads a project file. A file that is not one (no `projectFileVersion`) is a JSON error.
    pub fn read(path: &Path) -> Result<Option<Self>> {
        fsutil::read_json(path)
    }

    /// Writes the file (atomically). Nothing is written when the file already has this content, so a file under
    /// version control only changes when the project did. Its folder must exist: the user picked it, the app does
    /// not make it again once it is gone.
    pub fn write(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty())
            && !parent.is_dir()
        {
            return Err(StorageError::io(
                parent,
                std::io::Error::from(std::io::ErrorKind::NotFound),
            ));
        }
        if let Ok(Some(old)) = Self::read(path)
            && old == *self
        {
            return Ok(());
        }
        fsutil::write_json(path, self)
    }
}

/// How an input path is written in a project file in `base`: relative with `/` when it is in `base`, else as it is.
pub fn shared_path(base: &Path, path: &Path) -> String {
    match path.strip_prefix(base) {
        Ok(rel) if !rel.as_os_str().is_empty() => rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/"),
        _ => path.to_string_lossy().into_owned(),
    }
}

/// The absolute path of an input path read from a project file in `base` (the reverse of [`shared_path`]; `..` and
/// `.` in a hand-written path are resolved).
pub fn resolve_path(base: &Path, path: &str) -> PathBuf {
    let p = Path::new(path);
    if p.is_absolute() {
        return p.to_path_buf();
    }
    let mut out = base.to_path_buf();
    for part in path.split(['/', '\\']) {
        match Path::new(part).components().next() {
            None | Some(Component::CurDir) => {}
            Some(Component::ParentDir) => {
                out.pop();
            }
            Some(_) => out.push(part),
        }
    }
    out
}
