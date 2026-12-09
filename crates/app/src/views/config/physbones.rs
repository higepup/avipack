//! PhysBone chains and colliders (doc/config.md, physbones; doc/mapping.md for Resonite), as a list and the
//! picked chain or collider. A chain shows where its root bone sits (the path down from the top bone, its parent
//! highlighted), its Type (picking one sets the movement values to that type's defaults) and Detect, which puts the
//! type and every value back to the app's guess. Editing a chain marks it as the user's (`origin: user`). Both
//! lists can be put in the user's order (display only: `listOrder`, doc/config.md).

use std::collections::HashMap;

use avipack_core::config::{
    AvatarConfig, ChainKind, ChainOrigin, ColliderShape, ListOrder, PhysBoneChain,
    PhysBoneCollider, PhysBoneSettings,
};
use avipack_core::rules;
use eframe::egui::{self, RichText};

use super::labels::{self, CHAIN_KINDS};
use super::{
    Ctx, Side, can_move, error_line, list_row, move_buttons, name_dropdown, seg_choice, split,
    unique_name,
};
use crate::widgets::{self, Section, Slider};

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
        let picked = self.picked;
        split(ui, c, |ui, side| match side {
            Side::List => {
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
                    if list_row(ui, ("chain", i), &name, &note, picked == Picked::Chain(i))
                        .clicked()
                    {
                        pick = Some(Picked::Chain(i));
                    }
                }
                c.hidden_note(ui, chain_off.iter().filter(|o| **o).count());
                add_chain =
                    widgets::link(ui, !bones.is_empty(), c.tr("config-chain-add")).clicked();
                widgets::rule(ui);
                for &i in &collider_order {
                    let k = &pb.colliders[i];
                    let text = c.tr_args("config-collider-item", &[("name", k.name.clone())]);
                    let note = c.tr(SHAPES[shape_of(&k.shape) as usize].1);
                    if list_row(
                        ui,
                        ("collider", i),
                        &text,
                        &note,
                        picked == Picked::Collider(i),
                    )
                    .clicked()
                    {
                        pick = Some(Picked::Collider(i));
                    }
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
                        pb.chains.remove(i);
                        ListOrder::removed(&mut order.chains, i);
                        self.picked = Picked::None;
                    }
                }
                Picked::Collider(i) => {
                    if collider_ui(ui, c, pb, i, &bones) {
                        let gone = pb.colliders.remove(i).name;
                        ListOrder::removed(&mut order.colliders, i);
                        for chain in &mut pb.chains {
                            chain.colliders.retain(|n| *n != gone);
                        }
                        self.picked = Picked::None;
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
}
