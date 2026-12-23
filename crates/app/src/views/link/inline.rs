//! The live link on the module pages (task 132; doc/ui/bones.md, in-game values, Take and Send; doc/ui/meshes.md,
//! the in-game state): the thin adapter the config views draw through. It implements the config views' own hook
//! (`views::config::in_game::InGame`), so they name no link type: the values come from the modules' API
//! (`avipack_link::modules::dynamic_bones::in_game`, `meshes::in_game`) on the current comparison, Take turns
//! in-game values into a config edit the page applies, Send asks the comparison for a sync ([`SendWhat`]) whose
//! confirm, progress and report ([`super::sync`]) show where it was asked for.

use crate::widgets::HintExt as _;
use std::cell::RefCell;

use avipack_core::config::{ColliderSphere, DynamicBoneBone, DynamicBoneSettings};
use avipack_i18n::{FluentArgs, Localizer};
use avipack_link::compare::{AppValue, FieldMut, How, InGame as Value, Note, RowKind, Score, same};
use avipack_link::modules::colliders::{self, InGameSphere, WorldOnlySphere};
use avipack_link::modules::dynamic_bones::InGameChain;
use avipack_link::modules::meshes::InGameMesh;
use eframe::egui::{self, RichText};

use super::compare::{BUILDING, Compared, SendWhat, counts_text, field_text, shown_text};
use super::refresh::{Item, Marker};
use super::state::LinkState;
use super::sync::{Action, note_text};
use crate::theme;
use crate::views::config::in_game::{
    BarActions, ChainRef, ColliderRef, Existing, Field, InGame, NewChain, NewCollider,
};
use crate::widgets::{self, Dropdown, Icon, MenuEntry};

/// The module the Bones page shows.
const BONES: &str = "dynamic_bones";
/// The module of the Bones page's colliders.
const COLLIDERS: &str = "colliders";
/// The module Meshes & variants shows.
const MESHES: &str = "meshes";

/// The hook for one frame: the link's state, and the chain whose values are drawn.
pub struct Inline<'a> {
    link: RefCell<&'a mut LinkState>,
    roots: RefCell<Vec<String>>,
    /// The collider the page has picked.
    collider: RefCell<Option<String>>,
}

impl<'a> Inline<'a> {
    pub fn new(link: &'a mut LinkState) -> Self {
        Self {
            link: RefCell::new(link),
            roots: RefCell::new(Vec::new()),
            collider: RefCell::new(None),
        }
    }

    /// The current comparison, while it is of the last read.
    fn result<R>(&self, f: impl FnOnce(&Compared) -> R) -> Option<R> {
        let link = self.link.borrow();
        link.compare.current(&link.world).map(f)
    }

    /// Whether anything is read, built, planned or written: Take and Send wait.
    fn busy(&self) -> bool {
        let link = self.link.borrow();
        link.world.busy()
            || link.compare.building()
            || link.compare.sync.active()
            || link.compare.send_waiting()
    }

    /// The world's chains a project chain gives (matched by root bone), not those only in the world.
    fn matched<R>(&self, roots: &[String], f: impl FnOnce(&[&InGameChain]) -> R) -> Option<R> {
        self.result(|r| {
            let found: Vec<&InGameChain> = r
                .chains
                .iter()
                .filter(|c| c.kind != RowKind::OnlyInWorld && roots.contains(&c.root))
                .collect();
            f(&found)
        })
    }

    fn send(&self, what: SendWhat) {
        self.link.borrow_mut().compare.request_send(what);
    }

    /// The confirm, progress or report of a Send asked for at `from`, and what the user does in it.
    fn sync_box(&self, ui: &mut egui::Ui, i18n: &Localizer, from: &SendWhat) {
        let mut link = self.link.borrow_mut();
        if link.compare.sent_from.as_ref() != Some(from) {
            return;
        }
        let p = theme::palette(ui);
        if link.compare.send_waiting() && link.compare.building() {
            ui.label(RichText::new(i18n.tr(BUILDING)).color(p.muted));
        }
        let avatar = link
            .world
            .live
            .as_ref()
            .map(|l| l.avatar.tree.root_name.clone())
            .unwrap_or_default();
        let mut actions = Vec::new();
        link.compare
            .sync
            .show(ui, i18n, &p, from.module(), &avatar, &mut actions);
        let LinkState { compare, world, .. } = &mut **link;
        for a in actions {
            if matches!(a, Action::Close | Action::Cancel) {
                compare.sent_from = None;
            }
            compare.act(a, world);
        }
    }
}

/// An item's re-read marker (task 136): "reading…" while a slow one runs, a warning when the last one failed.
pub(super) fn reread_marker(ui: &mut egui::Ui, i18n: &Localizer, marker: Option<Marker>) {
    let p = theme::palette(ui);
    match marker {
        Some(Marker::Reading) => {
            ui.label(RichText::new(i18n.tr("link-reread-reading")).color(p.muted))
                .on_hover_hint(i18n.tr("link-reread-reading-hint"));
        }
        Some(Marker::Failed(e)) => {
            let mut a = FluentArgs::new();
            a.set("error", e);
            ui.label(RichText::new(i18n.tr("link-reread-failed")).color(p.warning))
                .on_hover_hint(i18n.tr_args("link-reread-failed-hint", &a));
        }
        None => {}
    }
}

/// A float as the in-game value shows it: up to four decimals, no trailing zeros.
fn number(f: f64) -> String {
    let s = format!("{f:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

fn value_text(i18n: &Localizer, v: &AppValue) -> String {
    match v {
        AppValue::Num(f) => number(*f),
        AppValue::Bool(true) => i18n.tr("link-value-yes"),
        AppValue::Bool(false) => i18n.tr("link-value-no"),
        AppValue::Xyz(x) => format!("{}, {}, {}", number(x[0]), number(x[1]), number(x[2])),
    }
}

fn field_mut<'f>(f: &'f mut Field<'_>) -> FieldMut<'f> {
    match f {
        Field::Num(v) => FieldMut::Num(v),
        Field::Bool(v) => FieldMut::Bool(v),
        Field::Xyz(v) => FieldMut::Xyz(v),
    }
}

/// A small mark in the in-game colour with its words for screen readers and on hover: a dot (the same in the
/// game) or a diamond (something differs in the game).
fn mark(ui: &mut egui::Ui, diamond: bool, words: &str) -> egui::Response {
    let p = theme::palette(ui);
    let (rect, r) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
    let c = rect.center();
    if diamond {
        let d = 4.0;
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                c + egui::vec2(0.0, -d),
                c + egui::vec2(d, 0.0),
                c + egui::vec2(0.0, d),
                c + egui::vec2(-d, 0.0),
            ],
            p.in_game,
            egui::Stroke::NONE,
        ));
    } else {
        ui.painter().circle_filled(c, 3.0, p.in_game);
    }
    let words = words.to_owned();
    ui.ctx().accesskit_node_builder(r.id, |b| {
        b.set_role(egui::accesskit::Role::Image);
        b.set_label(words.clone());
    });
    r.on_hover_hint(words)
}

/// The in-game value in its colour; clickable when `click` (hover: what a click does). True when clicked.
fn blue(ui: &mut egui::Ui, i18n: &Localizer, text: &str, hint: &str, click: bool) -> bool {
    let p = theme::palette(ui);
    let label = egui::Label::new(RichText::new(text).color(p.in_game)).sense(if click {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    });
    let r = ui.add(label);
    let mut a = FluentArgs::new();
    a.set("value", text);
    let name = i18n.tr_args("link-in-game-label", &a);
    // read out with what it is: a value to click as a button, else as text saying it is the game's
    ui.ctx().accesskit_node_builder(r.id, |b| {
        if click {
            b.set_role(egui::accesskit::Role::Button);
        } else {
            b.set_value(name.clone());
        }
        b.set_label(name.clone());
    });
    let r = r.on_hover_hint(hint);
    if click {
        r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
    } else {
        false
    }
}

/// "driven" in the in-game colour.
fn driven(ui: &mut egui::Ui, i18n: &Localizer) {
    blue(
        ui,
        i18n,
        &i18n.tr("link-in-game-driven"),
        &i18n.tr("link-in-game-driven-hint"),
        false,
    );
}

/// Draws one in-game value after the app's: the dot when the same, else the value to click (it is written into
/// `field`). `values`: the in-game value of each matched chain.
fn show_value(ui: &mut egui::Ui, i18n: &Localizer, values: &[&Value], mut field: Field<'_>) {
    if values.iter().any(|v| matches!(v, Value::Driven)) {
        driven(ui, i18n);
        return;
    }
    let app = AppValue::read(&field_mut(&mut field));
    let world: Vec<&avipack_core::resonite::expected::Typed> = values
        .iter()
        .filter_map(|v| match v {
            Value::Value(t) => Some(t),
            _ => None,
        })
        .collect();
    if world.is_empty() {
        return;
    }
    let Some(t) = world.iter().find(|t| !same(t, &app)) else {
        mark(ui, false, &i18n.tr("link-in-game-same"));
        return;
    };
    let Some(v) = AppValue::of(t) else {
        return;
    };
    let text = value_text(i18n, &v);
    let mut a = FluentArgs::new();
    a.set("value", text.as_str());
    if blue(
        ui,
        i18n,
        &text,
        &i18n.tr_args("link-in-game-hint", &a),
        true,
    ) {
        v.write(field_mut(&mut field));
    }
}

/// A Take or Send button with its icon; greyed with `why` on hover. True when clicked.
fn icon_button(
    ui: &mut egui::Ui,
    enabled: bool,
    icon: Icon,
    text: String,
    hint: String,
    why: Option<String>,
) -> bool {
    ui.add_enabled_ui(enabled, |ui| {
        widgets::button_icon(ui, icon, text)
            .on_hover_hint(&hint)
            .on_disabled_hover_hint(why.unwrap_or(hint))
            .clicked()
    })
    .inner
}

/// A match's score after its item (task 135): "72 % match" for a guess (warning colour below the threshold),
/// "linked by hand", nothing for an exact match.
fn score_label(ui: &mut egui::Ui, i18n: &Localizer, score: Score) {
    let p = theme::palette(ui);
    let mut a = FluentArgs::new();
    a.set("percent", score.percent);
    match score.how {
        How::Exact => {}
        How::ByHand => {
            ui.label(RichText::new(i18n.tr("link-match-by-hand")).color(p.muted))
                .on_hover_hint(i18n.tr("link-match-by-hand-hint"));
        }
        How::Guessed => {
            let color = if score.flagged() {
                p.warning
            } else {
                p.in_game
            };
            ui.label(RichText::new(i18n.tr_args("link-match-score", &a)).color(color))
                .on_hover_hint(i18n.tr_args("link-match-score-hint", &a));
        }
    }
}

impl Inline<'_> {
    /// "Match with…" (task 135): the world's things of `module` the project row can be matched with by hand, best
    /// guesses first with their score; picking one links them for the session.
    fn match_with(
        &self,
        ui: &mut egui::Ui,
        i18n: &Localizer,
        module: &'static str,
        project_row: usize,
    ) {
        let candidates = self.link.borrow().compare.candidates(module, project_row);
        if candidates.is_empty() {
            return;
        }
        let entries: Vec<MenuEntry<Option<usize>>> = candidates
            .iter()
            .map(|(i, name, pc)| {
                let mut a = FluentArgs::new();
                a.set("name", name.as_str());
                a.set("percent", *pc);
                MenuEntry::item(Some(*i), i18n.tr_args("link-match-candidate", &a))
            })
            .collect();
        let mut picked: Option<usize> = None;
        let hint = i18n.tr("link-match-with-hint");
        ui.add_enabled_ui(!self.busy(), |ui| {
            Dropdown::new(
                ("link-match-with", module, project_row),
                i18n.tr("link-match-with"),
            )
            .hover(&hint)
            .show(ui, &mut picked, &entries);
        });
        if let Some(w) = picked {
            self.link.borrow_mut().compare.link(module, project_row, w);
        }
    }
}

impl InGame for Inline<'_> {
    fn active(&self) -> bool {
        self.result(|_| ()).is_some()
    }

    fn version(&self) -> u64 {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        self.result(Compared::made_of).hash(&mut h);
        h.finish()
    }

    fn bones_bar(&self, ui: &mut egui::Ui, i18n: &Localizer, can_take: bool) -> BarActions {
        let mut out = BarActions::default();
        let Some(Some((counts, differs))) = self.result(|r| {
            r.modules.iter().find(|m| m.id == BONES).map(|m| {
                (
                    counts_text(i18n, m),
                    m.counts.differs > 0 || m.counts.only_in_project > 0,
                )
            })
        }) else {
            return out;
        };
        let busy = self.busy();
        let reading = self.link.borrow().world.busy();
        let p = theme::palette(ui);
        ui.horizontal_wrapped(|ui| {
            out.take_all = icon_button(
                ui,
                can_take && !busy,
                Icon::Take,
                i18n.tr("link-take-all"),
                i18n.tr("link-take-all-hint"),
                (!can_take).then(|| i18n.tr("link-take-same")),
            );
            if icon_button(
                ui,
                (differs || can_take) && !busy,
                Icon::Send,
                i18n.tr("link-send-all"),
                i18n.tr("link-send-all-hint"),
                None,
            ) {
                self.send(SendWhat::All);
            }
            if icon_button(
                ui,
                !reading,
                Icon::Refresh,
                i18n.tr("link-refresh"),
                i18n.tr("link-refresh-hint"),
                None,
            ) {
                self.link.borrow_mut().world.refresh_read();
            }
            let mut a = FluentArgs::new();
            a.set("counts", counts);
            ui.label(RichText::new(i18n.tr_args("link-bones-in-game", &a)).color(p.muted));
        });
        self.sync_box(ui, i18n, &SendWhat::All);
        // a chain's box whose chain is not shown now (another one was picked; the page names the picked one
        // through `begin_chain` before this)
        let from = self.link.borrow().compare.sent_from.clone();
        if let Some(from) = from
            && matches!(&from, SendWhat::Roots(roots) if *self.roots.borrow() != *roots)
        {
            self.sync_box(ui, i18n, &from);
        }
        ui.add_space(4.0);
        out
    }

    fn chain_bar(
        &self,
        ui: &mut egui::Ui,
        i18n: &Localizer,
        chain: &ChainRef<'_>,
        differs: bool,
    ) -> bool {
        // this chain's box is drawn here, not at the top
        *self.roots.borrow_mut() = chain.roots.to_vec();
        // fresh values when the chain is opened (task 136)
        let item = Item::Chain(chain.roots.to_vec());
        self.link.borrow_mut().show_item(ui.ctx(), item.clone());
        let Some((matched, kinds_differ)) = self.matched(chain.roots, |m| {
            (!m.is_empty(), m.iter().any(|c| c.kind != RowKind::Same))
        }) else {
            return false;
        };
        let project_only = self
            .result(|r| r.project_only.iter().any(|p| chain.roots.contains(&p.root)))
            .unwrap_or(false);
        let busy = self.busy();
        let p = theme::palette(ui);
        let mut take = false;
        ui.horizontal_wrapped(|ui| {
            let why = if !matched {
                Some(i18n.tr("link-take-not-in-game"))
            } else if !differs {
                Some(i18n.tr("link-take-same"))
            } else {
                None
            };
            take = icon_button(
                ui,
                matched && differs && !busy,
                Icon::Take,
                i18n.tr("link-take"),
                i18n.tr("link-take-hint"),
                why,
            );
            let hint = if project_only && !matched {
                "link-send-add-hint"
            } else {
                "link-send-hint"
            };
            if icon_button(
                ui,
                (project_only || (matched && (kinds_differ || differs))) && !busy,
                Icon::Send,
                i18n.tr("link-send"),
                i18n.tr(hint),
                None,
            ) {
                self.send(SendWhat::Roots(chain.roots.to_vec()));
            }
            let (key, color) = if matched && (differs || kinds_differ) {
                ("link-chain-differs", p.warning)
            } else if matched {
                ("link-chain-same", p.in_game)
            } else if project_only {
                ("link-chain-project-only", p.muted)
            } else {
                ("link-chain-not-matched", p.muted)
            };
            ui.label(RichText::new(i18n.tr(key)).color(color));
            // how well it matched, and a match by hand for one not found or guessed (task 135)
            let (score, row) = self
                .matched(chain.roots, |m| {
                    let score = Score::combine(m.iter().filter_map(|c| c.score));
                    (score, m.first().map(|c| c.row))
                })
                .unwrap_or((None, None));
            if let Some(s) = score {
                score_label(ui, i18n, s);
            }
            let project_row = if matched {
                row.filter(|_| score.is_some_and(|s| s.how == How::Guessed))
            } else {
                self.result(|r| {
                    r.project_only
                        .iter()
                        .find(|p| chain.roots.contains(&p.root))
                        .map(|p| p.row)
                })
                .flatten()
            };
            if let Some(pr) = project_row {
                self.match_with(ui, i18n, BONES, pr);
            }
            reread_marker(ui, i18n, self.link.borrow().marker(&item));
        });
        self.sync_box(ui, i18n, &SendWhat::Roots(chain.roots.to_vec()));
        take
    }

    fn begin_chain(&self, roots: &[String]) {
        *self.roots.borrow_mut() = roots.to_vec();
    }

    fn value(&self, ui: &mut egui::Ui, i18n: &Localizer, field: &str, value: Field<'_>) {
        let roots = self.roots.borrow().clone();
        let values: Option<Vec<Value>> = self.matched(&roots, |m| {
            m.iter().filter_map(|c| c.value(field).cloned()).collect()
        });
        if let Some(values) = values {
            let refs: Vec<&Value> = values.iter().collect();
            show_value(ui, i18n, &refs, value);
        }
    }

    fn bone_value(&self, ui: &mut egui::Ui, i18n: &Localizer, bone: &str, value: Field<'_>) {
        let roots = self.roots.borrow().clone();
        let radius = matches!(value, Field::Num(_));
        let values: Option<Vec<Value>> = self.matched(&roots, |m| {
            m.iter()
                .filter_map(|c| c.bone(bone))
                .filter_map(|b| {
                    let v = if radius {
                        b.radius.map(avipack_core::resonite::expected::Val::Float)
                    } else {
                        b.collide.map(avipack_core::resonite::expected::Val::Bool)
                    }?;
                    Some(Value::Value(avipack_core::resonite::expected::Typed {
                        ty: None,
                        value: v,
                    }))
                })
                .collect()
        });
        if let Some(values) = values {
            let refs: Vec<&Value> = values.iter().collect();
            show_value(ui, i18n, &refs, value);
        }
    }

    fn take(&self, chain: &ChainRef<'_>, d: &mut DynamicBoneSettings) -> bool {
        self.matched(chain.roots, |m| {
            let mut changed = false;
            for c in m {
                changed |= c.take(d, chain.bones);
            }
            changed
        })
        .unwrap_or(false)
    }

    fn differs(&self, chain: &ChainRef<'_>, d: &DynamicBoneSettings) -> bool {
        self.matched(chain.roots, |m| m.iter().any(|c| c.differs(d, chain.bones)))
            .unwrap_or(false)
    }

    fn only_in_game(
        &self,
        ui: &mut egui::Ui,
        i18n: &Localizer,
        has_bone: &dyn Fn(&str) -> bool,
        existing: &dyn Fn(&str, &[String]) -> Option<Existing>,
    ) -> Option<NewChain> {
        let chains: Vec<InGameChain> = self.result(|r| {
            r.chains
                .iter()
                .filter(|c| c.kind == RowKind::OnlyInWorld)
                .cloned()
                .collect()
        })?;
        if chains.is_empty() {
            return None;
        }
        let busy = self.busy();
        let p = theme::palette(ui);
        let mut out = None;
        ui.horizontal(|ui| {
            ui.label(RichText::new(i18n.tr("link-only-in-game")).color(p.in_game));
            widgets::tip(ui, i18n.tr("link-only-in-game-hint"));
        });
        for c in &chains {
            ui.push_id(("only-in-game", &c.slot, &c.root), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(&c.root).on_hover_hint(&c.slot);
                    let missing = std::iter::once(c.root.clone())
                        .chain(c.bones_below_root())
                        .find(|b| !has_bone(b));
                    let why = missing.as_ref().map(|b| {
                        let mut a = FluentArgs::new();
                        a.set("bone", b.as_str());
                        i18n.tr_args("link-take-bone-missing", &a)
                    });
                    if icon_button(
                        ui,
                        missing.is_none() && !busy,
                        Icon::Take,
                        i18n.tr("link-take"),
                        i18n.tr("link-take-new-hint"),
                        why,
                    ) {
                        out = Some(self.take_world_only(c, existing));
                    }
                    if icon_button(
                        ui,
                        !busy,
                        Icon::Send,
                        i18n.tr("link-send"),
                        i18n.tr("link-send-remove-hint"),
                        None,
                    ) {
                        self.send(SendWhat::WorldOnly {
                            slot: c.slot.clone(),
                            root: c.root.clone(),
                        });
                    }
                });
                self.sync_box(
                    ui,
                    i18n,
                    &SendWhat::WorldOnly {
                        slot: c.slot.clone(),
                        root: c.root.clone(),
                    },
                );
            });
        }
        out
    }

    fn begin_collider(&self, name: &str) {
        *self.collider.borrow_mut() = Some(name.to_owned());
    }

    fn colliders_bar(&self, ui: &mut egui::Ui, i18n: &Localizer, can_take: bool) -> bool {
        let Some(Some((counts, differs))) = self.result(|r| {
            r.modules
                .iter()
                .find(|m| m.id == COLLIDERS && !m.rows.is_empty())
                .map(|m| {
                    (
                        counts_text(i18n, m),
                        m.counts.differs > 0 || m.counts.only_in_project > 0,
                    )
                })
        }) else {
            return false;
        };
        let busy = self.busy();
        let p = theme::palette(ui);
        let mut take = false;
        // the page can be wider than what is seen of it: wrap where that ends
        let seen = ui.clip_rect().right() - ui.cursor().left();
        ui.horizontal_wrapped(|ui| {
            ui.set_max_width(seen.clamp(200.0, ui.available_width().max(200.0)));
            take = icon_button(
                ui,
                can_take && !busy,
                Icon::Take,
                i18n.tr("link-take-all-colliders"),
                i18n.tr("link-take-all-colliders-hint"),
                (!can_take).then(|| i18n.tr("link-take-same")),
            );
            if icon_button(
                ui,
                (differs || can_take) && !busy,
                Icon::Send,
                i18n.tr("link-send-all-colliders"),
                i18n.tr("link-send-all-colliders-hint"),
                None,
            ) {
                self.send(SendWhat::Colliders);
            }
            let mut a = FluentArgs::new();
            a.set("counts", counts);
            ui.label(RichText::new(i18n.tr_args("link-colliders-in-game", &a)).color(p.muted))
                .on_hover_hint(i18n.tr("link-colliders-in-game-hint"));
        });
        // the box of a Send all, and of one whose collider is not shown now (another entry was picked, or it was
        // only in the game and is gone)
        let from = self.link.borrow().compare.sent_from.clone();
        let here = match &from {
            Some(SendWhat::Colliders) => true,
            Some(SendWhat::Collider(name)) => self.collider.borrow().as_ref() != Some(name),
            Some(SendWhat::WorldOnlyCollider(key)) => self
                .result(|r| !r.spheres_world_only.iter().any(|s| s.key == *key))
                .unwrap_or(true),
            _ => false,
        };
        if let Some(from) = from.filter(|_| here) {
            self.sync_box(ui, i18n, &from);
        }
        ui.add_space(4.0);
        take
    }

    fn collider_bar(
        &self,
        ui: &mut egui::Ui,
        i18n: &Localizer,
        c: &ColliderRef<'_>,
        table: bool,
    ) -> bool {
        let Some((count, bone)) = self.result(|r| {
            let (n, bone) = r.collider_as_compared(c.name);
            (n, bone.map(str::to_owned))
        }) else {
            return false;
        };
        let want = if c.used { c.spheres.len() } else { 0 };
        if count != want || (count > 0 && bone.as_deref() != Some(c.bone)) {
            self.link
                .borrow_mut()
                .compare
                .collider_changed(c.name, want, c.bone);
        }
        // fresh values when the collider is opened
        let item = Item::Collider(c.name.to_owned());
        self.link.borrow_mut().show_item(ui.ctx(), item.clone());
        let spheres = self.spheres(c);
        let missing: Vec<usize> = self
            .result(|r| {
                r.spheres_project_only
                    .iter()
                    .filter(|s| s.collider == c.name)
                    .map(|s| s.row)
                    .collect()
            })
            .unwrap_or_default();
        let differs = self.collider_differs(c);
        // by the page's values, not the comparison's: after a Take nothing differs any more
        let sends = differs || !missing.is_empty() || spheres.iter().any(|s| !s.other.is_empty());
        let busy = self.busy();
        let p = theme::palette(ui);
        let mut take = false;
        ui.horizontal_wrapped(|ui| {
            let why = if spheres.is_empty() {
                Some(i18n.tr("link-take-no-collider"))
            } else {
                (!differs).then(|| i18n.tr("link-take-same"))
            };
            take = icon_button(
                ui,
                differs && !busy,
                Icon::Take,
                i18n.tr("link-take"),
                i18n.tr("link-take-collider-hint"),
                why,
            );
            if icon_button(
                ui,
                sends && !busy,
                Icon::Send,
                i18n.tr("link-send"),
                i18n.tr(if spheres.is_empty() {
                    "link-send-collider-add-hint"
                } else {
                    "link-send-collider-hint"
                }),
                None,
            ) {
                self.send(SendWhat::Collider(c.name.to_owned()));
            }
            let mut a = FluentArgs::new();
            a.set("missing", missing.len());
            a.set("count", missing.len() + spheres.len());
            let (text, color) = if c.spheres.is_empty() {
                (i18n.tr("link-collider-no-spheres"), p.muted)
            } else if !c.used {
                (i18n.tr("link-collider-unused"), p.muted)
            } else if spheres.is_empty() {
                (i18n.tr("link-collider-project-only"), p.muted)
            } else if !missing.is_empty() {
                (i18n.tr_args("link-collider-part-missing", &a), p.warning)
            } else if sends {
                (i18n.tr("link-chain-differs"), p.warning)
            } else if spheres.iter().any(|s| s.kind == RowKind::NotComparable) {
                (i18n.tr("link-collider-not-comparable"), p.warning)
            } else {
                (i18n.tr("link-chain-same"), p.in_game)
            };
            ui.label(RichText::new(text).color(color));
            let score = Score::combine(spheres.iter().filter_map(|s| s.score));
            if let Some(s) = score {
                score_label(ui, i18n, s);
            }
            // one at a time: the first sphere not found, else the first found by a guess
            let row = missing.first().copied().or_else(|| {
                spheres
                    .iter()
                    .find(|s| s.score.is_some_and(|s| s.how == How::Guessed))
                    .map(|s| s.row)
            });
            if let Some(row) = row {
                self.match_with(ui, i18n, COLLIDERS, row);
            }
            reread_marker(ui, i18n, self.link.borrow().marker(&item));
        });
        self.collider_lines(ui, i18n, c, &spheres, table, sends);
        self.sync_box(ui, i18n, &SendWhat::Collider(c.name.to_owned()));
        take
    }

    fn sphere_value(
        &self,
        ui: &mut egui::Ui,
        i18n: &Localizer,
        collider: &str,
        sphere: usize,
        value: Field<'_>,
    ) {
        let world = self.result(|r| {
            r.spheres
                .iter()
                .find(|s| s.collider == collider && s.sphere == sphere)
                .map(|s| match value {
                    Field::Num(_) => s.radius.clone(),
                    _ => s.offset.clone(),
                })
        });
        if let Some(Some(v)) = world {
            show_value(ui, i18n, &[&v], value);
        }
    }

    fn take_collider(&self, c: &ColliderRef<'_>, spheres: &mut [ColliderSphere]) -> bool {
        let mut changed = false;
        for s in self.spheres(c) {
            if let Some(into) = spheres.get_mut(s.sphere) {
                changed |= s.take(into);
            }
        }
        changed
    }

    fn collider_differs(&self, c: &ColliderRef<'_>) -> bool {
        self.spheres(c)
            .iter()
            .any(|s| c.spheres.get(s.sphere).is_some_and(|x| s.differs(x)))
    }

    fn colliders_only_in_game(
        &self,
        ui: &mut egui::Ui,
        i18n: &Localizer,
        has_bone: &dyn Fn(&str) -> bool,
        existing: &dyn Fn(&str, &ColliderSphere) -> Option<String>,
    ) -> Option<NewCollider> {
        let spheres: Vec<WorldOnlySphere> = self.result(|r| r.spheres_world_only.clone())?;
        if spheres.is_empty() {
            return None;
        }
        let busy = self.busy();
        let p = theme::palette(ui);
        let mut out = None;
        ui.horizontal(|ui| {
            ui.label(RichText::new(i18n.tr("link-colliders-only-in-game")).color(p.in_game));
            widgets::tip(ui, i18n.tr("link-colliders-only-in-game-hint"));
        });
        for s in &spheres {
            ui.push_id(("collider-only-in-game", s.key.to_string()), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(&s.name).on_hover_hint(&s.key.slot);
                    let arg = |key: &str, name: &str, value: &str| {
                        let mut a = FluentArgs::new();
                        a.set(name.to_owned(), value.to_owned());
                        i18n.tr_args(key, &a)
                    };
                    let take = match &s.take {
                        Err(note) => Err(note_text(i18n, note)),
                        Ok((bone, _)) if !has_bone(bone) => {
                            Err(arg("link-take-bone-missing", "bone", bone))
                        }
                        Ok((bone, sphere)) => match existing(bone, sphere) {
                            Some(name) => Err(arg("link-take-collider-exists", "name", &name)),
                            None => Ok((bone, sphere)),
                        },
                    };
                    if icon_button(
                        ui,
                        take.is_ok() && !busy,
                        Icon::Take,
                        i18n.tr("link-take"),
                        i18n.tr("link-take-new-collider-hint"),
                        take.as_ref().err().cloned(),
                    ) && let Ok((bone, sphere)) = take
                    {
                        out = Some(NewCollider {
                            name: s.name.clone(),
                            bone: bone.clone(),
                            sphere: sphere.clone(),
                            chains: s.chains.clone(),
                        });
                    }
                    if icon_button(
                        ui,
                        !busy,
                        Icon::Send,
                        i18n.tr("link-send"),
                        i18n.tr("link-send-collider-remove-hint"),
                        None,
                    ) {
                        self.send(SendWhat::WorldOnlyCollider(s.key.clone()));
                    }
                });
                self.sync_box(ui, i18n, &SendWhat::WorldOnlyCollider(s.key.clone()));
            });
        }
        out
    }

    fn mesh_marker(&self, ui: &mut egui::Ui, i18n: &Localizer, variant: Option<&str>, mesh: &str) {
        let Some(m) = self.mesh(variant, mesh) else {
            return;
        };
        // how well it matched, and a match by hand for one not found or guessed (task 135)
        if let Some(s) = m.score {
            score_label(ui, i18n, s);
        }
        if m.in_project && (!m.in_world || m.score.is_some_and(|s| s.how == How::Guessed)) {
            self.match_with(ui, i18n, MESHES, m.row);
        }
        if m.details.is_empty() {
            return;
        }
        let lines: Vec<String> = m
            .details
            .iter()
            .map(|f| {
                let mut a = FluentArgs::new();
                a.set("field", field_text(i18n, &f.field));
                a.set("project", shown_text(i18n, &f.project));
                a.set("world", shown_text(i18n, &f.world));
                i18n.tr_args("link-row-differs", &a)
            })
            .collect();
        mark(ui, true, &i18n.tr("link-mesh-differs")).on_hover_hint(widgets::hint_list("", &lines));
    }

    fn mesh_on(
        &self,
        ui: &mut egui::Ui,
        i18n: &Localizer,
        variant: Option<&str>,
        mesh: &str,
        on: bool,
    ) {
        let Some(m) = self.mesh(variant, mesh) else {
            return;
        };
        if m.in_world == on {
            mark(ui, false, &i18n.tr("link-in-game-same"));
            return;
        }
        let text = i18n.tr(if m.in_world {
            "link-value-yes"
        } else {
            "link-value-no"
        });
        let mut a = FluentArgs::new();
        a.set("value", text.as_str());
        blue(
            ui,
            i18n,
            &text,
            &i18n.tr_args("link-mesh-on-hint", &a),
            false,
        );
    }

    fn mesh_visible(
        &self,
        ui: &mut egui::Ui,
        i18n: &Localizer,
        variant: Option<&str>,
        mesh: &str,
        hidden: bool,
    ) {
        let Some(m) = self.mesh(variant, mesh) else {
            return;
        };
        let Some(visible) = m.visible else {
            return;
        };
        if m.visible_driven {
            driven(ui, i18n);
        } else if visible != hidden {
            mark(ui, false, &i18n.tr("link-in-game-same"));
        } else {
            let text = i18n.tr(if visible {
                "link-mesh-shown"
            } else {
                "link-mesh-hidden"
            });
            let mut a = FluentArgs::new();
            a.set("value", text.as_str());
            blue(
                ui,
                i18n,
                &text,
                &i18n.tr_args("link-mesh-visible-hint", &a),
                false,
            );
        }
    }

    fn meshes_summary(&self, ui: &mut egui::Ui, i18n: &Localizer, variant: Option<&str>) {
        let Some(Some(counts)) = self.result(|r| {
            (r.variant.as_deref() == variant)
                .then(|| r.modules.iter().find(|m| m.id == MESHES))
                .flatten()
                .map(|m| counts_text(i18n, m))
        }) else {
            return;
        };
        // fresh values when the table is shown (task 136)
        self.link.borrow_mut().show_item(ui.ctx(), Item::Meshes);
        let p = theme::palette(ui);
        let mut a = FluentArgs::new();
        a.set("counts", counts);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(i18n.tr_args("link-meshes-in-game", &a)).color(p.muted))
                .on_hover_hint(i18n.tr("link-matched-hint"));
            reread_marker(ui, i18n, self.link.borrow().marker(&Item::Meshes));
        });
    }

    fn meshes_only_in_game(&self, ui: &mut egui::Ui, i18n: &Localizer, variant: Option<&str>) {
        let names: Vec<String> = self
            .result(|r| {
                if r.variant.as_deref() != variant {
                    return Vec::new();
                }
                r.meshes
                    .iter()
                    .filter(|m| !m.in_project)
                    .map(|m| m.name.clone())
                    .collect()
            })
            .unwrap_or_default();
        if names.is_empty() {
            return;
        }
        let p = theme::palette(ui);
        let mut a = FluentArgs::new();
        a.set("names", names.join(", "));
        ui.label(RichText::new(i18n.tr_args("link-meshes-only-in-game", &a)).color(p.muted));
    }
}

impl Inline<'_> {
    /// The world's spheres of a project's collider, while the compared project has as many of them as the page: after a
    /// sphere was added or removed the numbers mean others until the project's side is built again.
    fn spheres(&self, c: &ColliderRef<'_>) -> Vec<InGameSphere> {
        self.result(|r| {
            if r.collider_as_compared(c.name).0 != c.spheres.len() {
                return Vec::new();
            }
            r.spheres
                .iter()
                .filter(|s| s.collider == c.name)
                .cloned()
                .collect()
        })
        .unwrap_or_default()
    }

    /// What a collider's state says in more words: values that differ and are not shown in the table, and the notes.
    fn collider_lines(
        &self,
        ui: &mut egui::Ui,
        i18n: &Localizer,
        c: &ColliderRef<'_>,
        spheres: &[InGameSphere],
        table: bool,
        sends: bool,
    ) {
        let p = theme::palette(ui);
        let mut lines: Vec<(String, egui::Color32)> = Vec::new();
        let mut line = |sphere: usize, field: String, project: String, world: String| {
            let mut a = FluentArgs::new();
            a.set("n", sphere + 1);
            a.set("field", field);
            a.set("project", project);
            a.set("world", world);
            let key = if c.spheres.len() > 1 {
                "link-collider-line-n"
            } else {
                "link-collider-line"
            };
            lines.push((i18n.tr_args(key, &a), p.in_game));
        };
        for s in spheres {
            if !table && let Some(app) = c.spheres.get(s.sphere) {
                for (key, world, app) in [
                    (
                        colliders::FIELD_RADIUS,
                        &s.radius,
                        AppValue::Num(app.radius.into()),
                    ),
                    (
                        colliders::FIELD_OFFSET,
                        &s.offset,
                        AppValue::Xyz(app.offset.map(f64::from)),
                    ),
                ] {
                    match world {
                        Value::Value(t) if !same(t, &app) => {
                            if let Some(v) = AppValue::of(t) {
                                line(
                                    s.sphere,
                                    i18n.tr(key),
                                    value_text(i18n, &app),
                                    value_text(i18n, &v),
                                );
                            }
                        }
                        Value::Driven => line(
                            s.sphere,
                            i18n.tr(key),
                            value_text(i18n, &app),
                            i18n.tr("link-in-game-driven"),
                        ),
                        _ => {}
                    }
                }
            }
            for f in &s.other {
                line(
                    s.sphere,
                    field_text(i18n, &f.field),
                    shown_text(i18n, &f.project),
                    shown_text(i18n, &f.world),
                );
            }
        }
        let mut notes: Vec<&Note> = Vec::new();
        for n in spheres.iter().flat_map(|s| &s.notes) {
            if !notes.contains(&n) && (sends || n.key != colliders::NOTE_REPLACE) {
                notes.push(n);
            }
        }
        lines.extend(notes.into_iter().map(|n| {
            let color = if n.key == colliders::NOTE_REPLACE {
                p.muted
            } else {
                p.warning
            };
            (note_text(i18n, n), color)
        }));
        for (text, color) in lines {
            ui.label(RichText::new(text).color(color));
        }
    }

    /// Take on a chain only in the game: into the project's chain with the same bones when there is one (and the
    /// two are linked for the session, so the chain shows matched at once: task 135), else a new chain.
    fn take_world_only(
        &self,
        c: &InGameChain,
        existing: &dyn Fn(&str, &[String]) -> Option<Existing>,
    ) -> NewChain {
        let below = c.bones_below_root();
        let found = existing(&c.root, &below);
        let (mut settings, bones) = match &found {
            Some(e) => (e.settings.clone(), e.bones.clone()),
            None => (
                DynamicBoneSettings::default(),
                c.bones
                    .iter()
                    .map(|b| {
                        (
                            b.name.clone(),
                            DynamicBoneBone {
                                radius_modifier: 1.0,
                                collide: true,
                            },
                        )
                    })
                    .collect(),
            ),
        };
        c.take(&mut settings, &bones);
        if found.is_some()
            && let Some(project_row) = self
                .result(|r| {
                    // the project's chain on that root: not found in the game, or matched to another chain
                    r.project_only
                        .iter()
                        .find(|p| p.root == c.root)
                        .map(|p| p.row)
                        .or_else(|| {
                            r.chains
                                .iter()
                                .find(|m| m.kind != RowKind::OnlyInWorld && m.root == c.root)
                                .map(|m| m.row)
                        })
                })
                .flatten()
        {
            self.link
                .borrow_mut()
                .compare
                .link(BONES, project_row, c.row);
        }
        NewChain {
            root: c.root.clone(),
            bones: below,
            settings,
            into: found.map(|e| e.index),
        }
    }

    /// A mesh of the comparison, when `variant` is the compared one.
    fn mesh(&self, variant: Option<&str>, mesh: &str) -> Option<InGameMesh> {
        self.result(|r| {
            (r.variant.as_deref() == variant)
                .then(|| r.meshes.iter().find(|m| m.name == mesh).cloned())
                .flatten()
        })
        .flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::number;
    use std::path::{Path, PathBuf};

    /// Module seclusion (doc/resonite_link.md, rules): the config views know only their own hook
    /// (`views/config/in_game.rs`), never the link crate or this folder, so removing both leaves them building.
    #[test]
    fn the_config_views_name_nothing_of_the_link() {
        fn files(dir: &Path, out: &mut Vec<PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    files(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let mut all = Vec::new();
        files(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/config"),
            &mut all,
        );
        assert!(all.len() > 10);
        for f in all {
            let text = std::fs::read_to_string(&f).unwrap();
            for name in ["avipack_link", "views::link", "super::link"] {
                assert!(!text.contains(name), "{} names {name}", f.display());
            }
        }
    }

    #[test]
    fn numbers_drop_trailing_zeros() {
        assert_eq!(number(0.55), "0.55");
        assert_eq!(number(40.0), "40");
        assert_eq!(number(-0.00001), "0");
        assert_eq!(number(0.025), "0.025");
    }
}
