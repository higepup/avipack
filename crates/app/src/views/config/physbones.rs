//! PhysBone chains and colliders (doc/config/physbones.md, physbones; doc/mapping.md for Resonite), as a list and the
//! picked chain or collider. A chain shows where its root bone sits (the path down from the top bone, its parent
//! highlighted), its Type (picking one sets the movement values to that type's defaults) and Detect, which puts the
//! type and every value back to the app's guess. Editing a chain marks it as the user's (`origin: user`). Both
//! lists can be put in the user's order (display only: `listOrder`, doc/config/basics.md).
//! A row's right-click menu (also the menu key / Shift+F10) and the keys (while no text field has the keyboard)
//! copy and paste settings, duplicate and delete the chain or collider; Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y undo and redo
//! what was changed here (task 077, [`list_edit`], shared with the toggles tree).
//! A preview of the picked chain or collider sits on the right of the page (task 081, [`physbone_preview`]).

use crate::widgets::HintExt as _;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use avipack_core::config::{
    AvatarConfig, ChainKind, ChainOrigin, ColliderShape, ColliderSphere, DynamicBoneBone,
    DynamicBoneSettings, ListOrder, PbCurve, PbCurveField, PbCurves, PbImmobile, PbIntegration,
    PbLimit, PbMultiChild, PhysBoneChain, PhysBoneCollider, PhysBoneSettings,
};
use avipack_core::resonite::bones as bones_map;
use avipack_core::rules;
use eframe::egui::{self, RichText};

use super::curve_editor::{curve_editor, curve_toggle};
use super::in_game::{ChainRef, ColliderRef, Existing, Field, InGame, NewChain, NewCollider};
use super::labels::{self, CHAIN_KINDS};
use super::list_edit::{self, History};
use super::marks::Place;
use super::physbone_preview::{self, Subject};
use super::{
    Ctx, Side, error_line, list_row, menu_tree, move_keys, name_dropdown, seg_choice, split,
    unique_name,
};
use crate::views::page;
use crate::widgets::{self, Icon, Rows, Section, Slider};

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
    /// The picked row was moved: scroll it into view when next drawn.
    reveal: bool,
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
    /// Picks a chain or collider a badge goes to.
    pub fn reveal_mark(&mut self, place: &Place) {
        self.picked = match place {
            Place::Chain(i) => Picked::Chain(*i),
            Place::Collider(i) => Picked::Collider(*i),
            _ => return,
        };
    }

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
        let mut restored = false;
        if wanted {
            page::with_preview(
                ui,
                "bones",
                self,
                |s, ui| restored = s.content(ui, c, &mut cell.borrow_mut()),
                |s, ui, outer| s.preview_ui(ui, c, &mut cell.borrow_mut(), outer),
            );
        } else {
            page::scroll(ui, "bones", |ui| {
                restored = self.content(ui, c, &mut cell.borrow_mut());
            });
        }
        // after the preview too: a drag on a collider's handle is an edit of this part (one undo step a drag)
        self.history.record(ui, &cell.borrow(), restored);
    }

    /// The preview of the picked chain or collider, in a box of `outer` size; nothing while none is picked.
    fn preview_ui(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        config: &mut AvatarConfig,
        outer: egui::Vec2,
    ) {
        let pb = &config.physbones;
        let index_of = |n: &String| pb.colliders.iter().position(|k| &k.name == n);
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
                        .filter_map(index_of)
                        .map(|k| &pb.colliders[k])
                        .collect(),
                    indices: ch.colliders.iter().filter_map(index_of).collect(),
                    others: pb
                        .colliders
                        .iter()
                        .filter(|k| !ch.colliders.contains(&k.name))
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
                    indices: vec![i],
                    others: pb
                        .colliders
                        .iter()
                        .enumerate()
                        .filter(|(j, _)| *j != i)
                        .map(|(_, k)| k)
                        .collect(),
                    chain: None,
                    depths: Vec::new(),
                }
            }
            _ => Subject {
                name: c.tr("physbone-preview-all"),
                key: "all".into(),
                bones: BTreeSet::new(),
                colliders: Vec::new(),
                indices: Vec::new(),
                others: pb.colliders.iter().collect(),
                chain: None,
                depths: Vec::new(),
            },
        };
        let edit = self.preview.ui(ui, c, &subject, outer);
        if let Some(e) = edit
            && let Some(k) = config.physbones.colliders.get_mut(e.index)
        {
            k.shape = e.shape;
            k.offset = e.offset;
        }
    }

    /// Where the preview drew the collider handles last (config index, handle, place), for the tests.
    #[cfg(test)]
    pub fn preview_collider_handles(
        &self,
    ) -> Vec<(usize, super::collider_gizmo::Handle, egui::Pos2)> {
        self.preview.collider_handles()
    }

    /// The other colliders' and the bone radius's lines drawn now, for the tests.
    #[cfg(test)]
    pub fn preview_extra_edges(&self) -> [usize; 2] {
        self.preview.extra_edges()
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

    /// The lists and the picked chain or collider; returns whether this frame undid or redid (the history is
    /// recorded after the preview, [`Self::ui`]).
    fn content(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) -> bool {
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
        // Both lists in the user's order (display only, doc/config/basics.md, list order).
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
        let reveal = std::mem::take(&mut self.reveal);
        let mut acts = Vec::new();
        // the avatar in the world (task 132): Take all, Send all, Refresh, and what a Send writes
        if let Some(hook) = c.in_game.filter(|h| c.resonite() && h.active()) {
            if let Picked::Chain(i) = self.picked {
                hook.begin_chain(&resonite_roots(c, &pb.chains[i]));
            }
            if let Picked::Collider(i) = self.picked {
                hook.begin_collider(&pb.colliders[i].name);
            }
            let can_take = chain_order
                .iter()
                .any(|i| chain_differs(c, hook, &pb.chains[*i]));
            if hook.bones_bar(ui, c.i18n, can_take).take_all {
                for &i in &chain_order {
                    take_chain(c, hook, &mut pb.chains[i]);
                }
            }
            let can_take = pb.colliders.iter().any(|k| {
                let spheres = bones_map::collider_spheres(k);
                hook.collider_differs(&collider_ref(&pb.chains, k, &spheres))
            });
            if hook.colliders_bar(ui, c.i18n, can_take) {
                for k in &mut pb.colliders {
                    take_collider(hook, &pb.chains, k);
                }
            }
        }
        let mut new_chain = None;
        let mut new_collider = None;
        let picked = self.picked;
        let both = c.unity() && c.resonite();
        split(ui, c, |ui, side| match side {
            Side::List => {
                // A row's click and right-click pick it; its menu acts on it.
                let mut row_events = |ui: &egui::Ui, r: &egui::Response, row: Picked| {
                    if reveal && picked == row {
                        r.scroll_to_me(None);
                    }
                    let mut chosen = None;
                    let by_key = list_edit::row_menu(ui, r, picked == row, |menu| {
                        chosen = row_menu(menu, c, self.clip.as_ref(), row);
                    });
                    if r.clicked() || r.secondary_clicked() || by_key {
                        pick = Some(row);
                    }
                    acts.extend(chosen);
                };
                let mut rows = Rows::new(ui, "chains", c.version, chain_order.len());
                for &i in &chain_order {
                    let ch = &pb.chains[i];
                    let here = picked == Picked::Chain(i);
                    let place = Place::Chain(i);
                    let keep = (reveal && here) || c.jumps_to(&place);
                    rows.row_kept(ui, i, keep, |ui| {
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
                        let r = c.marked_row(ui, &place, |ui| {
                            list_row(ui, ("chain", i), &name, &note, here)
                        });
                        row_events(ui, &r, Picked::Chain(i));
                    });
                }
                rows.end(ui);
                c.hidden_note(ui, chain_off.iter().filter(|o| **o).count());
                add_chain =
                    widgets::link(ui, !bones.is_empty(), c.tr("config-chain-add")).clicked();
                // chains only the avatar in the world has (task 132)
                if let Some(hook) = c.in_game.filter(|_| c.resonite()) {
                    let chains = &pb.chains;
                    new_chain = hook.only_in_game(
                        ui,
                        c.i18n,
                        &|b| bones.iter().any(|x| x == b),
                        &|root, below| existing_chain(c, chains, root, below),
                    );
                }
                widgets::rule(ui);
                let mut rows = Rows::new(ui, "colliders", c.version, collider_order.len());
                for &i in &collider_order {
                    let k = &pb.colliders[i];
                    let here = picked == Picked::Collider(i);
                    let place = Place::Collider(i);
                    let keep = (reveal && here) || c.jumps_to(&place);
                    rows.row_kept(ui, i, keep, |ui| {
                        let text = c.tr_args("config-collider-item", &[("name", k.name.clone())]);
                        let mut note = if c.unity() {
                            c.tr(SHAPES[shape_of(&k.shape) as usize].1)
                        } else {
                            String::new()
                        };
                        if both && k.spheres_used().is_some() {
                            note = format!("{note} · {}", c.tr("config-override-mark"));
                        }
                        let r = c.marked_row(ui, &place, |ui| {
                            list_row(ui, ("collider", i), &text, &note, here)
                        });
                        row_events(ui, &r, Picked::Collider(i));
                    });
                }
                rows.end(ui);
                add_collider =
                    widgets::link(ui, !bones.is_empty(), c.tr("config-collider-add")).clicked();
                // colliders only the avatar in the world has (task 167)
                if let Some(hook) = c.in_game.filter(|_| c.resonite()) {
                    let colliders = &pb.colliders;
                    new_collider = hook.colliders_only_in_game(
                        ui,
                        c.i18n,
                        &|b| bones.iter().any(|x| x == b),
                        &|bone, sphere| same_collider(colliders, bone, sphere),
                    );
                }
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
        if let Some(down) = move_keys(ui).filter(|_| self.pending_preset.is_none()) {
            self.reveal = true;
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
        if let Some(nc) = new_chain {
            match nc.into {
                // the project has this chain already: taken into it, not added twice (task 135)
                Some(i) if i < pb.chains.len() => {
                    let ch = &mut pb.chains[i];
                    ch.dynamic_bone = Some(nc.settings);
                    ch.dynamic_bone_off = false;
                    ch.kind = ChainKind::Custom;
                    ch.origin = ChainOrigin::User;
                    self.picked = Picked::Chain(i);
                }
                _ => {
                    pb.chains.push(chain_from_game(c, nc));
                    self.picked = Picked::Chain(pb.chains.len() - 1);
                }
            }
        }
        if let Some(nc) = new_collider {
            let collider = collider_from_game(c, pb, nc);
            pb.colliders.push(collider);
            self.picked = Picked::Collider(pb.colliders.len() - 1);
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
        restored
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
        // the avatar in the world (task 132): Take and Send under the chain's box; its values next to the fields
        if let Some(hook) = c.in_game.filter(|h| c.resonite() && h.active()) {
            let roots = resonite_roots(c, chain);
            let shown = shown_bones(c, chain);
            let r = ChainRef {
                roots: &roots,
                bones: &shown,
            };
            let differs = hook.differs(&r, &bones_map::chain_settings(chain));
            widgets::half_gap(ui);
            if hook.chain_bar(ui, c.i18n, &r, differs) {
                take_chain(c, hook, chain);
            }
            hook.begin_chain(&roots);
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
                widgets::half_gap(ui);
                ui.label(c.tr("config-preset-text"));
                widgets::gap(ui);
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
    if !inside.contains(root) {
        return Vec::new();
    }
    let mut out = vec![vec![root.to_owned()]];
    for (bone, depth) in below(c, root, |b| inside.contains(b)) {
        if out.len() <= depth {
            out.resize(depth + 1, Vec::new());
        }
        out[depth].push(bone);
    }
    out
}

/// The bones below `root` (not the root itself) with their depth below it, in the armature's order; a bone `take`
/// refuses is left out with what is below it.
fn below(c: &Ctx, root: &str, take: impl Fn(&str) -> bool) -> Vec<(String, usize)> {
    let Some(arm) = c.model().and_then(|m| m.armature.as_ref()) else {
        return Vec::new();
    };
    let mut found: BTreeMap<usize, usize> = BTreeMap::new();
    let mut open = vec![(root, 0)];
    while let Some((at, depth)) = open.pop() {
        for &i in c.child_bones(at) {
            let name = arm.bones[i].name.as_str();
            if name != root && take(name) && !found.contains_key(&i) {
                found.insert(i, depth + 1);
                open.push((name, depth + 1));
            }
        }
    }
    found
        .into_iter()
        .map(|(i, depth)| (arm.bones[i].name.clone(), depth))
        .collect()
}

/// The bones a chain moves and its root: the root and every bone below it, without the ignored ones and what is
/// below them (as the outputs leave them out).
fn chain_bones(c: &Ctx, root: &str, ignored: &[String]) -> BTreeSet<String> {
    if root.is_empty() || c.model().is_none_or(|m| m.armature.is_none()) {
        return BTreeSet::new();
    }
    let ignored: BTreeSet<&str> = ignored.iter().map(String::as_str).collect();
    below(c, root, |b| !ignored.contains(b))
        .into_iter()
        .map(|(b, _)| b)
        .chain([root.to_owned()])
        .collect()
}

/// A bone's child bones, in the model's order.
fn child_bones(c: &Ctx, bone: &str) -> Vec<String> {
    let Some(arm) = c.model().and_then(|m| m.armature.as_ref()) else {
        return Vec::new();
    };
    let name = |i: &usize| arm.bones[*i].name.clone();
    c.child_bones(bone).iter().map(name).collect()
}

/// The root bones of the Resonite chains a chain gives: its root, or one per child (`resonitePerChild`).
fn resonite_roots(c: &Ctx, chain: &PhysBoneChain) -> Vec<String> {
    bones_map::chain_roots(chain, |b| child_bones(c, b))
}

/// Each bone of the chain below its root with the values the per bone table shows (stored, else worked out).
fn shown_bones(c: &Ctx, chain: &PhysBoneChain) -> Vec<(String, DynamicBoneBone)> {
    let d = bones_map::chain_settings(chain);
    let radius = chain.settings.curves.used(PbCurveField::Radius);
    chain_depths(c, chain)
        .into_iter()
        .map(|(b, t)| {
            let v = d.bones.get(&b).copied().unwrap_or(DynamicBoneBone {
                radius_modifier: radius.map_or(1.0, |cv| cv.eval(t)),
                collide: true,
            });
            (b, v)
        })
        .collect()
}

/// Whether Take would change something on the chain (task 132).
fn chain_differs(c: &Ctx, hook: &dyn InGame, chain: &PhysBoneChain) -> bool {
    let roots = resonite_roots(c, chain);
    let shown = shown_bones(c, chain);
    hook.differs(
        &ChainRef {
            roots: &roots,
            bones: &shown,
        },
        &bones_map::chain_settings(chain),
    )
}

/// Take (task 132): the chain's in-game values into the system it uses for Resonite (the Dynamic Bone override,
/// opened and ticked, while VRChat is a target too; the Dynamic Bone box with only Resonite). The chain becomes
/// the user's Custom one. True when something changed.
fn take_chain(c: &Ctx, hook: &dyn InGame, chain: &mut PhysBoneChain) -> bool {
    let roots = resonite_roots(c, chain);
    let shown = shown_bones(c, chain);
    let mut d = bones_map::chain_settings(chain);
    let r = ChainRef {
        roots: &roots,
        bones: &shown,
    };
    if !hook.take(&r, &mut d) {
        return false;
    }
    chain.dynamic_bone = Some(d);
    chain.dynamic_bone_off = false;
    chain.kind = ChainKind::Custom;
    chain.origin = ChainOrigin::User;
    true
}

/// The project's chain that gives a Resonite chain on `root` with exactly the bones `below` under it (task 135):
/// Take on such a chain only in the game goes into it.
fn existing_chain(
    c: &Ctx,
    chains: &[PhysBoneChain],
    root: &str,
    below: &[String],
) -> Option<Existing> {
    let want: BTreeSet<&str> = below.iter().map(String::as_str).collect();
    chains.iter().enumerate().find_map(|(index, ch)| {
        if !resonite_roots(c, ch).iter().any(|r| r == root) {
            return None;
        }
        let mut has = chain_bones(c, root, &ch.ignored_bones);
        has.remove(root);
        (has.iter().map(String::as_str).collect::<BTreeSet<_>>() == want).then(|| Existing {
            index,
            settings: bones_map::chain_settings(ch),
            bones: shown_bones(c, ch),
        })
    })
}

/// A chain only the avatar in the world has, as a project chain (task 132): its root, the bones under it it does
/// not list left out, its values as the Resonite system's.
fn chain_from_game(c: &Ctx, nc: NewChain) -> PhysBoneChain {
    let below = bones_below(c, &nc.root);
    let ignored = below
        .iter()
        .filter(|b| !nc.bones.contains(b))
        .filter(|b| parent_of(c, b).is_some_and(|p| p == nc.root || nc.bones.contains(&p)))
        .cloned()
        .collect();
    PhysBoneChain {
        root_bone: nc.root,
        ignored_bones: ignored,
        kind: ChainKind::Custom,
        origin: ChainOrigin::User,
        settings: rules::preset(ChainKind::Custom),
        colliders: Vec::new(),
        resonite_per_child: false,
        dynamic_bone: Some(nc.settings),
        dynamic_bone_off: false,
    }
}

/// The collider as the live link's hook sees it, with its Resonite spheres (task 167).
fn collider_ref<'a>(
    chains: &[PhysBoneChain],
    k: &'a PhysBoneCollider,
    spheres: &'a [ColliderSphere],
) -> ColliderRef<'a> {
    ColliderRef {
        name: &k.name,
        bone: &k.bone,
        spheres,
        used: chains.iter().any(|ch| ch.colliders.contains(&k.name)),
    }
}

/// Take (task 167): the collider's in-game spheres into its own Resonite spheres (the override, opened and ticked,
/// while VRChat is a target too). True when something changed.
fn take_collider(hook: &dyn InGame, chains: &[PhysBoneChain], k: &mut PhysBoneCollider) -> bool {
    let old = bones_map::collider_spheres(k);
    let mut spheres = old.clone();
    if !hook.take_collider(&collider_ref(chains, k, &old), &mut spheres) {
        return false;
    }
    k.resonite_spheres = Some(spheres);
    k.resonite_spheres_off = false;
    true
}

/// The project's collider that is just this sphere on this bone (within a tenth of a millimetre).
fn same_collider(
    colliders: &[PhysBoneCollider],
    bone: &str,
    sphere: &ColliderSphere,
) -> Option<String> {
    let near = |a: f32, b: f32| (a - b).abs() <= 1e-4;
    colliders
        .iter()
        .filter(|k| k.bone == bone)
        .find(|k| {
            matches!(bones_map::collider_spheres(k).as_slice(), [s]
                if near(s.radius, sphere.radius)
                    && s.offset.iter().zip(sphere.offset).all(|(a, b)| near(*a, b)))
        })
        .map(|k| k.name.clone())
}

/// A collider only the avatar in the world has, as a project collider: a sphere, which both platforms have; the
/// project's chains that are the world's chains naming it name it too.
fn collider_from_game(
    c: &Ctx,
    pb: &mut avipack_core::config::PhysBoneConfig,
    nc: NewCollider,
) -> PhysBoneCollider {
    let base = nc.name.trim();
    let base = if base.is_empty() { &nc.bone } else { base };
    let name = unique_name(base, |n| pb.colliders.iter().any(|k| k.name == n));
    for ch in &mut pb.chains {
        if resonite_roots(c, ch).iter().any(|r| nc.chains.contains(r)) {
            ch.colliders.push(name.clone());
            ch.origin = ChainOrigin::User;
        }
    }
    PhysBoneCollider {
        name,
        bone: nc.bone,
        shape: ColliderShape::Sphere {
            radius: nc.sphere.radius,
        },
        offset: nc.sphere.offset,
        resonite_spheres: None,
        resonite_spheres_off: false,
    }
}

/// Every bone below `root` (not the root itself), in armature order.
fn bones_below(c: &Ctx, root: &str) -> Vec<String> {
    below(c, root, |_| true)
        .into_iter()
        .map(|(b, _)| b)
        .collect()
}

/// The Dynamic Bone fields by their label key -> core's field name (task 132: the live link's in-game value after
/// each).
const DB_FIELDS: &[(&str, &str)] = &[
    ("config-db-inertia", "inertia"),
    ("config-db-inertia-force", "inertiaForce"),
    ("config-db-damping", "damping"),
    ("config-db-elasticity", "elasticity"),
    ("config-db-stiffness", "stiffness"),
    ("config-db-terminal-bones", "simulateTerminalBones"),
    ("config-db-bone-radius", "baseBoneRadius"),
    ("config-db-player-collision", "dynamicPlayerCollision"),
    ("config-db-own-body", "collideWithOwnBody"),
    ("config-db-head", "collideWithHead"),
    ("config-db-body", "collideWithBody"),
    ("config-db-left-hand", "collideWithLeftHand"),
    ("config-db-right-hand", "collideWithRightHand"),
    ("config-db-gravity", "gravity"),
    ("config-db-user-gravity", "useUserGravityDirection"),
    ("config-db-local-force", "localForce"),
    ("config-db-global-stretch", "globalStretch"),
    ("config-db-max-stretch-ratio", "maxStretchRatio"),
    ("config-db-stretch-restore", "stretchRestoreSpeed"),
    ("config-db-grabbable", "isGrabbable"),
    ("config-db-allow-steal", "allowSteal"),
    ("config-db-ignore-first-bone", "ignoreGrabOnFirstBone"),
    ("config-db-grab-tolerance", "grabRadiusTolerance"),
    ("config-db-grab-release", "grabReleaseDistance"),
    ("config-db-grab-slipping", "grabSlipping"),
    ("config-db-grab-end-bones", "grabTerminalBones"),
];

/// After a Dynamic Bone field (its label `key`): the value in the world, through the live link's hook (task 132).
/// Nothing for the PhysBone's fields or without the hook.
fn in_game(ui: &mut egui::Ui, c: &Ctx, key: &str, value: Field<'_>) {
    if let Some(hook) = c.in_game
        && let Some((_, field)) = DB_FIELDS.iter().find(|(k, _)| *k == key)
    {
        hook.value(ui, c.i18n, field, value);
    }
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
    ui.horizontal(|ui| {
        Slider::new(v, range.clone())
            .clamp(range)
            .decimals(decimals)
            .show(ui)
            .labelled_by(l.id);
        in_game(ui, c, key, Field::Num(v));
    });
    ui.end_row();
}

/// A labelled length in metres: the slider to 0.2 m, a typed value up to 10 m.
fn metres_row(ui: &mut egui::Ui, c: &Ctx, key: &str, v: &mut f32) {
    let l = c.label(ui, key);
    ui.horizontal(|ui| {
        metres(ui, v).labelled_by(l.id);
        in_game(ui, c, key, Field::Num(v));
    });
    ui.end_row();
}

/// A labelled checkbox row of a settings grid.
fn check_row(ui: &mut egui::Ui, c: &Ctx, key: &str, v: &mut bool) {
    let l = c.label(ui, key);
    ui.horizontal(|ui| {
        widgets::checkbox(ui, v, "").labelled_by(l.id);
        in_game(ui, c, key, Field::Bool(v));
    });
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
        in_game(ui, c, key, Field::Xyz(v));
    });
    ui.end_row();
}

/// A group heading and its grid.
fn group(ui: &mut egui::Ui, c: &Ctx, key: &str, body: impl FnOnce(&mut egui::Ui)) {
    widgets::heading(ui, c.tr(key));
    egui::Grid::new(key)
        .spacing(c.metrics.grid_spacing)
        .show(ui, body);
    widgets::half_gap(ui);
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
    ui.add_enabled_ui(enabled, |ui| curve_editor(ui, c, curve, name));
    ui.end_row();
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
            let mut rows = Rows::grid(ui, "bones", c.version, bones.len(), 3);
            for (bone, t) in bones {
                rows.row(ui, bone, |ui| {
                    let worked_out = DynamicBoneBone {
                        radius_modifier: radius.map_or(1.0, |cv| cv.eval(*t)),
                        collide: true,
                    };
                    let mut v = d.bones.get(bone).copied().unwrap_or(worked_out);
                    let old = v;
                    let l = ui.label(bone);
                    ui.push_id(("bone-radius", bone), |ui| {
                        ui.horizontal(|ui| {
                            Slider::new(&mut v.radius_modifier, 0.0..=2.0)
                                .clamp(0.0..=10.0)
                                .show(ui)
                                .labelled_by(l.id);
                            if let Some(hook) = c.in_game {
                                hook.bone_value(
                                    ui,
                                    c.i18n,
                                    bone,
                                    Field::Num(&mut v.radius_modifier),
                                );
                            }
                        });
                    });
                    ui.push_id(("bone-collide", bone), |ui| {
                        ui.horizontal(|ui| {
                            let name =
                                c.tr_args("config-db-collide-bone", &[("bone", bone.clone())]);
                            let r = widgets::checkbox(ui, &mut v.collide, "");
                            ui.ctx()
                                .accesskit_node_builder(r.id, |b| b.set_label(name.clone()));
                            r.on_hover_hint(&name);
                            if let Some(hook) = c.in_game {
                                hook.bone_value(ui, c.i18n, bone, Field::Bool(&mut v.collide));
                            }
                        });
                    });
                    if v != old {
                        d.bones.insert(bone.clone(), v);
                    }
                });
            }
            rows.end(ui);
        });
    widgets::half_gap(ui);
}

/// The bones of a chain below its root (left-out ones and what is under them left out), each with its place along
/// the chain: its depth below the root over the deepest depth (1 for the deepest).
fn chain_depths(c: &Ctx, chain: &PhysBoneChain) -> Vec<(String, f32)> {
    let ignored: BTreeSet<&str> = chain.ignored_bones.iter().map(String::as_str).collect();
    let list = below(c, &chain.root_bone, |b| !ignored.contains(b));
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
    // the avatar in the world (task 167): Take and Send under the collider's box; its values in the spheres' table
    if let Some(hook) = c.in_game.filter(|h| c.resonite() && h.active()) {
        let k = &pb.colliders[index];
        let spheres = bones_map::collider_spheres(k);
        let table = !c.unity() || k.spheres_used().is_some();
        widgets::half_gap(ui);
        if hook.collider_bar(ui, c.i18n, &collider_ref(&pb.chains, k, &spheres), table) {
            take_collider(hook, &pb.chains, &mut pb.colliders[index]);
        }
    }
    let collider = &mut pb.colliders[index];
    let name = collider.name.clone();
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
                        spheres_ui(ui, c, &name, sp);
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
            .show(ui, |ui| spheres_ui(ui, c, &name, &mut sp));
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

/// The Resonite spheres of the collider `name`: radius and centre each (with the value in the world after each, task
/// 167), a remove button, and "Add sphere".
fn spheres_ui(ui: &mut egui::Ui, c: &Ctx, name: &str, spheres: &mut Vec<ColliderSphere>) {
    if spheres.is_empty() {
        c.muted(ui, c.tr("config-collider-no-spheres"));
    }
    let mut remove = None;
    let in_game = |ui: &mut egui::Ui, i: usize, value: Field<'_>| {
        if let Some(hook) = c.in_game {
            hook.sphere_value(ui, c.i18n, name, i, value);
        }
    };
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
                    ui.horizontal(|ui| {
                        metres(ui, &mut sp.radius);
                        in_game(ui, i, Field::Num(&mut sp.radius));
                    });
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
                        in_game(ui, i, Field::Xyz(&mut sp.offset));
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
    let shown = ListOrder::resolve(order, len);
    let Some(at) = shown.iter().position(|i| *i == index) else {
        return;
    };
    let beyond = if down { &shown[at + 1..] } else { &shown[..at] };
    if beyond.iter().all(|i| hidden(*i)) {
        return;
    }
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
        // only hidden ones below: nothing would change to see, so nothing moves
        shift_past_hidden(&mut order, 3, 2, true, |i| i == 1);
        assert_eq!(ListOrder::resolve(&order, 3), [0, 2, 1]);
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
