//! What is on (task 150; doc/config/toggles.md, what is on): every menu entry's own state and what it shows once
//! exclusive groups and takeovers have acted. The one place that knows these rules: the Toggles list, its preview
//! and both writers' start states ([`AvatarConfig::starts_on`]) come from here. Nothing here changes the config but
//! the setters, which keep an exclusive group at one toggle that starts on.

use crate::config::{AvatarConfig, ListOrder, Platform, Toggle, ToggleAction, Variant};

use super::{CyclerField, Take, ToggleRef, action_mesh};

/// A menu entry's state: a toggle or takeover on or off, a cycler's option, a slider's value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    On(bool),
    Option(usize),
    Value(f32),
}

/// One menu entry in a [`Simulation`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemState {
    /// Its own state: what its button shows, and what it goes back to when nothing forces it any more.
    pub own: State,
    /// What its targets follow: its own state, or what a takeover forces.
    pub effective: State,
    /// The takeover (index in `toggles`) that forces it.
    pub forced_by: Option<usize>,
}

/// The menu as it is after loading, and after pressing entries ([`Self::press`]).
#[derive(Debug, Clone)]
pub struct Simulation<'a> {
    config: &'a AvatarConfig,
    variant: Option<&'a Variant>,
    refs: Vec<ToggleRef<'a>>,
    /// In [`AvatarConfig::all_toggles`] order: `toggles` first (the same indices), then the sliders.
    pub items: Vec<ItemState>,
    /// The entry pressed last: its fields win over other toggles' on the same mesh, key or slot.
    pressed: Option<usize>,
}

impl Toggle {
    /// The exclusive groups the toggle is in (trimmed, each once; none for a cycler or takeover, which use none).
    pub fn exclusive_groups(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        if self.is_plain() {
            for name in self.exclusive_groups.iter().map(|g| g.trim()) {
                if !name.is_empty() && !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        out
    }

    /// Whether the two share an exclusive group.
    fn excludes(&self, other: &Toggle) -> bool {
        let groups = other.exclusive_groups();
        self.exclusive_groups().iter().any(|g| groups.contains(g))
    }
}

impl AvatarConfig {
    /// Lets one toggle per exclusive group stay on: goes through `on` in the order of `first`, then the list's
    /// order, and turns off each toggle that has a group in common with one already on. A toggle on nothing but Off
    /// meshes is in no output, so it takes no part.
    fn one_per_group(&self, on: &mut [bool], first: &[usize]) {
        let order = ListOrder::resolve(&self.list_order.toggles, self.toggles.len());
        let mut kept: Vec<usize> = Vec::new();
        for &i in first.iter().chain(&order) {
            let Some(t) = self.toggles.get(i) else {
                continue;
            };
            if !on[i] || kept.contains(&i) || self.toggle_excluded(ToggleRef::of(t)) {
                continue;
            }
            if kept.iter().any(|k| self.toggles[*k].excludes(t)) {
                on[i] = false;
            } else {
                kept.push(i);
            }
        }
    }

    /// Which entries of `toggles` start on (cyclers: always false), in the base avatar or a variant. Of several in
    /// one exclusive group only one does: in a variant one it starts on itself before one that is on in the base,
    /// then the first in the list. `platform`: a variant's start state only counts for a toggle built there.
    pub fn starts(&self, variant: Option<&Variant>, platform: Option<Platform>) -> Vec<bool> {
        let mut on: Vec<bool> = self
            .toggles
            .iter()
            .map(|t| t.default_on && !t.is_cycler())
            .collect();
        self.one_per_group(&mut on, &[]);
        let Some(v) = variant else {
            return on;
        };
        let mut own = Vec::new();
        for (i, t) in self.toggles.iter().enumerate() {
            let built = platform.is_none_or(|p| self.builds(ToggleRef::of(t), p));
            if let Some(start) = v.toggle_defaults.get(&t.label)
                && built
                && !t.is_cycler()
            {
                on[i] = *start;
                own.push(i);
            }
        }
        let order = ListOrder::resolve(&self.list_order.toggles, self.toggles.len());
        own.sort_by_key(|i| order.iter().position(|o| o == i));
        self.one_per_group(&mut on, &own);
        on
    }

    /// Writes the start states as they work out ([`Self::starts`]) into the toggles, so at most one of each
    /// exclusive group is stored as on; toggles in `first` stay on before the others. Returns whether any changed.
    pub fn settle_groups(&mut self, first: &[usize]) -> bool {
        let mut on: Vec<bool> = self.toggles.iter().map(|t| t.default_on).collect();
        self.one_per_group(&mut on, first);
        let mut changed = false;
        for (t, on) in self.toggles.iter_mut().zip(on) {
            changed |= t.default_on != on;
            t.default_on = on;
        }
        changed
    }

    /// Sets whether toggle `i` starts on. On: the others in its exclusive groups are turned off. Off: they stay as
    /// they are.
    pub fn set_starts_on(&mut self, i: usize, on: bool) {
        // an older project may have several on: turning off the one that counts must not bring up the next
        self.settle_groups(&[]);
        self.toggles[i].default_on = on;
        self.settle_groups(&[i]);
    }

    /// Sets whether toggle `i` starts on in variant `v`; the same as in the base avatar is stored as nothing.
    /// On: the variant's own "on" of the others in its exclusive groups is dropped.
    pub fn set_variant_starts_on(&mut self, v: usize, i: usize, on: bool) {
        let base = self.starts(None, None)[i];
        let label = self.toggles[i].label.clone();
        let others: Vec<String> = self
            .excluded_by(i)
            .into_iter()
            .map(|o| self.toggles[o].label.clone())
            .collect();
        let starts = &mut self.variants[v].toggle_defaults;
        if on {
            starts.retain(|l, on| !(*on && others.contains(l)));
        }
        if on == base {
            starts.remove(&label);
        } else {
            starts.insert(label, on);
        }
    }

    /// The toggles that turning toggle `i` on turns off: the others in its exclusive groups, in the list's order
    /// (not those on nothing but Off meshes).
    pub fn excluded_by(&self, i: usize) -> Vec<usize> {
        ListOrder::resolve(&self.list_order.toggles, self.toggles.len())
            .into_iter()
            .filter(|&o| {
                let t = &self.toggles[o];
                o != i && t.excludes(&self.toggles[i]) && !self.toggle_excluded(ToggleRef::of(t))
            })
            .collect()
    }

    /// The menu as it is when the avatar loads: the base avatar or a variant.
    pub fn simulate<'a>(
        &'a self,
        variant: Option<&'a Variant>,
        platform: Option<Platform>,
    ) -> Simulation<'a> {
        let starts = self.starts(variant, platform);
        let refs = self.all_toggles();
        let items = refs
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let own = match r {
                    ToggleRef::Toggle(_) | ToggleRef::Takeover(_) => State::On(starts[i]),
                    ToggleRef::Cycler(t) => State::Option(t.start()),
                    ToggleRef::Slider { slider, .. } => {
                        State::Value(slider.default_value.clamp(0.0, 1.0))
                    }
                };
                ItemState {
                    own,
                    effective: own,
                    forced_by: None,
                }
            })
            .collect();
        let mut out = Simulation {
            config: self,
            variant,
            refs,
            items,
            pressed: None,
        };
        out.force();
        out
    }

    /// What a toggle with actions sets while it is on or off, on the meshes the package has.
    pub(super) fn action_fields(
        &self,
        t: &Toggle,
        on: bool,
        variant: Option<&Variant>,
    ) -> Vec<Take> {
        let mut out = Vec::new();
        for a in &t.actions {
            for m in self.acted_on(action_mesh(a), variant) {
                out.push(match a {
                    ToggleAction::Mesh { on: shown, .. } => Take::Mesh {
                        mesh: m,
                        shown: *shown == on,
                    },
                    ToggleAction::ShapeKey {
                        key,
                        off_value,
                        on_value,
                        ..
                    } => Take::Key {
                        mesh: m,
                        key: key.clone(),
                        value: if on { *on_value } else { *off_value },
                    },
                    ToggleAction::Material { slot, material, .. } => Take::Material {
                        mesh: m,
                        slot: *slot,
                        material: on.then(|| material.clone()),
                    },
                });
            }
        }
        out
    }
}

impl Simulation<'_> {
    /// Presses entry `i` in the menu: its own state becomes `state`, and turned on it turns the others in its
    /// exclusive groups off. A forced toggle keeps showing what the takeover says.
    pub fn press(&mut self, i: usize, state: State) {
        self.items[i].own = state;
        self.pressed = Some(i);
        if state == State::On(true) && i < self.config.toggles.len() {
            for o in self.config.excluded_by(i) {
                self.items[o].own = State::On(false);
            }
        }
        self.force();
    }

    /// The takeovers that are on, the one that wins first (by index in `toggles`).
    fn takeovers_on(&self) -> Vec<usize> {
        self.config
            .takeover_rank()
            .into_iter()
            .filter_map(|t| self.config.toggles.iter().position(|x| std::ptr::eq(x, t)))
            .filter(|&i| {
                self.items[i].own == State::On(true) && !self.config.toggle_excluded(self.refs[i])
            })
            .collect()
    }

    /// Works out the effective states from the own ones.
    fn force(&mut self) {
        for x in &mut self.items {
            x.effective = x.own;
            x.forced_by = None;
        }
        for by in self.takeovers_on() {
            for take in self.config.takes(&self.config.toggles[by], self.variant) {
                let Take::Toggle { toggle, on } = take else {
                    continue;
                };
                let forced = self
                    .config
                    .toggles
                    .iter()
                    .position(|x| x.is_plain() && x.label == toggle);
                if let Some(i) = forced
                    && self.items[i].forced_by.is_none()
                {
                    self.items[i].effective = State::On(on);
                    self.items[i].forced_by = Some(by);
                }
            }
        }
    }

    /// What entry `i` sets by itself in the state it shows; a takeover's targets only while it is on.
    pub fn own_fields(&self, i: usize) -> Vec<Take> {
        let c = self.config;
        let mut out = match (self.refs[i], self.items[i].effective) {
            (ToggleRef::Toggle(t), State::On(on)) => c.action_fields(t, on, self.variant),
            (ToggleRef::Takeover(t), State::On(true)) => {
                // its own values first: they beat what a toggle it forces sets on the same field
                let (forced, own): (Vec<_>, Vec<_>) = c
                    .takes(t, self.variant)
                    .into_iter()
                    .partition(|x| matches!(x, Take::Toggle { .. }));
                own.into_iter()
                    .chain(forced.iter().flat_map(|x| c.forced(x, self.variant)))
                    .collect()
            }
            (ToggleRef::Cycler(t), State::Option(at)) => c
                .cycler_fields(t, self.variant)
                .into_iter()
                .filter_map(|f| match f {
                    CyclerField::Mesh { mesh, shown } => {
                        let shown = (*shown.get(at)?)?;
                        Some(Take::Mesh { mesh, shown })
                    }
                    CyclerField::Key { mesh, key, values } => {
                        let value = *values.get(at)?;
                        Some(Take::Key { mesh, key, value })
                    }
                    CyclerField::Material {
                        mesh,
                        slot,
                        materials,
                    } => {
                        let material = materials.get(at)?.clone();
                        Some(Take::Material {
                            mesh,
                            slot,
                            material,
                        })
                    }
                })
                .collect(),
            (ToggleRef::Slider { mesh, key, .. }, State::Value(value)) => c
                .acted_on(mesh, self.variant)
                .into_iter()
                .map(|mesh| Take::Key {
                    mesh,
                    key: key.to_owned(),
                    value,
                })
                .collect(),
            _ => Vec::new(),
        };
        // an action not set up yet
        out.retain(|f| match f {
            Take::Mesh { mesh, .. } | Take::Material { mesh, .. } => !mesh.is_empty(),
            Take::Key { mesh, key, .. } => !mesh.is_empty() && !key.is_empty(),
            Take::Toggle { .. } => false,
        });
        out
    }

    /// Every mesh, shape key and material slot the menu sets, once, with what it shows now. The takeovers that are
    /// on win, in their order; then the entry pressed last, then the others in config order, one that is on before
    /// one that is off. A field no entry sets now is not listed (it has its own state).
    pub fn fields(&self) -> Vec<Take> {
        let mut order = self.takeovers_on();
        let mut rest: Vec<usize> = (0..self.items.len())
            .filter(|&i| {
                !matches!(self.refs[i], ToggleRef::Takeover(_))
                    && !self.config.toggle_excluded(self.refs[i])
            })
            .collect();
        rest.sort_by_key(|&i| {
            (
                self.items[i].effective == State::On(false),
                self.pressed != Some(i),
            )
        });
        order.extend(rest);
        let mut out: Vec<Take> = Vec::new();
        for i in order {
            for f in self.own_fields(i) {
                if !out.iter().any(|x| x.same_field(&f)) {
                    out.push(f);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{CyclerAction, CyclerOption, TakeTarget, Takeover};

    fn toggle(label: &str, group: &str, on: bool) -> Toggle {
        Toggle {
            label: label.into(),
            menu: String::new(),
            default_on: on,
            exclusive_groups: crate::config::split_groups(group),
            saved: true,
            unity: true,
            resonite: true,
            actions: vec![ToggleAction::Mesh {
                mesh: label.into(),
                on: true,
            }],
            options: Vec::new(),
            start_option: 0,
            takeover: None,
        }
    }

    fn takeover(label: &str, order: u32, on: bool, takes: Vec<TakeTarget>) -> Toggle {
        Toggle {
            actions: Vec::new(),
            takeover: Some(Takeover { takes, order }),
            ..toggle(label, "", on)
        }
    }

    fn group(on: bool) -> TakeTarget {
        TakeTarget::Group {
            group: "clothes".into(),
            on,
        }
    }

    fn force(label: &str, on: bool) -> TakeTarget {
        TakeTarget::Toggle {
            toggle: label.into(),
            on,
        }
    }

    fn config(toggles: Vec<Toggle>) -> AvatarConfig {
        AvatarConfig {
            toggles,
            ..AvatarConfig::default()
        }
    }

    fn variant(starts: &[(&str, bool)]) -> Variant {
        let json = serde_json::json!({ "name": "Light", "toggleDefaults":
            starts.iter().map(|(l, on)| (l.to_string(), *on))
                .collect::<std::collections::BTreeMap<_, _>>() });
        serde_json::from_value(json).unwrap()
    }

    /// The effective states of the toggles and takeovers, by index.
    fn on(s: &Simulation) -> Vec<bool> {
        s.items
            .iter()
            .map(|i| i.effective == State::On(true))
            .collect()
    }

    fn shown(s: &Simulation, name: &str) -> Option<bool> {
        s.fields().into_iter().find_map(|f| match f {
            Take::Mesh { mesh, shown } if mesh == name => Some(shown),
            _ => None,
        })
    }

    /// An older project with several of a group on: the first in the list's order starts on, on both platforms
    /// alike, without the config changing. A toggle on nothing but Off meshes doesn't hold the group.
    #[test]
    fn one_of_a_group_starts_on_on_both_platforms() {
        let mut c = config(vec![
            toggle("Shirt", "clothes", true),
            toggle("Pants", " clothes ", true),
            toggle("Hat", "", true),
        ]);
        assert_eq!(c.starts(None, None), [true, false, true]);
        c.list_order.toggles = vec![1, 0, 2];
        for p in Platform::ALL {
            let starts: Vec<_> = c
                .all_toggles()
                .into_iter()
                .map(|t| c.starts_on(t, None, p))
                .collect();
            assert_eq!(starts, [Some(false), Some(true), Some(true)], "{p:?}");
        }
        assert!(c.toggles.iter().all(|t| t.default_on));
        c.excluded_meshes.push("Pants".into());
        assert!(c.starts(None, None)[0]);
        assert!(c.excluded_by(0).is_empty());
    }

    /// Left out of a platform, a group's toggles are baked as the list shows them.
    #[test]
    fn left_out_toggles_bake_one_of_a_group() {
        let mut c = config(vec![
            toggle("Shirt", "clothes", true),
            toggle("Pants", "clothes", true),
        ]);
        for t in &mut c.toggles {
            t.unity = false;
        }
        let removed = c.baked(Platform::Unity, None).removed;
        assert_eq!(removed.into_iter().collect::<Vec<_>>(), ["Pants"]);
    }

    /// Turning one on turns the others of its group off, turning it off leaves them alone, also where an older
    /// project has several on; joining a group keeps the picked toggle.
    #[test]
    fn setting_start_states_keeps_one_per_group() {
        let raw = |c: &AvatarConfig| c.toggles.iter().map(|t| t.default_on).collect::<Vec<_>>();
        let mut c = config(vec![
            toggle("Shirt", "clothes", true),
            toggle("Pants", "clothes", true),
            toggle("Dress", "clothes", false),
            toggle("Hat", "", true),
        ]);
        let mut older = c.clone();
        older.set_starts_on(0, false);
        assert_eq!(raw(&older), [false, false, false, true]);
        c.set_starts_on(2, true);
        assert_eq!(raw(&c), [false, false, true, true]);
        c.toggles[3].exclusive_groups = vec!["clothes".into()];
        assert!(c.settle_groups(&[3]));
        assert_eq!(raw(&c), [false, false, false, true]);
        assert!(!c.settle_groups(&[]));
    }

    /// Toggles in several groups: a dress in two of them turns off what is in either, and each of those only the
    /// dress; of several that start on, the picked one stays, then each in the list's order that still fits.
    #[test]
    fn a_toggle_in_several_groups_excludes_all_of_them() {
        let mut c = config(vec![
            toggle("Shirt", "Tops", true),
            toggle("Dress", "Tops, Bottoms", true),
            toggle("Pants", "Bottoms", true),
            toggle("Shoes", "Shoes", true),
        ]);
        assert_eq!(c.excluded_by(1), [0, 2]);
        assert_eq!(c.excluded_by(0), [1]);
        assert!(c.excluded_by(3).is_empty());
        assert_eq!(c.starts(None, None), [true, false, true, true]);
        let mut joined = c.clone();
        joined.settle_groups(&[1]);
        assert_eq!(joined.starts(None, None), [false, true, false, true]);
        joined.set_starts_on(2, true);
        assert_eq!(joined.starts(None, None), [false, false, true, true]);
        // "Tops" forced off takes the dress along; an older takeover on a name with a comma means only the toggles
        // that had that very name
        let forced = |c: &AvatarConfig| -> Vec<bool> {
            let s = c.simulate(None, None);
            s.items.iter().map(|i| i.forced_by.is_some()).collect()
        };
        let mut takes = |name: &str| {
            let take = TakeTarget::Group {
                group: name.into(),
                on: false,
            };
            c.toggles.truncate(4);
            c.toggles.push(takeover("Bikini", 0, true, vec![take]));
            forced(&c)
        };
        assert_eq!(takes("Tops"), [true, true, false, false, false]);
        assert_eq!(takes("Tops, Bottoms"), [false, true, false, false, false]);
    }

    /// In a variant its own "on" goes before one that is on in the base; the setter drops what it replaces.
    #[test]
    fn a_variant_start_wins_over_the_base_in_its_group() {
        let mut c = config(vec![
            toggle("Shirt", "clothes", true),
            toggle("Pants", "clothes", false),
            toggle("Dress", "clothes", false),
        ]);
        c.variants.push(variant(&[("Dress", true)]));
        assert_eq!(c.starts(Some(&c.variants[0]), None), [false, false, true]);
        c.set_variant_starts_on(0, 1, true);
        assert_eq!(c.starts(Some(&c.variants[0]), None), [false, true, false]);
        c.set_variant_starts_on(0, 0, true);
        assert!(c.variants[0].toggle_defaults.is_empty());
        assert_eq!(c.starts(Some(&c.variants[0]), None), [true, false, false]);
    }

    /// A takeover over a group and a toggle forces them and names itself; pressing a forced toggle changes only its
    /// own state (and its group's), which shows once the takeover is off.
    #[test]
    fn a_takeover_forces_and_gives_back() {
        let c = config(vec![
            toggle("Shirt", "clothes", true),
            toggle("Pants", "clothes", false),
            toggle("Hat", "", false),
            takeover("Bikini", 0, true, vec![group(false), force("Hat", true)]),
        ]);
        let mut s = c.simulate(None, None);
        assert_eq!(on(&s), [false, false, true, true]);
        assert_eq!(s.items[0].own, State::On(true));
        assert_eq!(s.items[0].forced_by, Some(3));
        assert_eq!(shown(&s, "Shirt"), Some(false));
        s.press(1, State::On(true));
        assert_eq!(on(&s), [false, false, true, true]);
        assert_eq!(s.items[0].own, State::On(false));
        s.press(3, State::On(false));
        assert_eq!(on(&s), [false, true, false, false]);
        assert!(s.items.iter().all(|i| i.forced_by.is_none()));
        assert_eq!(shown(&s, "Pants"), Some(true));
    }

    /// Two takeovers on the same things: the higher one wins, and with it off the lower one shows. A takeover's own
    /// value beats a toggle it forces.
    #[test]
    fn the_higher_of_two_takeovers_wins() {
        let c = config(vec![
            toggle("Shirt", "", true),
            takeover("Low", 5, true, vec![force("Shirt", false)]),
            takeover("High", 1, true, vec![force("Shirt", true)]),
            takeover(
                "Top",
                0,
                false,
                vec![
                    force("Shirt", true),
                    TakeTarget::Mesh {
                        mesh: "Shirt".into(),
                        shown: false,
                    },
                ],
            ),
        ]);
        let mut s = c.simulate(None, None);
        assert_eq!(s.items[0].forced_by, Some(2));
        assert_eq!(shown(&s, "Shirt"), Some(true));
        s.press(2, State::On(false));
        assert_eq!(s.items[0].forced_by, Some(1));
        assert_eq!(shown(&s, "Shirt"), Some(false));
        s.press(3, State::On(true));
        assert_eq!(s.items[0].effective, State::On(true));
        assert_eq!(shown(&s, "Shirt"), Some(false));
    }

    /// Cyclers show their option and sliders their value; a takeover wins over both and gives them back; of two
    /// toggles on one mesh the one that is on shows.
    #[test]
    fn cyclers_and_sliders_are_taken_over_and_given_back() {
        let mut cycler = toggle("Hands", "", false);
        cycler.actions.clear();
        cycler.options = ["Bare", "Gloves"]
            .map(|name| CyclerOption {
                name: name.into(),
                actions: vec![CyclerAction::Mesh {
                    mesh: "Glove".into(),
                    shown: name == "Gloves",
                }],
            })
            .into();
        let mut hat2 = toggle("Hat 2", "", false);
        hat2.actions = toggle("Hat", "", false).actions;
        let mut c = config(vec![
            cycler,
            takeover(
                "Bikini",
                0,
                false,
                vec![
                    TakeTarget::Mesh {
                        mesh: "Glove".into(),
                        shown: false,
                    },
                    TakeTarget::ShapeKey {
                        mesh: "Body".into(),
                        key: "Tummy".into(),
                        value: 1.0,
                    },
                ],
            ),
            hat2,
            toggle("Hat", "", true),
        ]);
        c.shape_keys = serde_json::from_value(serde_json::json!([{
            "mesh": "Body", "key": "Tummy",
            "purpose": { "type": "slider", "defaultValue": 0.25 }
        }]))
        .unwrap();
        let tummy = |s: &Simulation| {
            s.fields().into_iter().find_map(|f| match f {
                Take::Key { value, .. } => Some(value),
                _ => None,
            })
        };
        let mut s = c.simulate(None, None);
        assert_eq!((shown(&s, "Glove"), tummy(&s)), (Some(false), Some(0.25)));
        assert_eq!(shown(&s, "Hat"), Some(true));
        s.press(0, State::Option(1));
        s.press(4, State::Value(0.5));
        assert_eq!((shown(&s, "Glove"), tummy(&s)), (Some(true), Some(0.5)));
        s.press(1, State::On(true));
        assert_eq!((shown(&s, "Glove"), tummy(&s)), (Some(false), Some(1.0)));
        s.press(1, State::On(false));
        assert_eq!((shown(&s, "Glove"), tummy(&s)), (Some(true), Some(0.5)));
    }
}
