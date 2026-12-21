//! "Add toggle" in the right-click menu of a mesh's row (Meshes & variants) and a shape key's row (Shape keys),
//! task 095: a toggle that switches the mesh on / off or moves the key between its two values, already set up.
//! Labelled after the mesh or key as a toggle is named after its action (task 047), in the top menu, saved, both
//! platforms, starting as the mesh or key does now. Not made twice: a toggle that does nothing but that already
//! greys the row out.

use avipack_core::config::{
    AvatarConfig, CyclerAction, ShapeKeyPurpose, Toggle, ToggleAction, key_toggles,
};

use super::{Ctx, list_edit, menu_tree, unique_name, variants};
use crate::widgets::Icon;

/// What "Add toggle" makes a toggle for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Mesh(String),
    ShapeKey { mesh: String, key: String },
}

impl Target {
    /// The name the menu says the toggle is for.
    fn name(&self) -> &str {
        match self {
            Target::Mesh(m) => m,
            Target::ShapeKey { key, .. } => key,
        }
    }
}

/// The toggle that does nothing but switch `mesh` on / off (one mesh action, not a cycler), if there is one.
fn mesh_toggle(config: &AvatarConfig, mesh: &str) -> Option<usize> {
    config.toggles.iter().position(|t| {
        t.is_plain()
            && matches!(t.actions.as_slice(), [ToggleAction::Mesh { mesh: m, .. }] if m == mesh)
    })
}

/// The toggles that show or hide `mesh` (a mesh action on it, or a cycler with an option that does), in the
/// config's order: what the toggle icon after a mesh's name opens (task 096). Not those the Toggles page hides
/// because every mesh they act on is Off (task 072).
pub(super) fn toggles_of_mesh(config: &AvatarConfig, mesh: &str) -> Vec<usize> {
    config
        .toggles
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            t.actions
                .iter()
                .any(|a| matches!(a, ToggleAction::Mesh { mesh: m, .. } if m == mesh))
                || t.options.iter().any(|o| {
                    o.actions
                        .iter()
                        .any(|a| matches!(a, CyclerAction::Mesh { mesh: m, .. } if m == mesh))
                })
        })
        .map(|(i, _)| i)
        .filter(|&i| !menu_tree::item_off(config, menu_tree::Item::Toggle(i)))
        .collect()
}

/// The toggle that does nothing but what "Add toggle" would make for `target`, if there is one.
pub(super) fn existing(config: &AvatarConfig, target: &Target) -> Option<usize> {
    match target {
        Target::Mesh(mesh) => mesh_toggle(config, mesh),
        Target::ShapeKey { mesh, key } => config
            .toggles
            .iter()
            .position(|t| t.only_moves_key(mesh, key)),
    }
}

/// A toggle showing `mesh` while on, starting on, in the top menu: labelled after the mesh, numbered when another
/// toggle has that label (as a "Show / hide mesh" pick names a toggle, task 047). Also what Hidden makes for a mesh
/// no toggle acts on (task 082).
pub(super) fn new_mesh_toggle(config: &AvatarConfig, mesh: &str) -> Toggle {
    Toggle {
        label: unique_name(mesh, |n| config.toggles.iter().any(|t| t.label == n)),
        menu: String::new(),
        default_on: true,
        exclusive_group: String::new(),
        saved: true,
        unity: true,
        resonite: true,
        actions: vec![ToggleAction::Mesh {
            mesh: mesh.to_owned(),
            on: true,
        }],
        options: Vec::new(),
        start_option: 0,
        takeover: None,
    }
}

/// Makes the toggle for `target` unless one exists ([`existing`]). Returns the index of the toggle made.
///
/// A mesh's toggle starts as the mesh does now: on while it is shown at start, off while other toggles hide it, in
/// the Base and in each variant (a variant that starts it otherwise gets a start state of its own). A key's toggle
/// has the values its name gives (`Jacket_off`: 1 while off, 0 while on) and starts in the state whose value is
/// nearer the key's default value; the key gets the purpose Toggle (a slider, viseme, ... on it is replaced).
pub(super) fn add(config: &mut AvatarConfig, target: &Target) -> Option<usize> {
    if existing(config, target).is_some() {
        return None;
    }
    match target {
        Target::Mesh(mesh) => {
            let base = variants::starts_hidden(config, mesh, None);
            let per_variant: Vec<bool> = (0..config.variants.len())
                .map(|v| variants::starts_hidden(config, mesh, Some(v)))
                .collect();
            let mut t = new_mesh_toggle(config, mesh);
            t.default_on = !base;
            let label = t.label.clone();
            config.toggles.push(t);
            for (v, hidden) in per_variant.into_iter().enumerate() {
                if hidden != base {
                    config.variants[v]
                        .toggle_defaults
                        .insert(label.clone(), !hidden);
                }
            }
        }
        Target::ShapeKey { mesh, key } => {
            let value = config
                .shape_keys
                .iter()
                .find(|k| k.mesh == *mesh && k.key == *key)
                .map_or(0.0, |k| k.default_value);
            config.set_purpose(mesh, key, ShapeKeyPurpose::Toggle);
            let mut t = key_toggles::new_toggle(mesh, key, None, &config.toggles);
            if let [
                ToggleAction::ShapeKey {
                    off_value,
                    on_value,
                    ..
                },
            ] = t.actions.as_slice()
            {
                t.default_on = (on_value - value).abs() < (off_value - value).abs();
            }
            config.toggles.push(t);
        }
    }
    Some(config.toggles.len() - 1)
}

/// The "Add toggle" row of a right-click menu: greyed, saying which toggle, when one exists. Returns whether it was
/// picked.
pub(super) fn menu_row(
    menu: &mut list_edit::Menu<'_>,
    c: &Ctx,
    config: &AvatarConfig,
    target: &Target,
) -> bool {
    let exists = existing(config, target).map(|i| {
        c.tr_args(
            "config-cmd-add-toggle-exists",
            &[
                ("name", target.name().to_owned()),
                ("toggle", config.toggles[i].label.clone()),
            ],
        )
    });
    menu.command(
        Icon::AddToggle,
        &c.tr("config-cmd-add-toggle"),
        "",
        exists.as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use avipack_core::config::ShapeKeyConfig;

    fn mesh(name: &str) -> Target {
        Target::Mesh(name.into())
    }

    fn key(mesh: &str, key: &str) -> Target {
        Target::ShapeKey {
            mesh: mesh.into(),
            key: key.into(),
        }
    }

    #[test]
    fn a_mesh_toggle_is_named_after_the_mesh_and_made_once() {
        let mut c = AvatarConfig::default();
        let i = add(&mut c, &mesh("Hat")).unwrap();
        let t = &c.toggles[i];
        assert_eq!(t.label, "Hat");
        assert_eq!(t.menu, "");
        assert!(t.default_on && t.saved && t.unity && t.resonite);
        assert_eq!(
            t.actions,
            vec![ToggleAction::Mesh {
                mesh: "Hat".into(),
                on: true
            }]
        );
        assert_eq!(existing(&c, &mesh("Hat")), Some(i));
        assert_eq!(add(&mut c, &mesh("Hat")), None);
        assert_eq!(c.toggles.len(), 1);
    }

    #[test]
    fn a_taken_label_is_numbered_and_a_toggle_doing_more_is_no_duplicate() {
        let mut c = AvatarConfig::default();
        let mut outfit = new_mesh_toggle(&c, "Hat");
        outfit.actions.push(ToggleAction::Mesh {
            mesh: "Coat".into(),
            on: true,
        });
        c.toggles.push(outfit);
        assert_eq!(existing(&c, &mesh("Hat")), None);
        let i = add(&mut c, &mesh("Hat")).unwrap();
        assert_eq!(c.toggles[i].label, "Hat 2");
    }

    #[test]
    fn a_mesh_toggle_starts_as_the_mesh_does_in_the_base_and_each_variant() {
        let mut c = AvatarConfig::default();
        c.variants.push(variants::new_variant(&c, "Light".into()));
        // another toggle hides the hat at start in the Base, the variant shows it
        let mut outfit = new_mesh_toggle(&c, "Hat");
        outfit.label = "Outfit".into();
        outfit.default_on = false;
        outfit.actions.push(ToggleAction::Mesh {
            mesh: "Coat".into(),
            on: true,
        });
        c.toggles.push(outfit);
        c.variants[0].toggle_defaults.insert("Outfit".into(), true);
        let i = add(&mut c, &mesh("Hat")).unwrap();
        assert!(!c.toggles[i].default_on);
        assert_eq!(c.variants[0].toggle_defaults.get("Hat"), Some(&true));
        assert!(variants::starts_hidden(&c, "Hat", None));
        assert!(!variants::starts_hidden(&c, "Hat", Some(0)));
    }

    #[test]
    fn the_toggles_of_a_mesh_are_those_showing_or_hiding_it_cyclers_too() {
        use avipack_core::config::CyclerOption;
        let mut c = AvatarConfig::default();
        c.toggles.push(new_mesh_toggle(&c, "Hat"));
        c.toggles.push(new_mesh_toggle(&c, "Coat"));
        let mut cycler = new_mesh_toggle(&c, "Looks");
        cycler.actions.clear();
        cycler.options = vec![CyclerOption {
            name: "Hatless".into(),
            actions: vec![CyclerAction::Mesh {
                mesh: "Hat".into(),
                shown: false,
            }],
        }];
        c.toggles.push(cycler);
        assert_eq!(toggles_of_mesh(&c, "Hat"), vec![0, 2]);
        assert_eq!(toggles_of_mesh(&c, "Coat"), vec![1]);
        assert!(toggles_of_mesh(&c, "Body").is_empty());
    }

    #[test]
    fn a_key_toggle_takes_the_purpose_and_its_values_from_the_name() {
        let mut c = AvatarConfig::default();
        c.shape_keys.push(ShapeKeyConfig {
            bake: false,
            mesh: "Body".into(),
            key: "Jacket_off".into(),
            purpose: ShapeKeyPurpose::Slider(Default::default()),
            default_value: 0.0,
        });
        let i = add(&mut c, &key("Body", "Jacket_off")).unwrap();
        let t = &c.toggles[i];
        assert_eq!(t.label, "Jacket");
        assert_eq!(t.menu, "");
        // 1 while off, 0 while on: it starts on, the key at 0 as now
        assert!(t.default_on);
        assert_eq!(c.shape_keys[0].purpose, ShapeKeyPurpose::Toggle);
        assert_eq!(add(&mut c, &key("Body", "Jacket_off")), None);
    }

    #[test]
    fn a_key_toggle_starts_nearest_the_key_default_value() {
        let mut c = AvatarConfig::default();
        let i = add(&mut c, &key("Body", "Smile")).unwrap();
        assert!(!c.toggles[i].default_on);
        assert_eq!(c.shape_keys.len(), 1);
        let mut c = AvatarConfig::default();
        c.set_purpose("Body", "Smile", ShapeKeyPurpose::Unassigned);
        c.shape_keys[0].default_value = 0.8;
        let i = add(&mut c, &key("Body", "Smile")).unwrap();
        assert!(c.toggles[i].default_on);
    }
}
