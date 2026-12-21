//! The picked takeover on the Toggles page (task 128; doc/ui/toggle_editor.md, takeovers): its label, menu, start state and
//! platforms like a toggle's, then what it takes over (each target with what it gets while the takeover is on) and
//! the takeovers' order.

use std::collections::BTreeSet;

use avipack_core::config::{AvatarConfig, TakeTarget, Toggle, ToggleAction};
use eframe::egui::{self, RichText};

use super::super::{
    Ctx, choice_dropdown, error_line, left_out, made_for, name_dropdown, seg_choice,
};
use super::{LevelPick, level_dropdown, platform_columns, slot_dropdown, take_focus};
use crate::widgets::{self, Icon, Section};

/// The kinds of target a takeover takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TargetKind {
    Group,
    Toggle,
    Mesh,
    ShapeKey,
    Material,
}

const TARGET_KINDS: [(TargetKind, &str); 5] = [
    (TargetKind::Group, "take-group"),
    (TargetKind::Toggle, "take-toggle"),
    (TargetKind::Mesh, "action-mesh"),
    (TargetKind::ShapeKey, "action-shape-key"),
    (TargetKind::Material, "action-material"),
];

fn kind_of(t: &TakeTarget) -> TargetKind {
    match t {
        TakeTarget::Group { .. } => TargetKind::Group,
        TakeTarget::Toggle { .. } => TargetKind::Toggle,
        TakeTarget::Mesh { .. } => TargetKind::Mesh,
        TakeTarget::ShapeKey { .. } => TargetKind::ShapeKey,
        TakeTarget::Material { .. } => TargetKind::Material,
    }
}

/// A new target of `kind`, keeping the mesh of the one it replaces (a group or toggle starts forced off).
pub(super) fn new_target(kind: TargetKind, mesh: String) -> TakeTarget {
    match kind {
        TargetKind::Group => TakeTarget::Group {
            group: String::new(),
            on: false,
        },
        TargetKind::Toggle => TakeTarget::Toggle {
            toggle: String::new(),
            on: false,
        },
        TargetKind::Mesh => TakeTarget::Mesh { mesh, shown: true },
        TargetKind::ShapeKey => TakeTarget::ShapeKey {
            mesh,
            key: String::new(),
            value: 1.0,
        },
        TargetKind::Material => TakeTarget::Material {
            mesh,
            slot: 0,
            material: String::new(),
        },
    }
}

/// What the picked takeover needs from the page.
pub(super) struct Lists<'a> {
    pub labels: &'a [String],
    pub groups: &'a BTreeSet<String>,
    pub meshes: &'a [String],
    pub materials: &'a [String],
}

/// The picked takeover `i`: its settings, its targets and its place in the takeovers' order. Returns true when it is
/// to be deleted.
pub(super) fn takeover_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    i: usize,
    lists: &Lists<'_>,
    level: LevelPick<'_>,
    focus: &mut bool,
) -> bool {
    let toggle = &mut config.toggles[i];
    let out = left_out(c, toggle.unity, toggle.resonite);
    let mut s = Section::new(toggle.label.clone())
        .tip(c.tr("config-takeover-hint"))
        .delete(c.tr("config-delete"));
    if !out.is_empty() {
        s = s.note(
            RichText::new(c.tr_args("config-left-out", &[("platforms", out)]))
                .color(c.palette.muted),
        );
    }
    let delete = s
        .show(ui, |ui| {
            egui::Grid::new("takeover")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    let l = c.label(ui, "config-label");
                    ui.vertical(|ui| {
                        let r = widgets::text_field(
                            ui,
                            &mut toggle.label,
                            "",
                            c.metrics.field_width,
                            false,
                        )
                        .labelled_by(l.id);
                        take_focus(&r, focus);
                        if toggle.label.trim().is_empty()
                            || lists.labels.iter().filter(|l| **l == toggle.label).count() > 1
                        {
                            error_line(ui, c, "config-toggle-label-taken");
                        }
                    });
                    ui.end_row();
                    c.label(ui, "config-menu");
                    level_dropdown(ui, c, level);
                    ui.end_row();
                    c.label(ui, "config-starts");
                    seg_choice(
                        ui,
                        c,
                        &mut toggle.default_on,
                        &[(false, "config-off"), (true, "config-on")],
                    );
                    ui.end_row();
                    c.label(ui, "config-built-for");
                    made_for(
                        ui,
                        c,
                        &mut toggle.unity,
                        &mut toggle.resonite,
                        true,
                        [None, None],
                    );
                    ui.end_row();
                });
        })
        .delete_clicked;
    c.gap(ui);
    platform_columns(ui, c, toggle);
    c.gap(ui);
    // the toggles it can force: toggles with actions, not itself, a cycler or another takeover
    let plain: Vec<String> = lists
        .labels
        .iter()
        .zip(&config.toggles)
        .filter(|(_, t)| t.is_plain())
        .map(|(l, _)| l.clone())
        .collect();
    let groups: Vec<String> = lists.groups.iter().cloned().collect();
    Section::new(c.tr("config-takeover-takes"))
        .icon(Icon::Takeover)
        .tip(c.tr("config-takeover-takes-hint"))
        .show(ui, |ui| {
            takes_ui(ui, c, &mut config.toggles[i], &plain, &groups, lists);
        });
    c.gap(ui);
    Section::new(c.tr("config-takeover-order"))
        .tip(c.tr("config-takeover-order-hint"))
        .show(ui, |ui| order_ui(ui, c, config, i));
    delete
}

/// A takeover's targets: kind, what it is and what it gets, `×` to remove; `+ Add target` under them.
fn takes_ui(
    ui: &mut egui::Ui,
    c: &Ctx,
    toggle: &mut Toggle,
    plain: &[String],
    groups: &[String],
    lists: &Lists<'_>,
) {
    let Some(takeover) = toggle.takeover.as_mut() else {
        return;
    };
    if takeover.takes.is_empty() {
        c.muted(ui, c.tr("config-takeover-none"));
    }
    let mut models = c.mesh_names();
    models.retain(|m| !c.mesh_off(m));
    let w = c.metrics.dropdown_width;
    let mut remove = None;
    for (n, target) in takeover.takes.iter_mut().enumerate() {
        ui.push_id(("take", n), |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut kind = kind_of(target);
                if choice_dropdown(ui, c, "kind", &mut kind, &TARGET_KINDS, w) {
                    let mesh = target.mesh().unwrap_or_default().to_owned();
                    *target = new_target(kind, mesh);
                }
                match target {
                    TakeTarget::Group { group, on } => {
                        name_dropdown(ui, c, "group", group, groups, w);
                        forced(ui, c, on);
                    }
                    TakeTarget::Toggle { toggle, on } => {
                        name_dropdown(ui, c, "toggle", toggle, plain, w);
                        forced(ui, c, on);
                    }
                    TakeTarget::Mesh { mesh, shown } => {
                        name_dropdown(ui, c, "mesh", mesh, lists.meshes, w);
                        widgets::checkbox(ui, shown, c.tr("config-cycler-shown"))
                            .on_hover_text(c.tr("config-takeover-shown-hint"));
                    }
                    TakeTarget::ShapeKey { mesh, key, value } => {
                        if name_dropdown(ui, c, "mesh", mesh, &models, w) {
                            key.clear();
                        }
                        name_dropdown(ui, c, "key", key, &c.shape_key_names(mesh), w);
                        widgets::unit_slider(ui, value, c.tr("config-cycler-value"));
                    }
                    TakeTarget::Material {
                        mesh,
                        slot,
                        material,
                    } => {
                        if name_dropdown(ui, c, "mesh", mesh, &models, w) {
                            *slot = 0;
                        }
                        slot_dropdown(ui, c, mesh, slot);
                        c.label(ui, "config-cycler-material-shows");
                        name_dropdown(ui, c, "material", material, lists.materials, w);
                    }
                }
                if widgets::close_button(ui, &c.tr("config-remove")).clicked() {
                    remove = Some(n);
                }
                if target.mesh().is_some_and(|m| c.mesh_off(m)) {
                    c.muted(ui, c.tr("config-mesh-off-note"));
                }
            });
        });
    }
    if let Some(n) = remove {
        takeover.takes.remove(n);
    }
    if widgets::link(ui, true, c.tr("config-takeover-add-target")).clicked() {
        // a group when there are groups (the usual first target: "turn the clothes off"), else a mesh
        let target = match groups.first() {
            Some(g) if takeover.takes.is_empty() => TakeTarget::Group {
                group: g.clone(),
                on: false,
            },
            _ => {
                let mesh = takeover
                    .takes
                    .iter()
                    .rev()
                    .find_map(|t| t.mesh())
                    .map(str::to_owned)
                    .or_else(|| lists.meshes.first().cloned())
                    .unwrap_or_default();
                new_target(TargetKind::Mesh, mesh)
            }
        };
        takeover.takes.push(target);
    }
}

/// A forced group's or toggle's state: `[ Off | On ]`.
fn forced(ui: &mut egui::Ui, c: &Ctx, on: &mut bool) {
    c.label(ui, "config-takeover-forced");
    seg_choice(ui, c, on, &[(false, "config-off"), (true, "config-on")]);
}

/// The takeovers in their order, the top one wins; `[ ▴ ] [ ▾ ]` move the picked one (`i`). Moving renumbers every
/// takeover's `order` 0, 1, 2, …
fn order_ui(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig, i: usize) {
    let rank: Vec<usize> = config
        .takeover_rank()
        .into_iter()
        .filter_map(|t| config.toggles.iter().position(|x| std::ptr::eq(x, t)))
        .collect();
    let at = rank.iter().position(|x| *x == i).unwrap_or(0);
    let mut moved = None;
    for (n, t) in rank.iter().enumerate() {
        ui.horizontal(|ui| {
            let text = format!("{}. {}", n + 1, config.toggles[*t].label);
            if *t == i {
                ui.label(RichText::new(text).color(c.palette.accent));
                ui.spacing_mut().item_spacing.x = 2.0;
                let up = c.tr("config-move-up");
                if widgets::icon_button(ui, at > 0, "▴", &up, &up).clicked() {
                    moved = Some(at - 1);
                }
                let down = c.tr("config-move-down");
                if widgets::icon_button(ui, at + 1 < rank.len(), "▾", &down, &down).clicked() {
                    moved = Some(at + 1);
                }
            } else {
                ui.label(text);
            }
        });
    }
    if let Some(to) = moved {
        set_place(config, i, to);
    }
}

/// Puts takeover `i` at place `to` of the takeovers' order (0 the top) and numbers them all again.
pub(super) fn set_place(config: &mut AvatarConfig, i: usize, to: usize) {
    let mut rank: Vec<usize> = config
        .takeover_rank()
        .into_iter()
        .filter_map(|t| config.toggles.iter().position(|x| std::ptr::eq(x, t)))
        .collect();
    let Some(from) = rank.iter().position(|x| *x == i) else {
        return;
    };
    let t = rank.remove(from);
    rank.insert(to.min(rank.len()), t);
    for (n, t) in rank.into_iter().enumerate() {
        if let Some(x) = config.toggles[t].takeover.as_mut() {
            x.order = n as u32;
        }
    }
}

/// The toggle the preview draws for a takeover (task 103): what it takes as actions, off the targets' own state (a
/// key at its default value), on the takeover's; a forced toggle as its actions at that state.
pub(super) fn preview_toggle(config: &AvatarConfig, t: &Toggle) -> Toggle {
    use avipack_core::targets::Take;
    let mut actions = Vec::new();
    for take in config.takes(t, None) {
        for take in config.forced(&take, None) {
            match take {
                Take::Mesh { mesh, shown } => actions.push(ToggleAction::Mesh { mesh, on: shown }),
                Take::Key { mesh, key, value } => actions.push(ToggleAction::ShapeKey {
                    off_value: config.key_default(&mesh, &key),
                    mesh,
                    key,
                    on_value: value,
                    uv_discard: false,
                }),
                Take::Material { .. } | Take::Toggle { .. } => {}
            }
        }
    }
    Toggle {
        actions,
        takeover: None,
        options: Vec::new(),
        ..t.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use avipack_core::config::Takeover;

    fn takeover(label: &str, order: u32) -> Toggle {
        Toggle {
            label: label.into(),
            menu: String::new(),
            default_on: false,
            exclusive_group: String::new(),
            saved: true,
            unity: true,
            resonite: true,
            actions: Vec::new(),
            options: Vec::new(),
            start_option: 0,
            takeover: Some(Takeover {
                takes: Vec::new(),
                order,
            }),
        }
    }

    /// Moving a takeover renumbers the order; the list itself stays as it is.
    #[test]
    fn moving_renumbers_the_order() {
        let mut c = AvatarConfig {
            toggles: vec![takeover("A", 5), takeover("B", 2), takeover("C", 9)],
            ..AvatarConfig::default()
        };
        set_place(&mut c, 2, 0);
        let labels: Vec<&str> = c.takeover_rank().iter().map(|t| t.label.as_str()).collect();
        assert_eq!(labels, ["C", "B", "A"]);
        let orders: Vec<u32> = c
            .toggles
            .iter()
            .map(|t| t.takeover.as_ref().unwrap().order)
            .collect();
        assert_eq!(orders, [2, 1, 0]);
    }
}
