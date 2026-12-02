//! The material preview (task 049, doc/ui.md, material preview): the part of the model a material is on, as a
//! purple wireframe in a small 3D view, so a material without a telling name can still be recognised.
//!
//! The edges come from the derive step ([`avipack_core::model::wireframe`]); the rest of the model is drawn faintly
//! behind them. The view itself (drawing, camera, pointer and keys) is [`crate::views::wire_view`].

use avipack_core::model::wireframe::{MaterialWire, ModelWireframe};
use eframe::egui::{self, Color32, Vec2};

use super::Ctx;
use crate::views::wire_view::{self, Layer, Scene, WireView};

/// The preview's state: the material's view and the mesh built for it.
#[derive(Default)]
pub struct Preview {
    view: WireView,
}

impl Preview {
    /// The preview of `material`, in a box of its own `outer` size (the box's title and border included); the
    /// view fills what the box leaves.
    pub fn ui(&mut self, ui: &mut egui::Ui, c: &Ctx, material: &str, outer: Vec2) {
        wire_view::boxed(
            ui,
            &c.metrics,
            c.tr_args("config-preview", &[("material", material.to_owned())]),
            c.tr("config-preview-hint"),
            outer,
            |ui, size| self.body(ui, c, material, size),
        );
    }

    fn body(&mut self, ui: &mut egui::Ui, c: &Ctx, material: &str, size: Vec2) {
        let (p, m) = (&c.palette, &c.metrics);
        let Some(model) = c.wireframe.as_deref() else {
            self.view
                .placeholder(ui, p, m, size, &c.tr("config-preview-missing"));
            return;
        };
        let Some((wire, frame)) = model
            .material(material)
            .and_then(|w| w.bounds().map(|b| (w, b)))
        else {
            self.view
                .placeholder(ui, p, m, size, &c.tr("config-preview-no-faces"));
            return;
        };
        let label = c.tr_args("config-preview-label", &[("material", material.to_owned())]);
        let hint = c.tr("config-preview-hint");
        let layers = layers(model, wire, [p.accent, p.muted]);
        let scene = Scene {
            subject: material,
            content: c.revision,
            frame,
            layers: &layers,
            label: &label,
            hint: &hint,
        };
        self.view.show(ui, p, m, size, &scene, |v| {
            wire_view::describe(|k, a| c.tr_args(k, a), v)
        });
    }
}

/// The model's context faintly, then the material's edges in `colors[0]`. `colors[1]` is the context's colour.
fn layers<'a>(
    model: &'a ModelWireframe,
    wire: &'a MaterialWire,
    colors: [Color32; 2],
) -> [Layer<'a>; 2] {
    [
        Layer {
            wire: &model.context,
            color: colors[1].gamma_multiply(wire_view::CONTEXT_ALPHA),
            offset: [0.0; 3],
        },
        Layer {
            wire,
            color: colors[0],
            offset: [0.0; 3],
        },
    ]
}

/// The box size of the preview under the materials table.
pub(super) fn under_table_size(ui: &egui::Ui, c: &Ctx) -> Vec2 {
    wire_view::inline_size(ui, &c.metrics)
}

#[cfg(test)]
mod tests {
    use super::*;
    use avipack_core::model::wireframe::{View, Wireframe};
    use eframe::egui::{Rect, pos2, vec2};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    fn square(name: &str) -> MaterialWire {
        MaterialWire {
            name: name.into(),
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 0.0, 1.0],
                [0.0, 0.0, 1.0],
            ],
            edges: vec![[0, 1], [1, 2], [2, 3], [3, 0]],
        }
    }

    fn model() -> ModelWireframe {
        ModelWireframe::from_files(vec![(
            Wireframe {
                materials: vec![square("A"), square("B")],
            },
            BTreeMap::new(),
        )])
    }

    #[test]
    fn every_edge_is_a_quad_inside_the_view() {
        let m = model();
        let wire = m.material("A").unwrap();
        let view = View::framed(wire.bounds().unwrap());
        let rect = Rect::from_min_size(pos2(50.0, 20.0), vec2(200.0, 160.0));
        let layers = layers(&m, wire, [Color32::RED, Color32::GRAY]);
        let mesh = wire_view::build(&layers, &view, rect, 1.0);
        // 8 context edges, 4 of the material
        assert_eq!(mesh.vertices.len(), 12 * 4);
        assert_eq!(mesh.indices.len(), 12 * 6);
        let bounds = rect.expand(1.0);
        assert!(mesh.vertices.iter().all(|v| bounds.contains(v.pos)));
        // the material's edges come last and are drawn in its colour (darker with depth), the context faint
        let last = mesh.vertices.last().unwrap().color;
        assert!(last.r() > 0 && last.g() == 0 && last.a() > 128, "{last:?}");
        let first = mesh.vertices[0].color;
        assert!(first.a() < 80, "{first:?}");
    }

    #[test]
    fn a_still_view_keeps_its_mesh() {
        let ctx = egui::Context::default();
        crate::theme::Theme::default().apply(&ctx);
        let i18n = avipack_i18n::Localizer::new("en");
        let thumbs = crate::thumbnails::Thumbnails::default();
        let wire = Arc::new(model());
        let mut preview = Preview::default();
        let mut meshes = Vec::new();
        for _ in 0..3 {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let c = Ctx {
                    i18n: &i18n,
                    palette: crate::theme::palette(ui),
                    metrics: crate::theme::metrics(ui.ctx()),
                    derived: None,
                    thumbs: &thumbs,
                    targets: Default::default(),
                    own_toggles: Default::default(),
                    revision: 0,
                    project_name: String::new(),
                    wireframe: Some(wire.clone()),
                };
                let size = under_table_size(ui, &c);
                preview.ui(ui, &c, "B", size);
            });
            out.textures_delta.clear();
            meshes.push(preview.view.mesh().map(Arc::as_ptr));
        }
        assert!(meshes[0].is_some());
        assert_eq!(meshes[1], meshes[2]);
        assert_eq!(preview.view.view().unwrap().0, "B");
    }
}
