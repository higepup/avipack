//! Resonite settings: the material shader for all materials and per material (doc/mapping.md, materials).

use avipack_core::config::{AvatarConfig, ResoniteShader};
use eframe::egui;

use super::labels::SHADERS;
use super::{Ctx, seg_choice, stale_list};
use crate::widgets::Section;

pub fn ui(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
    let r = &mut config.resonite;
    Section::new(c.tr("config-shader"))
        .tip(c.tr("config-resonite-hint"))
        .show(ui, |ui| {
            egui::Grid::new("shader-all")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    c.label(ui, "config-shader-all");
                    seg_choice(ui, c, &mut r.shader, &SHADERS);
                    ui.end_row();
                });
        });
    c.gap(ui);
    let materials = c.material_names();
    // `None` = same as all materials.
    let mut choices: Vec<(Option<ResoniteShader>, &str)> = vec![(None, "shader-same-as-all")];
    choices.extend(SHADERS.iter().map(|(s, k)| (Some(*s), *k)));
    Section::new(c.tr("config-shader-per-material")).show(ui, |ui| {
        if materials.is_empty() {
            c.muted(ui, c.tr("config-no-materials"));
        }
        egui::Grid::new("shaders")
            .spacing(c.metrics.grid_spacing)
            .show(ui, |ui| {
                for m in &materials {
                    ui.label(m);
                    let mut current = r.material_shaders.get(m).copied();
                    ui.push_id(m, |ui| {
                        if seg_choice(ui, c, &mut current, &choices) {
                            match current {
                                Some(s) => r.material_shaders.insert(m.clone(), s),
                                None => r.material_shaders.remove(m),
                            };
                        }
                    });
                    ui.end_row();
                }
            });
    });
    let stale: Vec<String> = r
        .material_shaders
        .keys()
        .filter(|m| !materials.contains(m))
        .cloned()
        .collect();
    if let Some(m) = stale_list(ui, c, "config-resonite-stale", &stale) {
        r.material_shaders.remove(&m);
    }
}
