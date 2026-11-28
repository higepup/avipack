//! Shape key purposes, per mesh and grouped by the Blender sections (doc/config.md, shape keys).

use avipack_core::config::{
    AvatarConfig, Eyelid, ShapeKeyConfig, ShapeKeyPurpose, ShapeKeyToggle, Slider, Viseme,
};
use eframe::egui;

use super::labels::{EYELIDS, VISEMES};
use super::{Ctx, choice_combo, remove_button, unit_slider};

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
            .default_open(true)
            .show(ui, |ui| {
                let mut section: Option<&str> = None;
                let mut first = true;
                for key in keys {
                    let s = key.section.as_deref();
                    if first || s != section {
                        section = s;
                        first = false;
                        ui.add_space(c.metrics.section_gap / 2.0);
                        match s {
                            Some(name) => {
                                ui.strong(c.tr_args("config-section", &[("name", name.into())]))
                            }
                            None => ui.strong(c.tr("config-section-none")),
                        };
                    }
                    ui.push_id(&key.name, |ui| {
                        key_row(ui, c, config, &mesh.name, &key.name, key.moves_vertices);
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
    mesh: &str,
    key: &str,
    moves_vertices: bool,
) {
    let index = config
        .shape_keys
        .iter()
        .position(|k| k.mesh == mesh && k.key == key);
    let mut purpose = index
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
        if choice_combo(ui, c, "purpose", &mut k, &KINDS) {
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
        if matches!(
            purpose,
            ShapeKeyPurpose::Viseme { .. } | ShapeKeyPurpose::Eyelid { .. }
        ) {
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
        match index {
            Some(i) => config.shape_keys[i].purpose = purpose,
            None => config.shape_keys.push(ShapeKeyConfig {
                mesh: mesh.to_owned(),
                key: key.to_owned(),
                purpose,
            }),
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
        ui.checkbox(&mut t.uv_discard, c.tr("config-uv-discard"))
            .on_hover_text(c.tr("config-uv-discard-hint"));
        ui.checkbox(&mut t.saved, c.tr("config-saved"))
            .on_hover_text(c.tr("config-saved-hint"));
    });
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
        });
    ui.checkbox(&mut s.saved, c.tr("config-saved"))
        .on_hover_text(c.tr("config-saved-hint"));
}
