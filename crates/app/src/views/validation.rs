use avipack_core::config::{AvatarConfig, Platform, Variant};
use avipack_core::derived::{DerivedData, TextureRole};
use avipack_core::textures::repack::{self, Plan, Shader, Slot};
use avipack_i18n::FluentArgs;
use eframe::egui::{self, RichText};

use super::config::textures::{match_text, role_key};
use super::config::variants::{BaseMode, base_mode, grouped, kept};
use super::{View, platform_key};
use crate::state::AppState;
use crate::theme::{self, Palette};
use crate::widgets::{self, Section};

/// The Validation tab (doc/ui.md, design: validation): one box per variant, the base first, with its meshes (the
/// ones not in it greyed and struck through) and per platform what it comes out as; then per material where its
/// textures come from and which texture slots of each platform's shader they fill (`textures::repack::plan`).
/// Numbers that need unfinished parts (performance rank, Resonite menu items) say "not yet".
#[derive(Default)]
pub struct Validation {
    /// The texture plan, for the revision and config it was made for.
    plan: Option<(u64, AvatarConfig, Plan)>,
}

/// Fluent key of a shader's name.
fn shader_key(s: Shader) -> &'static str {
    match s {
        Shader::Poiyomi => "shader-poiyomi",
        Shader::XiexeToon => "shader-xiexe",
        Shader::PbsMetallic => "shader-pbs-metallic",
        Shader::PbsSpecular => "shader-pbs-specular",
    }
}

/// Fluent key of a slot's name in a shader.
fn slot_key(shader: Shader, slot: Slot) -> &'static str {
    match (shader, slot) {
        (Shader::PbsMetallic | Shader::PbsSpecular, Slot::BaseColor) => "slot-albedo",
        (_, Slot::BaseColor) => "slot-main",
        (_, Slot::Normal) => "slot-normal",
        (Shader::Poiyomi, Slot::Metallic) => "slot-reflections",
        (Shader::XiexeToon, Slot::Metallic) => "slot-metallic-gloss",
        (Shader::PbsMetallic, Slot::Metallic) => "slot-metallic",
        (Shader::PbsSpecular, Slot::Metallic) => "slot-specular",
        (_, Slot::Emission) => "slot-emission",
        (_, Slot::Occlusion) => "slot-occlusion",
        (_, Slot::Height) => "slot-height",
        (_, Slot::OutlineMask) => "slot-outline-mask",
        (_, Slot::ShadowRampMask) => "slot-shadow-ramp",
    }
}

/// What a variant (or the base, `None`) comes out as on one platform.
struct Numbers {
    triangles: u32,
    materials: usize,
}

fn numbers(
    derived: &DerivedData,
    config: &AvatarConfig,
    platform: Platform,
    variant: Option<&Variant>,
) -> Numbers {
    let Some(model) = &derived.model else {
        return Numbers {
            triangles: 0,
            materials: 0,
        };
    };
    let removed = config.removed_for(platform, variant);
    let mut triangles = 0;
    let mut materials = 0;
    for m in &model.meshes {
        let (mode, ratio) = base_mode(config, &m.name);
        if mode == BaseMode::Off || removed.contains(&m.name) {
            continue;
        }
        triangles += kept(m.triangles, ratio);
        materials += m.material_slots.len();
    }
    for k in &config.clones {
        let Some(src) = model.meshes.iter().find(|m| m.name == k.source) else {
            continue;
        };
        if !config.clone_shown(k, variant)
            || removed.contains(&k.name)
            || base_mode(config, &k.source).0 == BaseMode::Off
        {
            continue;
        }
        let ratio = k.decimation.as_ref().map_or(1.0, |d| d.ratio);
        triangles += kept(src.triangles, ratio);
        materials += src.material_slots.len();
    }
    Numbers {
        triangles,
        materials,
    }
}

impl View for Validation {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let Some(open) = &state.project else {
            return;
        };
        let p = theme::palette(ui);
        let tr = |k: &str| state.i18n.tr(k);
        let (Some(config), Some(derived)) = (&open.config, &open.derived) else {
            ui.label(RichText::new(tr("config-not-derived")).color(p.muted));
            return;
        };
        let gap = theme::metrics(ui.ctx()).section_gap;
        let name = if config.name.trim().is_empty() {
            open.project.info().name.clone()
        } else {
            config.name.clone()
        };
        let variants: Vec<Option<&Variant>> = std::iter::once(None)
            .chain(config.variants.iter().map(Some))
            .collect();
        for (i, v) in variants.into_iter().enumerate() {
            ui.push_id(("variant", i), |ui| {
                self.variant_box(ui, state, &p, derived, config, &name, v);
            });
            ui.add_space(gap);
        }
        let fresh = self
            .plan
            .as_ref()
            .is_some_and(|(r, c, _)| *r == state.revision && c == config);
        if !fresh {
            self.plan = Some((
                state.revision,
                config.clone(),
                repack::plan(derived, config),
            ));
        }
        let plan = &self.plan.as_ref().expect("made above").2;
        textures_box(ui, state, &p, derived, config, plan);
    }
}

impl Validation {
    #[allow(clippy::too_many_arguments)]
    fn variant_box(
        &self,
        ui: &mut egui::Ui,
        state: &AppState,
        p: &Palette,
        derived: &DerivedData,
        config: &AvatarConfig,
        name: &str,
        variant: Option<&Variant>,
    ) {
        let tr = |k: &str| state.i18n.tr(k);
        let title = variant.map_or_else(|| tr("variant-base"), |v| v.name.clone());
        Section::new(title).show(ui, |ui| {
            // Every mesh and copy; the ones not in this variant greyed and struck through.
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(tr("validation-meshes")).color(p.muted));
                let meshes: Vec<String> = derived
                    .model
                    .as_ref()
                    .map(|m| {
                        m.meshes
                            .iter()
                            .map(|m| m.name.clone())
                            .filter(|m| base_mode(config, m).0 != BaseMode::Off)
                            .collect()
                    })
                    .unwrap_or_default();
                for m in &meshes {
                    let kept = variant.is_none_or(|v| v.keeps(m));
                    ui.label(if kept {
                        RichText::new(m)
                    } else {
                        widgets::struck(m.clone(), p)
                    });
                }
                for k in &config.clones {
                    if !meshes.contains(&k.source) {
                        continue;
                    }
                    let shown = config.clone_shown(k, variant);
                    ui.label(if shown {
                        RichText::new(&k.name)
                    } else {
                        widgets::struck(k.name.clone(), p)
                    });
                }
            });
            let platforms: Vec<Platform> = config.targets.platforms().collect();
            let column = |ui: &mut egui::Ui, platform: Platform| {
                widgets::heading(ui, tr(platform_key(platform)));
                let made = variant.is_none_or(|v| config.builds_variant(v, platform));
                if !made {
                    let mut args = FluentArgs::new();
                    args.set("platform", tr(platform_key(platform)));
                    ui.label(
                        RichText::new(state.i18n.tr_args("validation-not-made", &args))
                            .color(p.disabled),
                    );
                    return;
                }
                let n = numbers(derived, config, platform, variant);
                let not_yet = RichText::new(tr("validation-not-yet")).color(p.muted);
                egui::Grid::new(("numbers", platform as u8))
                    .spacing(theme::metrics(ui.ctx()).grid_spacing)
                    .show(ui, |ui| {
                        let row = |ui: &mut egui::Ui, key: &str, value: RichText| {
                            ui.label(RichText::new(tr(key)).color(p.muted));
                            ui.label(value);
                            ui.end_row();
                        };
                        match platform {
                            Platform::Unity => {
                                row(ui, "validation-rank", not_yet.clone());
                                row(ui, "validation-triangles", grouped(n.triangles).into());
                                row(ui, "validation-materials", n.materials.to_string().into());
                                let chains = config
                                    .physbones
                                    .chains
                                    .iter()
                                    .filter(|c| !c.root_bone.is_empty())
                                    .count();
                                row(ui, "validation-physbones", chains.to_string().into());
                                row(
                                    ui,
                                    "validation-toggles",
                                    config.built_toggles(platform).len().to_string().into(),
                                );
                            }
                            Platform::Resonite => {
                                let file = avipack_core::resonite::plan(config)
                                    .into_iter()
                                    .find(|p| {
                                        p.variant.map(|v| &v.name) == variant.map(|v| &v.name)
                                    })
                                    .map_or_else(
                                        || format!("{name}.resonitepackage"),
                                        |p| p.file_name,
                                    );
                                row(ui, "validation-package", file.into());
                                row(ui, "validation-triangles", grouped(n.triangles).into());
                                let items = avipack_core::resonite::toggles::menu_items(
                                    config, derived, variant,
                                );
                                row(ui, "validation-menu-items", items.to_string().into());
                            }
                        }
                    });
            };
            ui.add_space(4.0);
            if platforms.len() == 2 {
                widgets::columns2(
                    ui,
                    true,
                    |ui| column(ui, Platform::Unity),
                    |ui| column(ui, Platform::Resonite),
                );
            } else {
                ui.vertical(|ui| column(ui, platforms[0]));
            }
        });
    }
}

/// The role a `warn-repack-*` warning names (its `role` argument, the role's JSON id).
fn role_of(id: &str) -> Option<TextureRole> {
    super::config::labels_roles().into_iter().find(|r| {
        serde_json::to_value(r)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .as_deref()
            == Some(id)
    })
}

fn textures_box(
    ui: &mut egui::Ui,
    state: &AppState,
    p: &Palette,
    derived: &DerivedData,
    config: &AvatarConfig,
    plan: &Plan,
) {
    let tr = |k: &str| state.i18n.tr(k);
    let m = theme::metrics(ui.ctx());
    let materials: Vec<String> = derived
        .model
        .as_ref()
        .map(|m| m.materials.iter().map(|m| m.name.clone()).collect())
        .unwrap_or_default();
    let assignments = avipack_core::textures::assign::assign(derived, &config.textures).assignments;
    Section::new(tr("validation-textures"))
        .tip(tr("validation-textures-hint"))
        .show(ui, |ui| {
            egui::Grid::new("validation-textures")
                .spacing(m.grid_spacing)
                .show(ui, |ui| {
                    ui.label(RichText::new(tr("config-material")).color(p.muted));
                    ui.label(RichText::new(tr("validation-from")).color(p.muted));
                    for platform in config.targets.platforms() {
                        let mut t = tr(platform_key(platform));
                        if platform == Platform::Unity {
                            t = format!("{t} · {}", tr(shader_key(Shader::Poiyomi)));
                        }
                        widgets::heading(ui, t);
                    }
                    ui.end_row();
                    for material in &materials {
                        ui.label(RichText::new(material).strong());
                        // Where the textures come from.
                        let none = config
                            .textures
                            .assignments
                            .get(material)
                            .is_some_and(|x| x.none);
                        match assignments.iter().find(|a| &a.material == material) {
                            _ if none => {
                                ui.label(tr("validation-none-chosen"));
                            }
                            Some(a) => {
                                let (text, tone, tip) = match_text(&state.i18n, derived, a);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(text).color(tone.color(p, p.text)));
                                    if let Some(t) = tip {
                                        widgets::tip(ui, t);
                                    }
                                });
                            }
                            None => {
                                ui.label(RichText::new(tr("match-nothing")).color(p.muted));
                            }
                        }
                        for platform in config.targets.platforms() {
                            ui.push_id((material, platform as u8), |ui| {
                                slots_cell(ui, state, p, plan, material, platform);
                            });
                        }
                        ui.end_row();
                    }
                });
        });
}

/// The slots of a material's shader on one platform: filled ones with a thumbnail of their source, empty ones and
/// maps the shader has no slot for greyed and struck through, the reason on hover.
fn slots_cell(
    ui: &mut egui::Ui,
    state: &AppState,
    p: &Palette,
    plan: &Plan,
    material: &str,
    platform: Platform,
) {
    let tr = |k: &str| state.i18n.tr(k);
    let size = theme::metrics(ui.ctx()).small_thumbnail_size;
    let Some(mt) = plan
        .materials
        .iter()
        .find(|t| t.material == material && t.shader.platform() == platform)
    else {
        return;
    };
    ui.vertical(|ui| {
        ui.set_min_width(300.0);
        if platform == Platform::Resonite {
            ui.add(
                egui::Label::new(RichText::new(tr(shader_key(mt.shader))).color(p.muted))
                    .wrap_mode(egui::TextWrapMode::Extend),
            );
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            if mt.slots.is_empty() {
                ui.label(RichText::new(tr("validation-no-textures")).color(p.disabled));
            }
            for slot in Slot::ALL {
                if mt.shader.property(slot).is_none() {
                    continue;
                }
                let name = tr(slot_key(mt.shader, slot));
                match mt.slots.get(&slot) {
                    Some(file) => {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let source = plan
                                .files
                                .iter()
                                .find(|f| &f.file_name == file)
                                .and_then(|f| f.sources.values().next());
                            if let Some(src) = source {
                                crate::thumbnails::show(
                                    ui,
                                    &state.thumbnails,
                                    std::path::Path::new(src),
                                    size,
                                    p,
                                    &state.i18n,
                                );
                            }
                            ui.label(name).on_hover_text(file);
                        });
                    }
                    None if !mt.slots.is_empty() => {
                        ui.label(widgets::struck(name, p))
                            .on_hover_text(tr("validation-slot-empty"));
                    }
                    None => {}
                }
            }
            // Maps the shader has no slot for.
            for w in plan.warnings.iter().filter(|w| {
                w.args.get("material").map(String::as_str) == Some(material)
                    && w.args.get("shader").map(String::as_str) == Some(mt.shader.id())
            }) {
                let label = w
                    .args
                    .get("role")
                    .and_then(|r| role_of(r))
                    .map_or_else(|| tr("slot-height"), |r| tr(role_key(r)));
                let mut args = FluentArgs::new();
                for (k, v) in &w.args {
                    args.set(k.as_str(), v.clone());
                }
                ui.label(widgets::struck(label, p))
                    .on_hover_text(state.i18n.tr_args(&w.code, &args));
            }
        });
    });
}
