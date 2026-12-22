//! The project folder (doc/storage.md, project folder): a project is a folder `<name>.avipack` holding
//! `project.json`, `avatar.json`, `inputs.json` and `derived.json`, by default next to the main model. This module has
//! what the folder needs beyond the plain files: its name, where it may be made, how input paths are written in it
//! (relative to it where they can be, else absolute), how `derived.json` keeps cache keys instead of this computer's
//! cache paths, and finding inputs again by their content hash.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::inputs::{InputKind, Inputs, hash_path};
use super::project::PROJECT_FILE;
use super::project_file::resolve_path;
use super::{Result, StorageError};

/// The ending of a project folder's name: `<name>.<identifier>`.
pub fn project_folder_suffix() -> String {
    format!(".{}", crate::identity::IDENTIFIER)
}

/// The folder name of a project called `name`.
pub fn project_folder_name(name: &str) -> String {
    format!(
        "{}{}",
        super::fsutil::safe_file_name(name),
        project_folder_suffix()
    )
}

/// Whether `dir` is a project folder: it has a `project.json`. Its name is not checked (a folder renamed by hand or
/// cloned under another name still opens).
pub fn is_project_folder(dir: &Path) -> bool {
    dir.is_dir() && dir.join(PROJECT_FILE).is_file()
}

/// Whether a picked or dropped path opens a project: a project folder, its `project.json`, or an old project file
/// (`<name>.avipack.json`, task 085).
pub fn is_project_path(path: &Path) -> bool {
    super::project_file::is_project_file_name(path)
        || is_project_folder(path)
        || (path.is_file()
            && path.file_name().and_then(|n| n.to_str()) == Some(PROJECT_FILE)
            && path.parent().is_some_and(is_project_folder))
}

/// The folder a picked or dropped path names: the folder itself, or the folder of its `project.json`.
pub(crate) fn folder_of(path: &Path) -> PathBuf {
    if path.is_file() {
        path.parent().unwrap_or(path).to_path_buf()
    } else {
        path.to_path_buf()
    }
}

/// Why a project folder can't be made (or moved) into a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaceRefusal {
    /// The folder can't be written to.
    ReadOnly(PathBuf),
    /// The folder is (in) a texture folder the user gave; inputs are only read.
    InputFolder(PathBuf),
    /// The folder is (in) `folder`, one of Unity's own folders of the Unity project `project`
    /// ([`unity_own_folder`]); `suggestion` is the nearest allowed place from the Unity project's root up.
    UnityProject {
        project: PathBuf,
        folder: &'static str,
        suggestion: PathBuf,
    },
}

/// The folders in a Unity project's root that are Unity's: it imports `Assets` and `Packages` (and adds `.meta`
/// files), and manages, or may clear, the others. Everything else in the root is ignored by Unity.
const UNITY_FOLDERS: [&str; 8] = [
    "Assets",
    "Packages",
    "Library",
    "Temp",
    "Logs",
    "obj",
    "ProjectSettings",
    "UserSettings",
];

/// The part of `path` below `base` (empty when they are the same folder), or `None` when it is not in it. By the text
/// of the paths, case ignored where [`super::same_file`] ignores it; neither has to exist.
fn below<'a>(base: &Path, path: &'a Path) -> Option<&'a Path> {
    let mut rest = path.components();
    for part in base.components() {
        if !super::same_file(part.as_ref(), rest.next()?.as_ref()) {
            return None;
        }
    }
    Some(rest.as_path())
}

/// The name of the folder of the Unity project `project` that `dir` is (in) and nothing may be written to: one of
/// Unity's own folders in its root (`Assets`, `Packages`, `Library`, ..., found in any case). `None` for the root itself, any other
/// folder in it and places outside. Both paths absolute; `dir` need not exist.
pub fn unity_own_folder(project: &Path, dir: &Path) -> Option<&'static str> {
    let first = below(project, dir)?.components().next()?;
    let name = first.as_os_str().to_str()?;
    UNITY_FOLDERS
        .into_iter()
        .find(|f| f.eq_ignore_ascii_case(name))
}

fn is_unity_project(dir: &Path) -> bool {
    dir.join("Assets").is_dir() && dir.join("ProjectSettings").is_dir()
}

/// The Unity project (nearest first, one can lie in another) in whose own folders `dir` is, and that folder.
fn unity_folder_around(dir: &Path) -> Option<(PathBuf, &'static str)> {
    dir.ancestors().find_map(|project| {
        let folder = unity_own_folder(project, dir)?;
        is_unity_project(project).then(|| (project.to_path_buf(), folder))
    })
}

fn texture_folder_around<'a>(dir: &Path, texture_folders: &'a [PathBuf]) -> Option<&'a PathBuf> {
    texture_folders.iter().find(|t| below(t, dir).is_some())
}

/// Whether a project folder may be made in `parent` (doc/storage.md, project folder): not in one of Unity's own
/// folders of a Unity project (next to `Assets` is fine), not in one of the `texture_folders` given as inputs, not in
/// a read-only folder. Nothing is written.
pub fn check_placement(parent: &Path, texture_folders: &[PathBuf]) -> Result<()> {
    let parent = std::path::absolute(parent).map_err(|e| StorageError::io(parent, e))?;
    if let Some((project, folder)) = unity_folder_around(&parent) {
        let suggestion = project
            .ancestors()
            .find(|a| check_placement(a, texture_folders).is_ok())
            .or(project.parent())
            .unwrap_or(&project)
            .to_path_buf();
        return Err(StorageError::Refused(PlaceRefusal::UnityProject {
            project,
            folder,
            suggestion,
        }));
    }
    if let Some(input) = texture_folder_around(&parent, texture_folders) {
        return Err(StorageError::Refused(PlaceRefusal::InputFolder(
            input.clone(),
        )));
    }
    let meta = std::fs::metadata(&parent).map_err(|e| StorageError::io(&parent, e))?;
    if !meta.is_dir() {
        return Err(StorageError::io(
            &parent,
            std::io::Error::from(std::io::ErrorKind::NotADirectory),
        ));
    }
    if meta.permissions().readonly() {
        return Err(StorageError::Refused(PlaceRefusal::ReadOnly(parent)));
    }
    Ok(())
}

/// A free folder for a project called `name` in `parent`: `<name>.avipack`, else `<name> 2.avipack`, ...
pub(crate) fn free_folder(parent: &Path, name: &str, keep: Option<&Path>) -> PathBuf {
    let base = super::fsutil::safe_file_name(name);
    let suffix = project_folder_suffix();
    let mut n = 1;
    loop {
        let candidate = if n == 1 {
            parent.join(format!("{base}{suffix}"))
        } else {
            parent.join(format!("{base} {n}{suffix}"))
        };
        if !candidate.exists() || keep.is_some_and(|k| super::same_file(k, &candidate)) {
            return candidate;
        }
        n += 1;
    }
}

/// An I/O error creating or moving into a folder, as a refusal when the folder can't be written to.
pub(crate) fn refusal_for(dir: &Path, e: StorageError) -> StorageError {
    match &e {
        StorageError::Io { source, .. }
            if source.kind() == std::io::ErrorKind::PermissionDenied =>
        {
            StorageError::Refused(PlaceRefusal::ReadOnly(dir.to_path_buf()))
        }
        _ => e,
    }
}

/// How an input path is written next to its absolute form in a project folder `dir`: relative to `dir` with `/`
/// when the input is in the folder holding `dir` (or below), so it always starts with `../`; else none.
pub fn relative_form(dir: &Path, path: &Path) -> Option<String> {
    let base = dir.parent()?;
    let rest = path.strip_prefix(base).ok()?;
    if rest.as_os_str().is_empty() {
        return None;
    }
    let parts: Vec<_> = rest
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    Some(format!("../{}", parts.join("/")))
}

/// Marks a path in `derived.json` as a key into this project's cache folder on this computer.
pub const CACHE_KEY: &str = "$cache/";
/// Marks a path in `derived.json` as relative to the project folder (`$project/../textures/a.png`).
pub const PROJECT_KEY: &str = "$project/";

/// Where the paths of a project folder's files are resolved on this computer.
#[derive(Debug, Clone)]
pub(crate) struct PathContext<'a> {
    /// The project folder.
    pub dir: &'a Path,
    /// This project's cache folder.
    pub cache: &'a Path,
    /// The folder that held the project folder when its inputs were last written, when the folder was moved
    /// without its inputs (found from an input whose absolute path still works but whose relative one does not).
    pub old_base: Option<PathBuf>,
    /// Whether relative forms are written at all (not for a project in the app folders).
    pub relative: bool,
}

fn slash_join(rest: &Path) -> String {
    rest.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

impl PathContext<'_> {
    /// A path string as it is written to `derived.json`: under the cache a cache key, next to the project folder
    /// relative to it, else as it is.
    fn path_to_file(&self, s: &str) -> Option<String> {
        let p = Path::new(s);
        if !p.is_absolute() {
            return None;
        }
        if let Ok(rest) = p.strip_prefix(self.cache)
            && !rest.as_os_str().is_empty()
        {
            return Some(format!("{CACHE_KEY}{}", slash_join(rest)));
        }
        if self.relative {
            return relative_form(self.dir, p).map(|r| format!("{PROJECT_KEY}{r}"));
        }
        None
    }

    /// The reverse of [`Self::path_to_file`]; `missing_cache` is set when a cache key names a file that is not here.
    fn path_from_file(&self, s: &str, missing_cache: &mut bool) -> Option<String> {
        if let Some(key) = s.strip_prefix(CACHE_KEY) {
            let p = resolve_path(self.cache, key);
            if !p.exists() {
                *missing_cache = true;
            }
            return Some(p.to_string_lossy().into_owned());
        }
        let rel = s.strip_prefix(PROJECT_KEY)?;
        let p = resolve_path(self.dir, rel);
        if !p.exists()
            && let (Some(old), Some(rest)) = (&self.old_base, rel.strip_prefix("../"))
        {
            let q = resolve_path(old, rest);
            if q.exists() {
                return Some(q.to_string_lossy().into_owned());
            }
        }
        Some(p.to_string_lossy().into_owned())
    }

    /// Rewrites every path string in `derived.json`'s content for writing it ([`Self::path_to_file`]).
    pub fn derived_to_file(&self, value: &mut Value) {
        map_strings(value, &mut |s| self.path_to_file(s));
    }

    /// Rewrites `derived.json`'s keys back to paths on this computer; returns whether a cache key names a file that
    /// is not in the cache (cleared, or the project came from another computer).
    pub fn derived_from_file(&self, value: &mut Value) -> bool {
        let mut missing = false;
        map_strings(value, &mut |s| self.path_from_file(s, &mut missing));
        missing
    }
}

fn map_strings(value: &mut Value, f: &mut impl FnMut(&str) -> Option<String>) {
    match value {
        Value::String(s) => {
            if let Some(new) = f(s) {
                *s = new;
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| map_strings(v, f)),
        Value::Object(map) => map.values_mut().for_each(|v| map_strings(v, f)),
        _ => {}
    }
}

/// Most entries looked at under a folder picked to find inputs in, so a huge folder (a whole drive) stays quick.
const LOCATE_MAX_ENTRIES: usize = 50_000;
/// How deep the search goes below the picked folder.
const LOCATE_MAX_DEPTH: usize = 8;

/// Looks for the inputs that are not where `inputs` says under `root` (doc/storage.md, project folder): a file or
/// folder of the same kind whose content hash matches the recorded one, the same name first, then for files any with
/// the same extension. An input that was never read (no hash) is matched by name. Found records get the new path
/// and keep their hash, so nothing is read again that need not be. Returns the paths that were found, as they were.
pub fn locate_inputs(inputs: &mut Inputs, root: &Path) -> Vec<PathBuf> {
    let missing: Vec<usize> = (0..inputs.inputs.len())
        .filter(|&i| !inputs.inputs[i].path.exists())
        .collect();
    if missing.is_empty() {
        return Vec::new();
    }
    let mut entries = Vec::new();
    collect_entries(root, 0, &mut entries);
    let mut found = Vec::new();
    for i in missing {
        let record = &inputs.inputs[i];
        let is_dir = record.kind == InputKind::Directory;
        let name = record
            .path
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase());
        let ext = record
            .path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase());
        let matches = |p: &Path| {
            if record.hash.is_empty() {
                return true;
            }
            hash_path(p).is_ok_and(|(kind, hash)| kind == record.kind && hash == record.hash)
        };
        let same_name = entries.iter().filter(|(p, d)| {
            *d == is_dir && p.file_name().map(|n| n.to_string_lossy().to_lowercase()) == name
        });
        let mut hit = same_name.clone().find(|(p, _)| matches(p)).map(|(p, _)| p);
        if hit.is_none() && !is_dir && !record.hash.is_empty() {
            hit = entries
                .iter()
                .filter(|(p, d)| {
                    !*d && p.extension().map(|e| e.to_string_lossy().to_lowercase()) == ext
                })
                .take(500)
                .find(|(p, _)| matches(p))
                .map(|(p, _)| p);
        }
        if let Some(p) = hit {
            found.push(record.path.clone());
            inputs.inputs[i].path = p.clone();
        }
    }
    found
}

fn collect_entries(dir: &Path, depth: usize, out: &mut Vec<(PathBuf, bool)>) {
    if depth == 0 && dir.is_file() {
        out.push((dir.to_path_buf(), false));
        return;
    }
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut subdirs = Vec::new();
    for entry in read.flatten() {
        if out.len() >= LOCATE_MAX_ENTRIES {
            return;
        }
        let p = entry.path();
        let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
        out.push((p.clone(), is_dir));
        if is_dir {
            subdirs.push(p);
        }
    }
    if depth < LOCATE_MAX_DEPTH {
        for d in subdirs {
            collect_entries(&d, depth + 1, out);
        }
    }
}
