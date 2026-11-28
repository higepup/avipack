//! GUID index of a Unity project: every `.meta` under `Assets/`, `Packages/` and `Library/PackageCache/`.
//!
//! Paths are project paths with `/` separators, as Unity shows them: `Assets/...`, and `Packages/<name>/...` for
//! both embedded packages and the ones Unity unpacked to `Library/PackageCache/<name>@<version>`.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::unity::UnityGuid;

/// One asset of the project.
#[derive(Debug, Clone)]
pub(crate) struct Asset {
    pub guid: UnityGuid,
    /// The file on disk (without `.meta`).
    pub disk: PathBuf,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct GuidIndex {
    by_path: BTreeMap<String, Asset>,
    by_guid: HashMap<UnityGuid, String>,
}

impl GuidIndex {
    pub fn build(root: &Path) -> io::Result<Self> {
        let mut index = GuidIndex::default();
        index.scan(&root.join("Assets"), "Assets")?;
        index.scan(&root.join("Packages"), "Packages")?;
        let cache = root.join("Library").join("PackageCache");
        if cache.is_dir() {
            for entry in sorted_dir(&cache)? {
                let name = entry.file_name().to_string_lossy().into_owned();
                if entry.file_type()?.is_dir() {
                    let package = name.split('@').next().unwrap_or(&name);
                    index.scan(&entry.path(), &format!("Packages/{package}"))?;
                }
            }
        }
        Ok(index)
    }

    /// Adds every `.meta` below `dir`; its project path is `prefix`. Folders Unity ignores (`.name`, `name~`)
    /// are skipped, symbolic links are not followed.
    fn scan(&mut self, dir: &Path, prefix: &str) -> io::Result<()> {
        if !dir.is_dir() {
            return Ok(());
        }
        for entry in sorted_dir(dir)? {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name.ends_with('~') {
                continue;
            }
            let kind = entry.file_type()?;
            let path = format!("{prefix}/{name}");
            if kind.is_dir() {
                self.scan(&entry.path(), &path)?;
            } else if kind.is_file()
                && let Some(asset) = path.strip_suffix(".meta")
                && let Some(guid) = read_meta_guid(&entry.path())
            {
                // An asset already indexed under this path (an embedded package also in the cache) wins.
                if !self.by_path.contains_key(asset) {
                    let disk = entry.path().with_extension("");
                    self.by_guid.entry(guid).or_insert_with(|| asset.to_owned());
                    self.by_path.insert(asset.to_owned(), Asset { guid, disk });
                }
            }
        }
        Ok(())
    }

    pub fn get(&self, path: &str) -> Option<&Asset> {
        self.by_path.get(path)
    }

    pub fn path_of(&self, guid: &UnityGuid) -> Option<&str> {
        self.by_guid.get(guid).map(String::as_str)
    }

    /// Asset by GUID string.
    pub fn find(&self, guid: &str) -> Option<(&str, &Asset)> {
        let guid: UnityGuid = guid.parse().ok()?;
        let path = self.path_of(&guid)?;
        Some((path, self.by_path.get(path)?))
    }

    /// Every asset whose path starts with `prefix` (a folder; the folder itself included).
    pub fn under<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = (&'a str, &'a Asset)> + 'a {
        let folder = format!("{prefix}/");
        self.by_path
            .iter()
            .filter(move |(p, _)| p.as_str() == prefix || p.starts_with(&folder))
            .map(|(p, a)| (p.as_str(), a))
    }

    /// Every asset path with one of the extensions (lowercase, without the dot), in path order.
    pub fn with_extension<'a>(
        &'a self,
        exts: &'a [&str],
    ) -> impl Iterator<Item = (&'a str, &'a Asset)> + 'a {
        self.by_path
            .iter()
            .filter(move |(p, _)| exts.contains(&extension(p).as_str()))
            .map(|(p, a)| (p.as_str(), a))
    }
}

pub(crate) fn extension(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}

fn sorted_dir(dir: &Path) -> io::Result<Vec<fs::DirEntry>> {
    let mut entries = fs::read_dir(dir)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    Ok(entries)
}

/// The `guid:` line of a `.meta` file (read by hand: a GUID of only digits would otherwise become a number).
pub(crate) fn read_meta_guid(meta: &Path) -> Option<UnityGuid> {
    let text = fs::read_to_string(meta).ok()?;
    text.lines()
        .find_map(|l| l.strip_prefix("guid:"))
        .and_then(|g| g.trim().parse().ok())
}

/// Extensions of the files the reader opens (lowercase). Only these go into [`fingerprint`]; every other asset is
/// covered by its `.meta`, since the reader never looks inside it.
const READ_EXTENSIONS: &[&str] = &[
    "meta", "prefab", "unity", "asset", "mat", "shader", "json", "txt",
];

/// Adds the path and content of every file the index and reader may read: the text files under `Assets/`,
/// `Packages/` and each `Library/PackageCache/<name>@<version>`, with the same folders skipped as [`GuidIndex::scan`].
pub(crate) fn fingerprint(root: &Path, hasher: &mut blake3::Hasher) -> io::Result<()> {
    fingerprint_tree(&root.join("Assets"), "Assets", hasher)?;
    fingerprint_tree(&root.join("Packages"), "Packages", hasher)?;
    let cache = root.join("Library").join("PackageCache");
    if cache.is_dir() {
        for entry in sorted_dir(&cache)? {
            if entry.file_type()?.is_dir() {
                let name = entry.file_name().to_string_lossy().into_owned();
                fingerprint_tree(
                    &entry.path(),
                    &format!("Library/PackageCache/{name}"),
                    hasher,
                )?;
            }
        }
    }
    Ok(())
}

fn fingerprint_tree(dir: &Path, prefix: &str, hasher: &mut blake3::Hasher) -> io::Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in sorted_dir(dir)? {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name.ends_with('~') {
            continue;
        }
        let kind = entry.file_type()?;
        let path = format!("{prefix}/{name}");
        if kind.is_dir() {
            fingerprint_tree(&entry.path(), &path, hasher)?;
        } else if kind.is_file() && READ_EXTENSIONS.contains(&extension(&path).as_str()) {
            let mut file = fs::File::open(entry.path())?;
            let mut content = blake3::Hasher::new();
            io::copy(&mut file, &mut content)?;
            hasher.update(path.as_bytes());
            hasher.update(&[0]);
            hasher.update(content.finalize().as_bytes());
        }
    }
    Ok(())
}
