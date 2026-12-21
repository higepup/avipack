use super::*;
use crate::config::{MenuLook, Toggle};

fn toggle(label: &str, menu: &str) -> Toggle {
    Toggle {
        label: label.into(),
        menu: menu.into(),
        default_on: false,
        exclusive_group: String::new(),
        options: Vec::new(),
        start_option: 0,
        takeover: None,
        saved: true,
        unity: true,
        resonite: true,
        actions: vec![],
    }
}

fn sub(path: &str, icon: &str, color: &str) -> Submenu {
    Submenu {
        path: path.into(),
        icon: icon.into(),
        color: color.into(),
    }
}

#[test]
fn the_top_label_falls_back_to_the_avatar_name() {
    let mut c = AvatarConfig {
        name: " Example ".into(),
        ..Default::default()
    };
    assert_eq!(top_label(&c), "Example");
    c.menu.top.label = " Outfits ".into();
    assert_eq!(top_label(&c), "Outfits");
    c.menu.top.label.clear();
    c.name.clear();
    assert_eq!(top_label(&c), "Avatar");
}

#[test]
fn paths_split_and_nest() {
    assert_eq!(
        split_path(" appearance / accessories//toggle1 "),
        ["appearance", "accessories", "toggle1"]
    );
    assert!(split_path(" / ").is_empty());
    let c = AvatarConfig {
        toggles: vec![
            toggle("a", "appearance/accessories"),
            toggle("b", ""),
            toggle("c", "clothes"),
            toggle("d", "appearance/hair"),
        ],
        menu: MenuConfig {
            submenus: vec![sub("clothes", "", ""), sub("gone", "", "")],
            ..Default::default()
        },
        ..Default::default()
    };
    // listed first, then first use; parents included; a listed submenu no toggle uses is not in use
    assert_eq!(
        paths_in_use(&c, &DerivedData::default(), None),
        [
            "clothes",
            "appearance",
            "appearance/accessories",
            "appearance/hair"
        ]
    );
    assert_eq!(
        submenu(&c.menu, &["clothes".to_owned()]).map(|(i, _)| i),
        Some(0)
    );
}

#[test]
fn bad_colours_and_icons_warn() {
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("icon.png");
    image::RgbaImage::from_pixel(600, 300, image::Rgba([255, 0, 0, 128]))
        .save(&good)
        .unwrap();
    let bad = dir.path().join("broken.png");
    std::fs::write(&bad, b"not a png").unwrap();
    let good = good.to_string_lossy().into_owned();
    let bad = bad.to_string_lossy().into_owned();
    let c = AvatarConfig {
        name: "Example".into(),
        menu: MenuConfig {
            top: MenuLook {
                label: String::new(),
                icon: good.clone(),
                color: "#12345".into(),
            },
            submenus: vec![
                sub("a", &bad, "#abcdef"),
                sub("b", &bad, ""),
                sub("c", "", "red"),
            ],
        },
        ..Default::default()
    };
    let w = check(&c);
    let found: Vec<(&str, &str)> = w
        .iter()
        .map(|w| (w.code.as_str(), w.args["menu"].as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (codes::COLOR_INVALID, "Example"),
            (codes::ICON_UNREADABLE, "a"),
            (codes::ICON_UNREADABLE, "b"),
            (codes::COLOR_INVALID, "c"),
        ]
    );
    assert_eq!(w[1].args["file"], bad);

    // the readable icon is scaled to fit 256 pixels and made a PNG; each file once
    assert_eq!(icon_files(&c.menu), [good.as_str(), bad.as_str()]);
    let icons = read_icons(&c.menu);
    assert_eq!(icons.len(), 1);
    let png = image::load_from_memory(&icons[&good].png).unwrap();
    assert_eq!((png.width(), png.height()), (256, 128));
}
