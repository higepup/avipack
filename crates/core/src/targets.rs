//! What each platform gets from the config (doc/config/targets_variants.md: targets, excluding toggles). The one place the
//! writers (Unity prefabs, task 019; Resonite components, task 023), the UI and the warnings list ask:
//! - which platforms are built ([`Targets`] in the config) and which variants each gets
//!   ([`AvatarConfig::builds_variant`])
//! - which toggles and sliders are built for a platform ([`AvatarConfig::builds`],
//!   [`AvatarConfig::built_toggles`]); a toggle is built when its platform is a target and the toggle itself is on
//!   for it
//! - what a toggle left out of a platform leaves behind there: its start state, baked in ([`AvatarConfig::baked`])
//! - which warnings only matter for one platform ([`warning_platform`])
//!
//! Pure functions over the config; nothing is stored.

use std::collections::{BTreeMap, BTreeSet};

use crate::config::{
    AvatarConfig, CyclerAction, Platform, ShapeKeyPurpose, Slider, Targets, Toggle, ToggleAction,
    Variant,
};
use crate::derived::Warning;

/// A toggle or slider of the config, wherever it is set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ToggleRef<'a> {
    /// A toggle with actions (`toggles`), a toggle on one shape key included.
    Toggle(&'a Toggle),
    /// A cycler: a toggle with options (`toggles`, task 078).
    Cycler(&'a Toggle),
    /// A takeover: a toggle with `takeover` (`toggles`, task 128).
    Takeover(&'a Toggle),
    /// A slider on one shape key (`shapeKeys`).
    Slider {
        mesh: &'a str,
        key: &'a str,
        slider: &'a Slider,
    },
}

impl<'a> ToggleRef<'a> {
    /// An entry of `toggles`: a takeover when it has `takeover`, a cycler when it has options, else a toggle.
    pub fn of(t: &'a Toggle) -> Self {
        if t.is_takeover() {
            ToggleRef::Takeover(t)
        } else if t.is_cycler() {
            ToggleRef::Cycler(t)
        } else {
            ToggleRef::Toggle(t)
        }
    }

    /// The entry of `toggles` behind this, `None` for a slider.
    pub fn toggle(&self) -> Option<&'a Toggle> {
        match self {
            ToggleRef::Toggle(t) | ToggleRef::Cycler(t) | ToggleRef::Takeover(t) => Some(t),
            ToggleRef::Slider { .. } => None,
        }
    }
}

impl ToggleRef<'_> {
    /// The id variants use for start states: the toggle's label, or `<mesh>/<key>` for a slider.
    pub fn id(&self) -> String {
        match self {
            ToggleRef::Toggle(t) | ToggleRef::Cycler(t) | ToggleRef::Takeover(t) => t.label.clone(),
            ToggleRef::Slider { mesh, key, .. } => {
                format!("{mesh}/{key}")
            }
        }
    }

    /// The toggle's own choice for `platform` (the project decides too, see [`AvatarConfig::builds`]).
    pub fn wants(&self, platform: Platform) -> bool {
        let (unity, resonite) = match self {
            ToggleRef::Toggle(t) | ToggleRef::Cycler(t) | ToggleRef::Takeover(t) => {
                (t.unity, t.resonite)
            }
            ToggleRef::Slider { slider, .. } => (slider.unity, slider.resonite),
        };
        match platform {
            Platform::Unity => unity,
            Platform::Resonite => resonite,
        }
    }

    /// The base avatar's start state (a takeover's too); `None` for a slider (it has a start value instead) and a
    /// cycler (a start option).
    pub fn default_on(&self) -> Option<bool> {
        match self {
            ToggleRef::Toggle(t) | ToggleRef::Takeover(t) => Some(t.default_on),
            ToggleRef::Slider { .. } | ToggleRef::Cycler(_) => None,
        }
    }
}

/// What the toggles and sliders left out of one platform leave behind there: their start state, baked in
/// ([`AvatarConfig::baked`]). Objects and shape keys themselves stay, so the user can wire them up, except a mesh
/// that would never be seen.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Baked {
    /// Meshes and clones a left-out toggle hides at start that no other toggle shows at start and no built toggle
    /// turns on or off: removed from that platform's output like a variant removal. Comes on top of the variant's
    /// own `removed` ([`AvatarConfig::removed_for`] has both).
    pub removed: BTreeSet<String>,
    /// Shape key values: `(mesh, key)` -> the value it stays at (a left-out toggle's start state, a left-out
    /// slider's start value, else the key's own default value). Keys a built toggle drives are not listed; for a
    /// key set by several left-out toggles, the first in config order (`toggles`, then `shapeKeys`) decides.
    pub shape_keys: BTreeMap<(String, String), f32>,
    /// Material slots a left-out toggle swaps at start: `(mesh, slot)` -> the material it keeps. Slots a built
    /// toggle swaps are not listed.
    pub materials: BTreeMap<(String, u32), String>,
    /// Unity only: shape keys with UV tile discard whose faces stay hidden (the key's baked value is above 0).
    pub discarded: BTreeSet<(String, String)>,
}

impl AvatarConfig {
    /// Every toggle, cycler and slider: `toggles` first (a toggle with options is a cycler), then the shape keys'
    /// sliders, in config order.
    pub fn all_toggles(&self) -> Vec<ToggleRef<'_>> {
        let mut out: Vec<ToggleRef<'_>> = self.toggles.iter().map(ToggleRef::of).collect();
        for s in &self.shape_keys {
            if let ShapeKeyPurpose::Slider(slider) = &s.purpose {
                out.push(ToggleRef::Slider {
                    mesh: &s.mesh,
                    key: &s.key,
                    slider,
                });
            }
        }
        out
    }

    /// Whether `toggle` is built for `platform` (Unity: a VRCFury component; Resonite: a menu item with its state
    /// and drivers). A toggle that is not built keeps its start state there ([`Self::baked`]). A toggle that only
    /// acts on meshes that are Off ([`Self::toggle_excluded`]) is not built and bakes nothing: its meshes are not in
    /// the output.
    pub fn builds(&self, toggle: ToggleRef<'_>, platform: Platform) -> bool {
        self.targets.has(platform) && toggle.wants(platform) && !self.toggle_excluded(toggle)
    }

    /// The toggles and sliders built for `platform`, in [`Self::all_toggles`] order.
    pub fn built_toggles(&self, platform: Platform) -> Vec<ToggleRef<'_>> {
        self.all_toggles()
            .into_iter()
            .filter(|t| self.builds(*t, platform))
            .collect()
    }

    /// Whether `variant` is built for `platform`: the platform is a target and the variant wants it.
    pub fn builds_variant(&self, variant: &Variant, platform: Platform) -> bool {
        self.targets.has(platform) && variant.wants(platform)
    }

    /// The variants built for `platform`.
    pub fn variants_for(&self, platform: Platform) -> impl Iterator<Item = &Variant> {
        self.variants
            .iter()
            .filter(move |v| self.builds_variant(v, platform))
    }

    /// The start state of a toggle on `platform`, in the base avatar (`variant` none) or a variant. A variant's
    /// start state only applies to a toggle built for that platform; a toggle that is not built keeps the base
    /// avatar's. Of an exclusive group one toggle starts on ([`Self::starts`]). `None` for a slider or cycler.
    pub fn starts_on(
        &self,
        toggle: ToggleRef<'_>,
        variant: Option<&Variant>,
        platform: Platform,
    ) -> Option<bool> {
        toggle.default_on()?;
        let own = toggle.toggle()?;
        let i = self
            .toggles
            .iter()
            .position(|t| std::ptr::eq(t, own))
            .or_else(|| self.toggles.iter().position(|t| t.label == own.label))?;
        let variant = variant.filter(|_| self.builds(toggle, platform));
        Some(self.starts(variant, Some(platform))[i])
    }

    /// The meshes and clones missing from `platform`'s output of the base avatar or a variant: the variant's own
    /// removals and what left-out toggles remove ([`Baked::removed`]).
    pub fn removed_for(&self, platform: Platform, variant: Option<&Variant>) -> BTreeSet<String> {
        let mut out = self.baked(platform, variant).removed;
        if let Some(v) = variant {
            out.extend(v.removed.iter().cloned());
        }
        out
    }

    /// What the toggles and sliders left out of `platform` leave behind in the base avatar (`variant` none) or a
    /// variant: each one's start state (the base avatar's, see [`Self::starts_on`]), baked in. Nothing for a
    /// platform that is not a target. In a variant, an action on a removed mesh does nothing, and one on a mesh the
    /// variant replaces with a clone acts on the clone ([`AvatarConfig::clone_shown`]).
    pub fn baked(&self, platform: Platform, variant: Option<&Variant>) -> Baked {
        let mut baked = Baked::default();
        if !self.targets.has(platform) {
            return baked;
        }
        let mut all = self.all_toggles();
        all.retain(|t| !self.toggle_excluded(*t));
        let (built, left_out): (Vec<_>, Vec<_>) =
            all.iter().partition(|t| self.builds(**t, platform));

        // What the built toggles drive: never baked.
        let mut driven_meshes = BTreeSet::new();
        let mut driven_keys = BTreeSet::new();
        let mut driven_slots = BTreeSet::new();
        for t in &built {
            match t {
                ToggleRef::Toggle(t) => {
                    for a in &t.actions {
                        for m in self.acted_on(action_mesh(a), variant) {
                            match a {
                                ToggleAction::Mesh { .. } => {
                                    driven_meshes.insert(m);
                                }
                                ToggleAction::ShapeKey { key, .. } => {
                                    driven_keys.insert((m, key.clone()));
                                }
                                ToggleAction::Material { slot, .. } => {
                                    driven_slots.insert((m, *slot));
                                }
                            }
                        }
                    }
                }
                ToggleRef::Cycler(t) => {
                    for f in self.cycler_fields(t, variant) {
                        match f {
                            CyclerField::Mesh { mesh, .. } => {
                                driven_meshes.insert(mesh);
                            }
                            CyclerField::Key { mesh, key, .. } => {
                                driven_keys.insert((mesh, key));
                            }
                            CyclerField::Material { mesh, slot, .. } => {
                                driven_slots.insert((mesh, slot));
                            }
                        }
                    }
                }
                ToggleRef::Slider { mesh, key, .. } => {
                    for m in self.acted_on(mesh, variant) {
                        driven_keys.insert((m, (*key).to_owned()));
                    }
                }
                // a takeover only acts while on, so the keys and slots keep their baked value; a mesh it may show
                // must stay in the output
                ToggleRef::Takeover(t) => {
                    for take in self.takes(t, variant) {
                        for take in self.forced(&take, variant) {
                            if let Take::Mesh { mesh, .. } = take {
                                driven_meshes.insert(mesh);
                            }
                        }
                    }
                }
            }
        }

        let mut shown = BTreeSet::new();
        let mut hidden = BTreeSet::new();
        let set_key = |baked: &mut Baked, mesh: String, key: &str, value: f32, discard: bool| {
            let k = (mesh, key.to_owned());
            if driven_keys.contains(&k) || baked.shape_keys.contains_key(&k) {
                return;
            }
            if discard && platform == Platform::Unity && value > 0.0 {
                baked.discarded.insert(k.clone());
            }
            baked.shape_keys.insert(k, value);
        };
        // left-out takeovers that start on first, highest in the order first: they win over the toggles' start
        // states (only their mesh, shape key and material targets; a forced toggle keeps its own start state)
        let mut taken_hidden = BTreeSet::new();
        let starts = self.starts(None, None);
        for t in self.takeover_rank() {
            if !t.default_on
                || !left_out
                    .iter()
                    .any(|l| l.toggle().is_some_and(|x| std::ptr::eq(x, t)))
            {
                continue;
            }
            for take in self.takes(t, variant) {
                match take {
                    Take::Mesh { mesh, shown: true } => {
                        shown.insert(mesh);
                    }
                    Take::Mesh { mesh, shown: false } => {
                        if !shown.contains(&mesh) {
                            taken_hidden.insert(mesh);
                        }
                    }
                    Take::Key { mesh, key, value } => set_key(&mut baked, mesh, &key, value, false),
                    Take::Material {
                        mesh,
                        slot,
                        material: Some(material),
                    } => {
                        let k = (mesh, slot);
                        if !driven_slots.contains(&k) {
                            baked.materials.entry(k).or_insert(material);
                        }
                    }
                    Take::Material { .. } | Take::Toggle { .. } => {}
                }
            }
        }
        for t in &left_out {
            match t {
                ToggleRef::Takeover(_) => {}
                ToggleRef::Toggle(t) => {
                    let on = self
                        .toggles
                        .iter()
                        .position(|x| std::ptr::eq(x, *t))
                        .is_some_and(|i| starts[i]);
                    for a in &t.actions {
                        for m in self.acted_on(action_mesh(a), variant) {
                            match a {
                                ToggleAction::Mesh {
                                    on: shown_while_on, ..
                                } => {
                                    if on == *shown_while_on {
                                        shown.insert(m);
                                    } else {
                                        hidden.insert(m);
                                    }
                                }
                                ToggleAction::ShapeKey {
                                    key,
                                    off_value,
                                    on_value,
                                    uv_discard,
                                    ..
                                } => {
                                    let value = if on { *on_value } else { *off_value };
                                    set_key(&mut baked, m, key, value, *uv_discard);
                                }
                                ToggleAction::Material { slot, material, .. } => {
                                    let k = (m, *slot);
                                    if on && !driven_slots.contains(&k) {
                                        baked
                                            .materials
                                            .entry(k)
                                            .or_insert_with(|| material.clone());
                                    }
                                }
                            }
                        }
                    }
                }
                ToggleRef::Slider { mesh, key, slider } => {
                    for m in self.acted_on(mesh, variant) {
                        set_key(&mut baked, m, key, slider.default_value, false);
                    }
                }
                // the start option as the cycler shows it: its own actions, and the opposite of what the other
                // options set for what it doesn't set ([`Self::cycler_fields`])
                ToggleRef::Cycler(t) => {
                    let start = t.start();
                    for f in self.cycler_fields(t, variant) {
                        match f {
                            CyclerField::Mesh { mesh, shown: s } => match s.get(start) {
                                Some(Some(true)) => {
                                    shown.insert(mesh);
                                }
                                Some(Some(false)) => {
                                    hidden.insert(mesh);
                                }
                                _ => {}
                            },
                            CyclerField::Key { mesh, key, values } => {
                                if let Some(v) = values.get(start) {
                                    set_key(&mut baked, mesh, &key, *v, false);
                                }
                            }
                            CyclerField::Material {
                                mesh,
                                slot,
                                materials,
                            } => {
                                let k = (mesh, slot);
                                if let Some(Some(material)) = materials.get(start)
                                    && !driven_slots.contains(&k)
                                {
                                    baked.materials.entry(k).or_insert_with(|| material.clone());
                                }
                            }
                        }
                    }
                }
            }
        }
        // The keys' default values (task 075), under what the toggles and sliders set.
        // A baked key is in the mesh itself and not in the outputs (task 086).
        for s in self
            .shape_keys
            .iter()
            .filter(|s| s.default_value > 0.0 && !self.bakes_key(&s.mesh, &s.key))
        {
            for m in self.acted_on(&s.mesh, variant) {
                set_key(&mut baked, m, &s.key, s.default_value, false);
            }
        }
        baked.removed = hidden
            .into_iter()
            .filter(|m| !shown.contains(m))
            .chain(taken_hidden)
            .filter(|m| !driven_meshes.contains(m))
            .collect();
        baked
    }

    /// The meshes an action on `mesh` acts on: the mesh itself, or in a variant that removes it the kept clones
    /// shown in its place (none when nothing stands in). The Resonite writer's toggles use the same rule.
    pub fn acted_on(&self, mesh: &str, variant: Option<&Variant>) -> Vec<String> {
        match variant {
            Some(v) if !v.keeps(mesh) => self
                .clones
                .iter()
                .filter(|c| c.source == mesh && self.clone_shown(c, Some(v)))
                .map(|c| c.name.clone())
                .collect(),
            _ => vec![mesh.to_owned()],
        }
    }
}

/// What a cycler sets on one field, per option in option order (doc/mapping.md, cyclers). Fields are in
/// first-use order over the options; meshes as the package has them (a removed mesh's clone, see
/// [`AvatarConfig::acted_on`]).
#[derive(Debug, Clone, PartialEq)]
pub enum CyclerField {
    /// Whether the mesh is shown. An option that doesn't set it has the opposite of what the others set; `None`
    /// when they don't agree (the mesh keeps its start state).
    Mesh {
        mesh: String,
        shown: Vec<Option<bool>>,
    },
    /// The key's value. An option that doesn't set it has the opposite of what the others set (0 where they raise
    /// it above 0, 1 where they set 0); when they don't agree, the key's default value (task 075).
    Key {
        mesh: String,
        key: String,
        values: Vec<f32>,
    },
    /// The material shown in the slot; `None`: the slot's own material.
    Material {
        mesh: String,
        slot: u32,
        materials: Vec<Option<String>>,
    },
}

impl AvatarConfig {
    /// The fields a cycler drives in the base avatar (`variant` none) or a variant, with each option's value. An
    /// action on a mesh the variant removes with nothing standing in does nothing; the option keeps its place.
    pub fn cycler_fields(&self, t: &Toggle, variant: Option<&Variant>) -> Vec<CyclerField> {
        let n = t.options.len();
        let mut fields: Vec<CyclerField> = Vec::new();
        // per field, which options set it (needed for shape keys, whose values have no "unset")
        let mut key_set: Vec<Vec<bool>> = Vec::new();
        for (i, o) in t.options.iter().enumerate() {
            for a in &o.actions {
                for m in self.acted_on(a.mesh(), variant) {
                    let at = fields.iter().position(|f| match (f, a) {
                        (CyclerField::Mesh { mesh, .. }, CyclerAction::Mesh { .. }) => *mesh == m,
                        (
                            CyclerField::Key { mesh, key, .. },
                            CyclerAction::ShapeKey { key: k, .. },
                        ) => *mesh == m && key == k,
                        (
                            CyclerField::Material { mesh, slot, .. },
                            CyclerAction::Material { slot: s, .. },
                        ) => *mesh == m && slot == s,
                        _ => false,
                    });
                    let at = match at {
                        Some(at) => at,
                        None => {
                            fields.push(match a {
                                CyclerAction::Mesh { .. } => CyclerField::Mesh {
                                    mesh: m.clone(),
                                    shown: vec![None; n],
                                },
                                CyclerAction::ShapeKey { mesh, key, .. } => CyclerField::Key {
                                    mesh: m.clone(),
                                    key: key.clone(),
                                    values: vec![self.key_default(mesh, key); n],
                                },
                                CyclerAction::Material { slot, .. } => CyclerField::Material {
                                    mesh: m.clone(),
                                    slot: *slot,
                                    materials: vec![None; n],
                                },
                            });
                            key_set.push(vec![false; n]);
                            fields.len() - 1
                        }
                    };
                    match (&mut fields[at], a) {
                        (CyclerField::Mesh { shown, .. }, CyclerAction::Mesh { shown: s, .. }) => {
                            shown[i].get_or_insert(*s);
                        }
                        (CyclerField::Key { values, .. }, CyclerAction::ShapeKey { value, .. }) => {
                            values[i] = value.clamp(0.0, 1.0);
                        }
                        (
                            CyclerField::Material { materials, .. },
                            CyclerAction::Material { material, .. },
                        ) => {
                            materials[i].get_or_insert_with(|| material.clone());
                        }
                        _ => {}
                    }
                    key_set[at][i] = true;
                }
            }
        }
        // what an option doesn't set is the opposite of what the others set (decided 2026-12-17)
        for (at, f) in fields.iter_mut().enumerate() {
            match f {
                CyclerField::Mesh { shown, .. } => {
                    let set: BTreeSet<bool> = shown.iter().flatten().copied().collect();
                    if let [only] = set.into_iter().collect::<Vec<_>>()[..] {
                        for s in shown.iter_mut().filter(|s| s.is_none()) {
                            *s = Some(!only);
                        }
                    }
                }
                CyclerField::Key { values, .. } => {
                    let is_set = |i: usize| key_set[at][i];
                    let mut raised = (0..n).filter(|&i| is_set(i)).map(|i| values[i] > 0.0);
                    let Some(first) = raised.next() else {
                        continue;
                    };
                    if raised.all(|r| r == first) {
                        let opposite = if first { 0.0 } else { 1.0 };
                        for (i, v) in values.iter_mut().enumerate() {
                            if !is_set(i) {
                                *v = opposite;
                            }
                        }
                    }
                }
                CyclerField::Material { .. } => {}
            }
        }
        fields
    }

    /// A shape key's default value (task 075): the weight it has when the avatar loads, 0 when not set. `mesh` is
    /// the model's mesh (a clone's source).
    pub fn key_default(&self, mesh: &str, key: &str) -> f32 {
        self.shape_keys
            .iter()
            .find(|s| s.mesh == mesh && s.key == key)
            .map_or(0.0, |s| s.default_value)
    }
}

/// The mesh a toggle action is on.
pub fn action_mesh(a: &ToggleAction) -> &str {
    match a {
        ToggleAction::Mesh { mesh, .. }
        | ToggleAction::ShapeKey { mesh, .. }
        | ToggleAction::Material { mesh, .. } => mesh,
    }
}

/// Warning codes (and prefixes, ending in `-`) that only matter for Unity: the Unity project reader and its
/// notices, the Unity import settings (humanoid rig), the UV discard layer of the Unity FBX, and what the default
/// rules say about the Avatar Descriptor's view position. The notes on visemes, eyelids and eye bones are about
/// both platforms (Resonite uses them for lip sync, blinking and eye look, task 039).
pub const UNITY_WARNINGS: &[&str] = &[
    "warn-unity-",
    crate::derive::WARN_NO_UNITY_PROJECT,
    "warn-humanoid-",
    "warn-model-no-armature",
    "warn-uv-discard-",
    crate::model::export::WARN_UV_DISCARD,
    crate::rules::codes::VIEW_FROM_HEAD,
    crate::rules::codes::NO_VIEW_POSITION,
];

/// Warning codes (and prefixes) that only matter for Resonite: the Resonite writer's (`resonite::codes`).
pub const RESONITE_WARNINGS: &[&str] = &["warn-resonite-"];

/// The platform a warning only matters for, by its code ([`UNITY_WARNINGS`], [`RESONITE_WARNINGS`]); `None` for
/// one about both or about the inputs in general. No subject is platform-specific (meshes, materials, shape keys,
/// bones and textures are used by both), so the code decides.
pub fn warning_platform(warning: &Warning) -> Option<Platform> {
    let matches = |codes: &[&str]| {
        codes.iter().any(|c| {
            if c.ends_with('-') {
                warning.code.starts_with(c)
            } else {
                warning.code == *c
            }
        })
    };
    if matches(UNITY_WARNINGS) {
        Some(Platform::Unity)
    } else if matches(RESONITE_WARNINGS) {
        Some(Platform::Resonite)
    } else {
        None
    }
}

impl Targets {
    /// Whether a warning is shown: not when it only matters for a platform that is not a target.
    pub fn shows_warning(self, warning: &Warning) -> bool {
        warning_platform(warning).is_none_or(|p| self.has(p))
    }
}

mod simulation;
mod takeovers;
pub use simulation::{ItemState, Simulation, State};
pub use takeovers::Take;

#[cfg(test)]
mod tests;
