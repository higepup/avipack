//! Custom spaces on the Avatar Standards page (task 089; doc/ui/resonite_pages.md, custom spaces; doc/resonite_avatar.md, custom
//! spaces beside the standard): the user's own dynamic variable spaces and their variables, after the proposals.

use crate::widgets::HintExt as _;
use std::collections::BTreeSet;

use avipack_core::config::{
    AvatarConfig, CustomSpace, CustomValue, CustomVariable, SlotRef, suffix_parts,
};
use avipack_core::resonite::custom::{self, Problem};
use avipack_core::resonite::standard::{self, Found};
use eframe::egui::{self, RichText};

use super::Ctx;
use super::resonite::{Made, type_color};
use crate::widgets::{
    self, Dropdown, Fold, MenuEntry, Rows, Section, Slider, SlotPickKind, SlotPicker,
    SlotPickerText,
};

/// A variable's row asks for this after drawing.
#[derive(Default)]
struct RowOut {
    remove: bool,
    place: bool,
}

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

/// The name a new variable gets, and its new slot while the variable has none.
const NEW_VARIABLE: &str = "Variable";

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
            slot: SlotRef::Root,
            suffix: NEW_VARIABLE.to_owned(),
            color: None,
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
        Problem::NoSlotName => "custom-problem-no-slot-name",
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

/// The entries whose slot `keep` accepts, without the headings nothing is left under.
pub(super) fn retain_slots(
    entries: &[MenuEntry<SlotRef>],
    keep: impl Fn(&SlotRef) -> bool,
) -> Vec<MenuEntry<SlotRef>> {
    let mut out: Vec<MenuEntry<SlotRef>> = Vec::new();
    let mut heading = None;
    for e in entries {
        match e {
            MenuEntry::Group(g) => heading = Some(g),
            MenuEntry::Item { value, text, .. } if keep(value) => {
                out.extend(heading.take().map(|g| MenuEntry::Group(g.clone())));
                out.push(MenuEntry::item(value.clone(), text.clone()));
            }
            MenuEntry::Item { .. } => {}
        }
    }
    out
}

/// The slot picker (task 127, `widgets::SlotPicker`) on a slot of the avatar, the name below it and its colour:
/// where a new slot goes (`kind` new slot) or what variables are added to (target). `entries`: the avatar's slots
/// ([`Made::slots`]; on Resonite's Assets page not every one can hold everything), a slot that is not among them
/// still shows its name. `label` names it for screen readers. Returns whether anything changed.
#[allow(clippy::too_many_arguments)]
pub(super) fn pick_slot_of(
    ui: &mut egui::Ui,
    c: &Ctx,
    entries: &[MenuEntry<SlotRef>],
    id: impl egui::AsIdSalt,
    kind: SlotPickKind,
    label: &str,
    slot: &mut SlotRef,
    suffix: &mut String,
    color: &mut Option<String>,
) -> bool {
    let text = SlotPickerText {
        label: label.to_owned(),
        color: c.tr("slot-picker-color"),
        named: c.tr("color-named"),
        no_color: c.tr("slot-picker-no-color"),
        color_disabled: c.tr("slot-picker-color-disabled"),
        name: c.tr("slot-picker-name"),
        name_hint: c.tr("slot-picker-name-hint"),
        name_tip: c.tr(match kind {
            SlotPickKind::NewSlot => "slot-picker-name-tip-new",
            SlotPickKind::Target => "slot-picker-name-tip-target",
        }),
        name_required: c.tr("slot-picker-name-required"),
        root_warning: c.tr("slot-picker-root-warning"),
        search_hint: c.tr("config-search"),
    };
    SlotPicker::new(id, kind, entries, slot_text(c, slot), &SlotRef::Root, &text)
        .show(ui, slot, suffix, color)
}

/// A label read out as `name` (the fields after it are labelled by it), shown empty.
fn hidden_label(ui: &mut egui::Ui, name: &str) -> egui::Id {
    let r = ui.label("");
    r.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, name));
    r.id
}

/// Which parts are closed, while the app runs: at first none is.
#[derive(Default)]
pub struct State {
    closed: bool,
    /// The closed spaces, by their place in the list.
    spaces: BTreeSet<usize>,
}

/// The first problem in a space, for its closed title line.
fn first_problem(check: &custom::SpaceCheck) -> Option<Problem> {
    let mut variables = check.variables.iter().map(|v| v.problem);
    check.problem.or_else(|| variables.find_map(|p| p))
}

/// The custom spaces: add, rename and remove spaces and their variables. Returns the `(space, variable)` whose new
/// slot's "Place in preview" was clicked (task 094).
pub(super) fn section(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    made: &Made,
    state: &mut State,
) -> Option<(usize, usize)> {
    let checks = custom::check(&config.resonite.custom_spaces, &made.found);
    let spaces = &mut config.resonite.custom_spaces;
    let mut remove = None;
    let mut place = None;
    Section::untitled().show(ui, |ui| {
        let problem = checks.iter().find_map(first_problem);
        let r = Fold::new("custom-spaces", c.tr("custom-spaces"), !state.closed)
            .tip(c.tr("custom-spaces-hint"))
            .note(c.tr_count("custom-space-count", spaces.len()))
            .warning(problem.map(|p| c.tr(problem_key(p))))
            .show(ui, |ui| {
                if spaces.is_empty() {
                    c.muted(ui, c.tr("custom-spaces-none"));
                }
                if widgets::button(ui, c.tr("custom-space-add")).clicked() {
                    let name = unique("AvatarExt", |n| spaces.iter().any(|s| s.name == n));
                    spaces.push(CustomSpace {
                        name,
                        ..Default::default()
                    });
                }
                for (i, (space, check)) in spaces.iter_mut().zip(&checks).enumerate() {
                    let written = match check.problem {
                        Some(_) => 0,
                        None => check
                            .variables
                            .iter()
                            .filter(|v| v.problem.is_none())
                            .count(),
                    };
                    let title = c.tr_args("custom-space-title", &[("name", check.name.clone())]);
                    let open = !state.spaces.contains(&i);
                    let r = Fold::new(("custom-space", i), title, open)
                        .delete(c.tr("custom-space-remove"))
                        .note(c.tr_count("standard-variables", written))
                        .warning(first_problem(check).map(|p| c.tr(problem_key(p))))
                        .show(ui, |ui| {
                            if let Some(v) = space_body(ui, c, space, check, made) {
                                place = Some((i, v));
                            }
                            widgets::half_gap(ui);
                        });
                    if r.delete_clicked {
                        remove = Some(i);
                    }
                    if r.toggled && !state.spaces.remove(&i) {
                        state.spaces.insert(i);
                    }
                }
            });
        if r.toggled {
            state.closed = !state.closed;
        }
    });
    if let Some(i) = remove {
        spaces.remove(i);
        // the spaces after it move up one
        state.spaces = std::mem::take(&mut state.spaces)
            .into_iter()
            .filter(|x| *x != i)
            .map(|x| if x > i { x - 1 } else { x })
            .collect();
        return None;
    }
    place
}

/// A space's name, its problem and its variables; the variable whose "Place in preview" was clicked.
fn space_body(
    ui: &mut egui::Ui,
    c: &Ctx,
    space: &mut CustomSpace,
    check: &custom::SpaceCheck,
    made: &Made,
) -> Option<usize> {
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
    // where its variables go (task 109), as a standard box's "Add to"
    super::resonite::add_to_picker(
        ui,
        c,
        "custom-place",
        &mut space.placement,
        &check.name,
        made,
    );
    let mut remove = None;
    let mut place = None;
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
                let count = space.variables.len();
                let mut rows = Rows::grid(ui, "custom-rows", c.version, count, 5);
                for (i, (v, vc)) in space.variables.iter_mut().zip(&check.variables).enumerate() {
                    // no id scope around it: it would put the whole row in one cell
                    let out =
                        rows.row(ui, i, |ui| variable_row(ui, c, &check.name, i, v, vc, made));
                    if let Some(out) = out {
                        if out.remove {
                            remove = Some(i);
                        }
                        if out.place {
                            place = Some(i);
                        }
                    }
                }
                rows.end(ui);
            });
    }
    if let Some(i) = remove {
        space.variables.remove(i);
        place = None;
    }
    if widgets::button(ui, c.tr("custom-variable-add")).clicked() {
        let name = unique(NEW_VARIABLE, |n| {
            space.variables.iter().any(|v| v.name == n)
        });
        space.variables.push(CustomVariable {
            name,
            value: CustomValue::Slot {
                slot: SlotRef::Root,
            },
        });
    }
    place
}

/// The `i`th variable's cells (each a cell of its own: status mark, name, type, value and Remove); whether Remove or
/// "Place in preview" was clicked.
fn variable_row(
    ui: &mut egui::Ui,
    c: &Ctx,
    space: &str,
    i: usize,
    v: &mut CustomVariable,
    vc: &custom::VariableCheck,
    made: &Made,
) -> RowOut {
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
        .on_hover_hint(hover);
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
            let t = custom::type_name(&fresh(*x, &made.found));
            MenuEntry::item(*x, holds_text(c, *x, &made.found)).colored(type_color(c, t))
        })
        .collect();
    if Dropdown::new(("holds", i), holds_text(c, h, &made.found))
        .width(200.0)
        .color(type_color(c, ty))
        .show(ui, &mut h, &entries)
        && h != holds(&v.value)
    {
        v.value = fresh(h, &made.found);
        // a new slot is named after the variable until its name is changed (task 127)
        if let CustomValue::NewSlot { suffix, .. } = &mut v.value
            && !suffix_parts(&v.name).is_empty()
        {
            *suffix = v.name.trim().to_owned();
        }
    }
    // the value or what it points at
    let place = ui
        .push_id(("custom-value", i), |ui| {
            ui.vertical(|ui| value_editor(ui, c, &v.name, &mut v.value, made))
                .inner
        })
        .inner;
    RowOut {
        remove: widgets::button(ui, c.tr("custom-variable-remove")).clicked(),
        place,
    }
}

/// The field for what a variable holds (`name`: the variable's, naming its slot picker); whether a new slot's
/// "Place in preview" was clicked.
fn value_editor(
    ui: &mut egui::Ui,
    c: &Ctx,
    name: &str,
    value: &mut CustomValue,
    made: &Made,
) -> bool {
    let mut place = false;
    let slot_picker = |ui: &mut egui::Ui, id: &str, r: &mut SlotRef| {
        let shown = slot_text(c, r);
        Dropdown::new(id, shown)
            .width(200.0)
            .search_hint(c.tr("config-search"))
            .show(ui, r, &made.slots);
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
            slot,
            suffix,
            color,
            position,
            rotation,
        } => {
            // where the new slot goes (task 127): a slot of the avatar and the path below it
            pick_slot_of(
                ui,
                c,
                &made.slots,
                "new-slot",
                SlotPickKind::NewSlot,
                name,
                slot,
                suffix,
                color,
            );
            super::slot_preview::position_fields(ui, c, position, rotation);
            place = widgets::button(ui, c.tr("slot-place-open")).clicked();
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
            super::colour::hex_field(ui, c, value, &c.tr("custom-value"));
        }
        CustomValue::Renderer { mesh } => names(ui, "mesh", mesh, made.found.meshes.clone()),
        CustomValue::Material { material } => {
            let list = made.found.materials.iter().flatten().cloned().collect();
            names(ui, "material", material, list);
        }
    }
    place
}
