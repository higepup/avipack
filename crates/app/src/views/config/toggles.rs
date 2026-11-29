//! Toggles with several targets, mesh on/off or material swaps, and their exclusive groups (doc/config.md).
//! Toggles on a single shape key are set on the key in the shape key tab. Per platform the user can set up the
//! toggles themselves, and per toggle choose the platforms it is built for (doc/config.md, excluding toggles).

use std::collections::BTreeSet;

use avipack_core::config::{AvatarConfig, Platform, Toggle, ToggleAction};
use eframe::egui;

use super::{Ctx, built_for, choice_combo, name_combo, remove_button, unique_name, unit_slider};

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

pub fn ui(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
    c.heading(ui, "config-toggles-heading");
    ui.weak(c.tr("config-toggles-hint"));
    for p in c.targets.platforms() {
        let mut own = config.own_toggles.get(p);
        if ui
            .checkbox(&mut own, c.tr(own_key(p)))
            .on_hover_text(c.tr("config-own-toggles-hint"))
            .changed()
        {
            config.own_toggles.set(p, own);
        }
    }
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

    let mut remove = None;
    for (i, toggle) in config.toggles.iter_mut().enumerate() {
        ui.push_id(("toggle", i), |ui| {
            ui.add_space(c.metrics.section_gap / 2.0);
            ui.group(|ui| {
                toggle_header(ui, c, toggle, &groups);
                if toggle.label.trim().is_empty()
                    || labels.iter().filter(|l| **l == toggle.label).count() > 1
                {
                    ui.colored_label(c.palette.error, c.tr("config-toggle-label-taken"));
                }
                actions_ui(ui, c, toggle, &meshes, &materials);
                if remove_button(ui, c) {
                    remove = Some(i);
                }
            });
        });
    }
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
    if let Some(i) = remove {
        config.toggles.remove(i);
    }
    if ui.button(c.tr("config-toggle-add")).clicked() {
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
    }
}

fn toggle_header(ui: &mut egui::Ui, c: &Ctx, toggle: &mut Toggle, groups: &BTreeSet<String>) {
    egui::Grid::new("toggle")
        .spacing(c.metrics.grid_spacing)
        .show(ui, |ui| {
            let l = ui.label(c.tr("config-label"));
            ui.text_edit_singleline(&mut toggle.label).labelled_by(l.id);
            ui.end_row();
            let l = ui.label(c.tr("config-menu"));
            ui.add(egui::TextEdit::singleline(&mut toggle.menu).hint_text(c.tr("config-menu-top")))
                .labelled_by(l.id);
            ui.end_row();
            let l = ui
                .label(c.tr("config-exclusive-group"))
                .on_hover_text(c.tr("config-exclusive-group-hint"));
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut toggle.exclusive_group)
                        .hint_text(c.tr("config-exclusive-none")),
                )
                .labelled_by(l.id);
                // Pick an existing group instead of typing it again.
                let others: Vec<&String> = groups
                    .iter()
                    .filter(|g| **g != toggle.exclusive_group)
                    .collect();
                if !others.is_empty() {
                    egui::ComboBox::from_id_salt("groups")
                        .selected_text(c.tr("config-exclusive-pick"))
                        .show_ui(ui, |ui| {
                            for g in others {
                                if ui.selectable_label(false, g).clicked() {
                                    toggle.exclusive_group = g.clone();
                                }
                            }
                        });
                }
            });
            ui.end_row();
        });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut toggle.default_on, c.tr("config-starts-on"));
        if c.unity() {
            ui.checkbox(&mut toggle.saved, c.tr("config-saved"))
                .on_hover_text(c.tr("config-saved-hint"));
        }
    });
    built_for(ui, c, &mut toggle.unity, &mut toggle.resonite);
}

fn actions_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    toggle: &mut Toggle,
    meshes: &[String],
    materials: &[String],
) {
    ui.strong(c.tr("config-actions"));
    if toggle.actions.is_empty() {
        ui.colored_label(c.palette.warning, c.tr("config-actions-none"));
    }
    let mut remove = None;
    for (i, action) in toggle.actions.iter_mut().enumerate() {
        ui.push_id(("action", i), |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut kind = action_kind(action);
                if choice_combo(ui, c, "kind", &mut kind, &ACTION_KINDS) {
                    *action = new_action(kind, action_mesh(action));
                }
                match action {
                    ToggleAction::Mesh { mesh, on } => {
                        name_combo(ui, c, "mesh", mesh, meshes);
                        ui.checkbox(on, c.tr("config-action-mesh-on"))
                            .on_hover_text(c.tr("config-action-mesh-on-hint"));
                    }
                    ToggleAction::ShapeKey {
                        mesh,
                        key,
                        off_value,
                        on_value,
                        uv_discard,
                    } => {
                        let models = c.mesh_names();
                        if name_combo(ui, c, "mesh", mesh, &models) {
                            key.clear();
                        }
                        name_combo(ui, c, "key", key, &c.shape_key_names(mesh));
                        let l = ui.label(c.tr("config-off-value"));
                        unit_slider(ui, off_value).labelled_by(l.id);
                        let l = ui.label(c.tr("config-on-value"));
                        unit_slider(ui, on_value).labelled_by(l.id);
                        if c.unity() {
                            ui.checkbox(uv_discard, c.tr("config-uv-discard"))
                                .on_hover_text(c.tr("config-uv-discard-hint"));
                        }
                    }
                    ToggleAction::Material {
                        mesh,
                        slot,
                        material,
                    } => {
                        let models = c.mesh_names();
                        if name_combo(ui, c, "mesh", mesh, &models) {
                            *slot = 0;
                        }
                        slot_combo(ui, c, mesh, slot);
                        ui.label(c.tr("config-action-material-to"));
                        name_combo(ui, c, "material", material, materials);
                    }
                }
                if remove_button(ui, c) {
                    remove = Some(i);
                }
            });
        });
    }
    if let Some(i) = remove {
        toggle.actions.remove(i);
    }
    if ui.button(c.tr("config-action-add")).clicked() {
        let mesh = meshes.first().cloned().unwrap_or_default();
        toggle.actions.push(new_action(ActionKind::Mesh, mesh));
    }
}

/// The material slots of a mesh, shown with the material in each.
fn slot_combo(ui: &mut egui::Ui, c: &Ctx, mesh: &str, slot: &mut u32) {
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
    egui::ComboBox::from_id_salt("slot")
        .selected_text(text(*slot as usize))
        .show_ui(ui, |ui| {
            for i in 0..slots.len() {
                ui.selectable_value(slot, i as u32, text(i));
            }
        });
}
