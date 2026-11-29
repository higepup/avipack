//! Shape key purposes, per mesh and grouped by the Blender sections (doc/config.md, shape keys).

use std::collections::HashMap;

use avipack_core::config::{
    AvatarConfig, Eyelid, ShapeKeyConfig, ShapeKeyPurpose, ShapeKeyToggle, Slider, Viseme,
};
use eframe::egui;

use super::labels::{EYELIDS, VISEMES};
use super::{Ctx, built_for, choice_combo, remove_button, unit_slider};

/// The purpose without its settings, for the combo box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Unassigned,
    Ignored,
    Viseme,
    Eyelid,
    Toggle,
    Slider,
}

const KINDS: [(Kind, &str); 6] = [
    (Kind::Unassigned, "purpose-unassigned"),
    (Kind::Ignored, "purpose-ignored"),
    (Kind::Viseme, "purpose-viseme"),
    (Kind::Eyelid, "purpose-eyelid"),
    (Kind::Toggle, "purpose-toggle"),
    (Kind::Slider, "purpose-slider"),
];

fn kind(p: &ShapeKeyPurpose) -> Kind {
    match p {
        ShapeKeyPurpose::Unassigned => Kind::Unassigned,
        ShapeKeyPurpose::Ignored => Kind::Ignored,
        ShapeKeyPurpose::Viseme { .. } => Kind::Viseme,
        ShapeKeyPurpose::Eyelid { .. } => Kind::Eyelid,
        ShapeKeyPurpose::Toggle(_) => Kind::Toggle,
        ShapeKeyPurpose::Slider(_) => Kind::Slider,
    }
}

/// A fresh purpose of a kind; a viseme / eyelid gets the first one not used yet.
fn purpose_of(kind: Kind, config: &AvatarConfig) -> ShapeKeyPurpose {
    let used = |p: &ShapeKeyPurpose| config.shape_keys.iter().any(|k| &k.purpose == p);
    match kind {
        Kind::Unassigned => ShapeKeyPurpose::Unassigned,
        Kind::Ignored => ShapeKeyPurpose::Ignored,
        Kind::Viseme => {
            let viseme = Viseme::ALL
                .into_iter()
                .find(|v| !used(&ShapeKeyPurpose::Viseme { viseme: *v }))
                .unwrap_or(Viseme::Sil);
            ShapeKeyPurpose::Viseme { viseme }
        }
        Kind::Eyelid => {
            let eyelid = EYELIDS
                .iter()
                .map(|(e, _)| *e)
                .find(|e| !used(&ShapeKeyPurpose::Eyelid { eyelid: *e }))
                .unwrap_or(Eyelid::Blink);
            ShapeKeyPurpose::Eyelid { eyelid }
        }
        Kind::Toggle => ShapeKeyPurpose::Toggle(ShapeKeyToggle::default()),
        Kind::Slider => ShapeKeyPurpose::Slider(Slider::default()),
    }
}

pub fn ui(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig, filter: &mut String) {
    c.heading(ui, "config-shape-keys-heading");
    ui.weak(c.tr("config-shape-keys-hint"));
    let Some(model) = c.model() else {
        ui.weak(c.tr("config-no-model"));
        return;
    };
    ui.horizontal(|ui| {
        let l = ui.label(c.tr("config-filter"));
        ui.text_edit_singleline(filter).labelled_by(l.id);
    });
    let needle = filter.trim().to_lowercase();
    // Groups start closed (opening hundreds of rows at once is slow); a filter opens the groups with matches.
    let open = (!needle.is_empty()).then_some(true);
    // Where each key's settings are in the config, looked up once per frame instead of once per row.
    let mut index: HashMap<(String, String), usize> = config
        .shape_keys
        .iter()
        .enumerate()
        .map(|(i, k)| ((k.mesh.clone(), k.key.clone()), i))
        .collect();
    let mut any = false;
    for mesh in &model.meshes {
        let keys: Vec<_> = mesh
            .shape_keys
            .iter()
            .filter(|k| !k.separator)
            .filter(|k| needle.is_empty() || k.name.to_lowercase().contains(&needle))
            .collect();
        if keys.is_empty() {
            continue;
        }
        any = true;
        let title = c.tr_args(
            "config-shape-keys-mesh",
            &[
                ("mesh", mesh.name.clone()),
                ("count", keys.len().to_string()),
            ],
        );
        egui::CollapsingHeader::new(title)
            .id_salt(("shape-keys", &mesh.name))
            .default_open(false)
            .open(open)
            .show(ui, |ui| {
                // Keys in a row with the same section form one group, in model order.
                let mut groups: Vec<(Option<&str>, Vec<_>)> = Vec::new();
                for key in keys {
                    let s = key.section.as_deref();
                    match groups.last_mut() {
                        Some((last, list)) if *last == s => list.push(key),
                        _ => groups.push((s, vec![key])),
                    }
                }
                for (n, (section, keys)) in groups.into_iter().enumerate() {
                    let count = keys.len().to_string();
                    let title = match section {
                        Some(name) => {
                            c.tr_args("config-section", &[("name", name.into()), ("count", count)])
                        }
                        None => c.tr_args("config-section-none", &[("count", count)]),
                    };
                    egui::CollapsingHeader::new(title)
                        .id_salt(("section", n))
                        .default_open(false)
                        .open(open)
                        .show(ui, |ui| {
                            for key in keys {
                                ui.push_id(&key.name, |ui| {
                                    key_row(
                                        ui,
                                        c,
                                        config,
                                        &mut index,
                                        &mesh.name,
                                        &key.name,
                                        key.moves_vertices,
                                    );
                                });
                            }
                        });
                }
            });
    }
    if !any {
        ui.weak(c.tr("config-shape-keys-none"));
    }

    // Keys in the config the model no longer has.
    let stale: Vec<(String, String)> = config
        .shape_keys
        .iter()
        .filter(|k| !c.shape_key_names(&k.mesh).contains(&k.key))
        .map(|k| (k.mesh.clone(), k.key.clone()))
        .collect();
    if !stale.is_empty() {
        ui.add_space(c.metrics.section_gap);
        ui.colored_label(c.palette.warning, c.tr("config-shape-keys-stale"));
        for (mesh, key) in stale {
            ui.horizontal(|ui| {
                ui.label(c.tr_args(
                    "config-shape-key-on-mesh",
                    &[("mesh", mesh.clone()), ("key", key.clone())],
                ));
                if remove_button(ui, c) {
                    config
                        .shape_keys
                        .retain(|k| !(k.mesh == mesh && k.key == key));
                }
            });
        }
    }
}

fn key_row(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    index: &mut HashMap<(String, String), usize>,
    mesh: &str,
    key: &str,
    moves_vertices: bool,
) {
    let at = index.get(&(mesh.to_owned(), key.to_owned())).copied();
    let mut purpose = at
        .map(|i| config.shape_keys[i].purpose.clone())
        .unwrap_or(ShapeKeyPurpose::Unassigned);
    let before = purpose.clone();

    ui.horizontal_wrapped(|ui| {
        ui.label(key);
        if !moves_vertices {
            ui.weak(c.tr("config-shape-key-moves-nothing"))
                .on_hover_text(c.tr("config-shape-key-moves-nothing-hint"));
        }
        let mut k = kind(&purpose);
        // Visemes and eyelids are Avatar Descriptor settings: Unity only (a key that has one keeps it).
        let kinds: Vec<(Kind, &str)> = KINDS
            .iter()
            .filter(|(o, _)| c.unity() || *o == k || !matches!(o, Kind::Viseme | Kind::Eyelid))
            .copied()
            .collect();
        if choice_combo(ui, c, "purpose", &mut k, &kinds) {
            purpose = purpose_of(k, config);
        }
        match &mut purpose {
            ShapeKeyPurpose::Viseme { viseme } => {
                choice_combo(ui, c, "viseme", viseme, &VISEMES);
            }
            ShapeKeyPurpose::Eyelid { eyelid } => {
                choice_combo(ui, c, "eyelid", eyelid, &EYELIDS);
            }
            _ => {}
        }
        if c.unity()
            && matches!(
                purpose,
                ShapeKeyPurpose::Viseme { .. } | ShapeKeyPurpose::Eyelid { .. }
            )
        {
            let twice = config
                .shape_keys
                .iter()
                .any(|o| o.purpose == purpose && !(o.mesh == mesh && o.key == key));
            if twice {
                ui.colored_label(c.palette.warning, c.tr("config-purpose-used-twice"));
            }
        }
    });
    match &mut purpose {
        ShapeKeyPurpose::Toggle(t) => {
            ui.indent("toggle", |ui| toggle_settings(ui, c, t));
        }
        ShapeKeyPurpose::Slider(s) => {
            ui.indent("slider", |ui| slider_settings(ui, c, s));
        }
        _ => {}
    }

    if purpose != before {
        match at {
            Some(i) => config.shape_keys[i].purpose = purpose,
            None => {
                index.insert((mesh.to_owned(), key.to_owned()), config.shape_keys.len());
                config.shape_keys.push(ShapeKeyConfig {
                    mesh: mesh.to_owned(),
                    key: key.to_owned(),
                    purpose,
                });
            }
        }
    }
}

fn toggle_settings(ui: &mut egui::Ui, c: &Ctx, t: &mut ShapeKeyToggle) {
    egui::Grid::new("settings")
        .spacing(c.metrics.grid_spacing)
        .show(ui, |ui| {
            let l = ui.label(c.tr("config-label"));
            ui.add(egui::TextEdit::singleline(&mut t.label).hint_text(c.tr("config-label-auto")))
                .labelled_by(l.id);
            ui.end_row();
            let l = ui.label(c.tr("config-menu"));
            ui.add(egui::TextEdit::singleline(&mut t.menu).hint_text(c.tr("config-menu-auto")))
                .labelled_by(l.id);
            ui.end_row();
            let l = ui.label(c.tr("config-off-value"));
            unit_slider(ui, &mut t.off_value).labelled_by(l.id);
            ui.end_row();
            let l = ui.label(c.tr("config-on-value"));
            unit_slider(ui, &mut t.on_value).labelled_by(l.id);
            ui.end_row();
        });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut t.default_on, c.tr("config-starts-on"));
        if c.unity() {
            ui.checkbox(&mut t.uv_discard, c.tr("config-uv-discard"))
                .on_hover_text(c.tr("config-uv-discard-hint"));
            ui.checkbox(&mut t.saved, c.tr("config-saved"))
                .on_hover_text(c.tr("config-saved-hint"));
        }
    });
    built_for(ui, c, &mut t.unity, &mut t.resonite);
}

fn slider_settings(ui: &mut egui::Ui, c: &Ctx, s: &mut Slider) {
    egui::Grid::new("settings")
        .spacing(c.metrics.grid_spacing)
        .show(ui, |ui| {
            let l = ui.label(c.tr("config-label"));
            ui.add(egui::TextEdit::singleline(&mut s.label).hint_text(c.tr("config-label-key")))
                .labelled_by(l.id);
            ui.end_row();
            let l = ui.label(c.tr("config-menu"));
            ui.add(egui::TextEdit::singleline(&mut s.menu).hint_text(c.tr("config-menu-auto")))
                .labelled_by(l.id);
            ui.end_row();
            let l = ui.label(c.tr("config-default-value"));
            unit_slider(ui, &mut s.default_value).labelled_by(l.id);
            ui.end_row();
            if c.resonite() {
                let l = ui
                    .label(c.tr("config-resonite-step"))
                    .on_hover_text(c.tr("config-resonite-step-hint"));
                ui.add(
                    egui::DragValue::new(&mut s.resonite_step)
                        .speed(0.01)
                        .range(0.01..=1.0)
                        .max_decimals(3),
                )
                .labelled_by(l.id);
                ui.end_row();
            }
        });
    if c.unity() {
        ui.checkbox(&mut s.saved, c.tr("config-saved"))
            .on_hover_text(c.tr("config-saved-hint"));
    }
    built_for(ui, c, &mut s.unity, &mut s.resonite);
}
