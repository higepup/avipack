//! `inputs.json`: the user's input paths and their content hashes. Inputs are only read here.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{Result, StorageError};
use crate::derived::AttachMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InputKind {
    File,
    /// A folder (e.g. a texture folder); its hash covers every file in it.
    Directory,
}

/// One input path and the hash of its content when it was last derived.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InputRecord {
    /// Absolute path. In `inputs.json` of a project folder a `relative` form is written next to it where the input
    /// can be reached from the folder (`Project::write_inputs`).
    pub path: PathBuf,
    pub kind: InputKind,
    /// `blake3:<hex>`.
    pub hash: String,
    /// Set on an additional model (task 043): how it is attached. Left out for every other input, so files from
    /// before read unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub additional_model: Option<AdditionalModelInput>,
    /// A `.blend` model's collections the user picked or left out (task 071), only where that differs from the
    /// default ([`crate::model::collections`]); collection name -> picked. Left out when empty, so older files read
    /// unchanged.
    #[serde(default, skip_serializing_if = "CollectionPicks::is_empty")]
    pub collections: CollectionPicks,
}

/// The user's choice of a model's collections (task 071): collection name -> picked, overrides of the default only.
pub type CollectionPicks = std::collections::BTreeMap<String, bool>;

/// The user's settings of an additional model input (task 043, doc/storage.md).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdditionalModelInput {
    /// How it is attached to the main model.
    #[serde(default)]
    pub mode: AttachMode,
    /// Parented: the bone of the main armature it is attached to; none = automatic (the head, see
    /// `model::additional`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bone: Option<String>,
    /// Moves the whole model (task 050): metres, Blender's axes (X to the character's left, Y to its back, Z up).
    #[serde(default, skip_serializing_if = "crate::derived::is_zero_offset")]
    pub offset: [f32; 3],
}

impl InputRecord {
    /// Hashes an input file or folder. The path is made absolute; nothing is written.
    pub fn from_path(path: &Path) -> Result<Self> {
        let path = std::path::absolute(path).map_err(|e| StorageError::io(path, e))?;
        let (kind, hash) = hash_path(&path)?;
        Ok(Self {
            path,
            kind,
            hash,
            additional_model: None,
            collections: CollectionPicks::new(),
        })
    }

    /// Whether the input still has the recorded content. A missing input or a changed kind counts as changed.
    pub fn is_unchanged(&self) -> Result<bool> {
        match hash_path(&self.path) {
            Ok((kind, hash)) => Ok(kind == self.kind && hash == self.hash),
            Err(StorageError::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound => {
                Ok(false)
            }
            Err(e) => Err(e),
        }
    }
}

/// Contents of `inputs.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Inputs {
    pub inputs: Vec<InputRecord>,
}

impl Inputs {
    pub fn get(&self, path: &Path) -> Option<&InputRecord> {
        let path = std::path::absolute(path).ok()?;
        self.inputs.iter().find(|r| r.path == path)
    }

    /// Adds the record, replacing one with the same path.
    pub fn upsert(&mut self, record: InputRecord) {
        match self.inputs.iter_mut().find(|r| r.path == record.path) {
            Some(r) => *r = record,
            None => self.inputs.push(record),
        }
    }

    pub fn remove(&mut self, path: &Path) -> Option<InputRecord> {
        let path = std::path::absolute(path).ok()?;
        let i = self.inputs.iter().position(|r| r.path == path)?;
        Some(self.inputs.remove(i))
    }

    /// Whether `path` is recorded and its content is unchanged, so deriving it again can be skipped.
    pub fn is_unchanged(&self, path: &Path) -> Result<bool> {
        match self.get(path) {
            Some(r) => r.is_unchanged(),
            None => Ok(false),
        }
    }
}

/// Hashes a file (its bytes) or a folder (every file's relative path and hash, in sorted order; project folders in it
/// are left out, they change with every edit of the project).
pub fn hash_path(path: &Path) -> Result<(InputKind, String)> {
    let meta = fs::metadata(path).map_err(|e| StorageError::io(path, e))?;
    if meta.is_dir() {
        let mut hasher = blake3::Hasher::new();
        hash_dir(path, "", &mut hasher)?;
        Ok((
            InputKind::Directory,
            format!("blake3:{}", hasher.finalize().to_hex()),
        ))
    } else {
        Ok((
            InputKind::File,
            format!("blake3:{}", hash_file(path)?.to_hex()),
        ))
    }
}

fn hash_file(path: &Path) -> Result<blake3::Hash> {
    let mut file = File::open(path).map_err(|e| StorageError::io(path, e))?;
    let mut hasher = blake3::Hasher::new();
    io::copy(&mut file, &mut hasher).map_err(|e| StorageError::io(path, e))?;
    Ok(hasher.finalize())
}

fn hash_dir(dir: &Path, rel: &str, hasher: &mut blake3::Hasher) -> Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map_err(|e| StorageError::io(dir, e))?
        .collect::<io::Result<_>>()
        .map_err(|e| StorageError::io(dir, e))?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        let meta = fs::metadata(&path).map_err(|e| StorageError::io(&path, e))?;
        if meta.is_dir() {
            // a project folder in an input folder is the app's, not an input (doc/storage.md, project folder)
            if super::project_folder::is_project_folder(&path) {
                continue;
            }
            hash_dir(&path, &rel, hasher)?;
        } else {
            hasher.update(rel.as_bytes());
            hasher.update(&[0]);
            hasher.update(hash_file(&path)?.as_bytes());
        }
    }
    Ok(())
}
