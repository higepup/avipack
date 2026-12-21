//! The box "Compare with the project" (task 124): a variant picker, the comparison of the last read with what
//! that variant's package would contain, one part per module (`avipack_link::compare`) with its counts and rows.
//! Refresh in the read box reads the avatar again and compares again; the project's side is built again only when
//! the project changed (see [`super::project`]). A module that syncs (task 126) has Sync on its rows and Sync all
//! ([`super::sync`]).

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::SystemTime;

use avipack_core::resonite::expected::KeyedTree;
use avipack_i18n::{FluentArgs, Localizer};
use avipack_link::compare::{FieldName, ModuleResult, Row, RowKind, Shown, compare_all};
use avipack_link::write::Pick;
use eframe::egui::{self, RichText};

use super::project::{
    BlenderSource, Building, PrepareError, Prepared, ProjectInput, ProjectSource,
};
use super::sync::{Action, Syncs, note_text};
use super::world::{LiveRead, World};
use crate::state::AppState;
use crate::theme::{self, Palette};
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

    fn cancel(&mut self) {
        if let Some(b) = self.building.take() {
            b.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Moves the comparison along; called while the page is drawn.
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
                        fingerprint: built.prepared.fingerprint,
                        tree: built.tree.map(Arc::new),
                        version: self.versions,
                    });
                    self.prepared = Some(built.prepared);
                    self.error = None;
                }
                Err(e) => {
                    self.error = Some(e);
                    self.active = false;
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
            self.result = t.tree.as_ref().map(|tree| Compared {
                modules: compare_all(tree, &live.avatar),
                read_at: live.at,
                tree_version: t.version,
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

fn kind_text(i18n: &Localizer, p: &Palette, kind: RowKind) -> RichText {
    let (key, color) = match kind {
        RowKind::Same => ("link-kind-same", p.success),
        RowKind::Differs => ("link-kind-differs", p.warning),
        RowKind::OnlyInProject => ("link-kind-only-in-project", p.warning),
        RowKind::OnlyInWorld => ("link-kind-only-in-world", p.warning),
        RowKind::NotComparable => ("link-kind-not-comparable", p.muted),
    };
    RichText::new(i18n.tr(key)).color(color)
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

/// The details of a row: what differs, what is driven, why it can't be compared.
fn row_details(i18n: &Localizer, row: &Row) -> Vec<String> {
    let mut out: Vec<String> = row
        .fields
        .iter()
        .map(|f| {
            let mut a = FluentArgs::new();
            a.set("field", field_text(i18n, &f.field));
            a.set("project", shown_text(i18n, &f.project));
            a.set("world", shown_text(i18n, &f.world));
            i18n.tr_args("link-row-differs", &a)
        })
        .collect();
    if !row.driven.is_empty() {
        let fields: Vec<String> = row.driven.iter().map(|f| field_text(i18n, f)).collect();
        let mut a = FluentArgs::new();
        a.set("fields", fields.join(", "));
        out.push(i18n.tr_args("link-row-driven", &a));
    }
    if let Some(note) = row.note {
        out.push(i18n.tr(note));
    }
    out.extend(row.notes.iter().map(|n| note_text(i18n, n)));
    out
}

/// Draws the box while an avatar is picked.
pub fn show(ui: &mut egui::Ui, state: &AppState, c: &mut Comparison, world: &mut World) {
    c.sync.step(world);
    let mut actions = Vec::new();
    draw(
        ui,
        state,
        c,
        world.live.as_ref(),
        world.busy(),
        &mut actions,
    );
    let project = c
        .tree
        .as_ref()
        .filter(|t| t.variant == c.variant)
        .and_then(|t| t.tree.clone());
    for a in actions {
        c.sync.act(a, project.as_deref(), world);
    }
}

fn draw(
    ui: &mut egui::Ui,
    state: &AppState,
    c: &mut Comparison,
    live: Option<&LiveRead>,
    busy: bool,
    actions: &mut Vec<Action>,
) {
    c.step(ui.ctx(), state, live);
    let i18n = &state.i18n;
    let p = theme::palette(ui);
    let m = theme::metrics(ui.ctx());
    let choices = variants(state);
    if !choices.contains(&c.variant) {
        c.variant = choices[0].clone();
    }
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
                    let key = if b.exporting {
                        "link-compare-exporting"
                    } else {
                        "link-compare-building"
                    };
                    ui.label(RichText::new(i18n.tr(key)).color(p.muted));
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
            let avatar = state_avatar(live);
            let can_sync = !busy && !c.building() && !c.sync.active();
            for module in &result.modules {
                ui.add_space(m.section_gap / 2.0);
                module_part(ui, i18n, &p, m.grid_spacing, module, can_sync, actions);
                c.sync.show(ui, i18n, &p, module.id, &avatar, actions);
            }
        });
}

/// The picked avatar's name, as the read has it.
fn state_avatar(live: Option<&LiveRead>) -> String {
    live.map(|l| l.avatar.tree.root_name.clone())
        .unwrap_or_default()
}

/// Whether a row can be synced (something differs, or it is on one side only).
fn syncable(kind: RowKind) -> bool {
    matches!(
        kind,
        RowKind::Differs | RowKind::OnlyInProject | RowKind::OnlyInWorld
    )
}

/// One module: its name, its counts, Sync all when it syncs, its rows (each with Sync).
fn module_part(
    ui: &mut egui::Ui,
    i18n: &Localizer,
    p: &Palette,
    spacing: egui::Vec2,
    module: &ModuleResult,
    can_sync: bool,
    actions: &mut Vec<Action>,
) {
    let syncs = avipack_link::compare::module(module.id).is_some_and(|m| m.syncs());
    let counts: Vec<String> = RowKind::ALL
        .iter()
        .filter(|k| module.counts.get(**k) > 0)
        .map(|k| {
            let mut a = FluentArgs::new();
            a.set("count", module.counts.get(*k));
            i18n.tr_args(count_key(*k), &a)
        })
        .collect();
    ui.horizontal(|ui| {
        ui.label(RichText::new(i18n.tr(&format!("link-module-{}", module.id))).strong());
        let counts = if counts.is_empty() {
            i18n.tr("link-compare-nothing")
        } else {
            counts.join(" · ")
        };
        ui.label(RichText::new(counts).color(if module.counts.all_same() {
            p.success
        } else {
            p.warning
        }));
        if syncs
            && (module.counts.differs > 0 || module.counts.only_in_project > 0)
            && widgets::button_enabled(ui, can_sync, i18n.tr("link-sync-all"))
                .on_hover_text(i18n.tr("link-sync-all-hint"))
                .clicked()
        {
            actions.push(Action::Plan(module.id, Pick::All));
        }
    });
    egui::Grid::new(("link-compare", module.id))
        .spacing(spacing)
        .show(ui, |ui| {
            let detail = |ui: &mut egui::Ui, d: String| {
                ui.add(
                    egui::Label::new(RichText::new(d).color(p.muted))
                        .wrap_mode(egui::TextWrapMode::Extend),
                );
            };
            for (i, row) in module.rows.iter().enumerate() {
                ui.label(&row.subject).on_hover_text(&row.slot);
                ui.label(kind_text(i18n, p, row.kind));
                if syncs {
                    if syncable(row.kind) {
                        let hint = if row.kind == RowKind::OnlyInWorld {
                            "link-sync-row-remove-hint"
                        } else {
                            "link-sync-row-hint"
                        };
                        if widgets::button_enabled(ui, can_sync, i18n.tr("link-sync"))
                            .on_hover_text(i18n.tr(hint))
                            .clicked()
                        {
                            actions.push(Action::Plan(module.id, Pick::row(i)));
                        }
                    } else {
                        ui.label("");
                    }
                }
                // one detail per line, the first beside the row
                let mut details = row_details(i18n, row).into_iter();
                match details.next() {
                    Some(d) => detail(ui, d),
                    None => {
                        ui.label("");
                    }
                }
                ui.end_row();
                for d in details {
                    ui.label("");
                    ui.label("");
                    if syncs {
                        ui.label("");
                    }
                    detail(ui, d);
                    ui.end_row();
                }
            }
        });
}
