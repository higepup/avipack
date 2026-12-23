//! Toggles on a single shape key (doc/config/toggles.md, shape key toggles). They are ordinary [`Toggle`]s in `toggles`
//! with one shape key action, like any other toggle; the key's purpose only says it is moved by a toggle
//! ([`ShapeKeyPurpose::Toggle`]). Here: what a key's name says about its toggle (label, which way round), making
//! that toggle, finding it again, and reading files from before (when the toggle was set right on the key).

use serde_json::{Map, Value, json};

use super::{AvatarConfig, ShapeKeyPurpose, Toggle, ToggleAction};

/// The words of a shape key name: split at anything that is not a letter or digit, and before a capital that
/// follows a small letter or a digit (`ShirtOff` -> `Shirt`, `Off`). Byte ranges into the name.
fn words(name: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    let mut prev: Option<char> = None;
    for (i, ch) in name.char_indices() {
        if !ch.is_alphanumeric() {
            if let Some(s) = start.take() {
                out.push((s, i));
            }
        } else {
            let boundary =
                ch.is_uppercase() && prev.is_some_and(|p| p.is_lowercase() || p.is_numeric());
            match start {
                Some(s) if boundary => {
                    out.push((s, i));
                    start = Some(i);
                }
                Some(_) => {}
                None => start = Some(i),
            }
        }
        prev = Some(ch);
    }
    if let Some(s) = start {
        out.push((s, name.len()));
    }
    out
}

/// What a word says about a toggle: `Some(true)` for "off", `Some(false)` for "on" and "toggle".
fn switch_word(word: &str) -> Option<bool> {
    match word.to_lowercase().as_str() {
        "off" => Some(true),
        "on" | "toggle" => Some(false),
        _ => None,
    }
}

/// `Some(true)` for "hide", `Some(false)` for "show".
fn hide_show_word(word: &str) -> Option<bool> {
    match word.to_lowercase().as_str() {
        "hide" => Some(true),
        "show" => Some(false),
        _ => None,
    }
}

/// The name without a last word "on", "off" or "toggle" and the separator before it; the whole name when it has no
/// such word or no other one.
fn without_switch(key: &str) -> &str {
    match words(key).as_slice() {
        [_, .., (s, e)] if switch_word(&key[*s..*e]).is_some() => trim_end(&key[..*s]),
        _ => key,
    }
}

fn trim_end(name: &str) -> &str {
    name.trim_end_matches(|c: char| !c.is_alphanumeric())
}

/// The "hide" (`true`) or "show" (`false`) of a name and the name without it: its last word, else its first, not
/// counting an on / off / toggle at the end (`Hide Collar`, `Collar_hide`, `Collar Hide On`). None when no other
/// word is left (`Hide`, `Hide On`). Only one word counts: `Show Hide Collar` is "show" on `Hide Collar`.
fn hide_show(key: &str) -> Option<(bool, &str)> {
    let name = without_switch(key);
    let w = words(name);
    let [(s0, e0), (s1, _), ..] = w[..] else {
        return None;
    };
    let (s, e) = w[w.len() - 1];
    match hide_show_word(&name[s..e]) {
        Some(hide) => Some((hide, trim_end(&name[..s]))),
        None => hide_show_word(&name[s0..e0]).map(|hide| (hide, &name[s1..])),
    }
}

/// Whether a key is a toggle by its name (any case, with another word): its first or last word is "hide" or "show"
/// (`Hide Collar`, `Collar_show`), or its last word is "on", "off" or "toggle" (`Jacket_off`, `Hat On`,
/// `SocksToggle`). The default rules make a toggle for these.
pub fn is_toggle_name(key: &str) -> bool {
    hide_show(key).is_some() || without_switch(key) != key
}

/// Whether a key's toggle is the other way round: the name's "hide" or "show" decides (`Hide Collar`, also
/// `Hide Jacket On`), without one the last "on" or "off" word (`Jacket_off`, `Off_Jacket`, `ShirtOFF`). Such a key
/// hides something while applied, so its toggle sets it to 1 while off, to 0 while on and starts on: the avatar
/// starts with the key at 0, as modelled.
pub fn is_inverted_name(key: &str) -> bool {
    if let Some((hide, _)) = hide_show(key) {
        return hide;
    }
    words(key)
        .iter()
        .rev()
        .find_map(|(s, e)| switch_word(&key[*s..*e]))
        .unwrap_or(false)
}

/// The label a key's toggle gets: the name without its "hide" or "show" and without a last word "on", "off" or
/// "toggle", and the separators next to them (`Hide Collar` -> `Collar`, `Jacket_off` -> `Jacket`,
/// `Hide Jacket On` -> `Jacket`); the whole name when that is all it has.
pub fn label_for(key: &str) -> &str {
    without_switch(hide_show(key).map_or(key, |(_, rest)| rest))
}

/// The values of a key's toggle from its name: `(off value, on value, starts on)`.
pub fn values_for(key: &str) -> (f32, f32, bool) {
    match is_inverted_name(key) {
        true => (1.0, 0.0, true),
        false => (0.0, 1.0, false),
    }
}

/// The opposite of a shape key value, for the state that doesn't set it (decided 2026-12-17): 0 for a key raised
/// above 0, 1 for a key at 0. A toggle's off value follows its on value this way in the editor, and a cycler option
/// that doesn't set a key the others set takes it (`targets::CyclerField`).
pub fn opposite_value(v: f32) -> f32 {
    if v > 0.0 { 0.0 } else { 1.0 }
}

/// `base`, or `base 2`, `base 3`, … when taken.
pub fn unique_label(base: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.to_owned();
    }
    (2..)
        .map(|n| format!("{base} {n}"))
        .find(|n| !taken(n))
        .expect("some number is free")
}

/// A new toggle on one shape key, as picking "Toggle" for a key makes it: labelled after the key (numbered when the
/// label is taken by one of `toggles`), in the key's Blender `section` (empty: the top menu), its values from the
/// key's name ([`values_for`]).
pub fn new_toggle(mesh: &str, key: &str, section: Option<&str>, toggles: &[Toggle]) -> Toggle {
    let (off_value, on_value, default_on) = values_for(key);
    Toggle {
        label: unique_label(label_for(key), |n| toggles.iter().any(|t| t.label == n)),
        menu: section.unwrap_or_default().to_owned(),
        default_on,
        exclusive_groups: Vec::new(),
        saved: true,
        unity: true,
        resonite: true,
        actions: vec![ToggleAction::ShapeKey {
            mesh: mesh.to_owned(),
            key: key.to_owned(),
            off_value,
            on_value,
            uv_discard: false,
        }],
        options: Vec::new(),
        start_option: 0,
        takeover: None,
    }
}

impl Toggle {
    /// Whether the toggle does nothing but move the shape key `key` of `mesh` (one action, not a cycler).
    pub fn only_moves_key(&self, mesh: &str, key: &str) -> bool {
        self.is_plain()
            && matches!(self.actions.as_slice(),
                [ToggleAction::ShapeKey { mesh: m, key: k, .. }] if m == mesh && k == key)
    }

    /// Whether any action or cycler option of the toggle moves the shape key `key` of `mesh`.
    pub fn moves_key(&self, mesh: &str, key: &str) -> bool {
        self.actions.iter().any(
            |a| matches!(a, ToggleAction::ShapeKey { mesh: m, key: k, .. } if m == mesh && k == key),
        ) || self.options.iter().flat_map(|o| &o.actions).any(|a| {
            matches!(a, super::CyclerAction::ShapeKey { mesh: m, key: k, .. } if m == mesh && k == key)
        })
    }
}

impl AvatarConfig {
    /// The toggles (indices into `toggles`) that move the shape key `key` of `mesh`.
    pub fn toggles_moving_key(&self, mesh: &str, key: &str) -> Vec<usize> {
        (0..self.toggles.len())
            .filter(|i| self.toggles[*i].moves_key(mesh, key))
            .collect()
    }

    /// Gives the shape key `key` of `mesh` the toggle purpose and, unless a toggle moves it already, a new toggle
    /// of its own ([`new_toggle`]). Returns the index of the toggle made.
    pub fn make_key_toggle(
        &mut self,
        mesh: &str,
        key: &str,
        section: Option<&str>,
    ) -> Option<usize> {
        self.set_purpose(mesh, key, ShapeKeyPurpose::Toggle);
        if !self.toggles_moving_key(mesh, key).is_empty() {
            return None;
        }
        let t = new_toggle(mesh, key, section, &self.toggles);
        self.toggles.push(t);
        Some(self.toggles.len() - 1)
    }

    /// Deletes the toggles that do nothing but move the shape key `key` of `mesh` (when the key gets another
    /// purpose), with their variant start states and list positions. A toggle that does more keeps its action.
    pub fn remove_key_toggles(&mut self, mesh: &str, key: &str) {
        let mut i = self.toggles.len();
        while i > 0 {
            i -= 1;
            if self.toggles[i].only_moves_key(mesh, key) {
                self.remove_toggle(i);
            }
        }
    }

    /// Deletes toggle `i`, its variant start states and its list position.
    pub fn remove_toggle(&mut self, i: usize) {
        if i >= self.toggles.len() {
            return;
        }
        let t = self.toggles.remove(i);
        for v in &mut self.variants {
            v.toggle_defaults.remove(&t.label);
        }
        super::ListOrder::removed(&mut self.list_order.toggles, i);
    }

    /// Sets the purpose of a key, adding its entry when it has none.
    pub fn set_purpose(&mut self, mesh: &str, key: &str, purpose: ShapeKeyPurpose) {
        match self
            .shape_keys
            .iter_mut()
            .find(|k| k.mesh == mesh && k.key == key)
        {
            Some(k) => k.purpose = purpose,
            None => self.shape_keys.push(super::ShapeKeyConfig {
                bake: false,
                mesh: mesh.to_owned(),
                key: key.to_owned(),
                purpose,
                default_value: 0.0,
            }),
        }
    }
}

/// Files from before shape key toggles were ordinary toggles (until 2026-12-16) set a toggle right on the key:
/// `{"type": "toggle", "label", "menu", "offValue", "onValue", "defaultOn", "uvDiscard", "saved", "unity",
/// "resonite"}`. Each becomes a toggle at the end of `toggles` with one shape key action, the purpose keeps only
/// its type, and the variants' start states under `<mesh>/<key>` move to the toggle's label. An empty label was the
/// key name without its on / off / toggle suffix ([`without_switch`]: "hide" and "show" stay in these labels, as they
/// were shown then); an empty menu was the key's Blender section, which `section` gives
/// (none: the top menu). No format version change: the old shape is recognised by its fields.
pub(crate) fn migrate(value: &mut Value, section: &dyn Fn(&str, &str) -> Option<String>) {
    let Some(root) = value.as_object_mut() else {
        return;
    };
    let mut made: Vec<(String, Value)> = Vec::new();
    let mut taken: Vec<String> = root
        .get("toggles")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|t| t.get("label").and_then(Value::as_str).map(str::to_owned))
        .collect();
    if let Some(keys) = root.get_mut("shapeKeys").and_then(Value::as_array_mut) {
        for k in keys {
            let mesh = k
                .get("mesh")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let key = k
                .get("key")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let Some(p) = k.get_mut("purpose").and_then(Value::as_object_mut) else {
                continue;
            };
            if p.get("type").and_then(Value::as_str) != Some("toggle") || p.len() < 2 {
                continue;
            }
            let old: Map<String, Value> = std::mem::take(p);
            p.insert("type".into(), json!("toggle"));
            let text = |f: &str| {
                old.get(f)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };
            let num = |f: &str, d: f64| old.get(f).and_then(Value::as_f64).unwrap_or(d);
            let flag = |f: &str, d: bool| old.get(f).and_then(Value::as_bool).unwrap_or(d);
            let label = match text("label") {
                l if l.trim().is_empty() => without_switch(&key).to_owned(),
                l => l,
            };
            let label = unique_label(&label, |n| taken.iter().any(|t| t == n));
            taken.push(label.clone());
            let menu = match text("menu") {
                m if m.trim().is_empty() => section(&mesh, &key).unwrap_or_default(),
                m => m,
            };
            let toggle = json!({
                "label": label,
                "menu": menu,
                "defaultOn": flag("defaultOn", false),
                "saved": flag("saved", true),
                "unity": flag("unity", true),
                "resonite": flag("resonite", true),
                "actions": [{
                    "type": "shapeKey",
                    "mesh": mesh,
                    "key": key,
                    "offValue": num("offValue", 0.0),
                    "onValue": num("onValue", 1.0),
                    "uvDiscard": flag("uvDiscard", false),
                }],
            });
            made.push((format!("{mesh}/{key}"), toggle));
        }
    }
    if made.is_empty() {
        return;
    }
    if let Some(variants) = root.get_mut("variants").and_then(Value::as_array_mut) {
        for v in variants {
            let Some(defaults) = v.get_mut("toggleDefaults").and_then(Value::as_object_mut) else {
                continue;
            };
            for (id, t) in &made {
                if let Some(on) = defaults.remove(id) {
                    defaults.insert(t["label"].as_str().unwrap_or_default().to_owned(), on);
                }
            }
        }
    }
    let toggles = root
        .entry("toggles")
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Some(list) = toggles.as_array_mut() {
        list.extend(made.into_iter().map(|(_, t)| t));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_say_which_way_round() {
        for (name, toggle, inverted, label) in [
            ("Jacket_off", true, true, "Jacket"),
            ("Jacket_OFF", true, true, "Jacket"),
            ("Hat On", true, false, "Hat"),
            ("HatOn", true, false, "Hat"),
            ("ShirtOFF", true, true, "Shirt"),
            ("Socks_Toggle", true, false, "Socks"),
            ("Off_Jacket", false, true, "Off_Jacket"),
            ("Jacket off L", false, true, "Jacket off L"),
            ("_on", false, false, "_on"),
            ("Smile", false, false, "Smile"),
            ("Offset", false, false, "Offset"),
            ("Moon", false, false, "Moon"),
            ("HairOffset", false, false, "HairOffset"),
            ("Shoes2Off", true, true, "Shoes2"),
            ("Hide Collar", true, true, "Collar"),
            ("hide_collar", true, true, "collar"),
            ("HideCollar", true, true, "Collar"),
            ("Collar_hide", true, true, "Collar"),
            ("HIDE Arm Floof", true, true, "Arm Floof"),
            ("Show Collar", true, false, "Collar"),
            ("Collar Show", true, false, "Collar"),
            // with on / off / toggle: hide / show decides, both leave the label
            ("Hide Jacket On", true, true, "Jacket"),
            ("Show_Jacket_off", true, false, "Jacket"),
            ("Jacket Hide Toggle", true, true, "Jacket"),
            ("Jacket off show", true, false, "Jacket"),
            // hide and show: the last word, else the first; the other stays
            ("Show Collar Hide", true, true, "Show Collar"),
            ("Show/Hide Collar", true, false, "Hide Collar"),
            // no other word: "hide" is the name
            ("Hide", false, false, "Hide"),
            ("Hide On", true, false, "Hide"),
            ("Show_off", true, true, "Show"),
            ("Arm Hide L", false, false, "Arm Hide L"),
            ("Hidden Collar", false, false, "Hidden Collar"),
            ("Showcase Hideous", false, false, "Showcase Hideous"),
        ] {
            assert_eq!(is_toggle_name(name), toggle, "{name} toggle");
            assert_eq!(is_inverted_name(name), inverted, "{name} inverted");
            assert_eq!(label_for(name), label, "{name} label");
        }
        assert_eq!(values_for("Jacket_off"), (1.0, 0.0, true));
        assert_eq!(values_for("Smile"), (0.0, 1.0, false));
    }

    #[test]
    fn a_key_toggle_is_an_ordinary_toggle() {
        let mut c = AvatarConfig::default();
        c.toggles.push(new_toggle("Body", "Other", None, &[]));
        c.toggles[0].label = "Jacket".into();
        assert_eq!(
            c.make_key_toggle("Body", "Jacket_off", Some("Clothes")),
            Some(1)
        );
        let t = &c.toggles[1];
        assert_eq!(
            (t.label.as_str(), t.menu.as_str(), t.default_on),
            ("Jacket 2", "Clothes", true)
        );
        assert!(t.only_moves_key("Body", "Jacket_off"));
        assert!(matches!(c.shape_keys[0].purpose, ShapeKeyPurpose::Toggle));
        // picked again: no second toggle
        assert_eq!(c.make_key_toggle("Body", "Jacket_off", None), None);
        c.remove_key_toggles("Body", "Jacket_off");
        assert_eq!(c.toggles.len(), 1);
    }

    #[test]
    fn old_key_toggles_become_toggles() {
        let old = r#"{"formatVersion": 1,
            "shapeKeys": [
                {"mesh": "Body", "key": "Jacket_off", "purpose": {"type": "toggle", "label": "", "menu": "",
                    "offValue": 1.0, "onValue": 0.0, "defaultOn": true, "uvDiscard": true, "saved": false,
                    "unity": true, "resonite": false}},
                {"mesh": "Body", "key": "Hat", "purpose": {"type": "toggle", "label": "Hat", "menu": "Acc",
                    "offValue": 0.0, "onValue": 1.0, "defaultOn": false, "uvDiscard": false, "saved": true,
                    "unity": true, "resonite": true}},
                {"mesh": "Body", "key": "Smile", "purpose": {"type": "unassigned"}},
                {"mesh": "Body", "key": "Hide Belt_on", "purpose": {"type": "toggle", "label": "", "onValue": 1.0}}],
            "toggles": [{"label": "Hat", "actions": []}],
            "variants": [{"name": "Light", "toggleDefaults": {"Body/Jacket_off": false, "Hat": true}}]}"#;
        let c = AvatarConfig::from_json_with_sections(old, &|_, k| {
            (k == "Jacket_off").then(|| "Clothes".to_owned())
        })
        .unwrap();
        assert!(matches!(c.shape_keys[0].purpose, ShapeKeyPurpose::Toggle));
        assert!(matches!(
            c.shape_keys[2].purpose,
            ShapeKeyPurpose::Unassigned
        ));
        let labels: Vec<&str> = c.toggles.iter().map(|t| t.label.as_str()).collect();
        // "hide" stays in the label it had
        assert_eq!(labels, ["Hat", "Jacket", "Hat 2", "Hide Belt"]);
        let jacket = &c.toggles[1];
        assert_eq!(jacket.menu, "Clothes");
        assert!(jacket.default_on && !jacket.saved && jacket.unity && !jacket.resonite);
        assert_eq!(
            jacket.actions,
            [ToggleAction::ShapeKey {
                mesh: "Body".into(),
                key: "Jacket_off".into(),
                off_value: 1.0,
                on_value: 0.0,
                uv_discard: true,
            }]
        );
        assert_eq!(c.toggles[2].menu, "Acc");
        let d = &c.variants[0].toggle_defaults;
        assert_eq!(d.get("Jacket"), Some(&false));
        assert_eq!(d.get("Hat"), Some(&true));
        assert!(!d.contains_key("Body/Jacket_off"));
        // written again, it reads the same
        assert_eq!(AvatarConfig::from_json(&c.to_json()).unwrap(), c);
    }
}
