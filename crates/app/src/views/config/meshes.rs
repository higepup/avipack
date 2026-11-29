//! Meshes: which meshes are exported, their decimation, and decimated clones (doc/config.md).

use avipack_core::config::{AvatarConfig, Decimation, MeshClone};
use eframe::egui;

use super::{Ctx, name_combo, remove_button, unique_name};

/// Lowest share of triangles the UI offers.
const MIN_RATIO: f32 = 0.01;

pub fn ui(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
    c.heading(ui, "config-meshes-heading");
    ui.weak(c.tr("config-meshes-hint"));
    let Some(model) = c.model() else {
        ui.weak(c.tr("config-no-model"));
        return;
    };
    egui::Grid::new("meshes")
        .striped(true)
        .spacing(c.metrics.grid_spacing)
        .show(ui, |ui| {
            ui.strong(c.tr("config-mesh"));
            ui.strong(c.tr("config-vertices"));
            ui.strong(c.tr("config-triangles"));
            ui.strong(c.tr("config-decimation"));
            ui.strong(c.tr("config-triangles-kept"));
            ui.end_row();
            for mesh in &model.meshes {
                let mut export = !config.excluded_meshes.contains(&mesh.name);
                let r = ui.checkbox(&mut export, &mesh.name);
                if mesh.hidden {
                    r.on_hover_text(c.tr("config-mesh-hidden-hint"));
                }
                if export {
                    config.excluded_meshes.retain(|m| m != &mesh.name);
                } else if !config.excluded_meshes.contains(&mesh.name) {
                    config.excluded_meshes.push(mesh.name.clone());
                }
                ui.label(mesh.vertices.to_string());
                ui.label(mesh.triangles.to_string());
                let kept = decimation_ui(
                    ui,
                    c,
                    ("decimate", &mesh.name),
                    config.decimation.get(&mesh.name).cloned(),
                );
                match kept.clone() {
                    Some(d) => {
                        config.decimation.insert(mesh.name.clone(), d);
                    }
                    None => {
                        config.decimation.remove(&mesh.name);
                    }
                }
                let ratio = kept.map_or(1.0, |d| d.ratio);
                ui.label(((mesh.triangles as f32 * ratio).round() as u32).to_string());
                ui.end_row();
            }
        });

    // Names in the config the model no longer has.
    let names = c.mesh_names();
    let stale: Vec<String> = config
        .excluded_meshes
        .iter()
        .chain(config.decimation.keys())
        .filter(|m| !names.contains(m))
        .cloned()
        .collect();
    if !stale.is_empty() {
        ui.add_space(c.metrics.section_gap);
        ui.colored_label(c.palette.warning, c.tr("config-meshes-stale"));
        for m in stale {
            ui.horizontal(|ui| {
                ui.label(&m);
                if remove_button(ui, c) {
                    config.excluded_meshes.retain(|x| x != &m);
                    config.decimation.remove(&m);
                }
            });
        }
    }

    clones_ui(ui, c, config, &names);
}

/// A "decimate" checkbox and, when on, the share of triangles kept. Returns the new setting.
fn decimation_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    id: impl egui::AsIdSalt,
    current: Option<Decimation>,
) -> Option<Decimation> {
    let mut out = current;
    ui.push_id(id, |ui| {
        ui.horizontal(|ui| {
            let mut on = out.is_some();
            ui.checkbox(&mut on, c.tr("config-decimate"));
            match (on, &mut out) {
                (true, Some(d)) => {
                    ui.add(
                        egui::Slider::new(&mut d.ratio, MIN_RATIO..=1.0)
                            .max_decimals(2)
                            .text(c.tr("config-ratio")),
                    )
                    .on_hover_text(c.tr("config-ratio-hint"));
                }
                (true, None) => out = Some(Decimation { ratio: 0.5 }),
                (false, _) => out = None,
            }
        });
    });
    out
}

fn clones_ui(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig, meshes: &[String]) {
    c.heading(ui, "config-clones-heading");
    ui.weak(c.tr("config-clones-hint"));
    let mut remove = None;
    let mut renamed = Vec::new();
    let names: Vec<String> = config.clones.iter().map(|k| k.name.clone()).collect();
    for (i, clone) in config.clones.iter_mut().enumerate() {
        ui.push_id(("clone", i), |ui| {
            ui.horizontal_wrapped(|ui| {
                let l = ui.label(c.tr("config-clone-name"));
                let before = clone.name.clone();
                ui.text_edit_singleline(&mut clone.name).labelled_by(l.id);
                if clone.name != before {
                    renamed.push((before, clone.name.clone()));
                }
                ui.label(c.tr("config-clone-source"));
                name_combo(ui, c, "source", &mut clone.source, meshes);
                let d = decimation_ui(ui, c, "decimate", clone.decimation.clone());
                clone.decimation = d;
                ui.checkbox(&mut clone.enabled, c.tr("config-clone-enabled"))
                    .on_hover_text(c.tr("config-clone-enabled-hint"));
                if remove_button(ui, c) {
                    remove = Some(i);
                }
            });
            let dupes = names.iter().filter(|n| **n == clone.name).count() > 1
                || meshes.contains(&clone.name);
            if clone.name.trim().is_empty() || dupes {
                ui.colored_label(c.palette.error, c.tr("config-clone-name-taken"));
            }
        });
    }
    // A renamed copy stays removed in the variants that removed it.
    for (old, new) in renamed {
        for v in &mut config.variants {
            if v.removed.remove(&old) {
                v.removed.insert(new.clone());
            }
        }
    }
    if let Some(i) = remove {
        config.clones.remove(i);
    }
    if ui
        .add_enabled(
            !meshes.is_empty(),
            egui::Button::new(c.tr("config-clone-add")),
        )
        .clicked()
    {
        let source = meshes[0].clone();
        let base = c.tr_args("config-clone-default-name", &[("mesh", source.clone())]);
        let name = unique_name(&base, |n| {
            meshes.iter().any(|m| m == n) || config.clones.iter().any(|k| k.name == n)
        });
        config.clones.push(MeshClone {
            name,
            source,
            decimation: Some(Decimation { ratio: 0.5 }),
            enabled: false,
        });
    }
}
