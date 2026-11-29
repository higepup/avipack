//! Texture assignment per material and the texture output settings (doc/config.md; doc/ui.md, design: textures).
//! Per material: its textures as thumbnails, Automatic (with what was matched, in plain words), Chosen (a texture set
//! and / or single maps by role) or None. Then the files no material uses, the VRChat max size (for all and per
//! file) and the Advanced section.

use std::path::Path;

use avipack_core::config::{AvatarConfig, TextureAssignment, TextureConfig};
use avipack_core::derived::{
    DerivedData, MatchSource, MaterialAssignment, TextureRole, TextureSetSource,
};
use avipack_core::textures::assign;
use avipack_i18n::{FluentArgs, Localizer};
use eframe::egui::{self, Color32, RichText};

use super::labels::ROLES;
use super::{Ctx, choice_dropdown, seg_choice, stale_list};
use crate::inputs::TEXTURE_EXTENSIONS;
use crate::theme::Palette;
use crate::widgets::{self, Dropdown, MenuEntry, Section, SegItem};

/// Unity's texture max sizes.
const UNITY_SIZES: [u32; 10] = [32, 64, 128, 256, 512, 1024, 2048, 4096, 8192, 16384];
/// The sizes offered as joined buttons.
const COMMON_SIZES: [u32; 4] = [512, 1024, 2048, 4096];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Automatic,
    Chosen,
    None,
}

const MODES: [(Mode, &str); 3] = [
    (Mode::Automatic, "texture-mode-automatic"),
    (Mode::Chosen, "texture-mode-override"),
    (Mode::None, "texture-mode-none"),
];

pub fn role_key(role: TextureRole) -> &'static str {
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

/// How a match reads: fine, worth a look, or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Good,
    Check,
    Plain,
}

impl Tone {
    pub fn color(self, p: &Palette, text: Color32) -> Color32 {
        match self {
            Tone::Good => p.success,
            Tone::Check => p.warning,
            Tone::Plain => text,
        }
    }
}

/// Where a material's textures come from, in plain words (doc/ui.md, design: "Body in Example.spp · same name",
/// "Hair_1 · similar name, check this"), how it reads, and an explanation for the ⓘ.
pub fn match_text(
    i18n: &Localizer,
    derived: &DerivedData,
    a: &MaterialAssignment,
) -> (String, Tone, Option<String>) {
    let mut args = FluentArgs::new();
    args.set("material", a.material.clone());
    let set = a.texture_set.clone();
    let source = set.as_ref().and_then(|s| {
        derived
            .texture_sets
            .iter()
            .find(|t| &t.name == s)
            .and_then(|t| match &t.source {
                TextureSetSource::Painter { spp, .. } => Some(file_name(spp)),
                TextureSetSource::Files => None,
            })
    });
    let what = match (&set, &source) {
        (Some(s), Some(src)) => {
            args.set("set", s.clone());
            args.set("source", src.clone());
            i18n.tr_args("match-set-in", &args)
        }
        (Some(s), None) => s.clone(),
        (None, _) if a.maps.is_empty() => {
            return (i18n.tr("match-nothing"), Tone::Plain, None);
        }
        (None, _) => i18n.tr("match-loose-files"),
    };
    args.set("what", what.clone());
    args.set("set", set.clone().unwrap_or_default());
    let (key, tone) = match a.matched_by {
        MatchSource::User => ("match-chosen", Tone::Plain),
        MatchSource::None => return (i18n.tr("match-nothing"), Tone::Plain, None),
        MatchSource::UnityProject => ("match-unity", Tone::Good),
        MatchSource::MaterialName | MatchSource::MeshName if a.confidence >= 0.9 => {
            ("match-same-name", Tone::Good)
        }
        _ => ("match-similar-name", Tone::Check),
    };
    let tip = (tone == Tone::Check).then(|| i18n.tr_args("match-similar-hint", &args));
    (i18n.tr_args(key, &args), tone, tip)
}

/// View-local state: the assignment with the user's choices (made again when they change), the materials whose
/// single maps are open, the file name typed for a per-file size.
#[derive(Default)]
pub struct State {
    cache: Option<(u64, TextureConfig, Vec<MaterialAssignment>)>,
    single_maps: std::collections::HashSet<String>,
    new_size_name: Option<String>,
}

impl State {
    /// The assignment with the user's choices applied.
    fn assignments(&mut self, c: &Ctx, config: &TextureConfig) -> &[MaterialAssignment] {
        let fresh = self
            .cache
            .as_ref()
            .is_some_and(|(r, t, _)| *r == c.revision && t == config);
        if !fresh {
            let list = c
                .derived
                .map(|d| assign::assign(d, config).assignments)
                .unwrap_or_default();
            self.cache = Some((c.revision, config.clone(), list));
        }
        &self.cache.as_ref().expect("filled above").2
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
        let materials = c.material_names();
        let assignments = self.assignments(c, &config.textures).to_vec();
        let derived_auto: Vec<MaterialAssignment> =
            c.derived.map(|d| d.assignments.clone()).unwrap_or_default();
        let sets: Vec<(String, String)> = c
            .derived
            .map(|d| {
                d.texture_sets
                    .iter()
                    .map(|s| {
                        let group = match &s.source {
                            TextureSetSource::Painter { spp, .. } => file_name(spp),
                            TextureSetSource::Files => c.tr("config-texture-files"),
                        };
                        (s.name.clone(), group)
                    })
                    .collect()
            })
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

        Section::new(c.tr("config-materials"))
            .tip(c.tr("config-textures-hint"))
            .show(ui, |ui| {
                if materials.is_empty() {
                    c.muted(ui, c.tr("config-no-materials"));
                }
                egui::Grid::new("materials")
                    .spacing(c.metrics.grid_spacing)
                    .show(ui, |ui| {
                        c.label(ui, "config-material");
                        c.label(ui, "config-textures");
                        c.label(ui, "config-texture-source");
                        ui.label("");
                        ui.end_row();
                        for material in &materials {
                            let used = assignments.iter().find(|a| &a.material == material);
                            let auto = derived_auto.iter().find(|a| &a.material == material);
                            self.material_row(ui, c, config, material, used, auto, &sets, &images);
                        }
                    });
            });
        // Settings for materials the model no longer has.
        let stale: Vec<String> = config
            .textures
            .assignments
            .keys()
            .filter(|m| !materials.contains(m))
            .cloned()
            .collect();
        if let Some(m) = stale_list(ui, c, "config-textures-stale", &stale) {
            config.textures.assignments.remove(&m);
        }

        unused_ui(ui, c, config, &assignments, &materials);
        c.gap(ui);
        let out_cell = std::cell::RefCell::new(&mut *config);
        if c.unity() {
            widgets::columns2(
                ui,
                false,
                |ui| self.output_ui(ui, c, &mut out_cell.borrow_mut()),
                |ui| advanced_ui(ui, c, &mut out_cell.borrow_mut()),
            );
        } else {
            advanced_ui(ui, c, &mut out_cell.borrow_mut());
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn material_row(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        config: &mut AvatarConfig,
        material: &str,
        used: Option<&MaterialAssignment>,
        auto: Option<&MaterialAssignment>,
        sets: &[(String, String)],
        images: &[String],
    ) {
        let assignments = &mut config.textures.assignments;
        ui.label(material);
        // The maps in use, as thumbnails.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if let Some(a) = used {
                for (role, path) in &a.maps {
                    c.thumbnail(ui, path, c.metrics.thumbnail_size)
                        .on_hover_text(format!("{}: {}", c.tr(role_key(*role)), file_name(path)));
                }
            }
        });
        let mut mode = match assignments.get(material) {
            None => Mode::Automatic,
            Some(a) if a.none => Mode::None,
            Some(_) => Mode::Chosen,
        };
        ui.push_id((material, "mode"), |ui| {
            if seg_choice(ui, c, &mut mode, &MODES) {
                match mode {
                    Mode::Automatic => {
                        assignments.remove(material);
                    }
                    Mode::Chosen => {
                        // Start from what was found.
                        let set = auto.and_then(|a| a.texture_set.clone()).unwrap_or_default();
                        assignments.insert(
                            material.to_owned(),
                            TextureAssignment {
                                texture_set: set,
                                ..Default::default()
                            },
                        );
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
        ui.push_id((material, "how"), |ui| match mode {
            Mode::Automatic => match (auto, c.derived) {
                (Some(a), Some(d)) => {
                    let (text, tone, tip) = match_text(c.i18n, d, a);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(text).color(tone.color(&c.palette, c.palette.text)));
                        if let Some(t) = tip {
                            widgets::tip(ui, t);
                        }
                    });
                }
                _ => {
                    c.muted(ui, c.tr("match-nothing"));
                }
            },
            Mode::None => {
                ui.label("");
            }
            Mode::Chosen => {
                let a = assignments.get_mut(material).expect("chosen");
                ui.horizontal(|ui| {
                    let mut entries = vec![MenuEntry::item(
                        String::new(),
                        c.tr("config-texture-set-auto"),
                    )];
                    let mut group = None;
                    for (s, g) in sets {
                        if group != Some(g) {
                            entries.push(MenuEntry::Group(g.clone()));
                            group = Some(g);
                        }
                        entries.push(MenuEntry::item(s.clone(), s.clone()));
                    }
                    let shown = if a.texture_set.is_empty() {
                        c.tr("config-texture-set-auto")
                    } else if sets.iter().any(|(s, _)| *s == a.texture_set) {
                        a.texture_set.clone()
                    } else {
                        c.tr_args("config-name-missing", &[("name", a.texture_set.clone())])
                    };
                    Dropdown::new("set", shown)
                        .width(170.0)
                        .search_hint(c.tr("config-search"))
                        .show(ui, &mut a.texture_set, &entries);
                    let open = self.single_maps.contains(material);
                    let label = c.tr_args(
                        "config-texture-single-maps",
                        &[("count", a.maps.len().to_string())],
                    );
                    if widgets::ghost(ui, label).clicked() {
                        if open {
                            self.single_maps.remove(material);
                        } else {
                            self.single_maps.insert(material.to_owned());
                        }
                    }
                });
            }
        });
        ui.end_row();
        if mode == Mode::Chosen && self.single_maps.contains(material) {
            ui.label("");
            ui.label("");
            ui.label("");
            let a = assignments.get_mut(material).expect("chosen");
            ui.push_id((material, "maps"), |ui| {
                ui.vertical(|ui| maps_ui(ui, c, a, images));
            });
            ui.end_row();
        }
    }

    fn output_ui(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
        let out = &mut config.textures.output;
        Section::untitled().show(ui, |ui| {
            widgets::heading(ui, c.tr("platform-unity"));
            egui::Grid::new("output")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    c.label(ui, "config-unity-max-size")
                        .on_hover_text(c.tr("config-unity-max-size-hint"));
                    size_choice(ui, c, "all", &mut out.unity_max_size);
                    ui.end_row();
                    c.label(ui, "config-unity-max-size-per-texture");
                    ui.vertical(|ui| {
                        let mut remove = None;
                        for (name, size) in out.unity_max_size_per_texture.iter_mut() {
                            ui.horizontal(|ui| {
                                ui.label(name);
                                size_dropdown(ui, c, name, size);
                                if widgets::close_button(ui, &c.tr("config-remove")).clicked() {
                                    remove = Some(name.clone());
                                }
                            });
                        }
                        if let Some(n) = remove {
                            out.unity_max_size_per_texture.remove(&n);
                        }
                        let mut done = false;
                        match &mut self.new_size_name {
                            None => {
                                if widgets::link(ui, true, c.tr("config-texture-size-add"))
                                    .clicked()
                                {
                                    done = true;
                                }
                            }
                            Some(name) => {
                                ui.horizontal(|ui| {
                                    let l = c.label(ui, "config-texture-file-name");
                                    let r = widgets::text_field(
                                        ui,
                                        name,
                                        "Body_BaseColor",
                                        160.0,
                                        false,
                                    )
                                    .labelled_by(l.id);
                                    let n = name.trim().to_owned();
                                    let ok = !n.is_empty()
                                        && !out.unity_max_size_per_texture.contains_key(&n);
                                    let enter = r.lost_focus()
                                        && ui.input(|i| i.key_pressed(egui::Key::Enter));
                                    if widgets::button_enabled(ui, ok, c.tr("config-add")).clicked()
                                        || (enter && ok)
                                    {
                                        out.unity_max_size_per_texture
                                            .insert(n, out.unity_max_size);
                                        done = true;
                                    }
                                });
                            }
                        }
                        if done {
                            self.new_size_name = match self.new_size_name {
                                None => Some(String::new()),
                                Some(_) => None,
                            };
                        }
                    });
                    ui.end_row();
                });
        });
    }
}

/// The Advanced section: what most people don't need.
fn advanced_ui(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
    let out = &mut config.textures.output;
    Section::untitled().show(ui, |ui| {
        ui.label(RichText::new(format!("▾ {}", c.tr("config-advanced"))).color(c.palette.muted));
        ui.horizontal_wrapped(|ui| {
            widgets::checkbox(
                ui,
                &mut out.write_loose_files,
                c.tr("config-write-loose-files"),
            );
            widgets::tip(ui, c.tr("config-write-loose-files-hint"));
        });
    });
}

/// The single maps of a chosen assignment: role, file, browse, remove; and "add map".
fn maps_ui(ui: &mut egui::Ui, c: &Ctx, a: &mut TextureAssignment, images: &[String]) {
    let mut remove = None;
    let mut retarget = None;
    for (role, path) in a.maps.iter_mut() {
        ui.push_id(role, |ui| {
            ui.horizontal_wrapped(|ui| {
                if !path.is_empty() {
                    c.thumbnail(ui, path, c.metrics.thumbnail_size);
                }
                let mut r = *role;
                if choice_dropdown(ui, c, "role", &mut r, &ROLES, 150.0) {
                    retarget = Some((*role, r));
                }
                let shown = if path.is_empty() {
                    c.tr("config-choose")
                } else {
                    file_name(path)
                };
                let entries: Vec<MenuEntry<String>> = images
                    .iter()
                    .map(|img| MenuEntry::item(img.clone(), file_name(img)))
                    .collect();
                Dropdown::new("image", shown)
                    .width(200.0)
                    .search_hint(c.tr("config-search"))
                    .show(ui, path, &entries);
                if widgets::button(ui, c.tr("config-texture-browse")).clicked() {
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
                if widgets::close_button(ui, &c.tr("config-remove")).clicked() {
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
        && widgets::link(ui, true, c.tr("config-texture-add-map")).clicked()
    {
        a.maps.insert(role, String::new());
    }
}

/// Loose texture files no material uses, each with "Use for…" (adds it to a material as a single map).
fn unused_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    assignments: &[MaterialAssignment],
    materials: &[String],
) {
    let Some(d) = c.derived else {
        return;
    };
    let unused: Vec<_> = d
        .texture_files
        .iter()
        .filter(|f| {
            !assignments
                .iter()
                .any(|a| a.maps.values().any(|p| *p == f.image.path))
        })
        .collect();
    if unused.is_empty() {
        return;
    }
    c.gap(ui);
    Section::new(c.tr("config-unused-files"))
        .tip(c.tr("config-unused-files-hint"))
        .show(ui, |ui| {
            for f in unused {
                ui.push_id(&f.image.path, |ui| {
                    ui.horizontal(|ui| {
                        c.thumbnail(ui, &f.image.path, c.metrics.thumbnail_size);
                        ui.label(file_name(&f.image.path))
                            .on_hover_text(&f.image.path);
                        ui.colored_label(c.palette.warning, c.tr("config-unused-file"));
                        let Some(role) = f.role else {
                            c.muted(ui, c.tr("config-unused-no-role"));
                            return;
                        };
                        let mut target = String::new();
                        let entries: Vec<MenuEntry<String>> = materials
                            .iter()
                            .map(|m| MenuEntry::item(m.clone(), m.clone()))
                            .collect();
                        if Dropdown::new("use-for", c.tr("config-use-for"))
                            .width(120.0)
                            .show(ui, &mut target, &entries)
                        {
                            let a = config.textures.assignments.entry(target).or_default();
                            a.none = false;
                            a.maps.insert(role, f.image.path.clone());
                        }
                    });
                });
            }
        });
}

/// The max size for all textures: the common sizes as joined buttons, the others in a dropdown.
fn size_choice(ui: &mut egui::Ui, c: &Ctx, id: &str, size: &mut u32) {
    ui.horizontal(|ui| {
        let items: Vec<SegItem<u32>> = COMMON_SIZES
            .iter()
            .map(|s| SegItem::new(*s, s.to_string()))
            .collect();
        widgets::seg(ui, size, &items);
        // Every size Unity has, also the uncommon ones.
        size_dropdown(ui, c, id, size);
    });
}

fn size_dropdown(ui: &mut egui::Ui, c: &Ctx, id: &str, size: &mut u32) {
    let entries: Vec<MenuEntry<u32>> = UNITY_SIZES
        .iter()
        .map(|s| MenuEntry::item(*s, c.tr_args("config-size", &[("size", s.to_string())])))
        .collect();
    Dropdown::new(
        ("size", id),
        c.tr_args("config-size", &[("size", size.to_string())]),
    )
    .width(100.0)
    .show(ui, size, &entries);
}
