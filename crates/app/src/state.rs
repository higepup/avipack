//! State shared by all views: translations, theme, storage and settings, the open project, the running job.
//!
//! Views change the state only through the methods here, so saving (settings, `inputs.json`, `derived.json`,
//! `avatar.json`) happens in one place.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use avipack_core::config::{AvatarConfig, Platform, Targets};
use avipack_core::derived::{DerivedData, Severity, Warning};
use avipack_core::storage::{
    FileSync, Inputs, PlaceRefusal, Project, ProjectEntry, ProjectId, Storage, StorageError,
    is_project_file_name, is_project_path, unity_own_folder,
};
use avipack_i18n::{FALLBACK_LANGUAGE, FluentArgs, Language, Localizer, available_languages};
use eframe::egui;

use crate::derive::{DeriveRequest, DeriveResult, Deriver, default_deriver};
use crate::generate::{GenerateRequest, GenerateResult, Generator, default_generator};
use crate::inputs::{InputSet, Replaced, Role};
use crate::jobs::{Job, JobError, Message};
use crate::settings::Settings;
use crate::theme::Theme;
use crate::views::ViewId;

/// The placement preview's wireframes (task 050): the main model's and each read additional model's.
#[derive(Debug, Default)]
pub struct Placement {
    pub main: Option<PlacedModel>,
    pub additional: Vec<(PathBuf, PlacedModel)>,
}

/// [`Placement`] with what it was made for: the revision, the input hashes and the meshes that are Off.
type PlacementCache = (u64, Vec<String>, Vec<String>, Arc<Placement>);

/// One model file in the placement preview.
#[derive(Debug, Default)]
pub struct PlacedModel {
    /// Every material's edges together, thinned (the wireframe).
    pub wire: avipack_core::model::wireframe::MaterialWire,
    /// Each material's faces (task 054: Solid and Texture), by the merged model's material name (an additional
    /// model's clashing names renamed as the last derive did), so its base colour texture can be found.
    pub surfaces: Vec<(String, avipack_core::model::wireframe::Surface)>,
}

impl PlacedModel {
    /// The model's wire and faces from its file `w`, its materials renamed by `renames` (file name -> merged name).
    pub fn new(
        w: avipack_core::model::wireframe::Wireframe,
        renames: Option<&std::collections::BTreeMap<String, String>>,
    ) -> Self {
        use avipack_core::model::wireframe::CONTEXT_EDGES;
        let wire = w.whole(CONTEXT_EDGES);
        let surfaces = w
            .materials
            .into_iter()
            .filter(|m| !m.surface.is_empty())
            .map(|m| {
                let name = renames
                    .and_then(|r| r.get(&m.name).cloned())
                    .unwrap_or(m.name);
                (name, m.surface)
            })
            .collect();
        Self { wire, surfaces }
    }
}

/// The kinds of messages the drawer lists; each kind is switched on its own from the drawer's bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MessageFilter {
    pub errors: bool,
    pub warnings: bool,
    pub notes: bool,
}

impl Default for MessageFilter {
    fn default() -> Self {
        Self {
            errors: true,
            warnings: true,
            notes: true,
        }
    }
}

impl MessageFilter {
    /// The switch for `severity`.
    pub fn shows_mut(&mut self, severity: Severity) -> &mut bool {
        match severity {
            Severity::Error => &mut self.errors,
            Severity::Warning => &mut self.warnings,
            Severity::Info => &mut self.notes,
        }
    }

    pub fn shows(&self, severity: Severity) -> bool {
        match severity {
            Severity::Error => self.errors,
            Severity::Warning => self.warnings,
            Severity::Info => self.notes,
        }
    }
}

/// The project being edited.
pub struct OpenProject {
    pub project: Project,
    pub inputs: InputSet,
    /// `inputs.json` as last saved (holds the hashes of the last derive).
    pub records: Inputs,
    /// `derived.json`, `None` until derived.
    pub derived: Option<DerivedData>,
    /// Inputs changed since the last derive.
    pub needs_derive: bool,
    /// `avatar.json`, `None` until the first derive fills it from the default rules.
    pub config: Option<AvatarConfig>,
    /// `avatar.json` exists but could not be read (e.g. a broken hand edit): the editors are off so the file is
    /// not overwritten.
    pub config_error: Option<String>,
    /// `config` was changed by [`AppState::hold_config`] and is not in `avatar.json` yet.
    pub config_unsaved: bool,
    /// What the default rules pointed out when they filled the config (shown with the warnings, not stored).
    pub rule_warnings: Vec<Warning>,
    /// The targets chosen before the first derive, while there is no config yet (see [`Self::targets`]).
    pub pending_targets: Targets,
    /// The last build of this session (the Build tab shows it).
    pub last_build: Option<GenerateResult>,
}

impl OpenProject {
    /// The platforms the project is built for: the config's, or before the first derive the ones chosen so far.
    pub fn targets(&self) -> Targets {
        self.config
            .as_ref()
            .map_or(self.pending_targets, |c| c.targets)
    }
}

/// A config that holds nothing but the targets: what [`AppState::set_target`] saves before the first derive. It
/// counts as no config yet, so the first derive still fills it from the default rules (keeping the targets).
/// A path to compare: absolute, and lower case where the file system ignores case.
fn path_key(p: &Path) -> PathBuf {
    let p = std::path::absolute(p).unwrap_or_else(|_| p.to_owned());
    if cfg!(any(windows, target_os = "macos")) {
        PathBuf::from(p.to_string_lossy().to_lowercase())
    } else {
        p
    }
}

/// Whether two paths name the same file (by their text, nothing is read).
fn same_path(a: &Path, b: &Path) -> bool {
    path_key(a) == path_key(b)
}

/// Why nothing may be built into `dir`: it is (in) a texture folder input, or one of Unity's own folders of the Unity
/// project input (next to `Assets` is fine, like for the project folder). A Fluent key. A texture file input never
/// matches (a folder can't be in a file).
fn input_folder_conflict(inputs: &InputSet, dir: &Path) -> Option<&'static str> {
    let dir = path_key(dir);
    if inputs.textures.iter().any(|f| dir.starts_with(path_key(f))) {
        return Some("build-folder-in-inputs");
    }
    inputs
        .unity_project
        .as_ref()
        .and_then(|u| unity_own_folder(&path_key(u), &dir))
        .map(|_| "build-folder-in-unity")
}

fn only_targets(c: &AvatarConfig) -> bool {
    *c == AvatarConfig {
        targets: c.targets,
        ..AvatarConfig::default()
    }
}

/// Whether an input still has to be read: it has no hash yet. A Unity project is not read while the project is not
/// built for Unity, so it does not count then.
fn inputs_unread(records: &Inputs, inputs: &InputSet, targets: Targets) -> bool {
    let unity = inputs
        .unity_project
        .as_deref()
        .filter(|_| !targets.has(Platform::Unity));
    records
        .inputs
        .iter()
        .any(|r| r.hash.is_empty() && unity != Some(r.path.as_path()))
}

/// Whether the derived data was merged with other additional model settings than the inputs have now (the mode or
/// bone was changed and the files not read again since; task 043).
fn additional_changed(inputs: &InputSet, derived: Option<&DerivedData>) -> bool {
    let Some(d) = derived else {
        return false;
    };
    inputs.additional.len() != d.additional_models.len()
        || inputs
            .additional
            .iter()
            .zip(&d.additional_models)
            .any(|(i, m)| {
                Path::new(&m.path) != i.path
                    || m.mode != i.settings.mode
                    || m.bone != i.settings.bone
            })
}

/// The collection tree of the model file `path` (main or additional) as the last read found it (task 071).
pub fn collection_tree<'a>(
    inputs: &InputSet,
    derived: &'a DerivedData,
    path: &Path,
) -> Option<&'a [avipack_core::derived::ModelCollection]> {
    if inputs.model.as_deref() == Some(path) {
        let main = derived.main_model.as_ref().or(derived.model.as_ref())?;
        return Some(&main.collections);
    }
    derived
        .additional_models
        .iter()
        .find(|m| Path::new(&m.path) == path)
        .map(|m| m.data.collections.as_slice())
}

/// Whether a model was read with other collections than the inputs pick now (task 071): it needs reading again.
fn collections_changed(inputs: &InputSet, derived: Option<&DerivedData>) -> bool {
    let Some(d) = derived else {
        return false;
    };
    inputs
        .model
        .iter()
        .chain(inputs.additional.iter().map(|a| &a.path))
        .any(|path| {
            collection_tree(inputs, d, path).is_some_and(|tree| {
                !avipack_core::model::collections::same_picks(tree, inputs.picks(path))
            })
        })
}

/// Compares the merge before a read with `after` (task 061): adds the messages about what changed to `after`'s
/// warnings and moves the settings stored under a name the merge renamed. A setting moves when the old name is
/// gone from the model and no setting uses the new one yet (else it stays, and is counted with the others that
/// name something the read took away). Returns the config when a setting moved.
fn follow_changes(
    before: &DerivedData,
    after: &mut DerivedData,
    config: Option<&AvatarConfig>,
) -> Option<AvatarConfig> {
    use avipack_core::model::additional::changes;
    let found = changes::compare(before, after);
    // First in the messages: what this read changed is the news.
    let mut news = found.warnings();
    let moved = config.and_then(|c| move_settings(&found, after, c, &mut news));
    after.warnings.splice(0..0, news);
    moved
}

/// Moves the settings along `found`'s renames (see [`follow_changes`]), adding the messages to `news`.
fn move_settings(
    found: &avipack_core::model::additional::changes::Changes,
    after: &DerivedData,
    config: &AvatarConfig,
    news: &mut Vec<Warning>,
) -> Option<AvatarConfig> {
    use avipack_core::config::NameKind;
    use avipack_core::model::additional::changes::{self, model_names};
    let mut config = config.clone();
    let mut moved = false;
    for r in &found.renames {
        let used = config.names(r.kind);
        if used.contains(&r.to) {
            // what was set for the thing that had the name before now applies to this one
            news.push(changes::warning(
                Severity::Warning,
                changes::WARN_READ_SETTINGS_TAKEN,
                &[
                    ("kind", r.kind.word().to_owned()),
                    ("model", r.model.clone()),
                    ("from", r.from.clone()),
                    ("to", r.to.clone()),
                ],
            ));
            continue;
        }
        if used.contains(&r.from)
            && !model_names(after, r.kind).contains(&r.from)
            && config.rename(r.kind, &r.from, &r.to)
        {
            moved = true;
            news.push(changes::warning(
                Severity::Info,
                changes::WARN_READ_SETTINGS_MOVED,
                &[
                    ("kind", r.kind.word().to_owned()),
                    ("from", r.from.clone()),
                    ("to", r.to.clone()),
                ],
            ));
        }
    }
    for kind in NameKind::ALL {
        let Some(gone) = found.gone.get(&kind) else {
            continue;
        };
        let left: Vec<String> = config
            .names(kind)
            .into_iter()
            .filter(|n| gone.contains(n))
            .collect();
        if !left.is_empty() {
            news.push(changes::warning(
                Severity::Warning,
                changes::WARN_READ_SETTINGS_ORPHANED,
                &[
                    ("kind", kind.word().to_owned()),
                    ("count", left.len().to_string()),
                    ("names", left.join(", ")),
                ],
            ));
        }
    }
    moved.then_some(config)
}

/// The last status message (a failed save, a refused file). Warnings and errors show in the messages bar (or on
/// the start screen); info is not shown (doc/ui/shell.md: no "done" or "saved" text).
#[derive(Clone, Debug)]
pub struct Status {
    pub severity: Severity,
    pub message: Message,
}

/// The tabs of an open project (doc/ui/shell.md, design: layout).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProjectTab {
    #[default]
    Inputs,
    Setup,
    Statistics,
    Build,
}

impl ProjectTab {
    pub const ALL: [ProjectTab; 4] = [
        ProjectTab::Inputs,
        ProjectTab::Setup,
        ProjectTab::Statistics,
        ProjectTab::Build,
    ];

    pub fn key(self) -> &'static str {
        match self {
            ProjectTab::Inputs => "tab-inputs",
            ProjectTab::Setup => "tab-setup",
            ProjectTab::Statistics => "tab-statistics",
            ProjectTab::Build => "tab-build",
        }
    }
}

/// The parts of the Avatar setup tab, listed on its left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SetupTab {
    #[default]
    Variants,
    ShapeKeys,
    Toggles,
    PhysBones,
    Textures,
    /// One of Resonite's pages, listed under the "Resonite" heading; only while the
    /// project is built for Resonite (doc/ui/resonite_pages.md, Resonite's pages in the setup list).
    Resonite(ResonitePage),
    /// The live link to Resonite (doc/resonite_link.md), listed last under Resonite; drawn by `views::link`.
    Link,
}

/// The pages under Resonite, in the setup list's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ResonitePage {
    /// Protection, the blink keys, first person, the materials' shaders and the context menu, a section each.
    #[default]
    Avatar,
    /// The slots materials, textures, proxies and toggle logic go under (task 147).
    Assets,
    /// The avatar standard's variables (task 087).
    Standards,
}

impl ResonitePage {
    pub const ALL: [ResonitePage; 3] = [
        ResonitePage::Avatar,
        ResonitePage::Assets,
        ResonitePage::Standards,
    ];
}

impl SetupTab {
    /// Every entry of the list, in its order: the avatar's parts, then Resonite's pages.
    pub const ALL: [SetupTab; 9] = [
        SetupTab::Variants,
        SetupTab::ShapeKeys,
        SetupTab::Toggles,
        SetupTab::PhysBones,
        SetupTab::Textures,
        SetupTab::Resonite(ResonitePage::Avatar),
        SetupTab::Resonite(ResonitePage::Assets),
        SetupTab::Resonite(ResonitePage::Standards),
        SetupTab::Link,
    ];

    pub fn key(self) -> &'static str {
        match self {
            SetupTab::Variants => "setup-variants",
            SetupTab::ShapeKeys => "setup-shape-keys",
            SetupTab::Toggles => "setup-toggles",
            SetupTab::PhysBones => "setup-physbones",
            SetupTab::Textures => "setup-textures",
            SetupTab::Resonite(ResonitePage::Avatar) => "setup-resonite-avatar",
            SetupTab::Resonite(ResonitePage::Assets) => "setup-resonite-assets",
            SetupTab::Resonite(ResonitePage::Standards) => "setup-resonite-standards",
            SetupTab::Link => "setup-link",
        }
    }

    /// Whether the entry is listed: Resonite's pages only for Resonite.
    pub fn shown(self, targets: Targets) -> bool {
        !matches!(self, SetupTab::Resonite(_) | SetupTab::Link) || targets.has(Platform::Resonite)
    }
}

/// A modal dialog of the project menu, shown over the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dialog {
    /// Rename the open project (and its avatar), with the name typed so far.
    Rename(String),
    /// Put every setting back to what the app guessed (doc/ui/shell.md: "Reset avatar setup…").
    Reset,
    /// Delete the open project.
    Delete,
    /// Building would replace these files in the output folder: ask first (doc/storage.md).
    Replace(Vec<PathBuf>),
    /// Move the project folder into this folder? (doc/storage.md, project folder: switching asks first.)
    Move(PathBuf),
    /// An old project (in the app folders) opened: offer to move it into a project folder next to its model or into
    /// a folder the user picks.
    MoveOld,
    /// The project folder can't go into the folder asked for: ask for another one.
    Refused(PlaceRefusal),
    /// These inputs are found neither at their relative nor at their absolute path: offer to locate them.
    Missing(Vec<PathBuf>),
}

/// What the start screen shows of a project.
#[derive(Clone, Debug)]
pub struct ProjectCard {
    pub id: ProjectId,
    pub name: String,
    /// The project folder.
    pub dir: PathBuf,
    /// The folder is there (a card that is not found offers Locate and Remove).
    pub found: bool,
    /// File name of the model input.
    pub model: Option<String>,
    /// Number of texture inputs.
    pub textures: usize,
    /// When the inputs were last read (`derived.json` written); none when never.
    pub read: Option<std::time::SystemTime>,
    pub targets: Targets,
}

impl ProjectCard {
    fn load(storage: &Storage, entry: &ProjectEntry) -> Self {
        let info = &entry.info;
        let project = entry
            .found
            .then(|| storage.open_project(&info.id).ok())
            .flatten();
        let records = project.as_ref().and_then(|p| p.read_inputs().ok());
        let inputs = records.as_ref().map(InputSet::from_records);
        let targets = project
            .as_ref()
            .and_then(|p| p.read_avatar().ok().flatten())
            .and_then(|v| AvatarConfig::from_json(&v.to_string()).ok())
            .map_or(Targets::BOTH, |c| c.targets);
        let read = project
            .as_ref()
            .and_then(|p| std::fs::metadata(p.derived_file()).ok())
            .and_then(|m| m.modified().ok());
        Self {
            id: info.id.clone(),
            name: info.name.clone(),
            dir: entry.dir.clone(),
            found: entry.found,
            model: inputs
                .as_ref()
                .and_then(|i| i.model.as_ref())
                .and_then(|m| m.file_name())
                .map(|n| n.to_string_lossy().into_owned()),
            textures: inputs.as_ref().map_or(0, |i| i.textures.len()),
            read,
            targets,
        }
    }
}

pub struct AppState {
    pub i18n: Localizer,
    pub languages: Vec<Language>,
    pub theme: Theme,
    theme_changed: bool,
    /// `None` when the app folders could not be resolved (no home folder); projects are unavailable then.
    pub storage: Option<Storage>,
    pub settings: Settings,
    pub projects: Vec<ProjectEntry>,
    pub project: Option<OpenProject>,
    /// Old projects whose offer to move into a project folder was answered "Not now" in this run of the app.
    move_declined: HashSet<ProjectId>,
    pub job: Option<Job<JobOutput>>,
    pub status: Option<Status>,
    /// Views placed in floating windows that are open.
    pub open_windows: HashSet<ViewId>,
    /// The tab of the open project.
    pub tab: ProjectTab,
    /// The part of the Avatar setup tab shown.
    pub setup_tab: SetupTab,
    /// The marked rows of the setup's pages, see [`Self::marks`].
    marks: crate::views::marks::Cache,
    /// A badge was clicked: the page goes to this row when it is next drawn.
    pub jump: Option<(SetupTab, crate::views::marks::Place)>,
    /// The row the last such click went to: the next one goes on from there.
    last_jump: Option<(SetupTab, crate::views::marks::Place)>,
    /// The messages drawer at the bottom is open.
    pub messages_open: bool,
    /// Which kinds of messages the drawer lists (not saved: every start shows them all, doc/ui/messages.md, warnings).
    pub messages_filter: MessageFilter,
    /// The project menu's dialog that is open.
    pub dialog: Option<Dialog>,
    /// The start screen's cards, one per project (in the order of [`Self::projects`]).
    pub cards: Vec<ProjectCard>,
    /// Goes up whenever the open project, its derived data or the rule warnings change, so views can cache what
    /// they draw from them (translated warning rows, texture lists) instead of rebuilding it every frame.
    pub revision: u64,
    /// Texture previews, shared by every view that lists textures.
    pub thumbnails: crate::thumbnails::Thumbnails,
    /// The material preview's wireframes of the open project, read from the cache for this revision (task 049).
    wireframe: Option<(
        u64,
        Option<Arc<avipack_core::model::wireframe::ModelWireframe>>,
    )>,
    /// [`Self::wireframe`] without the meshes that are Off (doc/ui/previews.md, previews leave Off meshes out), made for this
    /// revision and these Off meshes.
    shown_wireframe: Option<(
        u64,
        Vec<String>,
        Arc<avipack_core::model::wireframe::ModelWireframe>,
    )>,
    /// The placement preview's wireframes (task 050), read for these input hashes and Off meshes in this revision.
    placement: Option<PlacementCache>,
    /// The updater: its last check, the release it found, its running check or download.
    pub updates: crate::update::Updates,
    deriver: Arc<dyn Deriver>,
    generator: Arc<dyn Generator>,
    /// UI tests only: the files the next file dialogs "pick" (native dialogs can't be driven; in tests none opens).
    #[cfg(test)]
    pub test_picks: std::sync::Mutex<std::collections::VecDeque<PathBuf>>,
}

/// What a finished job hands back.
pub enum JobOutput {
    Derive(Box<DeriveResult>),
    Build(GenerateResult),
}

impl AppState {
    pub fn new() -> Self {
        let mut state = Self::with_storage(None);
        match Storage::resolve_with_migration() {
            Ok((storage, _moved)) => state.attach_storage(storage),
            Err(e) => state.report(Severity::Error, storage_error(&e)),
        }
        state
    }

    /// A state without storage (tests attach their own with [`Self::attach_storage`]).
    pub fn with_storage(storage: Option<Storage>) -> Self {
        let mut state = Self {
            i18n: Localizer::new(FALLBACK_LANGUAGE),
            languages: available_languages(),
            theme: Theme::default(),
            theme_changed: false,
            storage: None,
            settings: Settings::default(),
            projects: Vec::new(),
            project: None,
            move_declined: HashSet::new(),
            job: None,
            status: None,
            open_windows: HashSet::new(),
            tab: ProjectTab::default(),
            setup_tab: SetupTab::default(),
            marks: Default::default(),
            jump: None,
            last_jump: None,
            messages_open: false,
            messages_filter: MessageFilter::default(),
            dialog: None,
            cards: Vec::new(),
            revision: 0,
            thumbnails: Default::default(),
            wireframe: None,
            shown_wireframe: None,
            placement: None,
            updates: crate::update::Updates::new(crate::update::default_updates()),
            deriver: default_deriver(),
            generator: default_generator(),
            #[cfg(test)]
            test_picks: Default::default(),
        };
        if let Some(s) = storage {
            state.attach_storage(s);
        }
        state
    }

    /// The warnings that hold now and the rows of the setup's pages they are about (task 160): made again only when
    /// something they come from changed.
    pub fn marks(&self) -> Arc<crate::views::marks::Marks> {
        self.marks.get(self)
    }

    /// A badge was clicked: the setup opens at the next row with a warning, of `tab` or of any page.
    pub fn jump_next(&mut self, tab: Option<SetupTab>) {
        if let Some(next) = self.marks().next(tab, self.last_jump.as_ref()) {
            self.tab = ProjectTab::Setup;
            self.setup_tab = next.0;
            self.last_jump = Some(next.clone());
            self.jump = Some(next);
        }
    }

    /// Loads the settings and project list from `storage` and reopens the last project.
    pub fn attach_storage(&mut self, storage: Storage) {
        self.settings = Settings::load(&storage);
        if let Some(lang) = &self.settings.language {
            self.i18n.set_language(lang);
        }
        self.storage = Some(storage);
        self.refresh_projects();
        if let Some(id) = self.settings.last_project.clone()
            && self.projects.iter().any(|p| p.info.id == id && p.found)
        {
            self.open_project(&id);
        }
    }

    #[cfg(test)]
    pub fn set_deriver(&mut self, deriver: Arc<dyn Deriver>) {
        self.deriver = deriver;
    }

    #[cfg(test)]
    pub fn set_generator(&mut self, generator: Arc<dyn Generator>) {
        self.generator = generator;
    }

    #[cfg(test)]
    pub fn set_updates(&mut self, service: Arc<dyn crate::update::UpdateService>) {
        self.updates.set_service(service);
    }

    // ------------------------------------------------------------ theme

    /// Call after changing [`Self::theme`], so it is applied before the next frame is drawn.
    pub fn mark_theme_changed(&mut self) {
        self.theme_changed = true;
    }

    pub fn take_theme_changed(&mut self) -> bool {
        std::mem::take(&mut self.theme_changed)
    }

    // ------------------------------------------------------------ text and status

    /// Translates a [`Message`].
    pub fn text(&self, message: &Message) -> String {
        let mut args = FluentArgs::new();
        for (k, v) in &message.args {
            args.set(*k, v.clone());
        }
        self.i18n.tr_args(message.key, &args)
    }

    pub fn report(&mut self, severity: Severity, message: Message) {
        self.status = Some(Status { severity, message });
    }

    // ------------------------------------------------------------ settings

    /// Saves the settings; a failure shows in the status bar.
    pub fn save_settings(&mut self) {
        let Some(storage) = &self.storage else {
            return;
        };
        if let Err(e) = self.settings.save(storage) {
            self.report(Severity::Error, storage_error(&e));
        }
    }

    pub fn set_language(&mut self, language: &str) {
        if self.i18n.set_language(language) {
            self.settings.language = Some(language.to_owned());
            self.save_settings();
        }
    }

    /// Remembers the folder of a picked path for the next picker.
    pub fn remember_folder(&mut self, picked: &std::path::Path) {
        let folder = picked.parent().unwrap_or(picked);
        if self.settings.last_folder.as_deref() != Some(folder) {
            self.settings.last_folder = Some(folder.to_path_buf());
            self.save_settings();
        }
    }

    // ------------------------------------------------------------ updates

    /// Where a downloaded update is unpacked: `update/` in the app cache (doc/storage.md), the system temp folder
    /// when there are no app folders.
    pub fn update_dir(&self) -> PathBuf {
        match &self.storage {
            Some(s) => s.folders().cache.join("update"),
            None => std::env::temp_dir()
                .join(avipack_core::identity::IDENTIFIER)
                .join("update"),
        }
    }

    /// Whether "Install and restart" can run: a release was found, no update job runs, and no project step runs
    /// (the restart would end it).
    pub fn can_install_update(&self) -> bool {
        self.updates.available.is_some() && !self.updates.busy() && self.job.is_none()
    }

    /// Downloads, verifies and installs the found release, then restarts (always after the user's click).
    pub fn install_update(&mut self, repaint: Option<egui::Context>) {
        if self.can_install_update() {
            let dir = self.update_dir();
            self.updates.install(dir, repaint);
        }
    }

    /// Called once per frame: the check on start (once, if the setting is on) and the update job's result.
    pub fn poll_updates(&mut self, ctx: &egui::Context) {
        self.updates
            .check_on_start(self.settings.check_updates_on_start, Some(ctx.clone()));
        self.updates.poll(Some(ctx));
    }

    // ------------------------------------------------------------ projects

    pub fn refresh_projects(&mut self) {
        let Some(storage) = &self.storage else {
            return;
        };
        match storage.list_projects() {
            Ok(list) => {
                self.cards = list.iter().map(|p| ProjectCard::load(storage, p)).collect();
                self.projects = list;
            }
            Err(e) => self.report(Severity::Error, storage_error(&e)),
        }
    }

    /// Renames the open project; the avatar (its config's name: Unity folder, package names) follows. An empty name
    /// is ignored.
    pub fn rename_project(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() || self.job.is_some() {
            return;
        }
        let Some(open) = &mut self.project else {
            return;
        };
        let Some(storage) = &self.storage else {
            return;
        };
        // a project folder is renamed with it (doc/storage.md, project folder)
        if let Err(e) = storage.rename_project(&mut open.project, name) {
            let message = match &e {
                StorageError::FolderTaken(f) => {
                    Message::new("project-rename-taken").arg("folder", f.display().to_string())
                }
                e => storage_error(e),
            };
            self.report(Severity::Error, message);
            return;
        }
        if let Some(mut config) = open.config.clone() {
            config.name = name.to_owned();
            self.set_config(config);
        }
        self.refresh_projects();
    }

    /// Deletes the open project (its folder and cache) and goes back to the start screen.
    pub fn delete_project(&mut self) {
        if self.job.is_some() {
            return;
        }
        let (Some(open), Some(storage)) = (&self.project, &self.storage) else {
            return;
        };
        let id = open.project.id().clone();
        if let Err(e) = storage.delete_project(&id) {
            self.report(Severity::Error, storage_error(&e));
            return;
        }
        self.close_project();
        self.refresh_projects();
    }

    /// Creates a project and opens it. An empty name gets the default name.
    pub fn create_project(&mut self, name: &str) {
        let Some(storage) = &self.storage else {
            return;
        };
        let name = name.trim();
        let name = if name.is_empty() {
            self.i18n.tr("project-default-name")
        } else {
            name.to_owned()
        };
        match storage.create_project(&name) {
            Ok(p) => {
                let id = p.id().clone();
                self.refresh_projects();
                self.open_project(&id);
            }
            Err(e) => self.report(Severity::Error, storage_error(&e)),
        }
    }

    pub fn open_project(&mut self, id: &ProjectId) {
        if self.job.is_some() {
            return;
        }
        let Some(storage) = &self.storage else {
            return;
        };
        // An old project kept in a project file opens with what the file says now (doc/storage.md, project file).
        let mut file_note = None;
        let mut cache_gone = false;
        let opened = storage.open_project(id).and_then(|mut project| {
            file_note = Some(project.sync_from_file());
            let records = project.read_inputs()?;
            let derived = project.read_derived_checked()?.and_then(|(v, gone)| {
                cache_gone = gone;
                DerivedData::from_json(&v.to_string()).ok()
            });
            // toggles an older file set right on a shape key go in the key's Blender section, as before
            let section = |mesh: &str, key: &str| {
                derived
                    .as_ref()?
                    .model
                    .as_ref()?
                    .meshes
                    .iter()
                    .find(|m| m.name == mesh)?
                    .shape_keys
                    .iter()
                    .find(|k| k.name == key)?
                    .section
                    .clone()
            };
            let config = project.read_avatar()?.map(|v| {
                AvatarConfig::from_json_with_sections(&v.to_string(), &section)
                    .map_err(|e| e.to_string())
            });
            Ok((project, records, derived, config))
        });
        match opened {
            Ok((project, records, derived, config)) => {
                let mut pending_targets = Targets::BOTH;
                let (config, config_error) = match config {
                    None => (None, None),
                    Some(Ok(c)) if only_targets(&c) => {
                        pending_targets = c.targets;
                        (None, None)
                    }
                    Some(Ok(c)) => (Some(c), None),
                    Some(Err(e)) => (None, Some(e)),
                };
                let inputs = InputSet::from_records(&records);
                let targets = config.as_ref().map_or(pending_targets, |c| c.targets);
                // a cache key that finds nothing (cleared cache, a project from another computer): read again
                let needs_derive = inputs_unread(&records, &inputs, targets)
                    || additional_changed(&inputs, derived.as_ref())
                    || collections_changed(&inputs, derived.as_ref())
                    || (cache_gone && derived.is_some());
                // A project that was set up opens on its setup, a new one on its inputs.
                self.tab = if config.is_some() {
                    ProjectTab::Setup
                } else {
                    ProjectTab::Inputs
                };
                self.dialog = None;
                self.project = Some(OpenProject {
                    project,
                    inputs,
                    records,
                    derived,
                    needs_derive,
                    config,
                    config_error,
                    config_unsaved: false,
                    rule_warnings: Vec::new(),
                    pending_targets,
                    last_build: None,
                });
                self.revision += 1;
                self.report_project_file(file_note);
                self.ask_after_open();
                if let Some(e) = self.project.as_ref().and_then(|p| p.config_error.clone()) {
                    self.report(
                        Severity::Error,
                        Message::new("config-error-read").arg("detail", e),
                    );
                }
                if self.settings.last_project.as_ref() != Some(id) {
                    self.settings.last_project = Some(id.clone());
                    self.save_settings();
                }
            }
            Err(e) => self.report(Severity::Error, storage_error(&e)),
        }
    }

    /// Tells what reading the open project's project file found: the file is gone or broken (the app's own copy
    /// is used), or inputs it names are not on this computer (e.g. a file someone sent).
    fn report_project_file(&mut self, note: Option<avipack_core::storage::Result<FileSync>>) {
        let Some(open) = &self.project else {
            return;
        };
        let file = || {
            open.project
                .file()
                .map(|f| f.display().to_string())
                .unwrap_or_default()
        };
        match note {
            None | Some(Ok(FileSync::NotLinked)) => {}
            Some(Ok(FileSync::Missing(path))) => self.report(
                Severity::Warning,
                Message::new("project-file-missing").arg("file", path.display().to_string()),
            ),
            Some(Err(e)) => {
                let file = file();
                self.report(
                    Severity::Error,
                    Message::new("project-file-broken")
                        .arg("file", file)
                        .arg("detail", e.to_string()),
                )
            }
            Some(Ok(FileSync::Read { .. })) => {}
        }
    }

    /// After a project opened: inputs found by neither path are offered to be located; an old project in the app
    /// folders with a model gets the offer to move into a project folder (once per run when declined).
    fn ask_after_open(&mut self) {
        let Some(open) = &self.project else {
            return;
        };
        let missing: Vec<PathBuf> = open
            .inputs
            .paths()
            .filter(|p| !p.exists())
            .cloned()
            .collect();
        if !missing.is_empty() {
            self.dialog = Some(Dialog::Missing(missing));
        } else if open.project.in_app_folders()
            && open.inputs.model.is_some()
            && !self.move_declined.contains(open.project.id())
        {
            self.dialog = Some(Dialog::MoveOld);
        }
    }

    /// Opens a project the user picked or dropped (doc/storage.md, project folder): a project folder or its
    /// `project.json`, or an old project file (`.avipack.json`, task 085), which becomes a project folder.
    pub fn open_project_path(&mut self, path: &Path) {
        if self.job.is_some() {
            return;
        }
        let Some(storage) = &self.storage else {
            return;
        };
        let opened = if is_project_file_name(path) {
            storage.open_project_file(path)
        } else {
            storage.open_project_folder(path)
        };
        match opened {
            Ok(p) => {
                let id = p.id().clone();
                self.remember_folder(path);
                self.refresh_projects();
                self.open_project(&id);
            }
            Err(e) => self.report(
                Severity::Error,
                Message::new("project-open-failed")
                    .arg("file", path.display().to_string())
                    .arg("detail", e.to_string()),
            ),
        }
    }

    /// A project whose folder is not found, picked again (its folder or `project.json`); it must be the same project.
    pub fn locate_project(&mut self, id: &ProjectId, path: &Path) {
        if self.job.is_some() {
            return;
        }
        let Some(storage) = &self.storage else {
            return;
        };
        match storage.locate_project(id, path) {
            Ok(_) => {
                self.remember_folder(path);
                self.refresh_projects();
                self.open_project(id);
            }
            Err(StorageError::OtherProject(dir)) => self.report(
                Severity::Error,
                Message::new("project-locate-other").arg("folder", dir.display().to_string()),
            ),
            Err(e) => self.report(
                Severity::Error,
                Message::new("project-open-failed")
                    .arg("file", path.display().to_string())
                    .arg("detail", e.to_string()),
            ),
        }
    }

    /// Takes a project whose folder is not found out of the list (nothing is deleted).
    pub fn forget_project(&mut self, id: &ProjectId) {
        let Some(storage) = &self.storage else {
            return;
        };
        if let Err(e) = storage.forget_project(id) {
            self.report(Severity::Error, storage_error(&e));
        }
        self.refresh_projects();
    }

    /// The folder of the open project's main model, where its project folder goes by default.
    pub fn model_folder(&self) -> Option<PathBuf> {
        let model = self.project.as_ref()?.inputs.model.as_ref()?;
        model.parent().map(Path::to_path_buf)
    }

    /// Whether the open project's folder is next to its main model.
    pub fn is_next_to_model(&self) -> bool {
        let Some(open) = &self.project else {
            return false;
        };
        !open.project.in_app_folders()
            && self.model_folder().as_deref() == open.project.dir().parent()
    }

    /// Moves the open project's folder into `parent` (doc/storage.md, project folder). A folder it must not go into
    /// asks for another one ([`Dialog::Refused`]).
    pub fn move_project_to(&mut self, parent: &Path) {
        if self.job.is_some() {
            return;
        }
        let Some(open) = &mut self.project else {
            return;
        };
        // Unity's folders are found around `parent`, whether that Unity project is an input or not
        let textures = open.inputs.textures.clone();
        // a change held back during a drag goes with it
        if open.config_unsaved
            && let Some(c) = open.config.clone()
        {
            self.set_config(c);
        }
        let (Some(open), Some(storage)) = (&mut self.project, &self.storage) else {
            return;
        };
        match storage.move_project(&mut open.project, parent, &textures) {
            Ok(()) => {
                let folder = open.project.dir().display().to_string();
                self.dialog = None;
                self.refresh_projects();
                self.report(
                    Severity::Info,
                    Message::new("project-moved").arg("folder", folder),
                );
            }
            Err(StorageError::Refused(r)) => self.dialog = Some(Dialog::Refused(r)),
            Err(e) => self.report(Severity::Error, storage_error(&e)),
        }
    }

    /// Moves the open project's folder next to its main model.
    pub fn move_next_to_model(&mut self) {
        if let Some(dir) = self.model_folder() {
            self.move_project_to(&dir);
        }
    }

    /// "Not now" to the offer to move an old project: asked again the next time the app starts.
    pub fn decline_move(&mut self) {
        if let Some(open) = &self.project {
            self.move_declined.insert(open.project.id().clone());
        }
        self.dialog = None;
    }

    /// Looks for the open project's missing inputs under `root` by their content hash and keeps the ones found.
    pub fn locate_inputs(&mut self, root: &Path) {
        if self.job.is_some() {
            return;
        }
        let Some(open) = &mut self.project else {
            return;
        };
        let mut records = open.inputs.to_records(&open.records);
        let found = avipack_core::storage::locate_inputs(&mut records, root);
        self.remember_folder(&root.join("x"));
        let Some(open) = &mut self.project else {
            return;
        };
        if found.is_empty() {
            self.report(
                Severity::Warning,
                Message::new("inputs-locate-none").arg("folder", root.display().to_string()),
            );
            return;
        }
        open.inputs = InputSet::from_records(&records);
        open.needs_derive = true;
        self.revision += 1;
        match open.project.write_inputs(&records) {
            Ok(()) => {
                open.records = records;
                self.report(
                    Severity::Info,
                    Message::new("inputs-located").arg("count", found.len().to_string()),
                );
            }
            Err(e) => self.report(Severity::Error, storage_error(&e)),
        }
    }

    pub fn close_project(&mut self) {
        if self.job.is_some() {
            return;
        }
        self.project = None;
        self.dialog = None;
        self.revision += 1;
        self.settings.last_project = None;
        self.save_settings();
        // The start screen shows when each project was last read.
        self.refresh_projects();
    }

    // ------------------------------------------------------------ inputs

    /// Adds picked paths in `role` (or by what they are when `role` is `None`, for drag-and-drop) to the open
    /// project and saves `inputs.json`. Paths that can't be used are reported. Files dropped on the start screen
    /// start a new project, named after the model file.
    pub fn add_inputs(&mut self, role: Option<Role>, paths: Vec<PathBuf>) {
        if self.job.is_some() || paths.is_empty() {
            return;
        }
        // a dropped project folder (or its project.json, or an old project file) opens its project
        if role.is_none()
            && let Some(file) = paths.iter().find(|p| is_project_path(p))
        {
            let file = file.clone();
            self.open_project_path(&file);
            return;
        }
        if self.project.is_none() {
            let model = paths
                .iter()
                .find(|p| crate::inputs::classify(p) == Some(Role::Model));
            if self.storage.is_none() || model.is_none() {
                self.report(Severity::Warning, Message::new("inputs-error-no-project"));
                return;
            }
            let name = model
                .and_then(|m| m.file_stem())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            self.create_project(&name);
        }
        let Some(open) = &mut self.project else {
            return;
        };
        let had_model = open.inputs.model.is_some();
        let mut rejected = Vec::new();
        let mut unity_off = Vec::new();
        let no_unity = !open.targets().has(Platform::Unity);
        for path in &paths {
            // A Unity project is only read for Unity (doc/config/targets_variants.md, targets).
            let as_role = role.or_else(|| crate::inputs::classify(path));
            if no_unity && as_role == Some(Role::UnityProject) {
                unity_off.push(path.display().to_string());
                continue;
            }
            let added = match role {
                Some(r) => {
                    open.inputs.set(r, path.clone());
                    true
                }
                None => open.inputs.add(path.clone()).is_some(),
            };
            if !added {
                rejected.push(path.display().to_string());
            }
        }
        if let Some(last) = paths.last() {
            let last = last.clone();
            self.remember_folder(&last);
        }
        self.save_inputs();
        // a new project's folder goes next to its model once the model is picked (doc/storage.md, project folder)
        if !had_model
            && self
                .project
                .as_ref()
                .is_some_and(|o| o.project.in_app_folders() && o.inputs.model.is_some())
        {
            self.move_next_to_model();
        }
        if !rejected.is_empty() {
            self.report(
                Severity::Warning,
                Message::new("inputs-error-unsupported").arg("files", rejected.join(", ")),
            );
        } else if !unity_off.is_empty() {
            self.report(
                Severity::Warning,
                Message::new("inputs-error-unity-off").arg("files", unity_off.join(", ")),
            );
        }
    }

    pub fn remove_input(&mut self, path: &std::path::Path) {
        if self.job.is_some() {
            return;
        }
        if let Some(open) = &mut self.project {
            open.inputs.remove(path);
            self.save_inputs();
        }
    }

    /// Changes how an additional model is attached (task 043); the inputs then need reading again.
    pub fn set_additional_mode(&mut self, path: &Path, mode: avipack_core::derived::AttachMode) {
        if self.job.is_some() {
            return;
        }
        if let Some(open) = &mut self.project
            && open.inputs.set_additional_mode(path, mode)
        {
            self.save_inputs();
        }
    }

    /// Changes the bone a parented additional model is attached to (`None`: automatic).
    pub fn set_additional_bone(&mut self, path: &Path, bone: Option<String>) {
        if self.job.is_some() {
            return;
        }
        if let Some(open) = &mut self.project
            && open.inputs.set_additional_bone(path, bone)
        {
            self.save_inputs();
        }
    }

    /// Moves an additional model (task 050, metres). Saved like its mode; the next derive merges it moved.
    pub fn set_additional_offset(&mut self, path: &Path, offset: [f32; 3]) {
        if self.job.is_some() {
            return;
        }
        if let Some(open) = &mut self.project
            && open.inputs.set_additional_offset(path, offset)
        {
            self.save_inputs();
        }
    }

    /// Picks or leaves out a collection of the model file `path` (task 071). Saved in `inputs.json`; the model is
    /// read again on the next read.
    pub fn set_collection_pick(&mut self, path: &Path, collection: &str, picked: bool) {
        if self.job.is_some() {
            return;
        }
        let Some(open) = &mut self.project else {
            return;
        };
        let Some(c) = open
            .derived
            .as_ref()
            .and_then(|d| collection_tree(&open.inputs, d, path))
            .and_then(|tree| tree.iter().find(|c| c.name == collection))
            .cloned()
        else {
            return;
        };
        if open.inputs.set_collection(path, &c, picked) {
            self.save_inputs();
        }
    }

    /// Replaces an additional model's file, keeping its mode, bone and place (task 045); the new file is read on the
    /// next derive. The config is left as it is, like when the main model is replaced (doc/ui/inputs.md, task 045).
    pub fn change_additional(&mut self, old: &Path, new: PathBuf) {
        if self.job.is_some() {
            return;
        }
        let Some(open) = &mut self.project else {
            return;
        };
        match open.inputs.replace_additional(old, new.clone()) {
            Replaced::Done => {
                self.remember_folder(&new);
                self.save_inputs();
            }
            Replaced::Same => {}
            Replaced::Taken => self.report(
                Severity::Warning,
                Message::new("inputs-error-already-added").arg("file", new.display().to_string()),
            ),
        }
    }

    fn save_inputs(&mut self) {
        let Some(open) = &mut self.project else {
            return;
        };
        let records = open.inputs.to_records(&open.records);
        open.needs_derive = true;
        match open.project.write_inputs(&records) {
            Ok(()) => open.records = records,
            Err(e) => self.report(Severity::Error, storage_error(&e)),
        }
    }

    // ------------------------------------------------------------ derive

    /// The material preview's wireframes of the open project (task 049): read from the cache the first time they
    /// are asked for in a [`Self::revision`], then kept. None without a project, before its first derive, or when
    /// the last derive's file is gone (cleared cache: the next derive writes it again).
    pub fn model_wireframe(
        &mut self,
    ) -> Option<Arc<avipack_core::model::wireframe::ModelWireframe>> {
        if let Some((revision, w)) = &self.wireframe
            && *revision == self.revision
        {
            return w.clone();
        }
        let w = (|| {
            let open = self.project.as_ref()?;
            let storage = self.storage.as_ref()?;
            avipack_core::model::wireframe::for_model(
                &storage.project_cache_dir(open.project.id()),
                &open.records,
                open.inputs.model.as_ref()?,
                open.derived.as_ref()?,
            )
            .map(Arc::new)
        })();
        self.wireframe = Some((self.revision, w.clone()));
        w
    }

    /// [`Self::model_wireframe`] without the meshes that are Off in Meshes & variants (doc/ui/previews.md, previews leave
    /// Off meshes out), what the previews draw. Made again when the revision or the Off meshes change, so turning a
    /// mesh Off or On shows at once; the same `Arc` while none is Off.
    pub fn shown_wireframe(
        &mut self,
    ) -> Option<Arc<avipack_core::model::wireframe::ModelWireframe>> {
        let all = self.model_wireframe()?;
        let open = self.project.as_ref()?;
        let off = open
            .config
            .as_ref()
            .map(|c| c.excluded_meshes.clone())
            .unwrap_or_default();
        if off.is_empty() {
            return Some(all);
        }
        if let Some((revision, o, w)) = &self.shown_wireframe
            && *revision == self.revision
            && *o == off
        {
            return Some(w.clone());
        }
        let model = open.derived.as_ref().and_then(|d| d.model.as_ref());
        let w = Arc::new(all.without_meshes(model, |m| off.iter().any(|o| o == m)));
        self.shown_wireframe = Some((self.revision, off, w.clone()));
        Some(w)
    }

    /// The placement preview's wireframes of the open project's models (task 050): each file alone, not moved,
    /// as the last derive wrote it, without the meshes that are Off (doc/ui/previews.md, previews leave Off meshes out).
    /// Read again when the revision, an input's hash (a changed file) or the Off meshes change.
    pub fn placement_wireframes(&mut self) -> Option<Arc<Placement>> {
        let open = self.project.as_ref()?;
        let storage = self.storage.as_ref()?;
        let model = open.inputs.model.as_ref()?;
        let paths: Vec<&PathBuf> = std::iter::once(model)
            .chain(open.inputs.additional.iter().map(|a| &a.path))
            .collect();
        let hashes: Vec<String> = paths
            .iter()
            .map(|p| {
                open.records
                    .get(p)
                    .map(|r| r.hash.clone())
                    .unwrap_or_default()
            })
            .collect();
        let off = open
            .config
            .as_ref()
            .map(|c| c.excluded_meshes.clone())
            .unwrap_or_default();
        if let Some((revision, h, o, w)) = &self.placement
            && *revision == self.revision
            && *h == hashes
            && *o == off
        {
            return Some(w.clone());
        }
        use avipack_core::model::wireframe::for_input;
        let cache = storage.project_cache_dir(open.project.id());
        // an additional model's material renames, as the last derive merged it
        let renames = |p: &Path| {
            open.derived.as_ref().and_then(|d| {
                d.additional_models
                    .iter()
                    .find(|a| Path::new(&a.path) == p)
                    .map(|a| &a.materials)
            })
        };
        // an additional model's mesh names in the merged model (a clashing name was renamed)
        let merged = |p: &Path| {
            open.derived.as_ref().and_then(|d| {
                d.additional_models
                    .iter()
                    .find(|a| Path::new(&a.path) == p)
                    .map(|a| &a.meshes)
            })
        };
        let read = |p: &Path, main: bool| {
            let meshes = if main { None } else { merged(p) };
            let is_off = |m: &str| {
                let name = meshes.and_then(|r| r.get(m)).map_or(m, String::as_str);
                off.iter().any(|o| o == name)
            };
            for_input(&cache, &open.records, p).map(|w| {
                let w = if off.is_empty() {
                    w
                } else {
                    w.without_meshes(is_off)
                };
                PlacedModel::new(w, if main { None } else { renames(p) })
            })
        };
        let w = Arc::new(Placement {
            main: read(model, true),
            additional: paths[1..]
                .iter()
                .filter_map(|p| read(p, false).map(|w| ((*p).clone(), w)))
                .collect(),
        });
        self.placement = Some((self.revision, hashes, off, w.clone()));
        Some(w)
    }

    pub fn can_derive(&self) -> bool {
        self.job.is_none() && self.project.as_ref().is_some_and(|p| p.inputs.is_ready())
    }

    /// Starts the derive step on a worker thread (see [`crate::derive`]).
    pub fn start_derive(&mut self, repaint: Option<egui::Context>) {
        self.start_read(None, repaint);
    }

    /// Whether `paths` can be read again on their own (task 060): a read could start and each was read before.
    pub fn can_read_again(&self, paths: &[PathBuf]) -> bool {
        self.can_derive()
            && !paths.is_empty()
            && self.project.as_ref().is_some_and(|p| {
                p.derived.is_some()
                    && paths
                        .iter()
                        .all(|path| p.records.get(path).is_some_and(|r| !r.hash.is_empty()))
            })
    }

    /// Reads `paths` again, even unchanged, and keeps every other input's earlier result (task 060).
    pub fn read_again(&mut self, paths: Vec<PathBuf>, repaint: Option<egui::Context>) {
        if self.can_read_again(&paths) {
            self.start_read(Some(paths), repaint);
        }
    }

    fn start_read(&mut self, only: Option<Vec<PathBuf>>, repaint: Option<egui::Context>) {
        if !self.can_derive() {
            return;
        }
        let (Some(open), Some(storage)) = (&self.project, &self.storage) else {
            return;
        };
        let req = DeriveRequest {
            inputs: open.inputs.clone(),
            previous: open.records.clone(),
            previous_derived: open.derived.clone(),
            avatar_name: open.project.info().name.clone(),
            blender: self.settings.blender_path.clone(),
            painter: self.settings.painter_path.clone(),
            never_launch_painter: self.settings.never_launch_painter,
            ask_before_painter: self.settings.ask_before_painter,
            cache_dir: storage.project_cache_dir(open.project.id()),
            targets: open.targets(),
            only,
        };
        let deriver = self.deriver.clone();
        self.status = None;
        self.job = Some(Job::spawn(
            Message::new("job-derive"),
            repaint,
            move |ctx| {
                deriver
                    .derive(&req, ctx)
                    .map(|r| JobOutput::Derive(Box::new(r)))
            },
        ));
    }

    pub fn cancel_job(&mut self) {
        if let Some(job) = &mut self.job {
            job.cancel();
        }
    }

    /// Answers the question the running job waits on (see [`crate::jobs::Asker`]).
    pub fn answer_job(&mut self, yes: bool) {
        if let Some(job) = &mut self.job {
            job.answer(yes);
        }
    }

    /// Called once per frame: takes the job's progress and, when it is done, saves its result.
    pub fn poll_job(&mut self) {
        let Some(job) = &mut self.job else {
            return;
        };
        let Some(result) = job.poll() else {
            return;
        };
        self.job = None;
        match result {
            Ok(JobOutput::Derive(r)) => self.finish_derive(*r),
            Ok(JobOutput::Build(r)) => self.finish_build(r),
            Err(JobError::Cancelled) => {
                self.report(Severity::Info, Message::new("job-cancelled"));
            }
            Err(JobError::Failed(m)) => self.report(Severity::Error, m),
        }
    }

    fn finish_derive(&mut self, mut r: DeriveResult) {
        let Some(open) = &mut self.project else {
            return;
        };
        // What the read changed in the merge, and the settings that follow a rename (task 061).
        let moved_config = open.derived.as_ref().and_then(|before| {
            let config = open.config.as_ref().filter(|_| open.config_error.is_none());
            follow_changes(before, &mut r.derived, config)
        });
        let json: serde_json::Value =
            serde_json::from_str(&r.derived.to_json()).expect("derived data is JSON");
        let saved = open
            .project
            .write_derived(&json)
            .and_then(|()| open.project.write_inputs(&r.inputs));
        let count = r.derived.warnings.len();
        // the derive drops picks of collections that are gone (task 071)
        open.inputs.take_collections(&r.inputs);
        open.records = r.inputs;
        open.derived = Some(r.derived);
        open.needs_derive = false;
        self.revision += 1;
        // The inputs were just read again: a changed texture file gets a new thumbnail.
        self.thumbnails.invalidate();
        match saved {
            Ok(()) => self.report(
                Severity::Info,
                Message::new("derive-done").arg("count", count.to_string()),
            ),
            Err(e) => self.report(Severity::Error, storage_error(&e)),
        }
        if let Some(config) = moved_config {
            self.set_config(config);
        }
        let first = self
            .project
            .as_ref()
            .is_some_and(|p| p.config.is_none() && p.config_error.is_none());
        if first {
            self.fill_config_from_defaults();
            // The first read fills the setup: show it.
            if self.tab == ProjectTab::Inputs {
                self.tab = ProjectTab::Setup;
            }
        }
    }

    // ------------------------------------------------------------ build

    /// The output folder of the open project (doc/storage.md, outputs): the one picked for it, else the model's
    /// folder, else `Documents/<app>/<avatar>` (no model yet, or the model's folder is in a texture folder input
    /// or in the Unity project's `Assets` or another of Unity's own folders, which a build must not change).
    pub fn output_dir(&self) -> Option<PathBuf> {
        let open = self.project.as_ref()?;
        if let Some(d) = self.settings.output_dirs.get(open.project.id().as_str()) {
            return Some(d.clone());
        }
        if let Some(dir) = open
            .inputs
            .model
            .as_deref()
            .and_then(Path::parent)
            .filter(|d| {
                !d.as_os_str().is_empty() && input_folder_conflict(&open.inputs, d).is_none()
            })
        {
            return Some(dir.to_owned());
        }
        let name = open
            .config
            .as_ref()
            .map_or_else(|| open.project.info().name.clone(), |c| c.name.clone());
        self.storage.as_ref()?.default_output_dir(&name)
    }

    /// Remembers the output folder the user picked for the open project.
    pub fn set_output_dir(&mut self, dir: PathBuf) {
        let Some(open) = &self.project else {
            return;
        };
        let id = open.project.id().as_str().to_owned();
        if self.settings.output_dirs.get(&id) == Some(&dir) {
            return;
        }
        self.settings.output_dirs.insert(id, dir);
        self.save_settings();
    }

    /// Whether "Build packages" can run: nothing running, a setup that can be read, and derived data that matches
    /// the inputs (a build after the inputs changed would mix old and new data).
    pub fn can_build(&self) -> bool {
        self.job.is_none()
            && self.output_dir().is_some()
            && self.project.as_ref().is_some_and(|p| {
                p.config.is_some()
                    && p.config_error.is_none()
                    && !p.needs_derive
                    && p.inputs.model.is_some()
                    && p.derived.as_ref().is_some_and(|d| d.model.is_some())
            })
            && self.output_conflict().is_none()
    }

    /// Why the output folder can't be built into: it is in a texture folder input or one of Unity's own folders of the
    /// Unity project input, or a file the build writes is an input file (e.g. the loose `<avatar>.fbx` next to a model of that name). Input
    /// files are never written to (specification.md). A Fluent key.
    pub fn output_conflict(&self) -> Option<&'static str> {
        let open = self.project.as_ref()?;
        let dir = self.output_dir()?;
        if let Some(why) = input_folder_conflict(&open.inputs, &dir) {
            return Some(why);
        }
        let files: Vec<&Path> = open
            .inputs
            .model
            .iter()
            .chain(open.inputs.additional.iter().map(|a| &a.path))
            .chain(&open.inputs.textures)
            .map(PathBuf::as_path)
            .collect();
        self.build_outputs()
            .iter()
            .any(|o| {
                let out = dir.join(&o.path);
                files.iter().any(|f| same_path(f, &out))
            })
            .then_some("build-overwrites-input")
    }

    /// The files a build writes, relative to the output folder.
    pub fn build_outputs(&self) -> Vec<avipack_core::generate::Output> {
        match &self.project {
            Some(OpenProject {
                derived: Some(d),
                config: Some(c),
                ..
            }) => avipack_core::generate::outputs(d, c),
            _ => Vec::new(),
        }
    }

    /// "Build packages": asks first when files in the output folder would be replaced, else builds.
    pub fn request_build(&mut self, repaint: Option<egui::Context>) {
        if !self.can_build() {
            return;
        }
        let Some(dir) = self.output_dir() else {
            return;
        };
        let existing = avipack_core::generate::existing(&dir, &self.build_outputs());
        if existing.is_empty() {
            self.start_build(repaint, false);
        } else {
            self.dialog = Some(Dialog::Replace(existing));
        }
    }

    /// Starts the generation on a worker thread (see [`crate::generate`]); `replace`: the user agreed to replace
    /// existing files.
    pub fn start_build(&mut self, repaint: Option<egui::Context>, replace: bool) {
        if !self.can_build() {
            return;
        }
        let out_dir = self.output_dir();
        let (Some(open), Some(storage), Some(out_dir)) = (&self.project, &self.storage, out_dir)
        else {
            return;
        };
        let (Some(model), Some(derived), Some(config)) =
            (&open.inputs.model, &open.derived, &open.config)
        else {
            return;
        };
        let req = GenerateRequest {
            model: model.clone(),
            derived: derived.clone(),
            config: config.clone(),
            out_dir,
            cache_dir: storage.project_cache_dir(open.project.id()),
            blender: self.settings.blender_path.clone(),
            replace,
        };
        let generator = self.generator.clone();
        self.status = None;
        self.job = Some(Job::spawn(Message::new("job-build"), repaint, move |ctx| {
            generator.generate(&req, ctx).map(JobOutput::Build)
        }));
    }

    fn finish_build(&mut self, r: GenerateResult) {
        let Some(open) = &mut self.project else {
            return;
        };
        let mut saved = Ok(());
        if let Some(d) = &mut open.derived {
            // The export's counts: exact triangles in the performance rank and the mesh table.
            d.decimation = r.decimation.clone();
            d.exported_meshes = r.exported_meshes.clone();
            let json: serde_json::Value =
                serde_json::from_str(&d.to_json()).expect("derived data is JSON");
            saved = open.project.write_derived(&json);
        }
        open.last_build = Some(r);
        self.revision += 1;
        if let Err(e) = saved {
            self.report(Severity::Error, storage_error(&e));
        }
    }

    // ------------------------------------------------------------ targets

    /// Turns a target platform on or off (doc/config/targets_variants.md, targets); turning off the last one is ignored. Saved in
    /// `avatar.json`; before the first derive, in a file that holds only the targets. When a Unity project is
    /// given, switching Unity changes what the derive reads, so the inputs are marked as changed.
    pub fn set_target(&mut self, platform: Platform, on: bool) {
        if self.job.is_some() {
            return;
        }
        let Some(open) = &mut self.project else {
            return;
        };
        let mut targets = open.targets();
        if open.config_error.is_some() || !targets.set(platform, on) || targets == open.targets() {
            return;
        }
        if platform == Platform::Unity && open.inputs.unity_project.is_some() {
            open.needs_derive = true;
        }
        // Views cache what they show per target (the warnings list).
        self.revision += 1;
        match open.config.clone() {
            Some(mut config) => {
                config.targets = targets;
                self.set_config(config);
            }
            None => {
                open.pending_targets = targets;
                let blank = AvatarConfig {
                    targets,
                    ..AvatarConfig::default()
                };
                let json: serde_json::Value =
                    serde_json::from_str(&blank.to_json()).expect("config is JSON");
                if let Err(e) = open.project.write_avatar(&json) {
                    self.report(Severity::Error, storage_error(&e));
                }
            }
        }
    }

    // ------------------------------------------------------------ config

    /// Replaces the open project's config and saves `avatar.json`. Ignored while the file is unreadable.
    pub fn set_config(&mut self, config: AvatarConfig) {
        let Some(open) = &mut self.project else {
            return;
        };
        if open.config_error.is_some()
            || (open.config.as_ref() == Some(&config) && !open.config_unsaved)
        {
            return;
        }
        let json: serde_json::Value =
            serde_json::from_str(&config.to_json()).expect("config is JSON");
        let saved = open.project.write_avatar(&json);
        open.config = Some(config);
        open.config_unsaved = false;
        if let Err(e) = saved {
            self.report(Severity::Error, storage_error(&e));
        }
    }

    /// Takes the config like [`Self::set_config`] but doesn't save it yet: the next `set_config` does (with the
    /// same config or another). Used while a drag to paint runs, so the whole drag is one save (doc/ui/shell.md, tables).
    pub fn hold_config(&mut self, config: AvatarConfig) {
        let Some(open) = &mut self.project else {
            return;
        };
        if open.config_error.is_some() || open.config.as_ref() == Some(&config) {
            return;
        }
        open.config = Some(config);
        open.config_unsaved = true;
    }

    /// Replaces the config with what the default rules guess from the derived data (doc/config/default_rules.md, default
    /// rules) and saves it, keeping the targets. Also used after the
    /// first derive, when there is no `avatar.json` yet.
    pub fn fill_config_from_defaults(&mut self) {
        let Some(open) = &mut self.project else {
            return;
        };
        let Some(derived) = &open.derived else {
            return;
        };
        let name = open.project.info().name.clone();
        let mut defaults = avipack_core::rules::defaults(&name, derived);
        // Not a guess: the platforms stay as the user chose.
        defaults.config.targets = open.targets();
        open.rule_warnings = defaults.warnings;
        open.config_error = None;
        self.revision += 1;
        self.set_config(defaults.config);
    }
}

fn storage_error(e: &avipack_core::storage::StorageError) -> Message {
    Message::new("error-storage").arg("detail", e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::derive::StubDeriver;
    use avipack_core::storage::Folders;
    use std::time::{Duration, Instant};

    /// A merged model with `meshes` and one additional model `dress.fbx` whose mesh `Skirt` is merged as `merged`.
    fn merged(meshes: &[&str], merged: &str) -> DerivedData {
        let mesh = |n: &str| serde_json::json!({"name": n, "vertices": 3, "triangles": 1});
        let data = serde_json::json!({
            "formatVersion": 1,
            "model": {"kind": "blend", "meshes": meshes.iter().map(|m| mesh(m)).collect::<Vec<_>>()},
            "additionalModels": [{
                "path": "/in/dress.fbx", "mode": "armatureLinked",
                "data": {"kind": "fbx", "meshes": [mesh("Skirt")]},
                "meshes": {"Skirt": merged}
            }]
        });
        DerivedData::from_json(&data.to_string()).unwrap()
    }

    fn excluding(meshes: &[&str]) -> AvatarConfig {
        AvatarConfig {
            excluded_meshes: meshes.iter().map(|m| (*m).to_owned()).collect(),
            ..AvatarConfig::default()
        }
    }

    /// Task 061: settings follow a clash rename only when nothing else is stored under the new name and the old one
    /// is gone from the model.
    #[test]
    fn settings_follow_a_rename_only_when_unambiguous() {
        let before = merged(&["Body", "Skirt", "Skirt_dress"], "Skirt_dress");
        let codes = |d: &DerivedData| -> Vec<String> {
            d.warnings.iter().map(|w| w.code.clone()).collect()
        };

        let mut after = merged(&["Body", "Skirt"], "Skirt");
        let moved = follow_changes(&before, &mut after, Some(&excluding(&["Skirt_dress"])));
        assert_eq!(moved.unwrap().excluded_meshes, ["Skirt"]);
        assert_eq!(
            codes(&after),
            ["warn-read-renamed", "warn-read-settings-moved"]
        );

        // the main model's own Skirt had a setting too: nothing moves, the dress's is left over
        let mut after = merged(&["Body", "Skirt"], "Skirt");
        let config = excluding(&["Skirt_dress", "Skirt"]);
        assert!(follow_changes(&before, &mut after, Some(&config)).is_none());
        assert_eq!(
            codes(&after),
            ["warn-read-renamed", "warn-read-settings-taken"]
        );

        // no config yet: only the messages about the merge
        let mut after = merged(&["Body", "Skirt"], "Skirt");
        assert!(follow_changes(&before, &mut after, None).is_none());
        assert_eq!(codes(&after), ["warn-read-renamed"]);
    }

    fn state(dir: &std::path::Path) -> AppState {
        let storage = Storage::with_folders(
            Folders {
                config: dir.join("config"),
                data: dir.join("data"),
                cache: dir.join("cache"),
            },
            None,
        );
        let mut s = AppState::with_storage(Some(storage));
        s.set_deriver(Arc::new(StubDeriver {
            tool_step: Duration::ZERO,
        }));
        s
    }

    #[test]
    fn project_inputs_and_derive_are_saved_and_reopened() {
        let dir = tempfile::tempdir().unwrap();
        let model = dir.path().join("Avatar.fbx");
        std::fs::write(&model, b"fbx").unwrap();

        let mut s = state(dir.path());
        assert!(s.projects.is_empty());
        s.create_project("  ");
        assert_eq!(s.projects.len(), 1);
        assert_eq!(s.projects[0].info.name, s.i18n.tr("project-default-name"));
        assert!(!s.can_derive());
        s.add_inputs(None, vec![model.clone(), dir.path().join("notes.txt")]);
        assert_eq!(
            s.status.as_ref().unwrap().message.key,
            "inputs-error-unsupported"
        );
        assert!(s.can_derive());

        s.start_derive(None);
        assert!(!s.can_derive());
        let start = Instant::now();
        while s.job.is_some() {
            s.poll_job();
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(s.status.as_ref().unwrap().message.key, "derive-done");
        let open = s.project.as_ref().unwrap();
        assert!(!open.needs_derive);
        assert!(!open.derived.as_ref().unwrap().warnings.is_empty());

        // A new start reopens the last project with its inputs and derived data.
        let again = state(dir.path());
        let open = again.project.as_ref().expect("last project reopened");
        assert_eq!(open.inputs.model.as_deref(), Some(model.as_path()));
        assert!(open.derived.is_some());
        assert!(!open.needs_derive);
        assert!(open.records.inputs[0].hash.starts_with("blake3:"));
    }

    #[test]
    fn language_is_saved() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = state(dir.path());
        s.set_language("en");
        s.set_language("xx-not-shipped");
        assert_eq!(state(dir.path()).settings.language.as_deref(), Some("en"));
    }
}
