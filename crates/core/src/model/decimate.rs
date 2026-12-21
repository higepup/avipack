//! Decimation and decimated clones at export (doc/generation.md "blender -> model file", task 007).
//!
//! [`plan`] turns the config's `decimation` and `clones` into what `scripts/blender/avipack_decimate.py` does,
//! leaving out what can't be done (with a warning): a ratio outside (0, 1], a mesh that isn't exported, a clone
//! whose source isn't exported or whose name is taken. The Blender side keeps every shape key (names, order,
//! settings) and reports the triangle counts before and after ([`MeshDecimation`]).
//!
//! Clones are separate meshes in the FBX and GLB, named as in the config, after the exported meshes in config
//! order. Whether they are shown is up to the prefab / package (off in the base avatar unless `enabled`).

use std::collections::BTreeMap;

use serde::Serialize;

use crate::config::{AvatarConfig, Decimation};
use crate::derived::{Mesh, ModelData, Severity, Subject, Warning};
use crate::tools::Script;

pub use crate::derived::MeshDecimation;

/// The decimation module of the export script (GPL-2.0-or-later, see `scripts/blender/README.md`).
pub const DECIMATE_MODULE: Script<'static> = Script {
    name: "avipack_decimate.py",
    code: include_str!("../../../../scripts/blender/avipack_decimate.py"),
};

/// A decimation ratio that is not a share in (0, 1]: the mesh is not decimated.
pub const WARN_DECIMATION_RATIO: &str = "warn-export-decimation-ratio";
/// Decimation set for a mesh that isn't exported (excluded or no longer in the model).
pub const WARN_DECIMATION_MESH: &str = "warn-export-decimation-mesh";
/// A clone whose source isn't exported: not made.
pub const WARN_CLONE_SOURCE: &str = "warn-export-clone-source";
/// A clone without a name or with the name of a mesh or an earlier clone: not made.
pub const WARN_CLONE_NAME: &str = "warn-export-clone-name";

/// Every warning code of the plan (keys in `locales/en/model.ftl`).
pub const WARNING_CODES: &[&str] = &[
    WARN_DECIMATION_RATIO,
    WARN_DECIMATION_MESH,
    WARN_CLONE_SOURCE,
    WARN_CLONE_NAME,
];

/// One clone to make.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClonePlan {
    pub name: String,
    pub source: String,
    /// Share of triangles kept; none = an exact copy.
    pub ratio: Option<f32>,
}

/// What the export script decimates and clones (its `decimation` argument).
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// Exported mesh -> share of triangles kept (below 1; meshes at 1 are left out).
    pub meshes: BTreeMap<String, f32>,
    /// In config order.
    pub clones: Vec<ClonePlan>,
}

impl Plan {
    /// The exported meshes, clones last, each with the derived mesh it was made from (itself for a mesh, the
    /// source for a clone).
    pub fn exported<'a>(
        &self,
        derived: &'a ModelData,
        config: &AvatarConfig,
    ) -> Vec<(String, &'a Mesh)> {
        let exported = super::export::meshes_to_export(derived, config);
        let find = |n: &str| derived.meshes.iter().find(|m| m.name == n);
        let mut out: Vec<(String, &Mesh)> = exported
            .iter()
            .filter_map(|n| find(n).map(|m| ((*n).to_owned(), m)))
            .collect();
        for c in &self.clones {
            if let Some(m) = find(&c.source) {
                out.push((c.name.clone(), m));
            }
        }
        out
    }
}

fn valid(ratio: f32) -> bool {
    ratio.is_finite() && ratio > 0.0 && ratio <= 1.0
}

fn warning(code: &str, name: &str, args: &[(&str, String)]) -> Warning {
    Warning {
        severity: Severity::Warning,
        code: code.to_owned(),
        args: args
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
        subject: Some(Subject::Mesh {
            name: name.to_owned(),
        }),
    }
}

fn ratio_of(d: Option<&Decimation>, name: &str, warnings: &mut Vec<Warning>) -> Option<f32> {
    let r = d?.ratio;
    if valid(r) {
        Some(r)
    } else {
        warnings.push(warning(
            WARN_DECIMATION_RATIO,
            name,
            &[("mesh", name.to_owned()), ("ratio", r.to_string())],
        ));
        None
    }
}

/// The decimation and clones to do for this export, and warnings about what is left out.
pub fn plan(derived: &ModelData, config: &AvatarConfig) -> (Plan, Vec<Warning>) {
    let exported = super::export::meshes_to_export(derived, config);
    let mut warnings = Vec::new();
    let mut plan = Plan::default();
    for (mesh, d) in &config.decimation {
        // An Off mesh keeps its decimation for when it is on again (task 083): not processed, no warning.
        if config.excluded_meshes.iter().any(|m| m == mesh) {
            continue;
        }
        if !exported.contains(&mesh.as_str()) {
            warnings.push(warning(
                WARN_DECIMATION_MESH,
                mesh,
                &[("mesh", mesh.clone())],
            ));
            continue;
        }
        if let Some(r) = ratio_of(Some(d), mesh, &mut warnings)
            && r < 1.0
        {
            plan.meshes.insert(mesh.clone(), r);
        }
    }
    for c in &config.clones {
        let name = c.name.trim();
        let taken = name.is_empty()
            || name != c.name
            || derived.meshes.iter().any(|m| m.name == name)
            || plan.clones.iter().any(|p| p.name == name);
        if taken {
            warnings.push(warning(
                WARN_CLONE_NAME,
                &c.name,
                &[("clone", c.name.clone()), ("source", c.source.clone())],
            ));
            continue;
        }
        if !exported.contains(&c.source.as_str()) {
            warnings.push(warning(
                WARN_CLONE_SOURCE,
                name,
                &[("clone", name.to_owned()), ("source", c.source.clone())],
            ));
            continue;
        }
        // An invalid ratio: still made, as an exact copy (the variant that uses it keeps working).
        let ratio = ratio_of(c.decimation.as_ref(), name, &mut warnings);
        plan.clones.push(ClonePlan {
            name: name.to_owned(),
            source: c.source.clone(),
            ratio,
        });
    }
    (plan, warnings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::MeshClone;
    use crate::derived::ModelKind;

    fn mesh(n: &str) -> Mesh {
        Mesh {
            name: n.into(),
            parent: None,
            hidden: false,
            material_slots: vec![],
            shape_keys: vec![],
            uv_layers: vec![],
            vertices: 8,
            triangles: 12,
        }
    }

    fn derived() -> ModelData {
        ModelData {
            glb: None,
            kind: ModelKind::Blend,
            armature: None,
            meshes: vec![mesh("Body"), mesh("Hair"), mesh("Excluded")],
            materials: vec![],
            skipped_objects: vec![],
            collections: Vec::new(),
        }
    }

    fn clone(name: &str, source: &str, ratio: Option<f32>) -> MeshClone {
        MeshClone {
            name: name.into(),
            source: source.into(),
            decimation: ratio.map(|ratio| Decimation { ratio }),
            enabled: false,
        }
    }

    fn config() -> AvatarConfig {
        AvatarConfig {
            excluded_meshes: vec!["Excluded".into()],
            ..AvatarConfig::default()
        }
    }

    fn codes(w: &[Warning]) -> Vec<&str> {
        w.iter().map(|w| w.code.as_str()).collect()
    }

    #[test]
    fn nothing_configured_is_an_empty_plan() {
        let (p, w) = plan(&derived(), &config());
        assert_eq!(p, Plan::default());
        assert!(w.is_empty());
        let json = serde_json::to_value(&p).unwrap();
        assert_eq!(json, serde_json::json!({"meshes": {}, "clones": []}));
    }

    #[test]
    fn ratios_are_checked() {
        let mut c = config();
        for (m, r) in [
            ("Body", 0.5),
            ("Hair", 1.0),
            ("Excluded", 0.5),
            ("Gone", 0.5),
        ] {
            c.decimation.insert(m.into(), Decimation { ratio: r });
        }
        let (p, w) = plan(&derived(), &c);
        assert_eq!(p.meshes, BTreeMap::from([("Body".into(), 0.5)]));
        // only Gone warns: Excluded is Off and keeps its decimation for later (task 083)
        assert_eq!(codes(&w), [WARN_DECIMATION_MESH]);
        for bad in [0.0, -0.1, 1.5, f32::NAN] {
            c.decimation = BTreeMap::from([("Body".into(), Decimation { ratio: bad })]);
            let (p, w) = plan(&derived(), &c);
            assert!(p.meshes.is_empty(), "{bad}");
            assert_eq!(codes(&w), [WARN_DECIMATION_RATIO]);
        }
    }

    #[test]
    fn clones_are_checked() {
        let mut c = config();
        c.clones = vec![
            clone("Body_LOD1", "Body", Some(0.5)),
            clone("Hair_Copy", "Hair", None),
            clone("Body", "Hair", None),
            clone("Body_LOD1", "Hair", None),
            clone("", "Body", None),
            clone(" Padded", "Body", None),
            clone("Excluded", "Body", None),
            clone("FromExcluded", "Excluded", None),
            clone("FromGone", "Gone", None),
            clone("BadRatio", "Body", Some(2.0)),
        ];
        let (p, w) = plan(&derived(), &c);
        let made: Vec<(&str, &str, Option<f32>)> = p
            .clones
            .iter()
            .map(|c| (c.name.as_str(), c.source.as_str(), c.ratio))
            .collect();
        assert_eq!(
            made,
            [
                ("Body_LOD1", "Body", Some(0.5)),
                ("Hair_Copy", "Hair", None),
                ("BadRatio", "Body", None)
            ]
        );
        assert_eq!(
            codes(&w),
            [
                WARN_CLONE_NAME,
                WARN_CLONE_NAME,
                WARN_CLONE_NAME,
                WARN_CLONE_NAME,
                WARN_CLONE_NAME,
                WARN_CLONE_SOURCE,
                WARN_CLONE_SOURCE,
                WARN_DECIMATION_RATIO
            ]
        );
        let d = derived();
        let names: Vec<(String, &str)> = p
            .exported(&d, &c)
            .into_iter()
            .map(|(n, m)| (n, m.name.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("Body".into(), "Body"),
                ("Hair".into(), "Hair"),
                ("Body_LOD1".into(), "Body"),
                ("Hair_Copy".into(), "Hair"),
                ("BadRatio".into(), "Body")
            ]
        );
    }

    #[test]
    fn every_warning_code_is_an_export_code() {
        for code in WARNING_CODES {
            assert!(code.starts_with(super::super::export::WARNING_PREFIX));
            assert!(super::super::export::WARNING_CODES.contains(code), "{code}");
        }
    }
}
