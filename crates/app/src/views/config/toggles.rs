//! Toggles with several targets, mesh on/off or material swaps, and their exclusive groups (doc/config.md), as a
//! list and the picked toggle's settings. Toggles on a single shape key are set on the key in the shape key part.
//! Per platform the user can set up the toggles themselves, and per toggle choose the platforms it is built for
//! (doc/config.md, excluding toggles).

use std::collections::BTreeSet;

use avipack_core::config::{AvatarConfig, ListOrder, Platform, Toggle, ToggleAction};
use eframe::egui::{self, RichText};

use super::{
    Ctx, Side, can_move, choice_dropdown, error_line, left_out, list_row, made_for, move_buttons,
    name_dropdown, seg_choice, split, unique_name,
};
use crate::widgets::{self, Dropdown, MenuEntry, Section};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActionKind {
    Mesh,
    ShapeKey,
    Material,
}

const ACTION_KINDS: [(ActionKind, &str); 3] = [
    (ActionKind::Mesh, "action-mesh"),
    (ActionKind::ShapeKey, "action-shape-key"),
    (ActionKind::Material, "action-material"),
];

fn action_kind(a: &ToggleAction) -> ActionKind {
    match a {
        ToggleAction::Mesh { .. } => ActionKind::Mesh,
        ToggleAction::ShapeKey { .. } => ActionKind::ShapeKey,
        ToggleAction::Material { .. } => ActionKind::Material,
    }
}

fn action_mesh(a: &ToggleAction) -> String {
    match a {
        ToggleAction::Mesh { mesh, .. }
        | ToggleAction::ShapeKey { mesh, .. }
        | ToggleAction::Material { mesh, .. } => mesh.clone(),
    }
}

/// A new action of `kind`, keeping the mesh of the one it replaces.
fn new_action(kind: ActionKind, mesh: String) -> ToggleAction {
    match kind {
        ActionKind::Mesh => ToggleAction::Mesh { mesh, on: true },
        ActionKind::ShapeKey => ToggleAction::ShapeKey {
            mesh,
            key: String::new(),
            off_value: 0.0,
            on_value: 1.0,
            uv_discard: false,
        },
        ActionKind::Material => ToggleAction::Material {
            mesh,
            slot: 0,
            material: String::new(),
        },
    }
}

/// The Fluent key of the "set up toggles myself" switch of a platform.
fn own_key(p: Platform) -> &'static str {
    match p {
        Platform::Unity => "config-own-toggles-unity",
        Platform::Resonite => "config-own-toggles-resonite",
    }
}

/// The toggle shown on the right.
#[derive(Default)]
pub struct State {
    selected: usize,
}

impl State {
    pub fn ui(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
        // Per platform: the user sets up all toggles there.
        ui.horizontal_wrapped(|ui| {
            for p in c.targets.platforms() {
                let mut own = config.own_toggles.get(p);
                if widgets::checkbox(ui, &mut own, c.tr(own_key(p))).changed() {
                    config.own_toggles.set(p, own);
                }
            }
            widgets::tip(ui, c.tr("config-own-toggles-hint"));
        });
        c.gap(ui);
        // Meshes and clones can be turned on and off.
        let mut meshes = c.mesh_names();
        meshes.extend(config.clones.iter().map(|k| k.name.clone()));
        let materials = c.material_names();
        let groups: BTreeSet<String> = config
            .toggles
            .iter()
            .map(|t| t.exclusive_group.clone())
            .filter(|g| !g.is_empty())
            .collect();
        let labels: Vec<String> = config.toggles.iter().map(|t| t.label.clone()).collect();
        if self.selected >= config.toggles.len() {
            self.selected = config.toggles.len().saturating_sub(1);
        }

        // The list in the user's order (display only: the menus follow `toggles`, doc/config.md, list order).
        let order = ListOrder::resolve(&config.list_order.toggles, config.toggles.len());
        let mut pick = None;
        let mut add = false;
        let mut remove = false;
        let mut move_down = None;
        split(ui, c, |ui, side| match side {
            Side::List => {
                for &i in &order {
                    let t = &config.toggles[i];
                    let note = c.tr_args(
                        "config-toggle-actions",
                        &[("count", t.actions.len().to_string())],
                    );
                    if list_row(ui, ("toggle", i), &t.label, &note, i == self.selected).clicked() {
                        pick = Some(i);
                    }
                }
                add = widgets::link(ui, true, c.tr("config-toggle-add")).clicked();
                if order.len() > 1 {
                    widgets::rule(ui);
                    move_down = move_buttons(ui, c, can_move(&order, Some(self.selected)));
                }
            }
            Side::Detail => match config.toggles.get_mut(self.selected) {
                None => {
                    c.muted(ui, c.tr("config-toggles-none"));
                }
                Some(toggle) => {
                    remove = toggle_ui(ui, c, toggle, &groups, &labels, &meshes, &materials);
                }
            },
        });
        // A renamed toggle keeps its start states in the variants (they refer to it by label).
        for (old, t) in labels.iter().zip(&config.toggles) {
            if *old != t.label && !labels.contains(&t.label) {
                for v in &mut config.variants {
                    if let Some(on) = v.toggle_defaults.remove(old) {
                        v.toggle_defaults.insert(t.label.clone(), on);
                    }
                }
            }
        }
        if let Some(down) = move_down {
            let len = config.toggles.len();
            ListOrder::shift(&mut config.list_order.toggles, len, self.selected, down);
        }
        if remove && self.selected < config.toggles.len() {
            config.toggles.remove(self.selected);
            ListOrder::removed(&mut config.list_order.toggles, self.selected);
        }
        if let Some(i) = pick {
            self.selected = i;
        }
        if add {
            let label = unique_name(&c.tr("config-toggle-default-label"), |n| {
                config.toggles.iter().any(|t| t.label == n)
            });
            config.toggles.push(Toggle {
                label,
                menu: String::new(),
                default_on: false,
                exclusive_group: String::new(),
                saved: true,
                unity: true,
                resonite: true,
                actions: Vec::new(),
            });
            self.selected = config.toggles.len() - 1;
        }
    }
}

/// The picked toggle. Returns true when it is to be deleted.
fn toggle_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    toggle: &mut Toggle,
    groups: &BTreeSet<String>,
    labels: &[String],
    meshes: &[String],
    materials: &[String],
) -> bool {
    let out = left_out(c, toggle.unity, toggle.resonite);
    let mut s = Section::new(toggle.label.clone())
        .tip(c.tr("config-toggles-hint"))
        .action(c.tr("config-delete"));
    if !out.is_empty() {
        s = s.note(
            RichText::new(c.tr_args("config-left-out", &[("platforms", out)]))
                .color(c.palette.muted),
        );
    }
    let delete = s
        .show(ui, |ui| {
            egui::Grid::new("toggle")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    let l = c.label(ui, "config-label");
                    ui.vertical(|ui| {
                        widgets::text_field(
                            ui,
                            &mut toggle.label,
                            "",
                            c.metrics.field_width,
                            false,
                        )
                        .labelled_by(l.id);
                        if toggle.label.trim().is_empty()
                            || labels.iter().filter(|l| **l == toggle.label).count() > 1
                        {
                            error_line(ui, c, "config-toggle-label-taken");
                        }
                    });
                    ui.end_row();
                    let l = c.label(ui, "config-menu");
                    widgets::text_field(
                        ui,
                        &mut toggle.menu,
                        &c.tr("config-menu-top"),
                        c.metrics.field_width,
                        false,
                    )
                    .labelled_by(l.id);
                    ui.end_row();
                    let l = c.label(ui, "config-exclusive-group");
                    ui.horizontal(|ui| {
                        widgets::text_field(
                            ui,
                            &mut toggle.exclusive_group,
                            &c.tr("config-exclusive-none"),
                            c.metrics.field_width * 0.7,
                            false,
                        )
                        .labelled_by(l.id);
                        // Pick an existing group instead of typing it again.
                        let others: Vec<MenuEntry<String>> = groups
                            .iter()
                            .filter(|g| **g != toggle.exclusive_group)
                            .map(|g| MenuEntry::item(g.clone(), g.clone()))
                            .collect();
                        if !others.is_empty() {
                            Dropdown::new("groups", c.tr("config-exclusive-pick"))
                                .width(100.0)
                                .show(ui, &mut toggle.exclusive_group, &others);
                        }
                        widgets::tip(ui, c.tr("config-exclusive-group-hint"));
                    });
                    ui.end_row();
                    c.label(ui, "config-starts");
                    seg_choice(
                        ui,
                        c,
                        &mut toggle.default_on,
                        &[(false, "config-off"), (true, "config-on")],
                    );
                    ui.end_row();
                    c.label(ui, "config-built-for");
                    made_for(
                        ui,
                        c,
                        &mut toggle.unity,
                        &mut toggle.resonite,
                        true,
                        [None, None],
                    );
                    ui.end_row();
                });
        })
        .action_clicked;
    c.gap(ui);
    // What only one platform uses.
    let platforms: Vec<Platform> = c.targets.platforms().collect();
    let column = |ui: &mut egui::Ui, p: Platform, toggle: &mut Toggle| {
        Section::untitled().show(ui, |ui| {
            widgets::heading(ui, c.tr(super::platform_key(p)));
            match p {
                Platform::Unity => {
                    widgets::checkbox(ui, &mut toggle.saved, c.tr("config-saved-worlds"))
                        .on_hover_text(c.tr("config-saved-hint"));
                }
                Platform::Resonite => {
                    ui.label(RichText::new("—").color(c.palette.disabled));
                }
            }
        });
    };
    if platforms.len() == 2 {
        let t = std::cell::RefCell::new(&mut *toggle);
        widgets::columns2(
            ui,
            false,
            |ui| column(ui, Platform::Unity, &mut t.borrow_mut()),
            |ui| column(ui, Platform::Resonite, &mut t.borrow_mut()),
        );
    } else {
        column(ui, platforms[0], toggle);
    }
    c.gap(ui);
    Section::new(c.tr("config-actions"))
        .tip(c.tr("config-actions-hint"))
        .show(ui, |ui| actions_ui(ui, c, toggle, meshes, materials));
    delete
}

fn actions_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    toggle: &mut Toggle,
    meshes: &[String],
    materials: &[String],
) {
    if toggle.actions.is_empty() {
        ui.colored_label(c.palette.warning, c.tr("config-actions-none"));
    }
    let mut remove = None;
    let models = c.mesh_names();
    let w = c.metrics.dropdown_width;
    for (i, action) in toggle.actions.iter_mut().enumerate() {
        ui.push_id(("action", i), |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut kind = action_kind(action);
                if choice_dropdown(ui, c, "kind", &mut kind, &ACTION_KINDS, w) {
                    *action = new_action(kind, action_mesh(action));
                }
                match action {
                    ToggleAction::Mesh { mesh, on } => {
                        name_dropdown(ui, c, "mesh", mesh, meshes, w);
                        widgets::checkbox(ui, on, c.tr("config-action-mesh-on"))
                            .on_hover_text(c.tr("config-action-mesh-on-hint"));
                    }
                    ToggleAction::ShapeKey {
                        mesh,
                        key,
                        off_value,
                        on_value,
                        uv_discard,
                    } => {
                        if name_dropdown(ui, c, "mesh", mesh, &models, w) {
                            key.clear();
                        }
                        name_dropdown(ui, c, "key", key, &c.shape_key_names(mesh), w);
                        widgets::unit_slider(ui, off_value, c.tr("config-off"));
                        widgets::unit_slider(ui, on_value, c.tr("config-on"));
                        if c.unity() {
                            widgets::checkbox(ui, uv_discard, c.tr("config-uv-discard"))
                                .on_hover_text(c.tr("config-uv-discard-hint"));
                        }
                    }
                    ToggleAction::Material {
                        mesh,
                        slot,
                        material,
                    } => {
                        if name_dropdown(ui, c, "mesh", mesh, &models, w) {
                            *slot = 0;
                        }
                        slot_dropdown(ui, c, mesh, slot);
                        c.label(ui, "config-action-material-to");
                        name_dropdown(ui, c, "material", material, materials, w);
                    }
                }
                if widgets::close_button(ui, &c.tr("config-remove")).clicked() {
                    remove = Some(i);
                }
            });
        });
    }
    if let Some(i) = remove {
        toggle.actions.remove(i);
    }
    if widgets::link(ui, true, c.tr("config-action-add")).clicked() {
        let mesh = meshes.first().cloned().unwrap_or_default();
        toggle.actions.push(new_action(ActionKind::Mesh, mesh));
    }
}

/// The material slots of a mesh, shown with the material in each.
fn slot_dropdown(ui: &mut egui::Ui, c: &Ctx, mesh: &str, slot: &mut u32) {
    let slots: Vec<Option<String>> = c
        .model()
        .and_then(|m| m.meshes.iter().find(|m| m.name == mesh))
        .map(|m| m.material_slots.clone())
        .unwrap_or_default();
    let text = |i: usize| {
        let material = slots
            .get(i)
            .cloned()
            .flatten()
            .unwrap_or_else(|| c.tr("config-slot-empty"));
        c.tr_args(
            "config-slot",
            &[("index", i.to_string()), ("material", material)],
        )
    };
    let entries: Vec<MenuEntry<u32>> = (0..slots.len())
        .map(|i| MenuEntry::item(i as u32, text(i)))
        .collect();
    Dropdown::new("slot", text(*slot as usize))
        .width(c.metrics.dropdown_width)
        .show(ui, slot, &entries);
}
