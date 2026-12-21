//! What belongs only to meshes that are Off in Meshes & variants (`excludedMeshes`, task 072, doc/config/targets_variants.md,
//! excluded meshes). Turning a mesh off keeps every setting made for it: its shape keys, the toggles and sliders
//! that only act on it, the materials only it uses and the PhysBone chains that only move it stay in `avatar.json`.
//! The editors hide them and the outputs leave them out; turning the mesh on again shows them as they were.

use std::collections::BTreeSet;

use super::{AvatarConfig, CyclerAction, PhysBoneChain, TakeTarget, ToggleAction};
use crate::derived::{DerivedData, ModelData, Subject, Warning};
use crate::targets::{ToggleRef, action_mesh};

impl AvatarConfig {
    /// Whether a mesh or a mesh copy is Off: excluded itself, or a copy of an excluded mesh (a copy is made from
    /// its source in the export, so it is gone with it).
    pub fn mesh_excluded(&self, mesh: &str) -> bool {
        let excluded = |m: &str| self.excluded_meshes.iter().any(|e| e == m);
        excluded(mesh)
            || self
                .clones
                .iter()
                .any(|c| c.name == mesh && excluded(&c.source))
    }

    /// Whether a toggle or slider only acts on meshes that are Off. A toggle without actions is not: it belongs to
    /// no mesh yet.
    pub fn toggle_excluded(&self, toggle: ToggleRef<'_>) -> bool {
        match toggle {
            ToggleRef::Toggle(t) => {
                !t.actions.is_empty()
                    && t.actions.iter().all(|a| self.mesh_excluded(action_mesh(a)))
            }
            ToggleRef::Cycler(t) => {
                let mut actions = t.options.iter().flat_map(|o| &o.actions).peekable();
                actions.peek().is_some() && actions.all(|a| self.mesh_excluded(a.mesh()))
            }
            ToggleRef::Slider { mesh, .. } => self.mesh_excluded(mesh),
            // a takeover belongs to the meshes it takes; one that takes toggles or nothing to no mesh
            ToggleRef::Takeover(t) => {
                let takes = t.takeover.as_ref().map_or(&[][..], |x| &x.takes[..]);
                !takes.is_empty()
                    && takes
                        .iter()
                        .all(|x| x.mesh().is_some_and(|m| self.mesh_excluded(m)))
            }
        }
    }

    /// The materials the avatar uses: in a slot of a mesh that is not Off, or swapped in by a toggle action on
    /// such a mesh.
    pub fn materials_in_use(&self, model: &ModelData) -> BTreeSet<String> {
        let mut out: BTreeSet<String> = model
            .meshes
            .iter()
            .filter(|m| !self.mesh_excluded(&m.name))
            .flat_map(|m| m.material_slots.iter().flatten().cloned())
            .collect();
        out.extend(
            self.swaps()
                .filter(|(mesh, _)| !self.mesh_excluded(mesh))
                .map(|(_, material)| material.to_owned()),
        );
        out
    }

    /// Whether a material only belongs to meshes that are Off: one of them uses it (in a slot or a swap), and no
    /// other mesh does. A material no mesh uses at all is not.
    pub fn material_excluded(&self, model: &ModelData, material: &str) -> bool {
        if self.excluded_meshes.is_empty() {
            return false;
        }
        let mut on_excluded = false;
        for m in &model.meshes {
            if m.material_slots.iter().flatten().any(|s| s == material) {
                if !self.mesh_excluded(&m.name) {
                    return false;
                }
                on_excluded = true;
            }
        }
        for (mesh, swapped) in self.swaps() {
            if swapped == material {
                if !self.mesh_excluded(mesh) {
                    return false;
                }
                on_excluded = true;
            }
        }
        on_excluded
    }

    /// Whether a PhysBone chain only moves meshes that are Off. Derive reads no vertex weights, so this is only
    /// told where it is certain: the root bone was added to the armature by additional models
    /// (`armature.addedBones`; a bone of the main model may move any of its meshes), and every additional model
    /// that brings the bone or binds to it has all its meshes Off.
    pub fn chain_excluded(&self, derived: &DerivedData, root_bone: &str) -> bool {
        if self.excluded_meshes.is_empty() {
            return false;
        }
        let added = derived
            .model
            .as_ref()
            .and_then(|m| m.armature.as_ref())
            .is_some_and(|a| a.added_bones.contains_key(root_bone));
        if !added {
            return false;
        }
        let mut using = derived
            .additional_models
            .iter()
            .filter(|m| m.bones.values().any(|b| b == root_bone))
            .peekable();
        using.peek().is_some()
            && using
                .all(|m| !m.meshes.is_empty() && m.meshes.values().all(|n| self.mesh_excluded(n)))
    }

    /// The PhysBone chains the outputs build: every chain except those that only move meshes that are Off
    /// ([`Self::chain_excluded`]), in stored order.
    pub fn built_chains<'a>(&'a self, derived: &DerivedData) -> Vec<&'a PhysBoneChain> {
        self.physbones
            .chains
            .iter()
            .filter(|c| !self.chain_excluded(derived, &c.root_bone))
            .collect()
    }

    /// Whether a warning is only about something that belongs to meshes that are Off (its subject: such a mesh,
    /// one of its shape keys, a material only they use): the warnings list leaves it out.
    pub fn warning_excluded(&self, derived: &DerivedData, warning: &Warning) -> bool {
        if self.excluded_meshes.is_empty() {
            return false;
        }
        match &warning.subject {
            Some(Subject::Mesh { name }) | Some(Subject::ShapeKey { mesh: name, .. }) => {
                self.mesh_excluded(name)
            }
            Some(Subject::Material { name }) => derived
                .model
                .as_ref()
                .is_some_and(|m| self.material_excluded(m, name)),
            _ => false,
        }
    }

    /// Every material swap: (mesh, material swapped in), by toggles and cyclers' options.
    fn swaps(&self) -> impl Iterator<Item = (&str, &str)> {
        let toggles = self
            .toggles
            .iter()
            .filter(|t| t.is_plain())
            .flat_map(|t| &t.actions)
            .filter_map(|a| match a {
                ToggleAction::Material { mesh, material, .. } => {
                    Some((mesh.as_str(), material.as_str()))
                }
                _ => None,
            });
        let options = self
            .toggles
            .iter()
            .flat_map(|t| &t.options)
            .flat_map(|o| &o.actions)
            .filter_map(|a| match a {
                CyclerAction::Material { mesh, material, .. } => {
                    Some((mesh.as_str(), material.as_str()))
                }
                _ => None,
            });
        let takes = self
            .toggles
            .iter()
            .filter_map(|t| t.takeover.as_ref())
            .flat_map(|t| &t.takes)
            .filter_map(|a| match a {
                TakeTarget::Material { mesh, material, .. } => {
                    Some((mesh.as_str(), material.as_str()))
                }
                _ => None,
            });
        toggles.chain(options).chain(takes)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::config::{
        ChainKind, ChainOrigin, MeshClone, ShapeKeyConfig, ShapeKeyPurpose, Toggle,
    };
    use crate::derived::{AdditionalModel, Armature, AttachMode, Bone, Mesh, ModelKind, Severity};

    fn mesh(name: &str, materials: &[&str]) -> Mesh {
        Mesh {
            name: name.into(),
            parent: None,
            hidden: false,
            material_slots: materials.iter().map(|m| Some((*m).to_owned())).collect(),
            shape_keys: vec![],
            uv_layers: vec![],
            vertices: 0,
            triangles: 0,
        }
    }

    fn model_of(meshes: Vec<Mesh>) -> ModelData {
        ModelData {
            glb: None,
            kind: ModelKind::Blend,
            armature: None,
            meshes,
            materials: vec![],
            skipped_objects: vec![],
            collections: vec![],
        }
    }

    fn model() -> ModelData {
        model_of(vec![
            mesh("Body", &["Skin", "Shared"]),
            mesh("Jacket", &["Cloth", "Shared"]),
            mesh("Hat", &["Felt"]),
        ])
    }

    fn toggle(label: &str, actions: Vec<ToggleAction>) -> Toggle {
        Toggle {
            label: label.into(),
            menu: String::new(),
            default_on: false,
            exclusive_group: String::new(),
            options: Vec::new(),
            start_option: 0,
            takeover: None,
            saved: true,
            unity: true,
            resonite: true,
            actions,
        }
    }

    fn show(mesh: &str) -> ToggleAction {
        ToggleAction::Mesh {
            mesh: mesh.into(),
            on: true,
        }
    }

    fn config() -> AvatarConfig {
        AvatarConfig {
            excluded_meshes: vec!["Jacket".into()],
            clones: vec![MeshClone {
                name: "Jacket_Light".into(),
                source: "Jacket".into(),
                decimation: None,
                enabled: false,
            }],
            ..Default::default()
        }
    }

    #[test]
    fn copies_of_an_excluded_mesh_are_excluded() {
        let c = config();
        assert!(c.mesh_excluded("Jacket"));
        assert!(c.mesh_excluded("Jacket_Light"));
        assert!(!c.mesh_excluded("Body"));
        assert!(!AvatarConfig::default().mesh_excluded("Jacket"));
    }

    #[test]
    fn a_toggle_is_excluded_when_every_action_is_on_excluded_meshes() {
        let c = config();
        let only = toggle("Jacket", vec![show("Jacket"), show("Jacket_Light")]);
        let mixed = toggle("Both", vec![show("Jacket"), show("Body")]);
        let empty = toggle("New", vec![]);
        assert!(c.toggle_excluded(ToggleRef::Toggle(&only)));
        assert!(!c.toggle_excluded(ToggleRef::Toggle(&mixed)));
        assert!(!c.toggle_excluded(ToggleRef::Toggle(&empty)));
        let on_jacket = crate::config::key_toggles::new_toggle("Jacket", "Zip_off", None, &[]);
        let on_body = crate::config::key_toggles::new_toggle("Body", "Zip_off", None, &[]);
        assert!(c.toggle_excluded(ToggleRef::Toggle(&on_jacket)));
        assert!(!c.toggle_excluded(ToggleRef::Toggle(&on_body)));
    }

    #[test]
    fn materials_only_excluded_meshes_use_are_excluded() {
        let mut c = config();
        let m = model();
        assert!(c.material_excluded(&m, "Cloth"));
        assert!(!c.material_excluded(&m, "Shared"));
        assert!(!c.material_excluded(&m, "Skin"));
        assert!(!c.material_excluded(&m, "Unknown"));
        // a swap on an excluded mesh belongs to it; one on a mesh that is on keeps the material in use
        c.toggles.push(toggle(
            "Swap",
            vec![ToggleAction::Material {
                mesh: "Jacket".into(),
                slot: 0,
                material: "Gold".into(),
            }],
        ));
        assert!(c.material_excluded(&m, "Gold"));
        assert!(!c.materials_in_use(&m).contains("Gold"));
        c.toggles[0].actions.push(ToggleAction::Material {
            mesh: "Body".into(),
            slot: 0,
            material: "Cloth".into(),
        });
        assert!(!c.material_excluded(&m, "Cloth"));
        assert_eq!(
            c.materials_in_use(&m).into_iter().collect::<Vec<_>>(),
            ["Cloth", "Felt", "Shared", "Skin"]
        );
    }

    fn derived_with_additional(meshes: &[&str]) -> DerivedData {
        let mut model = model();
        model.armature = Some(Armature {
            name: "Armature".into(),
            bones: ["Hips", "Hood", "Hood.001"]
                .iter()
                .map(|b| Bone {
                    name: (*b).into(),
                    parent: None,
                    head: [0.0; 3],
                    axes: None,
                })
                .collect(),
            added_bones: BTreeMap::from([
                ("Hood".into(), "jacket.fbx".into()),
                ("Hood.001".into(), "jacket.fbx".into()),
            ]),
        });
        DerivedData {
            model: Some(model),
            additional_models: vec![AdditionalModel {
                path: "jacket.fbx".into(),
                mode: AttachMode::ArmatureLinked,
                bone: None,
                attached_to: None,
                offset: [0.0; 3],
                scene: None,
                data: model_of(vec![]),
                warnings: vec![],
                meshes: meshes
                    .iter()
                    .map(|m| ((*m).to_owned(), (*m).to_owned()))
                    .collect(),
                materials: BTreeMap::new(),
                bones: BTreeMap::from([
                    ("Hips".into(), "Hips".into()),
                    ("Hood".into(), "Hood".into()),
                    ("Hood.001".into(), "Hood.001".into()),
                ]),
                humanoid_bones: BTreeMap::new(),
                placed_bones: BTreeMap::new(),
                added_bones: vec!["Hood".into(), "Hood.001".into()],
            }],
            ..Default::default()
        }
    }

    fn chain(root: &str) -> PhysBoneChain {
        PhysBoneChain {
            root_bone: root.into(),
            ignored_bones: vec![],
            kind: ChainKind::Custom,
            origin: ChainOrigin::User,
            settings: crate::rules::preset(ChainKind::Custom),
            colliders: vec![],
            resonite_per_child: false,
            dynamic_bone: None,
            dynamic_bone_off: false,
        }
    }

    #[test]
    fn a_chain_is_excluded_only_on_a_bone_its_excluded_file_added() {
        let mut c = config();
        c.physbones.chains = vec![chain("Hood"), chain("Hips")];
        let d = derived_with_additional(&["Jacket"]);
        assert!(c.chain_excluded(&d, "Hood"));
        // a bone of the main model may move any mesh
        assert!(!c.chain_excluded(&d, "Hips"));
        assert_eq!(
            c.built_chains(&d)
                .iter()
                .map(|c| c.root_bone.as_str())
                .collect::<Vec<_>>(),
            ["Hips"]
        );
        // the file still brings a mesh that is on
        let d = derived_with_additional(&["Jacket", "Hat"]);
        assert!(!c.chain_excluded(&d, "Hood"));
        // nothing is Off
        let d = derived_with_additional(&["Jacket"]);
        assert!(!AvatarConfig::default().chain_excluded(&d, "Hood"));
    }

    #[test]
    fn warnings_about_excluded_things_are_left_out() {
        let mut c = config();
        c.shape_keys.push(ShapeKeyConfig {
            bake: false,
            default_value: 0.0,
            mesh: "Jacket".into(),
            key: "Zip".into(),
            purpose: ShapeKeyPurpose::Unassigned,
        });
        let d = DerivedData {
            model: Some(model()),
            ..Default::default()
        };
        let w = |subject: Option<Subject>| Warning {
            severity: Severity::Warning,
            code: "warn-x".into(),
            args: BTreeMap::new(),
            subject,
        };
        let mesh = |n: &str| Some(Subject::Mesh { name: n.into() });
        let material = |n: &str| Some(Subject::Material { name: n.into() });
        assert!(c.warning_excluded(&d, &w(mesh("Jacket"))));
        assert!(c.warning_excluded(
            &d,
            &w(Some(Subject::ShapeKey {
                mesh: "Jacket".into(),
                key: "Zip".into()
            }))
        ));
        assert!(c.warning_excluded(&d, &w(material("Cloth"))));
        assert!(!c.warning_excluded(&d, &w(material("Shared"))));
        assert!(!c.warning_excluded(&d, &w(mesh("Body"))));
        assert!(!c.warning_excluded(&d, &w(None)));
    }
}
