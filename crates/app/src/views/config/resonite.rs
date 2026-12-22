//! Resonite settings, one page per entry under Resonite in the setup list (doc/ui/resonite_pages.md, Resonite's pages in the
//! setup list): the Avatar page (task 141: avatar protection, the blink keys, which meshes are hidden in
//! first person, the material shader for all materials and per material (doc/mapping.md, materials) and the context
//! menu's page size (doc/mapping.md, toggles), a section each), the Assets page (task 147, [`super::resonite_assets`]) and the avatar standard's
//! variables (task 087).

use crate::widgets::HintExt as _;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use avipack_core::config::{
    AvatarConfig, AvatarStandard, CustomValue, DEFAULT_PLACEMENT_SLOT, Eyelid, FirstPerson,
    Placement, ResoniteConfig, ResoniteShader, ShapeKeyConfig, ShapeKeyPurpose, SlotPick, SlotRef,
    SlotTarget, suffix_parts,
};
use avipack_core::resonite::standard::{
    self, Context, Entry, Key, Reason, Section as StdSection, Status, Switch,
};
use eframe::egui::{self, RichText};

use super::labels::{EYELIDS, SHADERS};
use super::slot_preview::{self, Edit, Placing, Target};
use super::{Ctx, colour, seg_choice, stale_list};
use crate::state::ResonitePage as Page;
use crate::widgets::{self, Check, Dropdown, Fold, MenuEntry, Rows, Section, SlotPickKind};

/// The first person choices: `None` follows the rule.
const FIRST_PERSON: [(Option<FirstPerson>, &str); 3] = [
    (None, "first-person-auto"),
    (Some(FirstPerson::Hide), "first-person-hide"),
    (Some(FirstPerson::Show), "first-person-show"),
];

/// Which parts of the Avatar Standards page are open, while the app runs: at first "All" and its sections are and
/// the contexts are not.
#[derive(Default)]
pub struct State {
    all_closed: bool,
    closed: BTreeSet<StdSection>,
    open: BTreeSet<Context>,
    custom: super::custom_spaces::State,
    /// What the Avatar Standards and Assets pages list, for the version it was made for.
    made: Option<(u64, Rc<Made>)>,
    /// The new slot being placed in the preview window (task 094), while the window is open.
    placing: Option<Placing>,
}

/// What the pages show of the avatar, made again when it changes ([`Ctx::version`]).
pub(super) struct Made {
    pub found: standard::Found,
    /// Every slot of the avatar, for the slot pickers.
    pub slots: Vec<MenuEntry<SlotRef>>,
    /// The standard's variables.
    entries: Vec<Entry>,
    /// The package's materials, sorted.
    materials: Vec<String>,
    /// The shape keys nothing moves yet.
    free_keys: Vec<String>,
}

impl Made {
    fn new(c: &Ctx) -> Self {
        let found = c
            .derived
            .map(|d| standard::Found::of(c.setup, d))
            .unwrap_or_default();
        let mut materials: Vec<String> = found.materials.iter().flatten().cloned().collect();
        materials.sort();
        Made {
            slots: super::custom_spaces::slot_entries(c, &found),
            entries: standard::entries(&c.setup.resonite.standard, &found),
            materials,
            free_keys: found
                .shape_keys
                .iter()
                .filter(|(_, free)| **free)
                .map(|(k, _)| k.clone())
                .collect(),
            found,
        }
    }
}

impl State {
    fn made(&mut self, c: &Ctx) -> Rc<Made> {
        if let Some((version, made)) = &self.made
            && *version == c.version
        {
            return made.clone();
        }
        let made = Rc::new(Made::new(c));
        self.made = Some((c.version, made.clone()));
        made
    }

    /// The placement window's handles as last drawn (none while it is closed).
    #[cfg(test)]
    pub fn placement_handles(&self) -> Vec<(slot_preview::Handle, egui::Pos2)> {
        self.placing
            .as_ref()
            .map(|p| p.handles.clone())
            .unwrap_or_default()
    }

    /// Opens these contexts' parts and closes the others.
    #[cfg(test)]
    pub fn open_parts(&mut self, parts: &[Context]) {
        self.open = parts.iter().copied().collect();
    }

    /// The Resonite page picked in the setup list.
    pub fn ui(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig, page: Page) {
        match page {
            Page::Avatar => avatar_page(ui, c, config),
            Page::Assets => super::resonite_assets::page(ui, c, config, &self.made(c)),
            Page::Standards => standards_tab(ui, c, config, self),
        }
    }
}

/// The page is at least this wide for two columns: a material's name and its shader choices fit in half of it.
const TWO_COLUMNS: f32 = 1350.0;
/// ...and this wide for the Avatar box beside the blink keys (their label and dropdown in half of it).
const AVATAR_BESIDE_BLINK: f32 = 780.0;

/// The Avatar page: a section each for protection, the blink keys, first person, the materials' shaders and the
/// context menu, in this order down the page, or down two columns where it is wide enough.
fn avatar_page(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
    let wide = ui.available_width() >= TWO_COLUMNS;
    // both columns change the config, one after the other
    let config = RefCell::new(config);
    let wearer = |ui: &mut egui::Ui| {
        let config = &mut **config.borrow_mut();
        avatar_and_blink(ui, c, config);
        c.gap(ui);
        first_person_section(ui, c, config);
    };
    let look = |ui: &mut egui::Ui| {
        let config = &mut **config.borrow_mut();
        materials_section(ui, c, config);
        c.gap(ui);
        menu_section(ui, c, config);
    };
    if wide {
        columns(ui, c, wearer, look);
    } else {
        wearer(ui);
        c.gap(ui);
        look(ui);
    }
}

/// [`widgets::columns2`] with the usual space between the widgets inside a column.
fn columns(
    ui: &mut egui::Ui,
    c: &Ctx,
    left: impl FnOnce(&mut egui::Ui),
    right: impl FnOnce(&mut egui::Ui),
) {
    let spacing = c.metrics.item_spacing;
    widgets::columns2(
        ui,
        false,
        |ui| {
            ui.spacing_mut().item_spacing = spacing;
            left(ui)
        },
        |ui| {
            ui.spacing_mut().item_spacing = spacing;
            right(ui)
        },
    );
}

/// The Avatar box and the blink keys, side by side (equally tall) where they fit.
fn avatar_and_blink(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
    if ui.available_width() < AVATAR_BESIDE_BLINK {
        avatar_section(ui, c, config, 0.0);
        c.gap(ui);
        blink_section(ui, c, config);
        return;
    }
    let height = BLINK_KEYS as f32 * c.metrics.row_height
        + (BLINK_KEYS - 1) as f32 * c.metrics.grid_spacing.y;
    let config = RefCell::new(config);
    columns(
        ui,
        c,
        |ui| avatar_section(ui, c, &mut config.borrow_mut(), height),
        |ui| blink_section(ui, c, &mut config.borrow_mut()),
    );
}

/// The shader for all materials and per material.
fn materials_section(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
    let r = &mut config.resonite;
    // materials only meshes that are Off use are hidden, their shader kept (task 072)
    let materials = c.shown_material_names();
    let model_materials = c.material_names();
    // `None` = same as all materials.
    let mut choices: Vec<(Option<ResoniteShader>, &str)> = vec![(None, "shader-same-as-all")];
    choices.extend(SHADERS.iter().map(|(s, k)| (Some(*s), *k)));
    Section::new(c.tr("config-resonite-materials"))
        .icon(widgets::Icon::Image)
        .tip(c.tr("config-resonite-hint"))
        .show(ui, |ui| {
            egui::Grid::new("shaders")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    c.label(ui, "config-shader-all");
                    seg_choice(ui, c, &mut r.shader, &SHADERS);
                    ui.end_row();
                    let mut rows = Rows::grid(ui, "materials", c.version, materials.len(), 2);
                    for m in &materials {
                        rows.row(ui, m, |ui| {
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
                        });
                    }
                    rows.end(ui);
                });
            if materials.is_empty() {
                c.muted(ui, c.tr("config-no-materials"));
            }
            c.hidden_note(ui, model_materials.len() - materials.len());
        });
    // Shaders of materials the model no longer has are kept, not listed (task 073): a material that comes back
    // gets its old shader.
}

/// The context menu's page size.
fn menu_section(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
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

/// The avatar standard: one part "All" (the master switch) with a part per section (User-Assigned, Armature,
/// Avatar, Proposals), in them a part per context with every variable it names, each with its status: written,
/// switched off, needing a value (with the field that sets it) or not written and why (doc/resonite_avatar.md, the
/// standard page). Below it the user's own spaces.
fn standards_tab(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig, state: &mut State) {
    let lists = &*state.made(c);
    let entries = &lists.entries;
    let mut place = None;
    let enabled = config.resonite.standard.enabled;
    let title = c.tr("standard-all");
    Section::untitled().show(ui, |ui| {
        let all: Vec<&Entry> = entries.iter().collect();
        let r = summed(
            Fold::new("standard-all", title.clone(), !state.all_closed),
            c,
            &config.resonite.standard,
            &all,
        )
        // off, it is the one that switches the rest back on
        .enabled(true)
        .check(Check::of([enabled]), write_label(c, &title))
        .tip(c.tr("standard-all-hint"))
        .show(ui, |ui| {
            for (i, section) in StdSection::ALL.into_iter().enumerate() {
                if i > 0 {
                    widgets::half_gap(ui);
                }
                section_part(ui, c, config, state, section, lists);
            }
            widgets::half_gap(ui);
            place = context_part(ui, c, config, state, Context::Proposals, lists);
        });
        if r.toggled {
            state.all_closed = !state.all_closed;
        }
        if let Some(on) = r.checked {
            config.resonite.standard.enabled = on;
        }
    });
    // the user's own spaces (task 089), a section of their own
    c.gap(ui);
    if let Some((space, variable)) =
        super::custom_spaces::section(ui, c, config, lists, &mut state.custom)
    {
        place = Some(Target::Custom { space, variable });
    }
    // a new slot placed in the preview window (task 094)
    if let Some(t) = place {
        state.placing = Some(Placing::new(t));
    }
    if let Some(placing) = &mut state.placing {
        let open = match edit_of(config, &placing.target) {
            Some(edit) => placing.window(ui, c, edit, lists),
            None => false,
        };
        if !open {
            state.placing = None;
        }
    }
}

/// What a standard part's checkbox is read out as: "Write Bones".
fn write_label(c: &Ctx, title: &str) -> String {
    c.tr_args("standard-write", &[("name", title.to_owned())])
}

/// `fold` with what shows while it is closed: how many of `list` are written, and a warning with the first problem
/// the user has to fix in one that is switched on. An optional value that is not set is no problem.
fn summed(fold: Fold, c: &Ctx, s: &AvatarStandard, list: &[&Entry]) -> Fold {
    let problem = list
        .iter()
        .filter(|e| s.enabled && e.context.on(s))
        .find_map(|e| e.to_fix());
    fold.enabled(s.enabled)
        .note(c.tr_count("standard-variables", list.iter().filter(|e| e.on).count()))
        .warning(problem.map(|r| c.tr(reason_key(r))))
}

/// Opens or closes `x` in the set of those that are not as they start.
fn flip<T: Ord>(set: &mut BTreeSet<T>, x: T) {
    if !set.remove(&x) {
        set.insert(x);
    }
}

/// A section of the standard with its contexts' parts. Its checkbox is theirs together: on or off when all are,
/// else mixed.
fn section_part(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    state: &mut State,
    section: StdSection,
    lists: &Made,
) {
    let contexts = || Context::ALL.into_iter().filter(|x| x.section() == section);
    let list: Vec<&Entry> = lists
        .entries
        .iter()
        .filter(|e| e.context.section() == section)
        .collect();
    // a context with nothing in it is not shown, except the shape keys (their picker)
    let shown: Vec<Context> = contexts()
        .filter(|x| *x == Context::Blendshapes || list.iter().any(|e| e.context == *x))
        .collect();
    let s = &config.resonite.standard;
    let (title, hint) = section_keys(section);
    let title = c.tr(title);
    let r = summed(
        Fold::new(
            ("standard-section", section),
            title.clone(),
            !state.closed.contains(&section),
        ),
        c,
        s,
        &list,
    )
    .check(
        Check::of(shown.iter().map(|x| x.on(s))),
        c.tr_args("standard-write-all", &[("name", title)]),
    )
    .tip(c.tr(hint))
    .show(ui, |ui| {
        for ctx in shown {
            // only the proposals have a slot to place
            context_part(ui, c, config, state, ctx, lists);
        }
    });
    if r.toggled {
        flip(&mut state.closed, section);
    }
    if let Some(on) = r.checked {
        // the ones not shown too, so none comes back on its own
        for ctx in contexts() {
            *ctx.switch(&mut config.resonite.standard) = on;
        }
    }
}

/// A context: its switch, where its variables are added and their table (the proposals: all of them, also the ones
/// that are never written). Returns a new slot to place in the preview, when its button was clicked.
fn context_part(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    state: &mut State,
    ctx: Context,
    lists: &Made,
) -> Option<Target> {
    let list: Vec<&Entry> = lists.entries.iter().filter(|e| e.context == ctx).collect();
    let s = &config.resonite.standard;
    let on = ctx.on(s);
    let group_on = s.enabled && on;
    let (title, hint) = context_keys(ctx);
    let mut place = None;
    let r = summed(
        Fold::new(("standard", ctx), c.tr(title), state.open.contains(&ctx)),
        c,
        s,
        &list,
    )
    .check(Check::of([on]), write_label(c, &c.tr(title)))
    .tip(c.tr(hint))
    .show(ui, |ui| {
        ui.add_enabled_ui(group_on, |ui| {
            let s = &mut config.resonite.standard;
            placement_picker(ui, c, s, ctx, title, lists);
            if ctx == Context::Blendshapes {
                blendshape_picker(ui, c, s, &lists.free_keys);
            }
            if ctx == Context::Proposals {
                proposals_grid(ui, c, config, &list, lists, &mut place);
            } else if !list.is_empty() {
                entry_grid(ui, c, config, ctx, &list, lists);
            }
        });
        widgets::half_gap(ui);
    });
    if r.toggled {
        flip(&mut state.open, ctx);
    }
    if let Some(on) = r.checked {
        *ctx.switch(&mut config.resonite.standard) = on;
    }
    place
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
    lists: &Made,
) {
    let mut stored = s.placement.get(ctx.id()).cloned();
    if add_to_picker(ui, c, ("place", ctx), &mut stored, &c.tr(title), lists) {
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
/// (task 127: a new slot needs a name, a slot may have one). `stored` is what the project file holds: `None` is the
/// default ([`Placement::default_new_slot`]), and coming back to it leaves the file. `title` names the box for
/// screen readers ("Add to: <title>"). Returns whether `stored` changed.
pub(super) fn add_to_picker(
    ui: &mut egui::Ui,
    c: &Ctx,
    id: impl std::hash::Hash + std::fmt::Debug + Copy,
    stored: &mut Option<Placement>,
    title: &str,
    lists: &Made,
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
    let mut now = None;
    // the picker, below in a narrow window: whether it changed what is picked
    let pick = |ui: &mut egui::Ui, now: &mut Placement| {
        let (kind, pick) = match now {
            Placement::Own => return false,
            Placement::NewSlot(p) => (SlotPickKind::NewSlot, p),
            Placement::Slot(p) => (SlotPickKind::Target, p),
        };
        super::custom_spaces::pick_slot_of(
            ui,
            c,
            &lists.slots,
            ("place-slot", id),
            kind,
            &label,
            &mut pick.slot,
            &mut pick.suffix,
            &mut pick.color,
        )
    };
    let mut picked = false;
    let mut below = false;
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
                // a named slot: the bare avatar root is not a good target (task 145)
                Place::Slot => Some(Placement::Slot(SlotPick::root(DEFAULT_PLACEMENT_SLOT))),
            };
            changed = true;
        }
        widgets::tip(ui, c.tr("standard-place-hint"));
        let now = now.insert(stored.clone().unwrap_or_else(Placement::default_new_slot));
        below = !widgets::slot_picker_fits(ui);
        if !below {
            picked = pick(ui, now);
        }
    });
    if let Some(mut now) = now {
        if below {
            picked = pick(ui, &mut now);
        }
        if picked {
            // the default new slot is the default: left out of the project file
            *stored = (now != Placement::default_new_slot()).then_some(now);
            changed = true;
        }
    }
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

/// The proposals: the ones that need only a slot or a colour (`Booper`, `MenuToggles`, `Color.*`; task 094) with
/// their field under Target, written once set; the others marked "Not supported" with the reason on hover.
/// `place` gets a new slot to place in the preview, when its button was clicked.
fn proposals_grid(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    list: &[&Entry],
    lists: &Made,
    place: &mut Option<Target>,
) {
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
                    // no id scope around it: it would put the whole row in one cell
                    entry_row(ui, c, config, e, lists, place);
                } else {
                    not_supported(ui, c, p);
                }
                ui.end_row();
            }
        });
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
        .on_hover_hint(format!("{label}: {reason}"));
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
    lists: &Made,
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
            let mut rows = Rows::grid(ui, ("standard-rows", ctx), c.version, list.len(), 4);
            for e in list {
                rows.row(ui, &e.id, |ui| {
                    entry_row(ui, c, config, e, lists, &mut place)
                });
            }
            rows.end(ui);
        });
}

/// One entry's cells; `place` gets the entry's new slot when its "Place in preview" is clicked.
fn entry_row(
    ui: &mut egui::Ui,
    c: &Ctx,
    config: &mut AvatarConfig,
    e: &Entry,
    lists: &Made,
    place: &mut Option<Target>,
) {
    let s = &mut config.resonite.standard;
    // the switch: written unless off / off unless on; a row that can't be switched (needs a value, not supported,
    // a value row) has a mark instead, its status on hover (task 093: no status column)
    let mark =
        |ui: &mut egui::Ui, text: &str, color: egui::Color32, label: String, hover: String| {
            let r = ui
                .add(egui::Label::new(RichText::new(text).color(color)).sense(egui::Sense::hover()))
                .on_hover_hint(hover);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &label));
        };
    match (e.switch, e.status) {
        _ if let Some(r) = e.to_fix() => {
            let text = c.tr(reason_key(r));
            mark(ui, "!", c.palette.warning, text.clone(), text);
        }
        // optional: nothing is wrong while it is not set
        (_, Status::NeedsValue) => mark(
            ui,
            "–",
            c.palette.muted,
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
            let r = r.on_hover_hint(c.tr(if on {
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
                lists
                    .materials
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
                c.muted(ui, c.tr("standard-target-blendshape"));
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
                    slot_target_field(ui, c, &mut s.slots, &e.id, lists)
                })
                .inner;
            if clicked {
                *place = Some(Target::Standard(e.id.clone()));
            }
        }
        key => {
            // only text: nothing to change here
            c.muted(ui, target_text(c, key));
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
    lists: &Made,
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
    entries.extend(lists.slots.iter().map(|e| match e {
        MenuEntry::Group(g) => MenuEntry::Group(g.clone()),
        MenuEntry::Item { value, text, .. } => {
            MenuEntry::item(Pick::Slot(value.clone()), text.clone())
        }
    }));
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
            super::custom_spaces::pick_slot_of(
                ui,
                c,
                &lists.slots,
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

/// Avatar protection.
fn avatar_section(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig, min_height: f32) {
    Section::new(c.tr("config-resonite-avatar"))
        .icon(widgets::Icon::Avatar)
        .tip(c.tr("config-resonite-avatar-hint"))
        .show(ui, |ui| {
            ui.set_min_height(min_height);
            ui.horizontal(|ui| {
                widgets::checkbox(
                    ui,
                    &mut config.resonite.avatar_protection,
                    c.tr("config-avatar-protection"),
                );
                widgets::tip(ui, c.tr("config-avatar-protection-hint"));
            });
        });
}

/// How many of [`EYELIDS`] close the eyes: Blink, Blink left, Blink right.
const BLINK_KEYS: usize = 3;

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
                    for (eyelid, name) in &EYELIDS[..BLINK_KEYS] {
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
        .icon(widgets::Icon::Mesh)
        .tip(c.tr("config-first-person-hint"))
        .show(ui, |ui| {
            if meshes.is_empty() {
                c.muted(ui, c.tr("config-no-model"));
            }
            egui::Grid::new("first-person")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    let mut rows = Rows::grid(ui, "meshes", c.version, meshes.len(), 2);
                    for m in &meshes {
                        rows.row(ui, m, |ui| {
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
                        });
                    }
                    rows.end(ui);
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
