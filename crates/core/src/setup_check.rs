//! What is wrong with the setup as it is now, told without a build (task 160, doc/config/toggles.md, actions on what the
//! model doesn't have): the actions of toggles, sliders, cyclers and takeovers that do nothing ([`toggle_problems`]), and
//! which warnings of the last build are still true after edits ([`still_true`]).
//!
//! Pure functions over the config and the derived data; nothing is stored.

use crate::config::{
    AvatarConfig, ColliderShape, CyclerAction, Platform, ShapeKeyPurpose, TakeTarget, Toggle,
    ToggleAction,
};
use crate::derived::{DerivedData, Mesh, ModelData, Severity, Subject, Warning};
use crate::model::{decimate, uv_discard};
use crate::resonite::{assets, codes as resonite, toggles as writer};
use crate::targets::{ToggleRef, action_mesh};

/// Fluent keys of the live checks (`locales/en/setup_check.ftl`). Args of all: `toggle` (the entry's label), `kind`
/// (`toggle` / `cycler` / `takeover` / `slider`), `rest` (`works`: other actions of it do something, `none`), `mesh`.
pub mod codes {
    /// An action on a mesh the model doesn't have.
    pub const MESH_MISSING: &str = "warn-toggle-mesh-missing";
    /// An action on a shape key its mesh doesn't have. Args also: `key`.
    pub const KEY_MISSING: &str = "warn-toggle-key-missing";
    /// A swap of a material slot the mesh doesn't have, or to a material the model doesn't have. Args also: `slot`,
    /// `material`.
    pub const MATERIAL_MISSING: &str = "warn-toggle-material-missing";

    pub const ALL: &[&str] = &[MESH_MISSING, KEY_MISSING, MATERIAL_MISSING];
}

/// An entry of the menu, by its place in the config.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Entry {
    /// In `toggles` (a cycler or takeover too).
    Toggle(usize),
    /// The slider of a shape key, in `shapeKeys`.
    Slider(usize),
}

/// An action of an [`Entry`], by its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionAt {
    /// Of a toggle.
    Action(usize),
    /// Of a cycler: the option, the action in it.
    Option(usize, usize),
    /// A takeover's target.
    Take(usize),
    /// A slider's shape key.
    Slider,
}

/// An action that does nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub entry: Entry,
    pub action: ActionAt,
    pub warning: Warning,
}

/// Where an action stands.
enum Finding {
    Works,
    /// Nothing picked yet, or its mesh is Off: it does nothing, on purpose.
    Quiet,
    /// The warning's code, its own args and its subject.
    Missing(&'static str, Vec<(&'static str, String)>, Option<Subject>),
}

/// The mesh of the model behind a mesh or mesh copy.
fn source<'a>(config: &AvatarConfig, model: &'a ModelData, mesh: &str) -> Option<&'a Mesh> {
    let find = |name: &str| model.meshes.iter().find(|m| m.name == name);
    find(mesh).or_else(|| {
        let copy = config.clones.iter().find(|c| c.name == mesh)?;
        find(&copy.source)
    })
}

fn find(config: &AvatarConfig, model: &ModelData, action: &CyclerAction) -> Finding {
    let mesh = action.mesh();
    if mesh.is_empty() || config.mesh_excluded(mesh) {
        return Finding::Quiet;
    }
    let Some(found) = source(config, model, mesh) else {
        let subject = Subject::Mesh {
            name: mesh.to_owned(),
        };
        return Finding::Missing(codes::MESH_MISSING, Vec::new(), Some(subject));
    };
    match action {
        CyclerAction::Mesh { .. } => Finding::Works,
        CyclerAction::ShapeKey { key, .. } if key.is_empty() => Finding::Quiet,
        CyclerAction::ShapeKey { key, .. } => {
            if found
                .shape_keys
                .iter()
                .any(|k| k.name == *key && !k.separator)
            {
                return Finding::Works;
            }
            let subject = Subject::ShapeKey {
                mesh: mesh.to_owned(),
                key: key.clone(),
            };
            Finding::Missing(
                codes::KEY_MISSING,
                vec![("key", key.clone())],
                Some(subject),
            )
        }
        CyclerAction::Material { material, .. } if material.is_empty() => Finding::Quiet,
        CyclerAction::Material { slot, material, .. } => {
            if (*slot as usize) < found.material_slots.len()
                && model.materials.iter().any(|m| m.name == *material)
            {
                return Finding::Works;
            }
            Finding::Missing(
                codes::MATERIAL_MISSING,
                vec![("slot", slot.to_string()), ("material", material.clone())],
                Some(Subject::Mesh {
                    name: mesh.to_owned(),
                }),
            )
        }
    }
}

/// A toggle's action as a cycler's: what it acts on is the same.
fn as_cycler_action(a: &ToggleAction) -> CyclerAction {
    let mesh = action_mesh(a).to_owned();
    match a {
        ToggleAction::Mesh { on, .. } => CyclerAction::Mesh { mesh, shown: *on },
        ToggleAction::ShapeKey { key, on_value, .. } => CyclerAction::ShapeKey {
            mesh,
            key: key.clone(),
            value: *on_value,
        },
        ToggleAction::Material { slot, material, .. } => CyclerAction::Material {
            mesh,
            slot: *slot,
            material: material.clone(),
        },
    }
}

/// The places and findings of a toggle's, cycler's or takeover's actions.
fn findings(config: &AvatarConfig, model: &ModelData, t: &Toggle) -> Vec<(ActionAt, Finding)> {
    let find = |a: &CyclerAction| find(config, model, a);
    if let Some(takeover) = &t.takeover {
        let take = |x: &TakeTarget| match x {
            TakeTarget::Group { group: name, .. } | TakeTarget::Toggle { toggle: name, .. } => {
                if name.is_empty() {
                    Finding::Quiet
                } else {
                    Finding::Works
                }
            }
            _ => x.action().map_or(Finding::Quiet, |a| find(&a)),
        };
        let takes = takeover.takes.iter().enumerate();
        return takes.map(|(i, x)| (ActionAt::Take(i), take(x))).collect();
    }
    if t.is_cycler() {
        let options = t.options.iter().enumerate();
        return options
            .flat_map(|(o, option)| {
                let actions = option.actions.iter().enumerate();
                actions.map(move |(i, a)| (ActionAt::Option(o, i), a))
            })
            .map(|(at, a)| (at, find(a)))
            .collect();
    }
    let actions = t.actions.iter().enumerate();
    actions
        .map(|(i, a)| (ActionAt::Action(i), find(&as_cycler_action(a))))
        .collect()
}

/// Every entry of the menu: `toggles`, then the sliders of `shapeKeys`.
fn entries(config: &AvatarConfig) -> impl Iterator<Item = (Entry, ToggleRef<'_>)> {
    let toggles = config.toggles.iter().enumerate();
    let sliders = config.shape_keys.iter().enumerate().filter_map(|(i, s)| {
        let ShapeKeyPurpose::Slider(slider) = &s.purpose else {
            return None;
        };
        let slider = ToggleRef::Slider {
            mesh: &s.mesh,
            key: &s.key,
            slider,
        };
        Some((Entry::Slider(i), slider))
    });
    toggles
        .map(|(i, t)| (Entry::Toggle(i), ToggleRef::of(t)))
        .chain(sliders)
}

/// The entry a warning's `toggle` names.
pub fn entry_named(config: &AvatarConfig, label: &str) -> Option<Entry> {
    entries(config)
        .find(|(_, t)| writer::toggle_label(t) == label)
        .map(|(entry, _)| entry)
}

/// The actions of toggles, cyclers, takeovers and sliders on a mesh, shape key, material slot or material the model
/// doesn't have, in config order (`toggles`, then `shapeKeys`). Not among them:
/// - an entry that no target of the project is made for
/// - an action on a mesh (or copy of one) that is Off: switched off on purpose, the setup says so itself
/// - an action whose mesh, key or material is not picked yet
/// - a mesh that only variants remove: the Base has it
pub fn toggle_problems(config: &AvatarConfig, model: &ModelData) -> Vec<Problem> {
    let mut out = Vec::new();
    for (entry, t) in entries(config) {
        let kind = match t {
            ToggleRef::Toggle(_) => "toggle",
            ToggleRef::Cycler(_) => "cycler",
            ToggleRef::Takeover(_) => "takeover",
            ToggleRef::Slider { .. } => "slider",
        };
        if !Platform::ALL.into_iter().any(|p| config.builds(t, p)) {
            continue;
        }
        let found = match t {
            ToggleRef::Slider { mesh, key, .. } => {
                let action = CyclerAction::ShapeKey {
                    mesh: mesh.to_owned(),
                    key: key.to_owned(),
                    value: 1.0,
                };
                vec![(ActionAt::Slider, find(config, model, &action))]
            }
            ToggleRef::Toggle(t) | ToggleRef::Cycler(t) | ToggleRef::Takeover(t) => {
                findings(config, model, t)
            }
        };
        let works = found.iter().any(|(_, f)| matches!(f, Finding::Works));
        let label = writer::toggle_label(&t);
        for (action, f) in found {
            let Finding::Missing(code, args, subject) = f else {
                continue;
            };
            let mesh = match &subject {
                Some(Subject::Mesh { name }) | Some(Subject::ShapeKey { mesh: name, .. }) => {
                    name.clone()
                }
                _ => String::new(),
            };
            let common = [
                ("toggle", label.clone()),
                ("kind", kind.to_owned()),
                ("rest", if works { "works" } else { "none" }.to_owned()),
                ("mesh", mesh),
            ];
            let args = common.into_iter().chain(args);
            out.push(Problem {
                entry,
                action,
                warning: Warning {
                    severity: Severity::Warning,
                    code: code.to_owned(),
                    args: args.map(|(k, v)| (k.to_owned(), v)).collect(),
                    subject,
                },
            });
        }
    }
    out
}

/// The warnings of the last build that the setup, edited since, still gives. Those [`toggle_problems`] gives live are
/// never among them. Of two toggles driving the same thing the warning is made again, so it has their names of now.
/// What can only be told by building (an unreadable texture, the rig, what Blender counted) stays until the next
/// build.
pub fn still_true(config: &AvatarConfig, derived: &DerivedData, build: &[Warning]) -> Vec<Warning> {
    let twice = |w: &Warning| w.code == resonite::DRIVEN_TWICE;
    let mut out: Vec<Warning> = build
        .iter()
        .filter(|w| !twice(w) && holds(config, derived, w))
        .cloned()
        .collect();
    if build.iter().any(twice) {
        let same = |a: &Warning, b: &Warning| {
            ["mesh", "target", "kind"]
                .iter()
                .all(|k| a.args.get(*k) == b.args.get(*k))
        };
        for w in driven_twice(config, derived) {
            if build.iter().any(|b| twice(b) && same(b, &w)) && !out.contains(&w) {
                out.push(w);
            }
        }
    }
    out
}

/// What the Resonite writer says about things driven twice, in the Base and every variant built for it.
fn driven_twice(config: &AvatarConfig, derived: &DerivedData) -> Vec<Warning> {
    let variants = config.variants_for(Platform::Resonite).map(Some);
    std::iter::once(None)
        .chain(variants)
        .flat_map(|v| {
            let meshes = writer::DerivedMeshes::new(config, derived, v);
            writer::resolve(config, derived, v, &meshes).1
        })
        .filter(|w| w.code == resonite::DRIVEN_TWICE)
        .collect()
}

fn holds(config: &AvatarConfig, derived: &DerivedData, w: &Warning) -> bool {
    let Some(model) = &derived.model else {
        return true;
    };
    let arg = |name: &str| w.args.get(name).map(String::as_str);
    let chains = || config.built_chains(derived).into_iter();
    let collider = |name: &str| config.physbones.colliders.iter().find(|c| c.name == name);
    match w.code.as_str() {
        resonite::KEY_MISSING | resonite::MATERIAL_SWAP => false,
        resonite::ASSET_SLOT => {
            let kind = assets::Kind::ALL
                .into_iter()
                .find(|k| arg("target") == Some(k.key()));
            let bones = model.armature.as_ref().map_or(&[][..], |a| &a.bones);
            kind.is_none_or(|k| {
                let pick = k.pick(&config.resonite.assets);
                assets::problem(k, pick, |b| bones.iter().any(|x| x.name == b)).is_some()
            })
        }
        resonite::BONE_MISSING => arg("bone").is_none_or(|b| {
            let known = model
                .armature
                .as_ref()
                .is_some_and(|a| a.bones.iter().any(|x| x.name == b));
            !known
                && (chains().any(|c| c.root_bone == b)
                    || config.physbones.colliders.iter().any(|c| c.bone == b))
        }),
        resonite::CHAIN_EMPTY => arg("bone").is_none_or(|b| chains().any(|c| c.root_bone == b)),
        resonite::COLLIDER_MISSING => arg("collider").is_none_or(|name| {
            collider(name).is_none() && chains().any(|c| c.colliders.iter().any(|x| x == name))
        }),
        resonite::COLLIDER_PLANE => arg("collider").is_none_or(|name| {
            collider(name).is_some_and(|c| {
                matches!(c.shape, ColliderShape::Plane) && c.spheres_used().is_none()
            }) && chains().any(|c| c.colliders.iter().any(|x| x == name))
        }),
        // told from the setup alone: asked again
        code if decimate::WARNING_CODES.contains(&code) => {
            decimate::plan(model, config).1.contains(w)
        }
        uv_discard::WARN_TOO_MANY
        | uv_discard::WARN_KEY_MISSING
        | uv_discard::WARN_UV_CHANNEL
        | uv_discard::WARN_NO_UV => uv_discard::plan(model, config).1.contains(w),
        // a key that moves nothing, or no face completely (which Blender told): while it is still to hide faces
        uv_discard::WARN_EMPTY => {
            let (plans, warnings) = uv_discard::plan(model, config);
            let planned = |mesh: &str, key: &str| {
                plans
                    .iter()
                    .any(|p| p.mesh == mesh && p.tiles.iter().any(|t| t.key == key))
            };
            warnings.contains(w)
                || match &w.subject {
                    Some(Subject::ShapeKey { mesh, key }) => planned(mesh, key),
                    _ => true,
                }
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests;
