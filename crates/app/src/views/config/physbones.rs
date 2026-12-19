//! PhysBone chains and colliders (doc/config.md, physbones; doc/mapping.md for Resonite), as a list and the
//! picked chain or collider. A chain shows where its root bone sits (the path down from the top bone, its parent
//! highlighted), its Type (picking one sets the movement values to that type's defaults) and Detect, which puts the
//! type and every value back to the app's guess. Editing a chain marks it as the user's (`origin: user`). Both
//! lists can be put in the user's order (display only: `listOrder`, doc/config.md).
//! A row's right-click menu (also the menu key / Shift+F10) and the keys (while no text field has the keyboard)
//! copy and paste settings, duplicate and delete the chain or collider; Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y undo and redo
//! what was changed here (task 077, [`list_edit`], shared with the toggles tree).
//! A preview of the picked chain or collider sits in a column on the right of a wide page, under the content on a
//! narrow one (task 081, [`physbone_preview`]).

use std::collections::{BTreeSet, HashMap};

use avipack_core::config::{
    AvatarConfig, ChainKind, ChainOrigin, ColliderShape, ColliderSphere, CurveKey, DynamicBoneBone,
    DynamicBoneSettings, ListOrder, PbCurve, PbCurveField, PbCurves, PbImmobile, PbIntegration,
    PbLimit, PbMultiChild, PhysBoneChain, PhysBoneCollider, PhysBoneSettings,
};
use avipack_core::resonite::bones as bones_map;
use avipack_core::rules;
use eframe::egui::{self, RichText};

use super::labels::{self, CHAIN_KINDS};
use super::list_edit::{self, History};
use super::material_preview::under_table_size;
use super::physbone_preview::{self, Subject};
use super::{
    Ctx, Side, can_move, error_line, list_row, menu_tree, move_buttons, name_dropdown, seg_choice,
    split, unique_name,
};
use crate::views::wire_view;
use crate::widgets::{self, Icon, Section, Slider};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Sphere,
    Capsule,
    Plane,
}

const SHAPES: [(Shape, &str); 3] = [
    (Shape::Sphere, "collider-sphere"),
    (Shape::Capsule, "collider-capsule"),
    (Shape::Plane, "collider-plane"),
];

fn shape_of(s: &ColliderShape) -> Shape {
    match s {
        ColliderShape::Sphere { .. } => Shape::Sphere,
        ColliderShape::Capsule { .. } => Shape::Capsule,
        ColliderShape::Plane => Shape::Plane,
    }
}

/// How many left-out bone checkboxes show before "more".
const BONES_SHOWN: usize = 6;

/// What the list has picked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Picked {
    #[default]
    None,
    Chain(usize),
    Collider(usize),
}

/// The app's guess for a chain: its type, values and where it came from.
type Guess = (ChainKind, PhysBoneSettings, ChainOrigin);

#[derive(Default)]
pub struct State {
    picked: Picked,
    /// Root bone -> guess, from the default rules, for the revision it was made for.
    guesses: Option<(u64, HashMap<String, Guess>)>,
    /// Chains whose full bone list is open.
    all_bones: bool,
    /// What Copy settings took (kept in this part only).
    clip: Option<Clip>,
    /// The edit history of this part.
    history: History,
    preview: physbone_preview::Preview,
    /// A type picked on a Custom chain (chain index, type): the question which platform's values it replaces.
    pending_preset: Option<(usize, ChainKind)>,
}

/// Settings copied from a chain or a collider: the whole entry, so fields added later come along.
#[derive(Clone, Debug)]
enum Clip {
    Chain(Box<PhysBoneChain>),
    Collider(PhysBoneCollider),
}

/// A change to the lists, made after drawing; each on the entry it names.
#[derive(Clone, Copy, Debug)]
enum Act {
    Copy(Picked),
    Paste(Picked),
    Duplicate(Picked),
    Delete(Picked),
    Undo,
    Redo,
}

impl State {
    /// The guess for a root bone: the default rules' chain on it (Unity project or bone name), else the type its
    /// name suggests with that type's values.
    fn guess(&mut self, c: &Ctx, root: &str) -> Guess {
        if self.guesses.as_ref().is_none_or(|(r, _)| *r != c.revision) {
            let map = c
                .derived
                .map(|d| {
                    rules::defaults(&c.project_name, d)
                        .config
                        .physbones
                        .chains
                        .into_iter()
                        .map(|ch| (ch.root_bone.clone(), (ch.kind, ch.settings, ch.origin)))
                        .collect()
                })
                .unwrap_or_default();
            self.guesses = Some((c.revision, map));
        }
        let map = &self.guesses.as_ref().expect("filled above").1;
        map.get(root).cloned().unwrap_or_else(|| {
            let kind = rules::chain_kind(root).unwrap_or(ChainKind::Custom);
            (kind, rules::preset(kind), ChainOrigin::Guessed)
        })
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
        let wanted = c.model().and_then(|m| m.armature.as_ref()).is_some();
        let cell = std::cell::RefCell::new(config);
        wire_view::with_column(
            ui,
            c.metrics.section_gap,
            wanted,
            self,
            |s, ui, under| {
                let mut config = cell.borrow_mut();
                s.content(ui, c, &mut config);
                if under {
                    c.gap(ui);
                    let size = under_table_size(ui, c);
                    s.preview_ui(ui, c, &config, size);
                }
            },
            |s, ui, outer| s.preview_ui(ui, c, &cell.borrow(), outer),
        );
    }

    /// The preview of the picked chain or collider, in a box of `outer` size; nothing while none is picked.
    fn preview_ui(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &AvatarConfig, outer: egui::Vec2) {
        let pb = &config.physbones;
        let subject = match self.picked {
            Picked::Chain(i) if i < pb.chains.len() => {
                let ch = &pb.chains[i];
                let bones = chain_bones(c, &ch.root_bone, &ch.ignored_bones);
                Subject {
                    name: ch.root_bone.clone(),
                    key: format!("chain {i}"),
                    depths: depth_groups(c, &ch.root_bone, &bones),
                    bones,
                    colliders: ch
                        .colliders
                        .iter()
                        .filter_map(|n| pb.colliders.iter().find(|k| &k.name == n))
                        .collect(),
                    chain: Some(ch),
                }
            }
            Picked::Collider(i) if i < pb.colliders.len() => {
                let k = &pb.colliders[i];
                Subject {
                    name: k.name.clone(),
                    key: format!("collider {i}"),
                    bones: BTreeSet::from([k.bone.clone()]),
                    colliders: vec![k],
                    chain: None,
                    depths: Vec::new(),
                }
            }
            _ => Subject {
                name: c.tr("physbone-preview-all"),
                key: "all".into(),
                bones: BTreeSet::new(),
                colliders: Vec::new(),
                chain: None,
                depths: Vec::new(),
            },
        };
        self.preview.ui(ui, c, &subject, outer);
    }

    /// The lines the preview draws now (bones, highlighted, colliders), for the tests.
    #[cfg(test)]
    pub fn preview_edges(&self) -> [usize; 3] {
        self.preview.edges()
    }

    #[cfg(test)]
    pub fn preview_weights(&self) -> Vec<usize> {
        self.preview.weighted_edges()
    }

    #[cfg(test)]
    pub fn preview_simulated(&self) -> Option<Vec<[f32; 3]>> {
        self.preview.simulated()
    }

    #[cfg(test)]
    pub fn preview_first_point(&self) -> Option<[f32; 3]> {
        self.preview.first_point()
    }

    /// The lists and the picked chain or collider.
    fn content(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
        // Changed elsewhere: the history no longer fits it.
        self.history.begin(config);
        let bones = c.bone_names();
        if bones.is_empty() {
            c.muted(ui, c.tr("config-no-bones"));
            c.gap(ui);
        }
        // Chains that only move meshes that are Off are hidden, their settings kept (task 072).
        let chain_off: Vec<bool> = config
            .physbones
            .chains
            .iter()
            .map(|ch| c.chain_off(&ch.root_bone))
            .collect();
        let pb = &mut config.physbones;
        let order = &mut config.list_order;
        match self.picked {
            Picked::Chain(i) if i >= pb.chains.len() || chain_off[i] => self.picked = Picked::None,
            Picked::Collider(i) if i >= pb.colliders.len() => self.picked = Picked::None,
            _ => {}
        }
        // Both lists in the user's order (display only, doc/config.md, list order).
        let mut chain_order = ListOrder::resolve(&order.chains, pb.chains.len());
        chain_order.retain(|i| !chain_off[*i]);
        let collider_order = ListOrder::resolve(&order.colliders, pb.colliders.len());
        if self.picked == Picked::None {
            if let Some(&i) = chain_order.first() {
                self.picked = Picked::Chain(i);
            } else if let Some(&i) = collider_order.first() {
                self.picked = Picked::Collider(i);
            }
        }
        let mut pick = None;
        let (mut add_chain, mut add_collider) = (false, false);
        let mut move_down = None;
        let mut acts = Vec::new();
        let picked = self.picked;
        let both = c.unity() && c.resonite();
        split(ui, c, |ui, side| match side {
            Side::List => {
                // A row's click and right-click pick it; its menu acts on it.
                let mut row_events = |ui: &egui::Ui, r: &egui::Response, row: Picked| {
                    let mut chosen = None;
                    let by_key = list_edit::row_menu(ui, r, picked == row, |menu| {
                        chosen = row_menu(menu, c, self.clip.as_ref(), row);
                    });
                    if r.clicked() || r.secondary_clicked() || by_key {
                        pick = Some(row);
                    }
                    acts.extend(chosen);
                };
                for &i in &chain_order {
                    let ch = &pb.chains[i];
                    let mut note = parent_of(c, &ch.root_bone)
                        .map(|p| c.tr_args("config-chain-under", &[("bone", p)]))
                        .unwrap_or_default();
                    // overridden for Resonite while VRChat is the default (task 110)
                    if both && ch.dynamic_bone_used().is_some() {
                        note = format!("{note} · {}", c.tr("config-override-mark"));
                    }
                    let name = if ch.root_bone.is_empty() {
                        c.tr("config-choose")
                    } else {
                        ch.root_bone.clone()
                    };
                    let r = list_row(ui, ("chain", i), &name, &note, picked == Picked::Chain(i));
                    row_events(ui, &r, Picked::Chain(i));
                }
                c.hidden_note(ui, chain_off.iter().filter(|o| **o).count());
                add_chain =
                    widgets::link(ui, !bones.is_empty(), c.tr("config-chain-add")).clicked();
                widgets::rule(ui);
                for &i in &collider_order {
                    let k = &pb.colliders[i];
                    let text = c.tr_args("config-collider-item", &[("name", k.name.clone())]);
                    let mut note = if c.unity() {
                        c.tr(SHAPES[shape_of(&k.shape) as usize].1)
                    } else {
                        String::new()
                    };
                    if both && k.spheres_used().is_some() {
                        note = format!("{note} · {}", c.tr("config-override-mark"));
                    }
                    let r = list_row(
                        ui,
                        ("collider", i),
                        &text,
                        &note,
                        picked == Picked::Collider(i),
                    );
                    row_events(ui, &r, Picked::Collider(i));
                }
                add_collider =
                    widgets::link(ui, !bones.is_empty(), c.tr("config-collider-add")).clicked();
                widgets::rule(ui);
                let movable = match picked {
                    Picked::Chain(i) => can_move(&chain_order, Some(i)),
                    Picked::Collider(i) => can_move(&collider_order, Some(i)),
                    Picked::None => (false, false),
                };
                move_down = move_buttons(ui, c, movable);
            }
            Side::Detail => match picked {
                Picked::None => {
                    c.muted(ui, c.tr("config-physbones-none"));
                }
                Picked::Chain(i) => {
                    let names: Vec<String> = pb.colliders.iter().map(|k| k.name.clone()).collect();
                    let chain = &mut pb.chains[i];
                    let guess = self.guess(c, &chain.root_bone);
                    if self.chain_ui(ui, c, i, chain, &bones, &names, guess) {
                        acts.push(Act::Delete(picked));
                    }
                }
                Picked::Collider(i) => {
                    if collider_ui(ui, c, pb, i, &bones) {
                        acts.push(Act::Delete(picked));
                    }
                }
            },
        });
        if let Some(down) = move_down {
            match picked {
                Picked::Chain(i) => {
                    shift_past_hidden(&mut order.chains, pb.chains.len(), i, down, |n| {
                        chain_off[n]
                    });
                }
                Picked::Collider(i) => {
                    ListOrder::shift(&mut order.colliders, pb.colliders.len(), i, down);
                }
                Picked::None => {}
            }
        }
        if let Some(p) = pick {
            self.picked = p;
            self.all_bones = false;
        }
        if add_chain {
            pb.chains.push(PhysBoneChain {
                root_bone: String::new(),
                ignored_bones: Vec::new(),
                kind: ChainKind::Custom,
                origin: ChainOrigin::User,
                settings: rules::preset(ChainKind::Custom),
                colliders: Vec::new(),
                resonite_per_child: false,
                dynamic_bone: None,
                dynamic_bone_off: false,
            });
            self.picked = Picked::Chain(pb.chains.len() - 1);
        }
        if add_collider {
            let name = unique_name(&c.tr("config-collider-default-name"), |n| {
                pb.colliders.iter().any(|k| k.name == n)
            });
            pb.colliders.push(PhysBoneCollider {
                name,
                bone: String::new(),
                shape: ColliderShape::Sphere { radius: 0.05 },
                offset: [0.0; 3],
                resonite_spheres: None,
                resonite_spheres_off: false,
            });
            self.picked = Picked::Collider(pb.colliders.len() - 1);
        }
        // The keys act on the picked entry, as its menu does.
        let keys = list_edit::read_keys(ui);
        let target = self.picked;
        for (pressed, act) in [
            (keys.copy, Act::Copy(target)),
            (keys.paste.is_some(), Act::Paste(target)),
            (keys.duplicate, Act::Duplicate(target)),
            (keys.delete, Act::Delete(target)),
            (keys.undo, Act::Undo),
            (keys.redo, Act::Redo),
        ] {
            if pressed {
                acts.push(act);
            }
        }
        self.preset_ui(ui, c, &mut config.physbones.chains);
        let mut restored = false;
        for act in acts {
            restored |= matches!(act, Act::Undo | Act::Redo);
            self.apply(act, config, &chain_order, &collider_order);
        }
        self.history.record(ui, config, restored);
    }

    /// Makes one change. `chains` and `colliders` are the lists as shown, for picking a neighbour of a deleted entry.
    fn apply(
        &mut self,
        act: Act,
        config: &mut AvatarConfig,
        chains: &[usize],
        colliders: &[usize],
    ) {
        let pb = &mut config.physbones;
        let order = &mut config.list_order;
        match act {
            Act::Copy(Picked::Chain(i)) => {
                self.clip = Some(Clip::Chain(Box::new(pb.chains[i].clone())))
            }
            Act::Copy(Picked::Collider(i)) => {
                self.clip = Some(Clip::Collider(pb.colliders[i].clone()));
            }
            // The copied settings; the chain keeps its root bone, the bones left out under it and its colliders.
            Act::Paste(Picked::Chain(i)) => {
                if let Some(Clip::Chain(from)) = &self.clip {
                    let chain = &mut pb.chains[i];
                    *chain = PhysBoneChain {
                        root_bone: std::mem::take(&mut chain.root_bone),
                        ignored_bones: std::mem::take(&mut chain.ignored_bones),
                        colliders: std::mem::take(&mut chain.colliders),
                        origin: ChainOrigin::User,
                        ..(**from).clone()
                    };
                }
            }
            // The copied shape and offset; the collider keeps its name and bone.
            Act::Paste(Picked::Collider(i)) => {
                if let Some(Clip::Collider(from)) = &self.clip {
                    let collider = &mut pb.colliders[i];
                    *collider = PhysBoneCollider {
                        name: std::mem::take(&mut collider.name),
                        bone: std::mem::take(&mut collider.bone),
                        ..from.clone()
                    };
                }
            }
            Act::Duplicate(Picked::Chain(i)) => {
                let copy = PhysBoneChain {
                    origin: ChainOrigin::User,
                    ..pb.chains[i].clone()
                };
                pb.chains.push(copy);
                let n = pb.chains.len() - 1;
                ListOrder::place_after(&mut order.chains, n + 1, n, Some(i));
                self.picked = Picked::Chain(n);
            }
            Act::Duplicate(Picked::Collider(i)) => {
                let name = menu_tree::copy_name(&pb.colliders[i].name, |n| {
                    pb.colliders.iter().any(|k| k.name == n)
                });
                let copy = PhysBoneCollider {
                    name,
                    ..pb.colliders[i].clone()
                };
                pb.colliders.push(copy);
                let n = pb.colliders.len() - 1;
                ListOrder::place_after(&mut order.colliders, n + 1, n, Some(i));
                self.picked = Picked::Collider(n);
            }
            Act::Delete(Picked::Chain(i)) => {
                pb.chains.remove(i);
                ListOrder::removed(&mut order.chains, i);
                self.picked = neighbour(chains, i).map_or(Picked::None, Picked::Chain);
            }
            Act::Delete(Picked::Collider(i)) => {
                let gone = pb.colliders.remove(i).name;
                ListOrder::removed(&mut order.colliders, i);
                for chain in &mut pb.chains {
                    chain.colliders.retain(|n| *n != gone);
                }
                self.picked = neighbour(colliders, i).map_or(Picked::None, Picked::Collider);
            }
            Act::Undo => {
                self.history.undo(config);
            }
            Act::Redo => {
                self.history.redo(config);
            }
            Act::Copy(Picked::None)
            | Act::Paste(Picked::None)
            | Act::Duplicate(Picked::None)
            | Act::Delete(Picked::None) => {}
        }
    }

    /// One chain (task 110): what both platforms share on top (root, type, bones left out, colliders), then the
    /// default system's own settings: VRChat's PhysBone while VRChat is a target, else Resonite's Dynamic Bone.
    /// With both targets a closed "Dynamic Bone override" follows, opened by its checkbox. Changing a value makes
    /// the type Custom; picking a type on a Custom chain asks which platform's values it replaces
    /// ([`State::preset_ui`]). Returns true when the chain is to be deleted.
    #[allow(clippy::too_many_arguments)]
    fn chain_ui(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        index: usize,
        chain: &mut PhysBoneChain,
        bones: &[String],
        colliders: &[String],
        guess: Guess,
    ) -> bool {
        let before = chain.clone();
        // a preset, Detect or a new root set the values: the type is not made Custom by it
        let mut set_by_type = false;
        let mut detected = false;
        let mut override_toggled = false;
        let title = if chain.root_bone.is_empty() {
            c.tr("config-chain-new")
        } else {
            chain.root_bone.clone()
        };
        let below = bones_below(c, &chain.root_bone);
        let mut show_all = self.all_bones;
        let all_bones = &mut show_all;
        let mut ask = None;
        let mut root_changed = false;
        let delete = Section::new(title)
            .icon(crate::widgets::Icon::Bone)
            .note(RichText::new(c.tr(labels::origin(chain.origin))).color(c.palette.muted))
            .action(c.tr("config-delete"))
            .show(ui, |ui| {
                egui::Grid::new("chain")
                    .spacing(c.metrics.grid_spacing)
                    .show(ui, |ui| {
                        c.label(ui, "config-chain-root");
                        ui.vertical(|ui| {
                            if name_dropdown(ui, c, "root", &mut chain.root_bone, bones, 220.0) {
                                chain.ignored_bones.clear();
                                root_changed = true;
                            }
                            if chain.root_bone.is_empty() {
                                error_line(ui, c, "config-chain-no-root");
                            }
                        });
                        ui.end_row();
                        if !chain.root_bone.is_empty() {
                            c.label(ui, "config-chain-sits-under");
                            bone_path(ui, c, &chain.root_bone);
                            ui.end_row();
                        }
                        c.label(ui, "config-chain-type");
                        ui.horizontal(|ui| {
                            let mut kind = chain.kind;
                            if seg_choice(ui, c, &mut kind, &CHAIN_KINDS) {
                                if kind == ChainKind::Custom {
                                    chain.kind = kind;
                                } else if chain.kind == ChainKind::Custom {
                                    // own values: ask which platform's the preset replaces
                                    ask = Some(kind);
                                } else {
                                    apply_preset(c, chain, kind, Replace::Both);
                                    set_by_type = true;
                                }
                            }
                            let same = chain.kind == guess.0
                                && chain.settings == guess.1
                                && chain.dynamic_bone_used().is_none();
                            if widgets::button_enabled(ui, !same, c.tr("config-chain-detect"))
                                .clicked()
                            {
                                chain.kind = guess.0;
                                chain.settings = guess.1.clone();
                                // the override is switched off, its values kept
                                chain.dynamic_bone_off = true;
                                detected = true;
                            }
                            widgets::tip(ui, c.tr("config-chain-detect-hint"));
                        });
                        ui.end_row();
                        // Bones left out (those under the root) and the colliders: both platforms use them.
                        let l = c.label(ui, "config-chain-left-out");
                        ui.vertical(|ui| {
                            if below.is_empty() {
                                c.muted(ui, c.tr("config-chain-leaf"));
                            }
                            let shown = if *all_bones { below.len() } else { BONES_SHOWN };
                            ui.horizontal_wrapped(|ui| {
                                for b in below.iter().take(shown) {
                                    let mut out = chain.ignored_bones.contains(b);
                                    if widgets::checkbox(ui, &mut out, b).changed() {
                                        if out {
                                            chain.ignored_bones.push(b.clone());
                                        } else {
                                            chain.ignored_bones.retain(|x| x != b);
                                        }
                                    }
                                }
                                widgets::tip(ui, c.tr("config-chain-ignore-hint"));
                            });
                            if below.len() > shown
                                && widgets::ghost(
                                    ui,
                                    c.tr_args(
                                        "config-chain-more",
                                        &[("count", (below.len() - shown).to_string())],
                                    ),
                                )
                                .clicked()
                            {
                                *all_bones = true;
                            }
                        })
                        .response
                        .labelled_by(l.id);
                        ui.end_row();
                        c.label(ui, "config-chain-colliders");
                        ui.horizontal_wrapped(|ui| {
                            if colliders.is_empty() {
                                c.muted(ui, c.tr("config-chain-no-colliders"));
                            }
                            for name in colliders {
                                let mut on = chain.colliders.contains(name);
                                if widgets::checkbox(ui, &mut on, name).changed() {
                                    if on {
                                        chain.colliders.push(name.clone());
                                    } else {
                                        chain.colliders.retain(|x| x != name);
                                    }
                                }
                            }
                        });
                        ui.end_row();
                        // Resonite only: one dynamic bone chain per child of the root (VRChat unchanged).
                        if c.resonite() {
                            c.label(ui, "config-chain-resonite");
                            ui.horizontal(|ui| {
                                widgets::checkbox(
                                    ui,
                                    &mut chain.resonite_per_child,
                                    c.tr("config-chain-per-child"),
                                );
                                widgets::tip(ui, c.tr("config-chain-per-child-hint"));
                            });
                            ui.end_row();
                        }
                    });
            })
            .action_clicked;
        self.all_bones = show_all;
        if root_changed {
            // A new root: its guessed type and values.
            let g = self.guess(c, &chain.root_bone);
            chain.kind = g.0;
            chain.settings = g.1;
            chain.dynamic_bone_off = true;
            set_by_type = true;
        }
        if let Some(kind) = ask {
            self.pending_preset = Some((index, kind));
        }
        c.gap(ui);
        // the per-bone table's rows (task 113)
        let depths = chain_depths(c, chain);
        let radius_curve = chain.settings.curves.used(PbCurveField::Radius).cloned();
        if c.unity() {
            Section::new(c.tr("config-pb-section"))
                .tip(c.tr("config-pb-section-hint"))
                .show(ui, |ui| settings_ui(ui, c, &mut chain.settings));
            if c.resonite() {
                c.gap(ui);
                let on = chain.dynamic_bone_used().is_some();
                let r = Section::new(c.tr("config-db-override"))
                    .tip(c.tr("config-db-override-hint"))
                    .check(on)
                    .show(ui, |ui| {
                        if let Some(d) = chain.dynamic_bone.as_mut().filter(|_| on) {
                            dynamic_bone_ui(ui, c, d, &depths, radius_curve.as_ref());
                        }
                    });
                if r.checked {
                    // off: kept but not used (worked out again); on: its kept values, the first time the
                    // worked-out ones
                    if on {
                        chain.dynamic_bone_off = true;
                    } else {
                        if chain.dynamic_bone.is_none() {
                            chain.dynamic_bone = Some(bones_map::mapped(&chain.settings));
                        }
                        chain.dynamic_bone_off = false;
                    }
                    override_toggled = true;
                }
            }
        } else {
            // only Resonite: the chain's own values, worked out from its PhysBone values until first changed
            let mut d = bones_map::chain_settings(chain);
            let old = d.clone();
            Section::new(c.tr("config-db-section"))
                .tip(c.tr("config-db-section-hint"))
                .show(ui, |ui| {
                    dynamic_bone_ui(ui, c, &mut d, &depths, radius_curve.as_ref());
                });
            if d != old {
                chain.dynamic_bone = Some(d);
                chain.dynamic_bone_off = false;
            }
        }
        if bones.contains(&chain.root_bone) {
            chain.ignored_bones.retain(|b| below.contains(b));
        }
        chain.colliders.retain(|n| colliders.contains(n));
        let values_changed =
            chain.settings != before.settings || chain.dynamic_bone != before.dynamic_bone;
        if values_changed && !set_by_type && !detected && !override_toggled {
            chain.kind = ChainKind::Custom;
        }
        if detected {
            chain.origin = guess.2;
        } else if *chain != before {
            chain.origin = ChainOrigin::User;
        }
        delete
    }

    /// The question when a type is picked on a Custom chain: which platform's values the preset replaces. Only the
    /// platforms that are targets are offered.
    fn preset_ui(&mut self, ui: &egui::Ui, c: &Ctx, chains: &mut [PhysBoneChain]) {
        let Some((i, kind)) = self.pending_preset else {
            return;
        };
        let Some(chain) = chains.get_mut(i) else {
            self.pending_preset = None;
            return;
        };
        let name = CHAIN_KINDS
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, key)| c.tr(key))
            .unwrap_or_default();
        let mut answer: Option<Option<Replace>> = None;
        let modal = egui::Modal::new(egui::Id::unique("chain-preset"))
            .frame(
                egui::Frame::window(ui.style())
                    .corner_radius(0.0)
                    .stroke(egui::Stroke::new(1.0, c.palette.line)),
            )
            .show(ui.ctx(), |ui| {
                ui.set_max_width(c.metrics.dialog_width);
                ui.label(
                    RichText::new(c.tr_args("config-preset-title", &[("kind", name)])).strong(),
                );
                ui.add_space(c.metrics.section_gap / 2.0);
                ui.label(c.tr("config-preset-text"));
                ui.add_space(c.metrics.section_gap);
                ui.horizontal_wrapped(|ui| {
                    let mut offer = |ui: &mut egui::Ui, key: &str, r: Replace| {
                        if widgets::button(ui, c.tr(key)).clicked() {
                            answer = Some(Some(r));
                        }
                    };
                    if c.unity() {
                        offer(ui, "config-preset-physbones", Replace::PhysBone);
                    }
                    if c.resonite() {
                        offer(ui, "config-preset-dynamic-bones", Replace::DynamicBone);
                    }
                    if c.unity() && c.resonite() {
                        offer(ui, "config-preset-both", Replace::Both);
                    }
                    if widgets::button(ui, c.tr("dialog-cancel")).clicked() {
                        answer = Some(None);
                    }
                });
            });
        if modal.should_close() && answer.is_none() {
            answer = Some(None);
        }
        if let Some(a) = answer {
            self.pending_preset = None;
            if let Some(r) = a {
                apply_preset(c, chain, kind, r);
                chain.origin = ChainOrigin::User;
            }
        }
    }
}

/// Which platform's values a preset replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Replace {
    PhysBone,
    DynamicBone,
    Both,
}

/// Sets a chain's values to a type's preset (task 110): the PhysBone values, Resonite's own values (worked out
/// from the preset), or both (Resonite's only while it has its own). The chain takes the type when the default
/// system's values were replaced; else it stays Custom.
fn apply_preset(c: &Ctx, chain: &mut PhysBoneChain, kind: ChainKind, r: Replace) {
    let preset = rules::preset(kind);
    let vrchat = c.unity();
    match r {
        Replace::PhysBone => chain.settings = preset,
        Replace::DynamicBone => {
            chain.dynamic_bone = Some(bones_map::mapped(&preset));
            chain.dynamic_bone_off = false;
            if !vrchat {
                chain.settings = preset;
            }
        }
        // Resonite's own values only while they are used; switched-off ones are kept as they are
        Replace::Both => {
            if chain.dynamic_bone_used().is_some() {
                chain.dynamic_bone = Some(bones_map::mapped(&preset));
            }
            chain.settings = preset;
        }
    }
    let default_replaced = match r {
        Replace::Both => true,
        Replace::PhysBone => vrchat,
        Replace::DynamicBone => !vrchat,
    };
    chain.kind = if default_replaced {
        kind
    } else {
        ChainKind::Custom
    };
}

/// The right-click menu of a chain's or collider's row: Copy settings, Paste settings, Duplicate, Delete.
fn row_menu(
    menu: &mut list_edit::Menu<'_>,
    c: &Ctx,
    clip: Option<&Clip>,
    row: Picked,
) -> Option<Act> {
    let cmd = egui::Modifiers::COMMAND;
    let cannot_paste = match (clip, row) {
        (None, _) => Some(c.tr("config-menu-cmd-nothing-copied")),
        (Some(Clip::Collider(_)), Picked::Chain(_)) => Some(c.tr("config-pb-cmd-copied-collider")),
        (Some(Clip::Chain(_)), Picked::Collider(_)) => Some(c.tr("config-pb-cmd-copied-chain")),
        _ => None,
    };
    let rows = [
        (
            Icon::Copy,
            "config-pb-cmd-copy",
            menu.shortcut(cmd, egui::Key::C),
            None,
            Act::Copy(row),
        ),
        (
            Icon::Paste,
            "config-pb-cmd-paste",
            menu.shortcut(cmd, egui::Key::V),
            cannot_paste,
            Act::Paste(row),
        ),
        (
            Icon::Duplicate,
            "config-menu-cmd-duplicate",
            menu.shortcut(cmd, egui::Key::D),
            None,
            Act::Duplicate(row),
        ),
        (
            Icon::Delete,
            "config-delete",
            menu.shortcut(egui::Modifiers::NONE, egui::Key::Delete),
            None,
            Act::Delete(row),
        ),
    ];
    let mut out = None;
    for (icon, text, keys, disabled, act) in rows {
        if menu.command(icon, &c.tr(text), &keys, disabled.as_deref()) {
            out = Some(act);
        }
    }
    out
}

/// What is picked after entry `index` of a list shown in `order` is deleted: the entry shown after it, else the
/// one before it (as positions after the delete).
fn neighbour(order: &[usize], index: usize) -> Option<usize> {
    let at = order.iter().position(|i| *i == index)?;
    let n = order
        .get(at + 1)
        .or_else(|| at.checked_sub(1).map(|b| &order[b]))?;
    Some(if *n > index { n - 1 } else { *n })
}

/// The bone's parent, if it has one.
fn parent_of(c: &Ctx, bone: &str) -> Option<String> {
    c.model()
        .and_then(|m| m.armature.as_ref())
        .and_then(|a| a.bones.iter().find(|b| b.name == bone))
        .and_then(|b| b.parent.clone())
}

/// `Hips › Spine › Chest › Head › Hair_Front`: the path down to `bone`, its parent highlighted.
fn bone_path(ui: &mut egui::Ui, c: &Ctx, bone: &str) {
    let mut path = vec![bone.to_owned()];
    let mut at = bone.to_owned();
    while let Some(p) = parent_of(c, &at) {
        if path.contains(&p) {
            break;
        }
        path.push(p.clone());
        at = p;
    }
    path.reverse();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let n = path.len();
        for (i, b) in path.iter().enumerate() {
            if i > 0 {
                c.muted(ui, "›");
            }
            let t = RichText::new(b);
            ui.label(if i + 1 == n {
                t.color(c.palette.muted)
            } else if i + 2 == n {
                t.color(c.palette.accent).strong()
            } else {
                t
            });
        }
    });
}

/// The chain's bones (`inside`, from [`chain_bones`]) by depth below `root`: the root alone, its children, theirs...
/// in the armature's order.
fn depth_groups(c: &Ctx, root: &str, inside: &BTreeSet<String>) -> Vec<Vec<String>> {
    let Some(arm) = c.model().and_then(|m| m.armature.as_ref()) else {
        return Vec::new();
    };
    if !inside.contains(root) {
        return Vec::new();
    }
    let mut out = vec![vec![root.to_owned()]];
    loop {
        let last = out.last().expect("one at least");
        let next: Vec<String> = arm
            .bones
            .iter()
            .filter(|b| {
                inside.contains(&b.name) && b.parent.as_ref().is_some_and(|p| last.contains(p))
            })
            .map(|b| b.name.clone())
            .collect();
        if next.is_empty() || out.len() > 256 {
            return out;
        }
        out.push(next);
    }
}

/// The bones a chain moves and its root: the root and every bone below it, without the ignored ones and what is
/// below them (as the outputs leave them out).
fn chain_bones(c: &Ctx, root: &str, ignored: &[String]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Some(arm) = c.model().and_then(|m| m.armature.as_ref()) else {
        return out;
    };
    if root.is_empty() {
        return out;
    }
    out.insert(root.to_owned());
    loop {
        let before = out.len();
        for b in &arm.bones {
            if b.parent.as_ref().is_some_and(|p| out.contains(p)) && !ignored.contains(&b.name) {
                out.insert(b.name.clone());
            }
        }
        if out.len() == before {
            break;
        }
    }
    out
}

/// Every bone below `root` (not the root itself), in armature order.
fn bones_below(c: &Ctx, root: &str) -> Vec<String> {
    let Some(arm) = c.model().and_then(|m| m.armature.as_ref()) else {
        return Vec::new();
    };
    let mut inside = vec![root.to_owned()];
    let mut out = Vec::new();
    // Bones are listed parents first (Blender order), but don't rely on it: repeat until nothing is added.
    loop {
        let before = out.len();
        for b in &arm.bones {
            if b.parent.as_ref().is_some_and(|p| inside.contains(p)) && !inside.contains(&b.name) {
                inside.push(b.name.clone());
                out.push(b.name.clone());
            }
        }
        if out.len() == before {
            break;
        }
    }
    arm.bones
        .iter()
        .map(|b| b.name.clone())
        .filter(|b| out.contains(b))
        .collect()
}

/// A labelled slider row of a settings grid; a typed value stays in `range`.
fn slider_row(
    ui: &mut egui::Ui,
    c: &Ctx,
    key: &str,
    v: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    decimals: usize,
) {
    let l = c.label(ui, key);
    Slider::new(v, range.clone())
        .clamp(range)
        .decimals(decimals)
        .show(ui)
        .labelled_by(l.id);
    ui.end_row();
}

/// A labelled length in metres: the slider to 0.2 m, a typed value up to 10 m.
fn metres_row(ui: &mut egui::Ui, c: &Ctx, key: &str, v: &mut f32) {
    let l = c.label(ui, key);
    metres(ui, v).labelled_by(l.id);
    ui.end_row();
}

/// A labelled checkbox row of a settings grid.
fn check_row(ui: &mut egui::Ui, c: &Ctx, key: &str, v: &mut bool) {
    let l = c.label(ui, key);
    widgets::checkbox(ui, v, "").labelled_by(l.id);
    ui.end_row();
}

/// Three sliders on one row (x, y, z).
fn xyz_row(ui: &mut egui::Ui, c: &Ctx, key: &str, v: &mut [f32; 3], range: f32, decimals: usize) {
    c.label(ui, key);
    ui.horizontal(|ui| {
        for (x, axis) in v.iter_mut().zip(["X", "Y", "Z"]) {
            Slider::new(x, -range..=range)
                .clamp(-range..=range)
                .decimals(decimals)
                .label(axis)
                .width(54.0)
                .show(ui);
        }
    });
    ui.end_row();
}

/// A group heading and its grid.
fn group(ui: &mut egui::Ui, c: &Ctx, key: &str, body: impl FnOnce(&mut egui::Ui)) {
    widgets::heading(ui, c.tr(key));
    egui::Grid::new(key)
        .spacing(c.metrics.grid_spacing)
        .show(ui, body);
    ui.add_space(c.metrics.section_gap / 2.0);
}

/// A labelled slider with its curve button (task 113); a used curve's editor on the next row. `enabled` greys the
/// value and its curve out (Stiffness in Simplified).
#[allow(clippy::too_many_arguments)]
fn curve_row(
    ui: &mut egui::Ui,
    c: &Ctx,
    key: &str,
    v: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    clamp: std::ops::RangeInclusive<f32>,
    decimals: usize,
    curves: &mut PbCurves,
    f: PbCurveField,
    enabled: bool,
) {
    let l = c.label(ui, key);
    let name = c.tr(key);
    ui.horizontal(|ui| {
        ui.add_enabled_ui(enabled, |ui| {
            Slider::new(v, range)
                .clamp(clamp)
                .decimals(decimals)
                .show(ui)
                .labelled_by(l.id);
            curve_toggle(ui, c, curves.get_mut(f), &name);
        });
    });
    ui.end_row();
    curve_editor_row(ui, c, curves.get_mut(f), &name, enabled);
}

/// The editor of a used curve as a grid row of its own (nothing while it is unused).
fn curve_editor_row(
    ui: &mut egui::Ui,
    c: &Ctx,
    slot: &mut Option<PbCurve>,
    name: &str,
    enabled: bool,
) {
    let Some(curve) = slot.as_mut().filter(|cv| !cv.off) else {
        return;
    };
    ui.label("");
    let mut removed = false;
    ui.add_enabled_ui(enabled, |ui| removed = curve_editor(ui, c, curve, name));
    ui.end_row();
    if removed {
        *slot = None;
    }
}

/// The ∿ button: on, the field has a curve along the chain. Switching it off keeps the curve (not used); on again
/// brings it back; the first time it is flat.
fn curve_toggle(
    ui: &mut egui::Ui,
    c: &Ctx,
    slot: &mut Option<PbCurve>,
    name: &str,
) -> egui::Response {
    let on = slot.as_ref().is_some_and(|cv| !cv.off);
    let h = c.metrics.row_height;
    let (rect, r) = ui.allocate_exact_size(egui::vec2(h, h), egui::Sense::click());
    let label = c.tr_args("config-curve-toggle", &[("field", name.to_owned())]);
    r.widget_info(|| {
        egui::WidgetInfo::selected(egui::accesskit::Role::CheckBox, ui.is_enabled(), on, &label)
    });
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let colour = if !ui.is_enabled() {
            c.palette.disabled
        } else if on {
            p.rect_filled(rect.shrink(1.0), 0.0, c.palette.accent);
            c.palette.on_accent
        } else if r.hovered() {
            c.palette.accent
        } else {
            c.palette.text
        };
        // one wave across the box
        let inner = rect.shrink(4.0);
        let pts: Vec<egui::Pos2> = (0..=16)
            .map(|i| {
                let f = i as f32 / 16.0;
                egui::pos2(
                    inner.left() + f * inner.width(),
                    inner.center().y - (f * std::f32::consts::TAU).sin() * inner.height() * 0.35,
                )
            })
            .collect();
        p.add(egui::Shape::line(pts, egui::Stroke::new(1.4, colour)));
    }
    let r = r.on_hover_text(c.tr("config-curve-toggle-hint"));
    if r.clicked() {
        match slot {
            Some(cv) if on => cv.off = true,
            Some(cv) => cv.off = false,
            None => *slot = Some(PbCurve::flat()),
        }
    }
    r
}

/// The curve presets: Flat, Ramp up, Ramp down, Ease.
const CURVE_PRESETS: [(&str, &[(f32, f32)]); 4] = [
    ("config-curve-flat", &[(0.0, 1.0), (1.0, 1.0)]),
    ("config-curve-ramp-up", &[(0.0, 0.0), (1.0, 1.0)]),
    ("config-curve-ramp-down", &[(0.0, 1.0), (1.0, 0.0)]),
    (
        "config-curve-ease",
        &[(0.0, 0.0), (0.25, 0.55), (0.5, 0.8), (1.0, 1.0)],
    ),
];

/// A curve along the chain (0 the root, left; 1 the end, right; 0 to 1 up): drag a point, double-click to add one,
/// right-click one to remove it (one stays); presets and "Remove curve" beside it. Returns true when the curve is to
/// be removed.
fn curve_editor(ui: &mut egui::Ui, c: &Ctx, curve: &mut PbCurve, name: &str) -> bool {
    let mut removed = false;
    ui.vertical(|ui| {
        let (rect, r) =
            ui.allocate_exact_size(egui::vec2(220.0, 70.0), egui::Sense::click_and_drag());
        let label = c.tr_args("config-curve-editor", &[("field", name.to_owned())]);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Image, true, &label));
        let inner = rect.shrink2(egui::vec2(8.0, 7.0));
        let to_screen = |t: f32, v: f32| {
            egui::pos2(
                inner.left() + t * inner.width(),
                inner.bottom() - v * inner.height(),
            )
        };
        let from_screen = |p: egui::Pos2| {
            (
                ((p.x - inner.left()) / inner.width()).clamp(0.0, 1.0),
                ((inner.bottom() - p.y) / inner.height()).clamp(0.0, 1.0),
            )
        };
        let nearest = |keys: &[CurveKey], p: egui::Pos2| {
            keys.iter()
                .enumerate()
                .map(|(i, k)| (i, to_screen(k.time, k.value).distance(p)))
                .filter(|(_, d)| *d < 9.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        };
        let drag_id = r.id.with("point");
        if ui.is_enabled() {
            let at = r.interact_pointer_pos();
            if r.drag_started()
                && let Some(p) = at
                && let Some(i) = nearest(&curve.keys, p)
            {
                ui.ctx().data_mut(|d| d.insert_temp(drag_id, i));
            }
            if r.dragged()
                && let (Some(p), Some(i)) = (at, ui.ctx().data(|d| d.get_temp::<usize>(drag_id)))
                && i < curve.keys.len()
            {
                let (t, v) = from_screen(p);
                // a point stays between its neighbours
                let lo = if i > 0 { curve.keys[i - 1].time } else { 0.0 };
                let hi = curve.keys.get(i + 1).map_or(1.0, |k| k.time);
                curve.keys[i] = CurveKey {
                    time: t.clamp(lo, hi),
                    value: v,
                };
            }
            if r.drag_stopped() {
                ui.ctx().data_mut(|d| d.remove::<usize>(drag_id));
            }
            if r.double_clicked()
                && let Some(p) = at
                && nearest(&curve.keys, p).is_none()
            {
                let (time, value) = from_screen(p);
                let at = curve.keys.partition_point(|k| k.time < time);
                curve.keys.insert(at, CurveKey { time, value });
            }
            if r.secondary_clicked()
                && curve.keys.len() > 1
                && let Some(p) = at
                && let Some(i) = nearest(&curve.keys, p)
            {
                curve.keys.remove(i);
            }
        }
        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            p.rect_filled(rect, 0.0, c.palette.field);
            p.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(1.0, c.palette.line),
                egui::StrokeKind::Inside,
            );
            let axis = egui::Stroke::new(1.0, c.palette.line);
            p.line_segment([to_screen(0.0, 0.0), to_screen(1.0, 0.0)], axis);
            p.line_segment([to_screen(0.0, 0.0), to_screen(0.0, 1.0)], axis);
            let colour = if ui.is_enabled() {
                c.palette.accent
            } else {
                c.palette.disabled
            };
            let line: Vec<egui::Pos2> = (0..=48)
                .map(|i| {
                    let t = i as f32 / 48.0;
                    to_screen(t, curve.eval(t).clamp(0.0, 1.0))
                })
                .collect();
            p.add(egui::Shape::line(line, egui::Stroke::new(1.5, colour)));
            for k in &curve.keys {
                let at = to_screen(k.time, k.value.clamp(0.0, 1.0));
                p.rect_filled(
                    egui::Rect::from_center_size(at, egui::vec2(6.0, 6.0)),
                    0.0,
                    c.palette.text,
                );
            }
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (key, points) in CURVE_PRESETS {
                if widgets::button(ui, c.tr(key)).clicked() {
                    *curve = PbCurve::of(points);
                }
            }
        });
        ui.horizontal(|ui| {
            if widgets::link(ui, true, c.tr("config-curve-remove")).clicked() {
                removed = true;
            }
            widgets::tip(ui, c.tr("config-curve-help"));
        });
    });
    removed
}

/// VRChat's PhysBone, as the component has it (task 110; curves left out), in its inspector's order so a value is
/// easy to find in Unity: Transforms (several children), Forces, Limits on the left; Collision, Stretch & Squish,
/// Grab & Pose, Options on the right.
fn settings_ui(ui: &mut egui::Ui, c: &Ctx, s: &mut PhysBoneSettings) {
    ui.push_id("physbone", |ui| settings_columns(ui, c, s));
}

fn settings_columns(ui: &mut egui::Ui, c: &Ctx, s: &mut PhysBoneSettings) {
    use PbCurveField as F;
    let cell = std::cell::RefCell::new(s);
    widgets::columns2(
        ui,
        false,
        |ui| {
            let s = &mut *cell.borrow_mut();
            group(ui, c, "config-pb-group-transforms", |ui| {
                c.label(ui, "config-pb-multi-child");
                seg_choice(
                    ui,
                    c,
                    &mut s.multi_child,
                    &[
                        (PbMultiChild::Ignore, "config-pb-multi-ignore"),
                        (PbMultiChild::First, "config-pb-multi-first"),
                        (PbMultiChild::Average, "config-pb-multi-average"),
                    ],
                );
                ui.end_row();
            });
            group(ui, c, "config-pb-group-forces", |ui| {
                c.label(ui, "config-pb-integration");
                seg_choice(
                    ui,
                    c,
                    &mut s.integration,
                    &[
                        (PbIntegration::Simplified, "config-pb-simplified"),
                        (PbIntegration::Advanced, "config-pb-advanced"),
                    ],
                );
                ui.end_row();
                let advanced = s.integration == PbIntegration::Advanced;
                let cv = &mut s.curves;
                let unit = || (0.0..=1.0, 0.0..=1.0);
                let (r, k) = unit();
                curve_row(
                    ui,
                    c,
                    "config-pb-pull",
                    &mut s.pull,
                    r,
                    k,
                    2,
                    cv,
                    F::Pull,
                    true,
                );
                let spring = if advanced {
                    "config-pb-momentum"
                } else {
                    "config-pb-spring"
                };
                let (r, k) = unit();
                curve_row(ui, c, spring, &mut s.spring, r, k, 2, cv, F::Spring, true);
                let (r, k) = unit();
                curve_row(
                    ui,
                    c,
                    "config-pb-stiffness",
                    &mut s.stiffness,
                    r,
                    k,
                    2,
                    cv,
                    F::Stiffness,
                    advanced,
                );
                let (r, k) = unit();
                curve_row(
                    ui,
                    c,
                    "config-pb-gravity",
                    &mut s.gravity,
                    r,
                    k,
                    2,
                    cv,
                    F::Gravity,
                    true,
                );
                let (r, k) = unit();
                curve_row(
                    ui,
                    c,
                    "config-pb-gravity-falloff",
                    &mut s.gravity_falloff,
                    r,
                    k,
                    2,
                    cv,
                    F::GravityFalloff,
                    true,
                );
                c.label(ui, "config-pb-immobile-type");
                seg_choice(
                    ui,
                    c,
                    &mut s.immobile_type,
                    &[
                        (PbImmobile::AllMotion, "config-pb-all-motion"),
                        (PbImmobile::World, "config-pb-world"),
                    ],
                );
                ui.end_row();
                let (r, k) = unit();
                curve_row(
                    ui,
                    c,
                    "config-pb-immobile",
                    &mut s.immobile,
                    r,
                    k,
                    2,
                    cv,
                    F::Immobile,
                    true,
                );
            });
            group(ui, c, "config-pb-group-limits", |ui| {
                c.label(ui, "config-pb-limit");
                seg_choice(
                    ui,
                    c,
                    &mut s.limit,
                    &[
                        (PbLimit::None, "config-pb-limit-none"),
                        (PbLimit::Angle, "config-pb-limit-angle"),
                        (PbLimit::Hinge, "config-pb-limit-hinge"),
                        (PbLimit::Polar, "config-pb-limit-polar"),
                    ],
                );
                ui.end_row();
                if s.limit != PbLimit::None {
                    let cv = &mut s.curves;
                    curve_row(
                        ui,
                        c,
                        "config-pb-max-angle-x",
                        &mut s.max_angle_x,
                        0.0..=180.0,
                        0.0..=180.0,
                        0,
                        cv,
                        F::MaxAngleX,
                        true,
                    );
                    if s.limit == PbLimit::Polar {
                        curve_row(
                            ui,
                            c,
                            "config-pb-max-angle-z",
                            &mut s.max_angle_z,
                            0.0..=90.0,
                            0.0..=90.0,
                            0,
                            cv,
                            F::MaxAngleZ,
                            true,
                        );
                    }
                    xyz_row(
                        ui,
                        c,
                        "config-pb-limit-rotation",
                        &mut s.limit_rotation,
                        180.0,
                        0,
                    );
                    // a curve per axis of the rotation
                    let axes = [
                        (F::LimitRotationX, "X"),
                        (F::LimitRotationY, "Y"),
                        (F::LimitRotationZ, "Z"),
                    ];
                    ui.label("");
                    ui.horizontal(|ui| {
                        for (f, axis) in axes {
                            let name = format!("{} {axis}", c.tr("config-pb-limit-rotation"));
                            ui.push_id(axis, |ui| curve_toggle(ui, c, cv.get_mut(f), &name));
                            ui.label(axis);
                        }
                    });
                    ui.end_row();
                    for (f, axis) in axes {
                        let name = format!("{} {axis}", c.tr("config-pb-limit-rotation"));
                        ui.push_id(("rotation-curve", axis), |ui| {
                            curve_editor_row(ui, c, cv.get_mut(f), &name, true);
                        });
                    }
                }
            });
        },
        |ui| {
            let s = &mut *cell.borrow_mut();
            let cv = &mut s.curves;
            group(ui, c, "config-pb-group-collision", |ui| {
                curve_row(
                    ui,
                    c,
                    "config-pb-radius",
                    &mut s.radius,
                    0.0..=0.2,
                    0.0..=10.0,
                    3,
                    cv,
                    F::Radius,
                    true,
                );
                check_row(ui, c, "config-pb-own-hands", &mut s.allow_self_collision);
                check_row(
                    ui,
                    c,
                    "config-pb-others-collision",
                    &mut s.allow_others_collision,
                );
            });
            group(ui, c, "config-pb-group-stretch", |ui| {
                curve_row(
                    ui,
                    c,
                    "config-pb-stretch-motion",
                    &mut s.stretch_motion,
                    0.0..=1.0,
                    0.0..=1.0,
                    2,
                    cv,
                    F::StretchMotion,
                    true,
                );
                curve_row(
                    ui,
                    c,
                    "config-pb-max-stretch",
                    &mut s.max_stretch,
                    0.0..=1.0,
                    0.0..=5.0,
                    2,
                    cv,
                    F::MaxStretch,
                    true,
                );
                curve_row(
                    ui,
                    c,
                    "config-pb-max-squish",
                    &mut s.max_squish,
                    0.0..=1.0,
                    0.0..=1.0,
                    2,
                    cv,
                    F::MaxSquish,
                    true,
                );
            });
            group(ui, c, "config-pb-group-grab", |ui| {
                check_row(ui, c, "config-pb-grabbing", &mut s.allow_grabbing);
                check_row(ui, c, "config-pb-posing", &mut s.allow_posing);
                slider_row(
                    ui,
                    c,
                    "config-pb-grab-movement",
                    &mut s.grab_movement,
                    0.0..=1.0,
                    2,
                );
                check_row(ui, c, "config-pb-snap-to-hand", &mut s.snap_to_hand);
            });
            group(ui, c, "config-pb-group-options", |ui| {
                let l = c.label(ui, "config-pb-parameter");
                ui.horizontal(|ui| {
                    widgets::text_field(
                        ui,
                        &mut s.parameter,
                        "",
                        c.metrics.field_width * 0.8,
                        false,
                    )
                    .labelled_by(l.id);
                    widgets::tip(ui, c.tr("config-pb-parameter-hint"));
                });
                ui.end_row();
                check_row(ui, c, "config-pb-is-animated", &mut s.is_animated);
                check_row(
                    ui,
                    c,
                    "config-pb-reset-when-disabled",
                    &mut s.reset_when_disabled,
                );
            });
        },
    );
}

/// Resonite's DynamicBoneChain, as the component has it (task 110), in its fields' order so a value is easy to find
/// in Resonite's inspector: Forces and Collision on the left; Gravity, Stretch and Grab on the right.
/// `bones` are the chain's bones below its root with their place along it ([`chain_depths`]); `radius` the
/// PhysBone's Radius curve, which gives a bone's radius modifier until the table sets it (task 113).
fn dynamic_bone_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    d: &mut DynamicBoneSettings,
    bones: &[(String, f32)],
    radius: Option<&PbCurve>,
) {
    ui.push_id("dynamic-bone", |ui| {
        dynamic_bone_columns(ui, c, d);
        per_bone_ui(ui, c, d, bones, radius);
    });
}

/// Resonite's settings per bone of the chain (`DynamicBoneChain.Bones`): radius modifier and collide. A bone the
/// table has not changed shows the worked-out values (the Radius curve, colliding); changing one stores it.
fn per_bone_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    d: &mut DynamicBoneSettings,
    bones: &[(String, f32)],
    radius: Option<&PbCurve>,
) {
    if bones.is_empty() {
        return;
    }
    widgets::heading(ui, c.tr("config-db-group-bones"));
    egui::Grid::new("per-bone")
        .spacing(c.metrics.grid_spacing)
        .show(ui, |ui| {
            c.muted(ui, c.tr("config-db-bone"));
            c.muted(ui, c.tr("config-db-radius-modifier"));
            c.muted(ui, c.tr("config-db-collide"));
            ui.end_row();
            for (bone, t) in bones {
                let worked_out = DynamicBoneBone {
                    radius_modifier: radius.map_or(1.0, |cv| cv.eval(*t)),
                    collide: true,
                };
                let mut v = d.bones.get(bone).copied().unwrap_or(worked_out);
                let old = v;
                let l = ui.label(bone);
                ui.push_id(("bone-radius", bone), |ui| {
                    Slider::new(&mut v.radius_modifier, 0.0..=2.0)
                        .clamp(0.0..=10.0)
                        .show(ui)
                        .labelled_by(l.id);
                });
                ui.push_id(("bone-collide", bone), |ui| {
                    let name = c.tr_args("config-db-collide-bone", &[("bone", bone.clone())]);
                    let r = widgets::checkbox(ui, &mut v.collide, "");
                    ui.ctx()
                        .accesskit_node_builder(r.id, |b| b.set_label(name.clone()));
                    r.on_hover_text(&name);
                });
                ui.end_row();
                if v != old {
                    d.bones.insert(bone.clone(), v);
                }
            }
        });
    ui.add_space(c.metrics.section_gap / 2.0);
}

/// The bones of a chain below its root (left-out ones and what is under them left out), each with its place along
/// the chain: its depth below the root over the deepest depth (1 for the deepest).
fn chain_depths(c: &Ctx, chain: &PhysBoneChain) -> Vec<(String, f32)> {
    let inside = chain_bones(c, &chain.root_bone, &chain.ignored_bones);
    let depth = |b: &str| {
        let (mut d, mut at) = (0usize, b.to_owned());
        while at != chain.root_bone && d < 256 {
            match parent_of(c, &at) {
                Some(p) => {
                    at = p;
                    d += 1;
                }
                None => break,
            }
        }
        d
    };
    let list: Vec<(String, usize)> = bones_below(c, &chain.root_bone)
        .into_iter()
        .filter(|b| inside.contains(b))
        .map(|b| {
            let d = depth(&b);
            (b, d)
        })
        .collect();
    let deepest = list.iter().map(|(_, d)| *d).max().unwrap_or(1).max(1) as f32;
    list.into_iter()
        .map(|(b, d)| (b, d as f32 / deepest))
        .collect()
}

fn dynamic_bone_columns(ui: &mut egui::Ui, c: &Ctx, d: &mut DynamicBoneSettings) {
    let cell = std::cell::RefCell::new(d);
    widgets::columns2(
        ui,
        false,
        |ui| {
            let d = &mut *cell.borrow_mut();
            group(ui, c, "config-pb-group-forces", |ui| {
                slider_row(ui, c, "config-db-inertia", &mut d.inertia, 0.0..=1.0, 2);
                slider_row(
                    ui,
                    c,
                    "config-db-inertia-force",
                    &mut d.inertia_force,
                    0.0..=10.0,
                    1,
                );
                slider_row(ui, c, "config-db-damping", &mut d.damping, 0.0..=20.0, 1);
                slider_row(
                    ui,
                    c,
                    "config-db-elasticity",
                    &mut d.elasticity,
                    0.0..=200.0,
                    1,
                );
                slider_row(ui, c, "config-db-stiffness", &mut d.stiffness, 0.0..=1.0, 2);
                check_row(
                    ui,
                    c,
                    "config-db-terminal-bones",
                    &mut d.simulate_terminal_bones,
                );
            });
            group(ui, c, "config-pb-group-collision", |ui| {
                metres_row(ui, c, "config-db-bone-radius", &mut d.base_bone_radius);
                check_row(
                    ui,
                    c,
                    "config-db-player-collision",
                    &mut d.dynamic_player_collision,
                );
                check_row(ui, c, "config-db-own-body", &mut d.collide_with_own_body);
                check_row(ui, c, "config-db-head", &mut d.collide_with_head);
                check_row(ui, c, "config-db-body", &mut d.collide_with_body);
                check_row(ui, c, "config-db-left-hand", &mut d.collide_with_left_hand);
                check_row(
                    ui,
                    c,
                    "config-db-right-hand",
                    &mut d.collide_with_right_hand,
                );
            });
        },
        |ui| {
            let d = &mut *cell.borrow_mut();
            group(ui, c, "config-pb-group-gravity", |ui| {
                xyz_row(ui, c, "config-db-gravity", &mut d.gravity, 20.0, 2);
                check_row(
                    ui,
                    c,
                    "config-db-user-gravity",
                    &mut d.use_user_gravity_direction,
                );
                xyz_row(ui, c, "config-db-local-force", &mut d.local_force, 20.0, 2);
            });
            group(ui, c, "config-pb-group-stretch", |ui| {
                slider_row(
                    ui,
                    c,
                    "config-db-global-stretch",
                    &mut d.global_stretch,
                    0.0..=2.0,
                    2,
                );
                slider_row(
                    ui,
                    c,
                    "config-db-max-stretch-ratio",
                    &mut d.max_stretch_ratio,
                    1.0..=5.0,
                    2,
                );
                slider_row(
                    ui,
                    c,
                    "config-db-stretch-restore",
                    &mut d.stretch_restore_speed,
                    0.0..=20.0,
                    1,
                );
            });
            group(ui, c, "config-pb-group-grab", |ui| {
                check_row(ui, c, "config-db-grabbable", &mut d.is_grabbable);
                check_row(ui, c, "config-db-allow-steal", &mut d.allow_steal);
                check_row(
                    ui,
                    c,
                    "config-db-ignore-first-bone",
                    &mut d.ignore_grab_on_first_bone,
                );
                slider_row(
                    ui,
                    c,
                    "config-db-grab-tolerance",
                    &mut d.grab_radius_tolerance,
                    0.0..=3.0,
                    2,
                );
                slider_row(
                    ui,
                    c,
                    "config-db-grab-release",
                    &mut d.grab_release_distance,
                    0.0..=3.0,
                    2,
                );
                check_row(ui, c, "config-db-grab-slipping", &mut d.grab_slipping);
                check_row(
                    ui,
                    c,
                    "config-db-grab-end-bones",
                    &mut d.grab_terminal_bones,
                );
            });
        },
    );
}

/// One collider. Returns true when it is to be deleted.
fn collider_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    pb: &mut avipack_core::config::PhysBoneConfig,
    index: usize,
    bones: &[String],
) -> bool {
    let names: Vec<String> = pb.colliders.iter().map(|k| k.name.clone()).collect();
    let collider = &mut pb.colliders[index];
    let old = collider.name.clone();
    let delete =
        Section::new(c.tr_args("config-collider-item", &[("name", collider.name.clone())]))
            .action(c.tr("config-delete"))
            .show(ui, |ui| {
                egui::Grid::new("collider")
                    .spacing(c.metrics.grid_spacing)
                    .show(ui, |ui| {
                        let l = c.label(ui, "config-collider-name");
                        ui.vertical(|ui| {
                            widgets::text_field(
                                ui,
                                &mut collider.name,
                                "",
                                c.metrics.field_width,
                                false,
                            )
                            .labelled_by(l.id);
                            if collider.name.trim().is_empty()
                                || names.iter().filter(|n| **n == collider.name).count() > 1
                            {
                                error_line(ui, c, "config-collider-name-taken");
                            }
                        });
                        ui.end_row();
                        c.label(ui, "config-collider-bone");
                        name_dropdown(ui, c, "bone", &mut collider.bone, bones, 220.0);
                        ui.end_row();
                        // only Resonite: the spheres are the collider (below)
                        if !c.unity() {
                            return;
                        }
                        c.label(ui, "config-collider-shape");
                        let mut shape = shape_of(&collider.shape);
                        if seg_choice(ui, c, &mut shape, &SHAPES) {
                            let radius = match collider.shape {
                                ColliderShape::Sphere { radius }
                                | ColliderShape::Capsule { radius, .. } => radius,
                                ColliderShape::Plane => 0.05,
                            };
                            collider.shape = match shape {
                                Shape::Sphere => ColliderShape::Sphere { radius },
                                Shape::Capsule => ColliderShape::Capsule {
                                    radius,
                                    height: radius * 4.0,
                                },
                                Shape::Plane => ColliderShape::Plane,
                            };
                        }
                        ui.end_row();
                        let own_spheres = collider.spheres_used().is_some();
                        match &mut collider.shape {
                            ColliderShape::Sphere { radius } => {
                                let l = c.label(ui, "config-pb-radius");
                                metres(ui, radius).labelled_by(l.id);
                                ui.end_row();
                            }
                            ColliderShape::Capsule { radius, height } => {
                                let l = c.label(ui, "config-pb-radius");
                                metres(ui, radius).labelled_by(l.id);
                                ui.end_row();
                                let l = c.label(ui, "config-collider-height");
                                metres(ui, height).labelled_by(l.id);
                                ui.end_row();
                            }
                            ColliderShape::Plane if c.resonite() && !own_spheres => {
                                ui.label("");
                                ui.colored_label(
                                    c.palette.warning,
                                    c.tr("config-collider-plane-resonite"),
                                );
                                ui.end_row();
                            }
                            ColliderShape::Plane => {}
                        }
                        c.label(ui, "config-collider-offset");
                        ui.horizontal(|ui| {
                            for (v, axis) in collider.offset.iter_mut().zip(["X", "Y", "Z"]) {
                                Slider::new(v, -0.2..=0.2)
                                    .clamp(-10.0..=10.0)
                                    .decimals(3)
                                    .label(axis)
                                    .width(100.0)
                                    .show(ui);
                            }
                        });
                        ui.end_row();
                    });
            })
            .action_clicked;
    // Resonite's spheres (task 110): with VRChat a closed override, offered when the shape doesn't map exactly;
    // only Resonite, the collider itself (worked out from its shape until first changed).
    let collider = &mut pb.colliders[index];
    if c.unity() && c.resonite() {
        let on = collider.spheres_used().is_some();
        // offered while the shape doesn't map exactly, or while it has spheres of its own (on or kept off)
        if collider.resonite_spheres.is_some() || !bones_map::maps_exactly(collider) {
            c.gap(ui);
            let r = Section::new(c.tr("config-collider-override"))
                .tip(c.tr("config-collider-override-hint"))
                .check(on)
                .show(ui, |ui| {
                    if let Some(sp) = collider.resonite_spheres.as_mut().filter(|_| on) {
                        spheres_ui(ui, c, sp);
                    }
                });
            if r.checked {
                // off: kept but not used; on: its kept spheres, the first time the worked-out ones
                if on {
                    collider.resonite_spheres_off = true;
                } else {
                    if collider.resonite_spheres.is_none() {
                        collider.resonite_spheres = Some(bones_map::mapped_spheres(collider));
                    }
                    collider.resonite_spheres_off = false;
                }
            }
        }
    } else if !c.unity() {
        c.gap(ui);
        let mut sp = bones_map::collider_spheres(collider);
        let old = sp.clone();
        Section::new(c.tr("config-collider-spheres"))
            .tip(c.tr("config-collider-spheres-hint"))
            .show(ui, |ui| spheres_ui(ui, c, &mut sp));
        if sp != old {
            collider.resonite_spheres = Some(sp);
            collider.resonite_spheres_off = false;
        }
    }
    // Chains refer to colliders by name: follow a rename.
    let new = pb.colliders[index].name.clone();
    if new != old && !names.contains(&new) {
        for chain in &mut pb.chains {
            for n in &mut chain.colliders {
                if *n == old {
                    *n = new.clone();
                }
            }
        }
    }
    delete
}

/// A collider's Resonite spheres: radius and centre each, a remove button, and "Add sphere".
fn spheres_ui(ui: &mut egui::Ui, c: &Ctx, spheres: &mut Vec<ColliderSphere>) {
    if spheres.is_empty() {
        c.muted(ui, c.tr("config-collider-no-spheres"));
    }
    let mut remove = None;
    egui::Grid::new("spheres")
        .spacing(c.metrics.grid_spacing)
        .show(ui, |ui| {
            if !spheres.is_empty() {
                c.muted(ui, "#");
                c.muted(ui, c.tr("config-pb-radius"));
                c.muted(ui, c.tr("config-collider-offset"));
                ui.end_row();
            }
            for (i, sp) in spheres.iter_mut().enumerate() {
                ui.push_id(("sphere", i), |ui| {
                    ui.label((i + 1).to_string());
                });
                ui.push_id(("sphere-radius", i), |ui| {
                    metres(ui, &mut sp.radius);
                });
                ui.push_id(("sphere-offset", i), |ui| {
                    ui.horizontal(|ui| {
                        for (v, axis) in sp.offset.iter_mut().zip(["X", "Y", "Z"]) {
                            Slider::new(v, -0.2..=0.2)
                                .clamp(-10.0..=10.0)
                                .decimals(3)
                                .label(axis)
                                .width(90.0)
                                .show(ui);
                        }
                    });
                });
                ui.push_id(("sphere-remove", i), |ui| {
                    if widgets::close_button(ui, &c.tr("config-collider-sphere-remove")).clicked() {
                        remove = Some(i);
                    }
                });
                ui.end_row();
            }
        });
    if let Some(i) = remove {
        spheres.remove(i);
    }
    if widgets::link(ui, true, c.tr("config-collider-sphere-add")).clicked() {
        let next = spheres.last().map_or(
            ColliderSphere {
                radius: 0.05,
                offset: [0.0; 3],
            },
            |l| ColliderSphere {
                radius: l.radius,
                offset: [l.offset[0], l.offset[1] + l.radius, l.offset[2]],
            },
        );
        spheres.push(next);
    }
}

/// A length in metres.
fn metres(ui: &mut egui::Ui, value: &mut f32) -> egui::Response {
    Slider::new(value, 0.0..=0.2)
        .clamp(0.0..=10.0)
        .decimals(3)
        .show(ui)
}

/// Moves entry `index` one place up or down among the entries the list shows, passing over the hidden ones
/// (`hidden`, by list position; task 072), so a move always changes what is seen.
fn shift_past_hidden(
    order: &mut Vec<usize>,
    len: usize,
    index: usize,
    down: bool,
    hidden: impl Fn(usize) -> bool,
) {
    loop {
        let before = ListOrder::resolve(order, len);
        let Some(at) = before.iter().position(|i| *i == index) else {
            return;
        };
        if !ListOrder::shift(order, len, index, down) {
            return;
        }
        let passed = if down { before[at + 1] } else { before[at - 1] };
        if !hidden(passed) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_passes_over_hidden_entries() {
        // chains 0 1 2, chain 1 hidden: the tree shows 0 2, so 2 moving up goes before 0
        let mut order = Vec::new();
        shift_past_hidden(&mut order, 3, 2, false, |i| i == 1);
        assert_eq!(ListOrder::resolve(&order, 3), [2, 0, 1]);
        // down again: after 0, which is shown
        shift_past_hidden(&mut order, 3, 2, true, |i| i == 1);
        assert_eq!(ListOrder::resolve(&order, 3), [0, 2, 1]);
        // only hidden ones below: it passes them (the buttons don't offer this move)
        shift_past_hidden(&mut order, 3, 2, true, |i| i == 1);
        assert!(order.is_empty(), "back in stored order");
    }

    #[test]
    fn a_deleted_entry_passes_the_pick_to_a_neighbour() {
        // shown 2 0 1 3: deleting 0 picks the one shown after it, 1 (still 0 once 0 is gone)
        assert_eq!(neighbour(&[2, 0, 1, 3], 0), Some(0));
        // the last shown: the one before it, 1 (unchanged, it is below 3)
        assert_eq!(neighbour(&[2, 0, 1, 3], 3), Some(1));
        // 2 is first: 0 after it
        assert_eq!(neighbour(&[2, 0, 1, 3], 2), Some(0));
        assert_eq!(neighbour(&[0], 0), None);
        // not shown (hidden): nothing
        assert_eq!(neighbour(&[1], 0), None);
    }
}
