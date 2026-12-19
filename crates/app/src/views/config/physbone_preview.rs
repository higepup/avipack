//! The PhysBones preview (task 081, doc/ui.md, PhysBones preview): the bones over the faint model, the picked chain's
//! bones (or the picked collider's bone) in the accent colour, and its colliders as Unity or Resonite gets them
//! (`[ Unity | Resonite ]`, only when the project is built for both): a capsule as a capsule or as Resonite's row of
//! spheres, a plane only for Unity. The lines come from [`avipack_core::model::wireframe::rig`]; the view is the
//! material preview's ([`wire_view`]).
//!
//! For a picked chain, a depth slider over the view (task 114) picks the bones that far below the chain's root, and
//! the faint model's lines take their weight paint: grey with no weight, up to #ffd700 at full weight. On Resonite a
//! chain is simulated (task 115, [`swing`]): gravity bends it, and "Swing" sways the avatar so it lags and swings.
//! VRChat's PhysBones are not simulated.

use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};

use avipack_core::config::{PhysBoneChain, PhysBoneCollider, Platform};
use avipack_core::model::wireframe::rig::{self, Rig};
use avipack_core::model::wireframe::swing::{self, Swing};
use avipack_core::model::wireframe::{Bounds, MaterialWire};
use eframe::egui::{self, Color32, Vec2};

use super::{Ctx, platform_key};
use crate::views::wire_view::{self, Layer, Scene, WireView};
use crate::widgets::{self, SegItem};

/// The smallest half size of the framed box, in metres (a lone sphere on a finger is still seen in its place).
const MIN_HALF: f32 = 0.12;
/// The weight paint's colour at full weight.
pub const WEIGHT_COLOR: Color32 = Color32::from_rgb(0xff, 0xd7, 0x00);
/// The weight paint's steps (each its own colour between the faint grey and [`WEIGHT_COLOR`]).
pub const WEIGHT_STEPS: usize = 8;
/// The depth slider's width.
const DEPTH_SLIDER_WIDTH: f32 = 140.0;
/// Most simulation steps a frame catches up (a slow frame doesn't stall the app).
const MAX_STEPS: usize = 6;

/// What the preview shows: the picked chain or collider.
pub struct Subject<'a> {
    /// The chain's root bone or the collider's name.
    pub name: String,
    /// Tells the picks apart (a new pick frames the view again).
    pub key: String,
    /// The bones to highlight.
    pub bones: BTreeSet<String>,
    pub colliders: Vec<&'a PhysBoneCollider>,
    /// The picked chain (none for a collider or nothing picked).
    pub chain: Option<&'a PhysBoneChain>,
    /// The chain's bones by depth below its root (the root alone first).
    pub depths: Vec<Vec<String>>,
}

/// The faint model's lines by weight for the bones of one depth.
struct Paint {
    key: u64,
    /// The lines with no weight.
    plain: MaterialWire,
    /// The lines with weight, by step (the last full weight).
    steps: Vec<MaterialWire>,
}

/// A chain being simulated, and the key of what it was made from.
struct Simulated {
    key: u64,
    swing: Swing,
    /// Real time not yet stepped, seconds.
    behind: f32,
    /// Counts the steps (the drawn lines change with each).
    steps: u64,
}

#[derive(Default)]
pub struct Preview {
    view: WireView,
    /// The platform picked in the switch (the project's only one when it is built for one).
    platform: Option<Platform>,
    rig: Option<(u64, Rig)>,
    /// The depth picked on the slider (kept across picks, cut to the chain's deepest).
    depth: usize,
    paint: Option<Paint>,
    /// The avatar sways (Resonite).
    swaying: bool,
    simulated: Option<Simulated>,
}

impl Preview {
    /// The lines drawn now (bones, highlighted, colliders), for the tests.
    #[cfg(test)]
    pub fn edges(&self) -> [usize; 3] {
        self.rig.as_ref().map_or([0; 3], |(_, r)| {
            [
                r.bones.edges.len(),
                r.highlighted.edges.len(),
                r.colliders.edges.len(),
            ]
        })
    }

    /// The faint model's lines with weight, per step of [`WEIGHT_STEPS`], for the tests.
    #[cfg(test)]
    pub fn weighted_edges(&self) -> Vec<usize> {
        self.paint.as_ref().map_or_else(Vec::new, |p| {
            p.steps.iter().map(|w| w.edges.len()).collect()
        })
    }

    /// The simulated chain's bone places now (none while nothing is simulated), for the tests.
    #[cfg(test)]
    pub fn simulated(&self) -> Option<Vec<[f32; 3]>> {
        self.simulated.as_ref().map(|s| s.swing.positions())
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, c: &Ctx, subject: &Subject<'_>, outer: Vec2) {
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
        wire_view::boxed(ui, &c.metrics, title, hint.clone(), outer, |ui, size| {
            let mut size = wire_view::switch_row(ui, &c.palette, size, |ui| {
                if both {
                    let items = [Platform::Unity, Platform::Resonite]
                        .map(|p| SegItem::new(p, c.tr(platform_key(p))));
                    widgets::seg(ui, &mut platform, &items);
                }
                if platform == Platform::Resonite && subject.chain.is_some() {
                    widgets::checkbox(ui, &mut self.swaying, c.tr("physbone-preview-swing"))
                        .on_hover_text(c.tr("physbone-preview-swing-tip"));
                }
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
            if subject.chain.is_some() && !subject.depths.is_empty() {
                size = self.depth_row(ui, c, subject, size);
            }
            self.body(ui, c, subject, platform, &hint, size);
        });
        self.platform = Some(platform);
    }

    /// The depth slider (snaps to each depth) and the bones at that depth; returns the size left for the view.
    fn depth_row(&mut self, ui: &mut egui::Ui, c: &Ctx, subject: &Subject<'_>, size: Vec2) -> Vec2 {
        let deepest = subject.depths.len().saturating_sub(1);
        let weighted = c
            .wireframe
            .as_deref()
            .is_some_and(|w| !w.context.weights.is_empty());
        wire_view::switch_row(ui, &c.palette, size, |ui| {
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
                return Some(c.tr("physbone-preview-no-weights"));
            }
            subject.depths.get(self.depth).map(|b| {
                c.tr_args(
                    "physbone-preview-depth-bones",
                    &[("depth", self.depth.to_string()), ("bones", b.join(", "))],
                )
            })
        })
    }

    /// The faint model's lines by weight for the bones at the picked depth, made again when they or the model change.
    fn paint(&mut self, c: &Ctx, subject: &Subject<'_>) -> Option<&Paint> {
        let model = c.wireframe.as_deref()?;
        if subject.chain.is_none() || model.context.weights.is_empty() {
            self.paint = None;
            return None;
        }
        let bones = subject.depths.get(self.depth)?;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (c.revision, c.off_key(), bones, model.context.edges.len()).hash(&mut h);
        let key = h.finish();
        if self.paint.as_ref().is_none_or(|p| p.key != key) {
            self.paint = Some(paint(&model.context, bones, key));
        }
        self.paint.as_ref()
    }

    /// The simulated chain (Resonite), stepped up to now; none on Unity or without a chain.
    fn simulate(&mut self, ui: &egui::Ui, c: &Ctx, subject: &Subject<'_>, platform: Platform) {
        let arm = c.model().and_then(|m| m.armature.as_ref());
        let (Some(chain), Some(arm), Platform::Resonite) = (subject.chain, arm, platform) else {
            self.simulated = None;
            return;
        };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (c.revision, &subject.key).hash(&mut h);
        format!("{chain:?}{:?}", subject.colliders).hash(&mut h);
        let key = h.finish();
        if self.simulated.as_ref().is_none_or(|s| s.key != key) {
            self.simulated = Swing::new(arm, chain, &subject.colliders).map(|swing| Simulated {
                key,
                swing,
                behind: 0.0,
                steps: 0,
            });
        }
        let Some(sim) = self.simulated.as_mut() else {
            return;
        };
        let moving = self.swaying || !sim.swing.settled();
        if !moving {
            sim.behind = 0.0;
            return;
        }
        sim.behind += ui.input(|i| i.stable_dt).min(0.1);
        let mut n = 0;
        while sim.behind >= swing::DT && n < MAX_STEPS {
            sim.swing.step(self.swaying);
            sim.behind -= swing::DT;
            sim.steps += 1;
            n += 1;
        }
        if n == MAX_STEPS {
            sim.behind = 0.0;
        }
        ui.ctx().request_repaint();
    }

    /// Builds the lines again when the pick, the colliders, the platform or the data changed.
    fn pick(&mut self, c: &Ctx, subject: &Subject<'_>, platform: Platform) {
        let Some(arm) = c.model().and_then(|m| m.armature.as_ref()) else {
            self.rig = None;
            return;
        };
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
    ) {
        self.simulate(ui, c, subject, platform);
        self.paint(c, subject);
        let (p, m) = (&c.palette, &c.metrics);
        let Some((key, rig)) = self.rig.as_ref() else {
            self.view
                .placeholder(ui, p, m, size, &c.tr("physbone-preview-no-bones"), None);
            return;
        };
        // framed on what is picked, else on every bone
        let picked = [&rig.highlighted, &rig.colliders]
            .into_iter()
            .filter_map(MaterialWire::bounds)
            .reduce(wire_view::union);
        let Some(frame) = picked.or_else(|| rig.bones.bounds()).map(at_least) else {
            self.view
                .placeholder(ui, p, m, size, &c.tr("physbone-preview-no-bones"), None);
            return;
        };
        // the simulated chain swings with the avatar: everything else moves with it
        let sim = self.simulated.as_ref();
        let offset = sim.map_or([0.0; 3], |s| s.swing.offset());
        let swung = sim.map(|s| s.swing.lines());
        let grey = p.muted.gamma_multiply(wire_view::CONTEXT_ALPHA);
        let mut layers = Vec::new();
        match (self.paint.as_ref(), c.wireframe.as_deref()) {
            (Some(paint), _) => {
                layers.push(Layer {
                    wire: &paint.plain,
                    color: grey,
                    offset,
                });
                for (k, wire) in paint.steps.iter().enumerate() {
                    layers.push(Layer {
                        wire,
                        color: lerp(grey, WEIGHT_COLOR, (k + 1) as f32 / WEIGHT_STEPS as f32),
                        offset,
                    });
                }
            }
            (None, Some(model)) => layers.push(Layer {
                wire: &model.context,
                color: grey,
                offset,
            }),
            (None, None) => {}
        }
        let highlighted = swung.as_ref().unwrap_or(&rig.highlighted);
        for (wire, color, at) in [
            (&rig.bones, p.text.gamma_multiply(0.5), offset),
            (highlighted, p.accent, [0.0; 3]),
            (&rig.colliders, p.info, offset),
        ] {
            layers.push(Layer {
                wire,
                color,
                offset: at,
            });
        }
        let steps = sim.map_or(0, |s| s.steps);
        let label = c.tr_args("physbone-preview-label", &[("name", subject.name.clone())]);
        let scene = Scene {
            subject: &subject.key,
            // the faint model changes when a mesh is turned Off or On, the paint with the depth, the chain each step
            content: *key
                ^ c.off_key()
                ^ self.paint.as_ref().map_or(0, |p| p.key)
                ^ steps.wrapping_mul(0x9E37_79B9_7F4A_7C15),
            frame,
            layers: &layers,
            surfaces: &[],
            label: &label,
            hint,
        };
        self.view.show(ui, p, m, size, &scene, |v| {
            wire_view::describe(|k, a| c.tr_args(k, a), v)
        });
    }
}

/// `context`'s lines split by their weight for `bones` (the mean of their two ends'), in [`WEIGHT_STEPS`] steps.
fn paint(context: &MaterialWire, bones: &[String], key: u64) -> Paint {
    let pick = context.weights.pick(|b| bones.iter().any(|x| x == b));
    let empty = |name: &str| MaterialWire {
        name: name.into(),
        positions: context.positions.clone(),
        ..Default::default()
    };
    let mut plain = empty("plain");
    let mut steps: Vec<MaterialWire> = (0..WEIGHT_STEPS).map(|_| empty("weight")).collect();
    for e in &context.edges {
        let w = (context.weights.of(e[0] as usize, &pick)
            + context.weights.of(e[1] as usize, &pick))
            / 2.0;
        let step = (w * WEIGHT_STEPS as f32).round() as usize;
        match step {
            0 => plain.edges.push(*e),
            s => steps[s.min(WEIGHT_STEPS) - 1].edges.push(*e),
        }
    }
    Paint { key, plain, steps }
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
