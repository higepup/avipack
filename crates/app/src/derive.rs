//! The derive step: reads the inputs and produces `derived.json` (doc/generation.md).
//!
//! **Seam**: the UI only knows [`Deriver`]. The real work is `avipack_core::derive` ([`CoreDeriver`] adapts it to
//! the job's progress and cancel); tests use a fake ([`StubDeriver`]) that needs no Blender.

use std::path::PathBuf;
use std::sync::Arc;

use avipack_core::config::Targets;
use avipack_core::derive::{self, DeriveError, Step};
use avipack_core::derived::DerivedData;
use avipack_core::model::ModelError;
use avipack_core::storage::Inputs;
use avipack_core::tools::ToolError;

use crate::inputs::InputSet;
use crate::jobs::{JobContext, JobError, Message, Question};

/// Everything the derive step needs, copied so it can run on its own thread.
#[derive(Clone, Debug)]
pub struct DeriveRequest {
    pub inputs: InputSet,
    /// `inputs.json` from the last derive: unchanged inputs can be skipped.
    pub previous: Inputs,
    /// `derived.json` from the last derive, whose model data is kept while the model is unchanged.
    pub previous_derived: Option<DerivedData>,
    /// The project's display name, to find the avatar in a Unity project.
    pub avatar_name: String,
    /// Tool paths from the settings; `None` = auto-detect.
    pub blender: Option<PathBuf>,
    pub painter: Option<PathBuf>,
    /// Settings: never start Painter / ask before it opens.
    pub never_launch_painter: bool,
    pub ask_before_painter: bool,
    /// This project's cache folder (doc/storage.md), for intermediate files.
    pub cache_dir: PathBuf,
    /// The platforms the project is built for: without Unity the Unity project is not read.
    pub targets: Targets,
    /// Read only these inputs, the rest kept as they were (task 060, `avipack_core::derive::Request::only`); None =
    /// read whatever changed.
    pub only: Option<Vec<PathBuf>>,
}

#[derive(Clone, Debug)]
pub struct DeriveResult {
    pub derived: DerivedData,
    /// The inputs with their hashes, written to `inputs.json`.
    pub inputs: Inputs,
}

pub trait Deriver: Send + Sync {
    /// Runs on a worker thread; reports progress and stops on cancel through `ctx`.
    fn derive(&self, req: &DeriveRequest, ctx: &JobContext) -> Result<DeriveResult, JobError>;
}

/// The deriver the app uses.
pub fn default_deriver() -> std::sync::Arc<dyn Deriver> {
    std::sync::Arc::new(CoreDeriver)
}

/// Runs `avipack_core::derive`.
pub struct CoreDeriver;

impl Deriver for CoreDeriver {
    fn derive(&self, req: &DeriveRequest, ctx: &JobContext) -> Result<DeriveResult, JobError> {
        let core_req = derive::Request {
            model: req.inputs.model.clone(),
            model_collections: req
                .inputs
                .model
                .as_deref()
                .map(|m| req.inputs.picks(m).clone())
                .unwrap_or_default(),
            textures: req.inputs.textures.clone(),
            additional_models: req
                .inputs
                .additional
                .iter()
                .map(|a| derive::AdditionalRequest {
                    path: a.path.clone(),
                    settings: a.settings.clone(),
                    collections: req.inputs.picks(&a.path).clone(),
                })
                .collect(),
            unity_project: req.inputs.unity_project.clone(),
            targets: req.targets,
            avatar_name: req.avatar_name.clone(),
            previous_inputs: req.previous.clone(),
            previous: req.previous_derived.clone(),
            blender: req.blender.clone(),
            painter: req.painter.clone(),
            painter_launch: None,
            never_launch_painter: req.never_launch_painter,
            confirm_painter: req.ask_before_painter.then(|| {
                let asker = ctx.asker();
                derive::PainterConfirm(Arc::new(move |files: &[PathBuf]| {
                    asker.ask(painter_question(files)).unwrap_or(false)
                }))
            }),
            cache_dir: req.cache_dir.clone(),
            only: req.only.clone(),
        };
        ctx.check_cancel()?;
        let cancel = ctx.cancel_flag();
        let outcome = derive::run(&core_req, &cancel, &mut |fraction, step| {
            let count = step_count(&step).map(|c| (c.n, c.total));
            ctx.progress_counted(Some(fraction), step_message(&step), count);
        })
        .map_err(job_error)?;
        Ok(DeriveResult {
            derived: outcome.derived,
            inputs: outcome.inputs,
        })
    }
}

/// The notice before Painter opens (doc/ui/settings.md, Painter): in its own window, on a copy, closes by itself.
pub fn painter_question(files: &[PathBuf]) -> Question {
    let names: Vec<String> = files.iter().map(|p| file_name(p)).collect();
    Question {
        title: Message::new("painter-notice-title"),
        text: Message::new("painter-notice")
            .arg("files", names.join(", "))
            .arg("count", files.len().to_string()),
        yes: Message::new("painter-notice-continue"),
        no: Message::new("painter-notice-skip"),
    }
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Which file of how many a step is at, for the count beside the job's title.
fn step_count(step: &Step) -> Option<derive::Count> {
    match step {
        Step::Hashing(_, c)
        | Step::Model(_, c)
        | Step::ModelUnchanged(_, c)
        | Step::Painter(_, c)
        | Step::Texture(_, c) => Some(*c),
        _ => None,
    }
}

fn step_message(step: &Step) -> Message {
    match step {
        Step::Hashing(p, _) => Message::new("derive-step-hashing").arg("file", file_name(p)),
        Step::FindingBlender => Message::new("derive-step-finding-blender"),
        Step::Model(p, _) => Message::new("derive-step-model").arg("file", file_name(p)),
        Step::ModelUnchanged(p, _) => {
            Message::new("derive-step-model-unchanged").arg("file", file_name(p))
        }
        Step::FindingPainter => Message::new("derive-step-finding-painter"),
        Step::Painter(p, _) => Message::new("derive-step-painter").arg("file", file_name(p)),
        Step::Textures => Message::new("derive-step-textures"),
        Step::Texture(p, _) => Message::new("derive-step-texture").arg("file", file_name(p)),
        Step::UnityProject(p) => Message::new("derive-step-unity").arg("file", file_name(p)),
        Step::UnityProjectUnchanged(p) => {
            Message::new("derive-step-unity-unchanged").arg("file", file_name(p))
        }
        Step::Assigning => Message::new("derive-step-assigning"),
    }
}

fn job_error(e: DeriveError) -> JobError {
    JobError::Failed(match e {
        DeriveError::Cancelled => return JobError::Cancelled,
        DeriveError::NoModel => Message::new("derive-error-no-model"),
        DeriveError::Input { path, source } => Message::new("derive-error-input")
            .arg("file", path.display().to_string())
            .arg("detail", source.to_string()),
        DeriveError::NoBlender => Message::new("derive-error-no-blender"),
        DeriveError::UnsupportedBlender { exe, version } => {
            Message::new("derive-error-blender-unsupported")
                .arg("version", version)
                .arg("file", exe.display().to_string())
        }
        DeriveError::Model { path, source } => Message::new("derive-error-model")
            .arg("file", file_name(&path))
            .arg("detail", model_detail(&source)),
        DeriveError::Storage(e) => Message::new("derive-error-cache").arg("detail", e.to_string()),
    })
}

/// A short reason for a failed Blender run: the Python error, or the end of Blender's output.
fn model_detail(e: &ModelError) -> String {
    let tail = |log: &str| {
        let lines: Vec<&str> = log.lines().filter(|l| !l.trim().is_empty()).collect();
        lines[lines.len().saturating_sub(6)..].join("\n")
    };
    match e {
        ModelError::Tool(ToolError::ScriptFailed { error, .. }) => error.clone(),
        ModelError::Tool(ToolError::NoResult { exit_code, log }) => {
            format!("exit code {exit_code:?}\n{}", tail(log))
        }
        other => other.to_string(),
    }
}

/// A fake deriver for tests: hashes the inputs for real and returns sample warnings, no Blender needed.
#[cfg(test)]
pub struct StubDeriver {
    /// Pause per pretend tool step, so progress and cancel can be seen.
    pub tool_step: std::time::Duration,
}

#[cfg(test)]
impl Deriver for StubDeriver {
    fn derive(&self, req: &DeriveRequest, ctx: &JobContext) -> Result<DeriveResult, JobError> {
        use avipack_core::derived::{Severity, Subject, Warning};
        use avipack_core::storage::InputRecord;

        let model = req
            .inputs
            .model
            .clone()
            .ok_or(JobError::Failed(Message::new("derive-error-no-model")))?;
        let mut inputs = Inputs::default();
        let unity = req.targets.has(avipack_core::config::Platform::Unity);
        let paths: Vec<&PathBuf> = req.inputs.paths().collect();
        for (i, path) in paths.iter().copied().enumerate() {
            ctx.check_cancel()?;
            // Like the real derive: a Unity project is not read without Unity; its earlier record stays.
            if !unity && req.inputs.unity_project.as_ref() == Some(path) {
                inputs.upsert(req.previous.get(path).cloned().unwrap_or(InputRecord {
                    path: path.clone(),
                    kind: avipack_core::storage::InputKind::Directory,
                    hash: String::new(),
                    additional_model: None,
                    collections: Default::default(),
                }));
                continue;
            }
            ctx.progress_counted(
                Some(0.0),
                Message::new("derive-step-hashing").arg("file", file_name(path)),
                Some((i + 1, paths.len())),
            );
            let mut record = InputRecord::from_path(path).map_err(|e| {
                JobError::Failed(
                    Message::new("derive-error-input")
                        .arg("file", path.display().to_string())
                        .arg("detail", e.to_string()),
                )
            })?;
            record.additional_model = req
                .inputs
                .additional
                .iter()
                .find(|a| a.path == *path)
                .map(|a| a.settings.clone());
            record.collections = req.inputs.picks(path).clone();
            inputs.upsert(record);
        }
        for i in 0..20 {
            ctx.check_cancel()?;
            // like the real derive: the main model is the first of the models
            ctx.progress_counted(
                Some(0.5 + i as f32 / 40.0),
                Message::new("derive-step-model").arg("file", file_name(&model)),
                Some((1, req.inputs.additional.len() + 1)),
            );
            std::thread::sleep(self.tool_step);
        }
        ctx.check_cancel()?;
        // The material preview, where the real derive's Blender script writes it.
        if let Some(r) = inputs.get(&model) {
            use avipack_core::model::wireframe;
            let _ = wireframe::write(
                &wireframe::file_path(&req.cache_dir, &r.hash),
                &sample_wireframe(),
            );
        }
        // and each additional model's (the placement preview, task 050): a hat
        for a in &req.inputs.additional {
            if let Some(r) = inputs.get(&a.path) {
                use avipack_core::model::wireframe;
                let _ = wireframe::write(
                    &wireframe::file_path(&req.cache_dir, &r.hash),
                    &sample_additional_wireframe(),
                );
            }
        }
        let w = |severity, code: &str, args: &[(&str, String)], subject| Warning {
            severity,
            code: code.to_owned(),
            args: args
                .iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
            subject,
        };
        let mut warnings: Vec<Warning> = req
            .inputs
            .textures
            .iter()
            .map(|t| {
                w(
                    Severity::Warning,
                    avipack_core::textures::assign::codes::FILE_UNUSED,
                    &[("file", file_name(t))],
                    Some(Subject::Texture {
                        path: t.to_string_lossy().into_owned(),
                    }),
                )
            })
            .collect();
        warnings.push(w(
            Severity::Warning,
            "warn-blender-mesh-no-material",
            &[("mesh", "Body".to_owned())],
            Some(Subject::Mesh {
                name: "Body".to_owned(),
            }),
        ));
        // The Unity notices of the real derive, only when the project is built for Unity.
        if unity {
            match &req.inputs.unity_project {
                Some(p) => warnings.push(w(
                    Severity::Warning,
                    "warn-unity-avatar-not-found",
                    &[("avatar", req.avatar_name.clone()), ("file", file_name(p))],
                    None,
                )),
                None => warnings.push(w(
                    Severity::Info,
                    avipack_core::derive::WARN_NO_UNITY_PROJECT,
                    &[],
                    None,
                )),
            }
        }
        // `.spp` inputs: the same notice / setting as the real derive step (no Painter is started).
        let spps: Vec<PathBuf> = req
            .inputs
            .textures
            .iter()
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("spp")))
            .cloned()
            .collect();
        if !spps.is_empty() {
            use avipack_core::painter::codes;
            let skipped = if req.never_launch_painter {
                Some(codes::DISABLED)
            } else if req.ask_before_painter {
                let go = ctx.asker().ask(painter_question(&spps));
                ctx.check_cancel()?;
                (!go.unwrap_or(false)).then_some(codes::SKIPPED)
            } else {
                None
            };
            if let Some(code) = skipped {
                for p in &spps {
                    warnings.push(w(Severity::Info, code, &[("file", file_name(p))], None));
                }
            }
        }
        let mut derived = DerivedData {
            warnings,
            ..sample_derived()
        };
        // the texture inputs as loose files, so the assignment says of them what the stub's warnings do
        derived.texture_files = req
            .inputs
            .textures
            .iter()
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")))
            .map(|p| {
                serde_json::from_value(serde_json::json!({"image": {
                    "path": p, "format": "png", "width": 4, "height": 4, "bitDepth": 8, "hasContent": true,
                }}))
                .expect("a texture file")
            })
            .collect();
        if let Some(m) = &mut derived.model {
            m.collections = stub_collections(&req.inputs, &model);
        }
        stub_additional(&req.inputs, &inputs, &mut derived);
        for m in &mut derived.additional_models {
            m.data.collections = stub_collections(&req.inputs, std::path::Path::new(&m.path));
        }
        Ok(DeriveResult { derived, inputs })
    }
}

/// The stub's collections of a `.blend` (task 071): `Avatar` (a mesh and the armature) > `Outfit` (a mesh), and
/// `Refs` (a mesh, excluded in Blender), read as the inputs pick them. None for the other kinds.
#[cfg(test)]
fn stub_collections(
    set: &InputSet,
    path: &std::path::Path,
) -> Vec<avipack_core::derived::ModelCollection> {
    use avipack_core::derived::ModelCollection;
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("blend"))
    {
        return Vec::new();
    }
    let c = |name: &str, parent: Option<&str>, armatures, excluded| ModelCollection {
        name: name.into(),
        parent: parent.map(Into::into),
        meshes: 1,
        armatures,
        excluded,
        picked: false,
    };
    let mut tree = vec![
        c("Avatar", None, 1, false),
        c("Outfit", Some("Avatar"), 0, false),
        c("Refs", None, 0, true),
    ];
    let read = avipack_core::model::collections::read(&tree, set.picks(path));
    for c in &mut tree {
        c.picked = read[&c.name];
    }
    tree
}

/// The stub's additional models: each file `<stem>.<ext>` is one mesh `<stem>` with the material `<stem>Mat`; a
/// linked one has `J_Bip_C_Hips` (the main Hips through the humanoid mapping, task 044) and a bone `<stem>_Bone`
/// below it. Merged by the real rule (`model::additional::merge`).
#[cfg(test)]
fn stub_additional(set: &InputSet, records: &Inputs, derived: &mut DerivedData) {
    use avipack_core::derived::{
        AdditionalModel, Armature, AttachMode, Bone, Material, Mesh, ModelData, ModelKind,
        RenderMethod,
    };
    if set.additional.is_empty() {
        return;
    }
    let main = derived.model.clone().expect("the sample has a model");
    let mut models: Vec<AdditionalModel> = set
        .additional
        .iter()
        .filter(|a| records.get(&a.path).is_some())
        .map(|a| {
            let stem = a
                .path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let linked = a.settings.mode == AttachMode::ArmatureLinked;
            let armature = linked.then(|| Armature {
                name: "Armature".into(),
                bones: vec![
                    Bone {
                        name: "J_Bip_C_Hips".into(),
                        parent: None,
                        head: [0.0; 3],
                        axes: None,
                    },
                    Bone {
                        name: format!("{stem}_Bone"),
                        parent: Some("J_Bip_C_Hips".into()),
                        // away from every main bone, or it would be matched by place (task 055)
                        head: [0.0, 0.5, 0.5],
                        axes: None,
                    },
                ],
                added_bones: Default::default(),
            });
            AdditionalModel {
                path: a.path.to_string_lossy().into_owned(),
                mode: a.settings.mode,
                bone: a.settings.bone.clone(),
                attached_to: None,
                offset: a.settings.offset,
                scene: None,
                data: ModelData {
                    glb: None,
                    kind: ModelKind::Fbx,
                    armature,
                    meshes: vec![Mesh {
                        name: stem.clone(),
                        parent: None,
                        hidden: false,
                        material_slots: vec![Some(format!("{stem}Mat"))],
                        shape_keys: Vec::new(),
                        uv_layers: vec!["UVMap".into()],
                        vertices: 300,
                        triangles: 500,
                    }],
                    materials: vec![Material {
                        name: format!("{stem}Mat"),
                        double_sided: false,
                        render_method: RenderMethod::Unknown,
                    }],
                    skipped_objects: Vec::new(),
                    collections: Vec::new(),
                },
                warnings: Vec::new(),
                meshes: Default::default(),
                materials: Default::default(),
                bones: Default::default(),
                added_bones: Vec::new(),
                humanoid_bones: Default::default(),
                placed_bones: Default::default(),
            }
        })
        .collect();
    let (merged, warnings) = avipack_core::model::additional::merge(&main, &mut models);
    derived.warnings.extend(warnings);
    derived.model = Some(merged);
    derived.main_model = Some(main);
    derived.additional_models = models;
}

/// The material preview of [`sample_derived`] (task 049): a rough figure, `Skin` (head, torso, legs), `Cloth` (a
/// jacket with sleeves) and `Hair` (a cap), in metres with Z up like the derive script writes it.
#[cfg(test)]
pub fn sample_wireframe() -> avipack_core::model::wireframe::Wireframe {
    use avipack_core::model::wireframe::{MaterialWire, Wireframe};
    use std::f32::consts::{PI, TAU};

    /// A grid over (u, v) in [0, 1]², closed around u.
    fn surface(wire: &mut MaterialWire, nu: u32, nv: u32, f: impl Fn(f32, f32) -> [f32; 3]) {
        let base = wire.positions.len() as u32;
        for j in 0..=nv {
            for i in 0..nu {
                wire.positions
                    .push(f(i as f32 / nu as f32, j as f32 / nv as f32));
            }
        }
        let at = |i: u32, j: u32| base + j * nu + i % nu;
        for j in 0..=nv {
            for i in 0..nu {
                wire.edges.push([at(i, j), at(i + 1, j)]);
                if j < nv {
                    wire.edges.push([at(i, j), at(i, j + 1)]);
                }
            }
        }
        // the faces too (task 051): the grid's quads as triangles, the seam column doubled for its UVs
        let sf = &mut wire.surface;
        let sbase = sf.positions.len() as u32;
        for j in 0..=nv {
            for i in 0..=nu {
                let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
                sf.positions.push(f(u % 1.0, v));
                sf.uvs.push([u, v]);
            }
        }
        let sat = |i: u32, j: u32| sbase + j * (nu + 1) + i;
        for j in 0..nv {
            for i in 0..nu {
                sf.triangles
                    .push([sat(i, j), sat(i + 1, j), sat(i + 1, j + 1)]);
                sf.triangles
                    .push([sat(i, j), sat(i + 1, j + 1), sat(i, j + 1)]);
            }
        }
    }
    fn tube(wire: &mut MaterialWire, c: [f32; 2], z: [f32; 2], r: [f32; 2], nu: u32, nv: u32) {
        surface(wire, nu, nv, |u, v| {
            let rad = r[0] + (r[1] - r[0]) * v;
            let (s, co) = (u * TAU).sin_cos();
            [
                c[0] + rad * co,
                c[1] + rad * 0.8 * s,
                z[0] + (z[1] - z[0]) * v,
            ]
        });
    }
    fn sphere(wire: &mut MaterialWire, c: [f32; 3], r: f32, from: f32, nu: u32, nv: u32) {
        surface(wire, nu, nv, |u, v| {
            let lat = from + (PI / 2.0 - from) * v;
            let (s, co) = (u * TAU).sin_cos();
            [
                c[0] + r * lat.cos() * co,
                c[1] + r * lat.cos() * s,
                c[2] + r * lat.sin(),
            ]
        });
    }
    let new = |name: &str| MaterialWire {
        name: name.into(),
        ..Default::default()
    };
    let mut skin = new("Skin");
    sphere(&mut skin, [0.0, 0.0, 1.62], 0.12, -PI / 2.0, 16, 10);
    tube(&mut skin, [0.0, 0.0], [1.42, 1.5], [0.05, 0.045], 10, 1);
    tube(&mut skin, [0.0, 0.0], [0.88, 1.0], [0.15, 0.15], 16, 2);
    for x in [-0.08, 0.08] {
        tube(&mut skin, [x, 0.0], [0.05, 0.9], [0.05, 0.07], 10, 6);
    }
    let mut cloth = new("Cloth");
    tube(&mut cloth, [0.0, 0.0], [1.0, 1.42], [0.16, 0.18], 16, 5);
    for side in [-1.0f32, 1.0] {
        surface(&mut cloth, 10, 6, |u, v| {
            let (s, co) = (u * TAU).sin_cos();
            let x = side * (0.2 + 0.32 * v);
            [x, 0.045 * co, 1.36 - 0.2 * v + 0.045 * s]
        });
    }
    let mut hair = new("Hair");
    sphere(&mut hair, [0.0, 0.01, 1.63], 0.13, -0.2, 18, 6);
    // the bone weights (task 114): by height, the hair's lower half (back and below) to Hair_1 and Hair_2
    let bones = ["Hips", "Spine", "Head", "Hair_Root", "Hair_1", "Hair_2"];
    let weigh = |wire: &mut MaterialWire, by: &dyn Fn([f32; 3]) -> [(u16, u8); 4]| {
        wire.weights = avipack_core::model::wireframe::Weights {
            bones: bones.iter().map(|b| b.to_string()).collect(),
            points: wire.positions.iter().map(|p| by(*p)).collect(),
        };
    };
    let none = avipack_core::model::wireframe::NO_BONE;
    let one = |b: u16| [(b, 255), (none, 0), (none, 0), (none, 0)];
    let two = |a: u16, b: u16, wa: u8| [(a, wa), (b, 255 - wa), (none, 0), (none, 0)];
    let body = move |p: [f32; 3]| match p[2] {
        z if z < 1.0 => one(0),
        z if z < 1.45 => one(1),
        _ => one(2),
    };
    weigh(&mut skin, &body);
    weigh(&mut cloth, &body);
    weigh(&mut hair, &move |p: [f32; 3]| match p[2] {
        z if z > 1.68 => one(3),
        z if z > 1.62 => two(3, 4, 128),
        z if z > 1.58 => one(4),
        _ => two(4, 5, 64),
    });
    // the shape keys of `Body` (task 103): the jacket's vertices; `Jacket_off` pulls the jacket in, `Smile` moves
    // a few of them up
    let body = avipack_core::model::wireframe::KeyMesh {
        mesh: "Body".into(),
        positions: cloth.positions.clone(),
        edges: cloth.edges.clone(),
        keys: vec![
            avipack_core::model::wireframe::KeyShape {
                name: "Jacket_off".into(),
                moved: cloth
                    .positions
                    .iter()
                    .enumerate()
                    .map(|(i, p)| (i as u32, [-0.3 * p[0], -0.3 * p[1], 0.0]))
                    .collect(),
            },
            avipack_core::model::wireframe::KeyShape {
                name: "Smile".into(),
                moved: (0..8).map(|i| (i, [0.0, 0.0, 0.02])).collect(),
            },
        ],
    };
    Wireframe {
        keys: vec![body],
        materials: vec![skin, cloth, hair],
    }
}

/// An additional model's preview for the UI tests (task 050): a hat, a little too high above the sample's head.
#[cfg(test)]
pub fn sample_additional_wireframe() -> avipack_core::model::wireframe::Wireframe {
    use avipack_core::model::wireframe::{MaterialWire, Wireframe};
    let mut hat = MaterialWire {
        name: "HatMat".into(),
        ..Default::default()
    };
    let n = 16u32;
    for (z, r) in [(1.8f32, 0.18f32), (1.8, 0.11), (1.95, 0.1)] {
        let base = hat.positions.len() as u32;
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            hat.positions.push([r * a.cos(), r * a.sin(), z]);
            hat.edges.push([base + i, base + (i + 1) % n]);
        }
    }
    for i in 0..n {
        hat.edges.push([n + i, 2 * n + i]);
    }
    // its faces too (task 054): the brim, the crown and a flat top, the seam column doubled for its UVs
    let rings = [(1.8f32, 0.18f32), (1.8, 0.11), (1.95, 0.1)];
    let sf = &mut hat.surface;
    for (k, (z, r)) in rings.iter().enumerate() {
        for i in 0..=n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            sf.positions.push([r * a.cos(), r * a.sin(), *z]);
            sf.uvs.push([i as f32 / n as f32, k as f32 / 3.0]);
        }
    }
    let at = |k: u32, i: u32| k * (n + 1) + i;
    for k in 0..2 {
        for i in 0..n {
            sf.triangles
                .push([at(k, i), at(k, i + 1), at(k + 1, i + 1)]);
            sf.triangles
                .push([at(k, i), at(k + 1, i + 1), at(k + 1, i)]);
        }
    }
    let top = sf.positions.len() as u32;
    sf.positions.push([0.0, 0.0, 1.95]);
    sf.uvs.push([0.5, 1.0]);
    for i in 0..n {
        sf.triangles.push([at(2, i), at(2, i + 1), top]);
    }
    Wireframe {
        keys: Vec::new(),
        materials: vec![hat],
    }
}

/// A small avatar for the UI tests: two meshes with materials, shape keys in sections and an armature.
#[cfg(test)]
pub fn sample_derived() -> DerivedData {
    DerivedData::from_json(
        r#"{
        "formatVersion": 1,
        "model": {
            "kind": "blend",
            "armature": {"name": "Armature", "bones": [
                {"name": "Hips", "head": [0, 0, 0.95], "axes": [[1, 0, 0], [0, 0, 1]]},
                {"name": "Spine", "parent": "Hips", "head": [0, 0, 1.15], "axes": [[1, 0, 0], [0, 0, 1]]},
                {"name": "Head", "parent": "Spine", "head": [0, 0, 1.48], "axes": [[1, 0, 0], [0, 0, 1]]},
                {"name": "Hair_Root", "parent": "Head", "head": [0, 0.02, 1.7],
                 "axes": [[1, 0, 0], [0, 0.6, -0.8]]},
                {"name": "Hair_1", "parent": "Hair_Root", "head": [0, 0.08, 1.62],
                 "axes": [[1, 0, 0], [0, 0.6, -0.8]]},
                {"name": "Hair_2", "parent": "Hair_1", "head": [0, 0.14, 1.54],
                 "axes": [[1, 0, 0], [0, 0.6, -0.8]]}
            ]},
            "meshes": [
                {"name": "Body", "materialSlots": ["Skin", "Cloth"], "vertices": 1200, "triangles": 2000,
                 "uvLayers": ["UVMap"], "shapeKeys": [
                    {"name": "vrc.v_aa", "movesVertices": true},
                    {"name": "Blink", "movesVertices": true},
                    {"name": "Smile", "movesVertices": true},
                    {"name": "----- Outfit", "separator": true, "section": "Outfit"},
                    {"name": "Jacket_off", "section": "Outfit", "movesVertices": true}
                 ]},
                {"name": "Hair", "materialSlots": ["Hair"], "vertices": 400, "triangles": 600}
            ],
            "materials": [{"name": "Skin"}, {"name": "Cloth"}, {"name": "Hair"}]
        }
    }"#,
    )
    .expect("sample derived data")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::Job;
    use std::time::{Duration, Instant};

    fn run(deriver: impl Deriver + 'static, req: DeriveRequest) -> Result<DeriveResult, JobError> {
        let mut job = Job::spawn(Message::new("job-derive"), None, move |ctx| {
            deriver.derive(&req, ctx)
        });
        let start = Instant::now();
        loop {
            if let Some(r) = job.poll() {
                return r;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn request(inputs: InputSet, cache_dir: PathBuf) -> DeriveRequest {
        DeriveRequest {
            inputs,
            previous: Inputs::default(),
            previous_derived: None,
            avatar_name: "Avatar".into(),
            blender: None,
            painter: None,
            never_launch_painter: false,
            ask_before_painter: true,
            cache_dir,
            targets: Targets::BOTH,
            only: None,
        }
    }

    #[test]
    fn core_deriver_needs_a_model() {
        let r = run(CoreDeriver, request(InputSet::default(), PathBuf::new()));
        assert_eq!(
            r.unwrap_err(),
            JobError::Failed(Message::new("derive-error-no-model"))
        );
    }

    #[test]
    fn core_deriver_reports_a_missing_input() {
        let dir = tempfile::tempdir().unwrap();
        let inputs = InputSet {
            model: Some(dir.path().join("gone.blend")),
            ..Default::default()
        };
        let r = run(CoreDeriver, request(inputs, dir.path().join("cache")));
        assert!(
            matches!(r, Err(JobError::Failed(ref m)) if m.key == "derive-error-input"),
            "{r:?}"
        );
    }

    #[test]
    fn message_keys_are_translated() {
        let i18n = avipack_i18n::Localizer::new("en");
        let p = PathBuf::from("x");
        let c = derive::Count::of(0, 1);
        let steps = [
            Step::Hashing(p.clone(), c),
            Step::FindingBlender,
            Step::Model(p.clone(), c),
            Step::ModelUnchanged(p.clone(), c),
            Step::FindingPainter,
            Step::Painter(p.clone(), c),
            Step::Textures,
            Step::Texture(p.clone(), c),
            Step::UnityProject(p.clone()),
            Step::UnityProjectUnchanged(p.clone()),
            Step::Assigning,
        ];
        for s in &steps {
            let k = step_message(s).key;
            assert!(i18n.has(k), "{k}");
        }
        let errors = [
            DeriveError::NoModel,
            DeriveError::NoBlender,
            DeriveError::UnsupportedBlender {
                exe: p.clone(),
                version: "4.2".into(),
            },
            DeriveError::Model {
                path: p.clone(),
                source: ModelError::UnknownKind(p.clone()),
            },
            DeriveError::Input {
                path: p.clone(),
                source: avipack_core::storage::InputRecord::from_path(std::path::Path::new(
                    "/does/not/exist/x",
                ))
                .unwrap_err(),
            },
        ];
        for e in errors {
            let JobError::Failed(m) = job_error(e) else {
                panic!()
            };
            assert!(i18n.has(m.key), "{}", m.key);
        }
        let codes = avipack_core::model::WARNING_CODES
            .iter()
            .chain(avipack_core::derive::WARNING_CODES)
            .chain(avipack_core::model::export::WARNING_CODES)
            .chain(avipack_core::model::uv_discard::WARNING_CODES)
            .chain(avipack_core::model::additional::WARNING_CODES)
            .chain(avipack_core::model::additional::changes::WARNING_CODES)
            .chain(avipack_core::painter::codes::ALL)
            .chain(avipack_core::textures::assign::codes::ALL)
            .chain(avipack_core::textures::repack::codes::ALL)
            .chain(avipack_core::unity::poiyomi::codes::ALL)
            .chain(avipack_core::unity::prefab::codes::ALL)
            .chain(avipack_core::unity::quest::codes::ALL)
            .chain(avipack_core::resonite::codes::ALL)
            .chain(avipack_core::menu::codes::ALL);
        for k in codes {
            assert!(i18n.has(k), "{k} missing from locales/en");
        }
    }

    #[test]
    fn stub_hashes_inputs_and_warns() {
        let dir = tempfile::tempdir().unwrap();
        let model = dir.path().join("a.blend");
        let tex = dir.path().join("t.png");
        std::fs::write(&model, b"m").unwrap();
        std::fs::write(&tex, b"t").unwrap();
        let mut inputs = InputSet::default();
        inputs.add(model);
        inputs.add(tex);
        let stub = StubDeriver {
            tool_step: Duration::ZERO,
        };
        let r = run(stub, request(inputs, dir.path().join("cache"))).unwrap();
        assert_eq!(r.inputs.inputs.len(), 2);
        let codes: Vec<_> = r.derived.warnings.iter().map(|w| w.code.as_str()).collect();
        assert!(codes.contains(&avipack_core::textures::assign::codes::FILE_UNUSED));
    }
}
