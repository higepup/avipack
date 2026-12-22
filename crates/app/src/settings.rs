//! App settings, kept in `settings.json` in the config folder (doc/storage.md) through
//! [`avipack_core::storage::Storage`].

use std::path::PathBuf;

use avipack_core::storage::{ProjectId, Storage};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// UI language id; `None` = English (the fallback).
    pub language: Option<String>,
    /// Blender executable; `None` = auto-detect (task 004).
    pub blender_path: Option<PathBuf>,
    /// Substance 3D Painter executable; `None` = auto-detect (task 004).
    pub painter_path: Option<PathBuf>,
    /// Never start Substance 3D Painter: `.spp` inputs are skipped with an info warning (doc/ui/settings.md, Painter).
    pub never_launch_painter: bool,
    /// Tell the user before Painter opens, with the choice to skip the `.spp` files for that run.
    pub ask_before_painter: bool,
    /// Check GitHub for a newer release on start (doc/distribution.md, updates).
    pub check_updates_on_start: bool,
    /// Folder the file pickers start in.
    pub last_folder: Option<PathBuf>,
    /// Project opened again on start.
    pub last_project: Option<ProjectId>,
    /// Width of the list on the left of the Meshes & variants, Toggles and PhysBones pages once the user dragged its
    /// edge (tasks 100, 105): per project id, per page (its `SetupTab::key`); a page not listed has the theme's width.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub side_list_widths:
        std::collections::BTreeMap<String, std::collections::BTreeMap<String, f32>>,
    /// How much of its page's width a preview has, for the pages whose preview the user resized (task 151): per page
    /// (the name it gives [`crate::views::page::with_preview`]), more than 0 and less than 1.
    #[serde(
        skip_serializing_if = "std::collections::BTreeMap::is_empty",
        deserialize_with = "shares"
    )]
    pub preview_shares: std::collections::BTreeMap<String, f32>,
    /// The Avatar setup's list shows only its icons (task 142).
    pub setup_nav_collapsed: bool,
    /// Output folder per project id, once the user picked one (else `Documents/<app>/<avatar>`).
    pub output_dirs: std::collections::BTreeMap<String, PathBuf>,
    /// Fields written by other parts of the app (or a newer version) are kept as they are.
    #[serde(flatten)]
    pub other: serde_json::Map<String, serde_json::Value>,
}

/// The shares that are ones; anything else in the file is left out instead of making all of it unreadable.
fn shares<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<std::collections::BTreeMap<String, f32>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(value
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(page, v)| Some((page.clone(), v.as_f64()? as f32)))
        .filter(|(_, share)| *share > 0.0 && *share < 1.0)
        .collect())
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: None,
            blender_path: None,
            painter_path: None,
            never_launch_painter: false,
            ask_before_painter: true,
            check_updates_on_start: true,
            last_folder: None,
            last_project: None,
            output_dirs: Default::default(),
            side_list_widths: Default::default(),
            preview_shares: Default::default(),
            setup_nav_collapsed: false,
            other: serde_json::Map::new(),
        }
    }
}

impl Settings {
    /// Reads the settings; missing or unreadable settings give the defaults (an unreadable file is not
    /// overwritten until the user changes a setting).
    pub fn load(storage: &Storage) -> Self {
        storage
            .read_settings()
            .ok()
            .flatten()
            .and_then(|v| serde_json::from_value::<Self>(v).ok())
            .map(|mut s| {
                // the one width for every project before task 105
                s.other.remove("sideListWidth");
                s
            })
            .unwrap_or_default()
    }

    /// The dragged width of the list of page `page` in project `project` (task 105).
    pub fn list_width(&self, project: &str, page: &str) -> Option<f32> {
        self.side_list_widths.get(project)?.get(page).copied()
    }

    /// Sets it; `None` puts the theme's width back (the entry goes).
    pub fn set_list_width(&mut self, project: &str, page: &str, width: Option<f32>) {
        match width {
            Some(w) => {
                self.side_list_widths
                    .entry(project.to_owned())
                    .or_default()
                    .insert(page.to_owned(), w);
            }
            None => {
                if let Some(pages) = self.side_list_widths.get_mut(project) {
                    pages.remove(page);
                    if pages.is_empty() {
                        self.side_list_widths.remove(project);
                    }
                }
            }
        }
    }

    pub fn save(&self, storage: &Storage) -> avipack_core::storage::Result<()> {
        let value = serde_json::to_value(self).expect("settings always serialize");
        storage.write_settings(&value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use avipack_core::storage::Folders;

    fn storage(dir: &std::path::Path) -> Storage {
        Storage::with_folders(
            Folders {
                config: dir.join("config"),
                data: dir.join("data"),
                cache: dir.join("cache"),
            },
            None,
        )
    }

    #[test]
    fn round_trip_keeps_unknown_fields() {
        let dir = tempfile::tempdir().unwrap();
        let storage = storage(dir.path());
        assert_eq!(Settings::load(&storage), Settings::default());
        storage
            .write_settings(&serde_json::json!({"blenderPath": "/b", "uiZoom": 2}))
            .unwrap();
        let mut s = Settings::load(&storage);
        assert_eq!(s.blender_path, Some(PathBuf::from("/b")));
        assert!(s.check_updates_on_start);
        s.check_updates_on_start = false;
        s.save(&storage).unwrap();
        let raw = storage.read_settings().unwrap().unwrap();
        assert_eq!(raw["uiZoom"], 2);
        assert_eq!(raw["checkUpdatesOnStart"], false);
        assert_eq!(Settings::load(&storage), s);
    }

    #[test]
    fn bad_preview_shares_are_left_out() {
        let read = |shares: serde_json::Value| {
            let file = serde_json::json!({"language": "en", "previewShares": shares});
            serde_json::from_value::<Settings>(file).unwrap()
        };
        let s = read(serde_json::json!({
            "toggles": 0.5, "bones": "wide", "inputs": 7, "variants": -0.2, "textures": null
        }));
        assert_eq!(s.preview_shares, [("toggles".to_owned(), 0.5)].into());
        assert_eq!(s.language.as_deref(), Some("en"));
        assert!(read(serde_json::json!(3)).preview_shares.is_empty());
    }
}
