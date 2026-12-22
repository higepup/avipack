//! The toggle preview (task 103, 137; doc/ui/toggle_editor.md): on the right of the Toggles page, what the picked entry
//! does on the faint model. The control over the view picks the state to look at: Off or On for a toggle and a
//! takeover, an option for a cycler, a value for a slider. It only tests the look: nothing in the config changes, and
//! another entry starts On again (a cycler with its start option, a slider at its full value).
//!
//! Drawn are the meshes the entry shows in that state, in the accent colour, and each mesh whose shape keys it moves,
//! with the keys at their values and the edges they move in the accent colour. The shape keys come from the derive's
//! preview file (version 5, [`KeyMesh`]); a file written before has none, and the view says so with a "Read files
//! again" button. Material swaps are not drawn.

use std::hash::{Hash, Hasher};

use avipack_core::config::{AvatarConfig, Toggle, ToggleAction};
use avipack_core::model::wireframe::{Bounds, KeyMesh, MaterialWire, ModelWireframe};
use avipack_core::targets::CyclerField;
use eframe::egui::{self, Vec2};

use super::Ctx;
use super::material_preview::read_again;
use crate::views::wire_view::{self, Layer, Scene, WireView};
use crate::widgets::{self, Dropdown, MenuEntry, SegItem};

/// What the preview shows: the picked entry (its position in its config list tells entries apart).
pub enum Subject<'a> {
    /// A toggle, a cycler, or a takeover as the toggle that does the same.
    Toggle(usize, &'a Toggle),
    Slider {
        index: usize,
        label: &'a str,
        mesh: &'a str,
        key: &'a str,
    },
}

impl Subject<'_> {
    fn label(&self) -> &str {
        match self {
            Subject::Toggle(_, t) => &t.label,
            Subject::Slider { label, .. } => label,
        }
    }
}

/// The state picked over the view.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Test {
    On(bool),
    Option(usize),
    Value(f32),
}

/// The preview's view and the state it shows.
#[derive(Default)]
pub struct Preview {
    view: WireView,
    /// The entry last shown (a slider or not, its position) and the state picked for it.
    test: Option<((bool, usize), Test)>,
}

/// What the entry sets in one state: the same meshes and keys in every state, with their values in this one.
#[derive(Default)]
struct Changes {
    /// Meshes and whether they show.
    meshes: Vec<(String, bool)>,
    /// Mesh, shape key and its value.
    keys: Vec<(String, String, f32)>,
}

fn changes(config: &AvatarConfig, subject: &Subject<'_>, test: Test) -> Changes {
    let mut out = Changes::default();
    match (subject, test) {
        (Subject::Slider { mesh, key, .. }, Test::Value(v)) => {
            out.keys.push((mesh.to_string(), key.to_string(), v));
        }
        (Subject::Toggle(_, t), Test::Option(i)) => {
            for f in config.cycler_fields(t, None) {
                match f {
                    CyclerField::Mesh { mesh, shown } => {
                        let on = shown
                            .get(i)
                            .copied()
                            .flatten()
                            .unwrap_or_else(|| super::variants::base_state(config, &mesh).on);
                        out.meshes.push((mesh, on));
                    }
                    CyclerField::Key { mesh, key, values } if !key.is_empty() => {
                        if let Some(v) = values.get(i) {
                            out.keys.push((mesh, key, *v));
                        }
                    }
                    _ => {}
                }
            }
        }
        (Subject::Toggle(_, t), Test::On(state)) => {
            for a in &t.actions {
                match a {
                    ToggleAction::Mesh { mesh, on } if !mesh.is_empty() => {
                        out.meshes.push((mesh.clone(), *on == state));
                    }
                    ToggleAction::ShapeKey {
                        mesh,
                        key,
                        off_value,
                        on_value,
                        ..
                    } if !key.is_empty() => {
                        let v = if state { *on_value } else { *off_value };
                        out.keys.push((mesh.clone(), key.clone(), v));
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
    out
}

impl Preview {
    /// The view's vertices as last drawn.
    #[cfg(test)]
    pub fn mesh(&self) -> Vec<egui::Pos2> {
        self.view
            .mesh()
            .map(|m| m.vertices.iter().map(|v| v.pos).collect())
            .unwrap_or_default()
    }

    /// The state to show of `subject`: the one picked for it, else its first.
    fn test(&self, subject: &Subject<'_>) -> ((bool, usize), Test) {
        let (of, first) = match subject {
            Subject::Toggle(i, t) if t.is_cycler() => {
                let start = t.start_option.min(t.options.len().saturating_sub(1));
                ((false, *i), Test::Option(start))
            }
            Subject::Toggle(i, _) => ((false, *i), Test::On(true)),
            Subject::Slider { index, .. } => ((true, *index), Test::Value(1.0)),
        };
        let kept = self.test.filter(|(o, t)| {
            *o == of
                && match (t, first) {
                    (Test::Option(n), Test::Option(_)) => {
                        matches!(subject, Subject::Toggle(_, t) if *n < t.options.len())
                    }
                    (a, b) => std::mem::discriminant(a) == std::mem::discriminant(&b),
                }
        });
        kept.unwrap_or((of, first))
    }

    /// The preview of the picked entry in a box of `outer` size; without one, a note to pick one.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        config: &AvatarConfig,
        subject: Option<&Subject<'_>>,
        outer: Vec2,
    ) {
        let title = match subject {
            Some(s) => c.tr_args("toggle-preview", &[("toggle", s.label().to_owned())]),
            None => c.tr("toggle-preview-title"),
        };
        let tip = c.tr("toggle-preview-hint");
        wire_view::boxed(ui, &c.metrics, title, tip, outer, |ui, size| {
            let Some(subject) = subject else {
                let text = c.tr("toggle-preview-pick");
                self.view
                    .placeholder(ui, &c.palette, &c.metrics, size, &text, None);
                return;
            };
            let (of, mut test) = self.test(subject);
            let mut name = String::new();
            let size = wire_view::switch_row(ui, &c.palette, size, |ui| {
                name = control(ui, c, subject, &mut test);
                None
            });
            self.test = Some((of, test));
            self.body(ui, c, &changes(config, subject, test), subject, &name, size);
        });
    }

    fn body(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        ch: &Changes,
        subject: &Subject<'_>,
        state: &str,
        size: Vec2,
    ) {
        let mut note = |view: &mut WireView, text: &str, read: bool| {
            let mut again = |ui: &mut egui::Ui| read_again(ui, c);
            let button: Option<&mut dyn FnMut(&mut egui::Ui) -> bool> =
                if read { Some(&mut again) } else { None };
            view.placeholder(ui, &c.palette, &c.metrics, size, text, button);
        };
        if ch.meshes.is_empty() && ch.keys.is_empty() {
            note(&mut self.view, &c.tr("toggle-preview-nothing"), false);
            return;
        }
        let Some(model) = c.wireframe.clone() else {
            note(&mut self.view, &c.tr("toggle-preview-no-model"), true);
            return;
        };
        // keys the preview file has no shapes of (written before version 5, or the key is gone)
        let missing: Vec<String> = ch
            .keys
            .iter()
            .filter(|(mesh, key, _)| {
                model
                    .key_mesh(mesh)
                    .is_none_or(|m| !m.keys.iter().any(|s| s.name == *key))
            })
            .map(|(mesh, key, _)| format!("{mesh}.{key}"))
            .collect();
        if !missing.is_empty() {
            let text = c.tr_args("toggle-preview-no-keys", &[("keys", missing.join(", "))]);
            note(&mut self.view, &text, true);
            return;
        }
        self.draw(ui, c, &model, ch, subject.label(), state, size);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        model: &ModelWireframe,
        ch: &Changes,
        toggle: &str,
        state: &str,
        size: Vec2,
    ) {
        let p = &c.palette;
        let shows = |m: &str| ch.meshes.iter().any(|(x, on)| *on && x == m);
        let shown = model.meshes(c.model(), shows);
        let mut by_mesh: Vec<(&KeyMesh, Vec<(&str, f32)>)> = Vec::new();
        for (mesh, key, value) in &ch.keys {
            let Some(mesh) = model.key_mesh(mesh) else {
                continue;
            };
            match by_mesh.iter_mut().find(|(m, _)| m.mesh == mesh.mesh) {
                Some((_, values)) => values.push((key, *value)),
                None => by_mesh.push((mesh, vec![(key, *value)])),
            }
        }
        let keyed: Vec<(MaterialWire, MaterialWire)> = by_mesh
            .iter()
            .map(|(mesh, values)| {
                let keys: Vec<&str> = values.iter().map(|(k, _)| *k).collect();
                mesh.wires(mesh.shaped(values), &keys)
            })
            .collect();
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
        // framed on what the entry changes, the same in every state (so they compare)
        let Some(frame) = frame(model, c, ch).or_else(|| model.context.bounds()) else {
            return;
        };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (toggle, c.revision, c.off_key(), &ch.meshes).hash(&mut h);
        for (m, k, v) in &ch.keys {
            (m, k, v.to_bits()).hash(&mut h);
        }
        let label = c.tr_args(
            "toggle-preview-label-state",
            &[("toggle", toggle.to_owned()), ("state", state.to_owned())],
        );
        let hint = c.tr("toggle-preview-hint");
        let scene = Scene {
            subject: toggle,
            content: h.finish(),
            frame,
            focus: None,
            layers: &layers,
            surfaces: &[],
            label: &label,
            hint: &hint,
        };
        self.view.show(ui, p, &c.metrics, size, &scene, |v| {
            wire_view::describe(|k, a| c.tr_args(k, a), v)
        });
    }
}

/// Up to this many options of a cycler sit side by side; more are a dropdown.
const SIDE_BY_SIDE: usize = 3;

/// The control over the view that picks the state. Returns the state's name.
fn control(ui: &mut egui::Ui, c: &Ctx, subject: &Subject<'_>, test: &mut Test) -> String {
    match (subject, test) {
        (Subject::Toggle(_, t), Test::Option(at)) => {
            let names = t.options.iter().map(|o| o.name.clone()).enumerate();
            if t.options.len() <= SIDE_BY_SIDE {
                let items: Vec<SegItem<usize>> = names.map(|(i, n)| SegItem::new(i, n)).collect();
                widgets::seg(ui, at, &items);
            } else {
                let entries: Vec<MenuEntry<usize>> =
                    names.map(|(i, n)| MenuEntry::item(i, n)).collect();
                let shown = t.options.get(*at).map(|o| o.name.clone());
                Dropdown::new("toggle-preview-option", shown.unwrap_or_default())
                    .width(180.0)
                    .show(ui, at, &entries);
            }
            t.options
                .get(*at)
                .map(|o| o.name.clone())
                .unwrap_or_default()
        }
        (_, Test::On(on)) => {
            let names = [(false, "toggle-preview-off"), (true, "toggle-preview-on")];
            super::seg_choice(ui, c, on, &names);
            c.tr(names[usize::from(*on)].1)
        }
        (_, Test::Value(v)) => {
            widgets::unit_slider(ui, v, c.tr("toggle-preview-value"));
            format!("{v:.2}")
        }
        _ => String::new(),
    }
}

/// The bounds of what the entry changes: every mesh it shows or hides and its keys' meshes.
fn frame(model: &ModelWireframe, c: &Ctx, ch: &Changes) -> Option<Bounds> {
    let shown = model.meshes(c.model(), |m| ch.meshes.iter().any(|(x, _)| x == m));
    let keyed = ch.keys.iter().filter_map(|(mesh, ..)| model.key_mesh(mesh));
    shown
        .iter()
        .filter_map(|w| w.bounds())
        .chain(keyed.filter_map(|m| Bounds::of(&m.positions)))
        .reduce(wire_view::union)
}
