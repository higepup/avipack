//! Shape key purposes (doc/config/toggles.md, shape keys), as one table grouped by mesh and Blender section: key, purpose
//! (with the viseme / eyelid, used by both platforms), the platforms it is made for, the value it loads at (task
//! 075, both platforms) with its Bake switch (task 086), then a column per platform
//! with what only that platform uses (doc/ui/shell.md, design: VRChat saved, hide faces; Resonite slider step and face
//! tracking expression). Below the table the label, menu and values of the slider picked in it.
//!
//! Picking "Toggle" makes an ordinary toggle in `toggles` with one shape key action (`config::key_toggles`), named
//! after the key, its values from the key's name ("…_off", "Hide …": on 0, off 1, starts on). It is edited on the Toggles page
//! like every other toggle; here its row edits the platforms, saved and hide faces of that toggle, and the box
//! below the table names it. Picking another purpose deletes the toggles that only moved this key.

use crate::widgets::HintExt as _;
use std::collections::{HashMap, HashSet};

use avipack_core::config::{
    AvatarConfig, Eyelid, FaceExpression, ShapeKeyConfig, ShapeKeyPurpose, Slider, ToggleAction,
    Viseme,
};
use avipack_core::derived::ModelData;
use eframe::egui::{self, RichText, Sense};

use super::labels::{EYELIDS, VISEMES};
use super::marks::Place;
use super::{Ctx, left_out, made_for, seg_choice, stale_list};
use super::{list_edit, quick_toggle, sort};
use crate::widgets::{self, Dropdown, MenuEntry, Rows, Section};

/// The purpose without its settings, for the dropdown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Unassigned,
    Ignored,
    Viseme,
    Eyelid,
    Toggle,
    Slider,
    /// Resonite face tracking.
    Expression,
}

const KINDS: [(Kind, &str); 7] = [
    (Kind::Unassigned, "purpose-unassigned"),
    (Kind::Ignored, "purpose-ignored"),
    (Kind::Viseme, "purpose-viseme"),
    (Kind::Eyelid, "purpose-eyelid"),
    (Kind::Toggle, "purpose-toggle"),
    (Kind::Slider, "purpose-slider"),
    (Kind::Expression, "purpose-expression"),
];

fn kind(p: &ShapeKeyPurpose) -> Kind {
    match p {
        ShapeKeyPurpose::Unassigned => Kind::Unassigned,
        ShapeKeyPurpose::Ignored => Kind::Ignored,
        ShapeKeyPurpose::Viseme { .. } => Kind::Viseme,
        ShapeKeyPurpose::Eyelid { .. } => Kind::Eyelid,
        ShapeKeyPurpose::Toggle => Kind::Toggle,
        ShapeKeyPurpose::Slider(_) => Kind::Slider,
        ShapeKeyPurpose::Expression { .. } => Kind::Expression,
    }
}

/// An entry of the purpose dropdown: a kind, or a viseme / eyelid itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Kind(Kind),
    Viseme(Viseme),
    Eyelid(Eyelid),
}

impl Choice {
    fn of(p: &ShapeKeyPurpose) -> Choice {
        match p {
            ShapeKeyPurpose::Viseme { viseme } => Choice::Viseme(*viseme),
            ShapeKeyPurpose::Eyelid { eyelid } => Choice::Eyelid(*eyelid),
            p => Choice::Kind(kind(p)),
        }
    }
}

/// A fresh purpose of a kind; a viseme / eyelid gets the first one not used yet, an expression the one the key's
/// name suggests (else the first).
fn purpose_of(kind: Kind, key: &str, config: &AvatarConfig) -> ShapeKeyPurpose {
    let used = |p: &ShapeKeyPurpose| config.shape_keys.iter().any(|k| &k.purpose == p);
    match kind {
        Kind::Unassigned => ShapeKeyPurpose::Unassigned,
        Kind::Ignored => ShapeKeyPurpose::Ignored,
        Kind::Viseme => {
            let viseme = Viseme::ALL
                .into_iter()
                .find(|v| !used(&ShapeKeyPurpose::Viseme { viseme: *v }))
                .unwrap_or(Viseme::Sil);
            ShapeKeyPurpose::Viseme { viseme }
        }
        Kind::Eyelid => {
            let eyelid = EYELIDS
                .iter()
                .map(|(e, _)| *e)
                .find(|e| !used(&ShapeKeyPurpose::Eyelid { eyelid: *e }))
                .unwrap_or(Eyelid::Blink);
            ShapeKeyPurpose::Eyelid { eyelid }
        }
        Kind::Toggle => ShapeKeyPurpose::Toggle,
        Kind::Slider => ShapeKeyPurpose::Slider(Slider::default()),
        Kind::Expression => ShapeKeyPurpose::Expression {
            expression: avipack_core::rules::expression_match(key)
                .unwrap_or(FaceExpression::ALL[0]),
        },
    }
}

/// View-local state: the filter, the open groups, the key whose settings are shown under the table.
#[derive(Default)]
pub struct State {
    filter: String,
    open: HashSet<(String, Option<String>)>,
    selected: Option<(String, String)>,
}

impl State {
    /// Picks a key a badge goes to and opens its group.
    pub fn reveal_mark(&mut self, model: Option<&ModelData>, mesh: &str, key: &str) {
        let of = model.and_then(|m| m.meshes.iter().find(|m| m.name == mesh));
        let key = of.and_then(|m| m.shape_keys.iter().find(|k| k.name == key));
        if let Some(k) = key {
            self.filter.clear();
            self.open.insert((mesh.to_owned(), k.section.clone()));
            self.selected = Some((mesh.to_owned(), k.name.clone()));
        }
    }

    /// Opens the groups without a section.
    #[cfg(test)]
    pub fn open_all(&mut self, config: &AvatarConfig) {
        self.open = config
            .shape_keys
            .iter()
            .map(|k| (k.mesh.clone(), None))
            .collect();
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, c: &Ctx, config: &mut AvatarConfig) {
        let Some(model) = c.model() else {
            c.muted(ui, c.tr("config-no-model"));
            return;
        };
        ui.horizontal(|ui| {
            let l = c.label(ui, "config-filter");
            widgets::text_field(
                ui,
                &mut self.filter,
                &c.tr("config-filter-hint"),
                260.0,
                false,
            )
            .labelled_by(l.id);
            widgets::tip(ui, c.tr("config-shape-keys-hint"));
        });
        c.gap(ui);
        // Fuzzy search (task 084): letters in order, words in any order.
        let search = crate::fuzzy::Fuzzy::new(&self.filter);
        // Where each key's settings are in the config, looked up once per frame instead of once per row.
        let mut index: HashMap<(String, String), usize> = config
            .shape_keys
            .iter()
            .enumerate()
            .map(|(i, k)| ((k.mesh.clone(), k.key.clone()), i))
            .collect();
        // Which key has which viseme / eyelid, for the "taken" notes and the duplicate marks. Keys of meshes that
        // are Off are hidden and take nothing (task 072).
        let taken: Vec<(ShapeKeyPurpose, String, String)> = config
            .shape_keys
            .iter()
            .filter(|k| {
                matches!(
                    k.purpose,
                    ShapeKeyPurpose::Viseme { .. } | ShapeKeyPurpose::Eyelid { .. }
                ) && !c.mesh_off(&k.mesh)
            })
            .map(|k| (k.purpose.clone(), k.mesh.clone(), k.key.clone()))
            .collect();
        let mut any = false;
        // Meshes that are Off in Meshes & variants: their keys are hidden, their settings kept (task 072).
        let hidden: usize = model
            .meshes
            .iter()
            .filter(|m| c.mesh_off(&m.name))
            .map(|m| m.shape_keys.iter().filter(|k| !k.separator).count())
            .sum();
        Section::untitled().show(ui, |ui| {
            egui::Grid::new("shape-keys")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    // the key's name is sorted by a click (task 098), within each group
                    sort::header(ui, c, "shape-keys", 0, "config-shape-key");
                    let key_sort = sort::get(ui.ctx(), "shape-keys");
                    c.label(ui, "config-purpose");
                    c.label(ui, "config-built-for");
                    ui.horizontal(|ui| {
                        c.label(ui, "config-key-value");
                        widgets::tip(ui, c.tr("config-key-value-hint"));
                    });
                    if c.unity() {
                        widgets::heading(ui, c.tr("platform-unity"));
                    }
                    if c.resonite() {
                        widgets::heading(ui, c.tr("platform-resonite"));
                    }
                    ui.end_row();
                    let mut lists = Vec::new();
                    for mesh in model.meshes.iter().filter(|m| !c.mesh_off(&m.name)) {
                        // Keys in a row with the same section form one group, in model order.
                        let mut groups: Vec<(Option<&str>, Vec<_>)> = Vec::new();
                        for key in mesh.shape_keys.iter().filter(|k| !k.separator) {
                            if !search.matches(&key.name) {
                                continue;
                            }
                            let s = key.section.as_deref();
                            match groups.last_mut() {
                                Some((last, list)) if *last == s => list.push(key),
                                _ => groups.push((s, vec![key])),
                            }
                        }
                        for (section, mut keys) in groups {
                            let id = (mesh.name.clone(), section.map(str::to_owned));
                            // Groups start closed; a filter opens them.
                            let open = !search.is_empty() || self.open.contains(&id);
                            sort::apply(key_sort, &mut keys, |k, _| {
                                sort::Key::Text(k.name.clone())
                            });
                            any = true;
                            lists.push((id, open, mesh, section, keys));
                        }
                    }
                    let count = lists
                        .iter()
                        .map(|(_, open, .., keys)| 1 + if *open { keys.len() } else { 0 })
                        .sum();
                    let columns = 4 + usize::from(c.unity()) + usize::from(c.resonite());
                    let mut rows = Rows::grid(ui, "keys", c.version, count, columns);
                    for (id, open, mesh, section, keys) in lists {
                        let title = match section {
                            Some(s) => c.tr_args(
                                "config-shape-key-group",
                                &[
                                    ("mesh", mesh.name.clone()),
                                    ("section", s.to_owned()),
                                    ("count", keys.len().to_string()),
                                ],
                            ),
                            None => c.tr_args(
                                "config-shape-key-group-none",
                                &[
                                    ("mesh", mesh.name.clone()),
                                    ("count", keys.len().to_string()),
                                ],
                            ),
                        };
                        let marked = c
                            .marks
                            .places(c.tab)
                            .filter(|p| match p {
                                Place::ShapeKey { mesh: m, key } => {
                                    *m == mesh.name && keys.iter().any(|k| k.name == *key)
                                }
                                _ => false,
                            })
                            .count();
                        rows.row(ui, &id, |ui| {
                            ui.horizontal(|ui| {
                                let arrow = if open { "▾" } else { "▸" };
                                let r = ui.add(
                                    egui::Button::new(
                                        RichText::new(format!("{arrow} {title}"))
                                            .color(c.palette.muted),
                                    )
                                    .frame(false),
                                );
                                r.widget_info(|| {
                                    egui::WidgetInfo::selected(
                                        egui::accesskit::Role::Button,
                                        true,
                                        open,
                                        &title,
                                    )
                                });
                                if r.clicked() && search.is_empty() {
                                    if open {
                                        self.open.remove(&id);
                                    } else {
                                        self.open.insert(id.clone());
                                    }
                                }
                                if !open {
                                    c.mark_inside(ui, marked);
                                }
                            })
                        });
                        if !open {
                            continue;
                        }
                        for key in keys {
                            let place = Place::ShapeKey {
                                mesh: mesh.name.clone(),
                                key: key.name.clone(),
                            };
                            rows.row_kept(ui, (&id, &key.name), c.jumps_to(&place), |ui| {
                                self.key_row(
                                    ui,
                                    c,
                                    config,
                                    &mut index,
                                    &taken,
                                    &mesh.name,
                                    &key.name,
                                    section,
                                    key.moves_vertices,
                                )
                            });
                        }
                    }
                    rows.end(ui);
                });
            if !any {
                c.muted(ui, c.tr("config-shape-keys-none"));
            }
            c.hidden_note(ui, hidden);
        });

        self.details(ui, c, config, &index);

        // Keys in the config the model no longer has.
        let there: HashSet<(&str, &str)> = model
            .meshes
            .iter()
            .flat_map(|m| m.shape_keys.iter().map(|k| (m.name.as_str(), k)))
            .filter(|(_, k)| !k.separator)
            .map(|(m, k)| (m, k.name.as_str()))
            .collect();
        let stale: Vec<String> = config
            .shape_keys
            .iter()
            .filter(|k| !there.contains(&(k.mesh.as_str(), k.key.as_str())))
            .map(|k| format!("{}/{}", k.mesh, k.key))
            .collect();
        if let Some(gone) = stale_list(ui, c, "config-shape-keys-stale", &stale) {
            config
                .shape_keys
                .retain(|k| format!("{}/{}", k.mesh, k.key) != gone);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn key_row(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        config: &mut AvatarConfig,
        index: &mut HashMap<(String, String), usize>,
        taken: &[(ShapeKeyPurpose, String, String)],
        mesh: &str,
        key: &str,
        section: Option<&str>,
        moves_vertices: bool,
    ) {
        let at = index.get(&(mesh.to_owned(), key.to_owned())).copied();
        let mut purpose = at
            .map(|i| config.shape_keys[i].purpose.clone())
            .unwrap_or(ShapeKeyPurpose::Unassigned);
        let before = purpose.clone();
        // Another key with the same viseme / eyelid (only one key can have each, on both platforms).
        let twice = taken
            .iter()
            .find(|(p, m, k)| *p == purpose && !(m == mesh && k == key))
            .map(|(_, _, k)| k.clone());
        let selected = self.selected.as_ref() == Some(&(mesh.to_owned(), key.to_owned()));

        // Key name: click to show its settings under the table; right-click (or Shift+F10) for its menu: "Add
        // toggle" (task 095).
        let mut add_toggle = false;
        let target = quick_toggle::Target::ShapeKey {
            mesh: mesh.to_owned(),
            key: key.to_owned(),
        };
        ui.horizontal(|ui| {
            let place = Place::ShapeKey {
                mesh: mesh.to_owned(),
                key: key.to_owned(),
            };
            c.mark(ui, &place);
            let mut text = RichText::new(key);
            if twice.is_some() {
                text = text.color(c.palette.warning);
            } else if !moves_vertices {
                text = text.color(c.palette.muted);
            }
            if selected {
                text = text.underline();
            }
            let r = ui.add(egui::Label::new(text).sense(Sense::click()));
            if r.clicked() {
                self.selected = Some((mesh.to_owned(), key.to_owned()));
            }
            list_edit::row_menu(ui, &r, false, |menu| {
                add_toggle = quick_toggle::menu_row(menu, c, config, &target);
            });
            if let Some(other) = &twice {
                widgets::tip(
                    ui,
                    c.tr_args("config-purpose-used-twice", &[("key", other.clone())]),
                );
            } else if !moves_vertices {
                widgets::tip(ui, c.tr("config-shape-key-moves-nothing-hint"));
            }
        });

        // Purpose: one dropdown, the visemes and eyelids in their own groups (used by both platforms: VRChat's
        // Avatar Descriptor, Resonite's lip sync and blinking; each one by one key, the key that has it as a note).
        // Face tracking is Resonite's: offered while Resonite is a target (a key that has it keeps it).
        let mut choice = Choice::of(&purpose);
        let other = |p: ShapeKeyPurpose| {
            taken
                .iter()
                .find(|(t, m, kk)| *t == p && !(m == mesh && kk == key))
                .map(|(_, _, kk)| kk.clone())
        };
        let mut entries: Vec<MenuEntry<Choice>> = KINDS
            .iter()
            .filter(|(o, _)| !matches!(o, Kind::Viseme | Kind::Eyelid))
            .filter(|(o, _)| *o != Kind::Expression || c.resonite() || choice == Choice::Kind(*o))
            .map(|(o, k)| MenuEntry::item(Choice::Kind(*o), c.tr(k)))
            .collect();
        entries.push(MenuEntry::Group(c.tr("purpose-viseme")));
        entries.extend(VISEMES.iter().map(|(v, k)| {
            MenuEntry::item(Choice::Viseme(*v), c.tr(k))
                .note(other(ShapeKeyPurpose::Viseme { viseme: *v }))
        }));
        entries.push(MenuEntry::Group(c.tr("purpose-eyelid")));
        entries.extend(EYELIDS.iter().map(|(e, k)| {
            MenuEntry::item(Choice::Eyelid(*e), c.tr(k))
                .note(other(ShapeKeyPurpose::Eyelid { eyelid: *e }))
        }));
        let shown = match &choice {
            Choice::Kind(o) => KINDS
                .iter()
                .find(|(x, _)| x == o)
                .map(|(_, k)| c.tr(k))
                .unwrap_or_default(),
            Choice::Viseme(v) => c.tr_args(
                "config-purpose-viseme-shown",
                &[(
                    "viseme",
                    VISEMES
                        .iter()
                        .find(|(x, _)| x == v)
                        .map(|(_, k)| c.tr(k))
                        .unwrap_or_default(),
                )],
            ),
            Choice::Eyelid(e) => EYELIDS
                .iter()
                .find(|(x, _)| x == e)
                .map(|(_, k)| c.tr(k))
                .unwrap_or_default(),
        };
        if Dropdown::new((mesh, key, "purpose"), shown)
            .width(190.0)
            .warn(twice.is_some())
            .search_hint(c.tr("config-search"))
            .show(ui, &mut choice, &entries)
        {
            purpose = match choice {
                Choice::Kind(k) => purpose_of(k, key, config),
                Choice::Viseme(viseme) => ShapeKeyPurpose::Viseme { viseme },
                Choice::Eyelid(eyelid) => ShapeKeyPurpose::Eyelid { eyelid },
            };
            if matches!(choice, Choice::Kind(Kind::Toggle | Kind::Slider)) {
                self.selected = Some((mesh.to_owned(), key.to_owned()));
            }
        }
        // The toggle that does nothing but move this key: its platforms, saved and hide faces are edited in this
        // row (the rest on the Toggles page).
        let own_toggle = (purpose == ShapeKeyPurpose::Toggle && before == ShapeKeyPurpose::Toggle)
            .then(|| {
                config
                    .toggles
                    .iter()
                    .position(|t| t.only_moves_key(mesh, key))
            })
            .flatten();

        // Made for. Visemes and eyelids are used by both platforms (Resonite has no lower lids); face tracking
        // only by Resonite. Neither can be switched per platform.
        ui.push_id((mesh, key, "made-for"), |ui| match &mut purpose {
            ShapeKeyPurpose::Toggle => match own_toggle {
                Some(i) => {
                    let t = &mut config.toggles[i];
                    made_for(ui, c, &mut t.unity, &mut t.resonite, [None, None]);
                }
                None => {
                    ui.label("");
                }
            },
            ShapeKeyPurpose::Slider(s) => {
                made_for(ui, c, &mut s.unity, &mut s.resonite, [None, None]);
            }
            ShapeKeyPurpose::Viseme { .. } | ShapeKeyPurpose::Eyelid { .. } => {
                let lower = matches!(
                    purpose,
                    ShapeKeyPurpose::Eyelid {
                        eyelid: Eyelid::LowerLidLeft | Eyelid::LowerLidRight
                    }
                );
                // the parts that apply stay on (a click changes nothing); greyed parts are struck through
                let resonite_na = lower.then(|| c.tr("config-lower-lid-resonite"));
                let (mut u, mut r) = (true, !lower);
                ui.horizontal(|ui| {
                    made_for(ui, c, &mut u, &mut r, [None, resonite_na]);
                    if !lower {
                        widgets::tip(ui, c.tr("config-face-both"));
                    }
                });
            }
            ShapeKeyPurpose::Expression { .. } => {
                let why = c.tr("config-expression-unity");
                let (mut u, mut r) = (false, true);
                made_for(ui, c, &mut u, &mut r, [Some(why), None]);
            }
            _ => {
                ui.label("");
            }
        });

        // Value (task 075): the weight the key loads at, on both platforms. A key that is a toggle or slider
        // itself gets its value from that instead.
        let old_value = at.map_or(0.0, |i| config.shape_keys[i].default_value);
        let mut value = old_value;
        let own = matches!(
            purpose,
            ShapeKeyPurpose::Toggle | ShapeKeyPurpose::Slider(_)
        );
        // Bake (task 086): mixed into the mesh at the value, left out of the outputs. Not for a key that is used
        // (a purpose, or moved by a toggle or cycler); its setting is kept.
        let old_bake = at.is_some_and(|i| config.shape_keys[i].bake);
        let mut bake = old_bake;
        let used = !matches!(
            purpose,
            ShapeKeyPurpose::Unassigned | ShapeKeyPurpose::Ignored
        ) || config.toggles.iter().any(|t| t.moves_key(mesh, key));
        ui.push_id((mesh, key, "value"), |ui| {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!own, |ui| {
                    widgets::Slider::new(&mut value, 0.0..=1.0)
                        .width(64.0)
                        .show(ui)
                        .on_hover_hint(c.tr("config-key-value-hint"))
                        .on_disabled_hover_hint(c.tr("config-key-value-own-hint"));
                });
                ui.add_enabled_ui(!used, |ui| {
                    let mut shown = bake && !used;
                    if widgets::checkbox(ui, &mut shown, c.tr("config-key-bake"))
                        .on_hover_hint(c.tr("config-key-bake-hint"))
                        .on_disabled_hover_hint(c.tr("config-key-bake-used-hint"))
                        .changed()
                    {
                        bake = shown;
                    }
                });
            });
        });

        // VRChat column.
        if c.unity() {
            ui.push_id((mesh, key, "unity"), |ui| {
                ui.horizontal(|ui| match &mut purpose {
                    ShapeKeyPurpose::Toggle => {
                        if let Some(i) = own_toggle {
                            let t = &mut config.toggles[i];
                            widgets::checkbox(ui, &mut t.saved, c.tr("config-saved"))
                                .on_hover_hint(c.tr("config-saved-hint"));
                            if let [ToggleAction::ShapeKey { uv_discard, .. }] =
                                t.actions.as_mut_slice()
                            {
                                widgets::checkbox(ui, uv_discard, c.tr("config-uv-discard"));
                                widgets::tip(ui, c.tr("config-uv-discard-hint"));
                            }
                        }
                    }
                    ShapeKeyPurpose::Slider(s) => {
                        widgets::checkbox(ui, &mut s.saved, c.tr("config-saved"))
                            .on_hover_hint(c.tr("config-saved-hint"));
                    }
                    _ => {}
                });
            });
        }

        // Resonite column.
        if c.resonite() {
            ui.push_id((mesh, key, "resonite"), |ui| match &mut purpose {
                ShapeKeyPurpose::Slider(s) => {
                    widgets::Slider::new(&mut s.resonite_step, 0.01..=1.0)
                        .label(c.tr("config-resonite-step"))
                        .show(ui)
                        .on_hover_hint(c.tr("config-resonite-step-hint"));
                }
                ShapeKeyPurpose::Expression { expression } => {
                    ui.horizontal(|ui| {
                        let entries: Vec<MenuEntry<FaceExpression>> = FaceExpression::ALL
                            .iter()
                            .map(|e| MenuEntry::item(*e, e.name()))
                            .collect();
                        Dropdown::new("expression", expression.name())
                            .width(130.0)
                            .search_hint(c.tr("config-search"))
                            .show(ui, expression, &entries);
                        widgets::tip(ui, c.tr("config-expression-hint"));
                    });
                }
                _ => {
                    ui.label("");
                }
            });
        }

        let made_toggle = purpose == ShapeKeyPurpose::Toggle && before != ShapeKeyPurpose::Toggle;
        if before == ShapeKeyPurpose::Toggle && purpose != ShapeKeyPurpose::Toggle {
            config.remove_key_toggles(mesh, key);
        }
        if purpose != before || value != old_value || bake != old_bake {
            match at {
                Some(i) => {
                    config.shape_keys[i].purpose = purpose;
                    config.shape_keys[i].default_value = value;
                    config.shape_keys[i].bake = bake;
                }
                None => {
                    index.insert((mesh.to_owned(), key.to_owned()), config.shape_keys.len());
                    config.shape_keys.push(ShapeKeyConfig {
                        bake,
                        mesh: mesh.to_owned(),
                        key: key.to_owned(),
                        purpose,
                        default_value: value,
                    });
                }
            }
        }
        // an ordinary toggle on the key, like any other (unless a toggle moves the key already)
        if made_toggle {
            config.make_key_toggle(mesh, key, section);
        }
        if add_toggle && quick_toggle::add(config, &target).is_some() && at.is_none() {
            // the key's entry may be new
            if let Some(i) = config
                .shape_keys
                .iter()
                .position(|k| k.mesh == mesh && k.key == key)
            {
                index.insert((mesh.to_owned(), key.to_owned()), i);
            }
        }
    }

    /// The toggle or slider picked in the table: its label, menu and values. A toggle key shows the toggle that
    /// only moves it (an ordinary toggle, also on the Toggles page), else which toggles move it.
    fn details(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        config: &mut AvatarConfig,
        index: &HashMap<(String, String), usize>,
    ) {
        let Some((mesh, key)) = self.selected.clone().filter(|(m, _)| !c.mesh_off(m)) else {
            return;
        };
        let Some(&i) = index.get(&(mesh.clone(), key.clone())) else {
            return;
        };
        let section = c
            .model()
            .and_then(|m| m.meshes.iter().find(|m| m.name == mesh))
            .and_then(|m| m.shape_keys.iter().find(|k| k.name == key))
            .and_then(|k| k.section.clone());
        let menu_hint = section.unwrap_or_else(|| c.tr("config-menu-top"));
        if config.shape_keys[i].purpose == ShapeKeyPurpose::Toggle {
            self.toggle_details(ui, c, config, &mesh, &key);
            return;
        }
        let purpose = &mut config.shape_keys[i].purpose;
        let (what, unity, resonite) = match purpose {
            ShapeKeyPurpose::Slider(s) => ("purpose-slider", s.unity, s.resonite),
            _ => return,
        };
        let out = left_out(c, unity, resonite);
        let note = if out.is_empty() {
            c.tr(what).to_lowercase()
        } else {
            format!(
                "{} · {}",
                c.tr(what).to_lowercase(),
                c.tr_args("config-left-out", &[("platforms", out)])
            )
        };
        c.gap(ui);
        Section::new(key.clone())
            .icon(crate::widgets::Icon::ShapeKey)
            .note(RichText::new(note).color(c.palette.muted))
            .show(ui, |ui| {
                egui::Grid::new("key-details")
                    .spacing(c.metrics.grid_spacing)
                    .show(ui, |ui| {
                        if let ShapeKeyPurpose::Slider(s) = purpose {
                            let l = c.label(ui, "config-label");
                            widgets::text_field(
                                ui,
                                &mut s.label,
                                &key,
                                c.metrics.field_width,
                                false,
                            )
                            .labelled_by(l.id);
                            ui.end_row();
                            let l = c.label(ui, "config-menu");
                            widgets::text_field(
                                ui,
                                &mut s.menu,
                                &menu_hint,
                                c.metrics.field_width,
                                false,
                            )
                            .labelled_by(l.id);
                            ui.end_row();
                            c.label(ui, "config-default-value");
                            widgets::unit_slider(ui, &mut s.default_value, "");
                            ui.end_row();
                        }
                    });
            });
    }

    /// The details of a key with the toggle purpose. The toggle that only moves the key: its label, menu, start
    /// state and values, the same toggle the Toggles page shows. Without one, the toggles that move the key.
    fn toggle_details(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        config: &mut AvatarConfig,
        mesh: &str,
        key: &str,
    ) {
        let moving = config.toggles_moving_key(mesh, key);
        let labels: Vec<String> = config.toggles.iter().map(|t| t.label.clone()).collect();
        let Some(i) = moving
            .iter()
            .copied()
            .find(|i| config.toggles[*i].only_moves_key(mesh, key))
        else {
            let names: Vec<String> = moving.iter().map(|i| labels[*i].clone()).collect();
            let text = match names.is_empty() {
                true => c.tr("config-key-toggle-none"),
                false => c.tr_args(
                    "config-key-toggle-moved-by",
                    &[("toggles", names.join(", "))],
                ),
            };
            c.gap(ui);
            Section::new(key.to_owned())
                .icon(crate::widgets::Icon::ShapeKey)
                .note(RichText::new(c.tr("purpose-toggle").to_lowercase()).color(c.palette.muted))
                .show(ui, |ui| {
                    c.muted(ui, text);
                });
            return;
        };
        // as its exclusive group leaves it
        let own = config.starts(None, None)[i];
        let mut starts = own;
        let t = &mut config.toggles[i];
        let out = left_out(c, t.unity, t.resonite);
        let mut note = format!("{} · {key}", c.tr("purpose-toggle").to_lowercase());
        if !out.is_empty() {
            note = format!(
                "{note} · {}",
                c.tr_args("config-left-out", &[("platforms", out)])
            );
        }
        c.gap(ui);
        Section::new(t.label.clone())
            .tip(c.tr("config-key-toggle-hint"))
            .note(RichText::new(note).color(c.palette.muted))
            .show(ui, |ui| {
                egui::Grid::new("key-details")
                    .spacing(c.metrics.grid_spacing)
                    .show(ui, |ui| {
                        let l = c.label(ui, "config-label");
                        ui.vertical(|ui| {
                            widgets::text_field(ui, &mut t.label, "", c.metrics.field_width, false)
                                .labelled_by(l.id);
                            let others = labels
                                .iter()
                                .enumerate()
                                .any(|(j, l)| j != i && *l == t.label);
                            if t.label.trim().is_empty() || others {
                                super::error_line(ui, c, "config-toggle-label-taken");
                            }
                        });
                        ui.end_row();
                        let l = c.label(ui, "config-menu");
                        widgets::text_field(
                            ui,
                            &mut t.menu,
                            &c.tr("config-menu-top"),
                            c.metrics.field_width,
                            false,
                        )
                        .labelled_by(l.id);
                        ui.end_row();
                        c.label(ui, "config-starts");
                        seg_choice(
                            ui,
                            c,
                            &mut starts,
                            &[(false, "config-off"), (true, "config-on")],
                        );
                        ui.end_row();
                        if let [
                            ToggleAction::ShapeKey {
                                off_value,
                                on_value,
                                ..
                            },
                        ] = t.actions.as_mut_slice()
                        {
                            c.label(ui, "config-off-on-values");
                            ui.horizontal(|ui| {
                                widgets::off_on_sliders(
                                    ui,
                                    off_value,
                                    on_value,
                                    c.tr("config-off"),
                                    c.tr("config-on"),
                                );
                            });
                            ui.end_row();
                        }
                    });
            });
        if starts != own {
            config.set_starts_on(i, starts);
        }
        // A renamed toggle keeps its start states in the variants (they refer to it by label), as on the Toggles
        // page.
        let (old, new) = (&labels[i], config.toggles[i].label.clone());
        if *old != new && !labels.contains(&new) {
            for v in &mut config.variants {
                if let Some(on) = v.toggle_defaults.remove(old) {
                    v.toggle_defaults.insert(new.clone(), on);
                }
            }
        }
    }
}
