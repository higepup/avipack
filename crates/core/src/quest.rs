//! Quest (Android) variants (task 032; doc/config/targets_variants.md, Quest variants).
//!
//! A variant with `quest` on is built for Unity only, as a prefab variant of the same Base in the same package,
//! with VRChat's mobile materials (`unity::quest`) on every renderer slot and ranked against VRChat's mobile limits
//! (`performance`). The user switches the Unity project to Android to upload it.
//!
//! [`apply_preset`] is the heavier decimation default the UI applies when a variant becomes a Quest variant: every
//! mesh the variant keeps is replaced by a decimated copy, so the variant has about [`TRIANGLE_TARGET`] triangles.

use crate::config::{AvatarConfig, Decimation, MeshClone, Platform};
use crate::derived::ModelData;

/// Triangles a Quest variant aims for: VRChat's mobile Good limit (and its "under 10,000 triangles" advice).
pub const TRIANGLE_TARGET: u32 = 10_000;
/// The lowest share of triangles a copy keeps.
pub const MIN_RATIO: f32 = 0.01;

impl AvatarConfig {
    /// Whether any Quest variant is built for Unity (then the package holds the Quest materials and the
    /// textures' Android settings).
    pub fn builds_quest(&self) -> bool {
        self.variants_for(Platform::Unity).any(|v| v.quest)
    }
}

/// Makes variant `index` a Quest variant (Unity only) and decimates what it keeps to about [`TRIANGLE_TARGET`]
/// triangles: each mesh it keeps (after the Base's own decimation) is removed and a copy `<mesh>_<variant>` with
/// the same share of triangles shown in its place, as the variants editor makes them (doc/ui/meshes.md, meshes & variants);
/// every other variant removes the new copies. Copies the variant already shows count towards the target but are
/// left as they are. Nothing is decimated when the variant is already under the target.
pub fn apply_preset(config: &mut AvatarConfig, model: &ModelData, index: usize) {
    let Some(v) = config.variants.get_mut(index) else {
        return;
    };
    v.quest = true;
    v.unity = true;
    let v = config.variants[index].clone();
    let excluded = |m: &str| config.excluded_meshes.iter().any(|e| e == m);
    let base_ratio = |m: &str| config.decimation.get(m).map_or(1.0, |d| d.ratio);
    let tris = |m: &str| {
        model
            .meshes
            .iter()
            .find(|x| x.name == m)
            .map_or(0, |x| x.triangles)
    };
    let kept: Vec<(String, f32)> = model
        .meshes
        .iter()
        .filter(|m| !excluded(&m.name) && v.keeps(&m.name) && m.triangles > 0)
        .map(|m| {
            let r = base_ratio(&m.name);
            (m.name.clone(), m.triangles as f32 * r)
        })
        .collect();
    let copies: f32 = config
        .clones
        .iter()
        .filter(|k| !excluded(&k.source) && config.clone_shown(k, Some(&v)))
        .map(|k| tris(&k.source) as f32 * k.decimation.as_ref().map_or(1.0, |d| d.ratio))
        .sum();
    let meshes: f32 = kept.iter().map(|(_, t)| t).sum();
    if meshes + copies <= TRIANGLE_TARGET as f32 || meshes <= 0.0 {
        return;
    }
    let share = ((TRIANGLE_TARGET as f32 - copies).max(0.0) / meshes).clamp(MIN_RATIO, 1.0);
    for (mesh, _) in kept {
        let ratio = (base_ratio(&mesh) * share).clamp(MIN_RATIO, 1.0);
        let name = unique_name(&format!("{mesh}_{}", v.name.trim()), |n| {
            model.meshes.iter().any(|m| m.name == n)
                || config.clones.iter().any(|k| k.name == n)
                || config.excluded_meshes.iter().any(|m| m == n)
        });
        config.clones.push(MeshClone {
            name: name.clone(),
            source: mesh.clone(),
            decimation: Some(Decimation { ratio }),
            enabled: false,
        });
        for (i, other) in config.variants.iter_mut().enumerate() {
            if i == index {
                other.removed.insert(mesh.clone());
            } else {
                other.removed.insert(name.clone());
            }
        }
    }
}

fn unique_name(base: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.to_owned();
    }
    (2..)
        .map(|n| format!("{base} {n}"))
        .find(|n| !taken(n))
        .expect("some number is free")
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::*;
    use crate::config::Variant;
    use crate::derived::{Mesh, ModelKind};

    fn mesh(name: &str, triangles: u32) -> Mesh {
        Mesh {
            name: name.into(),
            parent: None,
            hidden: false,
            material_slots: vec![],
            shape_keys: vec![],
            uv_layers: vec![],
            vertices: 0,
            triangles,
        }
    }

    fn model() -> ModelData {
        ModelData {
            glb: None,
            kind: ModelKind::Blend,
            armature: None,
            meshes: vec![mesh("Body", 30_000), mesh("Hat", 10_000), mesh("Tiny", 0)],
            materials: vec![],
            skipped_objects: vec![],
            collections: Vec::new(),
        }
    }

    fn variant(name: &str) -> Variant {
        Variant {
            name: name.into(),
            removed: BTreeSet::new(),
            toggle_defaults: BTreeMap::new(),
            unity: true,
            resonite: true,
            quest: false,
        }
    }

    fn config() -> AvatarConfig {
        AvatarConfig {
            variants: vec![variant("PC light"), variant("Quest")],
            ..AvatarConfig::default()
        }
    }

    #[test]
    fn a_quest_variant_is_unity_only() {
        let mut c = config();
        assert!(!c.builds_quest());
        c.variants[1].quest = true;
        assert!(c.builds_quest());
        let v = &c.variants[1];
        assert!(c.builds_variant(v, Platform::Unity));
        assert!(!c.builds_variant(v, Platform::Resonite));
        assert_eq!(c.variants_for(Platform::Resonite).count(), 1);
        // a project without Unity builds no Quest variant
        c.targets = crate::config::Targets::only(Platform::Resonite);
        assert!(!c.builds_quest());
        // the field is optional in JSON and off by default
        let json = r#"{"formatVersion": 1, "variants": [{"name": "A"}]}"#;
        assert!(!AvatarConfig::from_json(json).unwrap().variants[0].quest);
    }

    #[test]
    fn the_preset_decimates_what_the_variant_keeps_to_the_target() {
        let mut c = config();
        c.decimation
            .insert("Body".into(), Decimation { ratio: 0.5 });
        apply_preset(&mut c, &model(), 1);
        let v = &c.variants[1];
        assert!(v.quest && v.unity);
        // 15 000 + 10 000 triangles -> 10 000: a share of 0.4 of what the Base keeps
        assert_eq!(c.clones.len(), 2);
        let body = &c.clones[0];
        assert_eq!(
            (body.name.as_str(), body.source.as_str()),
            ("Body_Quest", "Body")
        );
        assert!((body.decimation.as_ref().unwrap().ratio - 0.2).abs() < 1e-6);
        let hat = &c.clones[1];
        assert_eq!(hat.name, "Hat_Quest");
        assert!((hat.decimation.as_ref().unwrap().ratio - 0.4).abs() < 1e-6);
        assert!(!body.enabled && !hat.enabled);
        // the Quest variant shows the copies instead of the meshes, the other variant removes the copies
        assert!(!v.keeps("Body") && !v.keeps("Hat") && v.keeps("Body_Quest"));
        assert!(c.clone_shown(body, Some(v)));
        let pc = &c.variants[0];
        assert!(pc.keeps("Body") && !pc.keeps("Body_Quest") && !pc.keeps("Hat_Quest"));
    }

    #[test]
    fn the_preset_leaves_a_small_variant_and_counts_its_copies() {
        let mut c = config();
        c.variants[1].removed.insert("Body".into());
        apply_preset(&mut c, &model(), 1);
        // Hat alone is 10 000 triangles: nothing to decimate
        assert!(c.clones.is_empty());
        assert!(c.variants[1].quest);

        // a copy the variant already shows counts towards the target
        let mut c = config();
        c.clones.push(MeshClone {
            name: "Body_low".into(),
            source: "Body".into(),
            decimation: Some(Decimation { ratio: 0.2 }),
            enabled: false,
        });
        c.variants[1].removed.insert("Body".into());
        c.variants[0].removed.insert("Body_low".into());
        apply_preset(&mut c, &model(), 1);
        // 6 000 of the copy + 10 000 of Hat: Hat keeps 4 000
        let hat = c.clones.iter().find(|k| k.source == "Hat").unwrap();
        assert!((hat.decimation.as_ref().unwrap().ratio - 0.4).abs() < 1e-6);
    }

    #[test]
    fn copy_names_are_unique() {
        let mut c = config();
        c.clones.push(MeshClone {
            name: "Body_Quest".into(),
            source: "Hat".into(),
            decimation: None,
            enabled: false,
        });
        c.variants[1].removed.insert("Body_Quest".into());
        c.variants[0].removed.insert("Body_Quest".into());
        apply_preset(&mut c, &model(), 1);
        assert!(
            c.clones
                .iter()
                .any(|k| k.name == "Body_Quest 2" && k.source == "Body")
        );
    }
}
