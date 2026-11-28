//! Moving the storage folders of a previous app name (doc/distribution.md, naming).

use std::path::PathBuf;

use super::folders::{AppNames, BaseFolders, Folders, Os};
use super::{Result, fsutil};

/// One folder that was moved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Migration {
    pub from: PathBuf,
    pub to: PathBuf,
}

/// Moves the config, data and cache folders of each previous identifier to the current folders.
///
/// A folder is only moved when the old one exists and the current one does not, so this runs once and never
/// merges or overwrites. Previous identifiers are tried newest first, so the newest old folder wins. Old parent
/// folders left empty (the Windows `<name>` folder holding `config` and `data`) are removed.
pub fn migrate_previous(
    os: Os,
    base: &BaseFolders,
    current: &Folders,
    previous: &[&str],
) -> Result<Vec<Migration>> {
    let mut moved = Vec::new();
    for id in previous {
        let old = Folders::for_os(os, base, &AppNames::previous(id));
        for (from, to) in [
            (&old.config, &current.config),
            (&old.data, &current.data),
            (&old.cache, &current.cache),
        ] {
            if from == to || !from.is_dir() || to.exists() {
                continue;
            }
            fsutil::move_dir(from, to)?;
            moved.push(Migration {
                from: from.clone(),
                to: to.clone(),
            });
        }
        if os == Os::Windows {
            for dir in [&old.config, &old.cache] {
                if let Some(parent) = dir.parent() {
                    // only succeeds when empty
                    let _ = std::fs::remove_dir(parent);
                }
            }
        }
    }
    Ok(moved)
}
