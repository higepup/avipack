//! Resonite settings: the material shader for all materials and per material (doc/mapping.md, materials), the
//! context menu's page size (doc/mapping.md, toggles), and the avatar setup (doc/resonite_avatar.md, task 040):
//! what the app found for it, avatar protection, eye look and the blink keys, and which meshes are hidden in
//! first person.

use avipack_core::config::{
    AvatarConfig, Eyelid, FirstPerson, ResoniteConfig, ResoniteShader, ShapeKeyConfig,
    ShapeKeyPurpose, Viseme,
};
use avipack_core::resonite::avatar::{self, Missing};
use eframe::egui::{self, RichText};

use super::labels::{EYELIDS, SHADERS};
use super::{Ctx, seg_choice, stale_list};
use crate::widgets::{self, Dropdown, MenuEntry, Section};

/// The first person choices: `None` follows the rule.
const FIRST_PERSON: [(Option<FirstPerson>, &str); 3] = [
    (None, "first-person-auto"),
    (Some(FirstPerson::Hide), "first-person-hide"),
    (Some(FirstPerson::Show), "first-person-show"),
];

pub fn ui(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
    avatar_section(ui, c, config);
    c.gap(ui);
    first_person_section(ui, c, config);
    c.gap(ui);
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
    // materials only meshes that are Off use are hidden, their shader kept (task 072)
    let materials = c.shown_material_names();
    let model_materials = c.material_names();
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
        c.hidden_note(ui, model_materials.len() - materials.len());
    });
    c.gap(ui);
    Section::new(c.tr("config-resonite-menu"))
        .tip(c.tr("config-menu-page-size-hint"))
        .show(ui, |ui| {
            let mut size = r.page_size() as f32;
            let range = ResoniteConfig::MIN_MENU_PAGE_SIZE as f32
                ..=ResoniteConfig::MAX_MENU_PAGE_SIZE as f32;
            widgets::Slider::new(&mut size, range.clone())
                .clamp(range)
                .decimals(0)
                .label(c.tr("config-menu-page-size"))
                .show(ui);
            let size = size.round() as u32;
            if size != r.menu_page_size {
                r.menu_page_size = size;
            }
        });
    c.gap(ui);
    let stale: Vec<String> = r
        .material_shaders
        .keys()
        .filter(|m| !model_materials.contains(m))
        .cloned()
        .collect();
    if let Some(m) = stale_list(ui, c, "config-resonite-stale", &stale) {
        r.material_shaders.remove(&m);
    }
}

/// What the app found for the avatar setup, avatar protection, eye look and the blink keys.
fn avatar_section(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
    let missing = c
        .derived
        .map(|d| avatar::missing(config, None, d))
        .unwrap_or_else(|| vec![Missing::Humanoid]);
    let found = |m: Missing| !missing.contains(&m);
    let humanoid = found(Missing::Humanoid);
    let visemes = Viseme::ALL
        .iter()
        .filter(|v| {
            config
                .shape_keys
                .iter()
                .any(|k| k.purpose == ShapeKeyPurpose::Viseme { viseme: **v })
        })
        .count();
    let expressions = config
        .shape_keys
        .iter()
        .filter(|k| matches!(k.purpose, ShapeKeyPurpose::Expression { .. }))
        .count();
    let eye_bones = c
        .model()
        .and_then(|m| m.armature.as_ref())
        .and_then(|a| avipack_core::unity::meta::map_humanoid(a).0)
        .is_some_and(|map| {
            [
                avipack_core::unity::meta::Side::Left,
                avipack_core::unity::meta::Side::Right,
            ]
            .into_iter()
            .any(|s| {
                map.get(avipack_core::unity::meta::HumanBone::Limb(
                    s,
                    avipack_core::unity::meta::Limb::Eye,
                ))
                .is_some()
            })
        });
    let r = &mut config.resonite;
    Section::new(c.tr("config-resonite-avatar"))
        .tip(c.tr("config-resonite-avatar-hint"))
        .show(ui, |ui| {
            egui::Grid::new("avatar-found")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    let yes_no = |ui: &mut egui::Ui, ok: bool, warn: bool| {
                        let (text, color) = match (ok, warn) {
                            (true, _) => (c.tr("config-found-yes"), c.palette.success),
                            (false, true) => (c.tr("config-found-no"), c.palette.warning),
                            (false, false) => (c.tr("config-found-no"), c.palette.muted),
                        };
                        ui.label(RichText::new(text).color(color));
                    };
                    c.label(ui, "config-found-humanoid");
                    ui.horizontal(|ui| {
                        yes_no(ui, humanoid, true);
                        if !humanoid {
                            widgets::tip(ui, c.tr("config-found-humanoid-no-hint"));
                        }
                    });
                    ui.end_row();
                    c.label(ui, "config-found-eye-bones");
                    yes_no(ui, eye_bones, false);
                    ui.end_row();
                    c.label(ui, "config-found-visemes");
                    ui.label(c.tr_args(
                        "config-found-visemes-count",
                        &[("count", visemes.to_string())],
                    ));
                    ui.end_row();
                    c.label(ui, "config-found-expressions");
                    ui.label(expressions.to_string());
                    ui.end_row();
                });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                widgets::checkbox(
                    ui,
                    &mut r.avatar_protection,
                    c.tr("config-avatar-protection"),
                );
                widgets::tip(ui, c.tr("config-avatar-protection-hint"));
            });
            ui.horizontal(|ui| {
                widgets::checkbox(ui, &mut r.eye_look, c.tr("config-eye-look"));
                widgets::tip(ui, c.tr("config-eye-look-hint"));
            });
        });
    c.gap(ui);
    blink_section(ui, c, config);
}

/// The blink keys: the eyelid purposes Blink / Blink left / Blink right (shared with VRChat's Avatar Descriptor).
fn blink_section(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
    let keys: Vec<(String, String)> = c
        .model()
        .map(|m| {
            m.meshes
                .iter()
                .flat_map(|mesh| {
                    mesh.shape_keys
                        .iter()
                        .filter(|k| !k.separator)
                        .map(|k| (mesh.name.clone(), k.name.clone()))
                })
                .collect()
        })
        .unwrap_or_default();
    let label = |(m, k): &(String, String)| format!("{m} / {k}");
    Section::new(c.tr("config-blink-keys"))
        .tip(c.tr("config-blink-keys-hint"))
        .show(ui, |ui| {
            egui::Grid::new("blink-keys")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    for (eyelid, name) in &EYELIDS[..3] {
                        let mut current = config
                            .shape_keys
                            .iter()
                            .find(|k| k.purpose == ShapeKeyPurpose::Eyelid { eyelid: *eyelid })
                            .map(|k| (k.mesh.clone(), k.key.clone()));
                        c.label(ui, name);
                        let mut entries = vec![MenuEntry::item(None, c.tr("config-blink-none"))];
                        entries.extend(
                            keys.iter()
                                .map(|k| MenuEntry::item(Some(k.clone()), label(k))),
                        );
                        let shown = current
                            .as_ref()
                            .map_or_else(|| c.tr("config-blink-none"), label);
                        if Dropdown::new(("blink", *name), shown)
                            .width(240.0)
                            .search_hint(c.tr("config-search"))
                            .show(ui, &mut current, &entries)
                        {
                            set_eyelid(config, *eyelid, current);
                        }
                        ui.end_row();
                    }
                });
        });
}

/// Gives `eyelid` to the key `to` (none: to no key); the key that had it becomes unassigned.
fn set_eyelid(config: &mut AvatarConfig, eyelid: Eyelid, to: Option<(String, String)>) {
    let it = ShapeKeyPurpose::Eyelid { eyelid };
    for k in &mut config.shape_keys {
        if k.purpose == it {
            k.purpose = ShapeKeyPurpose::Unassigned;
        }
    }
    let Some((mesh, key)) = to else {
        return;
    };
    match config
        .shape_keys
        .iter_mut()
        .find(|k| k.mesh == mesh && k.key == key)
    {
        Some(k) => k.purpose = it,
        None => config.shape_keys.push(ShapeKeyConfig {
            default_value: 0.0,
            mesh,
            key,
            purpose: it,
        }),
    }
}

/// Per mesh whether what moves with the head is hidden in the wearer's own view.
fn first_person_section(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
    let meshes: Vec<String> = c
        .mesh_names()
        .into_iter()
        .filter(|m| !config.excluded_meshes.contains(m))
        .collect();
    let r = &mut config.resonite;
    Section::new(c.tr("config-first-person"))
        .tip(c.tr("config-first-person-hint"))
        .show(ui, |ui| {
            if meshes.is_empty() {
                c.muted(ui, c.tr("config-no-model"));
            }
            egui::Grid::new("first-person")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    for m in &meshes {
                        ui.label(m);
                        let mut current = r.first_person.get(m).copied();
                        ui.push_id(("first-person", m), |ui| {
                            if seg_choice(ui, c, &mut current, &FIRST_PERSON) {
                                match current {
                                    Some(f) => r.first_person.insert(m.clone(), f),
                                    None => r.first_person.remove(m),
                                };
                            }
                        });
                        ui.end_row();
                    }
                });
        });
    // Settings for meshes the model no longer has (copies follow their source and are not listed).
    let all = c.mesh_names();
    let stale: Vec<String> = r
        .first_person
        .keys()
        .filter(|m| !all.contains(m) && !config.clones.iter().any(|k| &k.name == *m))
        .cloned()
        .collect();
    if let Some(m) = stale_list(ui, c, "config-first-person-stale", &stale) {
        config.resonite.first_person.remove(&m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blink_key_moves_to_the_key_picked() {
        let mut config = AvatarConfig::default();
        let key = (String::from("Body"), String::from("Blink"));
        set_eyelid(&mut config, Eyelid::Blink, Some(key.clone()));
        assert_eq!(
            config.shape_keys[0].purpose,
            ShapeKeyPurpose::Eyelid {
                eyelid: Eyelid::Blink
            }
        );
        set_eyelid(
            &mut config,
            Eyelid::Blink,
            Some(("Body".into(), "Wink".into())),
        );
        assert_eq!(config.shape_keys[0].purpose, ShapeKeyPurpose::Unassigned);
        assert_eq!(config.shape_keys[1].key, "Wink");
        set_eyelid(&mut config, Eyelid::Blink, None);
        assert!(
            config
                .shape_keys
                .iter()
                .all(|k| k.purpose == ShapeKeyPurpose::Unassigned)
        );
    }
}
