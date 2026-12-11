//! The PhysBones preview (task 081, doc/ui.md, PhysBones preview): the bones over the faint model, the picked chain's
//! bones (or the picked collider's bone) in the accent colour, and its colliders as Unity or Resonite gets them
//! (`[ Unity | Resonite ]`, only when the project is built for both): a capsule as a capsule or as Resonite's row of
//! spheres, a plane only for Unity. The lines come from [`avipack_core::model::wireframe::rig`]; the view is the
//! material preview's ([`wire_view`]).

use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};

use avipack_core::config::{PhysBoneCollider, Platform};
use avipack_core::model::wireframe::rig::{self, Rig};
use avipack_core::model::wireframe::{Bounds, MaterialWire};
use eframe::egui::{self, Vec2};

use super::{Ctx, platform_key};
use crate::views::wire_view::{self, Layer, Scene, WireView};
use crate::widgets::{self, SegItem};

/// The smallest half size of the framed box, in metres (a lone sphere on a finger is still seen in its place).
const MIN_HALF: f32 = 0.12;

/// What the preview shows: the picked chain or collider.
pub struct Subject<'a> {
    /// The chain's root bone or the collider's name.
    pub name: String,
    /// Tells the picks apart (a new pick frames the view again).
    pub key: String,
    /// The bones to highlight.
    pub bones: BTreeSet<String>,
    pub colliders: Vec<&'a PhysBoneCollider>,
}

#[derive(Default)]
pub struct Preview {
    view: WireView,
    /// The platform picked in the switch (the project's only one when it is built for one).
    platform: Option<Platform>,
    rig: Option<(u64, Rig)>,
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
        wire_view::boxed(ui, &c.metrics, title, hint.clone(), outer, |ui, size| {
            let size = wire_view::switch_row(ui, &c.palette, size, |ui| {
                if both {
                    let items = [Platform::Unity, Platform::Resonite]
                        .map(|p| SegItem::new(p, c.tr(platform_key(p))));
                    widgets::seg(ui, &mut platform, &items);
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
            self.body(ui, c, subject, &hint, size);
        });
        self.platform = Some(platform);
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

    fn body(&mut self, ui: &mut egui::Ui, c: &Ctx, subject: &Subject<'_>, hint: &str, size: Vec2) {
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
        let mut layers = Vec::new();
        if let Some(model) = c.wireframe.as_deref() {
            layers.push(Layer {
                wire: &model.context,
                color: p.muted.gamma_multiply(wire_view::CONTEXT_ALPHA),
                offset: [0.0; 3],
            });
        }
        for (wire, color) in [
            (&rig.bones, p.text.gamma_multiply(0.5)),
            (&rig.highlighted, p.accent),
            (&rig.colliders, p.info),
        ] {
            layers.push(Layer {
                wire,
                color,
                offset: [0.0; 3],
            });
        }
        let label = c.tr_args("physbone-preview-label", &[("name", subject.name.clone())]);
        let scene = Scene {
            subject: &subject.key,
            // the faint model changes when a mesh is turned Off or On
            content: *key ^ c.off_key(),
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

/// `b` grown around its centre to at least [`MIN_HALF`] each way.
fn at_least(b: Bounds) -> Bounds {
    let c = b.center();
    let half = [0, 1, 2].map(|i| ((b.max[i] - b.min[i]) / 2.0).max(MIN_HALF));
    Bounds {
        min: [0, 1, 2].map(|i| c[i] - half[i]),
        max: [0, 1, 2].map(|i| c[i] + half[i]),
    }
}
