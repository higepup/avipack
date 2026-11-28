//! The `.unitypackage` container.
//!
//! A package is a gzip-compressed tar. Every asset is a folder named after its GUID holding:
//! - `asset`: the file's bytes (missing for folders)
//! - `asset.meta`: the `.meta` file (`fileFormatVersion`, `guid`, importer settings)
//! - `pathname`: the asset's project path, e.g. `Assets/Avipack/<avatar>/Textures/Body.png`
//!
//! Unity imports by GUID: an asset whose GUID is already in the project overwrites it in place, wherever it is.
//! Everything of an avatar sits under `Assets/<display name>/<avatar>` (doc/distribution.md, naming); each folder
//! up to `Assets/<display name>` gets its own entry so its GUID is stable too. The output is byte-for-byte the same
//! for the same input; each file's time comes from its contents, so Unity sees changed files on a reimport.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::path::Path;

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;

use super::guid::UnityGuid;
use crate::identity::DISPLAY_NAME;

/// What goes into an asset's `.meta` file after the `fileFormatVersion` and `guid` lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Meta {
    /// Nothing: Unity picks the importer for the file extension with its default settings and keeps the GUID.
    Default,
    /// Importer settings as Unity YAML, starting at the importer's top-level key (e.g. `TextureImporter:`).
    Importer(String),
}

/// One asset (or folder) of a package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageEntry {
    pub guid: UnityGuid,
    /// Project path with `/` separators, starting at `Assets/`.
    pub pathname: String,
    /// The file's bytes; `None` for a folder.
    pub asset: Option<Vec<u8>>,
    /// The full `.meta` text.
    pub meta: String,
}

impl PackageEntry {
    pub fn is_folder(&self) -> bool {
        self.asset.is_none()
    }
}

#[derive(Debug)]
pub enum PackageError {
    /// A path that can't be an asset path, with the reason.
    InvalidPath {
        path: String,
        reason: &'static str,
    },
    /// The same path added twice.
    DuplicatePath(String),
    /// Two paths with the same GUID (only possible with GUIDs taken over from a Unity project).
    DuplicateGuid {
        guid: UnityGuid,
        first: String,
        second: String,
    },
    /// A package that can't be read back.
    Malformed(String),
    Io(io::Error),
}

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPath { path, reason } => {
                write!(f, "invalid asset path {path:?}: {reason}")
            }
            Self::DuplicatePath(p) => write!(f, "asset path added twice: {p}"),
            Self::DuplicateGuid {
                guid,
                first,
                second,
            } => write!(f, "GUID {guid} used by both {first} and {second}"),
            Self::Malformed(m) => write!(f, "malformed unitypackage: {m}"),
            Self::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for PackageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for PackageError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// The package of one avatar: assets under `Assets/<display name>/<avatar>`, addressed by their path relative to
/// that folder (e.g. `Textures/Body_BaseMap.png`).
#[derive(Debug, Clone)]
pub struct AvatarPackage {
    avatar: String,
    folder: String,
    project_guids: HashMap<String, UnityGuid>,
    files: BTreeMap<String, (Vec<u8>, Meta)>,
}

impl AvatarPackage {
    /// Empty package for `avatar`. The avatar's name is part of every derived GUID; its folder name is the name
    /// made safe for file systems.
    pub fn new(avatar: &str) -> Self {
        Self {
            avatar: avatar.to_owned(),
            folder: format!("Assets/{DISPLAY_NAME}/{}", folder_name(avatar)),
            project_guids: HashMap::new(),
            files: BTreeMap::new(),
        }
    }

    /// GUIDs read from the user's Unity project, by project path (`Assets/...`). They win over derived GUIDs, so a
    /// package overwrites what the project already has at those paths.
    pub fn with_project_guids(mut self, guids: HashMap<String, UnityGuid>) -> Self {
        self.project_guids = guids;
        self
    }

    /// The avatar's folder, `Assets/<display name>/<avatar>`.
    pub fn folder(&self) -> &str {
        &self.folder
    }

    /// Project path of an asset given relative to the avatar folder.
    pub fn unity_path(&self, rel: &str) -> Result<String, PackageError> {
        check_rel_path(rel)?;
        Ok(format!("{}/{rel}", self.folder))
    }

    /// GUID of an asset given relative to the avatar folder (also before it is added, so other assets can
    /// reference it).
    pub fn guid(&self, rel: &str) -> Result<UnityGuid, PackageError> {
        let path = self.unity_path(rel)?;
        Ok(self
            .project_guids
            .get(&path)
            .copied()
            .unwrap_or_else(|| UnityGuid::for_avatar_asset(&self.avatar, rel)))
    }

    /// Adds a file at `rel` (relative to the avatar folder) and returns its GUID. Its folders are added
    /// automatically.
    pub fn add_asset(
        &mut self,
        rel: &str,
        contents: impl Into<Vec<u8>>,
        meta: Meta,
    ) -> Result<UnityGuid, PackageError> {
        let guid = self.guid(rel)?;
        if self.files.contains_key(rel) {
            return Err(PackageError::DuplicatePath(self.unity_path(rel)?));
        }
        self.files.insert(rel.to_owned(), (contents.into(), meta));
        Ok(guid)
    }

    /// Every entry of the package, folders included, sorted by path.
    pub fn entries(&self) -> Result<Vec<PackageEntry>, PackageError> {
        let app_folder = format!("Assets/{DISPLAY_NAME}");
        let mut folders = BTreeMap::new();
        folders.insert(app_folder.clone(), self.folder_guid(&app_folder, None));
        folders.insert(
            self.folder.clone(),
            self.folder_guid(&self.folder, Some("")),
        );
        for rel in self.files.keys() {
            let mut end = 0;
            while let Some(i) = rel[end..].find('/') {
                end += i;
                let sub = &rel[..end];
                let path = format!("{}/{sub}", self.folder);
                let guid = self.folder_guid(&path, Some(sub));
                folders.insert(path, guid);
                end += 1;
            }
        }

        let mut entries: Vec<PackageEntry> = folders
            .into_iter()
            .map(|(pathname, guid)| PackageEntry {
                guid,
                pathname,
                asset: None,
                meta: folder_meta(guid),
            })
            .collect();
        for (rel, (contents, meta)) in &self.files {
            let pathname = self.unity_path(rel)?;
            if folders_contain(&entries, &pathname) {
                return Err(PackageError::InvalidPath {
                    path: pathname,
                    reason: "a folder has the same path",
                });
            }
            let guid = self.guid(rel)?;
            entries.push(PackageEntry {
                guid,
                meta: asset_meta(guid, meta),
                pathname,
                asset: Some(contents.clone()),
            });
        }
        entries.sort_by(|a, b| a.pathname.cmp(&b.pathname));

        let mut seen: HashMap<UnityGuid, &str> = HashMap::new();
        for e in &entries {
            if e.guid.is_nil() {
                return Err(PackageError::InvalidPath {
                    path: e.pathname.clone(),
                    reason: "nil GUID",
                });
            }
            if let Some(first) = seen.insert(e.guid, &e.pathname) {
                return Err(PackageError::DuplicateGuid {
                    guid: e.guid,
                    first: first.to_owned(),
                    second: e.pathname.clone(),
                });
            }
        }
        Ok(entries)
    }

    /// Writes the package (gzip tar) to `out`.
    pub fn write<W: Write>(&self, out: W) -> Result<(), PackageError> {
        let entries = self.entries()?;
        let gz = GzEncoder::new(out, Compression::default());
        let mut tar = tar::Builder::new(gz);
        for e in &entries {
            let dir = e.guid.to_string();
            if let Some(asset) = &e.asset {
                append_file(&mut tar, &format!("{dir}/asset"), asset)?;
            }
            append_file(&mut tar, &format!("{dir}/asset.meta"), e.meta.as_bytes())?;
            append_file(&mut tar, &format!("{dir}/pathname"), e.pathname.as_bytes())?;
        }
        tar.into_inner()?.finish()?.flush()?;
        Ok(())
    }

    /// The package as bytes.
    pub fn to_bytes(&self) -> Result<Vec<u8>, PackageError> {
        let mut out = Vec::new();
        self.write(&mut out)?;
        Ok(out)
    }

    /// Writes the package to a file. The caller makes sure the user picked the folder and agreed to replace an
    /// existing file (doc/storage.md).
    pub fn write_to_file(&self, path: &Path) -> Result<(), PackageError> {
        let mut out = BufWriter::new(File::create(path)?);
        self.write(&mut out)?;
        out.flush()?;
        Ok(())
    }

    /// GUID of a folder: from the Unity project if it has the folder, else derived. `rel` is the folder relative
    /// to the avatar folder, `None` for the app folder.
    fn folder_guid(&self, path: &str, rel: Option<&str>) -> UnityGuid {
        self.project_guids
            .get(path)
            .copied()
            .unwrap_or_else(|| match rel {
                Some(rel) => UnityGuid::for_avatar_asset(&self.avatar, rel),
                None => UnityGuid::for_app_folder(),
            })
    }
}

fn folders_contain(entries: &[PackageEntry], path: &str) -> bool {
    entries.iter().any(|e| e.is_folder() && e.pathname == path)
}

fn append_file<W: Write>(
    tar: &mut tar::Builder<W>,
    path: &str,
    data: &[u8],
) -> Result<(), PackageError> {
    let mut header = tar::Header::new_ustar();
    header.set_path(path)?;
    header.set_size(data.len() as u64);
    header.set_mode(0o644);
    header.set_mtime(content_mtime(data));
    header.set_entry_type(tar::EntryType::Regular);
    header.set_cksum();
    tar.append(&header, data)?;
    Ok(())
}

/// The modification time of a file in the package, from its contents: the same bytes always get the same time
/// (the package stays byte-for-byte the same), other bytes another one.
///
/// Unity keeps the tar's times on the files it extracts and only reimports a file whose time changed (checked in
/// Unity 2022.3, task 028): with one fixed time for everything a reimport replaced the files on disk but Unity
/// kept the old textures, model and import settings. The time is somewhere in 2000-2019, never in the future.
fn content_mtime(data: &[u8]) -> u64 {
    const START: u64 = 946_684_800; // 2000-01-01
    const SPAN: u64 = 20 * 365 * 24 * 3600;
    let hash = blake3::hash(data);
    let mut first = [0u8; 8];
    first.copy_from_slice(&hash.as_bytes()[..8]);
    START + u64::from_le_bytes(first) % SPAN
}

fn asset_meta(guid: UnityGuid, meta: &Meta) -> String {
    let mut s = format!("fileFormatVersion: 2\nguid: {guid}\n");
    if let Meta::Importer(body) = meta {
        s.push_str(body);
        if !body.ends_with('\n') {
            s.push('\n');
        }
    }
    s
}

fn folder_meta(guid: UnityGuid) -> String {
    format!(
        "fileFormatVersion: 2\nguid: {guid}\nfolderAsset: yes\nDefaultImporter:\n  externalObjects: {{}}\n  userData: \n  assetBundleName: \n  assetBundleVariant: \n"
    )
}

/// Characters Windows, macOS or Unity don't accept in a file name.
fn is_bad_char(c: char) -> bool {
    c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
}

fn is_reserved_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit())
}

/// The avatar's name made safe as a folder name.
fn folder_name(avatar: &str) -> String {
    let s: String = avatar
        .chars()
        .map(|c| if is_bad_char(c) { '_' } else { c })
        .collect();
    let s = s.trim().trim_end_matches('.').trim_end().to_owned();
    if s.is_empty() || s.chars().all(|c| c == '.') {
        "Avatar".to_owned()
    } else if is_reserved_name(&s) {
        format!("{s}_")
    } else {
        s
    }
}

/// Checks a path relative to the avatar folder: `/` separated, no empty, `.` or `..` parts, file-system-safe names.
fn check_rel_path(rel: &str) -> Result<(), PackageError> {
    let bad = |reason| {
        Err(PackageError::InvalidPath {
            path: rel.to_owned(),
            reason,
        })
    };
    if rel.is_empty() {
        return bad("empty");
    }
    for part in rel.split('/') {
        if part.is_empty() {
            return bad("empty path component (leading, trailing or double '/')");
        }
        if part == "." || part == ".." {
            return bad("'.' or '..' component");
        }
        if part.chars().any(is_bad_char) {
            return bad("character not allowed in file names");
        }
        if part.ends_with('.') || part.ends_with(' ') || part.starts_with(' ') {
            return bad("component starts with a space or ends with a space or '.'");
        }
        if is_reserved_name(part) {
            return bad("reserved file name");
        }
        if part.to_ascii_lowercase().ends_with(".meta") {
            return bad("'.meta' files are written by the package itself");
        }
    }
    Ok(())
}

/// Reads a `.unitypackage` back (dev checks, tests). Entries are sorted by path; preview images are ignored.
pub fn read_package<R: Read>(input: R) -> Result<Vec<PackageEntry>, PackageError> {
    #[derive(Default)]
    struct Parts {
        asset: Option<Vec<u8>>,
        meta: Option<String>,
        pathname: Option<String>,
    }
    let mut parts: BTreeMap<String, Parts> = BTreeMap::new();
    let mut tar = tar::Archive::new(GzDecoder::new(input));
    for entry in tar.entries()? {
        let mut entry = entry?;
        if entry.header().entry_type().is_dir() {
            continue;
        }
        let path = entry.path()?.to_string_lossy().replace('\\', "/");
        let path = path.trim_start_matches("./");
        let Some((dir, name)) = path.split_once('/') else {
            return Err(PackageError::Malformed(format!(
                "file outside a GUID folder: {path}"
            )));
        };
        let mut data = Vec::new();
        entry.read_to_end(&mut data)?;
        let p = parts.entry(dir.to_owned()).or_default();
        let text = |data: Vec<u8>| {
            String::from_utf8(data)
                .map_err(|_| PackageError::Malformed(format!("{path} is not UTF-8")))
        };
        match name {
            "asset" => p.asset = Some(data),
            "asset.meta" => p.meta = Some(text(data)?),
            // Unity sometimes adds a second line ("00") after the path.
            "pathname" => p.pathname = Some(text(data)?.lines().next().unwrap_or("").to_owned()),
            _ => {}
        }
    }

    let mut entries = Vec::new();
    for (dir, p) in parts {
        let guid = dir
            .parse::<UnityGuid>()
            .map_err(|e| PackageError::Malformed(e.to_string()))?;
        let missing = |what| PackageError::Malformed(format!("{dir} has no {what}"));
        entries.push(PackageEntry {
            guid,
            pathname: p.pathname.ok_or_else(|| missing("pathname"))?,
            asset: p.asset,
            meta: p.meta.ok_or_else(|| missing("asset.meta"))?,
        });
    }
    entries.sort_by(|a, b| a.pathname.cmp(&b.pathname));
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 1x1 white PNG.
    const PNG: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90,
        0x77, 0x53, 0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x08, 0xd7, 0x63, 0xf8,
        0xff, 0xff, 0x3f, 0x00, 0x05, 0xfe, 0x02, 0xfe, 0xdc, 0xcc, 0x59, 0xe7, 0x00, 0x00, 0x00,
        0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];

    fn sample() -> AvatarPackage {
        let mut p = AvatarPackage::new("Example");
        p.add_asset("Textures/Body_BaseMap.png", PNG, Meta::Default)
            .unwrap();
        p.add_asset(
            "Notes.txt",
            "hello",
            Meta::Importer("TextScriptImporter:\n  userData: ".into()),
        )
        .unwrap();
        p
    }

    #[test]
    fn writes_and_reads_back() {
        let p = sample();
        let entries = read_package(p.to_bytes().unwrap().as_slice()).unwrap();
        let paths: Vec<_> = entries.iter().map(|e| e.pathname.as_str()).collect();
        let app = format!("Assets/{DISPLAY_NAME}");
        assert_eq!(
            paths,
            [
                app.clone(),
                format!("{app}/Example"),
                format!("{app}/Example/Notes.txt"),
                format!("{app}/Example/Textures"),
                format!("{app}/Example/Textures/Body_BaseMap.png"),
            ]
        );
        assert_eq!(entries, p.entries().unwrap());

        let png = &entries[4];
        assert_eq!(png.asset.as_deref(), Some(PNG));
        assert_eq!(png.guid, p.guid("Textures/Body_BaseMap.png").unwrap());
        assert_eq!(
            png.meta,
            format!("fileFormatVersion: 2\nguid: {}\n", png.guid)
        );

        let txt = &entries[2];
        assert_eq!(txt.asset.as_deref(), Some(b"hello".as_slice()));
        assert_eq!(
            txt.meta,
            format!(
                "fileFormatVersion: 2\nguid: {}\nTextScriptImporter:\n  userData: \n",
                txt.guid
            )
        );

        for folder in [&entries[0], &entries[1], &entries[3]] {
            assert!(folder.is_folder());
            assert!(folder.meta.contains(&format!("guid: {}\n", folder.guid)));
            assert!(folder.meta.contains("folderAsset: yes\n"));
        }
    }

    #[test]
    fn tar_layout() {
        let bytes = sample().to_bytes().unwrap();
        let mut tar = tar::Archive::new(GzDecoder::new(bytes.as_slice()));
        let mut names: Vec<String> = tar
            .entries()
            .unwrap()
            .map(|e| e.unwrap().path().unwrap().to_string_lossy().into_owned())
            .collect();
        names.sort();
        let mut dirs: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for n in &names {
            let (dir, file) = n.split_once('/').unwrap();
            assert!(dir.parse::<UnityGuid>().is_ok(), "{n}");
            dirs.entry(dir).or_default().push(file);
        }
        assert_eq!(dirs.len(), 5);
        let files: Vec<_> = dirs.values().filter(|f| f.len() == 3).collect();
        let folders: Vec<_> = dirs.values().filter(|f| f.len() == 2).collect();
        assert_eq!(files.len(), 2);
        assert_eq!(folders.len(), 3);
        assert!(
            files
                .iter()
                .all(|f| **f == ["asset", "asset.meta", "pathname"])
        );
        assert!(folders.iter().all(|f| **f == ["asset.meta", "pathname"]));
    }

    /// Unity only reimports files whose time changed (task 028): each file's time follows its contents.
    #[test]
    fn file_times_follow_contents() {
        let times = |p: &AvatarPackage| -> BTreeMap<String, u64> {
            let bytes = p.to_bytes().unwrap();
            let mut tar = tar::Archive::new(GzDecoder::new(bytes.as_slice()));
            tar.entries()
                .unwrap()
                .map(|e| {
                    let e = e.unwrap();
                    let path = e.path().unwrap().to_string_lossy().into_owned();
                    (path, e.header().mtime().unwrap())
                })
                .collect()
        };
        let mut changed = AvatarPackage::new("Example");
        changed
            .add_asset(
                "Textures/Body_BaseMap.png",
                b"other pixels".to_vec(),
                Meta::Default,
            )
            .unwrap();
        changed
            .add_asset(
                "Notes.txt",
                "hello",
                Meta::Importer(
                    "TextScriptImporter:
  userData: "
                        .into(),
                ),
            )
            .unwrap();
        let (a, b) = (times(&sample()), times(&changed));
        assert_eq!(a, times(&sample()));
        let png = sample().guid("Textures/Body_BaseMap.png").unwrap();
        for (path, t) in &a {
            // 2000-01-01 .. 2020-01-01
            assert!((946_684_800..1_577_836_800).contains(t), "{path}: {t}");
            let same = path.starts_with(&png.to_string()) && path.ends_with("/asset");
            assert_eq!(b.get(path) != Some(t), same, "{path}");
        }
    }

    #[test]
    fn stable_across_runs() {
        assert_eq!(sample().to_bytes().unwrap(), sample().to_bytes().unwrap());
        let a = AvatarPackage::new("Example");
        let b = AvatarPackage::new("Example");
        assert_eq!(a.guid("x/y.png").unwrap(), b.guid("x/y.png").unwrap());
        assert_eq!(
            a.guid("x/y.png").unwrap(),
            UnityGuid::for_avatar_asset("Example", "x/y.png")
        );
        assert_ne!(
            a.guid("x/y.png").unwrap(),
            AvatarPackage::new("Other").guid("x/y.png").unwrap()
        );
    }

    #[test]
    fn guid_ignores_app_name() {
        // The key of a derived GUID is avatar + path relative to the avatar folder, never the app folder.
        let p = AvatarPackage::new("A");
        assert_eq!(
            p.guid("t.png").unwrap(),
            UnityGuid::for_avatar_asset("A", "t.png")
        );
        assert!(p.folder().starts_with(&format!("Assets/{DISPLAY_NAME}/")));
    }

    #[test]
    fn project_guids_win() {
        let existing: UnityGuid = "0123456789abcdef0123456789abcdef".parse().unwrap();
        let folder: UnityGuid = "fedcba9876543210fedcba9876543210".parse().unwrap();
        let mut p = AvatarPackage::new("Example").with_project_guids(HashMap::from([
            (
                format!("Assets/{DISPLAY_NAME}/Example/Textures/Body_BaseMap.png"),
                existing,
            ),
            (format!("Assets/{DISPLAY_NAME}"), folder),
        ]));
        assert_eq!(
            p.add_asset("Textures/Body_BaseMap.png", PNG, Meta::Default)
                .unwrap(),
            existing
        );
        let entries = p.entries().unwrap();
        assert_eq!(entries[0].guid, folder);
        assert!(entries.iter().any(|e| e.guid == existing));
    }

    #[test]
    fn duplicate_project_guid_is_an_error() {
        let g: UnityGuid = "0123456789abcdef0123456789abcdef".parse().unwrap();
        let mut p = AvatarPackage::new("A").with_project_guids(HashMap::from([
            (format!("Assets/{DISPLAY_NAME}/A/a.png"), g),
            (format!("Assets/{DISPLAY_NAME}/A/b.png"), g),
        ]));
        p.add_asset("a.png", PNG, Meta::Default).unwrap();
        p.add_asset("b.png", PNG, Meta::Default).unwrap();
        assert!(matches!(
            p.entries(),
            Err(PackageError::DuplicateGuid { .. })
        ));
    }

    #[test]
    fn rejects_bad_paths() {
        let mut p = AvatarPackage::new("A");
        for bad in [
            "",
            "/a.png",
            "a/",
            "a//b.png",
            "../a.png",
            "./a.png",
            "a\\b.png",
            "a:b.png",
            "a.png.meta",
            "CON.png",
            "a.",
            " a.png",
        ] {
            assert!(
                matches!(
                    p.add_asset(bad, PNG, Meta::Default),
                    Err(PackageError::InvalidPath { .. })
                ),
                "{bad:?}"
            );
        }
        p.add_asset("a.png", PNG, Meta::Default).unwrap();
        assert!(matches!(
            p.add_asset("a.png", PNG, Meta::Default),
            Err(PackageError::DuplicatePath(_))
        ));
        // A file where a folder is needed.
        p.add_asset("x", "file", Meta::Default).unwrap();
        p.add_asset("x/y.png", PNG, Meta::Default).unwrap();
        assert!(matches!(p.entries(), Err(PackageError::InvalidPath { .. })));
    }

    #[test]
    fn avatar_folder_names() {
        assert_eq!(folder_name("Example"), "Example");
        assert_eq!(folder_name("a/b:c"), "a_b_c");
        assert_eq!(folder_name("  x. "), "x");
        assert_eq!(folder_name(""), "Avatar");
        assert_eq!(folder_name(".."), "Avatar");
        assert_eq!(folder_name("con"), "con_");
        assert_eq!(folder_name("ぷっぴ"), "ぷっぴ");
    }

    #[test]
    fn reads_unity_style_pathname() {
        // Unity's own exports may add a "00" line after the path and directory entries per GUID.
        let guid = UnityGuid::for_avatar_asset("A", "t.txt");
        let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::default()));
        let mut dir = tar::Header::new_ustar();
        dir.set_path(format!("{guid}/")).unwrap();
        dir.set_entry_type(tar::EntryType::Directory);
        dir.set_size(0);
        dir.set_cksum();
        tar.append(&dir, io::empty()).unwrap();
        append_file(&mut tar, &format!("{guid}/asset"), b"x").unwrap();
        append_file(&mut tar, &format!("{guid}/asset.meta"), b"m").unwrap();
        append_file(&mut tar, &format!("{guid}/pathname"), b"Assets/t.txt\n00").unwrap();
        let bytes = tar.into_inner().unwrap().finish().unwrap();
        let entries = read_package(bytes.as_slice()).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].pathname, "Assets/t.txt");
        assert_eq!(entries[0].guid, guid);
    }
}
