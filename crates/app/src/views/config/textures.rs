//! Texture assignment per material and the texture output settings (doc/config.md; doc/ui.md, design: textures).
//! Per material: its textures as thumbnails, Automatic (with what was matched, in plain words), Chosen (a texture set
//! and / or single maps by role) or None. Then the files no material uses, the VRChat max size (for all and per
//! file) and the Advanced section. Textures, sets and materials also have right-click menus ([`super::texture_menu`]);
//! the controls here and those menus write through the same functions ([`choose_mode`], [`use_set`], [`use_map`]).

use std::collections::BTreeMap;
use std::path::Path;

use avipack_core::config::{AvatarConfig, TextureAssignment, TextureConfig};
use avipack_core::derived::{
    DerivedData, MatchSource, MaterialAssignment, TextureRole, TextureSetSource,
};
use avipack_core::textures::assign;
use avipack_i18n::{FluentArgs, Localizer};
use eframe::egui::{self, Color32, RichText};

use super::labels::ROLES;
use super::material_preview;
use super::texture_menu::{self, Lists, Picked, Subject};
use super::{Ctx, choice_dropdown, seg_choice};
use crate::inputs::TEXTURE_EXTENSIONS;
use crate::theme::Palette;
use crate::views::wire_view;
use crate::widgets::{self, Dropdown, MenuEntry, Section, SegItem};

/// Unity's texture max sizes.
const UNITY_SIZES: [u32; 10] = [32, 64, 128, 256, 512, 1024, 2048, 4096, 8192, 16384];
/// The sizes offered as joined buttons.
const COMMON_SIZES: [u32; 4] = [512, 1024, 2048, 4096];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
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

pub(super) fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map_or_else(|| path.to_owned(), |n| n.to_string_lossy().into_owned())
}

/// The material's texture mode, as the Automatic / Chosen / None choice sets it: Automatic removes the material's
/// entry, Chosen starts from the set that was found (`auto`), None gives it no textures.
pub(super) fn choose_mode(
    assignments: &mut BTreeMap<String, TextureAssignment>,
    auto: Option<&MaterialAssignment>,
    material: &str,
    mode: Mode,
) {
    match mode {
        Mode::Automatic => {
            assignments.remove(material);
        }
        Mode::Chosen => {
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

/// The material's chosen assignment, switching it to Chosen first (as the choice does) when it is not.
fn chosen<'a>(
    assignments: &'a mut BTreeMap<String, TextureAssignment>,
    auto: Option<&MaterialAssignment>,
    material: &str,
) -> &'a mut TextureAssignment {
    if !assignments.get(material).is_some_and(|a| !a.none) {
        choose_mode(assignments, auto, material, Mode::Chosen);
    }
    assignments.get_mut(material).expect("chosen")
}

/// Gives the material a texture set (Chosen, then the set dropdown; `""` is "As found").
pub(super) fn use_set(
    assignments: &mut BTreeMap<String, TextureAssignment>,
    auto: Option<&MaterialAssignment>,
    material: &str,
    set: &str,
) {
    set.clone_into(&mut chosen(assignments, auto, material).texture_set);
}

/// Gives the material a single map (Chosen, then "Add a map", its role and its file).
pub(super) fn use_map(
    assignments: &mut BTreeMap<String, TextureAssignment>,
    auto: Option<&MaterialAssignment>,
    material: &str,
    role: TextureRole,
    path: &str,
) {
    chosen(assignments, auto, material)
        .maps
        .insert(role, path.to_owned());
}

/// What a texture-set dropdown offers: a set, or a loose file (added as a single map).
#[derive(Clone, Debug, PartialEq)]
enum Source {
    Set(String),
    File(String),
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
        MatchSource::WordMatch => ("match-word-match", Tone::Check),
        _ => ("match-similar-name", Tone::Check),
    };
    let hint = if a.matched_by == MatchSource::WordMatch {
        "match-word-hint"
    } else {
        "match-similar-hint"
    };
    let tip = (tone == Tone::Check).then(|| i18n.tr_args(hint, &args));
    (i18n.tr_args(key, &args), tone, tip)
}

/// What the editor and its menus list: materials, sets, loose files, images and both assignments. Used by the
/// Inputs tab's texture menus too.
pub(crate) fn lists(c: &Ctx, used: Vec<MaterialAssignment>) -> Lists {
    let Some(d) = c.derived else {
        return Lists::default();
    };
    let sets = d
        .texture_sets
        .iter()
        .map(|s| {
            let group = match &s.source {
                TextureSetSource::Painter { spp, .. } => file_name(spp),
                TextureSetSource::Files => c.tr("config-texture-files"),
            };
            (s.name.clone(), group)
        })
        .collect();
    let files = d
        .texture_files
        .iter()
        .map(|f| (f.image.path.clone(), f.role))
        .collect();
    let mut images: Vec<String> = d
        .texture_sets
        .iter()
        .flat_map(|s| s.maps.iter().map(|m| m.image.path.clone()))
        .chain(d.texture_files.iter().map(|f| f.image.path.clone()))
        .collect();
    images.sort();
    images.dedup();
    Lists {
        // materials only meshes that are Off use are hidden, their choices kept (task 072)
        materials: c.shown_material_names(),
        sets,
        files,
        images,
        used,
        auto: d.assignments.clone(),
    }
}

/// View-local state: the assignment with the user's choices (made again when they change), the materials whose
/// single maps are open, the file name typed for a per-file size.
#[derive(Default)]
pub struct State {
    cache: Option<(u64, TextureConfig, Vec<MaterialAssignment>)>,
    single_maps: std::collections::HashSet<String>,
    new_size_name: Option<String>,
    /// The Unused files box is open (task 073; closed by default, its thumbnails are only drawn while open).
    unused_open: bool,
    /// The material picked for the preview (task 049); none = the first.
    selected: Option<String>,
    preview: material_preview::Preview,
}

/// The base colour texture each material uses now (task 051, the textured preview; task 053, the whole avatar).
fn base_colors(lists: &Lists) -> material_preview::BaseColors {
    lists
        .used
        .iter()
        .filter_map(|a| {
            a.maps
                .get(&TextureRole::BaseColor)
                .map(|path| (a.material.clone(), path.clone()))
        })
        .collect()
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

    /// Opens a material's single maps after a menu or the source dropdown set one.
    fn picked(&mut self, p: Option<Picked>) {
        if let Some(Picked::Map(m)) = p {
            self.single_maps.insert(m);
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
        let used = self.assignments(c, &config.textures).to_vec();
        let lists = lists(c, used);

        // The material the preview shows: the one picked in the table, else the first.
        let shown = self
            .selected
            .clone()
            .filter(|m| lists.materials.contains(m))
            .or_else(|| lists.materials.first().cloned());
        // A wide page has the preview as a column on its right, as tall as the visible page (task 049 follow-up);
        // a narrow one has it under the materials table.
        let shown = shown.as_deref();
        wire_view::with_column(
            ui,
            c.metrics.section_gap,
            shown.is_some(),
            self,
            |s, ui, under| s.content(ui, c, config, &lists, shown, under),
            |s, ui, outer| {
                let shown = shown.expect("a column only with a material");
                s.preview.ui(ui, c, shown, &base_colors(&lists), outer);
            },
        );
    }

    /// The materials table, the unused files and the output settings; `preview_under` puts the preview
    /// of `shown` under the table (a page too narrow for the preview column).
    fn content(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        config: &mut AvatarConfig,
        lists: &Lists,
        shown: Option<&str>,
        preview_under: bool,
    ) {
        Section::new(c.tr("config-materials"))
            .tip(c.tr("config-textures-hint"))
            .show(ui, |ui| {
                if lists.materials.is_empty() {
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
                        for material in &lists.materials {
                            let current = shown == Some(material.as_str());
                            self.material_row(ui, c, config, material, lists, current);
                        }
                    });
                c.hidden_note(ui, c.material_names().len() - lists.materials.len());
                if let Some(shown) = shown.filter(|_| preview_under) {
                    let size = material_preview::under_table_size(ui, c);
                    self.preview.ui(ui, c, shown, &base_colors(lists), size);
                }
            });
        // Settings of materials the model no longer has are kept, not listed (task 073): a material that comes back
        // gets its old setup.
        let picked = unused_ui(ui, c, config, lists, &mut self.unused_open);
        self.picked(picked);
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

    fn material_row(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        config: &mut AvatarConfig,
        material: &str,
        lists: &Lists,
        current: bool,
    ) {
        let used = lists.used.iter().find(|a| a.material == material);
        let auto = lists.auto.iter().find(|a| a.material == material);
        // The material's name: a click shows it in the preview (in inverse video while shown); its menu picks a
        // mode, a set, a file or a map.
        let text = if current {
            RichText::new(material)
                .color(c.palette.on_accent)
                .background_color(c.palette.accent)
        } else {
            RichText::new(material)
        };
        let name = ui.add(egui::Label::new(text).sense(egui::Sense::click()));
        if name.clicked() {
            self.selected = Some(material.to_owned());
        }
        let p = texture_menu::attach(
            ui,
            c,
            &name,
            &Subject::Material(material.to_owned()),
            config,
            || lists.clone(),
        );
        self.picked(p);
        // The maps in use, as thumbnails; each one's menu uses it elsewhere or puts another file in its place.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if let Some(a) = used {
                for (role, path) in &a.maps {
                    let r = c.thumbnail_target(ui, path).on_hover_text(format!(
                        "{}: {}",
                        c.tr(role_key(*role)),
                        file_name(path)
                    ));
                    let subject = Subject::File {
                        path: path.clone(),
                        material: Some(material.to_owned()),
                        slot: Some(*role),
                    };
                    let p = texture_menu::attach(ui, c, &r, &subject, config, || lists.clone());
                    self.picked(p);
                }
            }
        });
        let mut mode = match config.textures.assignments.get(material) {
            None => Mode::Automatic,
            Some(a) if a.none => Mode::None,
            Some(_) => Mode::Chosen,
        };
        ui.push_id((material, "mode"), |ui| {
            if seg_choice(ui, c, &mut mode, &MODES) {
                choose_mode(&mut config.textures.assignments, auto, material, mode);
            }
        });
        let mut picked = None;
        ui.push_id((material, "how"), |ui| match mode {
            Mode::Automatic => match (auto, c.derived) {
                (Some(a), Some(d)) => {
                    let (text, tone, tip) = match_text(c.i18n, d, a);
                    ui.horizontal(|ui| {
                        let r = ui.add(
                            egui::Label::new(
                                RichText::new(text).color(tone.color(&c.palette, c.palette.text)),
                            )
                            .sense(egui::Sense::click()),
                        );
                        // The set that was found: its menu gives it to other materials.
                        if let Some(set) = &a.texture_set {
                            picked = texture_menu::attach(
                                ui,
                                c,
                                &r,
                                &Subject::Set(set.clone()),
                                config,
                                || lists.clone(),
                            );
                        }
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
                ui.horizontal(|ui| {
                    if let Some(p) = source_dropdown(ui, c, config, material, lists) {
                        picked = Some(p);
                    }
                    let count = config
                        .textures
                        .assignments
                        .get(material)
                        .map_or(0, |a| a.maps.len());
                    let open = self.single_maps.contains(material);
                    let label = c.tr_args(
                        "config-texture-single-maps",
                        &[("count", count.to_string())],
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
        self.picked(picked);
        ui.end_row();
        let assignments = &mut config.textures.assignments;
        if mode == Mode::Chosen
            && self.single_maps.contains(material)
            && let Some(a) = assignments.get_mut(material)
        {
            ui.label("");
            ui.label("");
            ui.label("");
            let thumbs = ui
                .push_id((material, "maps"), |ui| {
                    ui.vertical(|ui| maps_ui(ui, c, a, &lists.images)).inner
                })
                .inner;
            // Each map's preview has the texture menu, given once the maps editor let go of the config.
            for (r, role, path) in thumbs {
                let subject = Subject::File {
                    path,
                    material: Some(material.to_owned()),
                    slot: Some(role),
                };
                let p = texture_menu::attach(ui, c, &r, &subject, config, || lists.clone());
                self.picked(p);
            }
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

/// A chosen material's source: "As found", every texture set (under its `.spp` or "Texture files") and every loose
/// texture file (under "Single files"). A file is not a set: picking one adds it as a single map, in the role its
/// name suggests (base colour when unknown), and opens the single maps so the role can be changed.
fn source_dropdown(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    material: &str,
    lists: &Lists,
) -> Option<Picked> {
    let auto = lists.auto.iter().find(|a| a.material == material);
    let assignments = &mut config.textures.assignments;
    let set = assignments
        .get(material)
        .map(|a| a.texture_set.clone())
        .unwrap_or_default();
    let mut entries = vec![MenuEntry::item(
        Source::Set(String::new()),
        c.tr("config-texture-set-auto"),
    )];
    let mut group = None;
    for (s, g) in &lists.sets {
        if group != Some(g) {
            entries.push(MenuEntry::Group(g.clone()));
            group = Some(g);
        }
        entries.push(MenuEntry::item(Source::Set(s.clone()), s.clone()));
    }
    if !lists.files.is_empty() {
        entries.push(MenuEntry::Group(c.tr("config-texture-single-files")));
    }
    for (f, role) in &lists.files {
        let note = c.tr(role.map_or("config-texture-role-unknown", role_key));
        entries.push(MenuEntry::item(Source::File(f.clone()), file_name(f)).note(Some(note)));
    }
    let shown = if set.is_empty() {
        c.tr("config-texture-set-auto")
    } else if lists.sets.iter().any(|(s, _)| *s == set) {
        set.clone()
    } else {
        c.tr_args("config-name-missing", &[("name", set.clone())])
    };
    let mut current = Source::Set(set);
    if !Dropdown::new("set", shown)
        .width(170.0)
        .search_hint(c.tr("config-search"))
        .show(ui, &mut current, &entries)
    {
        return None;
    }
    match current {
        Source::Set(s) => {
            use_set(assignments, auto, material, &s);
            Some(Picked::Changed)
        }
        Source::File(f) => {
            let role = lists
                .files
                .iter()
                .find(|(p, _)| *p == f)
                .and_then(|(_, r)| *r)
                .unwrap_or(TextureRole::BaseColor);
            use_map(assignments, auto, material, role, &f);
            Some(Picked::Map(material.to_owned()))
        }
    }
}

/// The single maps of a chosen assignment: role, file, browse, remove; and "add map". Returns each map's
/// thumbnail with its role and file, for the caller to give them the texture menu.
fn maps_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    a: &mut TextureAssignment,
    images: &[String],
) -> Vec<(egui::Response, TextureRole, String)> {
    let mut thumbs = Vec::new();
    let mut remove = None;
    let mut retarget = None;
    for (role, path) in a.maps.iter_mut() {
        ui.push_id(role, |ui| {
            ui.horizontal_wrapped(|ui| {
                if !path.is_empty() {
                    thumbs.push((c.thumbnail_target(ui, path), *role, path.clone()));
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
    thumbs
}

/// Loose texture files no material uses, each with "Use for…" (adds it to a material as a single map) and the
/// texture menu on its preview and name. A box closed by default with the count of the files in its title line
/// (task 073); closed, nothing of the list is drawn.
fn unused_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    lists: &Lists,
    open: &mut bool,
) -> Option<Picked> {
    let unused: Vec<(String, Option<TextureRole>)> = lists
        .files
        .iter()
        .filter(|(f, _)| !lists.used.iter().any(|a| a.maps.values().any(|p| p == f)))
        .cloned()
        .collect();
    if unused.is_empty() {
        return None;
    }
    let mut picked = None;
    c.gap(ui);
    let toggle = if *open {
        "config-unused-files-close"
    } else {
        "config-unused-files-open"
    };
    let response = Section::new(c.tr("config-unused-files"))
        .collapsible(*open, c.tr(toggle))
        .tip(c.tr("config-unused-files-hint"))
        .note(RichText::new(unused.len().to_string()).color(c.palette.warning))
        .show(ui, |ui| {
            for (path, role) in &unused {
                ui.push_id(path, |ui| {
                    ui.horizontal(|ui| {
                        let subject = Subject::File {
                            path: path.clone(),
                            material: None,
                            slot: None,
                        };
                        let r = c.thumbnail_target(ui, path);
                        if let Some(p) =
                            texture_menu::attach(ui, c, &r, &subject, config, || lists.clone())
                        {
                            picked = Some(p);
                        }
                        let r = ui
                            .add(egui::Label::new(file_name(path)).sense(egui::Sense::click()))
                            .on_hover_text(path.as_str());
                        if let Some(p) =
                            texture_menu::attach(ui, c, &r, &subject, config, || lists.clone())
                        {
                            picked = Some(p);
                        }
                        ui.colored_label(c.palette.warning, c.tr("config-unused-file"));
                        let Some(role) = role else {
                            c.muted(ui, c.tr("config-unused-no-role"));
                            return;
                        };
                        let mut target = String::new();
                        let entries: Vec<MenuEntry<String>> = lists
                            .materials
                            .iter()
                            .map(|m| MenuEntry::item(m.clone(), m.clone()))
                            .collect();
                        if Dropdown::new("use-for", c.tr("config-use-for"))
                            .width(120.0)
                            .show(ui, &mut target, &entries)
                        {
                            let auto = lists.auto.iter().find(|a| a.material == target);
                            use_map(&mut config.textures.assignments, auto, &target, *role, path);
                            picked = Some(Picked::Map(target));
                        }
                    });
                });
            }
        });
    if response.toggled {
        *open = !*open;
    }
    picked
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_matches_read_as_check_this() {
        let i18n = Localizer::new("en");
        let a = MaterialAssignment {
            material: "Jeans".into(),
            texture_set: Some("Jeans_Black".into()),
            maps: [(
                TextureRole::BaseColor,
                "/t/Jeans_Black_BaseColor.png".to_owned(),
            )]
            .into(),
            matched_by: MatchSource::WordMatch,
            confidence: 0.35,
        };
        let (text, tone, tip) = match_text(&i18n, &DerivedData::default(), &a);
        assert!(text.contains("only some words match"), "{text}");
        assert!(tone == Tone::Check);
        assert!(tip.unwrap().contains("some words"));
    }
}
