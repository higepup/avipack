//! What the build comes out as, below the variant boxes of the Statistics tab (doc/ui/statistics_build.md: result, dependencies;
//! task 026): the meshes before and after the export, the Unity prefab's hierarchy with its components and
//! toggles, the Resonite package's menu, dynamic bones and shaders, and the Unity packages the output is built
//! against. Everything is worked out once per revision and config ([`Details`]), not per frame.

use std::collections::BTreeMap;

use avipack_core::config::{AvatarConfig, Platform, ToggleAction};
use avipack_core::derived::{DerivedData, InstalledDependency, UnityDependency};
use avipack_core::resonite::toggles::{self, DerivedMeshes, Item, ItemKind};
use avipack_core::targets::ToggleRef;
use avipack_core::textures::repack::Shader;
use avipack_core::unity::project::{BUILT_AGAINST, compare_dependencies};
use avipack_i18n::FluentArgs;
use eframe::egui::{self, RichText};

use super::config::variants::grouped;
use crate::state::AppState;
use crate::theme::{self, Palette};
use crate::widgets::{self, Rows, Section};

/// One mesh or copy: as read, and as the last build exported it.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshRow {
    pub name: String,
    /// For a copy: its source.
    pub copy_of: Option<String>,
    pub vertices: u32,
    pub triangles: u32,
    /// Vertices and triangles in the last build; none before one (or for a mesh it did not export).
    pub exported: Option<(u32, u32)>,
    /// Off in the base avatar (not exported).
    pub off: bool,
}

/// A toggle or slider as a menu shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct ToggleRow {
    /// `menu/…/label`.
    pub path: String,
    pub slider: bool,
    /// Start state of a toggle, start value of a slider.
    pub start: f32,
    /// A cycler: how many options, and the one it starts with.
    pub cycler: Option<(usize, String)>,
}

/// An object of the Unity prefab with what it carries.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub depth: usize,
    pub name: String,
    /// What is on it (components, bones, materials), already in words where it needs no translation.
    pub notes: Vec<Note>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    /// The Avatar Descriptor.
    Root,
    /// The VRCFury toggles, each on an object of its own.
    Toggles(usize),
    Bones(usize),
    PhysBone {
        bones: usize,
    },
    Collider(String),
    Materials(Vec<String>),
    /// The toggles that turn it on or off.
    ToggledBy(Vec<String>),
    /// A copy, off in the base avatar.
    CopyOff,
}

/// A dependency of the Unity package.
#[derive(Clone, Debug, PartialEq)]
pub struct Dependency {
    pub dependency: UnityDependency,
    pub built_against: &'static str,
    /// What the Unity project has; `None` when no project was read.
    pub installed: Option<Installed>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Installed {
    Missing,
    Version {
        version: String,
        status: &'static str,
    },
}

/// Everything the result boxes show, for one revision and config.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Details {
    pub meshes: Vec<MeshRow>,
    pub hierarchy: Vec<Node>,
    pub unity_toggles: Vec<ToggleRow>,
    pub resonite_menu: Vec<Item>,
    /// Root bone and how many bones swing.
    pub chains: Vec<(String, usize)>,
    /// Material and its Resonite shader.
    pub shaders: Vec<(String, Shader)>,
    pub dependencies: Vec<Dependency>,
}

/// The label a menu shows for a toggle: its own, else (a slider without one) the key name.
fn label(t: &ToggleRef<'_>) -> String {
    match t {
        ToggleRef::Toggle(t) | ToggleRef::Cycler(t) | ToggleRef::Takeover(t) => t.label.clone(),
        ToggleRef::Slider { key, slider, .. } if slider.label.trim().is_empty() => {
            (*key).to_owned()
        }
        ToggleRef::Slider { slider, .. } => slider.label.clone(),
    }
}

/// The menu a toggle sits in: its own, else (a slider) the key's Blender section.
fn menu(t: &ToggleRef<'_>, derived: &DerivedData) -> String {
    let (menu, mesh, key) = match t {
        ToggleRef::Toggle(t) | ToggleRef::Cycler(t) | ToggleRef::Takeover(t) => (&t.menu, "", ""),
        ToggleRef::Slider {
            mesh, key, slider, ..
        } => (&slider.menu, *mesh, *key),
    };
    if !menu.trim().is_empty() {
        return menu.trim().to_owned();
    }
    derived
        .model
        .as_ref()
        .and_then(|m| m.meshes.iter().find(|x| x.name == mesh))
        .and_then(|m| m.shape_keys.iter().find(|k| k.name == key))
        .and_then(|k| k.section.clone())
        .unwrap_or_default()
}

/// The bones whose parent is `bone`, in armature order.
fn child_bones(derived: &DerivedData, bone: &str) -> Vec<String> {
    derived
        .model
        .as_ref()
        .and_then(|m| m.armature.as_ref())
        .map(|a| {
            a.bones
                .iter()
                .filter(|b| b.parent.as_deref() == Some(bone))
                .map(|b| b.name.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// The bones below `root` (itself included) that a chain moves: ignored bones and what is below them left out.
fn chain_bones(derived: &DerivedData, root: &str, ignored: &[String]) -> usize {
    let Some(arm) = derived.model.as_ref().and_then(|m| m.armature.as_ref()) else {
        return 0;
    };
    let mut children: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for b in &arm.bones {
        if let Some(p) = &b.parent {
            children.entry(p.as_str()).or_default().push(&b.name);
        }
    }
    if !arm.bones.iter().any(|b| b.name == root) {
        return 0;
    }
    let mut n = 0;
    let mut stack = vec![root];
    while let Some(b) = stack.pop() {
        if ignored.iter().any(|i| i == b) {
            continue;
        }
        n += 1;
        stack.extend(children.get(b).into_iter().flatten());
    }
    n
}

impl Details {
    pub fn new(derived: &DerivedData, config: &AvatarConfig) -> Self {
        let mut d = Self::default();
        let Some(model) = &derived.model else {
            return d;
        };
        let exported: BTreeMap<&str, (u32, u32)> = derived
            .exported_meshes
            .iter()
            .map(|m| (m.mesh.as_str(), (m.vertices, m.triangles)))
            .collect();
        for m in &model.meshes {
            let off = config.excluded_meshes.contains(&m.name);
            d.meshes.push(MeshRow {
                name: m.name.clone(),
                copy_of: None,
                vertices: m.vertices,
                triangles: m.triangles,
                exported: exported.get(m.name.as_str()).copied(),
                off,
            });
        }
        for c in &config.clones {
            let Some(src) = model.meshes.iter().find(|m| m.name == c.source) else {
                continue;
            };
            d.meshes.push(MeshRow {
                name: c.name.clone(),
                copy_of: Some(c.source.clone()),
                vertices: src.vertices,
                triangles: src.triangles,
                exported: exported.get(c.name.as_str()).copied(),
                off: config.excluded_meshes.contains(&c.source),
            });
        }

        if config.targets.has(Platform::Unity) {
            d.unity(derived, config);
        }
        if config.targets.has(Platform::Resonite) {
            let meshes = DerivedMeshes::new(config, derived, None);
            d.resonite_menu = toggles::resolve(config, derived, None, &meshes).0;
            d.resonite_menu.sort_by(|a, b| a.place.cmp(&b.place));
            d.chains = config
                .built_chains(derived)
                .into_iter()
                .flat_map(|c| {
                    // one chain per child of the root when the chain asks for it (task 076)
                    avipack_core::resonite::bones::chain_roots(c, |b| child_bones(derived, b))
                        .into_iter()
                        .map(|root| {
                            let n = chain_bones(derived, &root, &c.ignored_bones);
                            // the root stays put, the bones below it swing (a lone root swings itself)
                            (root, n.saturating_sub(1).max(n.min(1)))
                        })
                })
                .collect();
            let in_use = config.materials_in_use(model);
            d.shaders = model
                .materials
                .iter()
                .filter(|m| in_use.contains(&m.name))
                .map(|m| {
                    let s = config
                        .resonite
                        .material_shaders
                        .get(&m.name)
                        .copied()
                        .unwrap_or(config.resonite.shader);
                    (m.name.clone(), Shader::resonite(s))
                })
                .collect();
        }
        d
    }

    fn unity(&mut self, derived: &DerivedData, config: &AvatarConfig) {
        let model = derived.model.as_ref().expect("checked by the caller");
        let built = config.built_toggles(Platform::Unity);
        let places = avipack_core::menu::order::Places::of(config, derived);
        let mut in_menu = built.clone();
        in_menu.sort_by_key(|t| places.get(t));
        self.unity_toggles = in_menu
            .iter()
            .map(|t| {
                let menu = menu(t, derived);
                let label = label(t);
                ToggleRow {
                    path: if menu.is_empty() {
                        label
                    } else {
                        format!("{menu}/{label}")
                    },
                    slider: matches!(t, ToggleRef::Slider { .. }),
                    start: match t {
                        ToggleRef::Slider { slider, .. } => slider.default_value,
                        t => {
                            let on = config.starts_on(*t, None, Platform::Unity);
                            f32::from(u8::from(on.unwrap_or(false)))
                        }
                    },
                    cycler: match t {
                        ToggleRef::Cycler(c) => {
                            Some((c.options.len(), c.options[c.start()].name.clone()))
                        }
                        _ => None,
                    },
                }
            })
            .collect();
        // which toggles turn each mesh on or off
        let mut toggled: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for t in &built {
            if let ToggleRef::Toggle(tg) = t {
                for a in &tg.actions {
                    if let ToggleAction::Mesh { mesh, .. } = a {
                        toggled
                            .entry(mesh.as_str())
                            .or_default()
                            .push(tg.label.clone());
                    }
                }
            }
            if let ToggleRef::Cycler(tg) = t {
                let meshes: std::collections::BTreeSet<&str> = tg
                    .options
                    .iter()
                    .flat_map(|o| &o.actions)
                    .filter(|a| matches!(a, avipack_core::config::CyclerAction::Mesh { .. }))
                    .map(|a| a.mesh())
                    .collect();
                for mesh in meshes {
                    toggled.entry(mesh).or_default().push(tg.label.clone());
                }
            }
        }

        let root = avipack_core::unity::prefab::base_name(config);
        let mut nodes = vec![Node {
            depth: 0,
            name: root,
            notes: vec![Note::Root],
        }];
        if let Some(arm) = &model.armature {
            nodes.push(Node {
                depth: 1,
                name: arm.name.clone(),
                notes: vec![Note::Bones(arm.bones.len())],
            });
            let mut on_bones: BTreeMap<&str, Vec<Note>> = BTreeMap::new();
            for c in config.built_chains(derived) {
                on_bones
                    .entry(c.root_bone.as_str())
                    .or_default()
                    .push(Note::PhysBone {
                        bones: chain_bones(derived, &c.root_bone, &c.ignored_bones),
                    });
            }
            for c in &config.physbones.colliders {
                on_bones
                    .entry(c.bone.as_str())
                    .or_default()
                    .push(Note::Collider(c.name.clone()));
            }
            for (bone, notes) in on_bones {
                nodes.push(Node {
                    depth: 2,
                    name: bone.to_owned(),
                    notes,
                });
            }
        }
        let materials = |name: &str| {
            model
                .meshes
                .iter()
                .find(|m| m.name == name)
                .map(|m| m.material_slots.iter().flatten().cloned().collect())
                .unwrap_or_default()
        };
        for m in avipack_core::model::export::meshes_to_export(model, config) {
            let mut notes = vec![Note::Materials(materials(m))];
            if let Some(t) = toggled.get(m) {
                notes.push(Note::ToggledBy(t.clone()));
            }
            nodes.push(Node {
                depth: 1,
                name: m.to_owned(),
                notes,
            });
        }
        for c in &config.clones {
            if config.excluded_meshes.contains(&c.source)
                || !model.meshes.iter().any(|m| m.name == c.source)
            {
                continue;
            }
            let mut notes = vec![Note::Materials(materials(&c.source))];
            if let Some(t) = toggled.get(c.name.as_str()) {
                notes.push(Note::ToggledBy(t.clone()));
            }
            if !c.enabled {
                notes.push(Note::CopyOff);
            }
            nodes.push(Node {
                depth: 1,
                name: c.name.clone(),
                notes,
            });
        }
        if !built.is_empty() {
            nodes.push(Node {
                depth: 1,
                name: "Toggles".to_owned(),
                notes: vec![Note::Toggles(built.len())],
            });
        }
        self.hierarchy = nodes;

        let installed: Option<&[InstalledDependency]> = derived
            .unity_project
            .as_ref()
            .map(|p| p.dependencies.as_slice());
        self.dependencies = BUILT_AGAINST
            .iter()
            .map(|&(dep, version)| Dependency {
                dependency: dep,
                built_against: version,
                installed: installed.map(|all| {
                    let found = all.iter().find(|i| {
                        i.dependency == dep
                            || (dep == UnityDependency::PoiyomiToon
                                && i.dependency == UnityDependency::PoiyomiPro)
                    });
                    match found {
                        None => Installed::Missing,
                        Some(i) => {
                            let w = compare_dependencies(
                                std::slice::from_ref(i),
                                &[(i.dependency, version)],
                            );
                            let status = match w.first().map(|w| w.code.as_str()) {
                                Some("warn-unity-dependency-older") => "results-dep-older",
                                Some("warn-unity-dependency-newer") => "results-dep-newer",
                                Some("warn-unity-dependency-version-unknown") => {
                                    "results-dep-unknown"
                                }
                                _ => "results-dep-same",
                            };
                            Installed::Version {
                                version: i.version.clone().unwrap_or_else(|| "?".into()),
                                status,
                            }
                        }
                    }
                }),
            })
            .collect();
    }
}

/// Fluent key of a dependency's name.
fn dependency_key(d: UnityDependency) -> &'static str {
    match d {
        UnityDependency::VrchatAvatars => "dep-vrchat-avatars",
        UnityDependency::VrchatBase => "dep-vrchat-base",
        UnityDependency::Vrcfury => "dep-vrcfury",
        UnityDependency::PoiyomiToon => "dep-poiyomi-toon",
        UnityDependency::PoiyomiPro => "dep-poiyomi-pro",
        UnityDependency::Unknown => "dep-unknown",
    }
}

/// Where to get a dependency.
fn dependency_url(d: UnityDependency) -> &'static str {
    match d {
        UnityDependency::VrchatAvatars | UnityDependency::VrchatBase => {
            "https://vrchat.com/home/download"
        }
        UnityDependency::Vrcfury => "https://vrcfury.com/download",
        UnityDependency::PoiyomiToon | UnityDependency::PoiyomiPro => {
            "https://poiyomi.com/download"
        }
        UnityDependency::Unknown => "",
    }
}

fn args1(k: &'static str, v: String) -> FluentArgs<'static> {
    let mut a = FluentArgs::new();
    a.set(k, v);
    a
}

fn args_n(k: &'static str, n: usize) -> FluentArgs<'static> {
    let mut a = FluentArgs::new();
    a.set(k, n);
    a
}

/// The meshes as read and as the last build exported them.
pub fn meshes_box(ui: &mut egui::Ui, state: &AppState, p: &Palette, d: &Details, version: u64) {
    let tr = |k: &str| state.i18n.tr(k);
    let m = theme::metrics(ui.ctx());
    let built = d.meshes.iter().any(|r| r.exported.is_some());
    // Meshes that are Off aren't in the avatar: folded away under the table (closed at first, not saved).
    let off = d.meshes.iter().filter(|r| r.off).count();
    let open_id = egui::Id::unique("results-meshes-off-open");
    let open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    Section::new(tr("results-meshes"))
        .icon(crate::widgets::Icon::Mesh)
        .tip(tr("results-meshes-hint"))
        .show(ui, |ui| {
            let counts = |v: u32, t: u32| {
                state.i18n.tr_args("results-counts", &{
                    let mut a = FluentArgs::new();
                    a.set("vertices", grouped(v));
                    a.set("triangles", grouped(t));
                    a
                })
            };
            let rows = |ui: &mut egui::Ui, id: &str, off: bool| {
                egui::Grid::new(id).spacing(m.grid_spacing).show(ui, |ui| {
                    if !off {
                        ui.label(RichText::new(tr("results-mesh")).color(p.muted));
                        ui.label(RichText::new(tr("results-original")).color(p.muted));
                        ui.label(RichText::new(tr("results-exported")).color(p.muted));
                        ui.end_row();
                    }
                    let shown = d.meshes.iter().filter(|r| r.off == off);
                    let mut rows =
                        Rows::grid(ui, ("mesh-rows", off), version, shown.clone().count(), 3);
                    for r in shown {
                        rows.row(ui, &r.name, |ui| {
                            let name = match &r.copy_of {
                                Some(src) => format!(
                                    "{} · {}",
                                    r.name,
                                    state
                                        .i18n
                                        .tr_args("results-copy-of", &args1("mesh", src.clone()))
                                ),
                                None => r.name.clone(),
                            };
                            if r.off {
                                ui.label(widgets::struck(name, p));
                            } else {
                                ui.label(name);
                            }
                            ui.label(counts(r.vertices, r.triangles));
                            match r.exported {
                                Some((v, t)) => {
                                    ui.label(counts(v, t));
                                }
                                None if r.off => {
                                    ui.label(RichText::new(tr("results-off")).color(p.disabled));
                                }
                                None => {
                                    ui.label(RichText::new(tr("results-not-built")).color(p.muted));
                                }
                            }
                        });
                    }
                    rows.end(ui);
                });
            };
            rows(ui, "results-meshes", false);
            if off > 0 {
                let label = state
                    .i18n
                    .tr_args("results-meshes-off", &args_n("count", off));
                let r = ui
                    .horizontal(|ui| {
                        let c = widgets::chevron(ui, open, &label);
                        let t = ui.add(
                            egui::Label::new(RichText::new(&label).color(p.muted))
                                .sense(egui::Sense::click()),
                        );
                        c.clicked() || t.clicked()
                    })
                    .inner;
                if r {
                    ui.data_mut(|d| d.insert_temp(open_id, !open));
                }
                if open {
                    rows(ui, "results-meshes-off", true);
                }
            }
            if !built {
                ui.label(RichText::new(tr("results-not-built-hint")).color(p.muted));
            }
        });
}

/// What the Unity package's prefab holds, its toggles, and the packages it is built against.
pub fn unity_box(ui: &mut egui::Ui, state: &AppState, p: &Palette, d: &Details, version: u64) {
    let tr = |k: &str| state.i18n.tr(k);
    let m = theme::metrics(ui.ctx());
    Section::new(tr("results-unity"))
        .icon(crate::widgets::Icon::Package)
        .tip(tr("results-unity-hint"))
        .show(ui, |ui| {
            widgets::heading(ui, tr("results-hierarchy"));
            let mut rows = Rows::new(ui, "hierarchy", version, d.hierarchy.len());
            for (i, n) in d.hierarchy.iter().enumerate() {
                rows.row(ui, i, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(n.depth as f32 * m.section_gap * 1.5);
                        ui.label(RichText::new(&n.name).strong());
                        for note in &n.notes {
                            if let Some(t) = note_text(state, note) {
                                ui.label(RichText::new(t).color(p.muted));
                            }
                        }
                    });
                });
            }
            rows.end(ui);
            widgets::half_gap(ui);
            widgets::heading(ui, tr("results-toggles"));
            if d.unity_toggles.is_empty() {
                ui.label(RichText::new(tr("results-no-toggles")).color(p.muted));
            }
            egui::Grid::new("results-unity-toggles")
                .spacing(m.grid_spacing)
                .show(ui, |ui| {
                    let mut rows = Rows::grid(ui, "toggle-rows", version, d.unity_toggles.len(), 2);
                    for (i, t) in d.unity_toggles.iter().enumerate() {
                        rows.row(ui, i, |ui| {
                            ui.label(&t.path);
                            let text = match &t.cycler {
                                Some((count, option)) => cycler_text(state, *count, option),
                                None => start_text(state, t.slider, t.start),
                            };
                            ui.label(RichText::new(text).color(p.muted));
                        });
                    }
                    rows.end(ui);
                });
        });
}

/// "cycler, n options, starts at <option>".
fn cycler_text(state: &AppState, count: usize, option: &str) -> String {
    let mut a = FluentArgs::new();
    a.set("count", count);
    a.set("option", option.to_owned());
    state.i18n.tr_args("results-cycler", &a)
}

fn start_text(state: &AppState, slider: bool, start: f32) -> String {
    if slider {
        state.i18n.tr_args(
            "results-slider-start",
            &args1("value", format!("{start:.2}")),
        )
    } else if start > 0.5 {
        state.i18n.tr("results-starts-on")
    } else {
        state.i18n.tr("results-starts-off")
    }
}

fn note_text(state: &AppState, note: &Note) -> Option<String> {
    let i = &state.i18n;
    Some(match note {
        Note::Root => i.tr("results-root"),
        Note::Toggles(n) => i.tr_args("results-toggle-objects", &args_n("toggles", *n)),
        Note::Bones(n) => i.tr_args("results-bones", &args_n("count", *n)),
        Note::PhysBone { bones } => i.tr_args("results-physbone", &args_n("count", *bones)),
        Note::Collider(name) => i.tr_args("results-collider", &args1("name", name.clone())),
        Note::Materials(m) if m.is_empty() => return None,
        Note::Materials(m) => m.join(", "),
        Note::ToggledBy(t) => i.tr_args("results-toggled-by", &args1("toggles", t.join(", "))),
        Note::CopyOff => i.tr("results-copy-off"),
    })
}

/// The base package's context menu, dynamic bones and shaders.
pub fn resonite_box(ui: &mut egui::Ui, state: &AppState, p: &Palette, d: &Details, version: u64) {
    let tr = |k: &str| state.i18n.tr(k);
    let m = theme::metrics(ui.ctx());
    Section::new(tr("results-resonite"))
        .icon(crate::widgets::Icon::Package)
        .tip(tr("results-resonite-hint"))
        .show(ui, |ui| {
            widgets::heading(ui, tr("results-menu"));
            if d.resonite_menu.is_empty() {
                ui.label(RichText::new(tr("results-no-toggles")).color(p.muted));
            }
            egui::Grid::new("results-resonite-menu")
                .spacing(m.grid_spacing)
                .show(ui, |ui| {
                    let mut rows = Rows::grid(ui, "menu-rows", version, d.resonite_menu.len(), 2);
                    for (i, it) in d.resonite_menu.iter().enumerate() {
                        rows.row(ui, i, |ui| {
                            let mut path = it.menu.clone();
                            path.push(it.label.clone());
                            ui.label(path.join(" › "));
                            let mut text = match &it.kind {
                                ItemKind::Toggle { start } | ItemKind::Takeover { start, .. } => {
                                    start_text(state, false, f32::from(u8::from(*start)))
                                }
                                ItemKind::Slider { start, .. } => start_text(state, true, *start),
                                ItemKind::Cycler { start, options } => cycler_text(
                                    state,
                                    options.len(),
                                    options.get(*start).map_or("", String::as_str),
                                ),
                            };
                            if let ItemKind::Slider { step, .. } = it.kind {
                                text = format!(
                                    "{text} · {}",
                                    state.i18n.tr_args(
                                        "results-step",
                                        &args1("step", format!("{step:.2}"))
                                    )
                                );
                            }
                            if !it.groups.is_empty() {
                                text = format!(
                                    "{text} · {}",
                                    state.i18n.tr_args(
                                        "results-group",
                                        &args1("group", it.groups.join(", "))
                                    )
                                );
                            }
                            ui.label(RichText::new(text).color(p.muted));
                        });
                    }
                    rows.end(ui);
                });
            widgets::half_gap(ui);
            widgets::heading(ui, tr("results-dynamic-bones"));
            if d.chains.is_empty() {
                ui.label(RichText::new(tr("results-no-chains")).color(p.muted));
            }
            let mut rows = Rows::new(ui, "chains", version, d.chains.len());
            for (i, (bone, n)) in d.chains.iter().enumerate() {
                rows.row(ui, i, |ui| {
                    let mut a = FluentArgs::new();
                    a.set("bone", bone.clone());
                    a.set("count", *n);
                    ui.label(state.i18n.tr_args("results-chain", &a));
                });
            }
            rows.end(ui);
            widgets::half_gap(ui);
            widgets::heading(ui, tr("results-shaders"));
            egui::Grid::new("results-shaders")
                .spacing(m.grid_spacing)
                .show(ui, |ui| {
                    let mut rows = Rows::grid(ui, "shader-rows", version, d.shaders.len(), 2);
                    for (mat, shader) in &d.shaders {
                        rows.row(ui, mat, |ui| {
                            ui.label(mat);
                            ui.label(
                                RichText::new(tr(super::validation::shader_key(*shader)))
                                    .color(p.muted),
                            );
                        });
                    }
                    rows.end(ui);
                });
        });
}

/// The packages the Unity output is built against, what the Unity project has, and where to get them.
pub fn dependencies_box(ui: &mut egui::Ui, state: &AppState, p: &Palette, d: &Details) {
    let tr = |k: &str| state.i18n.tr(k);
    let m = theme::metrics(ui.ctx());
    Section::new(tr("results-dependencies"))
        .icon(crate::widgets::Icon::Package)
        .tip(tr("results-dependencies-hint"))
        .show(ui, |ui| {
            egui::Grid::new("results-dependencies")
                .spacing(m.grid_spacing)
                .show(ui, |ui| {
                    ui.label(RichText::new(tr("results-dep-name")).color(p.muted));
                    ui.label(RichText::new(tr("results-dep-built-against")).color(p.muted));
                    ui.label(RichText::new(tr("results-dep-installed")).color(p.muted));
                    ui.label(RichText::new(tr("results-dep-get")).color(p.muted));
                    ui.end_row();
                    for dep in &d.dependencies {
                        ui.label(tr(dependency_key(dep.dependency)));
                        ui.label(dep.built_against);
                        match &dep.installed {
                            None => {
                                ui.label(
                                    RichText::new(tr("results-dep-no-project")).color(p.muted),
                                );
                            }
                            Some(Installed::Missing) => {
                                ui.label(RichText::new(tr("results-dep-missing")).color(p.warning));
                            }
                            Some(Installed::Version { version, status }) => {
                                let color = match *status {
                                    "results-dep-older" => p.warning,
                                    "results-dep-same" => p.success,
                                    _ => p.muted,
                                };
                                ui.label(
                                    RichText::new(format!("{version} · {}", tr(status)))
                                        .color(color),
                                );
                            }
                        }
                        let url = dependency_url(dep.dependency);
                        ui.hyperlink_to(url.trim_start_matches("https://"), url);
                        ui.end_row();
                    }
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_translated() {
        let i18n = avipack_i18n::Localizer::new("en");
        for d in [
            UnityDependency::VrchatAvatars,
            UnityDependency::VrchatBase,
            UnityDependency::Vrcfury,
            UnityDependency::PoiyomiToon,
            UnityDependency::PoiyomiPro,
            UnityDependency::Unknown,
        ] {
            assert!(i18n.has(dependency_key(d)), "{}", dependency_key(d));
        }
        for k in [
            "results-dep-older",
            "results-dep-newer",
            "results-dep-unknown",
            "results-dep-same",
        ] {
            assert!(i18n.has(k), "{k}");
        }
    }

    #[test]
    fn details_of_the_sample() {
        let derived = crate::derive::sample_derived();
        let config = avipack_core::rules::defaults("Sample", &derived).config;
        let d = Details::new(&derived, &config);
        let model = derived.model.as_ref().unwrap();
        assert_eq!(d.meshes.len(), model.meshes.len() + config.clones.len());
        assert!(d.meshes.iter().all(|m| m.exported.is_none()));
        assert_eq!(d.hierarchy[0].depth, 0);
        assert_eq!(d.dependencies.len(), BUILT_AGAINST.len());
        // no Unity project: nothing installed to compare with
        assert!(d.dependencies.iter().all(|x| x.installed.is_none()));
    }
}
