//! The menu colour field's formats (task 070, doc/ui/toggle_editor.md): HEX (the default), RGB and HSV, switched next to the
//! field. Whatever is typed is stored as `#rrggbb` (`avatar.json` keeps one format, `config::parse_rgb`).

/// How the colour field shows and reads a colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum Format {
    /// `#rrggbb` (also `rrggbb`, `#rgb`, `rgb`).
    #[default]
    Hex,
    /// `r, g, b`, each 0-255.
    Rgb,
    /// `h, s%, v%`: hue 0-360, saturation and value 0-100.
    Hsv,
}

/// The formats with their switch label's Fluent key.
pub(super) const FORMATS: [(Format, &str); 3] = [
    (Format::Hex, "color-format-hex"),
    (Format::Rgb, "color-format-rgb"),
    (Format::Hsv, "color-format-hsv"),
];

impl Format {
    /// The Fluent key of the field's placeholder (how to write it).
    pub fn placeholder_key(self) -> &'static str {
        match self {
            Format::Hex => "color-placeholder-hex",
            Format::Rgb => "color-placeholder-rgb",
            Format::Hsv => "color-placeholder-hsv",
        }
    }

    /// The Fluent key of the error under text that is no colour in this format.
    pub fn invalid_key(self) -> &'static str {
        match self {
            Format::Hex => "config-menu-color-invalid",
            Format::Rgb => "color-invalid-rgb",
            Format::Hsv => "color-invalid-hsv",
        }
    }
}

/// A colour as `#rrggbb` (task 094): the text field and a colour picker beside it, both editing `value`; the
/// field is in the warning colour while it holds text that is no colour. `label` names both for screen readers
/// (the picker as "<label> picker"). Empty text is no colour (unset); the picker starts it white.
pub(super) fn hex_field(
    ui: &mut eframe::egui::Ui,
    c: &super::Ctx,
    value: &mut String,
    label: &str,
) -> bool {
    use eframe::egui;
    let before = value.clone();
    ui.horizontal(|ui| {
        let invalid = !value.trim().is_empty() && avipack_core::config::parse_rgb(value).is_none();
        let l = ui.label("");
        let name = label.to_owned();
        l.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &name));
        crate::widgets::text_field(ui, value, &c.tr("color-placeholder-hex"), 110.0, invalid)
            .labelled_by(l.id);
        well(ui, c, value, &format!("{label} picker"));
    });
    *value != before
}

/// The colour popup on a colour stored as `#rrggbb` (task 144): a named swatch sets its hex, since the names are
/// Resonite's own and mean other colours in Unity.
pub(super) fn well(ui: &mut eframe::egui::Ui, c: &super::Ctx, value: &mut String, name: &str) {
    use crate::widgets::{ColorPick, ColorWellText, color_well};
    let rgb = avipack_core::config::parse_rgb(value);
    let marked = rgb.and_then(avipack_core::colors::named_color_of);
    let text = ColorWellText {
        name,
        value: &rgb.map_or_else(|| c.tr("slot-picker-no-color"), to_hex),
        named: &c.tr("color-named"),
        no_color: None,
        disabled: None,
    };
    match color_well(ui, rgb, marked.map(|m| m.name), &text) {
        Some(ColorPick::Named(n)) => *value = to_hex(n.rgb),
        Some(ColorPick::Free(rgb)) => *value = to_hex(rgb),
        Some(ColorPick::Unset) | None => {}
    }
}

/// `#rrggbb`.
pub(super) fn to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// The colour as this format writes it.
pub(super) fn format(rgb: [u8; 3], f: Format) -> String {
    match f {
        Format::Hex => to_hex(rgb),
        Format::Rgb => format!("{}, {}, {}", rgb[0], rgb[1], rgb[2]),
        Format::Hsv => {
            let [h, s, v] = rgb_to_hsv(rgb);
            format!("{}, {}%, {}%", h.round(), s.round(), v.round())
        }
    }
}

/// Reads `text` in format `f`; `None` when it is no colour there.
pub(super) fn parse(text: &str, f: Format) -> Option<[u8; 3]> {
    match f {
        Format::Hex => parse_hex(text),
        Format::Rgb => {
            let n = numbers(text, "rgb")?;
            let byte = |x: f32| (0.0..=255.0).contains(&x).then_some(x.round() as u8);
            Some([byte(n[0])?, byte(n[1])?, byte(n[2])?])
        }
        Format::Hsv => {
            let n = numbers(text, "hsv")?;
            let ok = (0.0..=360.0).contains(&n[0])
                && (0.0..=100.0).contains(&n[1])
                && (0.0..=100.0).contains(&n[2]);
            ok.then(|| hsv_to_rgb([n[0], n[1], n[2]]))
        }
    }
}

/// Hex with or without `#`, six or three digits.
fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let hex = text.trim();
    let hex = hex.strip_prefix('#').unwrap_or(hex).trim();
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let digit = |i: usize| u8::from_str_radix(&hex[i..=i], 16).ok();
    match hex.len() {
        6 => {
            let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
            Some([byte(0)?, byte(2)?, byte(4)?])
        }
        3 => Some([digit(0)? * 17, digit(1)? * 17, digit(2)? * 17]),
        _ => None,
    }
}

/// Three numbers separated by commas and / or spaces, optionally in `name( … )`, each with an optional `%` or `°`.
fn numbers(text: &str, name: &str) -> Option<[f32; 3]> {
    let mut t = text.trim().to_ascii_lowercase();
    if let Some(inner) = t
        .strip_prefix(name)
        .and_then(|r| r.trim().strip_prefix('('))
        .and_then(|r| r.trim_end().strip_suffix(')'))
    {
        t = inner.to_owned();
    }
    let parts: Vec<f32> = t
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .map(|p| p.trim_end_matches(['%', '°']).parse::<f32>())
        .collect::<Result<_, _>>()
        .ok()?;
    match parts[..] {
        [a, b, c] if parts.iter().all(|x| x.is_finite()) => Some([a, b, c]),
        _ => None,
    }
}

/// RGB to hue (0-360), saturation and value (0-100).
fn rgb_to_hsv(rgb: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = rgb.map(|x| f32::from(x) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if max == 0.0 { 0.0 } else { d / max };
    [h % 360.0, s * 100.0, max * 100.0]
}

/// Hue (0-360), saturation and value (0-100) to RGB.
fn hsv_to_rgb([h, s, v]: [f32; 3]) -> [u8; 3] {
    let (s, v) = (s / 100.0, v / 100.0);
    let c = v * s;
    let hp = (h % 360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r, g, b].map(|y| ((y + m) * 255.0).round().clamp(0.0, 255.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_with_or_without_hash() {
        for t in ["#ff8800", "ff8800", " #FF8800 ", "# ff8800", "#f80", "F80"] {
            assert_eq!(parse(t, Format::Hex), Some([0xff, 0x88, 0x00]), "{t}");
        }
        for t in ["", "#", "#ff88", "#ff880g", "ff 88 00", "#ff88000"] {
            assert_eq!(parse(t, Format::Hex), None, "{t}");
        }
        assert_eq!(format([0xff, 0x88, 0], Format::Hex), "#ff8800");
    }

    #[test]
    fn rgb_numbers() {
        for t in ["255, 136, 0", "255 136 0", "rgb(255, 136, 0)", "255,136,0"] {
            assert_eq!(parse(t, Format::Rgb), Some([255, 136, 0]), "{t}");
        }
        for t in ["256, 0, 0", "1, 2", "1, 2, 3, 4", "a, b, c", "-1, 0, 0"] {
            assert_eq!(parse(t, Format::Rgb), None, "{t}");
        }
        assert_eq!(format([255, 136, 0], Format::Rgb), "255, 136, 0");
    }

    #[test]
    fn hsv_numbers_round_trip() {
        assert_eq!(parse("0, 100%, 100%", Format::Hsv), Some([255, 0, 0]));
        assert_eq!(parse("120 100 100", Format::Hsv), Some([0, 255, 0]));
        assert_eq!(
            parse("hsv(240°, 100%, 50%)", Format::Hsv),
            Some([0, 0, 128])
        );
        assert_eq!(parse("0, 0, 100", Format::Hsv), Some([255, 255, 255]));
        assert_eq!(parse("361, 0, 0", Format::Hsv), None);
        assert_eq!(parse("0, 101, 0", Format::Hsv), None);
        assert_eq!(format([255, 0, 0], Format::Hsv), "0, 100%, 100%");
        assert_eq!(format([0xa2, 0x59, 0xf0], Format::Hsv), "269, 63%, 94%");
        for rgb in [
            [0xa2, 0x59, 0xf0],
            [12, 200, 77],
            [0, 0, 0],
            [255, 255, 255],
        ] {
            let back = parse(&format(rgb, Format::Hsv), Format::Hsv).unwrap();
            for i in 0..3 {
                assert!(back[i].abs_diff(rgb[i]) <= 3, "{rgb:?} -> {back:?}");
            }
        }
    }
}
