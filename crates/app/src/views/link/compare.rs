//! The box "Compare with the project" (task 124): a variant picker and the comparison of the last read with what
//! that variant's package would contain. Refresh reads the avatar again and compares again; the project's side is
//! built again only when the project changed (see [`super::project`]). Since task 132 the rows show on each
//! module's own page ([`super::inline`]: the Bones page, Meshes & variants), with Take and Send; this box keeps one
//! line of counts per module with a link to its page. A Send ([`Comparison::request_send`]) first brings the
//! project's side up to date with the config (an edit or a Take on the Bones page), then plans ([`super::sync`]).

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::SystemTime;

use avipack_core::resonite::expected::KeyedTree;
use avipack_i18n::{FluentArgs, Localizer};
use avipack_link::compare::{Context, FieldName, ModuleResult, RowKind, Shown, compare_all};
use avipack_link::modules::dynamic_bones::{self, InGameChain, ProjectOnly};
use avipack_link::modules::meshes::{self, InGameMesh};
use avipack_link::write::Pick;
use eframe::egui::{self, RichText};

use super::project::{
    BlenderSource, Building, PrepareError, Prepared, ProjectInput, ProjectSource,
};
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
    /// The meshes module's meshes (Meshes & variants, task 132).
    pub meshes: Vec<InGameMesh>,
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
}

pub struct Comparison {
    source: Arc<dyn ProjectSource>,
    /// The variant compared with (`None`: the base avatar).
    pub variant: Option<String>,
    /// The user asked for a comparison; from then on each new read is compared too.
    active: bool,
    /// Whether the project is to be looked at again (Compare, a new read, another variant).
    recheck: bool,
    /// The read the last check was for.
    checked_read: Option<SystemTime>,
    prepared: Option<Arc<Prepared>>,
    tree: Option<ProjectTree>,
    versions: u64,
    building: Option<Building>,
    pub result: Option<Compared>,
    pub error: Option<PrepareError>,
    /// The sync of a module's rows (task 126).
    pub sync: Syncs,
    /// A Send waiting for the project's side to be current (task 132).
    send: Option<SendWhat>,
    /// Where the last Send was asked for: its confirm, progress and report show there.
    pub sent_from: Option<SendWhat>,
}

impl Default for Comparison {
    fn default() -> Self {
        Self {
            source: Arc::new(BlenderSource),
            variant: None,
            active: false,
            recheck: false,
            checked_read: None,
            prepared: None,
            tree: None,
            versions: 0,
            building: None,
            result: None,
            error: None,
            sync: Syncs::default(),
            send: None,
            sent_from: None,
        }
    }
}

impl Drop for Comparison {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl Comparison {
    /// Reads the GLB at `path` as it is for the project's side from now on, instead of exporting the model (UI
    /// tests: no Blender).
    #[cfg(test)]
    pub fn use_glb(&mut self, path: std::path::PathBuf) {
        self.source = Arc::new(super::project::GlbSource(path));
        self.prepared = None;
        self.tree = None;
    }

    pub fn building(&self) -> bool {
        self.building.is_some()
    }

    /// While the project's side is built: whether it exports the model first.
    pub fn building_exporting(&self) -> Option<bool> {
        self.building.as_ref().map(|b| b.exporting)
    }

    fn cancel(&mut self) {
        if let Some(b) = self.building.take() {
            b.cancel.store(true, Ordering::Relaxed);
        }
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

    /// Whether a Send waits for the project's side.
    pub fn send_waiting(&self) -> bool {
        self.send.is_some()
    }

    /// Moves the comparison and a sync along; called every frame, whatever page is shown.
    pub fn update(&mut self, ctx: &egui::Context, state: &AppState, world: &mut World) {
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
        if result.read_at != live.at || result.tree_version != t.version {
            return;
        }
        let what = self.send.take().expect("checked above");
        let rows: std::collections::BTreeSet<usize> = match &what {
            SendWhat::All => Default::default(),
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
        let pick = match what {
            SendWhat::All => Pick::All,
            _ => Pick::Rows(rows),
        };
        let tree = t.tree.clone();
        self.sync
            .act(Action::Plan("dynamic_bones", pick), tree.as_deref(), world);
    }

    /// Carries out what the user asked for in a sync's box (Write, Cancel, Close).
    pub fn act(&mut self, action: Action, world: &mut World) {
        let project = self
            .tree
            .as_ref()
            .filter(|t| t.variant == self.variant)
            .and_then(|t| t.tree.clone());
        self.sync.act(action, project.as_deref(), world);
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
                    self.prepared = Some(built.prepared);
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
        if self.checked_read != Some(live.at) {
            self.recheck = true;
        }
        if self.recheck {
            self.recheck = false;
            self.checked_read = Some(live.at);
            let Some(input) = project_input(state) else {
                self.error = Some(PrepareError::NotRead);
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
                    self.source.clone(),
                    input,
                    self.prepared.clone(),
                    self.variant.clone(),
                ));
                return;
            }
        }
        let Some(t) = &self.tree else {
            return;
        };
        let stale = self
            .result
            .as_ref()
            .is_none_or(|r| r.read_at != live.at || r.tree_version != t.version);
        if stale {
            self.result = t.tree.as_ref().map(|tree| {
                let cx = Context {
                    project: tree,
                    world: &live.avatar,
                };
                let (chains, project_only) = dynamic_bones::in_game(&cx);
                Compared {
                    modules: compare_all(tree, &live.avatar),
                    read_at: live.at,
                    tree_version: t.version,
                    variant: t.variant.clone(),
                    chains,
                    project_only,
                    meshes: meshes::in_game(&cx),
                }
            });
        }
    }
}

/// The project as it is now.
fn project_input(state: &AppState) -> Option<ProjectInput> {
    let open = state.project.as_ref()?;
    let storage = state.storage.as_ref()?;
    Some(ProjectInput {
        model: open.inputs.model.clone()?,
        derived: open.derived.clone()?,
        config: open.config.clone()?,
        cache_dir: storage.project_cache_dir(open.project.id()),
        blender: state.settings.blender_path.clone(),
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
    let m = theme::metrics(ui.ctx());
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
                if let Some(b) = &c.building {
                    ui.label(RichText::new(i18n.tr(building_key(b.exporting))).color(p.muted));
                }
            });
            match &c.error {
                Some(PrepareError::NotRead) => {
                    ui.label(RichText::new(i18n.tr("link-compare-not-read")).color(p.warning));
                }
                Some(PrepareError::NoBlender) => {
                    ui.label(RichText::new(i18n.tr("link-compare-no-blender")).color(p.warning));
                }
                Some(PrepareError::Failed(e)) => {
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
            ui.add_space(m.section_gap / 2.0);
            for module in &result.modules {
                if let Some(tab) = module_line(ui, i18n, &p, module) {
                    open = Some(tab);
                }
            }
        });
    open
}

/// What the line says while the project's side is built.
pub(super) fn building_key(exporting: bool) -> &'static str {
    if exporting {
        "link-compare-exporting"
    } else {
        "link-compare-building"
    }
}

/// The page a module's rows show on (task 132).
fn module_page(id: &str) -> Option<(SetupTab, &'static str)> {
    match id {
        "meshes" => Some((SetupTab::Variants, "link-page-meshes")),
        "dynamic_bones" => Some((SetupTab::PhysBones, "link-page-bones")),
        _ => None,
    }
}

/// The counts of a module's rows in words ("2 differ · 1 only in the world"), only the kinds that occur.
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
