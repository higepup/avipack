//! Custom spaces on the Avatar Standards page (task 089; doc/ui.md, custom spaces; doc/resonite_avatar.md, custom
//! spaces beside the standard): the user's own dynamic variable spaces and their variables, after the proposals.

use avipack_core::config::{
    AvatarConfig, CustomSpace, CustomValue, CustomVariable, SlotRef, parse_rgb,
};
use avipack_core::resonite::custom::{self, Problem};
use avipack_core::resonite::standard::{self, Found};
use eframe::egui::{self, RichText};

use super::Ctx;
use super::resonite::type_color;
use crate::widgets::{self, Dropdown, MenuEntry, Section, Slider};

/// What a variable can hold: the choice in the "Type" dropdown, shown by its Resonite type in the type's colour.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Holds {
    Slot,
    NewSlot,
    Bool,
    Float,
    Int,
    Text,
    Color,
    Renderer,
    Material,
}

const HOLDS: [Holds; 9] = [
    Holds::Slot,
    Holds::NewSlot,
    Holds::Bool,
    Holds::Float,
    Holds::Int,
    Holds::Text,
    Holds::Color,
    Holds::Renderer,
    Holds::Material,
];

/// How a choice reads: its Resonite type (`Slot`, `bool`, `IAssetProvider<Material>`, ...); a new slot is a `Slot`
/// too, marked as new.
fn holds_text(c: &Ctx, h: Holds, found: &Found) -> String {
    match h {
        Holds::NewSlot => c.tr("custom-holds-new-slot"),
        _ => custom::type_name(&fresh(h, found)).to_owned(),
    }
}

fn holds(v: &CustomValue) -> Holds {
    match v {
        CustomValue::Slot { .. } => Holds::Slot,
        CustomValue::NewSlot { .. } => Holds::NewSlot,
        CustomValue::Bool { .. } => Holds::Bool,
        CustomValue::Float { .. } => Holds::Float,
        CustomValue::Int { .. } => Holds::Int,
        CustomValue::Text { .. } => Holds::Text,
        CustomValue::Color { .. } => Holds::Color,
        CustomValue::Renderer { .. } => Holds::Renderer,
        CustomValue::Material { .. } => Holds::Material,
    }
}

/// A fresh value of kind `h` (the first mesh or material for those).
fn fresh(h: Holds, found: &Found) -> CustomValue {
    match h {
        Holds::Slot => CustomValue::Slot {
            slot: SlotRef::Root,
        },
        Holds::NewSlot => CustomValue::NewSlot {
            parent: SlotRef::Root,
            position: [0.0; 3],
            rotation: [0.0; 3],
        },
        Holds::Bool => CustomValue::Bool { value: false },
        Holds::Float => CustomValue::Float { value: 0.0 },
        Holds::Int => CustomValue::Int { value: 0 },
        Holds::Text => CustomValue::Text {
            value: String::new(),
        },
        Holds::Color => CustomValue::Color {
            value: "#ffffff".into(),
        },
        Holds::Renderer => CustomValue::Renderer {
            mesh: found.meshes.first().cloned().unwrap_or_default(),
        },
        Holds::Material => CustomValue::Material {
            material: found
                .materials
                .iter()
                .flatten()
                .next()
                .cloned()
                .unwrap_or_default(),
        },
    }
}

/// The Fluent key of a problem.
fn problem_key(p: Problem) -> &'static str {
    match p {
        Problem::NoName => "custom-problem-no-name",
        Problem::Duplicate => "custom-problem-duplicate",
        Problem::StandardSpace => "custom-problem-standard-space",
        Problem::Missing => "custom-problem-missing",
        Problem::BadColor => "custom-problem-bad-color",
    }
}

/// `base`, or `base2`, `base3`, ... the first one `taken` doesn't have.
fn unique(base: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut name = base.to_owned();
    let mut n = 2;
    while taken(&name) {
        name = format!("{base}{n}");
        n += 1;
    }
    name
}

/// How a slot reference reads.
pub(super) fn slot_text(c: &Ctx, r: &SlotRef) -> String {
    match r {
        SlotRef::Root => c.tr("custom-slot-root"),
        SlotRef::Systems => c.tr("custom-slot-systems"),
        SlotRef::Menu => c.tr("custom-slot-menu"),
        SlotRef::Proxy { node } => c.tr_args("standard-target-proxy", &[("node", node.clone())]),
        SlotRef::Mesh { mesh } => mesh.clone(),
        SlotRef::Bone { bone } => bone.clone(),
    }
}

/// The avatar's slots to pick from: root, Systems, the menu, the proxies, the meshes, the bones.
pub(super) fn slot_entries(c: &Ctx, found: &Found) -> Vec<MenuEntry<SlotRef>> {
    let mut e = vec![
        MenuEntry::item(SlotRef::Root, c.tr("custom-slot-root")),
        MenuEntry::item(SlotRef::Systems, c.tr("custom-slot-systems")),
    ];
    if found.menu {
        e.push(MenuEntry::item(SlotRef::Menu, c.tr("custom-slot-menu")));
    }
    if found.avatar_setup {
        e.push(MenuEntry::Group(c.tr("standard-proxies")));
        e.extend(standard::PROXY_NODES.iter().map(|n| {
            let r = SlotRef::Proxy {
                node: (*n).to_owned(),
            };
            let t = slot_text(c, &r);
            MenuEntry::item(r, t)
        }));
    }
    if !found.meshes.is_empty() {
        e.push(MenuEntry::Group(c.tr("standard-renderers")));
        e.extend(
            found
                .meshes
                .iter()
                .map(|m| MenuEntry::item(SlotRef::Mesh { mesh: m.clone() }, m.clone())),
        );
    }
    if !found.bones.is_empty() {
        e.push(MenuEntry::Group(c.tr("standard-bones")));
        e.extend(
            found
                .bones
                .iter()
                .map(|b| MenuEntry::item(SlotRef::Bone { bone: b.clone() }, b.clone())),
        );
    }
    e
}

/// A label read out as `name` (the fields after it are labelled by it), shown empty.
fn hidden_label(ui: &mut egui::Ui, name: &str) -> egui::Id {
    let r = ui.label("");
    r.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, name));
    r.id
}

/// The custom spaces: add, rename and remove spaces and their variables.
pub(super) fn section(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig, found: &Found) {
    let checks = custom::check(&config.resonite.custom_spaces, found);
    let spaces = &mut config.resonite.custom_spaces;
    let mut add = false;
    Section::new(c.tr("custom-spaces"))
        .tip(c.tr("custom-spaces-hint"))
        .note(RichText::new(c.tr_count("custom-space-count", spaces.len())).color(c.palette.muted))
        .show(ui, |ui| {
            if spaces.is_empty() {
                c.muted(ui, c.tr("custom-spaces-none"));
            }
            add = widgets::button(ui, c.tr("custom-space-add")).clicked();
        });
    if add {
        let name = unique("AvatarExt", |n| spaces.iter().any(|s| s.name == n));
        spaces.push(CustomSpace {
            name,
            variables: Vec::new(),
        });
    }
    let mut remove = None;
    for (i, (space, check)) in spaces.iter_mut().zip(&checks).enumerate() {
        c.gap(ui);
        ui.push_id(("custom-space", i), |ui| {
            let title = c.tr_args("custom-space-title", &[("name", check.name.clone())]);
            let r = Section::new(title)
                .delete(c.tr("custom-space-remove"))
                .note(
                    RichText::new(c.tr_count("standard-variables", space.variables.len()))
                        .color(c.palette.muted),
                )
                .show(ui, |ui| space_body(ui, c, space, check, found));
            if r.delete_clicked {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        spaces.remove(i);
    }
}

/// A space's name, its problem and its variables.
fn space_body(
    ui: &mut egui::Ui,
    c: &Ctx,
    space: &mut CustomSpace,
    check: &custom::SpaceCheck,
    found: &Found,
) {
    ui.horizontal(|ui| {
        c.label(ui, "custom-space-name");
        let l = hidden_label(ui, &c.tr("custom-space-name"));
        widgets::text_field(
            ui,
            &mut space.name,
            "AvatarExt",
            200.0,
            check.problem.is_some(),
        )
        .labelled_by(l);
        if let Some(p) = check.problem {
            ui.label(RichText::new(c.tr(problem_key(p))).color(c.palette.warning));
        }
    });
    let mut remove = None;
    if !space.variables.is_empty() {
        egui::Grid::new("custom-variables")
            .spacing(c.metrics.grid_spacing)
            .show(ui, |ui| {
                for key in [
                    "",
                    "standard-column-variable",
                    "standard-column-type",
                    "custom-column-value",
                ] {
                    c.muted(
                        ui,
                        if key.is_empty() {
                            String::new()
                        } else {
                            c.tr(key)
                        },
                    );
                }
                ui.end_row();
                for (i, (v, vc)) in space.variables.iter_mut().zip(&check.variables).enumerate() {
                    ui.push_id(("custom-variable", i), |ui| {
                        if variable_row(ui, c, &check.name, v, vc, found) {
                            remove = Some(i);
                        }
                    });
                    ui.end_row();
                }
            });
    }
    if let Some(i) = remove {
        space.variables.remove(i);
    }
    if widgets::button(ui, c.tr("custom-variable-add")).clicked() {
        let name = unique("Variable", |n| space.variables.iter().any(|v| v.name == n));
        space.variables.push(CustomVariable {
            name,
            value: CustomValue::Slot {
                slot: SlotRef::Root,
            },
        });
    }
}

/// One variable's cells (each a cell of its own: status mark, name, type, value and Remove); whether Remove was clicked.
fn variable_row(
    ui: &mut egui::Ui,
    c: &Ctx,
    space: &str,
    v: &mut CustomVariable,
    vc: &custom::VariableCheck,
    found: &Found,
) -> bool {
    // its status as a mark, the reason on hover (task 093: no status column)
    let (text, color, label, hover) = match vc.problem {
        None => {
            let w = c.tr("standard-status-written");
            ("√", c.palette.success, w.clone(), w)
        }
        Some(p) => (
            "!",
            c.palette.warning,
            c.tr(problem_key(p)),
            c.tr(problem_key(p)),
        ),
    };
    let r = ui
        .add(egui::Label::new(RichText::new(text).color(color)).sense(egui::Sense::hover()))
        .on_hover_text(hover);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &label));
    // the name
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{space}/")).color(c.palette.muted));
        let l = hidden_label(ui, &c.tr("custom-variable-name"));
        widgets::text_field(ui, &mut v.name, "Attach.Wrist", 180.0, vc.problem.is_some())
            .labelled_by(l);
        if !v.name.trim().is_empty() && vc.name != v.name.trim() {
            // what the standard's character rule writes
            c.muted(ui, vc.name.clone());
        }
    });
    // what it holds
    let mut h = holds(&v.value);
    let ty = custom::type_name(&v.value);
    let entries: Vec<MenuEntry<Holds>> = HOLDS
        .iter()
        .map(|x| {
            let t = custom::type_name(&fresh(*x, found));
            MenuEntry::item(*x, holds_text(c, *x, found)).colored(type_color(c, t))
        })
        .collect();
    if Dropdown::new("holds", holds_text(c, h, found))
        .width(200.0)
        .color(type_color(c, ty))
        .show(ui, &mut h, &entries)
        && h != holds(&v.value)
    {
        v.value = fresh(h, found);
    }
    // the value or what it points at
    ui.vertical(|ui| value_editor(ui, c, &mut v.value, found));
    widgets::button(ui, c.tr("custom-variable-remove")).clicked()
}

/// The field for what a variable holds.
fn value_editor(ui: &mut egui::Ui, c: &Ctx, value: &mut CustomValue, found: &Found) {
    let slot_picker = |ui: &mut egui::Ui, id: &str, r: &mut SlotRef| {
        let shown = slot_text(c, r);
        Dropdown::new(id, shown)
            .width(200.0)
            .search_hint(c.tr("config-search"))
            .show(ui, r, &slot_entries(c, found));
    };
    let names = |ui: &mut egui::Ui, id: &str, current: &mut String, list: Vec<String>| {
        let entries: Vec<MenuEntry<String>> = list
            .into_iter()
            .map(|m| MenuEntry::item(m.clone(), m))
            .collect();
        let shown = current.clone();
        Dropdown::new(id, shown)
            .width(200.0)
            .search_hint(c.tr("config-search"))
            .show(ui, current, &entries);
    };
    match value {
        CustomValue::Slot { slot } => slot_picker(ui, "slot", slot),
        CustomValue::NewSlot {
            parent,
            position,
            rotation,
        } => {
            ui.horizontal(|ui| {
                c.muted(ui, c.tr("custom-new-slot-under"));
                slot_picker(ui, "parent", parent);
            });
            ui.horizontal(|ui| {
                for (i, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
                    // centimetres in the field, metres in the config
                    let mut cm = position[i] * 100.0;
                    let r = ui.push_id(("position", i), |ui| {
                        Slider::new(&mut cm, -50.0..=50.0)
                            .clamp(-1000.0..=1000.0)
                            .label(c.tr_args("custom-position", &[("axis", axis.to_owned())]))
                            .decimals(1)
                            .width(110.0)
                            .show(ui)
                    });
                    if r.inner.changed() {
                        position[i] = cm / 100.0;
                    }
                }
            });
            ui.horizontal(|ui| {
                for (i, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
                    ui.push_id(("rotation", i), |ui| {
                        Slider::new(&mut rotation[i], -180.0..=180.0)
                            .clamp(-360.0..=360.0)
                            .label(c.tr_args("custom-rotation", &[("axis", axis.to_owned())]))
                            .decimals(0)
                            .width(110.0)
                            .show(ui)
                    });
                }
            });
        }
        CustomValue::Bool { value } => {
            widgets::checkbox(ui, value, c.tr("custom-value-on"));
        }
        CustomValue::Float { value } => {
            Slider::new(value, -10.0..=10.0)
                .clamp(-1.0e6..=1.0e6)
                .label(c.tr("custom-value"))
                .decimals(3)
                .width(200.0)
                .show(ui);
        }
        CustomValue::Int { value } => {
            let mut f = *value as f32;
            let r = Slider::new(&mut f, -100.0..=100.0)
                .clamp(-1.0e6..=1.0e6)
                .label(c.tr("custom-value"))
                .decimals(0)
                .width(200.0)
                .show(ui);
            if r.changed() {
                *value = f.round() as i32;
            }
        }
        CustomValue::Text { value } => {
            let l = hidden_label(ui, &c.tr("custom-value"));
            widgets::text_field(ui, value, "", 200.0, false).labelled_by(l);
        }
        CustomValue::Color { value } => {
            let l = hidden_label(ui, &c.tr("custom-value"));
            widgets::text_field(
                ui,
                value,
                &c.tr("color-placeholder-hex"),
                120.0,
                parse_rgb(value).is_none(),
            )
            .labelled_by(l);
        }
        CustomValue::Renderer { mesh } => names(ui, "mesh", mesh, found.meshes.clone()),
        CustomValue::Material { material } => {
            let list = found.materials.iter().flatten().cloned().collect();
            names(ui, "material", material, list);
        }
    }
}
