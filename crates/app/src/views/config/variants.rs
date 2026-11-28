//! Variants: the base avatar minus what each one removes (meshes, mesh copies), its toggle start states and the
//! targets it is built for (doc/config.md; doc/specification.md: Unity prefab variants, one Resonite package
//! each).

use std::collections::{BTreeMap, BTreeSet};

use avipack_core::config::{AvatarConfig, MeshClone, ShapeKeyPurpose, Variant};
use eframe::egui;

use super::{Ctx, choice_combo, remove_button, unique_name};

/// An override: keep the base state, or force on / off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Override {
    Base,
    On,
    Off,
}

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
    let meshes = c.mesh_names();
    let clones = config.clones.clone();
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
                removed_ui(ui, c, variant, &meshes, &clones);
                toggle_overrides(ui, c, variant, &toggles);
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
            removed: BTreeSet::new(),
            toggle_defaults: BTreeMap::new(),
            unity: true,
            resonite: true,
        });
    }
}

/// One "remove" checkbox per mesh and copy; a kept copy whose source is removed shows in its place.
fn removed_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    variant: &mut Variant,
    meshes: &[String],
    clones: &[MeshClone],
) {
    egui::CollapsingHeader::new(c.tr_args(
        "config-variant-removed",
        &[("count", variant.removed.len().to_string())],
    ))
    .id_salt("removed")
    .default_open(false)
    .show(ui, |ui| {
        ui.weak(c.tr("config-variant-removed-hint"));
        let stale: Vec<String> = variant
            .removed
            .iter()
            .filter(|m| !meshes.contains(m) && !clones.iter().any(|k| &k.name == *m))
            .cloned()
            .collect();
        egui::Grid::new("removed")
            .spacing(c.metrics.grid_spacing)
            .show(ui, |ui| {
                for m in meshes {
                    remove_row(ui, c, variant, m, None);
                }
                for k in clones {
                    let note = (variant.keeps(&k.name) && !variant.keeps(&k.source)).then(|| {
                        c.tr_args("config-variant-stands-in", &[("mesh", k.source.clone())])
                    });
                    remove_row(ui, c, variant, &k.name, note);
                }
            });
        for m in stale {
            ui.horizontal(|ui| {
                ui.label(c.tr_args("config-name-missing", &[("name", m.clone())]));
                if remove_button(ui, c) {
                    variant.removed.remove(&m);
                }
            });
        }
    });
}

fn remove_row(ui: &mut egui::Ui, c: &Ctx, variant: &mut Variant, name: &str, note: Option<String>) {
    let mut removed = !variant.keeps(name);
    ui.label(name);
    let r = ui.checkbox(&mut removed, c.tr("config-variant-remove"));
    if r.changed() {
        if removed {
            variant.removed.insert(name.to_owned());
        } else {
            variant.removed.remove(name);
        }
    }
    match note {
        Some(n) => ui.weak(n),
        None => ui.label(String::new()),
    };
    ui.end_row();
}

fn toggle_overrides(ui: &mut egui::Ui, c: &Ctx, variant: &mut Variant, toggles: &[String]) {
    egui::CollapsingHeader::new(c.tr("config-variant-toggles"))
        .id_salt("toggles")
        .default_open(false)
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
