//! Texture assignment overrides per material and the texture output settings (doc/config.md; doc/ui.md:
//! Unity max size per texture or for all).

use std::path::Path;

use avipack_core::config::{AvatarConfig, TextureAssignment};
use avipack_core::derived::{MatchSource, TextureRole};
use eframe::egui;

use super::labels::ROLES;
use super::{Ctx, choice_combo, remove_button};
use crate::inputs::TEXTURE_EXTENSIONS;

/// Unity's texture max sizes.
const UNITY_SIZES: [u32; 10] = [32, 64, 128, 256, 512, 1024, 2048, 4096, 8192, 16384];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Automatic,
    Override,
    None,
}

const MODES: [(Mode, &str); 3] = [
    (Mode::Automatic, "texture-mode-automatic"),
    (Mode::Override, "texture-mode-override"),
    (Mode::None, "texture-mode-none"),
];

fn match_key(m: MatchSource) -> &'static str {
    match m {
        MatchSource::User => "match-user",
        MatchSource::UnityProject => "match-unity",
        MatchSource::MaterialName => "match-material-name",
        MatchSource::MeshName => "match-mesh-name",
        MatchSource::SimilarName => "match-similar-name",
        MatchSource::None => "match-none",
    }
}

fn role_key(role: TextureRole) -> &'static str {
    ROLES
        .iter()
        .find(|(r, _)| *r == role)
        .map_or("role-mask", |(_, k)| k)
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map_or_else(|| path.to_owned(), |n| n.to_string_lossy().into_owned())
}

pub fn ui(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig, new_size_name: &mut String) {
    c.heading(ui, "config-textures-heading");
    ui.weak(c.tr("config-textures-hint"));
    let materials = c.material_names();
    let sets: Vec<String> = c
        .derived
        .map(|d| d.texture_sets.iter().map(|s| s.name.clone()).collect())
        .unwrap_or_default();
    let images: Vec<String> = c
        .derived
        .map(|d| {
            let mut v: Vec<String> = d
                .texture_sets
                .iter()
                .flat_map(|s| s.maps.iter().map(|m| m.image.path.clone()))
                .chain(d.texture_files.iter().map(|f| f.image.path.clone()))
                .collect();
            v.sort();
            v.dedup();
            v
        })
        .unwrap_or_default();
    if materials.is_empty() {
        ui.weak(c.tr("config-no-materials"));
    }
    let stale: Vec<String> = config
        .textures
        .assignments
        .keys()
        .filter(|m| !materials.contains(m))
        .cloned()
        .collect();
    for material in materials.iter().chain(&stale) {
        ui.push_id(("material", material), |ui| {
            ui.add_space(c.metrics.section_gap / 2.0);
            ui.group(|ui| material_ui(ui, c, config, material, &sets, &images));
        });
    }
    output_ui(ui, c, config, new_size_name);
}

fn material_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    material: &str,
    sets: &[String],
    images: &[String],
) {
    let assignments = &mut config.textures.assignments;
    ui.horizontal_wrapped(|ui| {
        ui.strong(material);
        if !c.material_names().iter().any(|m| m == material) {
            ui.colored_label(c.palette.warning, c.tr("config-material-missing"));
        }
        // What the automatic match found, for comparison.
        let auto = c
            .derived
            .and_then(|d| d.assignments.iter().find(|a| a.material == material));
        match auto {
            Some(a) if a.matched_by != MatchSource::None => {
                let set = a
                    .texture_set
                    .clone()
                    .unwrap_or_else(|| c.tr("config-texture-loose"));
                ui.weak(c.tr_args(
                    "config-texture-auto",
                    &[
                        ("set", set),
                        ("how", c.tr(match_key(a.matched_by))),
                        ("confidence", format!("{:.0}", a.confidence * 100.0)),
                    ],
                ));
            }
            _ => {
                ui.weak(c.tr("config-texture-auto-none"));
            }
        }
    });
    // The maps the automatic match uses, as thumbnails.
    if let Some(a) = c
        .derived
        .and_then(|d| d.assignments.iter().find(|a| a.material == material))
        .filter(|a| !a.maps.is_empty())
    {
        ui.horizontal_wrapped(|ui| {
            for (role, path) in &a.maps {
                ui.vertical(|ui| {
                    c.thumbnail(ui, path);
                    ui.weak(c.tr(role_key(*role)));
                });
            }
        });
    }
    let mut mode = match assignments.get(material) {
        None => Mode::Automatic,
        Some(a) if a.none => Mode::None,
        Some(_) => Mode::Override,
    };
    ui.horizontal(|ui| {
        ui.label(c.tr("config-texture-mode"));
        if choice_combo(ui, c, "mode", &mut mode, &MODES) {
            match mode {
                Mode::Automatic => {
                    assignments.remove(material);
                }
                Mode::Override => {
                    let a = assignments.entry(material.to_owned()).or_default();
                    a.none = false;
                }
                Mode::None => {
                    assignments.insert(
                        material.to_owned(),
                        TextureAssignment {
                            none: true,
                            ..Default::default()
                        },
                    );
                }
            }
        }
    });
    let Some(a) = assignments.get_mut(material) else {
        return;
    };
    if a.none {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(c.tr("config-texture-set"));
        let shown = if a.texture_set.is_empty() {
            c.tr("config-texture-set-auto")
        } else if sets.contains(&a.texture_set) {
            a.texture_set.clone()
        } else {
            c.tr_args("config-name-missing", &[("name", a.texture_set.clone())])
        };
        egui::ComboBox::from_id_salt("set")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut a.texture_set,
                    String::new(),
                    c.tr("config-texture-set-auto"),
                );
                for s in sets {
                    ui.selectable_value(&mut a.texture_set, s.clone(), s);
                }
            });
    });
    ui.label(c.tr("config-texture-maps"));
    let mut remove = None;
    let mut retarget = None;
    for (role, path) in a.maps.iter_mut() {
        ui.push_id(role, |ui| {
            ui.horizontal_wrapped(|ui| {
                if !path.is_empty() {
                    c.thumbnail(ui, path);
                }
                let mut r = *role;
                if choice_combo(ui, c, "role", &mut r, &ROLES) {
                    retarget = Some((*role, r));
                }
                let shown = if path.is_empty() {
                    c.tr("config-choose")
                } else {
                    file_name(path)
                };
                egui::ComboBox::from_id_salt("image")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for img in images {
                            ui.selectable_value(path, img.clone(), file_name(img))
                                .on_hover_text(img);
                        }
                    })
                    .response
                    .on_hover_text(path.clone());
                if ui.button(c.tr("config-texture-browse")).clicked() {
                    let mut dialog = rfd::FileDialog::new()
                        .add_filter(c.tr("filter-textures"), TEXTURE_EXTENSIONS);
                    if let Some(dir) = Path::new(path.as_str()).parent()
                        && dir.is_dir()
                    {
                        dialog = dialog.set_directory(dir);
                    }
                    if let Some(p) = dialog.pick_file() {
                        *path = p.display().to_string();
                    }
                }
                if path.is_empty() {
                    ui.colored_label(c.palette.error, c.tr("config-texture-no-file"));
                } else if !Path::new(path.as_str()).exists() {
                    ui.colored_label(c.palette.error, c.tr("inputs-missing"));
                }
                if remove_button(ui, c) {
                    remove = Some(*role);
                }
            });
        });
    }
    if let Some(r) = remove {
        a.maps.remove(&r);
    }
    if let Some((from, to)) = retarget
        && !a.maps.contains_key(&to)
        && let Some(p) = a.maps.remove(&from)
    {
        a.maps.insert(to, p);
    }
    let free: Option<TextureRole> = ROLES
        .iter()
        .map(|(r, _)| *r)
        .find(|r| !a.maps.contains_key(r));
    if let Some(role) = free
        && ui.button(c.tr("config-texture-add-map")).clicked()
    {
        a.maps.insert(role, String::new());
    }
    if a.texture_set.is_empty() && a.maps.is_empty() {
        ui.weak(c.tr("config-texture-override-empty"));
    }
}

fn size_combo(ui: &mut egui::Ui, c: &Ctx, id: impl egui::AsIdSalt, size: &mut u32) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(c.tr_args("config-size", &[("size", size.to_string())]))
        .show_ui(ui, |ui| {
            for s in UNITY_SIZES {
                ui.selectable_value(
                    size,
                    s,
                    c.tr_args("config-size", &[("size", s.to_string())]),
                );
            }
        });
}

fn output_ui(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig, new_name: &mut String) {
    let out = &mut config.textures.output;
    c.heading(ui, "config-texture-output-heading");
    // The max sizes are Unity import settings.
    if !c.unity() {
        ui.checkbox(&mut out.write_loose_files, c.tr("config-write-loose-files"))
            .on_hover_text(c.tr("config-write-loose-files-hint"));
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(c.tr("config-unity-max-size"))
            .on_hover_text(c.tr("config-unity-max-size-hint"));
        size_combo(ui, c, "max-size", &mut out.unity_max_size);
    });
    ui.label(c.tr("config-unity-max-size-per-texture"));
    let mut remove = None;
    for (name, size) in out.unity_max_size_per_texture.iter_mut() {
        ui.push_id(name, |ui| {
            ui.horizontal(|ui| {
                ui.label(name);
                size_combo(ui, c, "size", size);
                if remove_button(ui, c) {
                    remove = Some(name.clone());
                }
            });
        });
    }
    if let Some(n) = remove {
        out.unity_max_size_per_texture.remove(&n);
    }
    ui.horizontal_wrapped(|ui| {
        let l = ui.label(c.tr("config-texture-file-name"));
        ui.text_edit_singleline(new_name).labelled_by(l.id);
        let name = new_name.trim().to_owned();
        let ok = !name.is_empty() && !out.unity_max_size_per_texture.contains_key(&name);
        if ui
            .add_enabled(ok, egui::Button::new(c.tr("config-texture-size-add")))
            .clicked()
        {
            out.unity_max_size_per_texture
                .insert(name, out.unity_max_size);
            new_name.clear();
        }
    });
    ui.checkbox(&mut out.write_loose_files, c.tr("config-write-loose-files"))
        .on_hover_text(c.tr("config-write-loose-files-hint"));
}
