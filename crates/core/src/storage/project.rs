use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use serde_json::Value;

use super::inputs::{InputRecord, Inputs};
use super::project_file::{ProjectFile, resolve_path};
use super::project_folder::{PathContext, relative_form};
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
    /// An old project (task 085) kept in the app folders and in a project file: the file, absolute. Only read now
    /// (the project file is no longer written, task 125); dropped when the project moves into a project folder.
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

/// One record of `inputs.json` as written: the record with its absolute path, and the path relative to the project
/// folder where the input can be reached from it (doc/storage.md, project folder).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    relative: Option<String>,
    #[serde(flatten)]
    record: InputRecord,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct StoredInputs {
    #[serde(default)]
    inputs: Vec<StoredRecord>,
}

/// One avatar project: a project folder (doc/storage.md, project folder) or, for projects from before task 125 and
/// new ones without a model yet, a folder in the app folders.
#[derive(Debug, Clone)]
pub struct Project {
    dir: PathBuf,
    info: ProjectInfo,
    /// This project's cache folder on this computer (what `derived.json`'s cache keys are resolved against).
    cache: PathBuf,
    /// The project lives in the app folders (`projects/<id>/`), not in a project folder of its own.
    in_app_folders: bool,
}

impl Project {
    pub(crate) fn create(projects_dir: &Path, cache_root: &Path, name: &str) -> Result<Self> {
        let id = ProjectId::new_random();
        let dir = projects_dir.join(id.as_str());
        let project = Self::new_at(dir, id, name, cache_root, true);
        project.save_info()?;
        Ok(project)
    }

    /// A new project (not written yet) in `dir`.
    pub(crate) fn new_at(
        dir: PathBuf,
        id: ProjectId,
        name: &str,
        cache_root: &Path,
        in_app_folders: bool,
    ) -> Self {
        let created = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Self {
            dir,
            cache: cache_root.join(id.as_str()),
            info: ProjectInfo {
                id,
                name: name.to_owned(),
                created,
                file: None,
            },
            in_app_folders,
        }
    }

    /// Opens the project in `dir`. A folder in the app folders must be named after its id; a project folder may have
    /// any name.
    pub(crate) fn open(dir: &Path, cache_root: &Path, in_app_folders: bool) -> Result<Self> {
        let info: ProjectInfo = fsutil::read_json(&dir.join(PROJECT_FILE))?
            .ok_or_else(|| StorageError::NotAProject(dir.to_path_buf()))?;
        if in_app_folders && dir.file_name().and_then(|n| n.to_str()) != Some(info.id.as_str()) {
            return Err(StorageError::NotAProject(dir.to_path_buf()));
        }
        Ok(Self {
            dir: dir.to_path_buf(),
            cache: cache_root.join(info.id.as_str()),
            info,
            in_app_folders,
        })
    }

    pub fn id(&self) -> &ProjectId {
        &self.info.id
    }

    pub fn info(&self) -> &ProjectInfo {
        &self.info
    }

    /// The project folder (or the project's folder in the app folders).
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Whether the project still lives in the app folders (an old project, or a new one without a model yet).
    pub fn in_app_folders(&self) -> bool {
        self.in_app_folders
    }

    /// Changes the name in `project.json`. The project folder's name follows through `Storage::rename_project`.
    pub fn rename(&mut self, name: &str) -> Result<()> {
        self.info.name = name.to_owned();
        self.save_info()
    }

    /// The old project file (task 085) this project was kept in, if any; only read now.
    pub fn file(&self) -> Option<&Path> {
        self.info.file.as_deref()
    }

    /// After the folder was moved or renamed: the project is at `dir` now, in a project folder of its own.
    pub(crate) fn moved_to(&mut self, dir: PathBuf) {
        self.dir = dir;
        self.in_app_folders = false;
        self.info.file = None;
    }

    /// Gives the project a new id (a copied folder whose id is known at another place); `project.json` is written.
    pub(crate) fn renew_id(&mut self, cache_root: &Path) -> Result<()> {
        self.info.id = ProjectId::new_random();
        self.cache = cache_root.join(self.info.id.as_str());
        self.save_info()
    }

    /// Reads an old project file (task 085) this project is linked to into its own files (`avatar.json`,
    /// `inputs.json`, the name), so a change made to it elsewhere (a `git pull`) is what opens. Input hashes of
    /// unchanged paths are kept. The project file itself is never written.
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
            self.write_inputs(&records)?;
            changed = true;
        }
        if avatar != file.avatar {
            match &file.avatar {
                Some(a) => self.write_avatar(a)?,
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

    pub(crate) fn save_info(&self) -> Result<()> {
        fsutil::write_json_if_changed(&self.dir.join(PROJECT_FILE), &self.info)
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
    pub fn read_avatar(&self) -> Result<Option<Value>> {
        fsutil::read_json(&self.avatar_file())
    }

    /// Writes `avatar.json` (only when it changed).
    pub fn write_avatar(&self, value: &Value) -> Result<()> {
        fsutil::write_json_if_changed(&self.avatar_file(), value)
    }

    /// The derived data with its paths on this computer, `None` until something was derived. Kept opaque here; task
    /// 003 owns its types.
    pub fn read_derived(&self) -> Result<Option<Value>> {
        Ok(self.read_derived_checked()?.map(|(v, _)| v))
    }

    /// [`Self::read_derived`], and whether a cache key in it names a file that is not in this computer's cache
    /// (cleared, or the project came from another computer): the inputs then need reading again.
    pub fn read_derived_checked(&self) -> Result<Option<(Value, bool)>> {
        let Some(mut value) = fsutil::read_json::<Value>(&self.derived_file())? else {
            return Ok(None);
        };
        let stored = self.read_stored_inputs()?;
        let missing = self.context(&stored).derived_from_file(&mut value);
        Ok(Some((value, missing)))
    }

    /// Writes `derived.json` (only when it changed) with cache keys instead of this computer's cache paths and the
    /// paths next to the project folder relative to it (doc/storage.md, project folder).
    pub fn write_derived(&self, value: &Value) -> Result<()> {
        let mut value = value.clone();
        let stored = self.read_stored_inputs()?;
        self.context(&stored).derived_to_file(&mut value);
        fsutil::write_json_if_changed(&self.derived_file(), &value)
    }

    /// The recorded inputs with their paths on this computer; empty if none were recorded yet. Each input is looked
    /// for at its relative path first, then at its absolute one; one found by neither keeps its absolute path (and
    /// shows as missing).
    pub fn read_inputs(&self) -> Result<Inputs> {
        let stored = self.read_stored_inputs()?;
        Ok(Inputs {
            inputs: stored
                .inputs
                .into_iter()
                .map(|s| {
                    let mut record = s.record;
                    if let Some(rel) = &s.relative {
                        let candidate = resolve_path(&self.dir, rel);
                        if candidate.exists() {
                            record.path = candidate;
                        }
                    }
                    record
                })
                .collect(),
        })
    }

    /// Writes `inputs.json` (only when it changed): each path absolute, and relative to the project folder where the
    /// input can be reached from it. An input that is not found keeps the forms it was written with.
    pub fn write_inputs(&self, inputs: &Inputs) -> Result<()> {
        let old = self.read_stored_inputs().unwrap_or_default();
        let stored = StoredInputs {
            inputs: inputs
                .inputs
                .iter()
                .map(|r| {
                    let relative = if r.path.exists() {
                        self.relative_of(&r.path)
                    } else {
                        old.inputs
                            .iter()
                            .find(|o| o.record.path == r.path)
                            .map_or_else(|| self.relative_of(&r.path), |o| o.relative.clone())
                    };
                    StoredRecord {
                        relative,
                        record: r.clone(),
                    }
                })
                .collect(),
        };
        fsutil::write_json_if_changed(&self.inputs_file(), &stored)
    }

    fn relative_of(&self, path: &Path) -> Option<String> {
        if self.in_app_folders {
            None
        } else {
            relative_form(&self.dir, path)
        }
    }

    fn read_stored_inputs(&self) -> Result<StoredInputs> {
        Ok(fsutil::read_json(&self.inputs_file())?.unwrap_or_default())
    }

    /// The paths `derived.json` is resolved against: this folder, this computer's cache, and the folder that held
    /// the project folder before it was moved without its inputs (from an input found only at its absolute path).
    fn context<'a>(&'a self, stored: &StoredInputs) -> PathContext<'a> {
        let old_base = stored.inputs.iter().find_map(|s| {
            let rel = s.relative.as_deref()?;
            if resolve_path(&self.dir, rel).exists() || !s.record.path.exists() {
                return None;
            }
            let rest = rel.strip_prefix("../")?;
            let mut base = s.record.path.clone();
            for _ in rest.split('/').filter(|p| !p.is_empty()) {
                base.pop();
            }
            Some(base)
        });
        PathContext {
            dir: &self.dir,
            cache: &self.cache,
            old_base,
            relative: !self.in_app_folders,
        }
    }
}
