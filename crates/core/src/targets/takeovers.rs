//! Takeovers (task 128; doc/config/toggles.md, takeovers; doc/mapping.md, takeovers): what a takeover takes in the base
//! avatar or a variant, and the takeovers' order. Shared by both writers and the UI.

use std::collections::BTreeSet;

use crate::config::{AvatarConfig, TakeTarget, Toggle, ToggleAction, Variant};

use super::action_mesh;

/// One field a takeover takes and what it gets while the takeover is on, as the package has it (meshes through
/// [`AvatarConfig::acted_on`], groups as their toggles).
#[derive(Debug, Clone, PartialEq)]
pub enum Take {
    /// A toggle with actions (by label), forced on or off: its actions show their on or off state, whatever its
    /// own state is.
    Toggle { toggle: String, on: bool },
    /// A mesh shown or hidden.
    Mesh { mesh: String, shown: bool },
    /// A shape key at a value.
    Key {
        mesh: String,
        key: String,
        value: f32,
    },
    /// A material slot showing a material; `None` is the slot's own (a forced-off toggle's material swap).
    Material {
        mesh: String,
        slot: u32,
        material: Option<String>,
    },
}

impl Take {
    /// Whether two takes are on the same field (then the first one of a takeover is used).
    fn same_field(&self, other: &Take) -> bool {
        match (self, other) {
            (Take::Toggle { toggle: a, .. }, Take::Toggle { toggle: b, .. }) => a == b,
            (Take::Mesh { mesh: a, .. }, Take::Mesh { mesh: b, .. }) => a == b,
            (
                Take::Key {
                    mesh: a, key: ka, ..
                },
                Take::Key {
                    mesh: b, key: kb, ..
                },
            ) => a == b && ka == kb,
            (
                Take::Material {
                    mesh: a, slot: sa, ..
                },
                Take::Material {
                    mesh: b, slot: sb, ..
                },
            ) => a == b && sa == sb,
            _ => false,
        }
    }
}

impl AvatarConfig {
    /// The takeovers, highest in the takeovers' order first (the lower `order`; on a tie, the one first in
    /// `toggles`). Where several that are on take the same field, the first of them here wins.
    pub fn takeover_rank(&self) -> Vec<&Toggle> {
        let mut out: Vec<(usize, &Toggle)> = self
            .toggles
            .iter()
            .enumerate()
            .filter(|(_, t)| t.is_takeover())
            .collect();
        out.sort_by_key(|(i, t)| (t.takeover.as_ref().map_or(0, |x| x.order), *i));
        out.into_iter().map(|(_, t)| t).collect()
    }

    /// What the takeover `t` takes in the base avatar (`variant` none) or a variant: a group is each toggle with
    /// actions in it (config order), a toggle only when it is one with actions (not a cycler or takeover), a mesh,
    /// shape key or material on the mesh the package has (a removed mesh's clone, or nothing). A field taken
    /// twice by one takeover keeps the first.
    pub fn takes(&self, t: &Toggle, variant: Option<&Variant>) -> Vec<Take> {
        let Some(takeover) = &t.takeover else {
            return Vec::new();
        };
        let mut out: Vec<Take> = Vec::new();
        let mut push = |take: Take| {
            if !out.iter().any(|x| x.same_field(&take)) {
                out.push(take);
            }
        };
        for target in &takeover.takes {
            match target {
                TakeTarget::Group { group, on } => {
                    let group = group.trim();
                    if group.is_empty() {
                        continue;
                    }
                    for x in self
                        .toggles
                        .iter()
                        .filter(|x| x.is_plain() && x.exclusive_group.trim() == group)
                    {
                        push(Take::Toggle {
                            toggle: x.label.clone(),
                            on: *on,
                        });
                    }
                }
                TakeTarget::Toggle { toggle, on } => {
                    if self
                        .toggles
                        .iter()
                        .any(|x| x.is_plain() && x.label == *toggle)
                    {
                        push(Take::Toggle {
                            toggle: toggle.clone(),
                            on: *on,
                        });
                    }
                }
                TakeTarget::Mesh { mesh, shown } => {
                    for m in self.acted_on(mesh, variant) {
                        push(Take::Mesh {
                            mesh: m,
                            shown: *shown,
                        });
                    }
                }
                TakeTarget::ShapeKey { mesh, key, value } => {
                    for m in self.acted_on(mesh, variant) {
                        push(Take::Key {
                            mesh: m,
                            key: key.clone(),
                            value: value.clamp(0.0, 1.0),
                        });
                    }
                }
                TakeTarget::Material {
                    mesh,
                    slot,
                    material,
                } => {
                    for m in self.acted_on(mesh, variant) {
                        push(Take::Material {
                            mesh: m,
                            slot: *slot,
                            material: Some(material.clone()),
                        });
                    }
                }
            }
        }
        out
    }

    /// A take as the fields it sets: a forced toggle as its actions at that state (a mesh it shows while on is
    /// hidden while forced off, a key at its on or off value, a material swap or the slot's own), anything else as
    /// it is. Unity writes these; the Resonite writer forces the toggle's state instead.
    pub fn forced(&self, take: &Take, variant: Option<&Variant>) -> Vec<Take> {
        let Take::Toggle { toggle, on } = take else {
            return vec![take.clone()];
        };
        let Some(t) = self
            .toggles
            .iter()
            .find(|x| x.is_plain() && x.label == *toggle)
        else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for a in &t.actions {
            for m in self.acted_on(action_mesh(a), variant) {
                out.push(match a {
                    ToggleAction::Mesh { on: shown, .. } => Take::Mesh {
                        mesh: m,
                        shown: *shown == *on,
                    },
                    ToggleAction::ShapeKey {
                        key,
                        off_value,
                        on_value,
                        ..
                    } => Take::Key {
                        mesh: m,
                        key: key.clone(),
                        value: if *on { *on_value } else { *off_value },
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

    /// The toggles some takeover takes (by label, groups as their toggles), in any variant.
    pub fn taken_toggles(&self) -> BTreeSet<String> {
        self.takeover_rank()
            .into_iter()
            .flat_map(|t| self.takes(t, None))
            .filter_map(|t| match t {
                Take::Toggle { toggle, .. } => Some(toggle),
                _ => None,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Platform, Takeover};
    use crate::targets::ToggleRef;

    fn toggle(label: &str, group: &str, actions: Vec<ToggleAction>) -> Toggle {
        Toggle {
            label: label.into(),
            menu: String::new(),
            default_on: false,
            exclusive_group: group.into(),
            saved: true,
            unity: true,
            resonite: true,
            actions,
            options: Vec::new(),
            start_option: 0,
            takeover: None,
        }
    }

    fn takeover(label: &str, order: u32, takes: Vec<TakeTarget>) -> Toggle {
        Toggle {
            takeover: Some(Takeover { takes, order }),
            ..toggle(label, "", Vec::new())
        }
    }

    fn shirt() -> Toggle {
        toggle(
            "Shirt",
            "clothes",
            vec![
                ToggleAction::Mesh {
                    mesh: "Shirt".into(),
                    on: true,
                },
                ToggleAction::Material {
                    mesh: "Body".into(),
                    slot: 1,
                    material: "Cloth".into(),
                },
            ],
        )
    }

    fn config() -> AvatarConfig {
        AvatarConfig {
            toggles: vec![
                shirt(),
                toggle(
                    "Pants",
                    "clothes",
                    vec![ToggleAction::Mesh {
                        mesh: "Pants".into(),
                        on: true,
                    }],
                ),
                takeover(
                    "Bikini",
                    1,
                    vec![
                        TakeTarget::Mesh {
                            mesh: "Bikini".into(),
                            shown: true,
                        },
                        TakeTarget::ShapeKey {
                            mesh: "Body".into(),
                            key: "Tummy".into(),
                            value: 1.5,
                        },
                        TakeTarget::Group {
                            group: "clothes".into(),
                            on: false,
                        },
                        TakeTarget::Toggle {
                            toggle: "Shirt".into(),
                            on: true,
                        },
                    ],
                ),
                takeover("Top", 0, Vec::new()),
            ],
            ..AvatarConfig::default()
        }
    }

    /// A takeover is written as `takeover` with its takes and order and reads back the same; a file without it (an
    /// older one) reads as before and writes no `takeover`.
    #[test]
    fn takeovers_round_trip_and_old_files_read_unchanged() {
        let c = config();
        let json = c.to_json();
        assert!(json.contains("\"takeover\""));
        assert!(json.contains("\"type\": \"group\""));
        assert_eq!(AvatarConfig::from_json(&json).unwrap(), c);
        let old = r#"{"formatVersion": 1, "toggles": [{"label": "Hat", "actions": []}]}"#;
        let read = AvatarConfig::from_json(old).unwrap();
        assert!(read.toggles[0].takeover.is_none());
        assert!(read.toggles[0].is_plain());
        assert!(!read.to_json().contains("takeover"));
    }

    /// The order decides (lower first, then the list); a group is its toggles, the first take of a field wins, a
    /// value is clamped; a forced toggle is its actions at that state.
    #[test]
    fn takes_and_order() {
        let c = config();
        let rank: Vec<&str> = c.takeover_rank().iter().map(|t| t.label.as_str()).collect();
        assert_eq!(rank, ["Top", "Bikini"]);
        assert!(matches!(
            ToggleRef::of(&c.toggles[2]),
            ToggleRef::Takeover(_)
        ));
        let takes = c.takes(&c.toggles[2], None);
        assert_eq!(
            takes,
            [
                Take::Mesh {
                    mesh: "Bikini".into(),
                    shown: true
                },
                Take::Key {
                    mesh: "Body".into(),
                    key: "Tummy".into(),
                    value: 1.0
                },
                Take::Toggle {
                    toggle: "Shirt".into(),
                    on: false
                },
                Take::Toggle {
                    toggle: "Pants".into(),
                    on: false
                },
            ]
        );
        assert_eq!(
            c.forced(&takes[2], None),
            [
                Take::Mesh {
                    mesh: "Shirt".into(),
                    shown: false
                },
                Take::Material {
                    mesh: "Body".into(),
                    slot: 1,
                    material: None
                },
            ]
        );
        assert_eq!(
            c.taken_toggles().into_iter().collect::<Vec<_>>(),
            ["Pants", "Shirt"]
        );
    }

    /// Left out of a platform, a takeover that starts on bakes what it sets on meshes, keys and slots, over the
    /// toggles' start states; built, it keeps the meshes it may show in the output.
    #[test]
    fn a_left_out_takeover_bakes_its_start_state() {
        let mut c = config();
        c.toggles[2].default_on = true;
        c.toggles[2].unity = false;
        c.toggles[2]
            .takeover
            .as_mut()
            .unwrap()
            .takes
            .push(TakeTarget::Mesh {
                mesh: "Pants".into(),
                shown: false,
            });
        // Pants are left out too and start on (shown): the takeover still hides them
        c.toggles[1].unity = false;
        c.toggles[1].default_on = true;
        let baked = c.baked(Platform::Unity, None);
        assert_eq!(
            baked
                .shape_keys
                .get(&("Body".to_owned(), "Tummy".to_owned())),
            Some(&1.0)
        );
        assert!(baked.removed.contains("Pants"));
        assert!(!baked.removed.contains("Bikini"));
        // built (Resonite): a mesh it shows is never removed, its key not baked
        let baked = c.baked(Platform::Resonite, None);
        assert!(baked.shape_keys.is_empty());
        assert!(!baked.removed.contains("Bikini"));
    }
}
