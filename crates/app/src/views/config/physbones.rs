//! PhysBone chains and colliders (doc/config.md, physbones; doc/mapping.md for Resonite).
//! Editing a chain marks it as the user's (`origin: user`).

use avipack_core::config::{
    AvatarConfig, ChainKind, ChainOrigin, ColliderShape, PhysBoneChain, PhysBoneCollider,
    PhysBoneSettings,
};
use avipack_core::rules;
use eframe::egui;

use super::labels::{self, CHAIN_KINDS};
use super::{Ctx, choice_combo, metres, name_combo, remove_button, unique_name, unit_slider};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Sphere,
    Capsule,
    Plane,
}

const SHAPES: [(Shape, &str); 3] = [
    (Shape::Sphere, "collider-sphere"),
    (Shape::Capsule, "collider-capsule"),
    (Shape::Plane, "collider-plane"),
];

/// Every bone below `root` (not the root itself), in armature order.
fn bones_below(c: &Ctx, root: &str) -> Vec<String> {
    let Some(arm) = c.model().and_then(|m| m.armature.as_ref()) else {
        return Vec::new();
    };
    let mut inside = vec![root.to_owned()];
    let mut out = Vec::new();
    // Bones are listed parents first (Blender order), but don't rely on it: repeat until nothing is added.
    loop {
        let before = out.len();
        for b in &arm.bones {
            if b.parent.as_ref().is_some_and(|p| inside.contains(p)) && !inside.contains(&b.name) {
                inside.push(b.name.clone());
                out.push(b.name.clone());
            }
        }
        if out.len() == before {
            break;
        }
    }
    arm.bones
        .iter()
        .map(|b| b.name.clone())
        .filter(|b| out.contains(b))
        .collect()
}

pub fn ui(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
    c.heading(ui, "config-physbones-heading");
    ui.weak(c.tr("config-physbones-hint"));
    let bones = c.bone_names();
    if bones.is_empty() {
        ui.weak(c.tr("config-no-bones"));
    }
    let collider_names: Vec<String> = config
        .physbones
        .colliders
        .iter()
        .map(|k| k.name.clone())
        .collect();

    let mut remove = None;
    for (i, chain) in config.physbones.chains.iter_mut().enumerate() {
        ui.push_id(("chain", i), |ui| {
            ui.add_space(c.metrics.section_gap / 2.0);
            ui.group(|ui| {
                let before = chain.clone();
                chain_ui(ui, c, chain, &bones, &collider_names);
                if *chain != before {
                    chain.origin = ChainOrigin::User;
                }
                if remove_button(ui, c) {
                    remove = Some(i);
                }
            });
        });
    }
    if let Some(i) = remove {
        config.physbones.chains.remove(i);
    }
    if ui
        .add_enabled(
            !bones.is_empty(),
            egui::Button::new(c.tr("config-chain-add")),
        )
        .clicked()
    {
        config.physbones.chains.push(PhysBoneChain {
            root_bone: String::new(),
            ignored_bones: Vec::new(),
            kind: ChainKind::Other,
            origin: ChainOrigin::User,
            settings: rules::preset(ChainKind::Other),
            colliders: Vec::new(),
        });
    }

    colliders_ui(ui, c, config, &bones);
}

fn chain_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    chain: &mut PhysBoneChain,
    bones: &[String],
    colliders: &[String],
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(c.tr("config-chain-root"));
        if name_combo(ui, c, "root", &mut chain.root_bone, bones) {
            chain.ignored_bones.clear();
            if let Some(kind) = rules::chain_kind(&chain.root_bone) {
                chain.kind = kind;
            }
        }
        ui.label(c.tr("config-chain-kind"));
        choice_combo(ui, c, "kind", &mut chain.kind, &CHAIN_KINDS);
        if ui
            .button(c.tr("config-chain-preset"))
            .on_hover_text(c.tr("config-chain-preset-hint"))
            .clicked()
        {
            chain.settings = rules::preset(chain.kind);
        }
        ui.weak(c.tr(labels::origin(chain.origin)));
    });
    if chain.root_bone.is_empty() {
        ui.colored_label(c.palette.error, c.tr("config-chain-no-root"));
    }
    settings_ui(ui, c, &mut chain.settings);

    // Ignored bones: those under the root.
    let below = bones_below(c, &chain.root_bone);
    egui::CollapsingHeader::new(c.tr_args(
        "config-chain-bones",
        &[
            (
                "count",
                (below.len() + 1 - chain.ignored_bones.len()).to_string(),
            ),
            ("ignored", chain.ignored_bones.len().to_string()),
        ],
    ))
    .id_salt("bones")
    .show(ui, |ui| {
        if below.is_empty() {
            ui.weak(c.tr("config-chain-leaf"));
        }
        ui.weak(c.tr("config-chain-ignore-hint"));
        for b in &below {
            let mut used = !chain.ignored_bones.contains(b);
            if ui.checkbox(&mut used, b).changed() {
                if used {
                    chain.ignored_bones.retain(|x| x != b);
                } else {
                    chain.ignored_bones.push(b.clone());
                }
            }
        }
        if bones.contains(&chain.root_bone) {
            chain.ignored_bones.retain(|b| below.contains(b));
        }
    });

    // Colliders this chain collides with.
    if !colliders.is_empty() || !chain.colliders.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(c.tr("config-chain-colliders"));
            for name in colliders {
                let mut on = chain.colliders.contains(name);
                if ui.checkbox(&mut on, name).changed() {
                    if on {
                        chain.colliders.push(name.clone());
                    } else {
                        chain.colliders.retain(|x| x != name);
                    }
                }
            }
        });
        chain.colliders.retain(|n| colliders.contains(n));
    }
}

fn settings_ui(ui: &mut egui::Ui, c: &Ctx, s: &mut PhysBoneSettings) {
    egui::Grid::new("settings")
        .spacing(c.metrics.grid_spacing)
        .show(ui, |ui| {
            for (key, value) in [
                ("config-pb-pull", &mut s.pull),
                ("config-pb-spring", &mut s.spring),
                ("config-pb-stiffness", &mut s.stiffness),
                ("config-pb-gravity", &mut s.gravity),
            ] {
                let l = ui.label(c.tr(key));
                unit_slider(ui, value).labelled_by(l.id);
                ui.end_row();
            }
            let l = ui.label(c.tr("config-pb-radius"));
            metres(ui, &mut s.radius).labelled_by(l.id);
            ui.end_row();
            let l = ui.label(c.tr("config-pb-max-stretch"));
            ui.add(
                egui::DragValue::new(&mut s.max_stretch)
                    .speed(0.01)
                    .range(0.0..=5.0),
            )
            .labelled_by(l.id);
            ui.end_row();
        });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut s.allow_grabbing, c.tr("config-pb-grabbing"));
        ui.checkbox(
            &mut s.allow_self_collision,
            c.tr("config-pb-self-collision"),
        );
    });
}

fn colliders_ui(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig, bones: &[String]) {
    c.heading(ui, "config-colliders-heading");
    ui.weak(c.tr("config-colliders-hint"));
    let names: Vec<String> = config
        .physbones
        .colliders
        .iter()
        .map(|k| k.name.clone())
        .collect();
    let mut remove = None;
    for (i, collider) in config.physbones.colliders.iter_mut().enumerate() {
        ui.push_id(("collider", i), |ui| {
            ui.horizontal_wrapped(|ui| {
                let l = ui.label(c.tr("config-collider-name"));
                ui.text_edit_singleline(&mut collider.name)
                    .labelled_by(l.id);
                ui.label(c.tr("config-collider-bone"));
                name_combo(ui, c, "bone", &mut collider.bone, bones);
                let mut shape = match collider.shape {
                    ColliderShape::Sphere { .. } => Shape::Sphere,
                    ColliderShape::Capsule { .. } => Shape::Capsule,
                    ColliderShape::Plane => Shape::Plane,
                };
                if choice_combo(ui, c, "shape", &mut shape, &SHAPES) {
                    let radius = match collider.shape {
                        ColliderShape::Sphere { radius }
                        | ColliderShape::Capsule { radius, .. } => radius,
                        ColliderShape::Plane => 0.05,
                    };
                    collider.shape = match shape {
                        Shape::Sphere => ColliderShape::Sphere { radius },
                        Shape::Capsule => ColliderShape::Capsule {
                            radius,
                            height: radius * 4.0,
                        },
                        Shape::Plane => ColliderShape::Plane,
                    };
                }
                match &mut collider.shape {
                    ColliderShape::Sphere { radius } => {
                        let l = ui.label(c.tr("config-pb-radius"));
                        metres(ui, radius).labelled_by(l.id);
                    }
                    ColliderShape::Capsule { radius, height } => {
                        let l = ui.label(c.tr("config-pb-radius"));
                        metres(ui, radius).labelled_by(l.id);
                        let l = ui.label(c.tr("config-collider-height"));
                        metres(ui, height).labelled_by(l.id);
                    }
                    ColliderShape::Plane if c.resonite() => {
                        ui.colored_label(c.palette.warning, c.tr("config-collider-plane-resonite"));
                    }
                    ColliderShape::Plane => {}
                }
                let l = ui.label(c.tr("config-collider-offset"));
                for v in &mut collider.offset {
                    ui.add(egui::DragValue::new(v).speed(0.001).max_decimals(4))
                        .labelled_by(l.id);
                }
                if remove_button(ui, c) {
                    remove = Some(i);
                }
            });
            if collider.name.trim().is_empty()
                || names.iter().filter(|n| **n == collider.name).count() > 1
            {
                ui.colored_label(c.palette.error, c.tr("config-collider-name-taken"));
            }
        });
    }
    // Chains refer to colliders by name: follow renames, drop removed ones.
    for (old, k) in names.iter().zip(&config.physbones.colliders) {
        if *old != k.name {
            for chain in &mut config.physbones.chains {
                for n in &mut chain.colliders {
                    if n == old {
                        *n = k.name.clone();
                    }
                }
            }
        }
    }
    if let Some(i) = remove {
        let gone = config.physbones.colliders.remove(i).name;
        for chain in &mut config.physbones.chains {
            chain.colliders.retain(|n| *n != gone);
        }
    }
    if ui
        .add_enabled(
            !bones.is_empty(),
            egui::Button::new(c.tr("config-collider-add")),
        )
        .clicked()
    {
        let name = unique_name(&c.tr("config-collider-default-name"), |n| {
            config.physbones.colliders.iter().any(|k| k.name == n)
        });
        config.physbones.colliders.push(PhysBoneCollider {
            name,
            bone: String::new(),
            shape: ColliderShape::Sphere { radius: 0.05 },
            offset: [0.0; 3],
        });
    }
}
