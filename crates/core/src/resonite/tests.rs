use super::*;
use crate::config::Targets;

fn variant(name: &str, resonite: bool) -> Variant {
    Variant {
        name: name.into(),
        removed: Default::default(),
        toggle_defaults: Default::default(),
        unity: true,
        resonite,
        quest: false,
    }
}

#[test]
fn plan_has_the_base_and_each_resonite_variant() {
    let config = AvatarConfig {
        name: "My: Avatar".into(),
        variants: vec![variant("Light", true), variant("PC only", false)],
        ..AvatarConfig::default()
    };
    let p = plan(&config);
    let names: Vec<(&str, &str)> = p
        .iter()
        .map(|p| (p.name.as_str(), p.file_name.as_str()))
        .collect();
    let safe = crate::storage::fsutil::safe_file_name("My: Avatar");
    assert_eq!(
        names,
        [
            ("My: Avatar", format!("{safe}.resonitepackage").as_str()),
            (
                "My: Avatar (Light)",
                format!("{safe}-Light.resonitepackage").as_str()
            ),
        ]
    );
    assert!(p[0].variant.is_none());
    assert_eq!(p[1].variant.map(|v| v.name.as_str()), Some("Light"));
}

#[test]
fn no_packages_without_the_resonite_target() {
    let config = AvatarConfig {
        targets: Targets::only(Platform::Unity),
        variants: vec![variant("Light", true)],
        ..AvatarConfig::default()
    };
    assert!(plan(&config).is_empty());
}
