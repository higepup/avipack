use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::inputs::Inputs;
use super::{Result, StorageError, fsutil};

/// Project metadata file: id, name, creation time.
pub const PROJECT_FILE: &str = "project.json";
/// The user's generation config (content defined in task 003).
pub const AVATAR_FILE: &str = "avatar.json";
/// What was derived from the inputs (content defined in task 003).
pub const DERIVED_FILE: &str = "derived.json";
/// Input paths and their hashes.
pub const INPUTS_FILE: &str = "inputs.json";

/// Id of an avatar project: a random UUID, never derived from the avatar or app name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ProjectId(String);

impl ProjectId {
    pub fn new_random() -> Self {
        Self(uuid::Uuid::new_v4().to_string())
    }

    /// Parses an id. Only UUIDs are accepted, so an id can never point outside the projects folder.
    pub fn parse(s: &str) -> Result<Self> {
        uuid::Uuid::try_parse(s)
            .map(|u| Self(u.to_string()))
            .map_err(|_| StorageError::InvalidProjectId(s.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ProjectId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for ProjectId {
    type Error = StorageError;
    fn try_from(s: String) -> Result<Self> {
        Self::parse(&s)
    }
}

impl From<ProjectId> for String {
    fn from(id: ProjectId) -> Self {
        id.0
    }
}

/// Contents of `project.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInfo {
    pub id: ProjectId,
    /// Name shown in the project list (usually the avatar's name); can be changed.
    pub name: String,
    /// Creation time, seconds since the Unix epoch.
    pub created: u64,
}

/// One avatar project folder in the data folder.
#[derive(Debug, Clone)]
pub struct Project {
    dir: PathBuf,
    info: ProjectInfo,
}

impl Project {
    pub(crate) fn create(projects_dir: &Path, name: &str) -> Result<Self> {
        let id = ProjectId::new_random();
        let dir = projects_dir.join(id.as_str());
        let created = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let project = Self {
            dir,
            info: ProjectInfo {
                id,
                name: name.to_owned(),
                created,
            },
        };
        project.save_info()?;
        Ok(project)
    }

    pub(crate) fn open(dir: &Path) -> Result<Self> {
        let info: ProjectInfo = fsutil::read_json(&dir.join(PROJECT_FILE))?
            .ok_or_else(|| StorageError::NotAProject(dir.to_path_buf()))?;
        if dir.file_name().and_then(|n| n.to_str()) != Some(info.id.as_str()) {
            return Err(StorageError::NotAProject(dir.to_path_buf()));
        }
        Ok(Self {
            dir: dir.to_path_buf(),
            info,
        })
    }

    pub fn id(&self) -> &ProjectId {
        &self.info.id
    }

    pub fn info(&self) -> &ProjectInfo {
        &self.info
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn rename(&mut self, name: &str) -> Result<()> {
        self.info.name = name.to_owned();
        self.save_info()
    }

    fn save_info(&self) -> Result<()> {
        fsutil::write_json(&self.dir.join(PROJECT_FILE), &self.info)
    }

    pub fn avatar_file(&self) -> PathBuf {
        self.dir.join(AVATAR_FILE)
    }

    pub fn derived_file(&self) -> PathBuf {
        self.dir.join(DERIVED_FILE)
    }

    pub fn inputs_file(&self) -> PathBuf {
        self.dir.join(INPUTS_FILE)
    }

    /// The generation config, `None` until one is written. Kept opaque here; task 003 owns its types.
    pub fn read_avatar(&self) -> Result<Option<serde_json::Value>> {
        fsutil::read_json(&self.avatar_file())
    }

    pub fn write_avatar(&self, value: &serde_json::Value) -> Result<()> {
        fsutil::write_json(&self.avatar_file(), value)
    }

    /// The derived data, `None` until something was derived. Kept opaque here; task 003 owns its types.
    pub fn read_derived(&self) -> Result<Option<serde_json::Value>> {
        fsutil::read_json(&self.derived_file())
    }

    pub fn write_derived(&self, value: &serde_json::Value) -> Result<()> {
        fsutil::write_json(&self.derived_file(), value)
    }

    /// The recorded inputs; empty if none were recorded yet.
    pub fn read_inputs(&self) -> Result<Inputs> {
        Ok(fsutil::read_json(&self.inputs_file())?.unwrap_or_default())
    }

    pub fn write_inputs(&self, inputs: &Inputs) -> Result<()> {
        fsutil::write_json(&self.inputs_file(), inputs)
    }
}
