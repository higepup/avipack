//! Which warnings can be fixed in the Avatar setup, and the row of which page each is about (task 160, doc/ui/shell.md,
//! warnings): the one source for the badges' numbers, the triangles on the rows and the jump from a badge to a row, so
//! a number never counts what isn't marked.
//!
//! [`home`] lists every warning with a place in the setup. [`Marks`] is made from the open project and kept until the
//! project, its config, the last build or the language changes ([`AppState::marks`]). A warning whose row the page
//! doesn't have is a line at the top of the page ([`top_lines`]).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use avipack_core::config::{AvatarConfig, ListOrder};
use avipack_core::derived::{DerivedData, Severity, Subject, Warning};
use avipack_core::model::{decimate, uv_discard};
use avipack_core::resonite::{assets::Kind, codes as resonite};
use avipack_core::rules::codes as rules;
use avipack_core::setup_check::{self, ActionAt, Entry, codes as check};
use avipack_core::textures::assign::{self, codes as assigned};
use avipack_core::textures::repack::codes as repack;
use avipack_i18n::{FluentArgs, Localizer};
use eframe::egui;

use super::Ctx;
use super::menu_tree::{self, Item, Sections};
use crate::state::{AppState, OpenProject, ResonitePage, SetupTab};
use crate::widgets::{self, Rows, ScrollAreaExt as _};

/// What a warning is about on its page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// The page as a whole: a line at its top.
    Top,
    Toggle,
    Material,
    Set,
    File,
    ShapeKey,
    Mesh,
    /// The chains and colliders on a bone.
    Bone,
    Chain,
    Collider,
    /// The chains that name a collider.
    ColliderUser,
    Asset,
}

/// Where the warning with `code` can be fixed; none when that isn't in the setup (a file that can't be read is fixed in
/// the inputs). The Resonite writer's are where the setup they are about is made.
pub fn home(code: &str) -> Option<(SetupTab, Spot)> {
    let avatar = SetupTab::Resonite(ResonitePage::Avatar);
    let assets = SetupTab::Resonite(ResonitePage::Assets);
    Some(match code {
        assigned::SET_UNUSED => (SetupTab::Textures, Spot::Set),
        assigned::FILE_UNUSED | assigned::MAP_UNUSED => (SetupTab::Textures, Spot::File),
        // the material is gone: no row of its own
        assigned::OVERRIDE_UNKNOWN_MATERIAL => (SetupTab::Textures, Spot::Top),
        assigned::MATERIAL_NO_TEXTURES
        | assigned::AMBIGUOUS
        | assigned::WORD_MATCH
        | assigned::OVERRIDE_UNKNOWN_SET
        | assigned::OVERRIDE_UNKNOWN_FILE
        | repack::UNREADABLE
        | repack::RESIZED
        | repack::NO_SLOT
        | repack::SMOOTHNESS_DEFAULT
        | resonite::TEXTURE_UNREADABLE => (SetupTab::Textures, Spot::Material),
        uv_discard::WARN_EMPTY
        | uv_discard::WARN_TILE
        | uv_discard::WARN_PARTIAL
        | uv_discard::WARN_KEY_MISSING
        | rules::DUPLICATE_KEY => (SetupTab::ShapeKeys, Spot::ShapeKey),
        uv_discard::WARN_OVERLAP
        | uv_discard::WARN_TOO_MANY
        | uv_discard::WARN_UV_CHANNEL
        | uv_discard::WARN_NO_UV
        | rules::NO_VISEMES
        | rules::VISEMES_PARTIAL => (SetupTab::ShapeKeys, Spot::Top),
        rules::PHYSBONES_FROM_UNITY | rules::PHYSBONE_UNKNOWN_BONE | rules::PHYSBONES_GUESSED => {
            (SetupTab::PhysBones, Spot::Top)
        }
        resonite::BONE_MISSING => (SetupTab::PhysBones, Spot::Bone),
        resonite::CHAIN_EMPTY => (SetupTab::PhysBones, Spot::Chain),
        resonite::COLLIDER_MISSING => (SetupTab::PhysBones, Spot::ColliderUser),
        resonite::COLLIDER_PLANE => (SetupTab::PhysBones, Spot::Collider),
        decimate::WARN_DECIMATION_RATIO | decimate::WARN_DECIMATION_MESH => {
            (SetupTab::Variants, Spot::Mesh)
        }
        decimate::WARN_CLONE_SOURCE | decimate::WARN_CLONE_NAME => (SetupTab::Variants, Spot::Top),
        check::MESH_MISSING
        | check::KEY_MISSING
        | check::MATERIAL_MISSING
        | resonite::MATERIAL_SWAP
        | resonite::DRIVEN_TWICE
        | resonite::KEY_MISSING => (SetupTab::Toggles, Spot::Toggle),
        resonite::MENU_ICON => (SetupTab::Toggles, Spot::Top),
        resonite::NO_HUMANOID => (avatar, Spot::Top),
        resonite::ASSET_SLOT => (assets, Spot::Asset),
        _ => return None,
    })
}

/// A marked place of a page: a row, or the n-th line at its top. In the order the jump visits them.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    Top(usize),
    Toggle(Entry),
    Material(String),
    Set(String),
    File(String),
    ShapeKey { mesh: String, key: String },
    Mesh(String),
    Chain(usize),
    Collider(usize),
    Asset(Kind),
}

/// A marked place and what is wrong there.
struct Mark {
    tab: SetupTab,
    place: Place,
    text: String,
    /// The material whose saved texture choice a line at the top is about: it can be removed there.
    forget: Option<String>,
}

/// The marks of the open project.
#[derive(Default)]
pub struct Marks {
    /// By page, in the order the pages show them.
    marks: Vec<Mark>,
    at: HashMap<(SetupTab, Place), usize>,
    /// What is wrong with single actions of the toggles, for their editor.
    actions: HashMap<(Entry, ActionAt), String>,
    /// Every warning that holds now, notes and those not fixed in the setup included: what the drawer lists.
    pub warnings: Vec<Warning>,
    /// Differs from the marks made before.
    pub number: u64,
}

impl Marks {
    /// The marked places of a page (every page: none).
    pub fn count(&self, tab: Option<SetupTab>) -> usize {
        self.of(tab).count()
    }

    fn of(&self, tab: Option<SetupTab>) -> impl Iterator<Item = &Mark> {
        self.marks
            .iter()
            .filter(move |m| tab.is_none_or(|t| t == m.tab))
    }

    /// What is wrong at a place, if it is marked.
    pub fn text(&self, tab: SetupTab, place: &Place) -> Option<&str> {
        if self.marks.is_empty() {
            return None;
        }
        let at = self.at.get(&(tab, place.clone()))?;
        Some(&self.marks[*at].text)
    }

    pub fn action(&self, entry: Entry, at: ActionAt) -> Option<&str> {
        self.actions.get(&(entry, at)).map(String::as_str)
    }

    /// The marked places of a page.
    pub fn places(&self, tab: SetupTab) -> impl Iterator<Item = &Place> {
        self.of(Some(tab)).map(|m| &m.place)
    }

    /// The place after `last` (the first when it isn't among them), of a page or of all, going round.
    pub fn next(
        &self,
        tab: Option<SetupTab>,
        last: Option<&(SetupTab, Place)>,
    ) -> Option<(SetupTab, Place)> {
        let marks: Vec<&Mark> = self.of(tab).collect();
        let at = last.and_then(|(t, p)| marks.iter().position(|m| m.tab == *t && m.place == *p));
        let next = at.map_or(0, |i| (i + 1) % marks.len());
        marks.get(next).map(|m| (m.tab, m.place.clone()))
    }
}

/// A warning's text.
pub fn text(i18n: &Localizer, w: &Warning) -> String {
    let mut args = FluentArgs::new();
    for (k, v) in &w.args {
        args.set(k.as_str(), v.clone());
    }
    // `code` is a Fluent key; a missing key shows the key itself
    i18n.tr_args(&w.code, &args)
}

/// What the marks were made from.
struct Made {
    revision: u64,
    language: String,
    config: Option<AvatarConfig>,
    build: Option<Vec<Warning>>,
    other: (usize, usize),
}

/// The marks as last made.
#[derive(Default)]
pub struct Cache(Mutex<Inner>);

#[derive(Default)]
struct Inner {
    made: Option<Made>,
    marks: Arc<Marks>,
    /// What [`assign::assign`] says, made again only when the texture settings change: it goes through every name.
    textures: Option<(u64, avipack_core::config::TextureConfig, Vec<Warning>)>,
}

impl Cache {
    /// The marks of the state's project as it is now.
    pub fn get(&self, state: &AppState) -> Arc<Marks> {
        let Some((open, derived)) = state
            .project
            .as_ref()
            .and_then(|o| Some((o, o.derived.as_ref()?)))
        else {
            return Arc::default();
        };
        let mut cache = self.0.lock().expect("not poisoned");
        let build = open.last_build.as_ref().map(|b| &b.warnings);
        let other = (derived.warnings.len(), open.rule_warnings.len());
        let fresh = cache.made.as_ref().is_some_and(|m| {
            m.revision == state.revision
                && m.language == state.i18n.language()
                && m.other == other
                && m.build.as_ref() == build
                && m.config == open.config
        });
        if fresh {
            return cache.marks.clone();
        }
        let textures = open.config.as_ref().map(|c| {
            let (r, t) = (state.revision, &c.textures);
            if !cache
                .textures
                .as_ref()
                .is_some_and(|(revision, config, _)| *revision == r && config == t)
            {
                let warnings = assign::assign(derived, t).warnings;
                cache.textures = Some((r, t.clone(), warnings));
            }
            &cache.textures.as_ref().expect("filled above").2
        });
        let mut marks = make(&state.i18n, open, derived, textures);
        marks.number = cache.marks.number + 1;
        cache.marks = Arc::new(marks);
        cache.made = Some(Made {
            revision: state.revision,
            language: state.i18n.language().to_owned(),
            config: open.config.clone(),
            build: build.cloned(),
            other,
        });
        cache.marks.clone()
    }
}

fn make(
    i18n: &Localizer,
    open: &OpenProject,
    derived: &DerivedData,
    textures: Option<&Vec<Warning>>,
) -> Marks {
    let build = open.last_build.as_ref().map_or(&[][..], |b| &b.warnings);
    let mut out = Marks::default();
    let (Some(config), Some(textures)) = (&open.config, textures) else {
        // the setup can't be read: nothing to mark, the drawer lists what there is
        let all = build
            .iter()
            .chain(&derived.warnings)
            .chain(&open.rule_warnings);
        out.warnings = all.cloned().collect();
        return out;
    };
    let targets = config.targets;
    let model = derived.model.as_ref();
    let shown = |w: &Warning| {
        targets.shows_warning(w)
            // about what only meshes that are Off have (task 072)
            && !config.warning_excluded(derived, w)
            && !w.args.get("material").is_some_and(|m| {
                model.is_some_and(|model| config.material_excluded(model, m))
            })
    };
    let problems = model.map_or(Vec::new(), |m| setup_check::toggle_problems(config, m));
    // the export says of a key to hide faces with what the check says of the toggle
    let live: Vec<&Subject> = problems
        .iter()
        .filter_map(|p| p.warning.subject.as_ref())
        .collect();
    let mut build = setup_check::still_true(config, derived, build);
    build.retain(|w| {
        w.code != uv_discard::WARN_KEY_MISSING
            || !w.subject.as_ref().is_some_and(|s| live.contains(&s))
    });
    let read = derived
        .warnings
        .iter()
        .filter(|w| !w.code.starts_with(assigned::PREFIX))
        .chain(textures)
        .chain(&open.rule_warnings);

    let mut found = Found {
        config,
        derived,
        rows: RowNumbers::new(derived),
        list: Vec::new(),
        at: HashMap::new(),
        top: HashMap::new(),
    };
    for p in &problems {
        let text = text(i18n, &p.warning);
        out.actions.insert((p.entry, p.action), text.clone());
        found.add(SetupTab::Toggles, Place::Toggle(p.entry), text);
        out.warnings.push(p.warning.clone());
    }
    for w in build.iter().chain(read).filter(|w| shown(w)) {
        if w.severity != Severity::Info
            && let Some((tab, spot)) = home(&w.code)
            && tab.shown(targets)
        {
            found.warning(tab, spot, w, text(i18n, w));
        }
        out.warnings.push(w.clone());
    }
    let order = Order::new(config, derived, &found);
    let mut list = found.list;
    list.sort_by_cached_key(|m| order.of(m));
    out.at = list
        .iter()
        .enumerate()
        .map(|(i, m)| ((m.tab, m.place.clone()), i))
        .collect();
    out.marks = list;
    out
}

/// The places of the derived data's rows by their names.
#[derive(Clone)]
struct RowNumbers<'a> {
    materials: HashMap<&'a str, usize>,
    sets: HashMap<&'a str, usize>,
    files: HashMap<&'a str, usize>,
    /// Per mesh its place, and its shape keys'.
    meshes: HashMap<&'a str, usize>,
    keys: HashMap<(&'a str, &'a str), usize>,
}

fn numbered<'a, K: std::hash::Hash + Eq + 'a>(names: impl Iterator<Item = K>) -> HashMap<K, usize> {
    names.enumerate().map(|(i, n)| (n, i)).collect()
}

impl<'a> RowNumbers<'a> {
    fn new(d: &'a DerivedData) -> Self {
        let model = || d.model.iter();
        let meshes = || model().flat_map(|m| &m.meshes);
        Self {
            materials: numbered(model().flat_map(|m| &m.materials).map(|m| m.name.as_str())),
            sets: numbered(d.texture_sets.iter().map(|s| s.name.as_str())),
            files: numbered(d.texture_files.iter().map(|f| f.image.path.as_str())),
            meshes: numbered(meshes().map(|m| m.name.as_str())),
            // a separator is no row
            keys: numbered(meshes().flat_map(|m| {
                let keys = m.shape_keys.iter().filter(|k| !k.separator);
                keys.map(|k| (m.name.as_str(), k.name.as_str()))
            })),
        }
    }
}

/// The marks as they are collected.
struct Found<'a> {
    config: &'a AvatarConfig,
    derived: &'a DerivedData,
    rows: RowNumbers<'a>,
    list: Vec<Mark>,
    at: HashMap<(SetupTab, Place), usize>,
    /// The lines at each page's top so far.
    top: HashMap<SetupTab, usize>,
}

impl Found<'_> {
    /// Marks a place; one marked already gets the text too.
    fn add(&mut self, tab: SetupTab, place: Place, text: String) {
        let end = self.list.len();
        let at = *self.at.entry((tab, place.clone())).or_insert(end);
        match self.list.get_mut(at) {
            Some(m) if m.text.lines().any(|l| l == text) => {}
            Some(m) => m.text = format!("{}\n{text}", m.text),
            None => self.list.push(Mark {
                tab,
                place,
                text,
                forget: None,
            }),
        }
    }

    fn warning(&mut self, tab: SetupTab, spot: Spot, w: &Warning, text: String) {
        let places = self.places(spot, w);
        if places.is_empty() {
            let n = self.top.entry(tab).or_default();
            self.list.push(Mark {
                tab,
                place: Place::Top(*n),
                text: text.clone(),
                forget: (w.code == assigned::OVERRIDE_UNKNOWN_MATERIAL)
                    .then(|| w.args.get("material").cloned())
                    .flatten(),
            });
            *n += 1;
        }
        for place in places {
            self.add(tab, place, text.clone());
        }
    }

    /// The rows a warning is about; none when the page has no such row.
    fn places(&self, spot: Spot, w: &Warning) -> Vec<Place> {
        let arg = |name: &str| w.args.get(name).map(String::as_str);
        let rows = &self.rows;
        let pb = &self.config.physbones;
        let chains = |test: &dyn Fn(&avipack_core::config::PhysBoneChain) -> bool| {
            let shown = |root: &str| !self.config.chain_excluded(self.derived, root);
            let list = pb.chains.iter().enumerate();
            list.filter(|(_, c)| test(c) && shown(&c.root_bone))
                .map(|(i, _)| Place::Chain(i))
                .collect::<Vec<_>>()
        };
        let one = |p: Option<Place>| p.into_iter().collect();
        match (spot, &w.subject) {
            (Spot::Top, _) => Vec::new(),
            (Spot::Toggle, _) => one(arg("toggle")
                .and_then(|t| setup_check::entry_named(self.config, t))
                .map(Place::Toggle)),
            (Spot::Material, _) => {
                let material = arg("material").filter(|m| rows.materials.contains_key(m));
                one(material.map(|m| Place::Material(m.to_owned())))
            }
            (Spot::Set, Some(Subject::TextureSet { name })) => {
                let there = rows.sets.contains_key(name.as_str());
                one(there.then(|| Place::Set(name.clone())))
            }
            (Spot::File, Some(Subject::Texture { path })) => {
                let there = rows.files.contains_key(path.as_str());
                one(there.then(|| Place::File(path.clone())))
            }
            (Spot::ShapeKey, Some(Subject::ShapeKey { mesh, key })) => {
                let there = rows.keys.contains_key(&(mesh.as_str(), key.as_str()));
                one(there.then(|| Place::ShapeKey {
                    mesh: mesh.clone(),
                    key: key.clone(),
                }))
            }
            (Spot::Mesh, _) => {
                let mesh = arg("mesh").filter(|m| rows.meshes.contains_key(m));
                one(mesh.map(|m| Place::Mesh(m.to_owned())))
            }
            (Spot::Bone, _) => arg("bone").map_or(Vec::new(), |bone| {
                let mut out = chains(&|c| c.root_bone == bone);
                let on = pb.colliders.iter().enumerate();
                let on = on.filter(|(_, c)| c.bone == bone);
                out.extend(on.map(|(i, _)| Place::Collider(i)));
                out
            }),
            (Spot::Chain, _) => {
                arg("bone").map_or(Vec::new(), |bone| chains(&|c| c.root_bone == bone))
            }
            (Spot::ColliderUser, _) => arg("collider").map_or(Vec::new(), |name| {
                chains(&|c| c.colliders.iter().any(|x| x == name))
            }),
            (Spot::Collider, _) => one(arg("collider")
                .and_then(|name| pb.colliders.iter().position(|c| c.name == name))
                .map(Place::Collider)),
            (Spot::Asset, _) => one(arg("target")
                .and_then(|t| Kind::ALL.into_iter().find(|k| k.key() == t))
                .map(Place::Asset)),
            _ => Vec::new(),
        }
    }
}

/// The order the pages show their rows in (as they are when the user sorts no table).
struct Order<'a> {
    rows: RowNumbers<'a>,
    toggles: HashMap<Entry, usize>,
    chains: Vec<usize>,
    colliders: Vec<usize>,
}

impl<'a> Order<'a> {
    fn new(config: &AvatarConfig, derived: &DerivedData, found: &Found<'a>) -> Self {
        let mut marks = found.list.iter();
        let toggles = if marks.any(|m| matches!(m.place, Place::Toggle(_))) {
            let sections = Sections::of(derived.model.as_ref());
            let order = menu_tree::tree_order(config, &sections);
            numbered(order.into_iter().map(Item::entry))
        } else {
            HashMap::new()
        };
        let (lists, pb) = (&config.list_order, &config.physbones);
        Self {
            rows: found.rows.clone(),
            toggles,
            chains: ListOrder::resolve(&lists.chains, pb.chains.len()),
            colliders: ListOrder::resolve(&lists.colliders, pb.colliders.len()),
        }
    }

    /// The page, the kind of row, the row.
    fn of(&self, m: &Mark) -> (usize, usize, usize) {
        let page = SetupTab::ALL.iter().position(|t| *t == m.tab);
        let named = |names: &HashMap<&str, usize>, name: &String| names.get(name.as_str()).copied();
        let (kind, row) = match &m.place {
            Place::Top(n) => (0, Some(*n)),
            Place::Toggle(e) => (1, self.toggles.get(e).copied()),
            Place::Material(name) => (1, named(&self.rows.materials, name)),
            Place::Set(name) => (2, named(&self.rows.sets, name)),
            Place::File(path) => (3, named(&self.rows.files, path)),
            Place::ShapeKey { mesh, key } => {
                let key = (mesh.as_str(), key.as_str());
                (1, self.rows.keys.get(&key).copied())
            }
            Place::Mesh(name) => (1, named(&self.rows.meshes, name)),
            Place::Chain(i) => (1, self.chains.iter().position(|x| x == i)),
            Place::Collider(i) => (2, self.colliders.iter().position(|x| x == i)),
            Place::Asset(k) => (1, Kind::ALL.iter().position(|x| x == k)),
        };
        (page.unwrap_or(usize::MAX), kind, row.unwrap_or(usize::MAX))
    }
}

/// A jump to a place while it lasts: for a few passes its row is drawn and scrolled to wherever it is, then it stays
/// highlighted for a moment.
pub struct Jump {
    pub tab: SetupTab,
    pub place: Place,
    passes: u8,
    until: f64,
}

/// Enough for a page to open what is folded and to know its rows' heights.
const SCROLL_PASSES: u8 = 5;
const HIGHLIGHT_SECONDS: f64 = 1.5;

impl Jump {
    pub fn new(ctx: &egui::Context, tab: SetupTab, place: Place) -> Self {
        Self {
            tab,
            place,
            passes: SCROLL_PASSES,
            until: ctx.input(|i| i.time) + HIGHLIGHT_SECONDS,
        }
    }

    /// After a pass: whether it goes on.
    pub fn goes_on(&mut self, ctx: &egui::Context) -> bool {
        self.passes = self.passes.saturating_sub(1);
        let left = self.until - ctx.input(|i| i.time);
        if self.passes > 0 {
            ctx.request_repaint();
        } else if left > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
        self.passes > 0 || left > 0.0
    }
}

impl Ctx<'_> {
    /// What is wrong at a place of this page.
    pub fn marked(&self, place: &Place) -> Option<&str> {
        self.marks.text(self.tab, place)
    }

    /// Whether a badge's click is going to this place now: a long list draws the row wherever it is.
    pub fn jumps_to(&self, place: &Place) -> bool {
        self.jump
            .is_some_and(|j| j.passes > 0 && j.tab == self.tab && j.place == *place)
    }

    /// The warning triangle of a marked row, before the row's first widget; nothing for a row that isn't marked. A jump
    /// to the row scrolls here and highlights it.
    pub fn mark(&self, ui: &mut egui::Ui, place: &Place) -> bool {
        self.mark_wide(ui, place, None)
    }

    /// [`Self::mark`] in a gap of this width.
    pub fn mark_wide(&self, ui: &mut egui::Ui, place: &Place, width: Option<f32>) -> bool {
        let Some(text) = self.marked(place) else {
            return false;
        };
        let rect = widgets::warning_mark(ui, text, width).rect;
        if let Some(j) = self.jump
            && j.tab == self.tab
            && j.place == *place
        {
            let right = ui.max_rect().right().max(rect.right());
            let row = egui::Rect::from_min_max(rect.min, egui::pos2(right, rect.bottom()));
            let color = self.palette.accent;
            ui.painter()
                .rect_filled(row, 0.0, color.gamma_multiply(0.3));
            if j.passes > 0 {
                // down only: as wide as the view, so nothing scrolls sideways
                let view = egui::Rect::from_x_y_ranges(ui.clip_rect().x_range(), rect.y_range());
                let at_once = egui::style::ScrollAnimation::none();
                ui.scroll_to_rect_animation(view, Some(egui::Align::Center), at_once);
            }
        }
        true
    }

    /// A row that fills its line, with its triangle before it when it is marked.
    pub fn marked_row<R>(
        &self,
        ui: &mut egui::Ui,
        place: &Place,
        row: impl FnOnce(&mut egui::Ui) -> R,
    ) -> R {
        if self.marked(place).is_none() {
            return row(ui);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            self.mark(ui, place);
            row(ui)
        })
        .inner
    }

    /// The triangle of something folded with `count` marked rows in it.
    pub fn mark_inside(&self, ui: &mut egui::Ui, count: usize) {
        if count > 0 {
            widgets::warning_mark(ui, &self.tr_count("mark-inside", count), None);
        }
    }

    /// The triangle of an action in the editor of the picked toggle ([`Self::editing`]).
    pub fn mark_action(&self, ui: &mut egui::Ui, at: ActionAt) {
        if let Some(entry) = self.editing.get()
            && let Some(text) = self.marks.action(entry, at)
        {
            widgets::warning_mark(ui, text, None);
        }
    }
}

/// The lines over a page: its warnings that have no row on it. More than a few scroll.
pub(super) fn top_lines(ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
    let lines: Vec<&Mark> = c
        .marks
        .of(Some(c.tab))
        .filter(|m| matches!(m.place, Place::Top(_)))
        .collect();
    if lines.is_empty() {
        return;
    }
    let mut forget = None;
    egui::ScrollArea::vertical()
        .max_height(LINES_SHOWN * c.metrics.row_height)
        .auto_shrink([false, true])
        .show_in(ui, ("setup-warnings", c.tab.key()), |ui| {
            let mut rows = Rows::new(ui, "lines", c.version, lines.len());
            for m in lines {
                rows.row_kept(ui, &m.place, c.jumps_to(&m.place), |ui| {
                    ui.horizontal_top(|ui| {
                        c.mark(ui, &m.place);
                        if let Some(material) = &m.forget
                            && widgets::close_button(ui, &c.tr("config-remove")).clicked()
                        {
                            forget = Some(material.clone());
                        }
                        ui.add(egui::Label::new(&m.text).wrap());
                    });
                });
            }
            rows.end(ui);
        });
    if let Some(material) = forget {
        config.textures.assignments.remove(&material);
    }
    c.gap(ui);
}

/// How many one-line rows of [`top_lines`] are in view.
const LINES_SHOWN: f32 = 6.0;

impl Item {
    pub fn entry(self) -> Entry {
        match self {
            Item::Toggle(i) => Entry::Toggle(i),
            Item::Key(i) => Entry::Slider(i),
        }
    }

    pub fn of(entry: Entry) -> Self {
        match entry {
            Entry::Toggle(i) => Item::Toggle(i),
            Entry::Slider(i) => Item::Key(i),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every warning the setup can fix has a place, and none has gone missing from the list. Those without one are
    /// about the inputs, or only in the drawer.
    #[test]
    fn every_warning_has_a_place() {
        let elsewhere = [
            assigned::CHANNEL_UNKNOWN,
            assigned::CHANNEL_DUPLICATE,
            rules::NO_EYE_BONES,
            rules::VIEW_FROM_HEAD,
            rules::NO_VIEW_POSITION,
            rules::NO_PHYSBONES,
        ];
        let i18n = Localizer::new("en");
        for code in [
            assigned::ALL,
            repack::ALL,
            rules::ALL,
            resonite::ALL,
            check::ALL,
            decimate::WARNING_CODES,
            uv_discard::WARNING_CODES,
        ]
        .concat()
        {
            assert_eq!(home(code).is_none(), elsewhere.contains(&code), "{code}");
            assert!(i18n.has(code), "{code}");
        }
    }
}
