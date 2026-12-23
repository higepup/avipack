//! The names of the model that settings are stored under (task 061): meshes, materials and bones. A read can
//! change a merged name (an additional model's clash rename, doc/generation.md); [`AvatarConfig::rename`] moves
//! every setting from the old name to the new one, [`AvatarConfig::names`] lists the names settings use.

use std::collections::{BTreeMap, BTreeSet};

use super::{AvatarConfig, CyclerAction, TakeTarget, ToggleAction};

/// What kind of thing a name is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NameKind {
    Mesh,
    Material,
    Bone,
}

impl NameKind {
    pub const ALL: [Self; 3] = [Self::Mesh, Self::Material, Self::Bone];

    /// The word used in message arguments (`mesh`, `material`, `bone`).
    pub fn word(self) -> &'static str {
        match self {
            Self::Mesh => "mesh",
            Self::Material => "material",
            Self::Bone => "bone",
        }
    }
}

fn rename_key<V>(map: &mut BTreeMap<String, V>, from: &str, to: &str) -> bool {
    match map.remove(from) {
        Some(v) => {
            map.insert(to.to_owned(), v);
            true
        }
        None => false,
    }
}

fn rename_in(name: &mut String, from: &str, to: &str) -> bool {
    if name == from {
        *name = to.to_owned();
        true
    } else {
        false
    }
}

impl AvatarConfig {
    /// Every name of `kind` a setting is stored under. Mesh names include those a variant removes and those first
    /// person is set for (both may also be copies, whose own names are not the model's).
    pub fn names(&self, kind: NameKind) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let actions = self.toggles.iter().flat_map(|t| &t.actions);
        let option_actions = self
            .toggles
            .iter()
            .flat_map(|t| &t.options)
            .flat_map(|o| &o.actions);
        let take_targets = self
            .toggles
            .iter()
            .filter_map(|t| t.takeover.as_ref())
            .flat_map(|t| &t.takes);
        match kind {
            NameKind::Mesh => {
                let copies: BTreeSet<&str> = self.clones.iter().map(|c| c.name.as_str()).collect();
                out.extend(self.excluded_meshes.iter().cloned());
                out.extend(self.shape_keys.iter().map(|k| k.mesh.clone()));
                for a in actions {
                    match a {
                        ToggleAction::Mesh { mesh, .. }
                        | ToggleAction::ShapeKey { mesh, .. }
                        | ToggleAction::Material { mesh, .. } => out.insert(mesh.clone()),
                    };
                }
                out.extend(option_actions.map(|a| a.mesh().to_owned()));
                out.extend(take_targets.filter_map(|a| a.mesh()).map(str::to_owned));
                out.extend(self.decimation.keys().cloned());
                out.extend(self.clones.iter().map(|c| c.source.clone()));
                out.extend(
                    self.variants
                        .iter()
                        .flat_map(|v| &v.removed)
                        .filter(|n| !copies.contains(n.as_str()))
                        .cloned(),
                );
                out.extend(
                    self.resonite
                        .first_person
                        .keys()
                        .filter(|n| !copies.contains(n.as_str()))
                        .cloned(),
                );
            }
            NameKind::Material => {
                for a in actions {
                    if let ToggleAction::Material { material, .. } = a {
                        out.insert(material.clone());
                    }
                }
                for a in option_actions {
                    if let CyclerAction::Material { material, .. } = a {
                        out.insert(material.clone());
                    }
                }
                for a in take_targets {
                    if let TakeTarget::Material { material, .. } = a {
                        out.insert(material.clone());
                    }
                }
                out.extend(self.textures.assignments.keys().cloned());
                out.extend(self.resonite.material_shaders.keys().cloned());
            }
            NameKind::Bone => {
                for c in &self.physbones.chains {
                    out.insert(c.root_bone.clone());
                    out.extend(c.ignored_bones.iter().cloned());
                }
                out.extend(self.physbones.colliders.iter().map(|c| c.bone.clone()));
            }
        }
        out.remove("");
        out
    }

    /// Moves every setting stored under the `kind` name `from` to `to`. True when one moved.
    pub fn rename(&mut self, kind: NameKind, from: &str, to: &str) -> bool {
        let mut moved = false;
        let mut take_targets: Vec<&mut TakeTarget> = Vec::new();
        let (actions, option_actions): (Vec<_>, Vec<_>) = self
            .toggles
            .iter_mut()
            .map(|t| {
                if let Some(x) = &mut t.takeover {
                    take_targets.extend(x.takes.iter_mut());
                }
                (&mut t.actions, &mut t.options)
            })
            .unzip();
        let actions = actions.into_iter().flatten();
        let option_actions = option_actions
            .into_iter()
            .flatten()
            .flat_map(|o| &mut o.actions);
        match kind {
            NameKind::Mesh => {
                for p in &mut self.list_order.menu {
                    if let super::MenuPlace::Slider { mesh, .. } = p {
                        rename_in(mesh, from, to);
                    }
                }
                for m in &mut self.excluded_meshes {
                    moved |= rename_in(m, from, to);
                }
                for k in &mut self.shape_keys {
                    moved |= rename_in(&mut k.mesh, from, to);
                }
                for a in actions {
                    match a {
                        ToggleAction::Mesh { mesh, .. }
                        | ToggleAction::ShapeKey { mesh, .. }
                        | ToggleAction::Material { mesh, .. } => moved |= rename_in(mesh, from, to),
                    }
                }
                for a in option_actions {
                    match a {
                        CyclerAction::Mesh { mesh, .. }
                        | CyclerAction::ShapeKey { mesh, .. }
                        | CyclerAction::Material { mesh, .. } => moved |= rename_in(mesh, from, to),
                    }
                }
                for a in take_targets {
                    match a {
                        TakeTarget::Mesh { mesh, .. }
                        | TakeTarget::ShapeKey { mesh, .. }
                        | TakeTarget::Material { mesh, .. } => moved |= rename_in(mesh, from, to),
                        TakeTarget::Group { .. } | TakeTarget::Toggle { .. } => {}
                    }
                }
                moved |= rename_key(&mut self.decimation, from, to);
                for c in &mut self.clones {
                    moved |= rename_in(&mut c.source, from, to);
                }
                for v in &mut self.variants {
                    if v.removed.remove(from) {
                        v.removed.insert(to.to_owned());
                        moved = true;
                    }
                }
                moved |= rename_key(&mut self.resonite.first_person, from, to);
            }
            NameKind::Material => {
                for a in actions {
                    if let ToggleAction::Material { material, .. } = a {
                        moved |= rename_in(material, from, to);
                    }
                }
                for a in option_actions {
                    if let CyclerAction::Material { material, .. } = a {
                        moved |= rename_in(material, from, to);
                    }
                }
                for a in take_targets {
                    if let TakeTarget::Material { material, .. } = a {
                        moved |= rename_in(material, from, to);
                    }
                }
                moved |= rename_key(&mut self.textures.assignments, from, to);
                moved |= rename_key(&mut self.resonite.material_shaders, from, to);
            }
            NameKind::Bone => {
                for c in &mut self.physbones.chains {
                    moved |= rename_in(&mut c.root_bone, from, to);
                    for b in &mut c.ignored_bones {
                        moved |= rename_in(b, from, to);
                    }
                }
                for c in &mut self.physbones.colliders {
                    moved |= rename_in(&mut c.bone, from, to);
                }
            }
        }
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn config() -> AvatarConfig {
        serde_json::from_value(json!({
            "excludedMeshes": ["Skirt_Dress"],
            "shapeKeys": [{"mesh": "Skirt_Dress", "key": "Short", "purpose": {"type": "ignored"}}],
            "toggles": [{"label": "Dress", "actions": [
                {"type": "mesh", "mesh": "Skirt_Dress", "on": true},
                {"type": "material", "mesh": "Body", "slot": 0, "material": "Cloth_Dress"}
            ]}],
            "decimation": {"Skirt_Dress": {"ratio": 0.5}},
            "clones": [{"name": "Skirt light", "source": "Skirt_Dress"}],
            "variants": [{"name": "Light", "removed": ["Skirt_Dress", "Skirt light"]}],
            "textures": {"assignments": {"Cloth_Dress": {}}},
            "physbones": {
                "chains": [{"rootBone": "Skirt_Dress", "ignoredBones": ["SkirtEnd_Dress"]}],
                "colliders": [{"name": "Leg", "bone": "Leg_Dress", "shape": {"type": "plane"}}]
            }
        }))
        .unwrap()
    }

    #[test]
    fn names_lists_every_setting_by_kind() {
        let c = config();
        assert_eq!(
            c.names(NameKind::Mesh),
            ["Body".to_owned(), "Skirt_Dress".to_owned()].into()
        );
        assert_eq!(
            c.names(NameKind::Material),
            ["Cloth_Dress".to_owned()].into()
        );
        assert_eq!(
            c.names(NameKind::Bone),
            ["Leg_Dress", "SkirtEnd_Dress", "Skirt_Dress"]
                .map(String::from)
                .into()
        );
    }

    #[test]
    fn rename_moves_every_setting_of_its_kind_only() {
        let mut c = config();
        assert!(c.rename(NameKind::Mesh, "Skirt_Dress", "Skirt"));
        assert_eq!(c.excluded_meshes, ["Skirt"]);
        assert_eq!(c.shape_keys[0].mesh, "Skirt");
        assert!(
            matches!(&c.toggles[0].actions[0], ToggleAction::Mesh { mesh, .. } if mesh == "Skirt")
        );
        assert!(c.decimation.contains_key("Skirt"));
        assert_eq!(c.clones[0].source, "Skirt");
        assert!(c.variants[0].removed.contains("Skirt"));
        assert!(c.variants[0].removed.contains("Skirt light"));
        // the bone with the same name is another thing
        assert_eq!(c.physbones.chains[0].root_bone, "Skirt_Dress");

        assert!(c.rename(NameKind::Bone, "Skirt_Dress", "Skirt"));
        assert_eq!(c.physbones.chains[0].root_bone, "Skirt");
        assert!(c.rename(NameKind::Material, "Cloth_Dress", "Cloth"));
        assert!(c.textures.assignments.contains_key("Cloth"));
        assert!(
            matches!(&c.toggles[0].actions[1], ToggleAction::Material { material, .. } if material == "Cloth")
        );
        assert!(!c.rename(NameKind::Material, "Nothing", "Else"));
    }
}
