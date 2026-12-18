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
    AvatarConfig, ChainKind, ChainOrigin, ColliderShape, ListOrder, PhysBoneChain,
    PhysBoneCollider, PhysBoneSettings,
};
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
}

/// Settings copied from a chain or a collider: the whole entry, so fields added later come along.
#[derive(Clone, Debug)]
enum Clip {
    Chain(PhysBoneChain),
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
            let kind = rules::chain_kind(root).unwrap_or(ChainKind::Other);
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
                Subject {
                    name: ch.root_bone.clone(),
                    key: format!("chain {i}"),
                    bones: chain_bones(c, &ch.root_bone, &ch.ignored_bones),
                    colliders: ch
                        .colliders
                        .iter()
                        .filter_map(|n| pb.colliders.iter().find(|k| &k.name == n))
                        .collect(),
                }
            }
            Picked::Collider(i) if i < pb.colliders.len() => {
                let k = &pb.colliders[i];
                Subject {
                    name: k.name.clone(),
                    key: format!("collider {i}"),
                    bones: BTreeSet::from([k.bone.clone()]),
                    colliders: vec![k],
                }
            }
            _ => Subject {
                name: c.tr("physbone-preview-all"),
                key: "all".into(),
                bones: BTreeSet::new(),
                colliders: Vec::new(),
            },
        };
        self.preview.ui(ui, c, &subject, outer);
    }

    /// The lines the preview draws now (bones, highlighted, colliders), for the tests.
    #[cfg(test)]
    pub fn preview_edges(&self) -> [usize; 3] {
        self.preview.edges()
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
                    let note = parent_of(c, &ch.root_bone)
                        .map(|p| c.tr_args("config-chain-under", &[("bone", p)]))
                        .unwrap_or_default();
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
                    let note = c.tr(SHAPES[shape_of(&k.shape) as usize].1);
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
                    if self.chain_ui(ui, c, chain, &bones, &names, guess) {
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
                kind: ChainKind::Other,
                origin: ChainOrigin::User,
                settings: rules::preset(ChainKind::Other),
                colliders: Vec::new(),
                resonite_per_child: false,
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
            Act::Copy(Picked::Chain(i)) => self.clip = Some(Clip::Chain(pb.chains[i].clone())),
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
                        ..from.clone()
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

    /// One chain. Returns true when it is to be deleted.
    fn chain_ui(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        chain: &mut PhysBoneChain,
        bones: &[String],
        colliders: &[String],
        guess: Guess,
    ) -> bool {
        let before = chain.clone();
        let mut detected = false;
        let title = if chain.root_bone.is_empty() {
            c.tr("config-chain-new")
        } else {
            chain.root_bone.clone()
        };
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
                                // A new root: its guessed type and values.
                                let g = self.guess(c, &chain.root_bone);
                                chain.kind = g.0;
                                chain.settings = g.1;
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
                            if seg_choice(ui, c, &mut chain.kind, &CHAIN_KINDS) {
                                chain.settings = rules::preset(chain.kind);
                            }
                            let same = chain.kind == guess.0 && chain.settings == guess.1;
                            if widgets::button_enabled(ui, !same, c.tr("config-chain-detect"))
                                .clicked()
                            {
                                chain.kind = guess.0;
                                chain.settings = guess.1.clone();
                                detected = true;
                            }
                            widgets::tip(ui, c.tr("config-chain-detect-hint"));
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
        c.gap(ui);
        Section::new(c.tr("config-chain-movement"))
            .tip(c.tr("config-chain-movement-hint"))
            .show(ui, |ui| settings_ui(ui, c, &mut chain.settings));
        c.gap(ui);
        // Bones left out (those under the root) and the colliders the chain collides with.
        let below = bones_below(c, &chain.root_bone);
        let all_bones = &mut self.all_bones;
        let chain_cell = std::cell::RefCell::new(&mut *chain);
        widgets::columns2(
            ui,
            false,
            |ui| {
                let chain = &mut *chain_cell.borrow_mut();
                Section::new(c.tr("config-chain-left-out"))
                    .tip(c.tr("config-chain-ignore-hint"))
                    .show(ui, |ui| {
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
                    });
            },
            |ui| {
                let chain = &mut *chain_cell.borrow_mut();
                Section::new(c.tr("config-chain-colliders")).show(ui, |ui| {
                    if colliders.is_empty() {
                        c.muted(ui, c.tr("config-chain-no-colliders"));
                    }
                    ui.horizontal_wrapped(|ui| {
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
                });
            },
        );
        if bones.contains(&chain.root_bone) {
            chain.ignored_bones.retain(|b| below.contains(b));
        }
        chain.colliders.retain(|n| colliders.contains(n));
        if detected {
            chain.origin = guess.2;
        } else if *chain != before {
            chain.origin = ChainOrigin::User;
        }
        delete
    }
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

fn settings_ui(ui: &mut egui::Ui, c: &Ctx, s: &mut PhysBoneSettings) {
    let cell = std::cell::RefCell::new(s);
    widgets::columns2(
        ui,
        false,
        |ui| {
            let s = &mut *cell.borrow_mut();
            egui::Grid::new("movement-a")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    for (key, value) in [
                        ("config-pb-pull", &mut s.pull),
                        ("config-pb-spring", &mut s.spring),
                        ("config-pb-stiffness", &mut s.stiffness),
                        ("config-pb-gravity", &mut s.gravity),
                    ] {
                        let l = c.label(ui, key);
                        Slider::new(value, 0.0..=1.0)
                            .label(String::new())
                            .show(ui)
                            .labelled_by(l.id);
                        ui.end_row();
                    }
                });
        },
        |ui| {
            let s = &mut *cell.borrow_mut();
            egui::Grid::new("movement-b")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    let l = c.label(ui, "config-pb-radius");
                    Slider::new(&mut s.radius, 0.0..=0.2)
                        .clamp(0.0..=10.0)
                        .decimals(3)
                        .show(ui)
                        .labelled_by(l.id);
                    ui.end_row();
                    let l = c.label(ui, "config-pb-max-stretch");
                    Slider::new(&mut s.max_stretch, 0.0..=1.0)
                        .clamp(0.0..=5.0)
                        .show(ui)
                        .labelled_by(l.id);
                    ui.end_row();
                    let l = c.label(ui, "config-pb-grabbing");
                    widgets::checkbox(ui, &mut s.allow_grabbing, "").labelled_by(l.id);
                    ui.end_row();
                    let l = c.label(ui, "config-pb-self-collision");
                    widgets::checkbox(ui, &mut s.allow_self_collision, "").labelled_by(l.id);
                    ui.end_row();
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
                            ColliderShape::Plane if c.resonite() => {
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
