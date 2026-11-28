//! Finding Blender and Substance Painter installs.
//!
//! Places searched, in this order (the first place a path is found in names its [`Source`]):
//! 1. the override from the app settings (a file, a folder holding the executable, or a macOS `.app`)
//! 2. Windows registry: the uninstall entries' `InstallLocation` (and `DisplayVersion`)
//! 3. the standard install folders of each OS
//! 4. `PATH`
//! 5. every Steam library (`steamapps/libraryfolders.vdf`), `steamapps/common/...`
//!
//! [`candidates`] only looks at the file system through a [`SearchEnv`], so the layouts of all three OSes can
//! be tested with fake folders. [`discover`] then reads each candidate's version (Blender: `--version`;
//! Painter: registry, `Info.plist` or the Windows version resource, Painter is never started) and picks one.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::Tool;
use super::blender::Blender;
use super::version::{Version, macos_bundle_version, pe_file_version};

/// The OS whose install layout is searched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Os {
    Windows,
    Linux,
    MacOs,
}

impl Os {
    pub fn current() -> Self {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::MacOs
        } else {
            Os::Linux
        }
    }
}

/// Where an install was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Source {
    Override,
    Registry,
    Standard,
    Path,
    Steam,
}

/// An installed app as listed in the Windows uninstall registry keys.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RegistryEntry {
    pub display_name: String,
    pub display_version: Option<String>,
    pub install_location: PathBuf,
}

/// Everything the search looks at besides the file system itself.
#[derive(Debug, Clone)]
pub struct SearchEnv {
    pub os: Os,
    /// File-system root the standard Linux / macOS folders are under (`/`; a temp folder in tests). Not
    /// used on Windows, where [`SearchEnv::program_dirs`] are searched instead.
    pub root: PathBuf,
    pub home: Option<PathBuf>,
    /// The `PATH` folders.
    pub path_dirs: Vec<PathBuf>,
    /// Windows: `%ProgramFiles%`, `%ProgramW6432%`, `%ProgramFiles(x86)%`, `%LOCALAPPDATA%\Programs`.
    pub program_dirs: Vec<PathBuf>,
    /// Steam install folders known besides the default ones (Windows: from the registry).
    pub steam_roots: Vec<PathBuf>,
    /// Windows uninstall entries.
    pub registry: Vec<RegistryEntry>,
}

impl SearchEnv {
    /// An empty environment for `os` under `root` (for tests and as a base).
    pub fn new(os: Os, root: impl Into<PathBuf>) -> Self {
        Self {
            os,
            root: root.into(),
            home: None,
            path_dirs: Vec::new(),
            program_dirs: Vec::new(),
            steam_roots: Vec::new(),
            registry: Vec::new(),
        }
    }

    /// The environment of this machine.
    pub fn current() -> Self {
        let os = Os::current();
        let mut env = Self::new(os, if os == Os::Windows { "C:\\" } else { "/" });
        env.home = home_dir();
        env.path_dirs = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();
        if os == Os::Windows {
            for var in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
                if let Some(dir) = std::env::var_os(var) {
                    env.program_dirs.push(dir.into());
                }
            }
            if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                env.program_dirs.push(Path::new(&local).join("Programs"));
            }
            dedup(&mut env.program_dirs);
        }
        registry::fill(&mut env);
        env
    }
}

fn home_dir() -> Option<PathBuf> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var)
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

/// A path that may be an install of the tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub exe: PathBuf,
    pub source: Source,
    /// A version known without running anything (registry `DisplayVersion`).
    pub version_hint: Option<Version>,
}

/// Whether a version is one the app is built for (see [`Tool::support`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Support {
    Supported,
    /// The version could not be read; the install is still usable.
    Unknown,
    Unsupported,
}

/// A found install with its version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Install {
    pub tool: Tool,
    pub exe: PathBuf,
    pub source: Source,
    pub version: Option<Version>,
    pub support: Support,
}

/// The result of a search: every install found and the one the app uses.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Discovery {
    pub installs: Vec<Install>,
    /// Index into `installs`.
    pub chosen: Option<usize>,
    /// The override from the settings points at nothing usable.
    pub override_invalid: bool,
}

impl Discovery {
    pub fn chosen(&self) -> Option<&Install> {
        self.chosen.map(|i| &self.installs[i])
    }
}

/// Searches for `tool`, reads every candidate's version and picks one: a usable override, else the newest
/// supported version, else an install whose version is unknown.
pub fn discover(tool: Tool, env: &SearchEnv, override_path: Option<&Path>) -> Discovery {
    let found = candidates(tool, env, override_path);
    let installs: Vec<Install> = found
        .into_iter()
        .filter_map(|c| {
            let version = read_version(tool, env.os, &c);
            // A Blender that can't report its version can't run scripts either.
            if tool == Tool::Blender && version.is_none() {
                return None;
            }
            Some(Install {
                tool,
                exe: c.exe,
                source: c.source,
                version,
                support: tool.support(version),
            })
        })
        .collect();
    let usable = |i: &Install| i.support != Support::Unsupported;
    let chosen = installs
        .iter()
        .position(|i| i.source == Source::Override && usable(i))
        .or_else(|| {
            installs
                .iter()
                .enumerate()
                .filter(|(_, i)| i.support == Support::Supported)
                // Newest first; among equal versions the earlier place wins.
                .min_by_key(|(n, i)| (Reverse(i.version), *n))
                .map(|(n, _)| n)
        })
        .or_else(|| installs.iter().position(|i| i.support == Support::Unknown));
    let override_invalid =
        override_path.is_some() && !chosen.is_some_and(|c| installs[c].source == Source::Override);
    Discovery {
        installs,
        chosen,
        override_invalid,
    }
}

fn read_version(tool: Tool, os: Os, candidate: &Candidate) -> Option<Version> {
    match tool {
        Tool::Blender => Blender::new(&candidate.exe)
            .version(Duration::from_secs(60))
            .ok()
            .or(candidate.version_hint),
        Tool::Painter => candidate.version_hint.or_else(|| match os {
            Os::Windows => pe_file_version(&candidate.exe).ok().flatten(),
            Os::MacOs => macos_bundle_version(&candidate.exe),
            Os::Linux => None,
        }),
    }
}

/// Every existing executable that may be `tool`, in search order, without duplicates.
pub fn candidates(tool: Tool, env: &SearchEnv, override_path: Option<&Path>) -> Vec<Candidate> {
    let mut out = Vec::new();
    let mut push = |exe: PathBuf, source: Source, version_hint: Option<Version>| {
        out.push(Candidate {
            exe,
            source,
            version_hint,
        });
    };
    let names = ExeNames::of(tool, env.os);

    if let Some(path) = override_path
        && let Some(exe) = resolve_override(path, &names)
    {
        push(exe, Source::Override, None);
    }
    for entry in &env.registry {
        if names.matches_display_name(&entry.display_name) {
            for exe in names.in_folder(&entry.install_location) {
                push(
                    exe,
                    Source::Registry,
                    entry.display_version.as_deref().and_then(Version::parse),
                );
            }
        }
    }
    for exe in standard_paths(tool, env) {
        push(exe, Source::Standard, None);
    }
    for dir in &env.path_dirs {
        for exe in names.on_path(dir) {
            push(exe, Source::Path, None);
        }
    }
    for library in steam_libraries(env) {
        for exe in steam_paths(tool, &library.join("steamapps").join("common"), &names) {
            push(exe, Source::Steam, None);
        }
    }

    // The first place a file was found in names it; a version hint from a later place is kept.
    let mut unique: Vec<(PathBuf, Candidate)> = Vec::new();
    for candidate in out.into_iter().filter(|c| c.exe.is_file()) {
        let id = identity(&candidate.exe);
        match unique.iter_mut().find(|(seen, _)| *seen == id) {
            Some((_, first)) => first.version_hint = first.version_hint.or(candidate.version_hint),
            None => unique.push((id, candidate)),
        }
    }
    unique.into_iter().map(|(_, c)| c).collect()
}

/// A path that identifies a file for de-duplication (symlinks and case resolved where the OS can).
fn identity(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

/// The executable names of a tool on one OS.
struct ExeNames {
    tool: Tool,
    os: Os,
}

impl ExeNames {
    fn of(tool: Tool, os: Os) -> Self {
        Self { tool, os }
    }

    /// Executable paths relative to an install folder.
    fn relative(&self) -> &'static [&'static str] {
        match (self.tool, self.os) {
            (Tool::Blender, Os::Windows) => &["blender.exe"],
            (Tool::Blender, Os::Linux) => &["blender"],
            (Tool::Blender, Os::MacOs) => &["Blender.app/Contents/MacOS/Blender"],
            (Tool::Painter, Os::Windows) => {
                &["Adobe Substance 3D Painter.exe", "Substance Painter.exe"]
            }
            (Tool::Painter, Os::Linux) => &["Adobe_Substance_3D_Painter", "Substance Painter"],
            (Tool::Painter, Os::MacOs) => {
                &["Adobe Substance 3D Painter.app/Contents/MacOS/Adobe Substance 3D Painter"]
            }
        }
    }

    fn in_folder(&self, dir: &Path) -> Vec<PathBuf> {
        self.relative().iter().map(|r| dir.join(r)).collect()
    }

    fn on_path(&self, dir: &Path) -> Vec<PathBuf> {
        match self.tool {
            Tool::Blender => vec![dir.join(if self.os == Os::Windows {
                "blender.exe"
            } else {
                "blender"
            })],
            Tool::Painter => Vec::new(),
        }
    }

    fn matches_display_name(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        match self.tool {
            Tool::Blender => name.starts_with("blender"),
            Tool::Painter => name.contains("substance") && name.contains("painter"),
        }
    }
}

/// The override: an executable, a folder with the executable, or a macOS `.app` bundle.
fn resolve_override(path: &Path, names: &ExeNames) -> Option<PathBuf> {
    if path.is_file() {
        return Some(path.to_owned());
    }
    if path.extension().is_some_and(|e| e == "app") {
        let stem = path.file_stem()?.to_string_lossy().into_owned();
        let exe = path.join("Contents").join("MacOS").join(&stem);
        if exe.is_file() {
            return Some(exe);
        }
    }
    let mut inside = names.in_folder(path);
    inside.extend(names.on_path(path));
    inside.into_iter().find(|p| p.is_file())
}

/// The standard install folders of each OS.
fn standard_paths(tool: Tool, env: &SearchEnv) -> Vec<PathBuf> {
    let root = &env.root;
    let home = env.home.as_deref();
    let mut out = Vec::new();
    match (tool, env.os) {
        (Tool::Blender, Os::Windows) => {
            for dir in &env.program_dirs {
                // `Blender Foundation\Blender 5.1\blender.exe`, newest name first.
                for sub in subdirs(&dir.join("Blender Foundation"), |n| {
                    n.starts_with("Blender")
                }) {
                    out.push(sub.join("blender.exe"));
                }
            }
        }
        (Tool::Blender, Os::Linux) => {
            for dir in ["usr/bin", "usr/local/bin", "snap/bin"] {
                out.push(root.join(dir).join("blender"));
            }
            for sub in subdirs(&root.join("opt"), |n| {
                n.to_lowercase().starts_with("blender")
            }) {
                out.push(sub.join("blender"));
            }
            let flatpak = "exports/bin/org.blender.Blender";
            out.push(root.join("var/lib/flatpak").join(flatpak));
            if let Some(home) = home {
                out.push(home.join(".local/share/flatpak").join(flatpak));
                for base in [home.to_owned(), home.join("Applications"), home.join("opt")] {
                    for sub in subdirs(&base, |n| n.to_lowercase().starts_with("blender")) {
                        out.push(sub.join("blender"));
                    }
                }
            }
        }
        (Tool::Blender, Os::MacOs) => {
            let mut apps = vec![root.join("Applications")];
            apps.extend(home.map(|h| h.join("Applications")));
            for dir in apps {
                for app in subdirs(&dir, |n| n.starts_with("Blender") && n.ends_with(".app")) {
                    out.push(app.join("Contents/MacOS/Blender"));
                }
            }
        }
        (Tool::Painter, Os::Windows) => {
            for dir in &env.program_dirs {
                for sub in subdirs(&dir.join("Adobe"), |n| {
                    n.starts_with("Adobe Substance 3D Painter")
                }) {
                    out.push(sub.join("Adobe Substance 3D Painter.exe"));
                }
                out.push(dir.join("Allegorithmic/Substance Painter/Substance Painter.exe"));
            }
        }
        (Tool::Painter, Os::Linux) => {
            for sub in subdirs(&root.join("opt/Adobe"), |n| {
                n.starts_with("Adobe_Substance_3D_Painter")
            }) {
                out.push(sub.join("Adobe_Substance_3D_Painter"));
            }
            out.push(root.join("opt/Allegorithmic/Substance_Painter/Substance Painter"));
        }
        (Tool::Painter, Os::MacOs) => {
            let mut apps = vec![root.join("Applications")];
            apps.extend(home.map(|h| h.join("Applications")));
            let exe = "Contents/MacOS/Adobe Substance 3D Painter";
            for dir in apps {
                for sub in subdirs(&dir, |n| n.starts_with("Adobe Substance 3D Painter")) {
                    if sub.extension().is_some_and(|e| e == "app") {
                        out.push(sub.join(exe));
                    } else {
                        out.push(sub.join("Adobe Substance 3D Painter.app").join(exe));
                    }
                }
            }
        }
    }
    out
}

/// Executables inside a Steam library's `steamapps/common` folder.
fn steam_paths(tool: Tool, common: &Path, names: &ExeNames) -> Vec<PathBuf> {
    match tool {
        Tool::Blender => names.in_folder(&common.join("Blender")),
        // Steam names Painter by year, e.g. `Substance 3D Painter 2025`.
        Tool::Painter => subdirs(common, |n| {
            let n = n.to_lowercase();
            n.contains("substance") && n.contains("painter")
        })
        .iter()
        .flat_map(|dir| names.in_folder(dir))
        .collect(),
    }
}

/// Every Steam library folder: the Steam install folders and the libraries their `libraryfolders.vdf` lists.
pub fn steam_libraries(env: &SearchEnv) -> Vec<PathBuf> {
    let mut roots = env.steam_roots.clone();
    match env.os {
        Os::Windows => {
            for dir in &env.program_dirs {
                roots.push(dir.join("Steam"));
            }
        }
        Os::Linux => {
            if let Some(home) = &env.home {
                roots.push(home.join(".steam/steam"));
                roots.push(home.join(".local/share/Steam"));
                roots.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
            }
        }
        Os::MacOs => {
            if let Some(home) = &env.home {
                roots.push(home.join("Library/Application Support/Steam"));
            }
        }
    }
    let mut libraries = Vec::new();
    for root in roots.into_iter().filter(|r| r.is_dir()) {
        libraries.push(root.clone());
        for vdf in ["steamapps/libraryfolders.vdf", "config/libraryfolders.vdf"] {
            if let Ok(text) = std::fs::read_to_string(root.join(vdf)) {
                libraries.extend(parse_library_folders(&text));
            }
        }
    }
    let mut seen = HashSet::new();
    libraries.retain(|l| l.is_dir() && seen.insert(identity(l)));
    libraries
}

/// The `"path"` values of a Steam `libraryfolders.vdf`.
pub fn parse_library_folders(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|line| {
            let mut quoted = line.split('"').skip(1).step_by(2);
            (quoted.next()? == "path").then(|| quoted.next())?
        })
        .map(|value| PathBuf::from(value.replace("\\\\", "\\")))
        .collect()
}

/// Sub-folders of `dir` whose name passes `filter`, names sorted newest (highest) first.
fn subdirs(dir: &Path, filter: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.path().is_dir() && filter(&e.file_name().to_string_lossy()))
        .map(|e| e.path())
        .collect();
    found.sort_by(|a, b| b.cmp(a));
    found
}

fn dedup(paths: &mut Vec<PathBuf>) {
    let mut seen = HashSet::new();
    paths.retain(|p| seen.insert(p.to_string_lossy().to_lowercase()));
}

#[cfg(windows)]
mod registry {
    use super::{RegistryEntry, SearchEnv, dedup};
    use std::path::PathBuf;
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    const UNINSTALL: [&str; 2] = [
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    ];

    /// Adds the uninstall entries and the Steam install folders from the registry.
    pub(super) fn fill(env: &mut SearchEnv) {
        for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
            let hive = RegKey::predef(hive);
            for path in UNINSTALL {
                let Ok(list) = hive.open_subkey(path) else {
                    continue;
                };
                for name in list.enum_keys().flatten() {
                    let Ok(key) = list.open_subkey(&name) else {
                        continue;
                    };
                    let (Ok(display_name), Ok(location)) = (
                        key.get_value::<String, _>("DisplayName"),
                        key.get_value::<String, _>("InstallLocation"),
                    ) else {
                        continue;
                    };
                    if location.trim().is_empty() {
                        continue;
                    }
                    env.registry.push(RegistryEntry {
                        display_name,
                        display_version: key.get_value("DisplayVersion").ok(),
                        install_location: PathBuf::from(location.trim().trim_matches('"')),
                    });
                }
            }
        }
        let steam = [
            (HKEY_CURRENT_USER, "Software\\Valve\\Steam", "SteamPath"),
            (
                HKEY_LOCAL_MACHINE,
                "SOFTWARE\\WOW6432Node\\Valve\\Steam",
                "InstallPath",
            ),
            (HKEY_LOCAL_MACHINE, "SOFTWARE\\Valve\\Steam", "InstallPath"),
        ];
        for (hive, path, value) in steam {
            if let Ok(dir) = RegKey::predef(hive)
                .open_subkey(path)
                .and_then(|k| k.get_value::<String, _>(value))
            {
                env.steam_roots.push(PathBuf::from(dir.replace('/', "\\")));
            }
        }
        dedup(&mut env.steam_roots);
    }
}

#[cfg(not(windows))]
mod registry {
    pub(super) fn fill(_env: &mut super::SearchEnv) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn touch(path: &Path) -> PathBuf {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"").unwrap();
        path.to_owned()
    }

    fn exes(found: &[Candidate]) -> Vec<(PathBuf, Source)> {
        found.iter().map(|c| (c.exe.clone(), c.source)).collect()
    }

    #[test]
    fn parses_steam_library_folders() {
        let vdf = r#""libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"apps"
		{
			"365670"		"1"
		}
	}
	"1"
	{
		"path"		"/home/me/games/Steam Library"
	}
}"#;
        assert_eq!(
            parse_library_folders(vdf),
            vec![
                PathBuf::from("C:\\Program Files (x86)\\Steam"),
                PathBuf::from("/home/me/games/Steam Library"),
            ]
        );
    }

    #[test]
    fn linux_layout() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        let home = tmp.path().join("home/me");
        let mut env = SearchEnv::new(Os::Linux, &root);
        env.home = Some(home.clone());

        let usr = touch(&root.join("usr/bin/blender"));
        let opt_old = touch(&root.join("opt/blender-4.2.0-linux-x64/blender"));
        let opt_new = touch(&root.join("opt/blender-5.1.2-linux-x64/blender"));
        let flatpak = touch(&home.join(".local/share/flatpak/exports/bin/org.blender.Blender"));
        let in_home = touch(&home.join("blender-5.0.0-linux-x64/blender"));
        // A second Steam library listed in the main one's libraryfolders.vdf.
        let library = tmp.path().join("games/SteamLibrary");
        let steam_blender = touch(&library.join("steamapps/common/Blender/blender"));
        let vdf = format!(
            "\"libraryfolders\"\n{{\n\"1\"\n{{\n\"path\"\t\t\"{}\"\n}}\n}}\n",
            library.display().to_string().replace('\\', "\\\\")
        );
        fs::create_dir_all(home.join(".local/share/Steam/steamapps")).unwrap();
        fs::write(
            home.join(".local/share/Steam/steamapps/libraryfolders.vdf"),
            vdf,
        )
        .unwrap();
        // On PATH, but the same file as the standard one: listed once, as standard.
        env.path_dirs = vec![root.join("usr/bin")];

        let painter =
            touch(&root.join("opt/Adobe/Adobe_Substance_3D_Painter/Adobe_Substance_3D_Painter"));

        assert_eq!(
            exes(&candidates(Tool::Blender, &env, None)),
            vec![
                (usr, Source::Standard),
                (opt_new, Source::Standard),
                (opt_old, Source::Standard),
                (flatpak, Source::Standard),
                (in_home, Source::Standard),
                (steam_blender, Source::Steam),
            ]
        );
        assert_eq!(
            exes(&candidates(Tool::Painter, &env, None)),
            vec![(painter, Source::Standard)]
        );
    }

    #[test]
    fn macos_layout() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("root");
        let home = tmp.path().join("Users/me");
        let mut env = SearchEnv::new(Os::MacOs, &root);
        env.home = Some(home.clone());

        let blender = touch(&root.join("Applications/Blender.app/Contents/MacOS/Blender"));
        let blender_old = touch(&home.join("Applications/Blender 4.2.app/Contents/MacOS/Blender"));
        let steam = touch(&home.join(
            "Library/Application Support/Steam/steamapps/common/Blender/Blender.app/Contents/MacOS/Blender",
        ));
        let painter_exe =
            "Adobe Substance 3D Painter.app/Contents/MacOS/Adobe Substance 3D Painter";
        let painter = touch(
            &root
                .join("Applications/Adobe Substance 3D Painter")
                .join(painter_exe),
        );
        let plist = painter
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("Info.plist");
        fs::write(
            &plist,
            "<plist><dict><key>CFBundleShortVersionString</key><string>11.0.2</string></dict></plist>",
        )
        .unwrap();

        assert_eq!(
            exes(&candidates(Tool::Blender, &env, None)),
            vec![
                (blender, Source::Standard),
                (blender_old, Source::Standard),
                (steam, Source::Steam),
            ]
        );
        let found = discover(Tool::Painter, &env, None);
        assert_eq!(found.installs.len(), 1);
        let chosen = found.chosen().unwrap();
        assert_eq!(chosen.exe, painter);
        assert_eq!(chosen.version, Some(Version::new(11, 0, 2)));
        assert_eq!(chosen.support, Support::Supported);
    }

    #[test]
    fn windows_layout() {
        let tmp = tempfile::tempdir().unwrap();
        let pf = tmp.path().join("Program Files");
        let mut env = SearchEnv::new(Os::Windows, tmp.path());
        env.program_dirs = vec![pf.clone()];

        let reg_dir = tmp.path().join("Custom/Painter");
        let reg_painter = touch(&reg_dir.join("Adobe Substance 3D Painter.exe"));
        env.registry.push(RegistryEntry {
            display_name: "Adobe Substance 3D Painter".into(),
            display_version: Some("11.0.2".into()),
            install_location: reg_dir,
        });
        env.registry.push(RegistryEntry {
            display_name: "Some Other App".into(),
            display_version: None,
            install_location: tmp.path().join("Other"),
        });
        let std_painter =
            touch(&pf.join("Adobe/Adobe Substance 3D Painter/Adobe Substance 3D Painter.exe"));
        let blender = touch(&pf.join("Blender Foundation/Blender 5.1/blender.exe"));
        let steam_root = tmp.path().join("Steam");
        env.steam_roots = vec![steam_root.clone()];
        let steam_blender = touch(&steam_root.join("steamapps/common/Blender/blender.exe"));
        let steam_painter = touch(
            &steam_root
                .join("steamapps/common/Substance 3D Painter 2025/Adobe Substance 3D Painter.exe"),
        );

        let painters = candidates(Tool::Painter, &env, None);
        assert_eq!(
            exes(&painters),
            vec![
                (reg_painter, Source::Registry),
                (std_painter, Source::Standard),
                (steam_painter, Source::Steam),
            ]
        );
        assert_eq!(painters[0].version_hint, Some(Version::new(11, 0, 2)));
        assert_eq!(
            exes(&candidates(Tool::Blender, &env, None)),
            vec![(blender, Source::Standard), (steam_blender, Source::Steam)]
        );
    }

    #[test]
    fn override_comes_first_and_accepts_folders_and_bundles() {
        let tmp = tempfile::tempdir().unwrap();
        let env = SearchEnv::new(Os::MacOs, tmp.path());
        let app = tmp.path().join("Tools/Blender.app");
        let exe = touch(&app.join("Contents/MacOS/Blender"));
        let found = candidates(Tool::Blender, &env, Some(&app));
        assert_eq!(exes(&found), vec![(exe.clone(), Source::Override)]);
        // The folder holding the .app works too.
        let found = candidates(Tool::Blender, &env, Some(&tmp.path().join("Tools")));
        assert_eq!(exes(&found), vec![(exe.clone(), Source::Override)]);
        // So does the executable itself.
        assert_eq!(
            exes(&candidates(Tool::Blender, &env, Some(&exe))),
            vec![(exe, Source::Override)]
        );
        // A path with nothing in it is flagged.
        let missing = tmp.path().join("nothing");
        assert!(candidates(Tool::Blender, &env, Some(&missing)).is_empty());
        assert!(discover(Tool::Painter, &env, Some(&missing)).override_invalid);
    }

    #[test]
    fn painter_choice_prefers_supported_newest() {
        let tmp = tempfile::tempdir().unwrap();
        let mut env = SearchEnv::new(Os::Linux, tmp.path());
        for (dir, version) in [("old", "10.1.0"), ("new", "11.0.2"), ("newer", "11.1.0")] {
            let dir = tmp.path().join(dir);
            touch(&dir.join("Adobe_Substance_3D_Painter"));
            env.registry.push(RegistryEntry {
                display_name: "Adobe Substance 3D Painter".into(),
                display_version: Some(version.into()),
                install_location: dir,
            });
        }
        let found = discover(Tool::Painter, &env, None);
        assert_eq!(found.installs.len(), 3);
        assert_eq!(
            found.chosen().unwrap().version,
            Some(Version::new(11, 1, 0))
        );
        assert_eq!(found.installs[0].support, Support::Unsupported);
        assert!(!found.override_invalid);

        // An unsupported override is listed but not chosen.
        let old = tmp.path().join("old");
        let found = discover(Tool::Painter, &env, Some(&old));
        assert_eq!(found.installs[0].source, Source::Override);
        assert_eq!(
            found.chosen().unwrap().version,
            Some(Version::new(11, 1, 0))
        );
        assert!(found.override_invalid);
    }
}
