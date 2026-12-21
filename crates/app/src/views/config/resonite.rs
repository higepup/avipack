//! Resonite settings, one page per entry under Resonite in the setup list (doc/ui/resonite_pages.md, Resonite's pages in the
//! setup list): the avatar setup (doc/resonite_avatar.md, task 040: what the app found for it, avatar protection,
//! eye look and the blink keys), which meshes are hidden in first person, the material shader for all materials and
//! per material (doc/mapping.md, materials), the context menu's page size (doc/mapping.md, toggles), and the avatar
//! standard's variables (task 087).

use std::collections::BTreeSet;

use avipack_core::config::{
    AvatarConfig, AvatarStandard, CustomValue, Eyelid, FirstPerson, Placement, ResoniteConfig,
    ResoniteShader, ShapeKeyConfig, ShapeKeyPurpose, SlotPick, SlotRef, SlotTarget, Viseme,
    suffix_parts,
};
use avipack_core::resonite::avatar::{self, Missing};
use avipack_core::resonite::standard::{
    self, Context, Entry, Key, Reason, Section as StdSection, Status, Switch,
};
use eframe::egui::{self, RichText};

use super::labels::{EYELIDS, SHADERS};
use super::slot_preview::{self, Edit, Placing, Target};
use super::{Ctx, colour, seg_choice, stale_list};
use crate::state::ResonitePage as Page;
use crate::widgets::{self, Dropdown, MenuEntry, Section, SlotPickKind};

/// The first person choices: `None` follows the rule.
const FIRST_PERSON: [(Option<FirstPerson>, &str); 3] = [
    (None, "first-person-auto"),
    (Some(FirstPerson::Hide), "first-person-hide"),
    (Some(FirstPerson::Show), "first-person-show"),
];

/// Which long lists of the standard are open, and whether its proposals are.
#[derive(Default)]
pub struct State {
    open: BTreeSet<Context>,
    proposals_open: bool,
    /// The new slot being placed in the preview window (task 094), while the window is open.
    placing: Option<Placing>,
}

impl State {
    /// The placement window's handles as last drawn (none while it is closed).
    #[cfg(test)]
    pub fn placement_handles(&self) -> Vec<(slot_preview::Handle, egui::Pos2)> {
        self.placing
            .as_ref()
            .map(|p| p.handles.clone())
            .unwrap_or_default()
    }

    /// The Resonite page picked in the setup list.
    pub fn ui(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig, page: Page) {
        match page {
            Page::Avatar => avatar_section(ui, c, config),
            Page::FirstPerson => first_person_section(ui, c, config),
            Page::Materials => materials_tab(ui, c, config),
            Page::Menu => menu_tab(ui, c, config),
            Page::Standards => standards_tab(ui, c, config, self),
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

/// The section's title and ⓘ keys.
fn section_keys(s: StdSection) -> (&'static str, &'static str) {
    match s {
        StdSection::Equip => ("standard-section-equip", "standard-section-equip-hint"),
        StdSection::Armature => (
            "standard-section-armature",
            "standard-section-armature-hint",
        ),
        StdSection::Avatar => ("standard-section-avatar", "standard-section-avatar-hint"),
        StdSection::Proposals => ("standard-proposals", "standard-proposals-hint"),
    }
}

/// The context's title and ⓘ keys.
fn context_keys(ctx: Context) -> (&'static str, &'static str) {
    match ctx {
        Context::User => ("standard-user", "standard-user-hint"),
        Context::Bones => ("standard-bones", "standard-bones-hint"),
        Context::BodyNodes => ("standard-body-nodes", "standard-body-nodes-hint"),
        Context::Proxies => ("standard-proxies", "standard-proxies-hint"),
        Context::Anchors => ("standard-anchors", "standard-anchors-hint"),
        Context::Colliders => ("standard-colliders", "standard-colliders-hint"),
        Context::Avatar => ("standard-avatar", "standard-avatar-hint"),
        Context::Materials => ("standard-materials", "standard-materials-hint"),
        Context::Renderers => ("standard-renderers", "standard-renderers-hint"),
        Context::Blendshapes => ("standard-blendshapes", "standard-blendshapes-hint"),
        Context::Voice => ("standard-voice", "standard-voice-hint"),
        Context::Menu => ("standard-menu", "standard-menu-hint"),
        Context::Proposals => ("standard-proposals", "standard-proposals-hint"),
    }
}

/// The Fluent key of why a variable is not written.
fn reason_key(r: Reason) -> &'static str {
    match r {
        Reason::NoAvatarSetup => "standard-reason-no-avatar-setup",
        Reason::NoAwayState => "standard-reason-no-away-state",
        Reason::NoFakeBones => "standard-reason-no-fake-bones",
        Reason::NoHiding => "standard-reason-no-hiding",
        Reason::VoiceOverride => "standard-reason-voice-override",
        Reason::MenuIcons => "standard-reason-menu-icons",
        Reason::KeyMoved => "standard-reason-key-moved",
        Reason::KeyMissing => "standard-reason-key-missing",
        Reason::MaterialMissing => "standard-reason-material-missing",
        Reason::SlotMissing => "standard-reason-slot-missing",
        Reason::BadColor => "standard-reason-bad-color",
        Reason::NoSlotName => "standard-reason-no-slot-name",
        Reason::NoBoopButton => "standard-reason-no-boop-button",
        Reason::NoFonts => "standard-reason-no-fonts",
        Reason::NoUserExpansion => "standard-reason-no-user-expansion",
        Reason::NoNameList => "standard-reason-no-name-list",
        Reason::NoSpatial => "standard-reason-no-spatial",
    }
}

/// What an entry points at, for the overview (value entries show their field instead).
fn target_text(c: &Ctx, key: &Key) -> String {
    match key {
        Key::Root => c.tr("standard-target-root"),
        Key::Name => c.tr("standard-target-name"),
        Key::Systems => c.tr("standard-target-systems"),
        Key::Material(m) => m
            .clone()
            .unwrap_or_else(|| c.tr("standard-target-no-material")),
        Key::Renderer(m) | Key::RendererEnabled(m) | Key::Bone(m) => m.clone(),
        Key::BodyNode { bone, .. } => bone.clone(),
        Key::Menu => c.tr("standard-target-menu"),
        Key::User | Key::HasUser => c.tr("standard-target-user"),
        Key::Voice => c.tr("standard-target-voice"),
        Key::EyeData => c.tr("standard-target-eye-data"),
        Key::MouthData => c.tr("standard-target-mouth-data"),
        Key::Renderers | Key::Visible => c.tr("standard-target-renderers"),
        Key::Proxy(node) => c.tr_args("standard-target-proxy", &[("node", node.clone())]),
        Key::Anchor { point, side } => c.tr_args(
            "standard-target-anchor",
            &[("point", point.clone()), ("side", side.clone())],
        ),
        Key::SimplifiedCollider => c.tr("standard-target-simplified-collider"),
        Key::RigColliders => c.tr("standard-target-rig-colliders"),
        Key::VisemeAnalyzer | Key::Silence => c.tr("standard-target-viseme-analyzer"),
        Key::Strength => c.tr("standard-target-strength"),
        Key::Volume => c.tr("standard-target-volume"),
        Key::Base
        | Key::BaseVariant
        | Key::IsAway
        | Key::MaterialAway(_)
        | Key::Blendshape(_)
        | Key::BodyNodeBone
        | Key::BodyNodeHidden
        | Key::VoiceOverride
        | Key::MenuColor
        | Key::MenuIcon
        | Key::Booper
        | Key::MenuToggles
        | Key::Color(_) => String::new(),
    }
}

/// Resonite's colour for a type as text on the theme: one too dark to read is lifted to the muted text's lightness
/// (doc/resonite_avatar.md, type colours).
pub fn type_color(c: &Ctx, type_name: &str) -> egui::Color32 {
    let [r, g, b] = standard::type_color(type_name);
    let muted = c.palette.muted;
    let min = lightness(
        f32::from(muted.r()) / 255.0,
        f32::from(muted.g()) / 255.0,
        f32::from(muted.b()) / 255.0,
    );
    let [r, g, b] = lift(r, g, b, min);
    egui::Color32::from_rgb(
        (r * 255.0).round() as u8,
        (g * 255.0).round() as u8,
        (b * 255.0).round() as u8,
    )
}

/// HSL lightness.
fn lightness(r: f32, g: f32, b: f32) -> f32 {
    (r.max(g).max(b) + r.min(g).min(b)) / 2.0
}

/// The colour with at least lightness `min`, its hue and saturation kept (HSL).
fn lift(r: f32, g: f32, b: f32, min: f32) -> [f32; 3] {
    let l = lightness(r, g, b);
    if l >= min {
        return [r, g, b];
    }
    let (max, lo) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - lo;
    let s = if d == 0.0 {
        0.0
    } else {
        d / (1.0 - (2.0 * l - 1.0).abs())
    };
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    let c = (1.0 - (2.0 * min - 1.0).abs()) * s;
    let x = c * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let m = min - c / 2.0;
    let (r1, g1, b1) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [r1 + m, g1 + m, b1 + m]
}

/// Lists of more entries than this start closed.
const LONG_LIST: usize = 12;

/// The avatar standard: every variable it names, by section and context, each with its status: written, switched
/// off, needing a value (with the field that sets it) or not written and why; the proposals in a closed box at the
/// end (doc/resonite_avatar.md, the standard page).
fn standards_tab(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig, state: &mut State) {
    let found = c
        .derived
        .map(|d| standard::Found::of(config, d))
        .unwrap_or_default();
    let free_keys: Vec<String> = found
        .shape_keys
        .iter()
        .filter(|(_, free)| **free)
        .map(|(k, _)| k.clone())
        .collect();
    let mut materials: Vec<String> = found.materials.iter().flatten().cloned().collect();
    materials.sort();
    let entries = standard::entries(&config.resonite.standard, &found);
    {
        let s = &mut config.resonite.standard;
        Section::new(c.tr("standard-title"))
            .tip(c.tr("standard-hint"))
            .show(ui, |ui| {
                widgets::checkbox(ui, &mut s.enabled, c.tr("standard-enabled"));
                let count = entries.iter().filter(|e| e.on).count();
                c.muted(ui, c.tr_count("standard-count", count));
            });
    }
    for section in StdSection::ALL {
        c.gap(ui);
        let (title, hint) = section_keys(section);
        ui.horizontal(|ui| {
            ui.heading(c.tr(title));
            widgets::tip(ui, c.tr(hint));
        });
        for ctx in Context::ALL.into_iter().filter(|x| x.section() == section) {
            let list: Vec<&Entry> = entries.iter().filter(|e| e.context == ctx).collect();
            if list.is_empty() && ctx != Context::Blendshapes {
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
                        let s = &mut config.resonite.standard;
                        ui.add_enabled_ui(s.enabled, |ui| {
                            let on = ctx.switch(s);
                            let r = widgets::checkbox(ui, on, c.tr("standard-context-on"));
                            // read out with the context's name ("Write these: Meshes")
                            let (now, label) = (
                                *on,
                                format!("{}: {}", c.tr("standard-context-on"), c.tr(title)),
                            );
                            r.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::accesskit::Role::CheckBox,
                                    true,
                                    now,
                                    &label,
                                )
                            });
                        });
                        let group_on = s.enabled && ctx.on(s);
                        ui.add_enabled_ui(group_on, |ui| {
                            placement_picker(ui, c, s, ctx, title, &found);
                        });
                        if ctx == Context::Blendshapes {
                            ui.add_enabled_ui(group_on, |ui| {
                                blendshape_picker(ui, c, s, &free_keys);
                            });
                        }
                        if list.is_empty() {
                            return;
                        }
                        let show = |ui: &mut egui::Ui, config: &mut AvatarConfig| {
                            ui.add_enabled_ui(group_on, |ui| {
                                entry_grid(ui, c, config, ctx, &list, &materials, &found);
                            });
                        };
                        if !long {
                            show(ui, config);
                            return;
                        }
                        // a long list (bones) starts closed
                        let is_open = state.open.contains(&ctx);
                        let label = c.tr(if is_open {
                            "standard-hide-list"
                        } else {
                            "standard-show-list"
                        });
                        if widgets::button(ui, label).clicked() {
                            if is_open {
                                state.open.remove(&ctx);
                            } else {
                                state.open.insert(ctx);
                            }
                        }
                        if is_open {
                            show(ui, config);
                        }
                    });
            });
        }
    }
    c.gap(ui);
    let mut place = proposals_box(ui, c, config, &entries, &found, &mut state.proposals_open);
    // the user's own spaces (task 089), a section of their own
    c.gap(ui);
    if let Some((space, variable)) = super::custom_spaces::section(ui, c, config, &found) {
        place = Some(Target::Custom { space, variable });
    }
    // a new slot placed in the preview window (task 094)
    if let Some(t) = place {
        state.placing = Some(Placing::new(t));
    }
    if let Some(placing) = &mut state.placing {
        let open = match edit_of(config, &placing.target) {
            Some(edit) => placing.window(ui, c, edit, &found),
            None => false,
        };
        if !open {
            state.placing = None;
        }
    }
}

/// The new slot a placement window edits; none when it is gone (removed, or no longer a new slot).
fn edit_of<'a>(config: &'a mut AvatarConfig, t: &Target) -> Option<Edit<'a>> {
    // the window's title: the new slot's name, the last part of its path (else the variable's)
    let title = |suffix: &str, fallback: &str| {
        suffix_parts(suffix)
            .last()
            .map_or_else(|| fallback.to_owned(), |n| (*n).to_owned())
    };
    match t {
        Target::Standard(id) => match config.resonite.standard.slots.get_mut(id)? {
            SlotTarget::NewSlot {
                slot,
                suffix,
                color,
                position,
                rotation,
            } => Some(Edit {
                name: title(suffix, id),
                label: id.clone(),
                slot,
                suffix,
                color,
                position,
                rotation,
            }),
            SlotTarget::Slot { .. } => None,
        },
        Target::Custom { space, variable } => {
            let v = config
                .resonite
                .custom_spaces
                .get_mut(*space)?
                .variables
                .get_mut(*variable)?;
            let label = v.name.clone();
            match &mut v.value {
                CustomValue::NewSlot {
                    slot,
                    suffix,
                    color,
                    position,
                    rotation,
                } => Some(Edit {
                    name: title(suffix, &label),
                    label,
                    slot,
                    suffix,
                    color,
                    position,
                    rotation,
                }),
                _ => None,
            }
        }
    }
}

/// The choice of where a context's variables are added (task 093; picked with the slot picker since task 127).
#[derive(Clone, Copy, PartialEq)]
enum Place {
    /// Each on the part it points at.
    Own,
    /// A new slot: a path below a slot of the avatar.
    New,
    /// A slot of the avatar, or a path below it.
    Slot,
}

/// "Add to [ ... ]" of a standard context: [`add_to_picker`] on its entry in `placement`.
fn placement_picker(
    ui: &mut egui::Ui,
    c: &Ctx,
    s: &mut AvatarStandard,
    ctx: Context,
    title: &str,
    found: &standard::Found,
) {
    let mut stored = s.placement.get(ctx.id()).cloned();
    if add_to_picker(ui, c, ("place", ctx), &mut stored, &c.tr(title), found) {
        match stored {
            Some(p) => {
                s.placement.insert(ctx.id().to_owned(), p);
            }
            None => {
                s.placement.remove(ctx.id());
            }
        }
    }
}

/// "Add to [ ... ]": where a box's or custom space's variables are added: a new slot (the default, `Variables`
/// under the root), each on its part, or a slot of the avatar; a new slot and a slot are picked with the slot picker
/// (task 127: a new slot needs a path, a slot may have one). `stored` is what the project file holds: `None` is the
/// default ([`Placement::default_new_slot`]), and coming back to it leaves the file. `title` names the box for
/// screen readers ("Add to: <title>"). Returns whether `stored` changed.
pub(super) fn add_to_picker(
    ui: &mut egui::Ui,
    c: &Ctx,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    stored: &mut Option<Placement>,
    title: &str,
    found: &standard::Found,
) -> bool {
    let placement = stored.clone().unwrap_or_else(Placement::default_new_slot);
    let mut current = match &placement {
        Placement::Own => Place::Own,
        Placement::NewSlot(_) => Place::New,
        Placement::Slot(_) => Place::Slot,
    };
    let text = |p: Place| match p {
        Place::Own => c.tr("standard-place-own"),
        Place::New => c.tr("standard-place-new"),
        Place::Slot => c.tr("standard-place-slot"),
    };
    // a new slot first: it is the default
    let entries: Vec<MenuEntry<Place>> = [Place::New, Place::Own, Place::Slot]
        .into_iter()
        .map(|p| MenuEntry::item(p, text(p)))
        .collect();
    let label = format!("{}: {}", c.tr("standard-place"), title);
    let mut changed = false;
    ui.horizontal(|ui| {
        let l = ui.label(c.tr("standard-place"));
        l.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &label));
        if Dropdown::new(id, text(current))
            .width(150.0)
            .show(ui, &mut current, &entries)
        {
            *stored = match current {
                Place::Own => Some(Placement::Own),
                // the default: left out of the project file
                Place::New => None,
                // the avatar root until another slot is picked
                Place::Slot => Some(Placement::Slot(SlotPick::default())),
            };
            changed = true;
        }
        let mut now = stored.clone().unwrap_or_else(Placement::default_new_slot);
        let picked = match &mut now {
            Placement::Own => None,
            Placement::NewSlot(p) => Some((SlotPickKind::NewSlot, p)),
            Placement::Slot(p) => Some((SlotPickKind::Target, p)),
        };
        if let Some((kind, pick)) = picked
            && super::custom_spaces::pick_slot(
                ui,
                c,
                found,
                ("place-slot", id),
                kind,
                &label,
                &mut pick.slot,
                &mut pick.suffix,
                &mut pick.color,
            )
        {
            // the default new slot is the default: left out of the project file
            *stored = (now != Placement::default_new_slot()).then_some(now);
            changed = true;
        }
        widgets::tip(ui, c.tr("standard-place-hint"));
    });
    changed
}

/// The shape keys to add as `Blendshape.<key>`: the free ones (no toggle, slider, cycler or face driver moves
/// them), not yet picked.
fn blendshape_picker(ui: &mut egui::Ui, c: &Ctx, s: &mut AvatarStandard, free: &[String]) {
    let mut entries = vec![MenuEntry::item(None, c.tr("standard-blendshape-add"))];
    entries.extend(
        free.iter()
            .filter(|k| !s.blendshape_keys.contains(*k))
            .map(|k| MenuEntry::item(Some(k.clone()), k.clone())),
    );
    let mut picked: Option<String> = None;
    ui.horizontal(|ui| {
        if Dropdown::new("standard-blendshape-add", c.tr("standard-blendshape-add"))
            .width(240.0)
            .search_hint(c.tr("config-search"))
            .show(ui, &mut picked, &entries)
            && let Some(k) = picked.take()
        {
            s.blendshape_keys.insert(k);
        }
        widgets::tip(ui, c.tr("standard-blendshape-add-hint"));
    });
}

/// The proposals, closed until opened: the ones that need only a slot or a colour (`Booper`, `MenuToggles`,
/// `Color.*`; task 094) with their field under Target, written once set; the others marked "Not supported" with
/// the reason on hover. Returns a new slot to place in the preview, when its button was clicked.
fn proposals_box(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    entries: &[Entry],
    found: &standard::Found,
    open: &mut bool,
) -> Option<Target> {
    let list: Vec<&Entry> = entries
        .iter()
        .filter(|e| e.context == Context::Proposals)
        .collect();
    let mut place = None;
    let title = "standard-proposals";
    let r = Section::new(c.tr(title))
        .tip(c.tr("standard-proposals-hint"))
        .collapsible(*open, c.tr(title))
        .note(
            RichText::new(c.tr_count("standard-variables", standard::PROPOSALS.len()))
                .color(c.palette.muted),
        )
        .show(ui, |ui| {
            let s = &mut config.resonite.standard;
            ui.add_enabled_ui(s.enabled, |ui| {
                let on = Context::Proposals.switch(s);
                let r = widgets::checkbox(ui, on, c.tr("standard-context-on"));
                let (now, label) = (
                    *on,
                    format!("{}: {}", c.tr("standard-context-on"), c.tr(title)),
                );
                r.widget_info(|| {
                    egui::WidgetInfo::selected(egui::accesskit::Role::CheckBox, true, now, &label)
                });
            });
            let group_on = s.enabled && s.proposals;
            ui.add_enabled_ui(group_on, |ui| {
                placement_picker(ui, c, s, Context::Proposals, title, found);
            });
            ui.add_enabled_ui(group_on, |ui| {
                egui::Grid::new("standard-proposals")
                    .spacing(c.metrics.grid_spacing)
                    .show(ui, |ui| {
                        c.muted(ui, "");
                        c.muted(ui, c.tr("standard-column-variable"));
                        c.muted(ui, c.tr("standard-column-type"));
                        c.muted(ui, c.tr("standard-column-target"));
                        ui.end_row();
                        for p in standard::PROPOSALS {
                            if let Some(e) = list.iter().find(|e| e.id == p.name) {
                                ui.push_id(("proposal", p.name), |ui| {
                                    entry_row(ui, c, config, e, &[], found, &mut place);
                                });
                            } else {
                                not_supported(ui, c, p);
                            }
                            ui.end_row();
                        }
                    });
            });
        });
    if r.toggled {
        *open = !*open;
    }
    place
}

/// A proposal that is never written: a muted `–` read out as "Not supported" (why on hover), its name muted, its
/// type, and the proposal it belongs to.
fn not_supported(ui: &mut egui::Ui, c: &Ctx, p: &standard::Proposal) {
    let reason = p.never.map(|r| c.tr(reason_key(r))).unwrap_or_default();
    let label = c.tr("standard-status-not-written");
    let r = ui
        .add(
            egui::Label::new(RichText::new("–").color(c.palette.muted)).sense(egui::Sense::hover()),
        )
        .on_hover_text(format!("{label}: {reason}"));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &label));
    c.muted(ui, format!("{}/{}", standard::SPACE, p.name));
    ui.label(RichText::new(p.type_name).color(type_color(c, p.type_name)));
    c.muted(ui, p.group);
}

/// One row per entry: its switch (or a mark for its status), the variable's (fixed) name, its type and what it
/// points at or the field that sets its value.
fn entry_grid(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    ctx: Context,
    list: &[&Entry],
    materials: &[String],
    found: &standard::Found,
) {
    // only the proposals have a new slot to place, and they have a box of their own
    let mut place = None;
    egui::Grid::new(("standard-grid", ctx))
        .spacing(c.metrics.grid_spacing)
        .show(ui, |ui| {
            c.muted(ui, "");
            c.muted(ui, c.tr("standard-column-variable"));
            c.muted(ui, c.tr("standard-column-type"));
            c.muted(ui, c.tr("standard-column-target"));
            ui.end_row();
            for e in list {
                entry_row(ui, c, config, e, materials, found, &mut place);
                ui.end_row();
            }
        });
}

/// One entry's cells; `place` gets the entry's new slot when its "Place in preview" is clicked.
fn entry_row(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    e: &Entry,
    materials: &[String],
    found: &standard::Found,
    place: &mut Option<Target>,
) {
    let s = &mut config.resonite.standard;
    // the switch: written unless off / off unless on; a row that can't be switched (needs a value, not supported,
    // a value row) has a mark instead, its status on hover (task 093: no status column)
    let mark =
        |ui: &mut egui::Ui, text: &str, color: egui::Color32, label: String, hover: String| {
            let r = ui
                .add(egui::Label::new(RichText::new(text).color(color)).sense(egui::Sense::hover()))
                .on_hover_text(hover);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &label));
        };
    match (e.switch, e.status) {
        (_, Status::NeedsValue) => mark(
            ui,
            "!",
            c.palette.warning,
            c.tr("standard-status-needs-value"),
            c.tr("standard-status-needs-value-hint"),
        ),
        (_, Status::NotWritten(r)) => mark(
            ui,
            "–",
            c.palette.muted,
            c.tr("standard-status-not-written"),
            format!(
                "{}: {}",
                c.tr("standard-status-not-written"),
                c.tr(reason_key(r))
            ),
        ),
        (Switch::Value, Status::Off) => mark(
            ui,
            "·",
            c.palette.muted,
            c.tr("standard-status-off"),
            c.tr("standard-status-off"),
        ),
        (Switch::Value | Switch::Never, _) => mark(
            ui,
            "√",
            c.palette.success,
            c.tr("standard-status-written"),
            c.tr("standard-status-written"),
        ),
        (Switch::On | Switch::Off, _) => {
            let default_on = e.switch == Switch::On;
            let mut on = if default_on {
                !s.off.contains(&e.id)
            } else {
                s.on.contains(&e.id)
            };
            let r = ui
                .push_id(("switch", &e.id), |ui| widgets::checkbox(ui, &mut on, ""))
                .inner;
            // read out (and found by tests) by the variable it switches
            r.widget_info(|| {
                egui::WidgetInfo::selected(egui::accesskit::Role::CheckBox, true, on, &e.id)
            });
            let r = r.on_hover_text(c.tr(if on {
                "standard-status-written"
            } else {
                "standard-status-off"
            }));
            if r.changed() {
                let set = if default_on { &mut s.off } else { &mut s.on };
                if on == default_on {
                    set.remove(&e.id);
                } else {
                    set.insert(e.id.clone());
                }
            }
        }
    }
    // the name: the standard's, fixed (that is its point; task 093)
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{}/", standard::SPACE)).color(c.palette.muted));
        if e.switch == Switch::Never {
            c.muted(ui, e.name.clone());
        } else {
            ui.label(e.name.clone());
        }
    });
    let ty = e.kind.type_name();
    ui.label(RichText::new(ty).color(type_color(c, ty)));
    // what it points at, or the field that sets its value (read out as "<variable> value")
    let value_label = |ui: &mut egui::Ui| {
        let r = ui.label("");
        r.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::accesskit::Role::Label,
                true,
                format!("{} value", e.id),
            )
        });
        r.id
    };
    match &e.key {
        Key::Base => {
            let s = &mut config.resonite.standard;
            ui.horizontal(|ui| {
                let l = value_label(ui);
                widgets::text_field(ui, &mut s.base, &c.tr("standard-base-hint"), 200.0, false)
                    .labelled_by(l);
            });
        }
        Key::BaseVariant => {
            let s = &mut config.resonite.standard;
            ui.horizontal(|ui| {
                let l = value_label(ui);
                widgets::text_field(
                    ui,
                    &mut s.base_variant,
                    &c.tr("standard-base-variant-hint"),
                    200.0,
                    false,
                )
                .labelled_by(l);
            });
        }
        Key::MaterialAway(m) => {
            let s = &mut config.resonite.standard;
            let mut current = s.away_materials.get(m).cloned();
            let mut entries = vec![MenuEntry::item(None, c.tr("standard-away-none"))];
            entries.extend(
                materials
                    .iter()
                    .filter(|x| *x != m)
                    .map(|x| MenuEntry::item(Some(x.clone()), x.clone())),
            );
            let shown = current
                .clone()
                .unwrap_or_else(|| c.tr("standard-away-none"));
            if Dropdown::new(("away", m), shown)
                .width(200.0)
                .search_hint(c.tr("config-search"))
                .show(ui, &mut current, &entries)
            {
                match current {
                    Some(a) => s.away_materials.insert(m.clone(), a),
                    None => s.away_materials.remove(m),
                };
            }
        }
        Key::Blendshape(k) => {
            ui.horizontal(|ui| {
                ui.label(c.tr("standard-target-blendshape"));
                if widgets::button(ui, c.tr("standard-blendshape-remove")).clicked() {
                    config.resonite.standard.blendshape_keys.remove(k);
                }
            });
        }
        Key::MenuColor => {
            // the top menu's colour, the same field as in the toggles tree's menu
            ui.push_id("menu-color", |ui| {
                colour::hex_field(
                    ui,
                    c,
                    &mut config.menu.top.color,
                    &format!("{} value", e.id),
                );
            });
        }
        Key::Color(_) => {
            let s = &mut config.resonite.standard;
            let mut v = s.colors.get(&e.id).cloned().unwrap_or_default();
            let changed = ui
                .push_id(("color", &e.id), |ui| {
                    colour::hex_field(ui, c, &mut v, &format!("{} value", e.id))
                })
                .inner;
            if changed {
                if v.trim().is_empty() {
                    s.colors.remove(&e.id);
                } else {
                    s.colors.insert(e.id.clone(), v);
                }
            }
        }
        Key::Booper | Key::MenuToggles => {
            let s = &mut config.resonite.standard;
            let clicked = ui
                .push_id(("slot", &e.id), |ui| {
                    slot_target_field(ui, c, &mut s.slots, &e.id, found)
                })
                .inner;
            if clicked {
                *place = Some(Target::Standard(e.id.clone()));
            }
        }
        key => {
            ui.label(target_text(c, key));
        }
    }
}

/// The choice in a slot field (task 094).
#[derive(Clone, PartialEq)]
enum Pick {
    Unset,
    New,
    Slot(SlotRef),
}

/// A slot variable's field: "Not set", "A new slot" or a slot of the avatar; a new slot has its name, the slot it
/// is under, its position and rotation and "Place in preview". Returns whether that button was clicked.
fn slot_target_field(
    ui: &mut egui::Ui,
    c: &Ctx,
    slots: &mut std::collections::BTreeMap<String, SlotTarget>,
    id: &str,
    found: &standard::Found,
) -> bool {
    let mut current = match slots.get(id) {
        None => Pick::Unset,
        Some(SlotTarget::NewSlot { .. }) => Pick::New,
        Some(SlotTarget::Slot { slot }) => Pick::Slot(slot.clone()),
    };
    let shown = match &current {
        Pick::Unset => c.tr("standard-slot-unset"),
        Pick::New => c.tr("standard-place-new"),
        Pick::Slot(r) => super::custom_spaces::slot_text(c, r),
    };
    let mut entries = vec![
        MenuEntry::item(Pick::Unset, c.tr("standard-slot-unset")),
        MenuEntry::item(Pick::New, c.tr("standard-place-new")),
    ];
    entries.extend(
        super::custom_spaces::slot_entries(c, found)
            .into_iter()
            .map(|e| match e {
                MenuEntry::Group(g) => MenuEntry::Group(g),
                MenuEntry::Item { value, text, .. } => MenuEntry::item(Pick::Slot(value), text),
            }),
    );
    let mut clicked = false;
    ui.vertical(|ui| {
        if Dropdown::new("slot-target", shown)
            .width(220.0)
            .search_hint(c.tr("config-search"))
            .show(ui, &mut current, &entries)
        {
            match &current {
                Pick::Unset => {
                    slots.remove(id);
                }
                Pick::New => {
                    // named after the variable, under the root (task 127)
                    slots.insert(
                        id.to_owned(),
                        SlotTarget::NewSlot {
                            slot: SlotRef::Root,
                            suffix: id.to_owned(),
                            color: None,
                            position: [0.0; 3],
                            rotation: [0.0; 3],
                        },
                    );
                }
                Pick::Slot(r) => {
                    slots.insert(id.to_owned(), SlotTarget::Slot { slot: r.clone() });
                }
            }
        }
        if let Some(SlotTarget::NewSlot {
            slot,
            suffix,
            color,
            position,
            rotation,
        }) = slots.get_mut(id)
        {
            // where the new slot goes (task 127): a slot of the avatar and the path below it
            super::custom_spaces::pick_slot(
                ui,
                c,
                found,
                "slot-new",
                SlotPickKind::NewSlot,
                id,
                slot,
                suffix,
                color,
            );
            slot_preview::position_fields(ui, c, position, rotation);
            clicked = widgets::button(ui, c.tr("slot-place-open")).clicked();
        }
    });
    clicked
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
