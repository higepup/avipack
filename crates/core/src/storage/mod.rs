//! Where the app keeps its files (doc/storage.md).
//!
//! - [`Folders`]: the config, data and cache folders, resolved per OS with the `directories` crate from the
//!   names in [`crate::identity`]
//! - [`Storage`]: avatar projects (create / open / list), app settings file, cache clearing, default output folder
//! - [`Project`]: one avatar project folder with `project.json`, `avatar.json`, `derived.json`, `inputs.json`
//! - [`ProjectFile`]: the project file the user keeps a project in (their own folder, git, sending it)
//! - [`Inputs`]: the input paths and their hashes, so unchanged inputs are not derived again
//! - [`migrate_previous`]: moves the storage folders of a previous app name once (doc/distribution.md, naming)
//!
//! The user's input files are only ever read here; everything is written under the app's own folders.

mod error;
mod folders;
pub(crate) mod fsutil;
mod inputs;
mod migrate;
mod project;
mod project_file;

pub use error::{Result, StorageError};
pub use folders::{AppNames, BaseFolders, Folders, Os};
pub use inputs::{
    AdditionalModelInput, CollectionPicks, InputKind, InputRecord, Inputs, hash_path,
};
pub use migrate::{Migration, migrate_previous};
pub use project::{FileSync, Project, ProjectId, ProjectInfo};
pub use project_file::{
    PROJECT_FILE_VERSION, ProjectFile, SharedInput, is_project_file_name, project_file_name,
    project_file_suffix, resolve_path, shared_path,
};

use std::path::{Path, PathBuf};

/// Folder under the data folder that holds one folder per avatar project.
///
/// On macOS the config and data folders are the same, so projects get their own subfolder.
pub const PROJECTS_DIR: &str = "projects";

/// App settings file in the config folder (Blender / Painter paths, last folders, UI state, language).
pub const SETTINGS_FILE: &str = "settings.json";

/// The app's storage: resolved folders plus the operations on them.
#[derive(Debug, Clone)]
pub struct Storage {
    folders: Folders,
    documents: Option<PathBuf>,
}

impl Storage {
    /// Storage for the current OS and user, with the current app names. Does not create any folder.
    pub fn resolve() -> Result<Self> {
        let base = BaseFolders::from_os()?;
        let documents =
            directories::UserDirs::new().and_then(|u| u.document_dir().map(Path::to_path_buf));
        Ok(Self {
            folders: Folders::for_os(Os::current(), &base, &AppNames::current()),
            documents,
        })
    }

    /// [`Storage::resolve`], after moving the folders of previous app names (see [`migrate_previous`]). Call once
    /// on start; returns the folders that were moved.
    pub fn resolve_with_migration() -> Result<(Self, Vec<Migration>)> {
        let storage = Self::resolve()?;
        let moved = migrate_previous(
            Os::current(),
            &BaseFolders::from_os()?,
            &storage.folders,
            crate::identity::PREVIOUS_IDENTIFIERS,
        )?;
        Ok((storage, moved))
    }

    /// Storage on explicit folders (tests, portable setups).
    pub fn with_folders(folders: Folders, documents: Option<PathBuf>) -> Self {
        Self { folders, documents }
    }

    pub fn folders(&self) -> &Folders {
        &self.folders
    }

    /// The app settings file (may not exist yet).
    pub fn settings_file(&self) -> PathBuf {
        self.folders.config.join(SETTINGS_FILE)
    }

    /// Reads the app settings, `None` if there are none yet.
    pub fn read_settings(&self) -> Result<Option<serde_json::Value>> {
        fsutil::read_json(&self.settings_file())
    }

    /// Writes the app settings (atomically, the config folder is created when missing).
    pub fn write_settings(&self, settings: &serde_json::Value) -> Result<()> {
        fsutil::write_json(&self.settings_file(), settings)
    }

    /// Folder holding all project folders.
    pub fn projects_dir(&self) -> PathBuf {
        self.folders.data.join(PROJECTS_DIR)
    }

    /// Creates a new, empty avatar project with a fresh id.
    pub fn create_project(&self, name: &str) -> Result<Project> {
        Project::create(&self.projects_dir(), name)
    }

    /// The folder of one project in the app folders (`project.json`, `avatar.json`, `derived.json`, `inputs.json`).
    pub fn project_dir(&self, id: &ProjectId) -> PathBuf {
        self.projects_dir().join(id.as_str())
    }

    /// Opens a project file (one the user keeps, or one someone sent): the project already kept in that file when
    /// there is one, else a new project in the app folders kept in it, with its content read in
    /// ([`Project::sync_from_file`]). The file is not written here.
    pub fn open_project_file(&self, path: &Path) -> Result<Project> {
        let path = std::path::absolute(path).map_err(|e| StorageError::io(path, e))?;
        let file =
            ProjectFile::read(&path)?.ok_or_else(|| StorageError::NotAProject(path.clone()))?;
        for info in self.list_projects()? {
            if info.file.as_deref().is_some_and(|f| same_file(f, &path)) {
                return self.open_project(&info.id);
            }
        }
        let name = match file.name.trim() {
            "" => path
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.trim_end_matches(&project_file_suffix()).to_owned())
                .unwrap_or_default(),
            n => n.to_owned(),
        };
        let mut project = self.create_project(&name)?;
        let read = project
            .link_file(path)
            .and_then(|()| project.sync_from_file());
        if let Err(e) = read {
            let _ = fsutil::remove_dir_all(project.dir());
            return Err(e);
        }
        Ok(project)
    }

    /// Opens an existing project by id.
    pub fn open_project(&self, id: &ProjectId) -> Result<Project> {
        Project::open(&self.projects_dir().join(id.as_str()))
    }

    /// All projects, sorted by name (case-insensitive) then id. Folders without a readable `project.json` are
    /// skipped, they are not the app's projects.
    pub fn list_projects(&self) -> Result<Vec<ProjectInfo>> {
        let dir = self.projects_dir();
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(StorageError::io(&dir, e)),
        };
        let mut out = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| StorageError::io(&dir, e))?;
            if !entry.path().is_dir() {
                continue;
            }
            if let Ok(p) = Project::open(&entry.path()) {
                out.push(p.info().clone());
            }
        }
        out.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(out)
    }

    /// Deletes a project folder and its cache.
    pub fn delete_project(&self, id: &ProjectId) -> Result<()> {
        let dir = self.project_dir(id);
        Project::open(&dir)?;
        fsutil::remove_dir_all(&dir)?;
        self.clear_project_cache(id)
    }

    /// Cache / temp folder for one project's generation (`.spp` copy, intermediate FBX, script JSON).
    pub fn project_cache_dir(&self, id: &ProjectId) -> PathBuf {
        self.folders.cache.join(id.as_str())
    }

    /// Deletes one project's cache folder (after a generation, or from the UI).
    pub fn clear_project_cache(&self, id: &ProjectId) -> Result<()> {
        fsutil::remove_dir_all(&self.project_cache_dir(id))
    }

    /// Deletes everything in the cache folder. Config and project data are not touched.
    pub fn clear_cache(&self) -> Result<()> {
        fsutil::clear_dir(&self.folders.cache)
    }

    /// Default output folder for an avatar: `Documents/<Display name>/<avatar>`. Only a suggestion: nothing is
    /// written there until the user picks it. Falls back to the home folder when there is no Documents folder.
    pub fn default_output_dir(&self, avatar_name: &str) -> Option<PathBuf> {
        let docs = self
            .documents
            .clone()
            .or_else(|| directories::BaseDirs::new().map(|b| b.home_dir().join("Documents")))?;
        Some(
            docs.join(crate::identity::DISPLAY_NAME)
                .join(fsutil::safe_file_name(avatar_name)),
        )
    }
}

/// Whether two absolute paths name the same file (case ignored on Windows and macOS, whose file systems usually do).
fn same_file(a: &Path, b: &Path) -> bool {
    if cfg!(any(windows, target_os = "macos")) {
        a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

#[cfg(test)]
mod tests;
