//! Resonite's named colours (task 144, wiki.resonite.com/Text_formatting and Branding): what a rich text tag takes as
//! a name (`<color=purple>`, `<color=hero.cyan>`). The names are right in Resonite only: HTML, TextMesh Pro and Unity
//! have other colours under the same names, so anything but a Resonite text tag gets the colour as `#rrggbb`.

use crate::config::parse_rgb;

/// A colour Resonite knows by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NamedColor {
    /// As the tag takes it: a basic name (`purple`) or `group.name` of the palette (`hero.cyan`).
    pub name: &'static str,
    pub rgb: [u8; 3],
}

impl NamedColor {
    /// The palette group (`hero`), `None` for a basic name.
    pub fn group(&self) -> Option<&'static str> {
        self.name.split_once('.').map(|(g, _)| g)
    }
}

const fn c(name: &'static str, rgb: u32) -> NamedColor {
    NamedColor {
        name,
        rgb: [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8],
    }
}

/// Every named colour: the basic names, then the palette group by group, each hue group in the same order of hues.
/// `clear` is left out: a slot name in it can't be seen.
pub const NAMED_COLORS: &[NamedColor] = &[
    c("white", 0xffffff),
    c("gray", 0x808080),
    c("black", 0x000000),
    c("red", 0xff0000),
    c("green", 0x00ff00),
    c("blue", 0x0000ff),
    c("yellow", 0xffff00),
    c("cyan", 0x00ffff),
    c("magenta", 0xff00ff),
    c("orange", 0xff8000),
    c("purple", 0x8000ff),
    c("lime", 0xbfff00),
    c("pink", 0xff0080),
    c("brown", 0x400000),
    c("neutrals.dark", 0x11151d),
    c("neutrals.mid", 0x2b2f35),
    c("neutrals.midlight", 0x86888b),
    c("neutrals.light", 0xe1e1e0),
    c("hero.yellow", 0xf8f770),
    c("hero.green", 0x59eb5c),
    c("hero.red", 0xff7676),
    c("hero.purple", 0xba64f2),
    c("hero.cyan", 0x61d1fa),
    c("hero.orange", 0xe69e50),
    c("mid.yellow", 0xa0a14e),
    c("mid.green", 0x3f9e44),
    c("mid.red", 0xae5458),
    c("mid.purple", 0x824aab),
    c("mid.cyan", 0x458fab),
    c("mid.orange", 0x976c3d),
    c("sub.yellow", 0x484a2c),
    c("sub.green", 0x24512c),
    c("sub.red", 0x5d323a),
    c("sub.purple", 0x492f64),
    c("sub.cyan", 0x284c5d),
    c("sub.orange", 0x48392a),
    c("dark.yellow", 0x2b2e26),
    c("dark.green", 0x192d24),
    c("dark.red", 0x1a1318),
    c("dark.purple", 0x241e35),
    c("dark.cyan", 0x1a2a36),
    c("dark.orange", 0x292423),
];

/// The colour called `name` (any case, spaces around it ignored).
pub fn named_color(name: &str) -> Option<&'static NamedColor> {
    let name = name.trim();
    NAMED_COLORS
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(name))
}

/// The named colour that is exactly `rgb`.
pub fn named_color_of(rgb: [u8; 3]) -> Option<&'static NamedColor> {
    NAMED_COLORS.iter().find(|c| c.rgb == rgb)
}

/// A slot colour as stored (a name or `#rrggbb`) as RGB; `None` when it is neither.
pub fn slot_rgb(color: &str) -> Option<[u8; 3]> {
    named_color(color)
        .map(|c| c.rgb)
        .or_else(|| parse_rgb(color))
}
