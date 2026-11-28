//! Resonite settings: the material shader for all materials and per material (doc/mapping.md, materials).

use avipack_core::config::{AvatarConfig, ResoniteShader};
use eframe::egui;

use super::labels::SHADERS;
use super::{Ctx, choice_combo, remove_button};

pub fn ui(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
    c.heading(ui, "config-resonite-heading");
    ui.weak(c.tr("config-resonite-hint"));
    let r = &mut config.resonite;
    ui.horizontal_wrapped(|ui| {
        ui.label(c.tr("config-shader-all"));
        choice_combo(ui, c, "shader", &mut r.shader, &SHADERS);
    });

    c.heading(ui, "config-shader-per-material");
    let materials = c.material_names();
    if materials.is_empty() {
        ui.weak(c.tr("config-no-materials"));
    }
    // `None` = same as all materials.
    let mut choices: Vec<(Option<ResoniteShader>, &str)> = vec![(None, "shader-same-as-all")];
    choices.extend(SHADERS.iter().map(|(s, k)| (Some(*s), *k)));
    egui::Grid::new("shaders")
        .spacing(c.metrics.grid_spacing)
        .show(ui, |ui| {
            for m in &materials {
                ui.label(m);
                let mut current = r.material_shaders.get(m).copied();
                if choice_combo(ui, c, ("material", m), &mut current, &choices) {
                    match current {
                        Some(s) => r.material_shaders.insert(m.clone(), s),
                        None => r.material_shaders.remove(m),
                    };
                }
                ui.end_row();
            }
        });
    let stale: Vec<String> = r
        .material_shaders
        .keys()
        .filter(|m| !materials.contains(m))
        .cloned()
        .collect();
    if !stale.is_empty() {
        ui.colored_label(c.palette.warning, c.tr("config-resonite-stale"));
        for m in stale {
            ui.horizontal(|ui| {
                ui.label(&m);
                if remove_button(ui, c) {
                    r.material_shaders.remove(&m);
                }
            });
        }
    }
}
