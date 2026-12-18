//! The face (task 039; doc/resonite_avatar.md, face): voice and lip sync, the eyes, face tracking.
//!
//! - the Head Proxy's voice: `AudioOutput` with its `AvatarAudioOutputManager`, the voice range visual, the
//!   `VisemeAnalyzer` and the voice source assigners that point both at the wearer's voice on equip
//! - per mesh with viseme keys a `DirectVisemeDriver` (the config's visemes, read by the Head Proxy's analyser)
//! - the `Eye Manager` under the head: `EyeManager`, its data source and user assigners, `EyeRotationDriver` (a
//!   pivot slot per eye bone, the bone moved under it) and `EyeLinearDriver` (the config's blink keys)
//! - per mesh with face tracking keys an `AvatarExpressionDriver` (the config's `expression` purposes)
//!
//! Keys a toggle or slider already drives are left out (a value has one driver). Everything else keeps the
//! Avatar Creator's values ([`members`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::math::{IDENTITY, Pose, normalize, rotate};
use super::members::{self, Members, list, v};
use super::{FORWARD, UP, Writer, reference, refs};
use crate::config::{AvatarConfig, Eyelid, FaceExpression, ShapeKeyPurpose, Variant, Viseme};
use crate::resonite::Built;
use crate::resonite::record::{ComponentIds, M, SlotId};
use crate::unity::meta::{HumanBone, Limb, Side};

/// The `DirectVisemeDriver` / `VisemeAnalyzer` field of a viseme (VRChat's `sil` is `Silence`, `I` `ih`, ...).
pub fn viseme_field(v: Viseme) -> &'static str {
    match v {
        Viseme::Sil => "Silence",
        Viseme::Pp => "PP",
        Viseme::Ff => "FF",
        Viseme::Th => "TH",
        Viseme::Dd => "DD",
        Viseme::Kk => "kk",
        Viseme::Ch => "CH",
        Viseme::Ss => "SS",
        Viseme::Nn => "nn",
        Viseme::Rr => "RR",
        Viseme::Aa => "aa",
        Viseme::E => "E",
        Viseme::I => "ih",
        Viseme::O => "oh",
        Viseme::U => "ou",
    }
}

/// The blend shape weights the face drives, by built mesh (index in [`Built::meshes`]).
#[derive(Debug, Default)]
pub struct FaceKeys {
    /// Mesh -> (viseme field, weight ID), in viseme order.
    pub visemes: BTreeMap<usize, Vec<(&'static str, String)>>,
    /// `EyeLinearDriver` entries: (side `Left` / `Right` / `Combined`, weight ID).
    pub blink: Vec<(&'static str, String)>,
    /// Mesh -> (weight ID, expression), in config order.
    pub expressions: BTreeMap<usize, Vec<(String, FaceExpression)>>,
}

impl FaceKeys {
    /// The face keys of `config` in this package: a key on a mesh the variant removes acts on the clones shown in
    /// its place, a key the package doesn't have (or a toggle drives, `driven`) is left out.
    pub fn of(
        config: &AvatarConfig,
        variant: Option<&Variant>,
        built: &Built,
        driven: &BTreeSet<(String, String)>,
    ) -> FaceKeys {
        let weights = |mesh: &str, key: &str| -> Vec<(usize, String)> {
            config
                .acted_on(mesh, variant)
                .into_iter()
                .filter(|m| !driven.contains(&(m.clone(), key.to_owned())))
                .filter_map(|m| {
                    let i = built.meshes.iter().position(|b| b.name == m)?;
                    let b = &built.meshes[i];
                    let k = b.blendshapes.iter().position(|n| n == key)?;
                    let id = b.renderer.elements("BlendShapeWeights").get(k)?.clone();
                    Some((i, id))
                })
                .collect()
        };
        let mut out = FaceKeys::default();
        let mut eyelids: HashMap<Eyelid, String> = HashMap::new();
        for viseme in Viseme::ALL {
            for k in config
                .shape_keys
                .iter()
                .filter(|k| k.purpose == ShapeKeyPurpose::Viseme { viseme })
            {
                for (i, id) in weights(&k.mesh, &k.key) {
                    let list = out.visemes.entry(i).or_default();
                    // one key per viseme and mesh: the first
                    if !list.iter().any(|(f, _)| *f == viseme_field(viseme)) {
                        list.push((viseme_field(viseme), id));
                    }
                }
            }
        }
        for k in &config.shape_keys {
            match &k.purpose {
                ShapeKeyPurpose::Eyelid { eyelid } => {
                    if let Some((_, id)) = weights(&k.mesh, &k.key).into_iter().next() {
                        eyelids.entry(*eyelid).or_insert(id);
                    }
                }
                ShapeKeyPurpose::Expression { expression } => {
                    for (i, id) in weights(&k.mesh, &k.key) {
                        out.expressions
                            .entry(i)
                            .or_default()
                            .push((id, *expression));
                    }
                }
                _ => {}
            }
        }
        // per eye when both have a key, else the one key for both, else what there is
        let (l, r, both) = (
            eyelids.get(&Eyelid::BlinkLeft),
            eyelids.get(&Eyelid::BlinkRight),
            eyelids.get(&Eyelid::Blink),
        );
        out.blink = match (l, r, both) {
            (Some(l), Some(r), _) => vec![("Left", l.clone()), ("Right", r.clone())],
            (_, _, Some(b)) => vec![("Combined", b.clone())],
            _ => l
                .map(|l| ("Left", l.clone()))
                .into_iter()
                .chain(r.map(|r| ("Right", r.clone())))
                .collect(),
        };
        out
    }
}

/// `m` (a sync object) with some members replaced.
fn with(m: &M, changes: Vec<(&str, M)>) -> M {
    let M::Obj(members) = m else {
        panic!("not a sync object")
    };
    let mut members = members.clone();
    for (name, value) in changes {
        let slot = members
            .iter_mut()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("no member {name}"));
        slot.1 = value;
    }
    M::Obj(members)
}

/// The first element of the list member `name` (the creator's entry, the template for ours).
fn template(m: &Members, name: &str) -> M {
    match m.members.iter().find(|(n, _)| n == name) {
        Some((_, M::List(items))) if !items.is_empty() => items[0].clone(),
        _ => panic!("no template entry in {name}"),
    }
}

/// The IDs the head proxy's voice parts give each other.
pub struct Voice {
    /// The `VisemeAnalyzer`'s ID, taken before it is built (the face meshes' viseme drivers read it).
    pub analyzer: String,
    /// The voice range visual's slot and its renderer's `SimpleAwayIndicator.User`.
    visual: Option<(SlotId, ComponentIds)>,
}

impl Writer<'_> {
    /// The voice range visual under the Head Proxy (inactive; `AvatarVoiceRangeVisualizer` shows it): a sphere with
    /// the creator's intersect material and an away indicator. Returns the visual's away indicator's `User` (for
    /// the head proxy's user assigner).
    pub(super) fn voice_visual(&mut self, head_proxy: SlotId, fresnel: &str) -> String {
        let s = self.tree().add_slot(head_proxy, "Voice Range Visual");
        self.tree().set_active(s, false);
        let material = self.comp(
            s,
            "PBS_IntersectMetallic",
            members::pbs_intersect_metallic(),
        );
        let sphere = self.tree().id();
        let mut m = members::mesh_renderer();
        m.set("Mesh", reference(&sphere))
            .set("Materials", list(vec![reference(&material.id)]));
        let renderer = self
            .tree()
            .component(s, "MeshRenderer")
            .members(m)
            .finish_at(0);
        let mut m = members::simple_away_indicator();
        m.set("AwayMaterial", reference(fresnel))
            .set("Renderer", reference(&renderer.id));
        let away = self.comp(s, "SimpleAwayIndicator", m);
        // the sphere: the creator keeps it with the package's assets; here it sits on the visual's own slot
        self.tree()
            .component_with_id(s, "SphereMesh", sphere)
            .members(members::sphere_mesh())
            .finish();
        let user = away.member("User").unwrap_or_default().to_owned();
        self.voice.visual = Some((s, material));
        user
    }

    /// The Head Proxy's voice components, around its `AvatarPoseNode` (first) and `AvatarUserReferenceAssigner`
    /// (last), in the creator's order.
    pub(super) fn voice(&mut self, head_proxy: SlotId) {
        let analyzer_id = self.voice.analyzer.clone();
        // [PoseNode, UserReferenceAssigner] -> [PoseNode, VoiceSourceAssigner, AudioOutputManager, AudioOutput,
        // VoiceRangeVisualizer, VisemeAnalyzer, VoiceSourceAssigner, UserReferenceAssigner]
        let output = self
            .tree()
            .component(head_proxy, "AudioOutput")
            .members(members::audio_output())
            .finish_at(1);
        let analyzer = self
            .tree()
            .component_with_id(head_proxy, "VisemeAnalyzer", analyzer_id)
            .members(members::viseme_analyzer())
            .finish_at(2);
        self.parts.audio_output = output.id.clone();
        self.parts.analyzer = analyzer.clone();
        let mut m = members::avatar_voice_source_assigner();
        m.set(
            "TargetReference",
            reference(output.member("Source").expect("AudioOutput.Source")),
        );
        self.tree()
            .component(head_proxy, "CommonAvatar.AvatarVoiceSourceAssigner")
            .members(m)
            .finish_at(1);
        let mut m = members::avatar_audio_output_manager();
        m.set("AudioOutput", reference(&output.id));
        self.tree()
            .component(head_proxy, "CommonAvatar.AvatarAudioOutputManager")
            .members(m)
            .finish_at(2);
        let mut m = members::avatar_voice_range_visualizer();
        m.set("AudioOutput", reference(&output.id));
        if let Some((visual, material)) = self.voice.visual.take() {
            let scale = self.built.builder.tree.fields(visual).scale.clone();
            m.set("VisualRoot", reference(&self.slot_id(visual)))
                .set("_visualSize", reference(&scale))
                .set(
                    "_visualColor",
                    reference(material.member("EmissiveColor").expect("EmissiveColor")),
                );
        }
        self.tree()
            .component(head_proxy, "CommonAvatar.AvatarVoiceRangeVisualizer")
            .members(m)
            .finish_at(4);
        let mut m = members::avatar_voice_source_assigner();
        m.set(
            "TargetReference",
            reference(analyzer.member("Source").expect("VisemeAnalyzer.Source")),
        );
        self.tree()
            .component(head_proxy, "CommonAvatar.AvatarVoiceSourceAssigner")
            .members(m)
            .finish_at(6);
    }

    /// The `DirectVisemeDriver` of mesh `index` (none when it has no viseme keys): each viseme field drives its
    /// key's weight, read from the Head Proxy's analyser.
    pub(super) fn viseme_driver(&mut self, index: usize) {
        let Some(keys) = self.face.visemes.get(&index).cloned() else {
            return;
        };
        let mut m = members::direct_viseme_driver();
        m.set("Source", reference(&self.voice.analyzer));
        for (field, id) in &keys {
            m.set(field, reference(id));
        }
        let slot = self.built.meshes[index].slot;
        let ids = self.comp(slot, "DirectVisemeDriver", m);
        if let Some(id) = ids.member("StrengthMultiplier") {
            self.parts.viseme_strengths.push(id.to_owned());
        }
    }

    /// The `AvatarExpressionDriver` of mesh `index` (none when no key on it is driven by face tracking).
    pub(super) fn expression_driver(&mut self, index: usize) {
        let Some(keys) = self.face.expressions.get(&index).cloned() else {
            return;
        };
        let mut m = members::avatar_expression_driver();
        m.set(
            "ExpressionDrivers",
            list(
                keys.iter()
                    .map(|(id, e)| members::expression_entry(id, e.name()))
                    .collect(),
            ),
        );
        let slot = self.built.meshes[index].slot;
        self.comp(slot, "CommonAvatar.AvatarExpressionDriver", m);
    }

    /// The `Eye Manager` under the head and the eye pivots (the eye bones moved under them). Nothing when the rig
    /// has no eye bones (or eye look is off) and the config no blink keys.
    pub(super) fn eyes(&mut self, head: SlotId) {
        let eyes: Vec<(Side, SlotId)> = [Side::Left, Side::Right]
            .into_iter()
            .filter(|_| self.settings.eye_look)
            .filter_map(|s| self.rig.slot(HumanBone::Limb(s, Limb::Eye)).map(|e| (s, e)))
            .collect();
        if eyes.is_empty() && self.face.blink.is_empty() {
            return;
        }
        // the Eye Manager at the head proxy (the view position, turned like the proxy)
        let proxy = Pose {
            position: self.view,
            rotation: IDENTITY,
        };
        let manager_slot = self.child_at(head, "Eye Manager", proxy);
        let mut m = members::eye_manager();
        m.set("EyeReference", reference(&self.slot_id(manager_slot)));
        let manager = self.comp(manager_slot, "CommonAvatar.EyeManager", m);
        let mut m = members::avatar_eye_data_source_assigner();
        m.set(
            "TargetReference",
            reference(manager.member("EyeDataSource").expect("EyeDataSource")),
        );
        self.comp(manager_slot, "CommonAvatar.AvatarEyeDataSourceAssigner", m);
        let mut m = members::avatar_user_reference_assigner();
        m.set(
            "References",
            refs([manager.member("SimulatingUser").expect("SimulatingUser")]),
        );
        self.comp(manager_slot, "CommonAvatar.AvatarUserReferenceAssigner", m);

        // look: a pivot per eye at the eye bone, turned like the head; the bone keeps its pose under it. The driver
        // turns the pivot (its `Rotation`), from `ForwardDirection` / `Up`: the head proxy's axes in the head's
        // frame (the pivot's parent). The creator saved its pivots turned by the look of the moment.
        let head_rotation = self.rig.pose(head).rotation;
        if !eyes.is_empty() {
            let mut m = members::eye_rotation_driver();
            let entry = template(&m, "Eyes");
            let mut entries = Vec::new();
            for (side, eye) in &eyes {
                let eye_pose = self.rig.pose(*eye);
                let pivot_pose = Pose {
                    position: eye_pose.position,
                    rotation: head_rotation,
                };
                let name = match side {
                    Side::Left => "Left Eye Pivot",
                    Side::Right => "Right Eye Pivot",
                };
                let pivot = self.child_at(head, name, pivot_pose);
                let (_, _, eye_scale) = self.built.builder.tree.transform(*eye);
                let local = pivot_pose.local(eye_pose);
                self.tree().move_slot(*eye, pivot);
                self.tree()
                    .set_transform(*eye, local.position, local.rotation, eye_scale);
                let up = normalize(pivot_pose.local_dir(rotate(proxy.rotation, UP)));
                let forward = normalize(pivot_pose.local_dir(rotate(proxy.rotation, FORWARD)));
                let rotation = self.built.builder.tree.fields(pivot).rotation.clone();
                entries.push(with(
                    &entry,
                    vec![
                        ("Side", v(members::s(super::side_name(*side)))),
                        ("Root", reference(&self.slot_id(pivot))),
                        ("Up", v(members::fa(&up))),
                        ("ForwardDirection", v(members::fa(&forward))),
                        ("Rotation", reference(&rotation)),
                    ],
                ));
            }
            m.set("EyeManager", reference(&manager.id))
                .set("Eyes", list(entries));
            self.comp(manager_slot, "CommonAvatar.EyeRotationDriver", m);
        }

        // blinking: the config's blink keys close the eyes
        if !self.face.blink.is_empty() {
            let mut m = members::eye_linear_driver();
            let entry = template(&m, "Eyes");
            let entries = self
                .face
                .blink
                .iter()
                .map(|(side, id)| {
                    with(
                        &entry,
                        vec![
                            ("Side", v(members::s(side))),
                            ("OpenCloseTarget", reference(id)),
                        ],
                    )
                })
                .collect();
            m.set("EyeManager", reference(&manager.id))
                .set("Eyes", list(entries));
            self.comp(manager_slot, "CommonAvatar.EyeLinearDriver", m);
        }
    }
}

impl Voice {
    pub fn new(analyzer: String) -> Voice {
        Voice {
            analyzer,
            visual: None,
        }
    }
}
