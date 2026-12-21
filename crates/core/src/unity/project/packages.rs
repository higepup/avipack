//! Installed versions of the packages the generated `.unitypackage` depends on, and the comparison with the
//! versions the app is built against (doc/app_control.md, Unity row; doc/ui/statistics_build.md, dependencies).
//!
//! Sources, best first: the package's own `package.json` (in `Packages/<name>/`, `Library/PackageCache/<name>@*/`
//! or a folder in `Assets/`), the VRChat Creator Companion's `Packages/vpm-manifest.json`, Unity's
//! `Packages/packages-lock.json` and `Packages/manifest.json`. SDKs imported as `.unitypackage` into `Assets/` are
//! found by their folder.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::derived::{DependencySource, InstalledDependency, Severity, UnityDependency, Warning};

/// Package id of each dependency.
pub const PACKAGE_IDS: &[(UnityDependency, &str)] = &[
    (UnityDependency::VrchatAvatars, "com.vrchat.avatars"),
    (UnityDependency::VrchatBase, "com.vrchat.base"),
    (UnityDependency::Vrcfury, "com.vrcfury.vrcfury"),
    (UnityDependency::PoiyomiToon, "com.poiyomi.toon"),
    (UnityDependency::PoiyomiPro, "com.poiyomi.pro"),
];

/// Versions the generated package is built against: the shipped GUIDs, file ids and property names (Poiyomi
/// materials, task 018; prefab components, 019) are those of these versions (doc/unity_formats.md).
pub const BUILT_AGAINST: &[(UnityDependency, &str)] = &[
    (UnityDependency::VrchatAvatars, "3.10.6"),
    (UnityDependency::VrchatBase, "3.10.6"),
    (UnityDependency::Vrcfury, "1.1526.0"),
    (UnityDependency::PoiyomiToon, crate::unity::poiyomi::VERSION),
];

/// Folders a `.unitypackage` install puts into `Assets/`, for when there is no `package.json` to read.
const ASSET_FOLDERS: &[(UnityDependency, &str)] = &[
    (UnityDependency::VrchatAvatars, "Assets/VRCSDK"),
    (UnityDependency::Vrcfury, "Assets/VRCFury"),
    (UnityDependency::PoiyomiToon, "Assets/_PoiyomiShaders"),
];

fn package_id(dep: UnityDependency) -> &'static str {
    PACKAGE_IDS
        .iter()
        .find(|(d, _)| *d == dep)
        .map_or("", |(_, id)| id)
}

fn dependency_of(id: &str) -> Option<UnityDependency> {
    PACKAGE_IDS.iter().find(|(_, p)| *p == id).map(|(d, _)| *d)
}

fn read_json(path: &Path) -> Option<Value> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(text.strip_prefix('\u{feff}').unwrap_or(&text)).ok()
}

/// `name` and `version` of a `package.json`.
fn package_json(dir: &Path) -> Option<(String, Option<String>)> {
    let v = read_json(&dir.join("package.json"))?;
    let name = v["name"].as_str()?.to_owned();
    Some((name, v["version"].as_str().map(str::to_owned)))
}

/// A version string that is a version, not a git URL or `file:` path.
fn plain_version(v: &str) -> Option<String> {
    let v = v.trim();
    (v.chars().next().is_some_and(|c| c.is_ascii_digit()) && !v.contains(['/', ':']))
        .then(|| v.to_owned())
}

pub(crate) fn installed(root: &Path) -> Vec<InstalledDependency> {
    let packages = root.join("Packages");
    let vpm = read_json(&packages.join("vpm-manifest.json")).unwrap_or(Value::Null);
    let upm = read_json(&packages.join("manifest.json")).unwrap_or(Value::Null);
    let lock = read_json(&packages.join("packages-lock.json")).unwrap_or(Value::Null);

    // Package folders: embedded ones first, the package cache only for packages not embedded.
    let mut folders: BTreeMap<String, (String, Option<String>)> = BTreeMap::new();
    for entry in fs::read_dir(&packages).into_iter().flatten().flatten() {
        if let Some((name, version)) = package_json(&entry.path()) {
            let path = format!("Packages/{}", entry.file_name().to_string_lossy());
            folders.entry(name).or_insert((path, version));
        }
    }
    let cache = root.join("Library").join("PackageCache");
    let mut cached: Vec<_> = fs::read_dir(&cache)
        .into_iter()
        .flatten()
        .flatten()
        .collect();
    cached.sort_by_key(|e| e.file_name());
    for entry in cached {
        if let Some((name, version)) = package_json(&entry.path()) {
            folders
                .entry(name.clone())
                .or_insert((format!("Packages/{name}"), version));
        }
    }

    let mut out = Vec::new();
    for &(dep, id) in PACKAGE_IDS {
        let in_vpm = !vpm["dependencies"][id].is_null() || !vpm["locked"][id].is_null();
        let in_upm = !upm["dependencies"][id].is_null();
        let folder = folders.get(id);
        if !in_vpm && !in_upm && folder.is_none() {
            continue;
        }
        let version = folder
            .and_then(|(_, v)| v.clone())
            .or_else(|| {
                vpm["locked"][id]["version"]
                    .as_str()
                    .and_then(plain_version)
            })
            .or_else(|| {
                vpm["dependencies"][id]["version"]
                    .as_str()
                    .and_then(plain_version)
            })
            .or_else(|| {
                lock["dependencies"][id]["version"]
                    .as_str()
                    .and_then(plain_version)
            })
            .or_else(|| upm["dependencies"][id].as_str().and_then(plain_version));
        let source = if in_vpm {
            DependencySource::Vpm
        } else if in_upm {
            DependencySource::Upm
        } else {
            DependencySource::Embedded
        };
        let path = folder.map_or_else(|| format!("Packages/{id}"), |(p, _)| p.clone());
        out.push(InstalledDependency {
            dependency: dep,
            package: id.to_owned(),
            version,
            source,
            path,
        });
    }

    // `.unitypackage` installs in Assets: a package.json up to three folders down, else the known folder.
    let mut found_in_assets = Vec::new();
    find_package_jsons(&root.join("Assets"), "Assets", 3, &mut found_in_assets);
    for (path, name, version) in found_in_assets {
        if let Some(dep) = dependency_of(&name)
            && !out.iter().any(|d| d.dependency == dep)
        {
            out.push(InstalledDependency {
                dependency: dep,
                package: name,
                version,
                source: DependencySource::Assets,
                path,
            });
        }
    }
    for &(dep, folder) in ASSET_FOLDERS {
        let dir = root.join(folder);
        if dir.is_dir() && !out.iter().any(|d| d.dependency == dep) {
            // The SDK3 unitypackage wrote its version to `version.txt`.
            let version = fs::read_to_string(dir.join("version.txt"))
                .ok()
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty());
            out.push(InstalledDependency {
                dependency: dep,
                package: package_id(dep).to_owned(),
                version,
                source: DependencySource::Assets,
                path: folder.to_owned(),
            });
        }
    }
    out.sort_by_key(|d| d.dependency);
    out
}

fn find_package_jsons(
    dir: &Path,
    prefix: &str,
    depth: u32,
    out: &mut Vec<(String, String, Option<String>)>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name.ends_with('~') {
            continue;
        }
        let path = format!("{prefix}/{name}");
        if let Some((pkg, version)) = package_json(&entry.path()) {
            out.push((path, pkg, version));
        } else if depth > 1 {
            find_package_jsons(&entry.path(), &path, depth - 1, out);
        }
    }
}

/// Warnings for missing dependencies and versions that differ from `built_against`.
pub fn compare(
    installed: &[InstalledDependency],
    built_against: &[(UnityDependency, &str)],
) -> Vec<Warning> {
    let mut out = Vec::new();
    let has = |dep| installed.iter().find(|d| d.dependency == dep);
    let warn = |severity, code: &str, args: &[(&str, &str)]| Warning {
        severity,
        code: code.into(),
        args: args
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        subject: None,
    };
    for dep in [UnityDependency::VrchatAvatars, UnityDependency::Vrcfury] {
        if has(dep).is_none() {
            out.push(warn(
                Severity::Warning,
                "warn-unity-dependency-missing",
                &[("package", package_id(dep))],
            ));
        }
    }
    if has(UnityDependency::PoiyomiToon).is_none() && has(UnityDependency::PoiyomiPro).is_none() {
        out.push(warn(
            Severity::Warning,
            "warn-unity-dependency-missing",
            &[("package", package_id(UnityDependency::PoiyomiToon))],
        ));
    }
    for &(dep, expected) in built_against {
        let Some(d) = has(dep) else { continue };
        let Some(found) = &d.version else {
            out.push(warn(
                Severity::Info,
                "warn-unity-dependency-version-unknown",
                &[("package", &d.package), ("expected", expected)],
            ));
            continue;
        };
        let order = match (
            semver::Version::parse(found),
            semver::Version::parse(expected),
        ) {
            (Ok(a), Ok(b)) => a.cmp(&b),
            _ if found == expected => std::cmp::Ordering::Equal,
            _ => std::cmp::Ordering::Less,
        };
        let args = [
            ("package", d.package.as_str()),
            ("installed", found.as_str()),
            ("expected", expected),
        ];
        match order {
            std::cmp::Ordering::Less => out.push(warn(
                Severity::Warning,
                "warn-unity-dependency-older",
                &args,
            )),
            std::cmp::Ordering::Greater => {
                out.push(warn(Severity::Info, "warn-unity-dependency-newer", &args))
            }
            std::cmp::Ordering::Equal => {}
        }
    }
    out
}
