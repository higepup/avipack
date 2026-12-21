//! What a read changed in the merge of the additional models (task 061, doc/generation/additional_models.md). The merge runs again
//! on every read, from the main model alone: when the main model changed, the same rules can give an additional
//! model's mesh, material or bone another merged name (a clash that went away or appeared), or a bone that was the
//! main armature's bone is now added (or the other way round). Settings are stored under the merged names, so the
//! app moves them along a rename ([`Changes::renames`]) and tells the user.

use std::collections::{BTreeMap, BTreeSet};

use super::label;
use crate::config::NameKind;
use crate::derived::{AdditionalModel, DerivedData, Severity, Warning};

/// An additional model's mesh, material or bone (an added one) whose merged name changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rename {
    pub kind: NameKind,
    /// The additional model's file name.
    pub model: String,
    /// The merged name before the read, and now.
    pub from: String,
    pub to: String,
}

/// What a read changed, comparing the derived data before and after it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Changes {
    pub renames: Vec<Rename>,
    /// Per additional model (file name): bones that were the main armature's bones and are now added, by their
    /// merged name.
    pub now_added: BTreeMap<String, Vec<String>>,
    /// Per additional model: bones that were added and are now a bone of the main armature (`file bone → main`).
    pub now_matched: BTreeMap<String, Vec<(String, String)>>,
    /// Names of the merged model before the read that it no longer has (renamed ones left out).
    pub gone: BTreeMap<NameKind, BTreeSet<String>>,
}

/// The names of `kind` in the merged model of `d`.
pub fn model_names(d: &DerivedData, kind: NameKind) -> BTreeSet<String> {
    let Some(m) = d.model.as_ref() else {
        return BTreeSet::new();
    };
    match kind {
        NameKind::Mesh => m.meshes.iter().map(|x| x.name.clone()).collect(),
        NameKind::Material => m.materials.iter().map(|x| x.name.clone()).collect(),
        NameKind::Bone => m
            .armature
            .iter()
            .flat_map(|a| &a.bones)
            .map(|b| b.name.clone())
            .collect(),
    }
}

fn names(m: &AdditionalModel, kind: NameKind) -> &BTreeMap<String, String> {
    match kind {
        NameKind::Mesh => &m.meshes,
        NameKind::Material => &m.materials,
        NameKind::Bone => &m.bones,
    }
}

/// Compares the merge before a read with the one after it.
pub fn compare(before: &DerivedData, after: &DerivedData) -> Changes {
    let mut out = Changes::default();
    for a in &after.additional_models {
        let Some(b) = before.additional_models.iter().find(|b| b.path == a.path) else {
            continue;
        };
        let model = label(&a.path);
        for kind in NameKind::ALL {
            for (orig, to) in names(a, kind) {
                let Some(from) = names(b, kind).get(orig) else {
                    continue;
                };
                // A bone renamed is one added both times; a shared bone that maps to another main bone is no
                // setting of the piece's.
                let added = |m: &AdditionalModel| m.added_bones.contains(orig);
                if from == to || (kind == NameKind::Bone && !(added(a) && added(b))) {
                    continue;
                }
                out.renames.push(Rename {
                    kind,
                    model: model.clone(),
                    from: from.clone(),
                    to: to.clone(),
                });
            }
        }
        for (orig, to) in &a.bones {
            if !b.bones.contains_key(orig) {
                continue;
            }
            match (b.added_bones.contains(orig), a.added_bones.contains(orig)) {
                (false, true) => out
                    .now_added
                    .entry(model.clone())
                    .or_default()
                    .push(to.clone()),
                (true, false) => out
                    .now_matched
                    .entry(model.clone())
                    .or_default()
                    .push((orig.clone(), to.clone())),
                _ => {}
            }
        }
    }
    for kind in NameKind::ALL {
        let now = model_names(after, kind);
        let gone: BTreeSet<String> = model_names(before, kind)
            .into_iter()
            .filter(|n| !now.contains(n))
            .filter(|n| !out.renames.iter().any(|r| r.kind == kind && &r.from == n))
            .collect();
        if !gone.is_empty() {
            out.gone.insert(kind, gone);
        }
    }
    out
}

/// A merged name changed (info).
pub const WARN_READ_RENAMED: &str = "warn-read-renamed";
/// Bones that were the main armature's are now added (warning: what was set on them is on the main bone).
pub const WARN_READ_NOW_ADDED: &str = "warn-read-bones-now-added";
/// Bones that were added are now the main armature's (info).
pub const WARN_READ_NOW_MATCHED: &str = "warn-read-bones-now-matched";
/// Settings moved along a rename (info, added by the app).
pub const WARN_READ_SETTINGS_MOVED: &str = "warn-read-settings-moved";
/// Settings that name something this read took away (warning, added by the app).
pub const WARN_READ_SETTINGS_ORPHANED: &str = "warn-read-settings-orphaned";
/// A rename onto a name settings already use: those now apply to the renamed thing (warning, added by the app).
pub const WARN_READ_SETTINGS_TAKEN: &str = "warn-read-settings-taken";

pub const WARNING_CODES: &[&str] = &[
    WARN_READ_RENAMED,
    WARN_READ_NOW_ADDED,
    WARN_READ_NOW_MATCHED,
    WARN_READ_SETTINGS_MOVED,
    WARN_READ_SETTINGS_ORPHANED,
    WARN_READ_SETTINGS_TAKEN,
];

/// A warning with no subject and these arguments.
pub fn warning(severity: Severity, code: &str, args: &[(&str, String)]) -> Warning {
    Warning {
        severity,
        code: code.to_owned(),
        args: args
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
        subject: None,
    }
}

impl Changes {
    /// The messages about the merge (the app adds those about settings).
    pub fn warnings(&self) -> Vec<Warning> {
        let mut out: Vec<Warning> = self
            .renames
            .iter()
            .map(|r| {
                warning(
                    Severity::Info,
                    WARN_READ_RENAMED,
                    &[
                        ("model", r.model.clone()),
                        ("kind", r.kind.word().to_owned()),
                        ("from", r.from.clone()),
                        ("to", r.to.clone()),
                    ],
                )
            })
            .collect();
        for (model, bones) in &self.now_added {
            out.push(warning(
                Severity::Warning,
                WARN_READ_NOW_ADDED,
                &[
                    ("model", model.clone()),
                    ("count", bones.len().to_string()),
                    ("bones", bones.join(", ")),
                ],
            ));
        }
        for (model, pairs) in &self.now_matched {
            let bones: Vec<String> = pairs.iter().map(|(a, b)| format!("{a} → {b}")).collect();
            out.push(warning(
                Severity::Info,
                WARN_READ_NOW_MATCHED,
                &[
                    ("model", model.clone()),
                    ("count", pairs.len().to_string()),
                    ("bones", bones.join(", ")),
                ],
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::derived::{Armature, Bone, Material, Mesh, ModelData, ModelKind};

    fn mesh(n: &str) -> Mesh {
        Mesh {
            name: n.into(),
            parent: None,
            hidden: false,
            material_slots: vec![],
            shape_keys: vec![],
            uv_layers: vec![],
            vertices: 3,
            triangles: 1,
        }
    }

    fn bone(n: &str) -> Bone {
        Bone {
            name: n.into(),
            parent: None,
            head: [0.0; 3],
            axes: None,
        }
    }

    /// The merged model: meshes, materials, bones; one additional model `dress.fbx` with its name maps.
    fn derived(
        meshes: &[&str],
        bones: &[&str],
        piece_meshes: &[(&str, &str)],
        piece_bones: &[(&str, &str)],
        added: &[&str],
    ) -> DerivedData {
        let map = |p: &[(&str, &str)]| {
            p.iter()
                .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
                .collect()
        };
        DerivedData {
            model: Some(ModelData {
                glb: None,
                kind: ModelKind::Blend,
                armature: Some(Armature {
                    name: "Armature".into(),
                    bones: bones.iter().map(|b| bone(b)).collect(),
                    added_bones: Default::default(),
                }),
                meshes: meshes.iter().map(|m| mesh(m)).collect(),
                materials: vec![Material {
                    name: "Skin".into(),
                    double_sided: false,
                    render_method: Default::default(),
                }],
                skipped_objects: vec![],
                collections: Vec::new(),
            }),
            additional_models: vec![AdditionalModel {
                path: "/in/dress.fbx".into(),
                mode: Default::default(),
                bone: None,
                attached_to: None,
                offset: [0.0; 3],
                scene: None,
                data: ModelData {
                    glb: None,
                    kind: ModelKind::Fbx,
                    armature: None,
                    meshes: vec![],
                    materials: vec![],
                    skipped_objects: vec![],
                    collections: Vec::new(),
                },
                warnings: vec![],
                meshes: map(piece_meshes),
                materials: Default::default(),
                bones: map(piece_bones),
                added_bones: added.iter().map(|s| (*s).to_owned()).collect(),
                humanoid_bones: Default::default(),
                placed_bones: Default::default(),
            }],
            ..DerivedData::default()
        }
    }

    #[test]
    fn a_clash_that_went_away_is_a_rename() {
        // before: the main model had a mesh and a bone `Skirt`, so the dress's were renamed
        let before = derived(
            &["Body", "Skirt", "Skirt_dress"],
            &["Hips", "Skirt", "Skirt_dress"],
            &[("Skirt", "Skirt_dress")],
            &[("Hips", "Hips"), ("Skirt", "Skirt_dress")],
            &["Skirt"],
        );
        let after = derived(
            &["Body", "Skirt"],
            &["Hips", "Skirt"],
            &[("Skirt", "Skirt")],
            &[("Hips", "Hips"), ("Skirt", "Skirt")],
            &["Skirt"],
        );
        let c = compare(&before, &after);
        let r: Vec<(NameKind, &str, &str)> = c
            .renames
            .iter()
            .map(|r| (r.kind, r.from.as_str(), r.to.as_str()))
            .collect();
        assert_eq!(
            r,
            [
                (NameKind::Mesh, "Skirt_dress", "Skirt"),
                (NameKind::Bone, "Skirt_dress", "Skirt")
            ]
        );
        assert_eq!(r.len(), c.warnings().len());
        // the main model's own `Skirt` is gone; the renamed ones are not listed as gone
        assert!(c.gone.values().all(|g| !g.contains("Skirt_dress")));
        assert!(c.now_added.is_empty() && c.now_matched.is_empty());
    }

    #[test]
    fn matched_and_added_bones_that_flip() {
        // before: Tail matched the main Tail, Ear was added; after: the other way round
        let before = derived(
            &["Body"],
            &["Hips", "Tail", "Ear"],
            &[],
            &[("Tail", "Tail"), ("Ear", "Ear")],
            &["Ear"],
        );
        let after = derived(
            &["Body"],
            &["Hips", "Ear", "Tail"],
            &[],
            &[("Tail", "Tail"), ("Ear", "Ear")],
            &["Tail"],
        );
        let c = compare(&before, &after);
        assert_eq!(c.now_added["dress.fbx"], ["Tail"]);
        assert_eq!(
            c.now_matched["dress.fbx"],
            [("Ear".to_owned(), "Ear".to_owned())]
        );
        assert!(c.renames.is_empty());
        let warnings = c.warnings();
        let codes: Vec<&str> = warnings.iter().map(|w| w.code.as_str()).collect();
        assert_eq!(codes, [WARN_READ_NOW_ADDED, WARN_READ_NOW_MATCHED]);
    }

    #[test]
    fn a_shared_bone_mapped_elsewhere_and_gone_names() {
        let before = derived(
            &["Body", "Hat"],
            &["Hips", "Spine"],
            &[],
            &[("Hip", "Hips")],
            &[],
        );
        let after = derived(&["Body"], &["Hips", "Spine"], &[], &[("Hip", "Spine")], &[]);
        let c = compare(&before, &after);
        assert!(c.renames.is_empty());
        assert_eq!(c.gone[&NameKind::Mesh], ["Hat".to_owned()].into());
        assert!(!c.gone.contains_key(&NameKind::Bone));
    }
}
