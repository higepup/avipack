//! Where the app keeps its files (doc/storage.md).
//!
//! - [`Folders`]: the config, data and cache folders, resolved per OS with the `directories` crate from the
//!   names in [`crate::identity`]
//! - [`Storage`]: avatar projects (create / open / list), app settings file, cache clearing, default output folder
//! - [`Project`]: one avatar project folder with `project.json`, `avatar.json`, `derived.json`, `inputs.json`, by
//!   default next to the main model (doc/storage.md, project folder); the project list in the app folders
//! - [`ProjectFile`]: the old project file (task 085), only read now: opening one makes it a project folder
//! - [`Inputs`]: the input paths and their hashes, so unchanged inputs are not derived again
//! - [`migrate_previous`]: moves the storage folders of a previous app name once (doc/distribution.md, naming)
//!
//! The user's input files are only ever read here; everything is written under the app's own folders or in a project
//! folder.

mod error;
mod folders;
pub(crate) mod fsutil;
mod inputs;
mod migrate;
mod project;
mod project_file;
mod project_folder;

pub use error::{Result, StorageError};
pub use folders::{AppNames, BaseFolders, Folders, Os};
pub use inputs::{
    AdditionalModelInput, CollectionPicks, InputKind, InputRecord, Inputs, hash_path,
};
pub use migrate::{Migration, migrate_previous};
pub use project::{FileSync, Project, ProjectId, ProjectInfo};
pub use project_file::{
    PROJECT_FILE_VERSION, ProjectFile, SharedInput, is_project_file_name, project_file_suffix,
    resolve_path, shared_path,
};
pub use project_folder::{
    CACHE_KEY, PROJECT_KEY, PlaceRefusal, check_placement, is_project_folder, is_project_path,
    locate_inputs, project_folder_name, project_folder_suffix, relative_form, unity_own_folder,
};

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Folder under the data folder that holds one folder per avatar project.
///
/// On macOS the config and data folders are the same, so projects get their own subfolder.
pub const PROJECTS_DIR: &str = "projects";

/// App settings file in the config folder (Blender / Painter paths, last folders, UI state, language).
pub const SETTINGS_FILE: &str = "settings.json";

/// The project list in the data folder: where each project folder is on this computer (doc/storage.md, project
/// folder).
pub const PROJECT_LIST_FILE: &str = "projects.json";

/// Contents of `projects.json`: project id -> where its folder is.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct ProjectList {
    #[serde(default)]
    projects: BTreeMap<ProjectId, ListEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct ListEntry {
    /// The project folder, absolute.
    path: PathBuf,
    /// The name it had when last seen, shown while the folder is not found.
    name: String,
}

/// One project in the project list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectEntry {
    /// `project.json`; for a folder that is not found the id and the name last seen.
    pub info: ProjectInfo,
    /// The project folder.
    pub dir: PathBuf,
    /// The folder is there.
    pub found: bool,
    /// The project lives in the app folders (an old project, or a new one without a model yet).
    pub in_app_folders: bool,
}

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

    /// Folder holding the projects kept in the app folders (old ones, and new ones without a model yet).
    pub fn projects_dir(&self) -> PathBuf {
        self.folders.data.join(PROJECTS_DIR)
    }

    fn list_file(&self) -> PathBuf {
        self.folders.data.join(PROJECT_LIST_FILE)
    }

    fn read_list(&self) -> Result<ProjectList> {
        Ok(fsutil::read_json(&self.list_file())?.unwrap_or_default())
    }

    fn write_list(&self, list: &ProjectList) -> Result<()> {
        fsutil::write_json_if_changed(&self.list_file(), list)
    }

    /// Notes where a project folder is (and its name) in the project list.
    fn register(&self, project: &Project) -> Result<()> {
        if project.in_app_folders() {
            return Ok(());
        }
        let mut list = self.read_list()?;
        list.projects.insert(
            project.id().clone(),
            ListEntry {
                path: project.dir().to_path_buf(),
                name: project.info().name.clone(),
            },
        );
        self.write_list(&list)
    }

    /// Creates a new, empty avatar project with a fresh id in the app folders (it moves next to its model when the
    /// model is picked, `Self::move_project`).
    pub fn create_project(&self, name: &str) -> Result<Project> {
        Project::create(&self.projects_dir(), &self.folders.cache, name)
    }

    /// Creates a new project folder `<name>.avipack` (`<name> 2.avipack`, ... when taken) in `parent`, after
    /// [`check_placement`] with the texture folders given as inputs, and adds it to the project list.
    pub fn create_project_in(
        &self,
        parent: &Path,
        name: &str,
        texture_folders: &[PathBuf],
    ) -> Result<Project> {
        let parent = std::path::absolute(parent).map_err(|e| StorageError::io(parent, e))?;
        check_placement(&parent, texture_folders)?;
        let dir = project_folder::free_folder(&parent, name, None);
        std::fs::create_dir(&dir)
            .map_err(|e| project_folder::refusal_for(&parent, StorageError::io(&dir, e)))?;
        let project = Project::new_at(
            dir,
            ProjectId::new_random(),
            name,
            &self.folders.cache,
            false,
        );
        project.save_info()?;
        self.register(&project)?;
        Ok(project)
    }

    /// The folder of one project in the app folders (`project.json`, `avatar.json`, `derived.json`, `inputs.json`).
    pub fn project_dir(&self, id: &ProjectId) -> PathBuf {
        self.projects_dir().join(id.as_str())
    }

    /// Moves a project into a project folder in `parent` (from the app folders, or from where its folder is now),
    /// after [`check_placement`] with the texture folders given as inputs. Its input paths are written again for the new place
    /// (relative where they can be), the project list follows. Nothing happens when it is already there.
    pub fn move_project(
        &self,
        project: &mut Project,
        parent: &Path,
        texture_folders: &[PathBuf],
    ) -> Result<()> {
        let parent = std::path::absolute(parent).map_err(|e| StorageError::io(parent, e))?;
        if !project.in_app_folders() && project.dir().parent() == Some(parent.as_path()) {
            return Ok(());
        }
        check_placement(&parent, texture_folders)?;
        let records = project.read_inputs()?;
        let derived = project.read_derived()?;
        let target = project_folder::free_folder(&parent, &project.info().name, None);
        fsutil::move_dir(project.dir(), &target)
            .map_err(|e| project_folder::refusal_for(&parent, e))?;
        project.moved_to(target);
        project.save_info()?;
        project.write_inputs(&records)?;
        if let Some(d) = &derived {
            project.write_derived(d)?;
        }
        self.register(project)
    }

    /// Renames a project; a project folder is renamed to `<name>.avipack` with it (refused when another folder has
    /// that name), and the project list follows.
    pub fn rename_project(&self, project: &mut Project, name: &str) -> Result<()> {
        if !project.in_app_folders()
            && let Some(parent) = project.dir().parent()
        {
            let target = parent.join(project_folder_name(name));
            if target != project.dir() {
                if target.exists() && !same_file(&target, project.dir()) {
                    return Err(StorageError::FolderTaken(target));
                }
                std::fs::rename(project.dir(), &target)
                    .map_err(|e| StorageError::io(project.dir(), e))?;
                project.moved_to(target);
            }
        }
        project.rename(name)?;
        self.register(project)
    }

    /// Opens a project folder someone picked or dropped (the folder or its `project.json`) and adds it to the project
    /// list. A copy of a folder whose id is known at another place that still has it gets a new id, so both can be
    /// opened (their caches and settings stay apart).
    pub fn open_project_folder(&self, path: &Path) -> Result<Project> {
        let path = std::path::absolute(path).map_err(|e| StorageError::io(path, e))?;
        let dir = project_folder::folder_of(&path);
        if dir.parent() == Some(self.projects_dir().as_path()) {
            return Project::open(&dir, &self.folders.cache, true);
        }
        let mut project = Project::open(&dir, &self.folders.cache, false)?;
        let list = self.read_list()?;
        let elsewhere = |id: &ProjectId| {
            list.projects
                .get(id)
                .is_some_and(|e| !same_file(&e.path, &dir) && self.has_project_at(&e.path, id))
                || self.project_dir(id).join(project::PROJECT_FILE).is_file()
        };
        if elsewhere(project.id()) {
            project.renew_id(&self.folders.cache)?;
        }
        self.register(&project)?;
        Ok(project)
    }

    fn has_project_at(&self, dir: &Path, id: &ProjectId) -> bool {
        Project::open(dir, &self.folders.cache, false).is_ok_and(|p| p.id() == id)
    }

    /// A project folder that is not found picked again (the folder or its `project.json`): it must be the same
    /// project (same id); the project list then has its new place.
    pub fn locate_project(&self, id: &ProjectId, path: &Path) -> Result<Project> {
        let path = std::path::absolute(path).map_err(|e| StorageError::io(path, e))?;
        let dir = project_folder::folder_of(&path);
        let project = Project::open(&dir, &self.folders.cache, false)?;
        if project.id() != id {
            return Err(StorageError::OtherProject(dir));
        }
        self.register(&project)?;
        Ok(project)
    }

    /// Takes a project out of the project list; its folder (when there) is not touched.
    pub fn forget_project(&self, id: &ProjectId) -> Result<()> {
        let mut list = self.read_list()?;
        if list.projects.remove(id).is_some() {
            self.write_list(&list)?;
        }
        Ok(())
    }

    /// Opens an old project file (task 085): it becomes a project folder next to it (`<name>.avipack`, opened again
    /// when it is already there). An old project in the app folders kept in that file is read from it and moved
    /// there; otherwise a new project is made with the file's name, inputs and config. Where the file's folder
    /// can't take a project folder (read-only, an input folder, a Unity project), the project stays in the app
    /// folders, and the app offers to move it. The file itself is left as it is.
    pub fn open_project_file(&self, path: &Path) -> Result<Project> {
        let path = std::path::absolute(path).map_err(|e| StorageError::io(path, e))?;
        let file =
            ProjectFile::read(&path)?.ok_or_else(|| StorageError::NotAProject(path.clone()))?;
        let base = path.parent().unwrap_or(Path::new("")).to_path_buf();
        let name = match file.name.trim() {
            "" => path
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.trim_end_matches(&project_file_suffix()).to_owned())
                .unwrap_or_default(),
            n => n.to_owned(),
        };
        let records = file.records(&base, &Inputs::default());
        let dirs: Vec<PathBuf> = records
            .inputs
            .iter()
            .filter(|r| r.kind == InputKind::Directory)
            .map(|r| r.path.clone())
            .collect();
        for info in self.list_projects()? {
            if info.in_app_folders
                && info
                    .info
                    .file
                    .as_deref()
                    .is_some_and(|f| same_file(f, &path))
            {
                let mut project = self.open_project(&info.info.id)?;
                project.sync_from_file()?;
                match self.move_project(&mut project, &base, &dirs) {
                    Ok(()) | Err(StorageError::Refused(_)) => return Ok(project),
                    Err(e) => return Err(e),
                }
            }
        }
        let existing = base.join(project_folder_name(&name));
        if is_project_folder(&existing) {
            return self.open_project_folder(&existing);
        }
        let project = match self.create_project_in(&base, &name, &dirs) {
            Ok(p) => p,
            Err(StorageError::Refused(_)) => self.create_project(&name)?,
            Err(e) => return Err(e),
        };
        project.write_inputs(&records)?;
        if let Some(a) = &file.avatar {
            project.write_avatar(a)?;
        }
        Ok(project)
    }

    /// Opens an existing project by id: from the project list, else from the app folders.
    pub fn open_project(&self, id: &ProjectId) -> Result<Project> {
        if let Some(e) = self.read_list()?.projects.get(id) {
            let project = Project::open(&e.path, &self.folders.cache, false)?;
            if project.id() != id {
                return Err(StorageError::NotAProject(e.path.clone()));
            }
            return Ok(project);
        }
        Project::open(&self.project_dir(id), &self.folders.cache, true)
    }

    /// All projects, sorted by name (case-insensitive) then id: those in the project list (a folder that is gone
    /// shows as not found) and those in the app folders. Folders in the app folders without a readable
    /// `project.json` are skipped, they are not the app's projects.
    pub fn list_projects(&self) -> Result<Vec<ProjectEntry>> {
        let mut out = Vec::new();
        for (id, e) in &self.read_list()?.projects {
            let entry = match Project::open(&e.path, &self.folders.cache, false) {
                Ok(p) if p.id() == id => ProjectEntry {
                    info: p.info().clone(),
                    dir: e.path.clone(),
                    found: true,
                    in_app_folders: false,
                },
                _ => ProjectEntry {
                    info: ProjectInfo {
                        id: id.clone(),
                        name: e.name.clone(),
                        created: 0,
                        file: None,
                    },
                    dir: e.path.clone(),
                    found: false,
                    in_app_folders: false,
                },
            };
            out.push(entry);
        }
        let dir = self.projects_dir();
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => Some(e),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(StorageError::io(&dir, e)),
        };
        for entry in entries.into_iter().flatten() {
            let entry = entry.map_err(|e| StorageError::io(&dir, e))?;
            if !entry.path().is_dir() {
                continue;
            }
            if let Ok(p) = Project::open(&entry.path(), &self.folders.cache, true)
                && !out.iter().any(|o| o.info.id == *p.id())
            {
                out.push(ProjectEntry {
                    info: p.info().clone(),
                    dir: entry.path(),
                    found: true,
                    in_app_folders: true,
                });
            }
        }
        out.sort_by(|a, b| {
            a.info
                .name
                .to_lowercase()
                .cmp(&b.info.name.to_lowercase())
                .then_with(|| a.info.id.cmp(&b.info.id))
        });
        Ok(out)
    }

    /// Deletes a project and its cache. A project folder loses the app's files (`project.json`, `avatar.json`,
    /// `inputs.json`, `derived.json`) and then itself when nothing else is in it; it leaves the project list.
    pub fn delete_project(&self, id: &ProjectId) -> Result<()> {
        if let Some(e) = self.read_list()?.projects.get(id).cloned() {
            if self.has_project_at(&e.path, id) {
                for f in [
                    project::PROJECT_FILE,
                    project::AVATAR_FILE,
                    project::INPUTS_FILE,
                    project::DERIVED_FILE,
                ] {
                    fsutil::remove_file(&e.path.join(f))?;
                    fsutil::remove_file(&e.path.join(format!("{f}.tmp")))?;
                }
                // only when empty: anything else in it is the user's
                let _ = std::fs::remove_dir(&e.path);
            }
            self.forget_project(id)?;
            return self.clear_project_cache(id);
        }
        let dir = self.project_dir(id);
        Project::open(&dir, &self.folders.cache, true)?;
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
pub(crate) fn same_file(a: &Path, b: &Path) -> bool {
    if cfg!(any(windows, target_os = "macos")) {
        a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

#[cfg(test)]
mod tests;
