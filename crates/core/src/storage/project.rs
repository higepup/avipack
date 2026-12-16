use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::inputs::Inputs;
use super::project_file::ProjectFile;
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
    /// The project file the user keeps this project in (doc/storage.md, project file), absolute; left out while
    /// the project lives only in the app folders.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,
}

/// What [`Project::sync_from_file`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileSync {
    /// The project is not kept in a project file.
    NotLinked,
    /// The project file is gone (moved, deleted, not checked out); the app folders' copy is used.
    Missing(PathBuf),
    /// The project file was read; `changed`: it differed from the app folders' copy, which now has its content.
    Read { changed: bool },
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
                file: None,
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
        self.save_info()?;
        self.write_file()
    }

    /// The project file this project is kept in, if any.
    pub fn file(&self) -> Option<&Path> {
        self.info.file.as_deref()
    }

    /// Keeps the project in the project file at `path` from now on (the path is made absolute) and writes it with
    /// the project's current name, inputs and config. Replaces a file that is there (the user picked it in a save
    /// dialog, which asked).
    pub fn save_to_file(&mut self, path: &Path) -> Result<()> {
        let path = std::path::absolute(path).map_err(|e| StorageError::io(path, e))?;
        let old = self.info.file.replace(path.clone());
        let written = self.shared(&path).and_then(|f| f.write(&path));
        if let Err(e) = written {
            self.info.file = old;
            return Err(e);
        }
        self.save_info()
    }

    /// Stops writing the project file; the file itself is left as it is (it is the user's).
    pub fn unlink_file(&mut self) -> Result<()> {
        if self.info.file.take().is_some() {
            self.save_info()?;
        }
        Ok(())
    }

    /// Links the project to `path` without writing it (it is read next, [`Self::sync_from_file`]).
    pub(crate) fn link_file(&mut self, path: PathBuf) -> Result<()> {
        self.info.file = Some(path);
        self.save_info()
    }

    /// Reads the project file into the app folders' copy (`avatar.json`, `inputs.json`, the name), so changes made
    /// to it elsewhere (a `git pull`, a file someone sent) are what the app opens. Input hashes of unchanged paths
    /// are kept. A broken file is an error and is not written until it can be read again ([`Self::write_file`]).
    pub fn sync_from_file(&mut self) -> Result<FileSync> {
        let Some(path) = self.info.file.clone() else {
            return Ok(FileSync::NotLinked);
        };
        let Some(file) = ProjectFile::read(&path)? else {
            return Ok(FileSync::Missing(path));
        };
        let base = path.parent().unwrap_or(Path::new(""));
        let previous = self.read_inputs()?;
        let records = file.records(base, &previous);
        let avatar = self.read_avatar()?;
        let mut changed = false;
        if records != previous {
            fsutil::write_json(&self.inputs_file(), &records)?;
            changed = true;
        }
        if avatar != file.avatar {
            match &file.avatar {
                Some(a) => fsutil::write_json(&self.avatar_file(), a)?,
                None => fsutil::remove_file(&self.avatar_file())?,
            }
            changed = true;
        }
        let name = file.name.trim();
        if !name.is_empty() && name != self.info.name {
            self.info.name = name.to_owned();
            self.save_info()?;
            changed = true;
        }
        Ok(FileSync::Read { changed })
    }

    /// The project file's content from the app folders' copy, for a file at `path`.
    fn shared(&self, path: &Path) -> Result<ProjectFile> {
        let base = path.parent().unwrap_or(Path::new(""));
        Ok(ProjectFile::new(
            &self.info.name,
            &self.read_inputs()?,
            self.read_avatar()?,
            base,
        ))
    }

    /// Writes the project file, if the project is kept in one. A file there that can't be read as a project file
    /// (e.g. a merge conflict left in it) is not replaced: the error says so, and the app folders keep the change.
    fn write_file(&self) -> Result<()> {
        let Some(path) = &self.info.file else {
            return Ok(());
        };
        ProjectFile::read(path)?;
        self.shared(path)?.write(path)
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

    /// Writes `avatar.json`, and the project file when the project is kept in one.
    pub fn write_avatar(&self, value: &serde_json::Value) -> Result<()> {
        fsutil::write_json(&self.avatar_file(), value)?;
        self.write_file()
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

    /// Writes `inputs.json`, and the project file when the project is kept in one.
    pub fn write_inputs(&self, inputs: &Inputs) -> Result<()> {
        fsutil::write_json(&self.inputs_file(), inputs)?;
        self.write_file()
    }
}
