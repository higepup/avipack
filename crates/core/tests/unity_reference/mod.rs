//! Checks shared by the reference avatar tests of Unity 2022.3 (`unity2022_reference.rs`) and Unity 6
//! (`unity6_reference.rs`): what the Unity project reader reads from the avatar Unity built
//! (`test/unity2022/reference_build.py`, doc/testing/unity.md) must be the same in both editors.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use avipack_core::config::ColliderShape;
use avipack_core::derived::{UnityDependency, UnityProjectData};
use avipack_core::unity::project::read;

pub const AVATAR_FOLDER: &str = "Assets/Avipack/AvipackReference";

/// GUID in an asset's `.meta` (project path).
pub fn guid_of(fixture: &Path, path: &str) -> String {
    let meta = fs::read_to_string(fixture.join(format!("{path}.meta"))).unwrap();
    meta.lines()
        .find_map(|l| l.strip_prefix("guid: "))
        .unwrap()
        .trim()
        .to_owned()
}

/// The components' script references (SDK 3.10.6 DLL GUIDs, MD4 file ids), the dependency versions and the editor.
pub fn check_scripts_and_dependencies(data: &UnityProjectData, editor: &str) {
    // the components' m_Script references as Unity wrote them (DLL GUID, MD4 file id)
    // (in file order, which follows Unity's random object ids: compared as a set)
    let scripts: std::collections::BTreeSet<_> = data
        .scripts
        .iter()
        .map(|s| (s.component.as_str(), s.guid.as_str(), s.file_id))
        .collect();
    assert_eq!(
        scripts,
        [
            (
                "VRCAvatarDescriptor",
                "67cc4cb7839cd3741b63733d5adf0442",
                542_108_242
            ),
            (
                "VRCPhysBoneCollider",
                "2a2c05204084d904aa4945ccff20d8e5",
                -1_631_200_402
            ),
            (
                "VRCPhysBone",
                "2a2c05204084d904aa4945ccff20d8e5",
                1_661_641_543
            ),
        ]
        .into_iter()
        .collect()
    );
    let deps: BTreeMap<_, _> = data
        .dependencies
        .iter()
        .map(|d| (d.dependency, d.version.as_deref()))
        .collect();
    assert_eq!(deps[&UnityDependency::VrchatAvatars], Some("3.10.6"));
    assert_eq!(deps[&UnityDependency::VrchatBase], Some("3.10.6"));
    assert_eq!(deps[&UnityDependency::Vrcfury], Some("1.1526.0"));
    assert_eq!(deps[&UnityDependency::PoiyomiToon], Some("10.0.31"));
    assert_eq!(data.editor_version.as_deref(), Some(editor));
}

/// The generation 1 avatar (the app's name table): PhysBone values, ignored bones, both colliders, the material of
/// every renderer slot and Body's Poiyomi textures, floats and colours, without a warning.
pub fn check_generation_1(fixture: &Path) {
    let (data, warnings) =
        read(fixture, "AvipackReferenceGen1").expect("the fixture is a Unity project");
    assert!(warnings.is_empty(), "{warnings:?}");
    let avatar = data.avatar.expect("the avatar is matched");
    assert_eq!(
        avatar.models,
        vec![format!("{AVATAR_FOLDER}/Gen1/AvipackReference.fbx")]
    );

    let pb = &avatar.physbones;
    assert_eq!(pb.chains.len(), 1);
    let chain = &pb.chains[0];
    assert_eq!(chain.root_bone, "Tail");
    assert_eq!(chain.ignored_bones, vec!["Tail.002".to_owned()]);
    assert_eq!(
        chain.colliders,
        vec!["Hips".to_owned(), "UpperLeg.L".to_owned()]
    );
    let s = &chain.settings;
    for (got, want) in [
        (s.pull, 0.3),
        (s.spring, 0.4),
        (s.stiffness, 0.1),
        (s.gravity, 0.1),
        (s.radius, 0.03),
        (s.max_stretch, 0.2),
    ] {
        assert!((got - want).abs() < 1e-6, "{s:?}");
    }
    assert!(s.allow_grabbing && s.allow_self_collision);

    let colliders: BTreeMap<_, _> = pb.colliders.iter().map(|c| (c.bone.as_str(), c)).collect();
    let hips = colliders["Hips"];
    assert!(matches!(hips.shape, ColliderShape::Sphere { radius } if (radius - 0.12).abs() < 1e-6));
    assert!((hips.offset[1] - 0.02).abs() < 1e-6 && (hips.offset[2] + 0.05).abs() < 1e-6);
    let leg = colliders["UpperLeg.L"];
    assert!(
        matches!(leg.shape, ColliderShape::Capsule { radius, height }
        if (radius - 0.06).abs() < 1e-6 && (height - 0.4).abs() < 1e-6)
    );

    // materials per renderer slot, through the prefab's overrides on the FBX's renderers
    let slots: BTreeMap<_, _> = avatar
        .renderer_slots
        .iter()
        .map(|s| ((s.renderer.clone().unwrap(), s.slot), s.material.clone()))
        .collect();
    let mat = |n: &str| guid_of(fixture, &format!("{AVATAR_FOLDER}/Materials/{n}.mat"));
    assert_eq!(
        slots,
        BTreeMap::from([
            (("Body".to_owned(), 0), mat("Body")),
            (("Glasses".to_owned(), 0), mat("Glasses")),
            (("Hat".to_owned(), 0), mat("Hat")),
        ])
    );
    let body = avatar.materials.iter().find(|m| m.name == "Body").unwrap();
    assert_eq!(body.shader, ".poiyomi/Poiyomi Toon");
    assert!(body.poiyomi);
    let textures: BTreeMap<_, _> = body
        .textures
        .iter()
        .filter_map(|(k, t)| Some((k.as_str(), t.path.as_deref()?)))
        .filter(|(_, p)| p.starts_with(AVATAR_FOLDER))
        .collect();
    assert_eq!(
        textures,
        BTreeMap::from([
            (
                "_BumpMap",
                "Assets/Avipack/AvipackReference/Textures/Body_Normal.png"
            ),
            (
                "_EmissionMap",
                "Assets/Avipack/AvipackReference/Textures/Body_Emission.png"
            ),
            (
                "_MainTex",
                "Assets/Avipack/AvipackReference/Textures/Body_BaseColor.png"
            ),
            (
                "_OutlineMask",
                "Assets/Avipack/AvipackReference/Textures/Body_Mask.png"
            ),
        ])
    );
    assert_eq!(body.floats["_Mode"], 1.0);
    assert_eq!(body.floats["_Cull"], 0.0);
    assert!((body.floats["_Cutoff"] - 0.3).abs() < 1e-6);
    assert_eq!(body.floats["_EnableEmission"], 1.0);
    assert_eq!(body.colors["_EmissionColor"], [1.0, 0.5, 0.2, 1.0]);
}
