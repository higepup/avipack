//! The box "Compare with the project" (task 124): a variant picker and the comparison of the last read with what
//! that variant's package would contain. Refresh reads the avatar again and compares again; the project's side is
//! built again only when the project changed (see [`super::project`]). Since task 132 the rows show on each
//! module's own page ([`super::inline`]: the Bones page, Meshes & variants), with Take and Send; this box keeps one
//! line of counts per module with a link to its page. A Send ([`Comparison::request_send`]) first brings the
//! project's side up to date with the config (an edit or a Take on the Bones page), then plans ([`super::sync`]).
//! The project's side comes from the read data alone (task 134): no Blender export.

use std::sync::Arc;
use std::time::SystemTime;

use avipack_core::resonite::expected::{Key, KeyedTree};
use avipack_core::resonite::glb;
use avipack_i18n::{FluentArgs, Localizer};
use avipack_link::compare::{
    Aligned, Context, FieldName, Link, ModuleResult, RowKind, Shown, align, compare, links_for,
    modules,
};
use avipack_link::live::Target;
use avipack_link::modules::colliders::{self, InGameSphere, ProjectOnlySphere, WorldOnlySphere};
use avipack_link::modules::dynamic_bones::{self, InGameChain, ProjectOnly};
use avipack_link::modules::meshes::{self, InGameMesh};
use avipack_link::write::Pick;
use eframe::egui::{self, RichText};

use super::project::{Building, ProjectError, ProjectInput, remove_old_link_folder};
use super::refresh::Item;
use super::sync::{Action, Syncs};
use super::world::{LiveRead, World};
use crate::state::{AppState, SetupTab};
use crate::theme;
use crate::widgets::{self, Dropdown, MenuEntry, Section};

/// The project's side for one variant.
struct ProjectTree {
    variant: Option<String>,
    fingerprint: u64,
    /// `None`: the variant is not built for Resonite.
    tree: Option<Arc<KeyedTree>>,
    /// Counts up with every tree, so a result knows which one it is of.
    version: u64,
}

/// One comparison's outcome.
pub struct Compared {
    pub modules: Vec<ModuleResult>,
    /// The read it is of ([`LiveRead::at`]).
    pub read_at: SystemTime,
    tree_version: u64,
    /// The variant it is of.
    pub variant: Option<String>,
    /// The dynamic bones module's chains the world has, and the project's it lacks (the Bones page, task 132).
    pub chains: Vec<InGameChain>,
    pub project_only: Vec<ProjectOnly>,
    /// The colliders module's spheres (task 167): of the project's colliders in the world, of those the world lacks,
    /// and those only the world has.
    pub spheres: Vec<InGameSphere>,
    pub spheres_project_only: Vec<ProjectOnlySphere>,
    pub spheres_world_only: Vec<WorldOnlySphere>,
    /// The meshes module's meshes (Meshes & variants, task 132).
    pub meshes: Vec<InGameMesh>,
    /// The read matched to the project (task 135): what a Send plans on and what a manual link is made from.
    pub aligned: Aligned,
    /// The project's side it is of.
    project: Arc<KeyedTree>,
    /// The manual links it was made with ([`Comparison::link`]).
    links_version: u64,
}

/// What a Send on the Bones page writes (task 132).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendWhat {
    /// Send all: every chain that differs, every chain only in the project (`Pick::All`).
    All,
    /// The project's chain whose Resonite chains have these root bones.
    Roots(Vec<String>),
    /// The chain only in the world on this host slot with this root (its removal).
    WorldOnly { slot: String, root: String },
    /// Every collider that differs or is only in the project (task 167).
    Colliders,
    /// The project's collider of this name.
    Collider(String),
    /// The collider sphere only in the world (its removal).
    WorldOnlyCollider(Key),
}

impl SendWhat {
    /// The module that writes it.
    pub fn module(&self) -> &'static str {
        match self {
            SendWhat::All | SendWhat::Roots(_) | SendWhat::WorldOnly { .. } => "dynamic_bones",
            SendWhat::Colliders | SendWhat::Collider(_) | SendWhat::WorldOnlyCollider(_) => {
                "colliders"
            }
        }
    }
}

impl Compared {
    /// Changes with what it was made of: the read, the project's side, the manual matches.
    pub fn made_of(&self) -> (SystemTime, u64, u64) {
        (self.read_at, self.tree_version, self.links_version)
    }

    /// How many spheres the compared project has for a collider, and the bone they are on (its slot's name).
    pub fn collider_as_compared(&self, name: &str) -> (usize, Option<&str>) {
        let mut of = self.project.colliders.iter().filter(|c| c.collider == name);
        let first = of.next();
        let bone = first
            .and_then(|c| self.project.slot(&c.bone))
            .map(|s| s.name.as_str());
        (usize::from(first.is_some()) + of.count(), bone)
    }
}

#[derive(Default)]
pub struct Comparison {
    /// The variant compared with (`None`: the base avatar).
    pub variant: Option<String>,
    /// The user asked for a comparison; from then on each new read is compared too.
    active: bool,
    /// Whether the project is to be looked at again (Compare, a new read, another variant).
    recheck: bool,
    /// The read the last check was for.
    checked_read: Option<SystemTime>,
    tree: Option<ProjectTree>,
    /// A GLB used instead of the stand-in (UI tests).
    model: Option<Arc<glb::Model>>,
    versions: u64,
    building: Option<Building>,
    pub result: Option<Compared>,
    pub error: Option<ProjectError>,
    /// The sync of a module's rows (task 126).
    pub sync: Syncs,
    /// A Send waiting for the project's side to be current (task 132).
    send: Option<SendWhat>,
    /// Where the last Send was asked for: its confirm, progress and report show there.
    pub sent_from: Option<SendWhat>,
    /// The user's manual matches for this session (task 135): kept until another avatar is picked or the link
    /// connects again ([`World::generation`]).
    pub links: Vec<Link>,
    links_version: u64,
    links_generation: u64,
    /// The project's side and collider [`Comparison::collider_changed`] last asked a new one for.
    asked: Option<(u64, String, usize, String)>,
}

impl Comparison {
    /// Builds the project's side from the GLB at `path` as it is from now on, instead of the stand-in (UI tests: a
    /// project whose derived data is made up).
    #[cfg(test)]
    pub fn use_glb(&mut self, path: &std::path::Path) {
        self.model = Some(Arc::new(glb::Model::read(path).expect("a GLB")));
        self.tree = None;
    }

    pub fn building(&self) -> bool {
        self.building.is_some()
    }

    /// The current result, while it is of the last read.
    pub fn current<'a>(&'a self, world: &World) -> Option<&'a Compared> {
        let live = world.live.as_ref()?;
        self.result
            .as_ref()
            .filter(|r| self.active && r.read_at == live.at)
    }

    /// Asks for a Send: the project's side is checked against the config first (built again when it changed),
    /// then the sync is planned on the comparison and its confirm opens where `what` was asked for.
    pub fn request_send(&mut self, what: SendWhat) {
        if !self.active {
            return;
        }
        self.recheck = true;
        self.sent_from = Some(what.clone());
        self.send = Some(what);
    }

    /// A collider was given other spheres or another bone than the compared project has (task 167): the project's side
    /// is built again, so the values shown belong to the right sphere. Asked once for the same state: a collider the
    /// package leaves out never lines up.
    pub fn collider_changed(&mut self, name: &str, spheres: usize, bone: &str) {
        let Some(r) = self.result.as_ref() else {
            return;
        };
        if !self.active || self.building() || self.sync.active() {
            return;
        }
        let state = (r.tree_version, name.to_owned(), spheres, bone.to_owned());
        if self.asked.as_ref() != Some(&state) {
            self.asked = Some(state);
            self.recheck = true;
        }
    }

    /// Matches `project_row` of `module` with `world_row` by hand (task 135), for this session: the module's pins
    /// replace any link of the same slots; compared again at once.
    pub fn link(&mut self, module: &'static str, project_row: usize, world_row: usize) {
        let (Some(r), Some(m)) = (self.result.as_ref(), avipack_link::compare::module(module))
        else {
            return;
        };
        let new = links_for(
            m,
            &Context::of(&r.project, &r.aligned),
            project_row,
            world_row,
        );
        if new.is_empty() {
            return;
        }
        self.links.retain(|l| !new.iter().any(|n| n.same_thing(l)));
        self.links.extend(new);
        self.links_version += 1;
    }

    /// The world's things a project row of `module` can be matched with by hand: (row, name, percent), best first.
    pub fn candidates(&self, module: &str, project_row: usize) -> Vec<(usize, String, u8)> {
        let Some(r) = self.result.as_ref() else {
            return Vec::new();
        };
        let (Some(m), Some(by)) = (
            r.modules.iter().find(|m| m.id == module),
            avipack_link::compare::module(module),
        ) else {
            return Vec::new();
        };
        avipack_link::compare::candidates(
            by,
            &m.rows,
            &Context::of(&r.project, &r.aligned),
            project_row,
        )
        .into_iter()
        .map(|(i, pc)| (i, m.rows[i].subject.clone(), pc))
        .collect()
    }

    /// The world ids behind an item a page shows (task 136): what its targeted re-read reads, from the modules
    /// (`Module::ids_for`) on the current comparison. Empty without one.
    pub fn targets(&self, item: &Item, world: &World) -> Vec<Target> {
        let Some(r) = self.current(world) else {
            return Vec::new();
        };
        let cx = Context::of(&r.project, &r.aligned);
        let rows_of = |id: &str| -> Vec<usize> {
            r.modules
                .iter()
                .find(|m| m.id == id)
                .map(|m| {
                    m.rows
                        .iter()
                        .enumerate()
                        .filter(|(_, row)| row.kind != RowKind::OnlyInProject)
                        .map(|(i, _)| i)
                        .collect()
                })
                .unwrap_or_default()
        };
        let picked: Vec<(&'static str, Vec<usize>)> = match item {
            Item::Chain(roots) => vec![(
                "dynamic_bones",
                r.chains
                    .iter()
                    .filter(|c| c.kind != RowKind::OnlyInWorld && roots.contains(&c.root))
                    .map(|c| c.row)
                    .collect(),
            )],
            Item::Collider(name) => vec![(
                "colliders",
                r.spheres
                    .iter()
                    .filter(|s| s.collider == *name)
                    .map(|s| s.row)
                    .collect(),
            )],
            Item::Meshes => vec![("meshes", rows_of("meshes"))],
            Item::All => modules()
                .iter()
                .map(|m| (m.id(), rows_of(m.id())))
                .collect(),
        };
        let mut out = Vec::new();
        for (id, rows) in picked {
            if let Some(m) = avipack_link::compare::module(id) {
                for row in rows {
                    out.extend(m.ids_for(&cx, row));
                }
            }
        }
        out
    }

    /// Whether a Send waits for the project's side.
    pub fn send_waiting(&self) -> bool {
        self.send.is_some()
    }

    /// Moves the comparison and a sync along; called every frame, whatever page is shown.
    pub fn update(&mut self, ctx: &egui::Context, state: &AppState, world: &mut World) {
        if world.generation != self.links_generation {
            self.links_generation = world.generation;
            if !self.links.is_empty() {
                self.links.clear();
                self.links_version += 1;
            }
        }
        self.sync.step(world);
        self.step(ctx, state, world.live.as_ref());
        if self.send.is_none() || self.building.is_some() || self.recheck {
            return;
        }
        let Some(t) = self.tree.as_ref().filter(|t| t.variant == self.variant) else {
            return;
        };
        let (Some(live), Some(result)) = (world.live.as_ref(), self.result.as_ref()) else {
            self.send = None;
            return;
        };
        // a targeted re-read under way changes the read the plan would be made on (task 136)
        if result.read_at != live.at || result.tree_version != t.version || world.rereading_any() {
            return;
        }
        let what = self.send.take().expect("checked above");
        let rows: std::collections::BTreeSet<usize> = match &what {
            SendWhat::All | SendWhat::Colliders => Default::default(),
            SendWhat::Collider(name) => result
                .spheres
                .iter()
                .filter(|s| s.collider == *name)
                .map(|s| s.row)
                .chain(
                    result
                        .spheres_project_only
                        .iter()
                        .filter(|s| s.collider == *name)
                        .map(|s| s.row),
                )
                .collect(),
            SendWhat::WorldOnlyCollider(key) => result
                .spheres_world_only
                .iter()
                .filter(|s| s.key == *key)
                .map(|s| s.row)
                .collect(),
            SendWhat::Roots(roots) => result
                .chains
                .iter()
                .filter(|c| c.kind != RowKind::OnlyInWorld && roots.contains(&c.root))
                .map(|c| c.row)
                .chain(
                    result
                        .project_only
                        .iter()
                        .filter(|p| roots.contains(&p.root))
                        .map(|p| p.row),
                )
                .collect(),
            SendWhat::WorldOnly { slot, root } => result
                .chains
                .iter()
                .filter(|c| c.kind == RowKind::OnlyInWorld && c.slot == *slot && c.root == *root)
                .map(|c| c.row)
                .collect(),
        };
        let module = what.module();
        let pick = match what {
            SendWhat::All | SendWhat::Colliders => Pick::All,
            _ => Pick::Rows(rows),
        };
        let tree = t.tree.clone();
        let aligned = result.aligned.clone();
        self.sync.act(
            Action::Plan(module, pick),
            tree.as_deref(),
            Some(&aligned),
            world,
        );
    }

    /// Carries out what the user asked for in a sync's box (Write, Cancel, Close).
    pub fn act(&mut self, action: Action, world: &mut World) {
        let project = self
            .tree
            .as_ref()
            .filter(|t| t.variant == self.variant)
            .and_then(|t| t.tree.clone());
        let aligned = self.result.as_ref().map(|r| r.aligned.clone());
        self.sync
            .act(action, project.as_deref(), aligned.as_ref(), world);
    }

    /// Moves the comparison along.
    fn step(&mut self, ctx: &egui::Context, state: &AppState, live: Option<&LiveRead>) {
        if let Some(b) = &self.building
            && let Some(result) = b.poll()
        {
            self.building = None;
            match result {
                Ok(built) => {
                    self.versions += 1;
                    self.tree = Some(ProjectTree {
                        variant: built.variant,
                        fingerprint: built.fingerprint,
                        tree: built.tree.map(Arc::new),
                        version: self.versions,
                    });
                    self.error = None;
                }
                Err(e) => {
                    self.error = Some(e);
                    self.active = false;
                    self.send = None;
                }
            }
        }
        let Some(live) = live else {
            return;
        };
        if !self.active || self.building.is_some() {
            return;
        }
        // a new full read looks at the project again; a targeted re-read (task 136) only compares again
        if self.checked_read != Some(live.full_at) {
            self.recheck = true;
        }
        if self.recheck {
            self.recheck = false;
            self.checked_read = Some(live.full_at);
            let Some(input) = project_input(state) else {
                self.error = Some(ProjectError::NotRead);
                self.active = false;
                self.send = None;
                return;
            };
            let fingerprint = input.fingerprint();
            let current = self
                .tree
                .as_ref()
                .is_some_and(|t| t.variant == self.variant && t.fingerprint == fingerprint);
            if !current {
                self.building = Some(Building::start(
                    ctx,
                    input,
                    self.variant.clone(),
                    self.model.clone(),
                ));
                return;
            }
        }
        let Some(t) = &self.tree else {
            return;
        };
        let stale = self.result.as_ref().is_none_or(|r| {
            r.read_at != live.at
                || r.tree_version != t.version
                || r.links_version != self.links_version
        });
        if stale {
            self.result = t.tree.as_ref().map(|tree| {
                // the read matched to the project first (task 135): renamed slots line up
                let aligned = align(tree, &live.avatar, &self.links, &modules());
                let cx = Context::of(tree, &aligned);
                let (chains, project_only) = dynamic_bones::in_game(&cx);
                let (spheres, spheres_project_only, spheres_world_only) = colliders::in_game(&cx);
                let modules = compare(&cx, &modules());
                let meshes = meshes::in_game(&cx);
                Compared {
                    modules,
                    read_at: live.at,
                    tree_version: t.version,
                    variant: t.variant.clone(),
                    chains,
                    project_only,
                    spheres,
                    spheres_project_only,
                    spheres_world_only,
                    meshes,
                    aligned,
                    project: tree.clone(),
                    links_version: self.links_version,
                }
            });
        }
    }
}

/// The project as it is now. Deletes the comparison's export folder of older versions on the way.
fn project_input(state: &AppState) -> Option<ProjectInput> {
    let open = state.project.as_ref()?;
    if let Some(storage) = state.storage.as_ref() {
        remove_old_link_folder(&storage.project_cache_dir(open.project.id()));
    }
    Some(ProjectInput {
        derived: open.derived.clone()?,
        config: open.config.clone()?,
    })
}

/// The variants built for Resonite, by name (`None`: the base avatar).
fn variants(state: &AppState) -> Vec<Option<String>> {
    let Some(config) = state.project.as_ref().and_then(|o| o.config.as_ref()) else {
        return vec![None];
    };
    let mut v: Vec<Option<String>> = avipack_core::resonite::plan(config)
        .iter()
        .map(|p| p.variant.map(|v| v.name.clone()))
        .collect();
    if v.is_empty() {
        v.push(None);
    }
    v
}

fn variant_text(i18n: &Localizer, v: &Option<String>) -> String {
    v.clone().unwrap_or_else(|| i18n.tr("link-compare-base"))
}

fn count_key(kind: RowKind) -> &'static str {
    match kind {
        RowKind::Same => "link-count-same",
        RowKind::Differs => "link-count-differs",
        RowKind::OnlyInProject => "link-count-only-in-project",
        RowKind::OnlyInWorld => "link-count-only-in-world",
        RowKind::NotComparable => "link-count-not-comparable",
    }
}

pub(super) fn field_text(i18n: &Localizer, f: &FieldName) -> String {
    let mut a = FluentArgs::new();
    if let Some(n) = f.n {
        a.set("n", n);
    }
    if let Some(name) = &f.name {
        a.set("name", name.as_str());
    }
    i18n.tr_args(f.key, &a)
}

pub(super) fn shown_text(i18n: &Localizer, s: &Shown) -> String {
    match s {
        Shown::Text(t) => t.clone(),
        Shown::Yes => i18n.tr("link-value-yes"),
        Shown::No => i18n.tr("link-value-no"),
        Shown::Empty => i18n.tr("link-value-empty"),
        Shown::Missing => i18n.tr("link-value-missing"),
        Shown::Unknown => i18n.tr("link-value-unknown"),
    }
}

/// Draws the box while an avatar is picked; returns the page a module's link asks for.
pub fn show(
    ui: &mut egui::Ui,
    state: &AppState,
    c: &mut Comparison,
    world: &World,
) -> Option<SetupTab> {
    let live = world.live.as_ref();
    let busy = world.busy();
    let i18n = &state.i18n;
    let p = theme::palette(ui);
    let choices = variants(state);
    if !choices.contains(&c.variant) {
        c.variant = choices[0].clone();
    }
    let mut open = None;
    Section::new(i18n.tr("link-compare-title"))
        .tip(i18n.tr("link-compare-hint"))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(i18n.tr("link-compare-variant")).color(p.muted));
                let entries: Vec<MenuEntry<Option<String>>> = choices
                    .iter()
                    .map(|v| MenuEntry::item(v.clone(), variant_text(i18n, v)))
                    .collect();
                let mut picked = c.variant.clone();
                ui.add_enabled_ui(!c.building(), |ui| {
                    Dropdown::new("link-compare-variant", variant_text(i18n, &c.variant)).show(
                        ui,
                        &mut picked,
                        &entries,
                    );
                });
                if picked != c.variant {
                    c.variant = picked;
                    c.recheck = true;
                }
                let can = live.is_some() && !busy && !c.building();
                if widgets::primary(ui, can, i18n.tr("link-compare-run")).clicked() {
                    c.active = true;
                    c.recheck = true;
                    c.error = None;
                }
                if c.building.is_some() {
                    ui.label(RichText::new(i18n.tr(BUILDING)).color(p.muted));
                }
            });
            match &c.error {
                Some(ProjectError::NotRead) => {
                    ui.label(RichText::new(i18n.tr("link-compare-not-read")).color(p.warning));
                }
                Some(ProjectError::Stale) => {
                    ui.label(RichText::new(i18n.tr("link-compare-stale")).color(p.warning));
                }
                Some(ProjectError::Failed(e)) => {
                    let mut a = FluentArgs::new();
                    a.set("error", e.as_str());
                    ui.label(
                        RichText::new(i18n.tr_args("link-compare-error", &a)).color(p.warning),
                    );
                }
                None => {}
            }
            if c.tree
                .as_ref()
                .is_some_and(|t| t.tree.is_none() && t.variant == c.variant)
            {
                ui.label(RichText::new(i18n.tr("link-compare-not-built")).color(p.muted));
            }
            let Some(result) = &c.result else {
                if !c.active && c.error.is_none() {
                    ui.label(RichText::new(i18n.tr("link-compare-first")).color(p.muted));
                }
                return;
            };
            if live.is_none_or(|l| l.at != result.read_at) {
                return;
            }
            widgets::half_gap(ui);
            for module in &result.modules {
                if let Some(tab) = module_line(ui, i18n, &p, module) {
                    open = Some(tab);
                }
            }
        });
    open
}

/// What the line says while the project's side is built.
pub(super) const BUILDING: &str = "link-compare-building";

/// The page a module's rows show on (task 132).
fn module_page(id: &str) -> Option<(SetupTab, &'static str)> {
    match id {
        "meshes" => Some((SetupTab::Variants, "link-page-meshes")),
        "dynamic_bones" => Some((SetupTab::PhysBones, "link-page-bones")),
        "colliders" => Some((SetupTab::PhysBones, "link-page-colliders")),
        _ => None,
    }
}

/// The counts of a module's rows in words ("2 differ · 1 only in the world"), only the kinds that occur, then how
/// well its things matched ("92 % matched", task 135).
pub(super) fn counts_text(i18n: &Localizer, module: &ModuleResult) -> String {
    let counts: Vec<String> = RowKind::ALL
        .iter()
        .filter(|k| module.counts.get(**k) > 0)
        .map(|k| {
            let mut a = FluentArgs::new();
            a.set("count", module.counts.get(*k));
            i18n.tr_args(count_key(*k), &a)
        })
        .collect();
    let mut counts = counts;
    if let Some(score) = module.score {
        let mut a = FluentArgs::new();
        a.set("percent", score);
        counts.push(i18n.tr_args("link-matched", &a));
    }
    if counts.is_empty() {
        i18n.tr("link-compare-nothing")
    } else {
        counts.join(" · ")
    }
}

/// One muted line per module: its name, its counts and a link to the page its rows show on.
fn module_line(
    ui: &mut egui::Ui,
    i18n: &Localizer,
    p: &theme::Palette,
    module: &ModuleResult,
) -> Option<SetupTab> {
    let mut open = None;
    ui.horizontal_wrapped(|ui| {
        let mut a = FluentArgs::new();
        a.set("module", i18n.tr(&format!("link-module-{}", module.id)));
        a.set("counts", counts_text(i18n, module));
        ui.label(RichText::new(i18n.tr_args("link-module-line", &a)).color(p.muted));
        if let Some((tab, key)) = module_page(module.id)
            && widgets::link(ui, true, i18n.tr(key)).clicked()
        {
            open = Some(tab);
        }
    });
    open
}
