//! The mesh preview (task 062, doc/ui/previews.md, mesh preview): the preview of the Textures page ([`super::material_preview`])
//! on the Meshes & variants page. It shows the picked mesh on the faint model, or the whole avatar as the Base or the
//! picked variant has it: the meshes it keeps, the picked one in the accent colour, the ones it leaves out faint.
//!
//! The same view, switches and looks as the material preview (`[ Mesh | Whole avatar ] [ Wireframe | Solid |
//! Texture ]`); the meshes are picked out of the per-material wireframes by the parts the derive wrote for them
//! ([`ModelWireframe::meshes`]).
//!
//! [`ModelWireframe::meshes`]: avipack_core::model::wireframe::ModelWireframe::meshes
//!
//! Meshes that are Off are not drawn (doc/ui/previews.md, previews leave Off meshes out): not kept, and not in the faint
//! model behind ([`Ctx::wireframe`] is without them); a picked Off mesh still shows on its own in the Mesh view.
//!
//! The Decimated switch (task 079, off at first) shows the meshes the Base or the variant decimates with their faces
//! simplified to its ratio ([`decimated`]), cached per mesh and ratio, so dragging one ratio only simplifies that
//! mesh again.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use avipack_core::model::wireframe::MaterialWire;
use avipack_core::model::wireframe::decimated::decimated;
use eframe::egui::{self, Vec2};

use super::Ctx;
use super::material_preview::{BaseColors, read_again, surface, whole_bounds};
use crate::views::wire_view::{self, Layer, Look, Scene, SurfaceLayer, WireView};
use crate::widgets::{self, SegItem};

/// The subject of the whole avatar's view (no mesh name has a NUL in it).
const WHOLE: &str = "\u{0}whole avatar";

/// What the preview shows: the picked mesh, and the Base or variant picked in the list with the meshes it keeps.
pub struct Subject<'a> {
    pub mesh: &'a str,
    /// "Base" or the variant's name.
    pub entry: &'a str,
    pub kept: &'a BTreeSet<String>,
    /// The share of triangles each mesh the entry decimates keeps there (task 079); a mesh not listed is not
    /// decimated.
    pub ratios: &'a BTreeMap<String, f32>,
}

/// The meshes picked out of the wireframes, made again when the wireframes, the mesh or the kept meshes change.
struct Picked {
    key: u64,
    /// Per material, the picked mesh's edges and faces.
    mesh: Vec<MaterialWire>,
    /// Per material, the kept meshes' edges and faces.
    kept: Vec<MaterialWire>,
    /// The same without the picked mesh.
    others: Vec<MaterialWire>,
}

/// The preview's state: the mesh's view, the whole avatar's view and the switches.
#[derive(Default)]
pub struct Preview {
    view: WireView,
    whole_view: WireView,
    look: Look,
    whole: bool,
    /// Show the decimated meshes decimated (task 079).
    decimated: bool,
    picked: Option<Picked>,
    /// Simplified meshes by mesh name and ratio, for the wireframes `cache_for` (revision, wireframe) was made of.
    cache: HashMap<(String, u32), Vec<MaterialWire>>,
    cache_for: Option<(u64, usize)>,
}

impl Preview {
    /// The triangles of the picked mesh as shown now.
    #[cfg(test)]
    pub fn mesh_triangles(&self) -> usize {
        self.picked.as_ref().map_or(0, |p| {
            avipack_core::model::wireframe::decimated::triangles(&p.mesh)
        })
    }

    /// The triangles of the meshes the whole avatar keeps, as shown now.
    #[cfg(test)]
    pub fn kept_triangles(&self) -> usize {
        self.picked.as_ref().map_or(0, |p| {
            avipack_core::model::wireframe::decimated::triangles(&p.kept)
        })
    }

    /// The preview of `subject` (`bases`: every material's base colour texture) in a box of `outer` size.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        subject: &Subject<'_>,
        bases: &BaseColors,
        outer: Vec2,
    ) {
        let title = if self.whole {
            c.tr_args(
                "mesh-preview-whole-title",
                &[("entry", subject.entry.to_owned())],
            )
        } else {
            c.tr_args("mesh-preview", &[("mesh", subject.mesh.to_owned())])
        };
        self.pick(c, subject);
        wire_view::boxed(
            ui,
            &c.metrics,
            title,
            c.tr("mesh-preview-hint"),
            outer,
            |ui, size| {
                let under = wire_view::switch_row(ui, size, |ui| {
                    let framing = [
                        SegItem::new(false, c.tr("mesh-preview-mesh")),
                        SegItem::new(true, c.tr("config-preview-whole")),
                    ];
                    widgets::seg(ui, &mut self.whole, &framing);
                    wire_view::look_switch(ui, c.i18n, &mut self.look);
                    widgets::seg_toggles(
                        ui,
                        &mut [widgets::SegToggle {
                            on: &mut self.decimated,
                            text: c.tr("mesh-preview-decimated"),
                            disabled: None,
                        }],
                    );
                    wire_view::lens_switch(ui, c.i18n);
                    if !subject.kept.contains(subject.mesh) {
                        return Some(c.tr_args(
                            "mesh-preview-not-kept",
                            &[("entry", subject.entry.to_owned())],
                        ));
                    }
                    let shown = self
                        .picked
                        .as_ref()
                        .map(|p| if self.whole { &p.kept } else { &p.mesh });
                    match shown {
                        Some(list) if self.look == Look::Texture => wire_view::textures_note(
                            ui,
                            c.i18n,
                            c.thumbs,
                            list.iter().filter_map(|w| bases.get(&w.name)),
                        ),
                        _ => None,
                    }
                });
                self.body(ui, c, subject, bases, under.size);
                under.note(ui, &c.palette);
            },
        );
    }

    /// Picks the mesh and the kept meshes out of the wireframes, when they changed. Out of every mesh's
    /// ([`Ctx::all_meshes`]): a picked mesh that is Off still shows on its own; the kept ones are never Off.
    fn pick(&mut self, c: &Ctx, subject: &Subject<'_>) {
        let Some(model) = c.all_meshes.as_ref().or(c.wireframe.as_ref()) else {
            self.picked = None;
            return;
        };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (c.revision, Arc::as_ptr(model), subject.mesh, subject.kept).hash(&mut h);
        if self.decimated {
            for (m, r) in subject.ratios {
                (m, r.to_bits()).hash(&mut h);
            }
        }
        let key = h.finish();
        if self.picked.as_ref().is_some_and(|p| p.key == key) {
            return;
        }
        let data = c.model();
        if !self.decimated || subject.ratios.is_empty() {
            self.picked = Some(Picked {
                key,
                mesh: model.meshes(data, |m| m == subject.mesh),
                kept: model.meshes(data, |m| subject.kept.contains(m)),
                others: model.meshes(data, |m| m != subject.mesh && subject.kept.contains(m)),
            });
            return;
        }
        // Decimated: each mesh on its own (the decimated ones simplified), then put together per material.
        let source = (c.revision, Arc::as_ptr(model) as usize);
        if self.cache_for != Some(source) {
            self.cache.clear();
            self.cache_for = Some(source);
        }
        let mut wires_of = |mesh: &str| -> Vec<MaterialWire> {
            let full = || model.meshes(data, |m| m == mesh);
            match subject.ratios.get(mesh) {
                Some(&r) => self
                    .cache
                    .entry((mesh.to_owned(), r.to_bits()))
                    .or_insert_with(|| decimated(&full(), mesh, r))
                    .clone(),
                None => full(),
            }
        };
        let mesh = wires_of(subject.mesh);
        let mut kept = Vec::new();
        let mut others = Vec::new();
        for m in subject.kept {
            let wires = if m == subject.mesh {
                mesh.clone()
            } else {
                let w = wires_of(m);
                merge(&mut others, &w);
                w
            };
            merge(&mut kept, &wires);
        }
        self.picked = Some(Picked {
            key,
            mesh,
            kept,
            others,
        });
    }

    fn body(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        subject: &Subject<'_>,
        bases: &BaseColors,
        size: Vec2,
    ) {
        let (p, m) = (&c.palette, &c.metrics);
        let view = if self.whole {
            &mut self.whole_view
        } else {
            &mut self.view
        };
        let (Some(model), Some(picked)) = (c.wireframe.as_deref(), self.picked.as_ref()) else {
            view.placeholder(
                ui,
                p,
                m,
                size,
                &c.tr("config-preview-missing"),
                Some(&mut |ui| read_again(ui, c)),
            );
            return;
        };
        let mesh_frame = picked
            .mesh
            .iter()
            .filter_map(MaterialWire::bounds)
            .reduce(wire_view::union);
        let frame = if self.whole {
            whole_bounds(model)
        } else {
            mesh_frame
        };
        let Some(frame) = frame.filter(|_| self.whole || mesh_frame.is_some()) else {
            view.placeholder(ui, p, m, size, &c.tr("mesh-preview-no-faces"), None);
            return;
        };
        let shown = if self.whole {
            &picked.kept
        } else {
            &picked.mesh
        };
        if self.look.filled() && !shown.is_empty() && shown.iter().all(|w| w.surface.is_empty()) {
            view.placeholder(
                ui,
                p,
                m,
                size,
                &c.tr("preview-no-surface"),
                Some(&mut |ui| read_again(ui, c)),
            );
            return;
        }
        // the picked mesh stands out in the whole avatar only where it is kept
        // (the faint model and the whole avatar's frame are without the meshes that are Off)
        let picked_mesh: &[MaterialWire] = if self.whole && !subject.kept.contains(subject.mesh) {
            &[]
        } else {
            &picked.mesh
        };
        let textured = self.look == Look::Texture;
        let context = Layer {
            wire: &model.context,
            color: p.muted.gamma_multiply(wire_view::CONTEXT_ALPHA),
            offset: [0.0; 3],
        };
        let mut layers = vec![context];
        let mut surfaces: Vec<SurfaceLayer<'_>> = Vec::new();
        let grey = |wire| Layer {
            wire,
            color: p.text.gamma_multiply(0.7),
            offset: [0.0; 3],
        };
        if !self.look.filled() {
            // whole: the other kept meshes in grey; the picked mesh in the accent colour
            if self.whole {
                layers.extend(picked.others.iter().map(grey));
            }
            layers.extend(picked_mesh.iter().map(|wire| Layer {
                wire,
                color: p.accent,
                offset: [0.0; 3],
            }));
        } else if self.whole {
            // Texture: every kept mesh with its textures; Solid: the others grey, the picked one in the accent
            // colour. The meshes left out stay faint behind.
            let (rest, own): (&[MaterialWire], &[MaterialWire]) = if textured {
                (&picked.kept, &[])
            } else {
                (&picked.others, picked_mesh)
            };
            surfaces.extend(
                rest.iter()
                    .filter(|w| !w.surface.is_empty())
                    .map(|w| surface(ui, c, w, bases, textured, p.text)),
            );
            surfaces.extend(
                own.iter()
                    .filter(|w| !w.surface.is_empty())
                    .map(|w| surface(ui, c, w, bases, false, p.accent)),
            );
        } else {
            let plain = if textured { p.text } else { p.accent };
            surfaces.extend(
                picked
                    .mesh
                    .iter()
                    .filter(|w| !w.surface.is_empty())
                    .map(|w| surface(ui, c, w, bases, textured, plain)),
            );
        }
        let label = if self.whole {
            c.tr_args(
                "mesh-preview-whole-label",
                &[("entry", subject.entry.to_owned())],
            )
        } else {
            c.tr_args("mesh-preview-label", &[("mesh", subject.mesh.to_owned())])
        };
        let hint = c.tr("mesh-preview-hint");
        let scene = Scene {
            subject: if self.whole { WHOLE } else { subject.mesh },
            // the faint model changes when a mesh is turned Off or On
            content: picked.key ^ c.off_key(),
            frame,
            focus: None,
            layers: &layers,
            surfaces: &surfaces,
            label: &label,
            hint: &hint,
        };
        view.show(ui, p, m, size, &scene, |v| {
            wire_view::describe(|k, a| c.tr_args(k, a), v)
        });
    }
}

/// Adds `wires` to `into`, a material that is there already getting the new edges and faces.
fn merge(into: &mut Vec<MaterialWire>, wires: &[MaterialWire]) {
    for w in wires {
        match into.iter_mut().find(|x| x.name == w.name) {
            Some(x) => x.append(w),
            None => into.push(w.clone()),
        }
    }
}
