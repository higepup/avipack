//! The toggles' menu as both writers build it (task 056; doc/config.md, menu; doc/mapping.md, menus).
//!
//! Toggles and sliders say where they go with their `menu` path (`a/b` nests; a shape key toggle without one uses
//! its key's Blender section). [`MenuConfig`] adds the top menu's look (name, icon, colour) and submenus with a
//! look of their own and an order. This module holds what the Unity and Resonite writers (and the UI) share: the
//! paths, the top menu's name, the submenus in use and their order, the icons read for the packages, and the
//! warnings about icons and colours.

use std::collections::BTreeMap;
use std::path::Path;

use crate::config::{AvatarConfig, MenuConfig, Platform, Submenu, parse_rgb};
use crate::derived::{DerivedData, Severity, Warning};
use crate::targets::ToggleRef;

/// Warning codes (`locales/en/menu.ftl`); about both platforms.
pub mod codes {
    /// A menu icon file can't be read as an image: the menu gets no icon. Args: `menu`, `file`, `detail`.
    pub const ICON_UNREADABLE: &str = "warn-menu-icon-unreadable";
    /// A menu colour is not `#rrggbb`: the menu keeps the platform's colour. Args: `menu`, `color`.
    pub const COLOR_INVALID: &str = "warn-menu-color-invalid";
    /// Every code.
    pub const ALL: &[&str] = &[ICON_UNREADABLE, COLOR_INVALID];
}

/// The longest side of a menu icon in the packages, in pixels (a larger image is scaled down).
pub const ICON_MAX_SIZE: u32 = 256;

/// The top menu's name: its label, else the avatar's name, else `Avatar`.
pub fn top_label(config: &AvatarConfig) -> String {
    let label = config.menu.top.label.trim();
    if !label.is_empty() {
        return label.to_owned();
    }
    let name = config.name.trim();
    if name.is_empty() {
        "Avatar".to_owned()
    } else {
        name.to_owned()
    }
}

/// A menu path split at `/`, parts trimmed, empty parts dropped (`" a//b "` -> `["a", "b"]`).
pub fn split_path(path: &str) -> Vec<String> {
    path.split('/')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The submenu path of a toggle or slider: its `menu`, else (on a shape key) the key's Blender section.
pub fn toggle_menu(t: &ToggleRef<'_>, derived: &DerivedData) -> Vec<String> {
    let (menu, mesh, key) = match t {
        ToggleRef::Toggle(t) | ToggleRef::Cycler(t) => (&t.menu, None, None),
        ToggleRef::ShapeKey {
            mesh, key, toggle, ..
        } => (&toggle.menu, Some(*mesh), Some(*key)),
        ToggleRef::Slider {
            mesh, key, slider, ..
        } => (&slider.menu, Some(*mesh), Some(*key)),
    };
    if !menu.trim().is_empty() {
        return split_path(menu);
    }
    let section = derived.model.as_ref().and_then(|m| {
        let mesh = m.meshes.iter().find(|x| Some(x.name.as_str()) == mesh)?;
        let k = mesh
            .shape_keys
            .iter()
            .find(|k| Some(k.name.as_str()) == key)?;
        k.section.clone()
    });
    split_path(&section.unwrap_or_default())
}

/// The submenu entry of `menu.submenus` for a path (parts as [`split_path`] gives them), with its position.
pub fn submenu<'a>(menu: &'a MenuConfig, path: &[String]) -> Option<(usize, &'a Submenu)> {
    menu.submenus
        .iter()
        .enumerate()
        .find(|(_, s)| split_path(&s.path) == path)
}

/// The order of the submenus inside one menu: those listed in `menu.submenus` first, in that order, then the
/// rest as they come (`paths` in first-use order). Returns indices into `paths`.
pub fn submenu_order(menu: &MenuConfig, paths: &[Vec<String>]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..paths.len()).collect();
    order.sort_by_key(|i| submenu(menu, &paths[*i]).map_or(usize::MAX, |(pos, _)| pos));
    order
}

/// Every submenu path the toggles and sliders built for `platform` (`None`: for any platform) use, parents
/// included, as `a/b` strings: listed in `menu.submenus` first (in that order), then in first-use order. For the
/// UI's submenu list; a submenu listed in the config but used by no toggle is not in it.
pub fn paths_in_use(
    config: &AvatarConfig,
    derived: &DerivedData,
    platform: Option<Platform>,
) -> Vec<String> {
    let toggles = match platform {
        Some(p) => config.built_toggles(p),
        None => config
            .all_toggles()
            .into_iter()
            .filter(|t| Platform::ALL.iter().any(|p| config.builds(*t, *p)))
            .collect(),
    };
    let mut paths: Vec<Vec<String>> = Vec::new();
    for t in &toggles {
        let menu = toggle_menu(t, derived);
        for n in 1..=menu.len() {
            let p = menu[..n].to_vec();
            if !paths.contains(&p) {
                paths.push(p);
            }
        }
    }
    submenu_order(&config.menu, &paths)
        .into_iter()
        .map(|i| paths[i].join("/"))
        .collect()
}

/// `#rrggbb` (lowercase) of a valid colour.
pub fn hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// A menu icon read for a package: the image as PNG, at most [`ICON_MAX_SIZE`] pixels on its longer side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Icon {
    /// The icon's file as the config names it.
    pub file: String,
    pub png: Vec<u8>,
}

/// Reads an icon file (PNG, JPG, TGA, TIFF, EXR, PSD) and makes it a PNG for the packages. Errors are English
/// technical text (the warning's `detail`).
pub fn read_icon(file: &str) -> Result<Icon, String> {
    let image = crate::textures::ingest::thumbnail(Path::new(file), ICON_MAX_SIZE)?;
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(Icon {
        file: file.to_owned(),
        png,
    })
}

/// Every icon file the menu names (the top menu's, then the submenus' in their order), each once.
pub fn icon_files(menu: &MenuConfig) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    let all = std::iter::once(menu.top.icon.as_str())
        .chain(menu.submenus.iter().map(|s| s.icon.as_str()));
    for f in all {
        if !f.trim().is_empty() && !out.contains(&f) {
            out.push(f);
        }
    }
    out
}

/// Reads every icon the menu names; the ones that can't be read are left out (see [`check`]).
pub fn read_icons(menu: &MenuConfig) -> BTreeMap<String, Icon> {
    icon_files(menu)
        .into_iter()
        .filter_map(|f| Some((f.to_owned(), read_icon(f).ok()?)))
        .collect()
}

/// The menu's warnings: an icon file that can't be read, a colour that is not `#rrggbb`. `menu` is the top
/// menu's name or the submenu's path.
pub fn check(config: &AvatarConfig) -> Vec<Warning> {
    let mut out = Vec::new();
    let top = top_label(config);
    let looks = std::iter::once((top.as_str(), &config.menu.top.icon, &config.menu.top.color))
        .chain(
            config
                .menu
                .submenus
                .iter()
                .map(|s| (s.path.as_str(), &s.icon, &s.color)),
        );
    let mut unreadable: BTreeMap<&str, String> = BTreeMap::new();
    for (menu, icon, color) in looks {
        if !color.trim().is_empty() && parse_rgb(color).is_none() {
            out.push(warning(
                Severity::Warning,
                codes::COLOR_INVALID,
                &[("menu", menu), ("color", color)],
            ));
        }
        if icon.trim().is_empty() {
            continue;
        }
        let detail = match unreadable.get(icon.as_str()) {
            Some(d) => Some(d.clone()),
            None => read_icon(icon).err(),
        };
        if let Some(detail) = detail {
            unreadable.insert(icon, detail.clone());
            out.push(warning(
                Severity::Warning,
                codes::ICON_UNREADABLE,
                &[("menu", menu), ("file", icon), ("detail", &detail)],
            ));
        }
    }
    out
}

fn warning(severity: Severity, code: &str, args: &[(&str, &str)]) -> Warning {
    Warning {
        severity,
        code: code.to_owned(),
        args: args
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        subject: None,
    }
}

#[cfg(test)]
mod tests;
