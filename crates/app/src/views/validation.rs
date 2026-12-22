use crate::widgets::HintExt as _;
use avipack_core::config::{AvatarConfig, ListOrder, Platform, Variant};
use avipack_core::derived::MaterialAssignment;
use avipack_core::derived::{DerivedData, TextureRole};
use avipack_core::performance::{self, Estimate, Rank, Stat};
use avipack_core::resonite::avatar::Missing;
use avipack_core::textures::assign;
use avipack_core::textures::repack::{self, Plan, Shader, Slot};
use avipack_i18n::FluentArgs;
use eframe::egui::{self, RichText};

use super::config::textures::{match_text, role_key};
use super::config::variants::{base_state, grouped, kept};
use super::{View, platform_key};
use crate::state::AppState;
use crate::theme::{self, Palette};
use crate::widgets::{self, Rows, Section};

/// The Statistics tab (doc/ui/statistics_build.md, design: validation): one box per variant, the base first, with its meshes (the
/// ones not in it greyed and struck through) and per platform what it comes out as; then per material where its
/// textures come from and which texture slots of each platform's shader they fill (`textures::repack::plan`).
/// VRChat gets the performance rank estimate (`avipack_core::performance`) and the stat that sets it. Numbers that
/// need unfinished parts (Resonite menu items) say "not yet".
#[derive(Default)]
pub struct Statistics {
    version: super::Version,
    /// What the page shows, for the version it was made for.
    made: Option<(u64, Made)>,
}

/// Everything worked out for the page, made again when the project changes ([`super::Version`]): it takes far longer
/// than a frame has.
struct Made {
    plan: Plan,
    assignments: Vec<MaterialAssignment>,
    details: super::results::Details,
    /// The base, then the variants in the config's order.
    variants: Vec<Numbers>,
}

impl Made {
    fn new(derived: &DerivedData, config: &AvatarConfig, name: &str) -> Self {
        let plan = repack::plan(derived, config);
        let variants = std::iter::once(None)
            .chain(config.variants.iter().map(Some))
            .map(|v| Numbers::new(derived, config, &plan, name, v))
            .collect();
        Self {
            plan,
            assignments: assign::assign(derived, &config.textures).assignments,
            details: super::results::Details::new(derived, config),
            variants,
        }
    }
}

/// Fluent key of a shader's name.
pub(super) fn shader_key(s: Shader) -> &'static str {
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
        (_, Slot::OutlineMask) => "slot-outline-mask",
        (_, Slot::ShadowRampMask) => "slot-shadow-ramp",
    }
}

/// Fluent key of a performance rank.
fn rank_key(r: Rank) -> &'static str {
    match r {
        Rank::Excellent => "rank-excellent",
        Rank::Good => "rank-good",
        Rank::Medium => "rank-medium",
        Rank::Poor => "rank-poor",
        Rank::VeryPoor => "rank-very-poor",
    }
}

/// Fluent key of a performance stat.
fn stat_key(s: Stat) -> &'static str {
    match s {
        Stat::Triangles => "stat-triangles",
        Stat::TextureMemory => "stat-texture-memory",
        Stat::SkinnedMeshes => "stat-skinned-meshes",
        Stat::BasicMeshes => "stat-basic-meshes",
        Stat::MaterialSlots => "stat-material-slots",
        Stat::PhysBoneComponents => "stat-physbone-components",
        Stat::PhysBoneTransforms => "stat-physbone-transforms",
        Stat::PhysBoneColliders => "stat-physbone-colliders",
        Stat::PhysBoneCollisionChecks => "stat-physbone-collision-checks",
        Stat::Animators => "stat-animators",
        Stat::Bones => "stat-bones",
    }
}

fn rank_color(r: Rank, p: &Palette) -> egui::Color32 {
    match r {
        Rank::Excellent | Rank::Good => p.success,
        Rank::Medium => p.text,
        Rank::Poor => p.warning,
        Rank::VeryPoor => p.error,
    }
}

/// A stat's value as shown: texture memory in MB (as VRChat shows it), `≈` before an estimated value.
fn stat_value(v: &performance::StatValue) -> String {
    let n = if v.stat == Stat::TextureMemory {
        format!("{:.2} MB", v.value as f64 / (1024.0 * 1024.0))
    } else {
        grouped(u32::try_from(v.value).unwrap_or(u32::MAX))
    };
    if v.estimate { format!("≈{n}") } else { n }
}

/// What a variant (or the base, `None`) comes out as.
struct Numbers {
    /// VRChat's performance rank, when Unity is a target.
    rank: Option<Estimate>,
    /// Of the Resonite package: its file, triangles, menu items and what the avatar goes without.
    package: String,
    triangles: u32,
    menu_items: usize,
    missing: Vec<Missing>,
}

impl Numbers {
    fn new(
        derived: &DerivedData,
        config: &AvatarConfig,
        plan: &Plan,
        name: &str,
        variant: Option<&Variant>,
    ) -> Self {
        let unity = config.targets.has(Platform::Unity);
        Self {
            rank: unity.then(|| performance::estimate(derived, config, plan, variant)),
            package: avipack_core::resonite::plan(config)
                .into_iter()
                .find(|p| p.variant.map(|v| &v.name) == variant.map(|v| &v.name))
                .map_or_else(|| format!("{name}.resonitepackage"), |p| p.file_name),
            triangles: triangles(derived, config, Platform::Resonite, variant),
            menu_items: avipack_core::resonite::toggles::menu_items(config, derived, variant),
            missing: avipack_core::resonite::avatar::missing(config, variant, derived),
        }
    }
}

/// The triangles of a variant (or the base, `None`) on one platform.
fn triangles(
    derived: &DerivedData,
    config: &AvatarConfig,
    platform: Platform,
    variant: Option<&Variant>,
) -> u32 {
    let Some(model) = &derived.model else {
        return 0;
    };
    let removed = config.removed_for(platform, variant);
    let mut triangles = 0;
    for m in &model.meshes {
        let state = base_state(config, &m.name);
        if !state.on || removed.contains(&m.name) {
            continue;
        }
        triangles += kept(m.triangles, state.ratio());
    }
    for k in &config.clones {
        let Some(src) = model.meshes.iter().find(|m| m.name == k.source) else {
            continue;
        };
        if !config.clone_shown(k, variant)
            || removed.contains(&k.name)
            || !base_state(config, &k.source).on
        {
            continue;
        }
        let ratio = k.decimation.as_ref().map_or(1.0, |d| d.ratio);
        triangles += kept(src.triangles, ratio);
    }
    triangles
}

impl View for Statistics {
    fn ui(&mut self, ui: &mut egui::Ui, state: &mut AppState) {
        let Some(open) = &state.project else {
            return;
        };
        let p = theme::palette(ui);
        let (Some(config), Some(derived)) = (&open.config, &open.derived) else {
            super::not_read(ui, state);
            return;
        };
        let name = if config.name.trim().is_empty() {
            open.project.info().name.clone()
        } else {
            config.name.clone()
        };
        let version = self.version.of(state, config);
        if self.made.as_ref().is_none_or(|(v, _)| *v != version) {
            self.made = Some((version, Made::new(derived, config, &name)));
        }
        let made = &self.made.as_ref().expect("made above").1;
        // In the order the variants editor lists them (display only, doc/config/basics.md, list order).
        let order = ListOrder::resolve(&config.list_order.variants, config.variants.len());
        let variants = std::iter::once((None, &made.variants[0])).chain(
            order
                .iter()
                .map(|i| (Some(&config.variants[*i]), &made.variants[*i + 1])),
        );
        for (i, (v, numbers)) in variants.enumerate() {
            ui.push_id(("variant", i), |ui| {
                variant_box(ui, state, &p, derived, config, v, numbers);
            });
            widgets::gap(ui);
        }
        let details = &made.details;
        super::results::meshes_box(ui, state, &p, details, version);
        widgets::gap(ui);
        if config.targets.has(Platform::Unity) {
            super::results::unity_box(ui, state, &p, details, version);
            widgets::gap(ui);
        }
        if config.targets.has(Platform::Resonite) {
            super::results::resonite_box(ui, state, &p, details, version);
            widgets::gap(ui);
        }
        textures_box(ui, state, &p, derived, config, made, version);
        if config.targets.has(Platform::Unity) {
            widgets::gap(ui);
            super::results::dependencies_box(ui, state, &p, details);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn variant_box(
    ui: &mut egui::Ui,
    state: &AppState,
    p: &Palette,
    derived: &DerivedData,
    config: &AvatarConfig,
    variant: Option<&Variant>,
    n: &Numbers,
) {
    let tr = |k: &str| state.i18n.tr(k);
    let title = variant.map_or_else(|| tr("variant-base"), |v| v.name.clone());
    Section::new(title)
        .icon(crate::widgets::Icon::Avatar)
        .show(ui, |ui| {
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
                            .filter(|m| base_state(config, m).on)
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
                    // a Quest variant never gets a Resonite package, whatever its switch says
                    if platform == Platform::Resonite
                        && config.targets.has(Platform::Resonite)
                        && variant.is_some_and(|v| v.quest)
                    {
                        ui.label(RichText::new(tr("config-variant-quest-resonite")).color(p.muted));
                    }
                    return;
                }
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
                                let e = n.rank.as_ref().expect("worked out when Unity is a target");
                                rank_row(ui, state, p, e);
                                let stat = |s: Stat| stat_value(e.get(s));
                                row(ui, "validation-triangles", stat(Stat::Triangles).into());
                                row(ui, "validation-materials", stat(Stat::MaterialSlots).into());
                                // the textures' sizes and formats as set on the Textures page (task 080)
                                row(
                                    ui,
                                    "validation-texture-memory",
                                    stat(Stat::TextureMemory).into(),
                                );
                                row(
                                    ui,
                                    "validation-physbones",
                                    stat(Stat::PhysBoneComponents).into(),
                                );
                                row(
                                    ui,
                                    "validation-toggles",
                                    config.built_toggles(platform).len().to_string().into(),
                                );
                            }
                            Platform::Resonite => {
                                row(ui, "validation-package", n.package.as_str().into());
                                row(ui, "validation-triangles", grouped(n.triangles).into());
                                let items = n.menu_items.to_string();
                                row(ui, "validation-menu-items", items.into());
                                wearable_row(ui, state, p, &n.missing);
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

/// Fluent key of what a Resonite package is missing.
fn missing_key(m: Missing) -> &'static str {
    match m {
        Missing::Humanoid => "validation-missing-humanoid",
        Missing::EyeBones => "validation-missing-eye-bones",
        Missing::Visemes => "validation-missing-visemes",
        Missing::BlinkKeys => "validation-missing-blink-keys",
    }
}

/// The Resonite column's avatar rows: whether the package is a wearable avatar and, if not, why; else the parts of
/// the face it goes without (doc/resonite_avatar.md; `resonite::avatar::missing`).
fn wearable_row(ui: &mut egui::Ui, state: &AppState, p: &Palette, missing: &[Missing]) {
    let tr = |k: &str| state.i18n.tr(k);
    ui.label(RichText::new(tr("validation-avatar")).color(p.muted));
    if missing.contains(&Missing::Humanoid) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("validation-not-wearable")).color(p.error));
            ui.label(RichText::new(tr(missing_key(Missing::Humanoid))).color(p.muted));
        });
        ui.end_row();
        return;
    }
    ui.label(RichText::new(tr("validation-wearable")).color(p.success));
    ui.end_row();
    if !missing.is_empty() {
        ui.label(RichText::new(tr("validation-avatar-without")).color(p.muted));
        let text: Vec<String> = missing.iter().map(|m| tr(missing_key(*m))).collect();
        ui.label(RichText::new(text.join(", ")).color(p.warning));
        ui.end_row();
    }
}

/// The rank row of the VRChat column: the rank, the stats that set it, and every stat on hover.
fn rank_row(ui: &mut egui::Ui, state: &AppState, p: &Palette, e: &Estimate) {
    let tr = |k: &str| state.i18n.tr(k);
    let (label, hint) = if e.mobile {
        ("validation-rank-quest", "validation-rank-hint-quest")
    } else {
        ("validation-rank", "validation-rank-hint")
    };
    ui.label(RichText::new(tr(label)).color(p.muted));
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(tr(rank_key(e.rank)))
                .strong()
                .color(rank_color(e.rank, p)),
        );
        let limiting: Vec<String> = e
            .limiting()
            .map(|s| format!("{} ({})", tr(stat_key(s.stat)), stat_value(s)))
            .collect();
        if !limiting.is_empty() {
            let mut args = FluentArgs::new();
            args.set("stats", limiting.join(", "));
            ui.label(
                RichText::new(state.i18n.tr_args("validation-rank-set-by", &args)).color(p.muted),
            );
        }
        let mut lines = vec![tr(hint), String::new()];
        for s in &e.stats {
            let mut args = FluentArgs::new();
            args.set("stat", tr(stat_key(s.stat)));
            args.set("value", stat_value(s));
            args.set("rank", tr(rank_key(s.rank)));
            lines.push(state.i18n.tr_args("validation-stat-line", &args));
        }
        widgets::tip(
            ui,
            lines.join(
                "
",
            ),
        );
    });
    ui.end_row();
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
    made: &Made,
    version: u64,
) {
    let tr = |k: &str| state.i18n.tr(k);
    let m = theme::metrics(ui.ctx());
    let materials: Vec<String> = derived
        .model
        .as_ref()
        .map(|m| m.materials.iter().map(|m| m.name.clone()).collect())
        .unwrap_or_default();
    Section::new(tr("validation-textures"))
        .icon(crate::widgets::Icon::Image)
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
                    let columns = 2 + config.targets.platforms().count();
                    let mut rows =
                        Rows::grid(ui, "material-rows", version, materials.len(), columns);
                    for material in &materials {
                        rows.row(ui, material, |ui| {
                            ui.label(RichText::new(material).strong());
                            // Where the textures come from.
                            let none = config
                                .textures
                                .assignments
                                .get(material)
                                .is_some_and(|x| x.none);
                            match made.assignments.iter().find(|a| &a.material == material) {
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
                                    slots_cell(ui, state, p, &made.plan, material, platform);
                                });
                            }
                        });
                    }
                    rows.end(ui);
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
    let size = theme::metrics(ui.ctx()).thumbnail_size;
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
                            ui.label(name).on_hover_hint(file);
                        });
                    }
                    None if !mt.slots.is_empty() => {
                        ui.label(widgets::struck(name, p))
                            .on_hover_hint(tr("validation-slot-empty"));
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
                    .map_or_else(|| tr("role-mask"), |r| tr(role_key(r)));
                let mut args = FluentArgs::new();
                for (k, v) in &w.args {
                    args.set(k.as_str(), v.clone());
                }
                ui.label(widgets::struck(label, p))
                    .on_hover_hint(state.i18n.tr_args(&w.code, &args));
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rank_and_stat_keys_are_translated() {
        let i18n = avipack_i18n::Localizer::new("en");
        for k in Rank::ALL
            .map(rank_key)
            .into_iter()
            .chain(Stat::ALL.map(stat_key))
        {
            assert!(i18n.has(k), "{k} missing from locales/en");
        }
        for m in [
            Missing::Humanoid,
            Missing::EyeBones,
            Missing::Visemes,
            Missing::BlinkKeys,
        ] {
            assert!(i18n.has(missing_key(m)), "{m:?} missing from locales/en");
        }
    }
}
