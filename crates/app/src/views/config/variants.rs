//! Variants: overrides on the base avatar (meshes shown / hidden, toggle start states) and the targets each one
//! is built for (doc/config.md; doc/specification.md: Unity prefab variants, one Resonite package each).

use std::collections::BTreeMap;

use avipack_core::config::{AvatarConfig, ShapeKeyPurpose, Variant};
use eframe::egui;

use super::{Ctx, choice_combo, remove_button, unique_name};

/// An override: keep the base state, or force on / off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Override {
    Base,
    On,
    Off,
}

const MESH_CHOICES: [(Override, &str); 3] = [
    (Override::Base, "override-base"),
    (Override::On, "override-shown"),
    (Override::Off, "override-hidden"),
];

const TOGGLE_CHOICES: [(Override, &str); 3] = [
    (Override::Base, "override-base"),
    (Override::On, "override-on"),
    (Override::Off, "override-off"),
];

/// A tri-state combo over one entry of an override map.
fn override_row(
    ui: &mut egui::Ui,
    c: &Ctx,
    map: &mut BTreeMap<String, bool>,
    name: &str,
    choices: &[(Override, &str)],
) {
    let mut o = match map.get(name) {
        None => Override::Base,
        Some(true) => Override::On,
        Some(false) => Override::Off,
    };
    ui.label(name);
    if choice_combo(ui, c, name, &mut o, choices) {
        match o {
            Override::Base => map.remove(name),
            Override::On => map.insert(name.to_owned(), true),
            Override::Off => map.insert(name.to_owned(), false),
        };
    }
    ui.end_row();
}

/// Toggle ids a variant can set: toggle labels, then shape key toggles as `<mesh>/<key>`.
fn toggle_ids(config: &AvatarConfig) -> Vec<String> {
    let mut ids: Vec<String> = config.toggles.iter().map(|t| t.label.clone()).collect();
    ids.extend(
        config
            .shape_keys
            .iter()
            .filter(|k| matches!(k.purpose, ShapeKeyPurpose::Toggle(_)))
            .map(|k| format!("{}/{}", k.mesh, k.key)),
    );
    ids
}

pub fn ui(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
    c.heading(ui, "config-variants-heading");
    ui.weak(c.tr("config-variants-hint"));
    let mut meshes = c.mesh_names();
    meshes.extend(config.clones.iter().map(|k| k.name.clone()));
    let toggles = toggle_ids(config);
    let names: Vec<String> = config.variants.iter().map(|v| v.name.clone()).collect();

    let mut remove = None;
    for (i, variant) in config.variants.iter_mut().enumerate() {
        ui.push_id(("variant", i), |ui| {
            ui.add_space(c.metrics.section_gap / 2.0);
            ui.group(|ui| {
                ui.horizontal_wrapped(|ui| {
                    let l = ui.label(c.tr("config-variant-name"));
                    ui.text_edit_singleline(&mut variant.name).labelled_by(l.id);
                    ui.checkbox(&mut variant.unity, c.tr("config-variant-unity"));
                    ui.checkbox(&mut variant.resonite, c.tr("config-variant-resonite"));
                    if remove_button(ui, c) {
                        remove = Some(i);
                    }
                });
                if variant.name.trim().is_empty()
                    || names.iter().filter(|n| **n == variant.name).count() > 1
                {
                    ui.colored_label(c.palette.error, c.tr("config-variant-name-taken"));
                }
                if !variant.unity && !variant.resonite {
                    ui.colored_label(c.palette.warning, c.tr("config-variant-no-target"));
                }
                variant_overrides(ui, c, variant, &meshes, &toggles);
            });
        });
    }
    if let Some(i) = remove {
        config.variants.remove(i);
    }
    if ui.button(c.tr("config-variant-add")).clicked() {
        let name = unique_name(&c.tr("config-variant-default-name"), |n| {
            config.variants.iter().any(|v| v.name == n)
        });
        config.variants.push(Variant {
            name,
            meshes: BTreeMap::new(),
            toggle_defaults: BTreeMap::new(),
            unity: true,
            resonite: true,
        });
    }
}

fn variant_overrides(
    ui: &mut egui::Ui,
    c: &Ctx,
    variant: &mut Variant,
    meshes: &[String],
    toggles: &[String],
) {
    egui::CollapsingHeader::new(c.tr("config-variant-meshes"))
        .id_salt("meshes")
        .default_open(true)
        .show(ui, |ui| {
            egui::Grid::new("meshes")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    let stale: Vec<String> = variant
                        .meshes
                        .keys()
                        .filter(|m| !meshes.contains(m))
                        .cloned()
                        .collect();
                    for m in meshes.iter().chain(&stale) {
                        override_row(ui, c, &mut variant.meshes, m, &MESH_CHOICES);
                    }
                });
        });
    egui::CollapsingHeader::new(c.tr("config-variant-toggles"))
        .id_salt("toggles")
        .default_open(true)
        .show(ui, |ui| {
            if toggles.is_empty() && variant.toggle_defaults.is_empty() {
                ui.weak(c.tr("config-variant-no-toggles"));
                return;
            }
            egui::Grid::new("toggles")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    let stale: Vec<String> = variant
                        .toggle_defaults
                        .keys()
                        .filter(|t| !toggles.contains(t))
                        .cloned()
                        .collect();
                    for t in toggles.iter().chain(&stale) {
                        override_row(ui, c, &mut variant.toggle_defaults, t, &TOGGLE_CHOICES);
                    }
                });
        });
}
