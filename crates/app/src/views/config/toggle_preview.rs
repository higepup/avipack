//! The toggle preview (task 103, 137; doc/ui/toggle_editor.md): on the right of the Toggles page, what the picked entry
//! does on the faint model. The control over the view picks the state to look at: Off or On for a toggle and a
//! takeover, an option for a cycler, a value for a slider. It only tests the look: nothing in the config changes, and
//! another entry starts On again (a cycler with its start option, a slider at its full value).
//!
//! It is a press in the menu as it is when the avatar loads (`AvatarConfig::simulate`), so exclusive groups and the
//! takeovers that are on act on it too.
//!
//! Drawn are the meshes that show in that state of all the entry changes (itself or by turning others off), in the
//! accent colour, and each mesh whose shape keys change with it, with the keys at their values and the edges they
//! move in the accent colour; in grey the meshes the other entries show. The shape keys come from the derive's
//! preview file (version 5, [`KeyMesh`]); a file written before has none, and the view says so with a "Read files
//! again" button. Material swaps are not drawn.

use std::hash::{Hash, Hasher};

use avipack_core::config::{AvatarConfig, Toggle};
use avipack_core::model::wireframe::{Bounds, KeyMesh, MaterialWire, ModelWireframe};
use avipack_core::targets::{State as Test, Take};
use eframe::egui::{self, Vec2};

use super::Ctx;
use super::material_preview::read_again;
use crate::views::wire_view::{self, Layer, Scene, WireView};
use crate::widgets::{self, Dropdown, MenuEntry, SegItem};

/// What the preview shows: the picked entry.
pub struct Subject<'a> {
    /// Its place in the menu's entries (`AvatarConfig::all_toggles`), which tells entries apart.
    pub index: usize,
    pub label: &'a str,
    /// `None` for a slider.
    pub toggle: Option<&'a Toggle>,
}

/// The preview's view and the state it shows.
#[derive(Default)]
pub struct Preview {
    view: WireView,
    /// The entry last shown (its place) and the state picked for it.
    test: Option<(usize, Test)>,
}

/// What the entry changes, in one state: the same meshes and keys in every state, with their values in this one.
#[derive(Default)]
struct Changes {
    /// Meshes and whether they show.
    meshes: Vec<(String, bool)>,
    /// Mesh, shape key and its value.
    keys: Vec<(String, String, f32)>,
    /// The meshes other entries show.
    others: Vec<String>,
    /// The other shape keys that are not at 0, for the meshes drawn with `keys`.
    other_keys: Vec<(String, String, f32)>,
    /// Keys the entry moves itself, as `mesh.key`: the preview needs their shapes.
    own_keys: Vec<(String, String)>,
}

/// Whether a mesh shows when nothing in the menu sets it: not hidden in the model, not Off, a clone where it is shown.
fn shows_by_itself(c: &Ctx, config: &AvatarConfig, mesh: &str) -> bool {
    let clone = config.clones.iter().find(|k| k.name == mesh);
    let source = clone.map_or(mesh, |k| &k.source);
    let hidden = c
        .model()
        .is_some_and(|m| m.meshes.iter().any(|x| x.name == source && x.hidden));
    !hidden && !c.mesh_off(mesh) && clone.is_none_or(|k| config.clone_shown(k, None))
}

fn changes(c: &Ctx, config: &AvatarConfig, subject: &Subject<'_>, test: Test) -> Changes {
    let menu = config.simulate(None, None);
    let states: Vec<Test> = match test {
        Test::On(_) => vec![Test::On(false), Test::On(true)],
        Test::Option(_) => {
            let n = subject.toggle.map_or(0, |t| t.options.len());
            (0..n).map(Test::Option).collect()
        }
        Test::Value(_) => vec![Test::Value(0.0), Test::Value(1.0)],
    };
    // what it sets itself in any state, and what comes out differently between them
    let mut own: Vec<Take> = Vec::new();
    let mut scope: Vec<Take> = Vec::new();
    let mut first: Option<Vec<Take>> = None;
    let add = |to: &mut Vec<Take>, f: &Take| {
        if !to.iter().any(|x| x.same_field(f)) {
            to.push(f.clone());
        }
    };
    for state in states {
        let mut m = menu.clone();
        m.press(subject.index, state);
        for f in m.own_fields(subject.index) {
            add(&mut own, &f);
            add(&mut scope, &f);
        }
        let fields = m.fields();
        match &first {
            None => first = Some(fields),
            Some(before) => {
                let gone = before
                    .iter()
                    .filter(|f| !fields.iter().any(|x| x.same_field(f)));
                for f in fields.iter().filter(|f| !before.contains(f)).chain(gone) {
                    add(&mut scope, f);
                }
            }
        }
    }
    let mut now = menu;
    now.press(subject.index, test);
    let fields = now.fields();

    let mut out = Changes::default();
    for f in &scope {
        let value = fields.iter().find(|x| x.same_field(f));
        match f {
            Take::Mesh { mesh, .. } => {
                let shown = match value {
                    Some(Take::Mesh { shown, .. }) => *shown,
                    _ => shows_by_itself(c, config, mesh),
                };
                out.meshes.push((mesh.clone(), shown));
            }
            Take::Key { mesh, key, .. } => {
                let value = match value {
                    Some(Take::Key { value, .. }) => *value,
                    _ => config.key_default(mesh, key),
                };
                out.keys.push((mesh.clone(), key.clone(), value));
                if own.iter().any(|x| x.same_field(f)) {
                    out.own_keys.push((mesh.clone(), key.clone()));
                }
            }
            Take::Material { .. } | Take::Toggle { .. } => {}
        }
    }
    for f in &fields {
        match f {
            Take::Mesh { mesh, shown: true } if !scope.iter().any(|x| x.same_field(f)) => {
                out.others.push(mesh.clone());
            }
            Take::Key { mesh, key, value }
                if *value != 0.0 && !scope.iter().any(|x| x.same_field(f)) =>
            {
                out.other_keys.push((mesh.clone(), key.clone(), *value));
            }
            _ => {}
        }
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
    fn test(&self, subject: &Subject<'_>) -> Test {
        let cycler = subject.toggle.filter(|t| t.is_cycler());
        let first = match (subject.toggle, cycler) {
            (_, Some(t)) => Test::Option(t.start()),
            (Some(_), None) => Test::On(true),
            (None, _) => Test::Value(1.0),
        };
        match self.test {
            Some((of, t))
                if of == subject.index
                    && std::mem::discriminant(&t) == std::mem::discriminant(&first)
                    && !matches!((t, cycler), (Test::Option(n), Some(c)) if n >= c.options.len()) =>
            {
                t
            }
            _ => first,
        }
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
            Some(s) => c.tr_args("toggle-preview", &[("toggle", s.label.to_owned())]),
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
            let mut test = self.test(subject);
            let mut name = String::new();
            let under = wire_view::switch_row(ui, size, |ui| {
                name = control(ui, c, subject, &mut test);
                wire_view::lens_switch(ui, c.i18n);
                None
            });
            self.test = Some((subject.index, test));
            self.body(
                ui,
                c,
                &changes(c, config, subject, test),
                subject,
                &name,
                under.size,
            );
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
            .own_keys
            .iter()
            .filter(|(mesh, key)| {
                model
                    .key_mesh(mesh)
                    .is_none_or(|m| !m.keys.iter().any(|s| s.name == *key))
            })
            .map(|(mesh, key)| format!("{mesh}.{key}"))
            .collect();
        if !missing.is_empty() {
            let text = c.tr_args("toggle-preview-no-keys", &[("keys", missing.join(", "))]);
            note(&mut self.view, &text, true);
            return;
        }
        self.draw(ui, c, &model, ch, subject.label, state, size);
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
        let set = |m: &str| ch.meshes.iter().find(|(x, _)| x == m).map(|(_, on)| *on);
        let mut by_mesh: Vec<(&KeyMesh, Vec<(&str, f32)>)> = Vec::new();
        for (mesh, key, value) in &ch.keys {
            // a mesh the entry hides in this state has nothing to move
            let Some(mesh) = model.key_mesh(mesh).filter(|_| set(mesh) != Some(false)) else {
                continue;
            };
            match by_mesh.iter_mut().find(|(m, _)| m.mesh == mesh.mesh) {
                Some((_, values)) => values.push((key, *value)),
                None => by_mesh.push((mesh, vec![(key, *value)])),
            }
        }
        // a mesh drawn with its keys is not drawn at rest too
        let keyed_mesh = |m: &str| by_mesh.iter().any(|(k, _)| k.mesh == m);
        let shown = model.meshes(c.model(), |m| set(m) == Some(true) && !keyed_mesh(m));
        let others = model.meshes(c.model(), |m| {
            ch.others.iter().any(|x| x == m) && !keyed_mesh(m)
        });
        let keyed: Vec<(bool, MaterialWire, MaterialWire)> = by_mesh
            .iter()
            .map(|(mesh, values)| {
                let keys: Vec<&str> = values.iter().map(|(k, _)| *k).collect();
                let mut all = values.clone();
                all.extend(
                    ch.other_keys
                        .iter()
                        .filter(|(m, ..)| *m == mesh.mesh)
                        .map(|(_, k, v)| (k.as_str(), *v)),
                );
                let (wire, moved) = mesh.wires(mesh.shaped(&all), &keys);
                (set(&mesh.mesh) == Some(true), wire, moved)
            })
            .collect();
        let mut layers = vec![Layer {
            wire: &model.context,
            color: p.muted.gamma_multiply(wire_view::CONTEXT_ALPHA),
            offset: [0.0; 3],
        }];
        layers.extend(others.iter().map(|wire| Layer {
            wire,
            color: p.text.gamma_multiply(0.45),
            offset: [0.0; 3],
        }));
        layers.extend(shown.iter().map(|wire| Layer {
            wire,
            color: p.accent,
            offset: [0.0; 3],
        }));
        for (shown, all, moved) in &keyed {
            layers.push(Layer {
                wire: all,
                color: if *shown {
                    p.accent
                } else {
                    p.text.gamma_multiply(0.7)
                },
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
        (toggle, c.revision, c.off_key(), &ch.meshes, &ch.others).hash(&mut h);
        for (m, k, v) in ch.keys.iter().chain(&ch.other_keys) {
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
    match (subject.toggle, test) {
        (Some(t), Test::Option(at)) => {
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
