//! The material preview (task 049, doc/ui.md, material preview): the part of the model a material is on, as a
//! purple wireframe in a small 3D view, so a material without a telling name can still be recognised.
//!
//! The edges come from the derive step ([`avipack_core::model::wireframe`]); the rest of the model is drawn faintly
//! behind them. The view itself (drawing, camera, pointer and keys) is [`crate::views::wire_view`].
//!
//! A switch at the top (task 051) shows the material's faces filled with its base colour texture instead (shaded
//! plainly when it has none), with the faint model still around it.

use avipack_core::model::wireframe::{MaterialWire, ModelWireframe};
use eframe::egui::{self, Color32, RichText, Vec2};

use super::Ctx;
use crate::thumbnails::Thumb;
use crate::views::wire_view::{self, Layer, Scene, SurfaceLayer, WireView};
use crate::widgets::{self, SegItem};

/// The texture is shown at most this many pixels wide and high.
const TEXTURE_EDGE: u32 = 1024;

/// The preview's state: the material's view and the mesh built for it.
#[derive(Default)]
pub struct Preview {
    view: WireView,
    /// The faces filled with the texture instead of the wireframe (kept while the app runs).
    textured: bool,
}

impl Preview {
    /// The preview of `material` (whose base colour texture is `base_color`, if any), in a box of its own `outer`
    /// size (the box's title and border included); the switch and the view fill what the box leaves.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        material: &str,
        base_color: Option<&str>,
        outer: Vec2,
    ) {
        wire_view::boxed(
            ui,
            &c.metrics,
            c.tr_args("config-preview", &[("material", material.to_owned())]),
            c.tr("config-preview-hint"),
            outer,
            |ui, size| {
                let top = ui.cursor().top();
                let note = ui
                    .horizontal(|ui| {
                        let items = [
                            SegItem::new(false, c.tr("config-preview-wireframe")),
                            SegItem::new(true, c.tr("config-preview-texture")),
                        ];
                        widgets::seg(ui, &mut self.textured, &items);
                        let note = self
                            .textured
                            .then(|| texture_note(ui, c, base_color))
                            .flatten();
                        if let Some(note) = &note {
                            ui.label(RichText::new(note).color(c.palette.muted));
                        }
                    })
                    .response;
                let used = note.rect.bottom() - top + ui.spacing().item_spacing.y;
                let size = egui::vec2(size.x, (size.y - used).max(wire_view::MIN_HEIGHT / 2.0));
                self.body(ui, c, material, base_color, size)
            },
        );
    }

    fn body(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        material: &str,
        base_color: Option<&str>,
        size: Vec2,
    ) {
        let (p, m) = (&c.palette, &c.metrics);
        let Some(model) = c.wireframe.as_deref() else {
            self.view.placeholder(
                ui,
                p,
                m,
                size,
                &c.tr("config-preview-missing"),
                Some(&mut |ui| read_again(ui, c)),
            );
            return;
        };
        let Some((wire, frame)) = model
            .material(material)
            .and_then(|w| w.bounds().map(|b| (w, b)))
        else {
            self.view
                .placeholder(ui, p, m, size, &c.tr("config-preview-no-faces"), None);
            return;
        };
        let label = c.tr_args("config-preview-label", &[("material", material.to_owned())]);
        let hint = c.tr("config-preview-hint");
        let textured = self.textured && !wire.surface.is_empty();
        if self.textured && !textured {
            self.view.placeholder(
                ui,
                p,
                m,
                size,
                &c.tr("config-preview-no-surface"),
                Some(&mut |ui| read_again(ui, c)),
            );
            return;
        }
        let all = layers(model, wire, [p.accent, p.muted]);
        // textured: the faint model only, the faces drawn over it
        let layers = if textured { &all[..1] } else { &all[..] };
        let surface = textured.then(|| {
            let texture =
                match base_color.map(|path| c.thumbs.get(ui.ctx(), path.as_ref(), TEXTURE_EDGE)) {
                    Some(Thumb::Ready(t)) => Some(t.id()),
                    _ => None,
                };
            SurfaceLayer {
                surface: &wire.surface,
                texture,
                // white shows the texture as it is; without one, the faces in a light grey
                tint: if texture.is_some() {
                    Color32::WHITE
                } else {
                    p.text
                },
                offset: [0.0; 3],
            }
        });
        let scene = Scene {
            subject: material,
            content: c.revision,
            frame,
            layers,
            surface,
            label: &label,
            hint: &hint,
        };
        self.view.show(ui, p, m, size, &scene, |v| {
            wire_view::describe(|k, a| c.tr_args(k, a), v)
        });
    }
}

/// The "Read files again" button of a placeholder that asks for it; a click is started by the config view.
fn read_again(ui: &mut egui::Ui, c: &Ctx) -> bool {
    let clicked = crate::views::read_files_button(ui, c.i18n, c.read);
    if clicked {
        c.read_clicked.set(true);
    }
    clicked
}

/// A note beside the switch in texture mode: no base colour texture, still loading, or unreadable.
fn texture_note(ui: &egui::Ui, c: &Ctx, base_color: Option<&str>) -> Option<String> {
    let Some(path) = base_color else {
        return Some(c.tr("config-preview-no-texture"));
    };
    match c.thumbs.get(ui.ctx(), path.as_ref(), TEXTURE_EDGE) {
        Thumb::Ready(_) => None,
        Thumb::Loading => Some(c.tr("config-preview-texture-loading")),
        Thumb::Failed(e) => Some(c.tr_args("config-preview-texture-failed", &[("detail", e)])),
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
            ..Default::default()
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
                    read: Default::default(),
                    read_clicked: Default::default(),
                };
                let size = under_table_size(ui, &c);
                preview.ui(ui, &c, "B", None, size);
            });
            out.textures_delta.clear();
            meshes.push(preview.view.mesh().map(Arc::as_ptr));
        }
        assert!(meshes[0].is_some());
        assert_eq!(meshes[1], meshes[2]);
        assert_eq!(preview.view.view().unwrap().0, "B");
    }
}
