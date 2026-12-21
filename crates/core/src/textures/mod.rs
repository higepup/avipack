//! Texture inputs (doc/generation/textures.md, image gathering; doc/config/textures.md, textures).
//!
//! - [`ingest`]: reads loose texture files and folders and works out what each file is (role from the file
//!   name, colour space, alpha use, single-colour detection, texture-set name guess)
//! - [`assign`]: roles of raw Painter channels, and which textures feed each material (with how they were
//!   matched and a confidence)
//! - [`repack`]: the textures each target shader reads (Poiyomi, XiexeToon, PBS), written to the project cache
//!
//! Input files are only read, never written.
//!
//! Height maps are left out of all of it for now (doc/generation/textures.md, height maps): a file named like one is not
//! read, Painter's height channel is not exported on its own (it is in the normal map), and [`drop_height_maps`]
//! takes out what an earlier app version derived.

pub mod assign;
pub mod ingest;
mod names;
pub(crate) mod pixels;
mod psd;
pub mod repack;
pub mod size;

pub use ingest::{Ingest, ingest};
pub use names::{NameInfo, parse_name};

use crate::derived::{DerivedData, Subject, TextureRole};

/// Takes every height map out of the derived data, with the warnings about them: those of an earlier app version,
/// and raw Painter channels whose label says height.
pub(crate) fn drop_height_maps(derived: &mut DerivedData) {
    let height = Some(TextureRole::Height);
    let mut paths = std::collections::BTreeSet::new();
    derived.texture_sets.retain_mut(|set| {
        let before = set.maps.len();
        set.maps.retain(|m| {
            let keep = m.role != height;
            if !keep {
                paths.insert(m.image.path.clone());
            }
            keep
        });
        // a set that was only a height map is gone; one that had no maps before stays
        !set.maps.is_empty() || before == 0
    });
    derived.texture_files.retain(|f| {
        let keep = f.role != height;
        if !keep {
            paths.insert(f.image.path.clone());
        }
        keep
    });
    for a in &mut derived.assignments {
        a.maps.remove(&TextureRole::Height);
    }
    derived.warnings.retain(|w| {
        let about_file =
            matches!(&w.subject, Some(Subject::Texture { path }) if paths.contains(path));
        let painters = w.code.starts_with("warn-painter-map-")
            && w.args.get("map").is_some_and(|m| m == "Height");
        !about_file && !painters
    });
}

#[cfg(test)]
mod tests;
