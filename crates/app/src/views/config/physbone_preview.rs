//! The Bones preview (task 081, doc/ui/bones_preview.md, Bones preview): the model and the bones, the picked chain's bones (or the
//! picked collider's bone) in the accent colour with dots on the bones' heads, and its colliders as Unity or
//! Resonite gets them (`[ VRChat | Resonite ]`, only when the project is built for both): a capsule as a capsule or
//! as Resonite's row of spheres, a plane only for Unity. The lines come from
//! [`avipack_core::model::wireframe::rig`]; the view is the material preview's ([`wire_view`]).
//!
//! The model is drawn whole (every edge the preview file has, not the thinned faint copy the other previews put
//! behind). For a picked chain, a depth slider (task 114) picks the bones that far below the chain's root, and the
//! model's lines take their weight paint: grey with no weight, up to #ffd700 at full weight. A slow dance can be
//! played (task 117, [`dance`]): the bones are posed and the model moves with them by its weights. On Resonite the
//! chain is simulated (task 115, [`swing`]) and the model's hair or ears follow the simulated bones; VRChat's
//! PhysBones are not simulated (the chain moves rigidly with its parent).
//!
//! Everything about colliders is drawn in [`COLLIDER_COLOR`] (task 119): the shown colliders at full strength, the
//! avatar's other colliders faintly, and the handles that edit them ([`collider_gizmo`]). Two checkboxes show or
//! hide the colliders and the picked chain's bone radius (VRChat: a capsule along each bone segment; Resonite: a
//! sphere a bone, the simulated places).

use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};

use avipack_core::config::{
    ColliderShape, PbCurveField, PhysBoneChain, PhysBoneCollider, Platform,
};
use avipack_core::derived::Armature;
use avipack_core::model::wireframe::dance::{self, Affine, Dance};
use avipack_core::model::wireframe::rig::{self, Rig};
use avipack_core::model::wireframe::swing::{self, Swing};
use avipack_core::model::wireframe::{Bounds, MaterialWire, View};
use avipack_core::unity::meta::HumanoidMap;
use eframe::egui::{self, Color32, Rect, Vec2, pos2};

use super::collider_gizmo::{self, COLLIDER_COLOR, Gizmo, Labels, Target};
use super::{Ctx, platform_key};
use crate::views::wire_view::{self, Layer, Overlay, Scene, WireView};
use crate::widgets::{self, Dropdown, MenuEntry, SegItem};

/// The smallest half size of the framed box, in metres (a lone sphere on a finger is still seen in its place).
const MIN_HALF: f32 = 0.12;
/// The weight paint's colour at full weight.
pub const WEIGHT_COLOR: Color32 = Color32::from_rgb(0xff, 0xd7, 0x00);
/// The weight paint's steps (each its own colour between the model's grey and [`WEIGHT_COLOR`]).
pub const WEIGHT_STEPS: usize = 8;
/// How strongly the whole model is drawn (a little more than the other previews' faint copy: it is the subject).
const MODEL_ALPHA: f32 = 0.3;
/// Most simulation steps a frame catches up (a slow frame doesn't stall the app).
const MAX_STEPS: usize = 6;
/// The depth slider's width.
const DEPTH_SLIDER_WIDTH: f32 = 140.0;
/// The dots on the bones' heads, radius in points: the highlighted bones', the others'.
const DOT: f32 = 3.5;
const DOT_SMALL: f32 = 2.0;
/// How strongly the avatar's other colliders are drawn (the shown ones are at full strength).
const OTHERS_ALPHA: f32 = 0.3;
/// How strongly the bones' radius is drawn (in the accent colour: the bones', not a collider's).
const RADIUS_ALPHA: f32 = 0.45;

/// What the preview shows: the picked chain or collider.
pub struct Subject<'a> {
    /// The chain's root bone or the collider's name.
    pub name: String,
    /// Tells the picks apart (a new pick frames the view again).
    pub key: String,
    /// The bones to highlight.
    pub bones: BTreeSet<String>,
    pub colliders: Vec<&'a PhysBoneCollider>,
    /// Each of `colliders`' index in the config's colliders (for the handles' edits).
    pub indices: Vec<usize>,
    /// The avatar's other colliders (drawn faintly).
    pub others: Vec<&'a PhysBoneCollider>,
    /// The picked chain (none for a collider or nothing picked).
    pub chain: Option<&'a PhysBoneChain>,
    /// The chain's bones by depth below its root (the root alone first).
    pub depths: Vec<Vec<String>>,
}

/// A collider changed by a drag on its handles: its index in the config's colliders and its new shape and offset.
#[derive(Debug, Clone, PartialEq)]
pub struct ColliderEdit {
    pub index: usize,
    pub shape: ColliderShape,
    pub offset: [f32; 3],
}

/// The whole model as one wire, and its weights' bones in the armature.
struct Detail {
    key: u64,
    wire: MaterialWire,
    bones: Vec<Option<usize>>,
}

/// Some of the model's lines, with only the points they use: `src` is each point's index in the whole model.
struct Part {
    wire: MaterialWire,
    src: Vec<u32>,
}

/// The model's lines by weight for the bones of one depth.
struct Paint {
    key: u64,
    /// The lines with no weight.
    plain: Part,
    /// The lines with weight, by step (the last full weight).
    steps: Vec<Part>,
    /// The points are posed (not the rest pose).
    posed: bool,
}

/// A chain being simulated, and the key of what it was made from.
struct Simulated {
    key: u64,
    swing: Swing,
    /// Real time not yet stepped, seconds.
    behind: f32,
}

#[derive(Default)]
pub struct Preview {
    view: WireView,
    /// The platform picked in the switch (the project's only one when it is built for one).
    platform: Option<Platform>,
    /// The rest pose's lines (framing; drawn while nothing moves).
    rig: Option<(u64, Rig)>,
    /// The depth picked on the slider (kept across picks, cut to the chain's deepest).
    depth: usize,
    detail: Option<Detail>,
    paint: Option<Paint>,
    dance: Dance,
    playing: bool,
    /// Where in the dance it is, seconds (kept while paused).
    time: f32,
    humanoid: Option<(u64, HumanoidMap)>,
    simulated: Option<Simulated>,
    /// The other colliders' lines in the rest pose.
    others: Option<(u64, MaterialWire)>,
    /// The posed lines, armature and other colliders' lines drawn now (none in the rest pose).
    posed: Option<(Rig, Armature, MaterialWire)>,
    /// Counts the posed frames (the drawn lines change with each).
    frames: u64,
    skinned: Vec<[f32; 3]>,
    /// The colliders are hidden (the "Colliders" checkbox off; shown by default).
    hide_colliders: bool,
    /// The picked chain's bone radius is drawn (the "Bone radius" checkbox).
    bone_radius: bool,
    /// The collider whose move and size handles are shown (config index; task 119).
    active: Option<usize>,
    /// The collider handle being dragged.
    gizmo_drag: Option<(usize, collider_gizmo::Handle)>,
    /// Where the collider handles were drawn last, for the tests.
    handles: Vec<(usize, collider_gizmo::Handle, egui::Pos2)>,
    /// The framed box kept while a handle is dragged (the view holds still).
    held_frame: Option<Bounds>,
    /// The lines drawn last: bones, highlighted, colliders, other colliders, bone radius.
    drawn: [usize; 5],
}

impl Preview {
    /// The lines drawn now (bones, highlighted, colliders), for the tests.
    #[cfg(test)]
    pub fn edges(&self) -> [usize; 3] {
        [self.drawn[0], self.drawn[1], self.drawn[2]]
    }

    /// The other colliders' and the bone radius's lines drawn now, for the tests.
    #[cfg(test)]
    pub fn extra_edges(&self) -> [usize; 2] {
        [self.drawn[3], self.drawn[4]]
    }

    /// Where the collider handles were drawn last (config index, handle, place), for the tests.
    #[cfg(test)]
    pub fn collider_handles(&self) -> Vec<(usize, collider_gizmo::Handle, egui::Pos2)> {
        self.handles.clone()
    }

    /// The model's lines with weight, per step of [`WEIGHT_STEPS`], for the tests.
    #[cfg(test)]
    pub fn weighted_edges(&self) -> Vec<usize> {
        self.paint.as_ref().map_or_else(Vec::new, |p| {
            p.steps.iter().map(|s| s.wire.edges.len()).collect()
        })
    }

    /// The simulated chain's bone places now (none while nothing is simulated), for the tests.
    #[cfg(test)]
    pub fn simulated(&self) -> Option<Vec<[f32; 3]>> {
        self.simulated.as_ref().map(|s| s.swing.positions())
    }

    /// The model's first point where it is drawn now, for the tests (it moves while a dance plays).
    #[cfg(test)]
    pub fn first_point(&self) -> Option<[f32; 3]> {
        self.paint
            .as_ref()
            .and_then(|p| p.plain.wire.positions.first().copied())
    }

    /// Returns the collider a handle changed this frame.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        subject: &Subject<'_>,
        outer: Vec2,
    ) -> Option<ColliderEdit> {
        let both = c.targets.has(Platform::Unity) && c.targets.has(Platform::Resonite);
        let mut platform = match self.platform {
            Some(p) if c.targets.has(p) => p,
            _ if c.targets.has(Platform::Unity) => Platform::Unity,
            _ => Platform::Resonite,
        };
        let title = c.tr_args("physbone-preview", &[("name", subject.name.clone())]);
        let hint = c.tr("physbone-preview-hint");
        self.pick(c, subject, platform);
        let deepest = subject.depths.len().saturating_sub(1);
        self.depth = self.depth.min(deepest);
        let has_bones = c.model().and_then(|m| m.armature.as_ref()).is_some();
        let mut edit = None;
        wire_view::boxed(ui, &c.metrics, title, hint.clone(), outer, |ui, size| {
            let under = wire_view::switch_row(ui, size, |ui| {
                if both {
                    let items = [Platform::Unity, Platform::Resonite]
                        .map(|p| SegItem::new(p, c.tr(platform_key(p))));
                    widgets::seg(ui, &mut platform, &items);
                }
                if has_bones {
                    self.dance_controls(ui, c);
                    let mut shown = !self.hide_colliders;
                    if widgets::checkbox(ui, &mut shown, c.tr("physbone-preview-colliders"))
                        .changed()
                    {
                        self.hide_colliders = !shown;
                        self.gizmo_drag = None;
                    }
                    if subject.chain.is_some() {
                        widgets::checkbox(
                            ui,
                            &mut self.bone_radius,
                            c.tr("physbone-preview-radius"),
                        );
                    }
                }
                wire_view::lens_switch(ui, c.i18n);
                let rig = self.rig.as_ref().map(|(_, r)| r)?;
                if !rig.dropped.is_empty() {
                    Some(c.tr_args(
                        "physbone-preview-dropped",
                        &[("colliders", rig.dropped.join(", "))],
                    ))
                } else if rig.unplaced {
                    Some(c.tr("physbone-preview-unplaced"))
                } else {
                    None
                }
            });
            let mut size = under.size;
            if subject.chain.is_some() && !subject.depths.is_empty() {
                size = self.depth_row(ui, c, subject, size);
            }
            edit = self.body(ui, c, subject, platform, &hint, size);
            under.note(ui, &c.palette);
        });
        self.platform = Some(platform);
        edit
    }

    /// The dance to play and Play / Pause.
    fn dance_controls(&mut self, ui: &mut egui::Ui, c: &Ctx) {
        // the procedural dances, then the motion-capture clips (task 120), each under a heading
        let mut entries: Vec<MenuEntry<Dance>> = Vec::new();
        for d in Dance::all() {
            let first = match d {
                Dance::Sway => Some("physbone-dance-group-simple"),
                Dance::Clip(0) => Some("physbone-dance-group-captured"),
                _ => None,
            };
            if let Some(key) = first {
                entries.push(MenuEntry::Group(c.tr(key)));
            }
            entries.push(MenuEntry::item(d, c.tr(d.key())));
        }
        let tip = c.tr("physbone-preview-dance-tip");
        let mut dance = self.dance;
        if Dropdown::new("dance", c.tr(dance.key()))
            .hover(&tip)
            .show(ui, &mut dance, &entries)
        {
            self.dance = dance;
            self.time = 0.0;
        }
        let (icon, key) = if self.playing {
            (widgets::Icon::Pause, "physbone-preview-pause")
        } else {
            (widgets::Icon::Play, "physbone-preview-play")
        };
        if widgets::button_icon(ui, icon, c.tr(key)).clicked() {
            self.playing = !self.playing;
        }
        if !self.playing
            && self.time > 0.0
            && widgets::link(ui, true, c.tr("physbone-preview-rest")).clicked()
        {
            self.time = 0.0;
        }
    }

    /// The depth slider (snaps to each depth) and the bones at that depth; returns the size left for the view.
    fn depth_row(&mut self, ui: &mut egui::Ui, c: &Ctx, subject: &Subject<'_>, size: Vec2) -> Vec2 {
        let deepest = subject.depths.len().saturating_sub(1);
        let weighted = c
            .wireframe
            .as_deref()
            .is_some_and(|w| w.materials.iter().any(|m| !m.weights.is_empty()));
        let under = wire_view::switch_row(ui, size, |ui| {
            let label = c.tr("physbone-preview-depth");
            ui.label(&label);
            ui.spacing_mut().slider_width = DEPTH_SLIDER_WIDTH;
            let r = ui.add_enabled(
                deepest > 0,
                egui::Slider::new(&mut self.depth, 0..=deepest)
                    .step_by(1.0)
                    .integer()
                    .show_value(false),
            );
            r.widget_info(|| egui::WidgetInfo::slider(true, self.depth as f64, label.clone()));
            if !weighted {
                // a warning: the data is missing, not a remark
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(c.tr("physbone-preview-no-weights"))
                            .color(c.palette.warning),
                    )
                    .truncate(),
                );
            } else if let Some(b) = subject.depths.get(self.depth) {
                let bones = c.tr_args(
                    "physbone-preview-depth-bones",
                    &[("depth", self.depth.to_string()), ("bones", b.join(", "))],
                );
                wire_view::row_text(ui, &c.palette, bones);
            }
            None
        });
        under.size
    }

    /// The whole model (the meshes On), made again when the data or the meshes change.
    fn detail(&mut self, c: &Ctx, arm: Option<&Armature>) {
        let Some(model) = c.wireframe.as_deref() else {
            self.detail = None;
            return;
        };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (c.revision, c.off_key(), model.materials.len()).hash(&mut h);
        (model as *const _ as usize).hash(&mut h);
        let key = h.finish();
        if self.detail.as_ref().is_some_and(|d| d.key == key) {
            return;
        }
        let mut wire = MaterialWire {
            name: "model".into(),
            ..Default::default()
        };
        for m in &model.materials {
            wire.append(m);
        }
        let bones = arm.map_or_else(Vec::new, |a| dance::bone_indices(&wire.weights, a));
        self.detail = Some(Detail { key, wire, bones });
    }

    /// The model's lines by weight for the bones at the picked depth (none without a chain), made again when they or
    /// the model change.
    fn paint(&mut self, subject: &Subject<'_>) {
        let Some(detail) = self.detail.as_ref() else {
            self.paint = None;
            return;
        };
        let none = Vec::new();
        let bones = match subject.chain {
            Some(_) => subject.depths.get(self.depth).unwrap_or(&none),
            None => &none,
        };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (detail.key, bones).hash(&mut h);
        let key = h.finish();
        if self.paint.as_ref().is_none_or(|p| p.key != key) {
            self.paint = Some(paint(&detail.wire, bones, key));
        }
    }

    /// The humanoid bones (for the dances), worked out again only when the data changes.
    fn humanoid(&mut self, c: &Ctx, arm: &Armature) -> &HumanoidMap {
        if self.humanoid.as_ref().is_none_or(|(k, _)| *k != c.revision) {
            self.humanoid = Some((c.revision, dance::humanoid(arm)));
        }
        &self.humanoid.as_ref().expect("set above").1
    }

    /// Moves the dance and the simulation on to now and poses the bones and the model; returns whether something
    /// still moves (to draw again).
    fn animate(
        &mut self,
        ui: &egui::Ui,
        c: &Ctx,
        subject: &Subject<'_>,
        platform: Platform,
    ) -> bool {
        let Some(arm) = c.model().and_then(|m| m.armature.as_ref()) else {
            self.simulated = None;
            self.posed = None;
            return false;
        };
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        if self.playing {
            self.time = (self.time + dt) % (self.dance.period() * 1000.0);
        }
        let dancing = self.playing || self.time > 0.0;
        let pose: Vec<Affine> = if dancing {
            let map = self.humanoid(c, arm).clone();
            dance::pose(arm, &map, self.dance, self.time)
        } else {
            Vec::new()
        };
        // Resonite: the chain simulated; it settles while the avatar stands still
        let mut moving = self.playing;
        let mut chain_pose: Vec<(usize, Affine)> = Vec::new();
        match (subject.chain, platform) {
            (Some(chain), Platform::Resonite) => {
                let mut h = std::collections::hash_map::DefaultHasher::new();
                (c.revision, &subject.key).hash(&mut h);
                format!("{chain:?}{:?}", subject.colliders).hash(&mut h);
                let key = h.finish();
                if self.simulated.as_ref().is_none_or(|s| s.key != key) {
                    self.simulated =
                        Swing::new(arm, chain, &subject.colliders).map(|swing| Simulated {
                            key,
                            swing,
                            behind: 0.0,
                        });
                }
                if let Some(sim) = self.simulated.as_mut() {
                    if self.playing || !sim.swing.settled() {
                        sim.behind += dt;
                        let mut n = 0;
                        while sim.behind >= swing::DT && n < MAX_STEPS {
                            sim.swing.step(&pose);
                            sim.behind -= swing::DT;
                            n += 1;
                        }
                        if n == MAX_STEPS {
                            sim.behind = 0.0;
                        }
                        moving = true;
                    }
                    chain_pose = sim.swing.transforms(&pose);
                }
            }
            _ => self.simulated = None,
        }
        let simulated = self.simulated.is_some()
            && chain_pose.iter().any(|(i, a)| {
                let rest = pose.get(*i).copied().unwrap_or(Affine::IDENTITY);
                a.t.iter().zip(rest.t).any(|(x, y)| (x - y).abs() > 1e-6)
                    || a.r
                        .iter()
                        .flatten()
                        .zip(rest.r.iter().flatten())
                        .any(|(x, y)| (x - y).abs() > 1e-6)
            });
        if !dancing && !simulated {
            if self.posed.take().is_some() {
                self.frames += 1;
            }
            self.pose_model(None);
            return moving;
        }
        let mut full = if pose.is_empty() {
            vec![Affine::IDENTITY; arm.bones.len()]
        } else {
            pose
        };
        for (i, a) in chain_pose {
            // the chain's bones as simulated
            if let Some(slot) = full.get_mut(i) {
                *slot = a;
            }
        }
        let posed_arm = posed(arm, &full);
        let lines = rig::rig(
            &posed_arm,
            |b| subject.bones.contains(b),
            &subject.colliders,
            platform,
        );
        let others = rig::rig(&posed_arm, |_| false, &subject.others, platform).colliders;
        self.posed = Some((lines, posed_arm, others));
        self.pose_model(Some(&full));
        self.frames += 1;
        moving
    }

    /// The model's points posed by `pose` (none: the rest pose).
    fn pose_model(&mut self, pose: Option<&[Affine]>) {
        let (Some(detail), Some(paint)) = (self.detail.as_ref(), self.paint.as_mut()) else {
            return;
        };
        let source: &[[f32; 3]] = match pose {
            Some(p) => {
                dance::skin(
                    &detail.wire.positions,
                    &detail.wire.weights,
                    &detail.bones,
                    p,
                    &mut self.skinned,
                );
                &self.skinned
            }
            None if paint.posed => &detail.wire.positions,
            None => return,
        };
        for part in std::iter::once(&mut paint.plain).chain(paint.steps.iter_mut()) {
            for (p, &s) in part.wire.positions.iter_mut().zip(&part.src) {
                *p = source[s as usize];
            }
        }
        paint.posed = pose.is_some();
    }

    /// Builds the rest pose's lines again when the pick, the colliders, the platform or the data changed.
    fn pick(&mut self, c: &Ctx, subject: &Subject<'_>, platform: Platform) {
        let Some(arm) = c.model().and_then(|m| m.armature.as_ref()) else {
            self.rig = None;
            self.others = None;
            return;
        };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (c.revision, platform as u8).hash(&mut h);
        format!("{:?}", subject.others).hash(&mut h);
        let key = h.finish();
        if self.others.as_ref().is_none_or(|(k, _)| *k != key) {
            let lines = rig::rig(arm, |_| false, &subject.others, platform).colliders;
            self.others = Some((key, lines));
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (c.revision, &subject.key, &subject.bones, platform as u8).hash(&mut h);
        format!("{:?}", subject.colliders).hash(&mut h);
        let key = h.finish();
        if self.rig.as_ref().is_some_and(|(k, _)| *k == key) {
            return;
        }
        let rig = rig::rig(
            arm,
            |b| subject.bones.contains(b),
            &subject.colliders,
            platform,
        );
        self.rig = Some((key, rig));
    }

    fn body(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        subject: &Subject<'_>,
        platform: Platform,
        hint: &str,
        size: Vec2,
    ) -> Option<ColliderEdit> {
        let arm = c.model().and_then(|m| m.armature.as_ref());
        self.detail(c, arm);
        self.paint(subject);
        let moving = self.animate(ui, c, subject, platform);
        if moving {
            ui.ctx().request_repaint();
        }
        let (p, m) = (&c.palette, &c.metrics);
        let Some((key, rest)) = self.rig.as_ref() else {
            self.drawn = [0; 5];
            self.handles.clear();
            self.view
                .placeholder(ui, p, m, size, &c.tr("physbone-preview-no-bones"), None);
            return None;
        };
        // framed on what is picked, else on every bone (in the rest pose: the view holds still while it moves);
        // kept while a collider handle is dragged, so the view does not chase the collider
        let picked = [&rest.highlighted, &rest.colliders]
            .into_iter()
            .filter_map(MaterialWire::bounds)
            .reduce(wire_view::union);
        let framed = match self.held_frame {
            Some(f) if self.gizmo_drag.is_some() => Some(f),
            _ => picked.or_else(|| rest.bones.bounds()).map(at_least),
        };
        let Some(frame) = framed else {
            self.drawn = [0; 5];
            self.handles.clear();
            self.view
                .placeholder(ui, p, m, size, &c.tr("physbone-preview-no-bones"), None);
            return None;
        };
        self.held_frame = Some(frame);
        let grey = p.muted.gamma_multiply(MODEL_ALPHA);
        let mut layers = Vec::new();
        if let Some(paint) = self.paint.as_ref() {
            layers.push(Layer {
                wire: &paint.plain.wire,
                color: grey,
                offset: [0.0; 3],
            });
            for (k, part) in paint.steps.iter().enumerate() {
                layers.push(Layer {
                    wire: &part.wire,
                    color: lerp(grey, WEIGHT_COLOR, (k + 1) as f32 / WEIGHT_STEPS as f32),
                    offset: [0.0; 3],
                });
            }
        }
        let empty = MaterialWire::default();
        let (lines, drawn_arm, others): (&Rig, Option<&Armature>, &MaterialWire) =
            match self.posed.as_ref() {
                Some((r, a, o)) => (r, Some(a), o),
                None => (rest, arm, self.others.as_ref().map_or(&empty, |(_, o)| o)),
            };
        let radius = if self.bone_radius {
            self.radius_lines(subject, platform, drawn_arm)
        } else {
            MaterialWire::default()
        };
        let show = !self.hide_colliders;
        let mut wires = vec![
            (&lines.bones, p.text.gamma_multiply(0.5)),
            (&lines.highlighted, p.accent),
            (&radius, p.accent.gamma_multiply(RADIUS_ALPHA)),
        ];
        if show {
            wires.push((others, COLLIDER_COLOR.gamma_multiply(OTHERS_ALPHA)));
            wires.push((&lines.colliders, COLLIDER_COLOR));
        }
        self.drawn = [
            lines.bones.edges.len(),
            lines.highlighted.edges.len(),
            if show { lines.colliders.edges.len() } else { 0 },
            if show { others.edges.len() } else { 0 },
            radius.edges.len(),
        ];
        let radius_edges = radius.edges.len() as u64;
        for (wire, color) in wires {
            layers.push(Layer {
                wire,
                color,
                offset: [0.0; 3],
            });
        }
        let mut dots = Dots(Vec::new());
        if let Some(a) = drawn_arm {
            for b in &a.bones {
                let lit = subject.bones.contains(&b.name);
                dots.0.push(if lit {
                    (b.head, p.accent, DOT)
                } else {
                    (b.head, p.text.gamma_multiply(0.5), DOT_SMALL)
                });
            }
            // the highlighted ones on top
            dots.0.sort_by(|x, y| x.2.total_cmp(&y.2));
        }
        // the colliders the handles edit: shown, and as the platform gets them from their shape (none for a plane on
        // Resonite, nor for a collider with its own Resonite spheres there: the handles edit the shape's values)
        let mut targets: Vec<Target> = Vec::new();
        if show && let Some(a) = drawn_arm {
            for (k, &index) in subject.colliders.iter().zip(&subject.indices) {
                let resonite_own = platform == Platform::Resonite
                    && (k.spheres_used().is_some() || k.shape == ColliderShape::Plane);
                let Some(bone) = a.bones.iter().find(|b| b.name == k.bone) else {
                    continue;
                };
                if resonite_own {
                    continue;
                }
                let name = k.name.clone();
                let arg = |key: &str, extra: &[(&str, String)]| {
                    let mut args = vec![("name", name.clone())];
                    args.extend(extra.iter().map(|(a, v)| (*a, v.clone())));
                    c.tr_args(key, &args)
                };
                targets.push(Target {
                    index,
                    frame: rig::Frame::of(bone).0,
                    shape: k.shape.clone(),
                    offset: k.offset,
                    labels: Labels {
                        centre: arg("physbone-gizmo-centre", &[]),
                        moves: ["X", "Y", "Z"]
                            .map(|x| arg("physbone-gizmo-move", &[("axis", x.to_owned())])),
                        radius: arg("physbone-gizmo-radius", &[]),
                        height: arg("physbone-gizmo-height", &[]),
                    },
                });
            }
        }
        if targets.is_empty() {
            self.gizmo_drag = None;
        }
        let before: Vec<(ColliderShape, [f32; 3])> = targets
            .iter()
            .map(|t| (t.shape.clone(), t.offset))
            .collect();
        let label = c.tr_args("physbone-preview-label", &[("name", subject.name.clone())]);
        let scene = Scene {
            subject: &subject.key,
            // the model changes when a mesh is turned Off or On, the paint with the depth, the pose every frame
            content: *key
                ^ c.off_key()
                ^ self.others.as_ref().map_or(0, |(k, _)| *k).rotate_left(7)
                ^ (show as u64).rotate_left(13)
                ^ radius_edges.rotate_left(29)
                ^ self.paint.as_ref().map_or(0, |p| p.key)
                ^ self.frames.wrapping_mul(0x9E37_79B9_7F4A_7C15),
            // the picked bones or collider: a new depth moves the pivot to its bones
            frame,
            focus: None,
            layers: &layers,
            surfaces: &[],
            label: &label,
            hint,
        };
        let mut overlay = Both {
            dots,
            gizmo: Gizmo {
                targets: &mut targets,
                active: &mut self.active,
                drag: &mut self.gizmo_drag,
                handles: &mut self.handles,
            },
        };
        self.view.show_with(
            ui,
            p,
            m,
            size,
            &scene,
            |v| wire_view::describe(|k, a| c.tr_args(k, a), v),
            Some(&mut overlay),
        );
        targets
            .iter()
            .zip(before)
            .find(|(t, (shape, offset))| t.shape != *shape || t.offset != *offset)
            .map(|(t, _)| ColliderEdit {
                index: t.index,
                shape: t.shape.clone(),
                offset: t.offset,
            })
    }

    /// The picked chain's bones with their collision radius as `platform` uses it: VRChat a capsule along each bone
    /// segment (the PhysBone's Radius times its Radius curve at the bone's place along the chain), Resonite a sphere
    /// a bone where the simulation has it (`BaseBoneRadius` times the bone's radius modifier, virtual tips too).
    fn radius_lines(
        &self,
        subject: &Subject<'_>,
        platform: Platform,
        arm: Option<&Armature>,
    ) -> MaterialWire {
        let (Some(chain), Some(arm)) = (subject.chain, arm) else {
            return MaterialWire::default();
        };
        match platform {
            Platform::Resonite => self
                .simulated
                .as_ref()
                .map(|s| rig::bone_spheres(&s.swing.bone_spheres()))
                .unwrap_or_default(),
            Platform::Unity => {
                let deepest = subject.depths.len().saturating_sub(1).max(1) as f32;
                let place = |b: &str| {
                    subject
                        .depths
                        .iter()
                        .position(|d| d.iter().any(|x| x == b))
                        .map(|d| d as f32 / deepest)
                };
                rig::bone_capsules(arm, |b| {
                    place(b).map(|t| {
                        chain.settings.radius * chain.settings.curves.at(PbCurveField::Radius, t)
                    })
                })
            }
        }
    }
}

/// The bone dots and the collider handles over the view.
struct Both<'a> {
    dots: Dots,
    gizmo: Gizmo<'a>,
}

impl Overlay for Both<'_> {
    fn input(&mut self, ui: &egui::Ui, r: &egui::Response, view: &View, rect: Rect) -> bool {
        self.gizmo.input(ui, r, view, rect)
    }

    fn paint(&mut self, painter: &egui::Painter, view: &View, rect: Rect) {
        self.dots.paint(painter, view, rect);
        self.gizmo.paint(painter, view, rect);
    }
}

/// Dots on the bones' heads: place, colour, radius in points.
struct Dots(Vec<([f32; 3], Color32, f32)>);

impl Overlay for Dots {
    fn input(&mut self, _: &egui::Ui, _: &egui::Response, _: &View, _: Rect) -> bool {
        false
    }

    fn paint(&mut self, painter: &egui::Painter, view: &View, rect: Rect) {
        let pr = view.projector([rect.width(), rect.height()]);
        for (p, color, r) in &self.0 {
            if !pr.in_front(*p) {
                continue;
            }
            let q = pr.project(*p);
            painter.circle_filled(pos2(rect.min.x + q.x, rect.min.y + q.y), *r, *color);
        }
    }
}

/// `armature` with each bone moved by its transform in `pose` (heads and axes).
fn posed(armature: &Armature, pose: &[Affine]) -> Armature {
    let mut out = armature.clone();
    for (b, a) in out.bones.iter_mut().zip(pose) {
        b.head = a.apply(b.head);
        if let Some([x, y]) = b.axes {
            b.axes = Some([a.rotate(x), a.rotate(y)]);
        }
    }
    out
}

/// `model`'s lines split by their weight for `bones` (the mean of their two ends'), in [`WEIGHT_STEPS`] steps;
/// every line plain without bones.
fn paint(model: &MaterialWire, bones: &[String], key: u64) -> Paint {
    let pick = model.weights.pick(|b| bones.iter().any(|x| x == b));
    let mut plain = Vec::new();
    let mut steps: Vec<Vec<[u32; 2]>> = vec![Vec::new(); WEIGHT_STEPS];
    for e in &model.edges {
        let w = if bones.is_empty() {
            0.0
        } else {
            (model.weights.of(e[0] as usize, &pick) + model.weights.of(e[1] as usize, &pick)) / 2.0
        };
        match (w * WEIGHT_STEPS as f32).round() as usize {
            0 => plain.push(*e),
            s => steps[s.min(WEIGHT_STEPS) - 1].push(*e),
        }
    }
    let part = |name: &str, edges: Vec<[u32; 2]>| {
        let mut index = vec![u32::MAX; model.positions.len()];
        let mut src = Vec::new();
        let mut positions = Vec::new();
        let edges = edges
            .into_iter()
            .map(|e| {
                e.map(|v| {
                    let slot = &mut index[v as usize];
                    if *slot == u32::MAX {
                        *slot = positions.len() as u32;
                        positions.push(model.positions[v as usize]);
                        src.push(v);
                    }
                    *slot
                })
            })
            .collect();
        Part {
            wire: MaterialWire {
                name: name.into(),
                positions,
                edges,
                ..Default::default()
            },
            src,
        }
    };
    Paint {
        key,
        plain: part("plain", plain),
        steps: steps.into_iter().map(|e| part("weight", e)).collect(),
        posed: false,
    }
}

/// `a` turned toward `b` by `t` (0..=1), channel by channel.
fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

/// `b` grown around its centre to at least [`MIN_HALF`] each way.
fn at_least(b: Bounds) -> Bounds {
    let c = b.center();
    let half = [0, 1, 2].map(|i| ((b.max[i] - b.min[i]) / 2.0).max(MIN_HALF));
    Bounds {
        min: [0, 1, 2].map(|i| c[i] - half[i]),
        max: [0, 1, 2].map(|i| c[i] + half[i]),
    }
}
