//! Resonite settings, in tabs (doc/ui.md, Resonite): the avatar setup (doc/resonite_avatar.md, task 040: what the
//! app found for it, avatar protection, eye look and the blink keys), which meshes are hidden in first person, the
//! material shader for all materials and per material (doc/mapping.md, materials), the context menu's page size
//! (doc/mapping.md, toggles), and the avatar standard's variables (task 087).

use std::collections::BTreeSet;

use avipack_core::config::{
    AvatarConfig, AvatarStandard, Eyelid, FirstPerson, ResoniteConfig, ResoniteShader,
    ShapeKeyConfig, ShapeKeyPurpose, Viseme,
};
use avipack_core::resonite::avatar::{self, Missing};
use avipack_core::resonite::standard::{self, Context, Entry, Key};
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

/// The tabs of the Resonite part (doc/ui.md, Resonite).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Avatar,
    FirstPerson,
    Materials,
    Menu,
    Standards,
}

impl Tab {
    pub const ALL: [Tab; 5] = [
        Tab::Avatar,
        Tab::FirstPerson,
        Tab::Materials,
        Tab::Menu,
        Tab::Standards,
    ];

    fn key(self) -> &'static str {
        match self {
            Tab::Avatar => "resonite-tab-avatar",
            Tab::FirstPerson => "resonite-tab-first-person",
            Tab::Materials => "resonite-tab-materials",
            Tab::Menu => "resonite-tab-menu",
            Tab::Standards => "resonite-tab-standards",
        }
    }
}

/// The open tab and which long lists of the standard are open.
#[derive(Default)]
pub struct State {
    tab: Tab,
    open: BTreeSet<Context>,
}

impl State {
    pub fn ui(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for t in Tab::ALL {
                if widgets::tab(ui, &c.tr(t.key()), self.tab == t).clicked() {
                    self.tab = t;
                }
            }
        });
        c.gap(ui);
        match self.tab {
            Tab::Avatar => avatar_section(ui, c, config),
            Tab::FirstPerson => first_person_section(ui, c, config),
            Tab::Materials => materials_tab(ui, c, config),
            Tab::Menu => menu_tab(ui, c, config),
            Tab::Standards => standards_tab(ui, c, config, &mut self.open),
        }
    }
}

/// The shader for all materials and per material.
fn materials_tab(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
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
    // Shaders of materials the model no longer has are kept, not listed (task 073): a material that comes back
    // gets its old shader.
}

/// The context menu's page size.
fn menu_tab(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
    let r = &mut config.resonite;
    Section::new(c.tr("config-resonite-menu"))
        .icon(crate::widgets::Icon::Folder)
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
}

/// The context's title and ⓘ keys.
fn context_keys(ctx: Context) -> (&'static str, &'static str) {
    match ctx {
        Context::Avatar => ("standard-avatar", "standard-avatar-hint"),
        Context::Materials => ("standard-materials", "standard-materials-hint"),
        Context::Renderers => ("standard-renderers", "standard-renderers-hint"),
        Context::Bones => ("standard-bones", "standard-bones-hint"),
        Context::BodyNodes => ("standard-body-nodes", "standard-body-nodes-hint"),
        Context::Menu => ("standard-menu", "standard-menu-hint"),
    }
}

/// What an entry points at, for the overview.
fn target_text(c: &Ctx, key: &Key) -> String {
    match key {
        Key::Root => c.tr("standard-target-root"),
        Key::Name => c.tr("standard-target-name"),
        Key::Systems => c.tr("standard-target-systems"),
        Key::Material(m) => m
            .clone()
            .unwrap_or_else(|| c.tr("standard-target-no-material")),
        Key::Renderer(m) | Key::Bone(m) => m.clone(),
        Key::BodyNode { bone, .. } => bone.clone(),
        Key::Menu => c.tr("standard-target-menu"),
    }
}

/// Lists of more entries than this start closed.
const LONG_LIST: usize = 12;

/// The avatar standard: what the package exposes, by context, each context and entry switchable, every name
/// editable (doc/resonite_avatar.md, avatar standard).
fn standards_tab(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    open: &mut BTreeSet<Context>,
) {
    let found = c
        .derived
        .map(|d| standard::Found::of(config, d))
        .unwrap_or_default();
    let s = &mut config.resonite.standard;
    let entries = standard::entries(s, &found);
    Section::new(c.tr("standard-title"))
        .tip(c.tr("standard-hint"))
        .show(ui, |ui| {
            widgets::checkbox(ui, &mut s.enabled, c.tr("standard-enabled"));
            let count = entries.iter().filter(|e| e.on).count();
            c.muted(ui, c.tr_count("standard-count", count));
        });
    for ctx in Context::ALL {
        let list: Vec<&Entry> = entries.iter().filter(|e| e.context == ctx).collect();
        if list.is_empty() {
            continue;
        }
        c.gap(ui);
        let (title, hint) = context_keys(ctx);
        let long = list.len() > LONG_LIST;
        let count = c.tr_count("standard-variables", list.len());
        ui.push_id(("standard", ctx), |ui| {
            Section::new(c.tr(title))
                .tip(c.tr(hint))
                .note(RichText::new(count.clone()).color(c.palette.muted))
                .show(ui, |ui| {
                    ui.add_enabled_ui(s.enabled, |ui| {
                        widgets::checkbox(ui, ctx.switch(s), c.tr("standard-context-on"));
                    });
                    let group_on = s.enabled && ctx.on(s);
                    if !long {
                        ui.add_enabled_ui(group_on, |ui| entry_grid(ui, c, s, ctx, &list));
                        return;
                    }
                    // a long list (bones) starts closed
                    let is_open = open.contains(&ctx);
                    let label = c.tr(if is_open {
                        "standard-hide-list"
                    } else {
                        "standard-show-list"
                    });
                    if widgets::button(ui, label).clicked() {
                        if is_open {
                            open.remove(&ctx);
                        } else {
                            open.insert(ctx);
                        }
                    }
                    if is_open {
                        ui.add_enabled_ui(group_on, |ui| entry_grid(ui, c, s, ctx, &list));
                    }
                });
        });
    }
}

/// One row per entry: on, the variable name (empty: the standard's), its type and what it points at.
fn entry_grid(ui: &mut egui::Ui, c: &Ctx, s: &mut AvatarStandard, ctx: Context, list: &[&Entry]) {
    egui::Grid::new(("standard-grid", ctx))
        .spacing(c.metrics.grid_spacing)
        .show(ui, |ui| {
            c.muted(ui, "");
            c.muted(ui, c.tr("standard-column-variable"));
            c.muted(ui, c.tr("standard-column-type"));
            c.muted(ui, c.tr("standard-column-target"));
            ui.end_row();
            for e in list {
                let switch = ui.push_id(&e.default_name, |ui| {
                    let mut on = !s.off.contains(&e.default_name);
                    let r = widgets::checkbox(ui, &mut on, "");
                    // read out (and found by tests) by the variable it switches
                    r.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::accesskit::Role::CheckBox,
                            true,
                            on,
                            &e.default_name,
                        )
                    });
                    if r.changed() {
                        if on {
                            s.off.remove(&e.default_name);
                        } else {
                            s.off.insert(e.default_name.clone());
                        }
                    }
                    r.id
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{}/", standard::SPACE)).color(c.palette.muted));
                    let mut name = s.names.get(&e.default_name).cloned().unwrap_or_default();
                    let r = ui.push_id(("name", &e.default_name), |ui| {
                        widgets::text_field(ui, &mut name, &e.default_name, 220.0, false)
                            .labelled_by(switch.inner)
                    });
                    if r.inner.changed() {
                        if name.trim().is_empty() || name == e.default_name {
                            s.names.remove(&e.default_name);
                        } else {
                            s.names.insert(e.default_name.clone(), name);
                        }
                    }
                    if e.name != e.default_name && !s.names.contains_key(&e.default_name) {
                        // a name the standard's rules changed (characters it doesn't allow)
                        c.muted(ui, e.name.clone());
                    }
                });
                ui.label(RichText::new(e.kind.type_name()).color(c.palette.muted));
                ui.label(target_text(c, &e.key));
                ui.end_row();
            }
        });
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
        .icon(crate::widgets::Icon::Avatar)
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
        .icon(crate::widgets::Icon::ShapeKey)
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
            bake: false,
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
