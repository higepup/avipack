//! The toggle preview (task 103, doc/ui/toggle_editor.md): under a toggle's settings on the Toggles page, what the toggle changes on
//! the faint model. A toggle that only shows or hides meshes has one view with those meshes in the accent colour. A
//! toggle that moves shape keys has two views side by side, Off and On: each key's mesh with the key at its off and
//! its on value, the edges the key moves in the accent colour, and the meshes the toggle shows in that state.
//!
//! The shape keys come from the derive's preview file (version 5, [`KeyMesh`]); a file written before has none, and
//! the views say so with a "Read files again" button. A cycler shows the meshes its options show or hide (one view).
//! Material swaps are not drawn.

use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};

use avipack_core::config::{CyclerAction, Toggle, ToggleAction};
use avipack_core::model::wireframe::{Bounds, KeyMesh, MaterialWire, ModelWireframe};
use eframe::egui::{self, Vec2, vec2};

use super::Ctx;
use super::material_preview::read_again;
use crate::views::wire_view::{self, Layer, Scene, WireView};

/// The preview's two views (Off and On; the first one alone for a toggle without shape keys).
#[derive(Default)]
pub struct Preview {
    off: WireView,
    on: WireView,
}

/// A shape key the toggle moves: its mesh, key, and value while off and on.
struct KeyMove<'a> {
    mesh: &'a str,
    key: &'a str,
    off: f32,
    on: f32,
}

/// What the toggle changes that the preview draws.
struct Changes<'a> {
    /// Meshes and whether the toggle shows them while on (a cycler's: shown in some option).
    meshes: Vec<(&'a str, bool)>,
    keys: Vec<KeyMove<'a>>,
}

fn changes(t: &Toggle) -> Changes<'_> {
    let mut meshes = Vec::new();
    let mut keys = Vec::new();
    for a in &t.actions {
        match a {
            ToggleAction::Mesh { mesh, on } if !mesh.is_empty() => {
                meshes.push((mesh.as_str(), *on))
            }
            ToggleAction::ShapeKey {
                mesh,
                key,
                off_value,
                on_value,
                ..
            } if !key.is_empty() => keys.push(KeyMove {
                mesh,
                key,
                off: *off_value,
                on: *on_value,
            }),
            _ => {}
        }
    }
    for a in t.options.iter().flat_map(|o| &o.actions) {
        if let CyclerAction::Mesh { mesh, .. } = a
            && !meshes.iter().any(|(m, _)| m == mesh)
        {
            meshes.push((mesh.as_str(), true));
        }
    }
    Changes { meshes, keys }
}

/// What one view draws: the meshes shown (by name) and the key meshes at their values.
struct State<'a> {
    shown: BTreeSet<&'a str>,
    /// Per key mesh: the mesh, the keys and their values in this state.
    keyed: Vec<(&'a KeyMesh, Vec<(&'a str, f32)>)>,
}

impl Preview {
    /// The Off and On views' vertices as last drawn.
    #[cfg(test)]
    pub fn meshes(&self) -> [Vec<egui::Pos2>; 2] {
        [&self.off, &self.on].map(|v| {
            v.mesh()
                .map(|m| m.vertices.iter().map(|v| v.pos).collect())
                .unwrap_or_default()
        })
    }

    /// The preview of toggle `t` in a box `width` wide (none drawn when it changes nothing the preview shows).
    pub fn ui(&mut self, ui: &mut egui::Ui, c: &Ctx, t: &Toggle, width: f32) {
        let ch = changes(t);
        if ch.meshes.is_empty() && ch.keys.is_empty() {
            return;
        }
        let Some(model) = c.wireframe.clone() else {
            return;
        };
        // the rest of the side panel: its width and the visible height under the settings, at least the
        // usual inline size
        let size = wire_view::inline_size(ui, &c.metrics);
        let visible = ui.clip_rect().bottom() - ui.cursor().top() - c.metrics.item_spacing.y;
        let outer = vec2(width, visible.max(size.y));
        let title = c.tr_args("toggle-preview", &[("toggle", t.label.clone())]);
        wire_view::boxed(
            ui,
            &c.metrics,
            title,
            c.tr("toggle-preview-hint"),
            outer,
            |ui, size| {
                let frame = frame(&model, c, &ch);
                if ch.keys.is_empty() || t.is_cycler() {
                    // every mesh it shows or hides
                    let state = State {
                        shown: ch.meshes.iter().map(|(m, _)| *m).collect(),
                        keyed: Vec::new(),
                    };
                    self.view(ui, c, &model, &t.label, "single", &state, frame, size, None);
                    return;
                }
                // keys the preview file has no shapes of (written before version 5, or the key is gone)
                let missing: Vec<String> = ch
                    .keys
                    .iter()
                    .filter(|k| {
                        model
                            .key_mesh(k.mesh)
                            .is_none_or(|m| !m.keys.iter().any(|s| s.name == k.key))
                    })
                    .map(|k| format!("{}.{}", k.mesh, k.key))
                    .collect();
                if !missing.is_empty() {
                    let text = c.tr_args("toggle-preview-no-keys", &[("keys", missing.join(", "))]);
                    let mut read = |ui: &mut egui::Ui| read_again(ui, c);
                    self.off
                        .placeholder(ui, &c.palette, &c.metrics, size, &text, Some(&mut read));
                    return;
                }
                let half = vec2((size.x - c.metrics.item_spacing.x) / 2.0, size.y);
                ui.horizontal_top(|ui| {
                    for (on, key) in [(false, "toggle-preview-off"), (true, "toggle-preview-on")] {
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(c.tr(key)).color(c.palette.muted));
                            let label = c.tr(key);
                            let state = state(&model, &ch, on);
                            let view = if on { "on" } else { "off" };
                            let size = vec2(half.x, half.y - c.metrics.row_height);
                            self.view(
                                ui,
                                c,
                                &model,
                                &t.label,
                                view,
                                &state,
                                frame,
                                size,
                                Some(&label),
                            );
                        });
                    }
                });
            },
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn view(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        model: &ModelWireframe,
        toggle: &str,
        which: &str,
        state: &State<'_>,
        frame: Option<Bounds>,
        size: Vec2,
        state_name: Option<&str>,
    ) {
        let p = &c.palette;
        let shown = model.meshes(c.model(), |m| state.shown.contains(m));
        let mut keyed: Vec<(MaterialWire, MaterialWire)> = Vec::new();
        for (mesh, values) in &state.keyed {
            let keys: Vec<&str> = values.iter().map(|(k, _)| *k).collect();
            keyed.push(mesh.wires(mesh.shaped(values), &keys));
        }
        let mut layers = vec![Layer {
            wire: &model.context,
            color: p.muted.gamma_multiply(wire_view::CONTEXT_ALPHA),
            offset: [0.0; 3],
        }];
        layers.extend(shown.iter().map(|wire| Layer {
            wire,
            color: p.accent,
            offset: [0.0; 3],
        }));
        for (all, moved) in &keyed {
            layers.push(Layer {
                wire: all,
                color: p.text.gamma_multiply(0.7),
                offset: [0.0; 3],
            });
            layers.push(Layer {
                wire: moved,
                color: p.accent,
                offset: [0.0; 3],
            });
        }
        // framed on what the toggle changes, the same in both views (so Off and On compare)
        let frame = frame.or_else(|| model.context.bounds());
        let Some(frame) = frame else {
            return;
        };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (toggle, which, c.revision, c.off_key()).hash(&mut h);
        for (m, values) in &state.keyed {
            m.mesh.hash(&mut h);
            for (k, v) in values {
                (k, v.to_bits()).hash(&mut h);
            }
        }
        for m in &state.shown {
            m.hash(&mut h);
        }
        let subject = format!("{toggle}\u{0}{which}");
        let label = match state_name {
            Some(s) => c.tr_args(
                "toggle-preview-label-state",
                &[("toggle", toggle.to_owned()), ("state", s.to_owned())],
            ),
            None => c.tr_args("toggle-preview-label", &[("toggle", toggle.to_owned())]),
        };
        let hint = c.tr("toggle-preview-hint");
        let scene = Scene {
            subject: &subject,
            content: h.finish(),
            frame,
            focus: None,
            layers: &layers,
            surfaces: &[],
            label: &label,
            hint: &hint,
        };
        let view = if which == "on" {
            &mut self.on
        } else {
            &mut self.off
        };
        view.show(ui, p, &c.metrics, size, &scene, |v| {
            wire_view::describe(|k, a| c.tr_args(k, a), v)
        });
    }
}

/// What the view of state `on` (false: Off) draws.
fn state<'a>(model: &'a ModelWireframe, ch: &Changes<'a>, on: bool) -> State<'a> {
    let shown = ch
        .meshes
        .iter()
        .filter(|(_, shows)| *shows == on)
        .map(|(m, _)| *m)
        .collect();
    let mut keyed: Vec<(&KeyMesh, Vec<(&str, f32)>)> = Vec::new();
    for k in &ch.keys {
        let Some(mesh) = model.key_mesh(k.mesh) else {
            continue;
        };
        let value = if on { k.on } else { k.off };
        match keyed.iter_mut().find(|(m, _)| m.mesh == mesh.mesh) {
            Some((_, values)) => values.push((k.key, value)),
            None => keyed.push((mesh, vec![(k.key, value)])),
        }
    }
    State { shown, keyed }
}

/// The bounds of what the toggle changes: every mesh it shows or hides and its keys' meshes (the same for both
/// states).
fn frame(model: &ModelWireframe, c: &Ctx, ch: &Changes<'_>) -> Option<Bounds> {
    let mut out: Option<Bounds> = None;
    let mut add = |b: Option<Bounds>| {
        if let Some(b) = b {
            out = Some(match out {
                Some(o) => wire_view::union(o, b),
                None => b,
            });
        }
    };
    for w in model.meshes(c.model(), |m| ch.meshes.iter().any(|(x, _)| *x == m)) {
        add(w.bounds());
    }
    for k in &ch.keys {
        if let Some(mesh) = model.key_mesh(k.mesh) {
            add(Bounds::of(&mesh.positions));
        }
    }
    out
}
