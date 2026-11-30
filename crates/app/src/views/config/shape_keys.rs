//! Shape key purposes (doc/config.md, shape keys), as one table grouped by mesh and Blender section: key, purpose,
//! the platforms it is made for, then a column per platform with what only that platform uses (doc/ui.md,
//! design: VRChat viseme / eyelid, saved, hide faces; Resonite slider step). Below the table the label, menu and
//! values of the toggle or slider picked in it.

use std::collections::{HashMap, HashSet};

use avipack_core::config::{
    AvatarConfig, Eyelid, FaceExpression, ShapeKeyConfig, ShapeKeyPurpose, ShapeKeyToggle, Slider,
    Viseme,
};
use eframe::egui::{self, RichText, Sense};

use super::labels::{EYELIDS, VISEMES};
use super::{Ctx, left_out, made_for, seg_choice, stale_list};
use crate::widgets::{self, Dropdown, MenuEntry, Section};

/// The purpose without its settings, for the dropdown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Unassigned,
    Ignored,
    Viseme,
    Eyelid,
    Toggle,
    Slider,
    /// Resonite face tracking; set by the default rules (choosing one in the UI is task 040).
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
        ShapeKeyPurpose::Toggle(_) => Kind::Toggle,
        ShapeKeyPurpose::Slider(_) => Kind::Slider,
        ShapeKeyPurpose::Expression { .. } => Kind::Expression,
    }
}

/// A fresh purpose of a kind; a viseme / eyelid gets the first one not used yet.
fn purpose_of(kind: Kind, config: &AvatarConfig) -> ShapeKeyPurpose {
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
        Kind::Toggle => ShapeKeyPurpose::Toggle(ShapeKeyToggle::default()),
        Kind::Slider => ShapeKeyPurpose::Slider(Slider::default()),
        // only offered for a key that has one (the default rules set it; task 040 lets the user pick)
        Kind::Expression => ShapeKeyPurpose::Expression {
            expression: FaceExpression::ALL[0],
        },
    }
}

/// The key name without a toggle suffix (`Jacket_off` -> `Jacket`): the label a toggle gets when none is typed.
fn auto_label(key: &str) -> &str {
    let lower = key.to_lowercase();
    for suffix in ["_off", "_on", "_toggle"] {
        if lower.ends_with(suffix) && key.len() > suffix.len() {
            return &key[..key.len() - suffix.len()];
        }
    }
    key
}

/// View-local state: the filter, the open groups, the key whose settings are shown under the table.
#[derive(Default)]
pub struct State {
    filter: String,
    open: HashSet<(String, Option<String>)>,
    selected: Option<(String, String)>,
}

impl State {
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
        let needle = self.filter.trim().to_lowercase();
        // Where each key's settings are in the config, looked up once per frame instead of once per row.
        let mut index: HashMap<(String, String), usize> = config
            .shape_keys
            .iter()
            .enumerate()
            .map(|(i, k)| ((k.mesh.clone(), k.key.clone()), i))
            .collect();
        // Which key has which viseme / eyelid, for the "taken" notes and the duplicate marks.
        let taken: Vec<(ShapeKeyPurpose, String, String)> = config
            .shape_keys
            .iter()
            .filter(|k| {
                matches!(
                    k.purpose,
                    ShapeKeyPurpose::Viseme { .. } | ShapeKeyPurpose::Eyelid { .. }
                )
            })
            .map(|k| (k.purpose.clone(), k.mesh.clone(), k.key.clone()))
            .collect();
        let mut any = false;
        Section::untitled().show(ui, |ui| {
            egui::Grid::new("shape-keys")
                .spacing(c.metrics.grid_spacing)
                .show(ui, |ui| {
                    c.label(ui, "config-shape-key");
                    c.label(ui, "config-purpose");
                    c.label(ui, "config-built-for");
                    if c.unity() {
                        widgets::heading(ui, c.tr("platform-unity"));
                    }
                    if c.resonite() {
                        widgets::heading(ui, c.tr("platform-resonite"));
                    }
                    ui.end_row();
                    for mesh in &model.meshes {
                        // Keys in a row with the same section form one group, in model order.
                        let mut groups: Vec<(Option<&str>, Vec<_>)> = Vec::new();
                        for key in mesh.shape_keys.iter().filter(|k| !k.separator) {
                            if !needle.is_empty() && !key.name.to_lowercase().contains(&needle) {
                                continue;
                            }
                            let s = key.section.as_deref();
                            match groups.last_mut() {
                                Some((last, list)) if *last == s => list.push(key),
                                _ => groups.push((s, vec![key])),
                            }
                        }
                        for (section, keys) in groups {
                            any = true;
                            let id = (mesh.name.clone(), section.map(str::to_owned));
                            // Groups start closed (opening hundreds of rows at once is slow); a filter opens them.
                            let open = !needle.is_empty() || self.open.contains(&id);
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
                            if r.clicked() && needle.is_empty() {
                                if open {
                                    self.open.remove(&id);
                                } else {
                                    self.open.insert(id.clone());
                                }
                            }
                            ui.end_row();
                            if !open {
                                continue;
                            }
                            for key in keys {
                                self.key_row(
                                    ui,
                                    c,
                                    config,
                                    &mut index,
                                    &taken,
                                    &mesh.name,
                                    &key.name,
                                    key.moves_vertices,
                                );
                                ui.end_row();
                            }
                        }
                    }
                });
            if !any {
                c.muted(ui, c.tr("config-shape-keys-none"));
            }
        });

        self.details(ui, c, config, &index);

        // Keys in the config the model no longer has.
        let stale: Vec<String> = config
            .shape_keys
            .iter()
            .filter(|k| !c.shape_key_names(&k.mesh).contains(&k.key))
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
        moves_vertices: bool,
    ) {
        let at = index.get(&(mesh.to_owned(), key.to_owned())).copied();
        let mut purpose = at
            .map(|i| config.shape_keys[i].purpose.clone())
            .unwrap_or(ShapeKeyPurpose::Unassigned);
        let before = purpose.clone();
        // Another key with the same viseme / eyelid (only one key can have each; Unity only).
        let twice = taken
            .iter()
            .find(|(p, m, k)| c.unity() && *p == purpose && !(m == mesh && k == key))
            .map(|(_, _, k)| k.clone());
        let selected = self.selected.as_ref() == Some(&(mesh.to_owned(), key.to_owned()));

        // Key name: click to show its settings under the table.
        ui.horizontal(|ui| {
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
            if let Some(other) = &twice {
                widgets::tip(
                    ui,
                    c.tr_args("config-purpose-used-twice", &[("key", other.clone())]),
                );
            } else if !moves_vertices {
                widgets::tip(ui, c.tr("config-shape-key-moves-nothing-hint"));
            }
        });

        // Purpose. Visemes and eyelids are Avatar Descriptor settings: Unity only (a key that has one keeps it).
        let mut k = kind(&purpose);
        let kinds: Vec<MenuEntry<Kind>> = KINDS
            .iter()
            .filter(|(o, _)| c.unity() || *o == k || !matches!(o, Kind::Viseme | Kind::Eyelid))
            .filter(|(o, _)| *o == k || *o != Kind::Expression)
            .map(|(o, key)| MenuEntry::item(*o, c.tr(key)))
            .collect();
        let shown = KINDS
            .iter()
            .find(|(o, _)| *o == k)
            .map(|(_, key)| c.tr(key))
            .unwrap_or_default();
        if Dropdown::new((mesh, key, "purpose"), shown)
            .width(170.0)
            .show(ui, &mut k, &kinds)
        {
            purpose = purpose_of(k, config);
            if matches!(k, Kind::Toggle | Kind::Slider) {
                self.selected = Some((mesh.to_owned(), key.to_owned()));
            }
        }

        // Made for.
        let lip = c.tr("config-lip-sync-resonite");
        ui.push_id((mesh, key, "made-for"), |ui| match &mut purpose {
            ShapeKeyPurpose::Toggle(t) => {
                made_for(ui, c, &mut t.unity, &mut t.resonite, true, [None, None]);
            }
            ShapeKeyPurpose::Slider(s) => {
                made_for(ui, c, &mut s.unity, &mut s.resonite, true, [None, None]);
            }
            ShapeKeyPurpose::Viseme { .. } | ShapeKeyPurpose::Eyelid { .. } => {
                // Always VRChat; Resonite sets up lip sync and eyes itself.
                let (mut u, mut r) = (true, false);
                made_for(ui, c, &mut u, &mut r, false, [None, Some(lip)]);
            }
            _ => {
                ui.label("");
            }
        });

        // VRChat column.
        if c.unity() {
            ui.push_id((mesh, key, "unity"), |ui| {
                ui.horizontal(|ui| match &mut purpose {
                    ShapeKeyPurpose::Viseme { viseme } => {
                        let entries: Vec<MenuEntry<Viseme>> = VISEMES
                            .iter()
                            .map(|(v, k)| {
                                let other = taken
                                    .iter()
                                    .find(|(p, m, kk)| {
                                        *p == ShapeKeyPurpose::Viseme { viseme: *v }
                                            && !(m == mesh && kk == key)
                                    })
                                    .map(|(_, _, kk)| kk.clone());
                                MenuEntry::item(*v, c.tr(k)).note(other)
                            })
                            .collect();
                        let shown = VISEMES
                            .iter()
                            .find(|(v, _)| v == viseme)
                            .map(|(_, k)| c.tr(k))
                            .unwrap_or_default();
                        Dropdown::new("viseme", shown)
                            .width(80.0)
                            .warn(twice.is_some())
                            .show(ui, viseme, &entries);
                    }
                    ShapeKeyPurpose::Eyelid { eyelid } => {
                        let entries: Vec<MenuEntry<Eyelid>> = EYELIDS
                            .iter()
                            .map(|(e, k)| {
                                let other = taken
                                    .iter()
                                    .find(|(p, m, kk)| {
                                        *p == ShapeKeyPurpose::Eyelid { eyelid: *e }
                                            && !(m == mesh && kk == key)
                                    })
                                    .map(|(_, _, kk)| kk.clone());
                                MenuEntry::item(*e, c.tr(k)).note(other)
                            })
                            .collect();
                        let shown = EYELIDS
                            .iter()
                            .find(|(e, _)| e == eyelid)
                            .map(|(_, k)| c.tr(k))
                            .unwrap_or_default();
                        Dropdown::new("eyelid", shown)
                            .width(140.0)
                            .warn(twice.is_some())
                            .show(ui, eyelid, &entries);
                    }
                    ShapeKeyPurpose::Toggle(t) => {
                        widgets::checkbox(ui, &mut t.saved, c.tr("config-saved"))
                            .on_hover_text(c.tr("config-saved-hint"));
                        widgets::checkbox(ui, &mut t.uv_discard, c.tr("config-uv-discard"));
                        widgets::tip(ui, c.tr("config-uv-discard-hint"));
                    }
                    ShapeKeyPurpose::Slider(s) => {
                        widgets::checkbox(ui, &mut s.saved, c.tr("config-saved"))
                            .on_hover_text(c.tr("config-saved-hint"));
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
                        .on_hover_text(c.tr("config-resonite-step-hint"));
                }
                _ => {
                    ui.label("");
                }
            });
        }

        if purpose != before {
            match at {
                Some(i) => config.shape_keys[i].purpose = purpose,
                None => {
                    index.insert((mesh.to_owned(), key.to_owned()), config.shape_keys.len());
                    config.shape_keys.push(ShapeKeyConfig {
                        mesh: mesh.to_owned(),
                        key: key.to_owned(),
                        purpose,
                    });
                }
            }
        }
    }

    /// The label, menu and values of the toggle or slider picked in the table.
    fn details(
        &mut self,
        ui: &mut egui::Ui,
        c: &Ctx,
        config: &mut AvatarConfig,
        index: &HashMap<(String, String), usize>,
    ) {
        let Some((mesh, key)) = self.selected.clone() else {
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
        let purpose = &mut config.shape_keys[i].purpose;
        let (what, unity, resonite) = match purpose {
            ShapeKeyPurpose::Toggle(t) => ("purpose-toggle", t.unity, t.resonite),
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
            .note(RichText::new(note).color(c.palette.muted))
            .show(ui, |ui| {
                egui::Grid::new("key-details")
                    .spacing(c.metrics.grid_spacing)
                    .show(ui, |ui| match purpose {
                        ShapeKeyPurpose::Toggle(t) => {
                            let l = c.label(ui, "config-label");
                            widgets::text_field(
                                ui,
                                &mut t.label,
                                auto_label(&key),
                                c.metrics.field_width,
                                false,
                            )
                            .labelled_by(l.id);
                            ui.end_row();
                            let l = c.label(ui, "config-menu");
                            widgets::text_field(
                                ui,
                                &mut t.menu,
                                &menu_hint,
                                c.metrics.field_width,
                                false,
                            )
                            .labelled_by(l.id);
                            ui.end_row();
                            c.label(ui, "config-starts");
                            seg_choice(
                                ui,
                                c,
                                &mut t.default_on,
                                &[(false, "config-off"), (true, "config-on")],
                            );
                            ui.end_row();
                            c.label(ui, "config-off-on-values");
                            ui.horizontal(|ui| {
                                widgets::unit_slider(ui, &mut t.off_value, c.tr("config-off"));
                                widgets::unit_slider(ui, &mut t.on_value, c.tr("config-on"));
                            });
                            ui.end_row();
                        }
                        ShapeKeyPurpose::Slider(s) => {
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
                        _ => {}
                    });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_labels_drop_the_suffix() {
        assert_eq!(auto_label("Jacket_off"), "Jacket");
        assert_eq!(auto_label("Socks_Toggle"), "Socks");
        assert_eq!(auto_label("_on"), "_on");
        assert_eq!(auto_label("Smile"), "Smile");
    }
}
