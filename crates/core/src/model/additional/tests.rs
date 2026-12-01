//! Merging additional models on hand-built model data.

use super::*;
use crate::derived::{Material, ModelKind, RenderMethod};

fn bone(name: &str, parent: Option<&str>, head: [f32; 3]) -> Bone {
    Bone {
        name: name.into(),
        parent: parent.map(Into::into),
        head,
    }
}

fn mesh(name: &str, material: &str) -> Mesh {
    Mesh {
        name: name.into(),
        parent: None,
        hidden: false,
        material_slots: vec![Some(material.into()), None],
        shape_keys: Vec::new(),
        uv_layers: vec!["UVMap".into()],
        vertices: 8,
        triangles: 12,
    }
}

fn material(name: &str) -> Material {
    Material {
        name: name.into(),
        double_sided: false,
        render_method: RenderMethod::Unknown,
    }
}

fn armature(name: &str, bones: Vec<Bone>) -> Armature {
    Armature {
        name: name.into(),
        bones,
        added_bones: Default::default(),
    }
}

fn model(arm: Option<Armature>, meshes: Vec<Mesh>, materials: &[&str]) -> ModelData {
    ModelData {
        kind: ModelKind::Fbx,
        armature: arm,
        meshes,
        materials: materials.iter().map(|m| material(m)).collect(),
        skipped_objects: Vec::new(),
    }
}

/// A small humanoid: Hips > Spine > Chest > Neck > Head, arms and legs.
fn main_model() -> ModelData {
    let mut bones = vec![
        bone("Hips", None, [0.0, 0.0, 1.0]),
        bone("Spine", Some("Hips"), [0.0, 0.0, 1.1]),
        bone("Chest", Some("Spine"), [0.0, 0.0, 1.2]),
        bone("Neck", Some("Chest"), [0.0, 0.0, 1.4]),
        bone("Head", Some("Neck"), [0.0, 0.0, 1.5]),
    ];
    for s in ["Left", "Right"] {
        let x = if s == "Left" { 0.2 } else { -0.2 };
        bones.push(bone(&format!("{s}UpperArm"), Some("Chest"), [x, 0.0, 1.35]));
        bones.push(bone(
            &format!("{s}LowerArm"),
            Some(&format!("{s}UpperArm")),
            [x * 2.0, 0.0, 1.35],
        ));
        bones.push(bone(
            &format!("{s}Hand"),
            Some(&format!("{s}LowerArm")),
            [x * 3.0, 0.0, 1.35],
        ));
        bones.push(bone(
            &format!("{s}UpperLeg"),
            Some("Hips"),
            [x / 2.0, 0.0, 0.9],
        ));
        bones.push(bone(
            &format!("{s}LowerLeg"),
            Some(&format!("{s}UpperLeg")),
            [x / 2.0, 0.0, 0.5],
        ));
        bones.push(bone(
            &format!("{s}Foot"),
            Some(&format!("{s}LowerLeg")),
            [x / 2.0, 0.0, 0.1],
        ));
    }
    model(
        Some(armature("Armature", bones)),
        vec![mesh("Body", "Skin"), mesh("Hair", "HairMat")],
        &["Skin", "HairMat"],
    )
}

fn additional(path: &str, mode: AttachMode, data: ModelData) -> AdditionalModel {
    AdditionalModel {
        path: path.into(),
        mode,
        bone: None,
        attached_to: None,
        scene: None,
        data,
        warnings: Vec::new(),
        meshes: Default::default(),
        materials: Default::default(),
        bones: Default::default(),
        added_bones: Vec::new(),
    }
}

fn codes(w: &[Warning]) -> Vec<&str> {
    w.iter().map(|w| w.code.as_str()).collect()
}

fn names(m: &ModelData) -> Vec<&str> {
    m.meshes.iter().map(|m| m.name.as_str()).collect()
}

fn parent_of<'a>(m: &'a ModelData, bone: &str) -> Option<&'a str> {
    m.armature
        .as_ref()
        .unwrap()
        .bones
        .iter()
        .find(|b| b.name == bone)
        .unwrap_or_else(|| panic!("no bone {bone}"))
        .parent
        .as_deref()
}

/// Clothing on the same rig with two skirt bones the main armature lacks.
fn clothing() -> ModelData {
    model(
        Some(armature(
            "Armature",
            vec![
                bone("Hips", None, [0.0, 0.0, 1.0]),
                bone("Spine", Some("Hips"), [0.0, 0.0, 1.1]),
                bone("Skirt", Some("Hips"), [0.0, -0.1, 0.95]),
                bone("Skirt.001", Some("Skirt"), [0.0, -0.1, 0.8]),
            ],
        )),
        vec![mesh("Shirt", "Cloth"), mesh("Skirt", "Cloth")],
        &["Cloth"],
    )
}

#[test]
fn linked_meshes_join_and_missing_bones_are_added_under_their_parent() {
    let main = main_model();
    let mut extra = [additional(
        "/m/Outfit.fbx",
        AttachMode::ArmatureLinked,
        clothing(),
    )];
    let (merged, warnings) = merge(&main, &mut extra);
    assert_eq!(names(&merged), ["Body", "Hair", "Shirt", "Skirt"]);
    assert_eq!(
        merged.meshes[2].parent.as_deref(),
        Some("Armature"),
        "bound to the main armature"
    );
    assert_eq!(parent_of(&merged, "Skirt"), Some("Hips"));
    assert_eq!(parent_of(&merged, "Skirt.001"), Some("Skirt"));
    let arm = merged.armature.as_ref().unwrap();
    assert_eq!(
        arm.bones.len(),
        main.armature.as_ref().unwrap().bones.len() + 2
    );
    assert_eq!(
        arm.added_bones.keys().collect::<Vec<_>>(),
        ["Skirt", "Skirt.001"]
    );
    assert_eq!(extra[0].bones["Hips"], "Hips");
    assert_eq!(extra[0].added_bones, ["Skirt", "Skirt.001"]);
    assert_eq!(extra[0].attached_to, None);
    assert_eq!(codes(&warnings), [WARN_BONES_ADDED]);
    assert_eq!(merged.materials.len(), 3);
    // The humanoid still maps from the main bones only.
    assert!(map_humanoid(arm).0.is_some());
}

#[test]
fn a_mesh_named_like_a_bone_of_its_own_model_is_fine_but_a_mesh_clash_is_renamed() {
    let main = main_model();
    let mut outfit = clothing();
    outfit.meshes.push(mesh("Body", "Skin"));
    outfit.materials.push(material("Skin"));
    let mut extra = [additional(
        "/m/My Outfit.fbx",
        AttachMode::ArmatureLinked,
        outfit,
    )];
    let (merged, warnings) = merge(&main, &mut extra);
    assert_eq!(
        names(&merged),
        ["Body", "Hair", "Shirt", "Skirt", "Body_My_Outfit"]
    );
    assert_eq!(extra[0].meshes["Body"], "Body_My_Outfit");
    assert_eq!(extra[0].materials["Skin"], "Skin_My_Outfit");
    assert_eq!(
        merged.meshes[4].material_slots,
        [Some("Skin_My_Outfit".into()), None]
    );
    let renamed: Vec<_> = warnings
        .iter()
        .filter(|w| w.code == WARN_RENAMED)
        .map(|w| (w.args["kind"].as_str(), w.args["to"].as_str()))
        .collect();
    assert_eq!(
        renamed,
        [("material", "Skin_My_Outfit"), ("mesh", "Body_My_Outfit")]
    );
}

#[test]
fn renaming_is_deterministic_and_counts_up() {
    let main = main_model();
    let hat = || model(None, vec![mesh("Hair", "HairMat")], &["HairMat"]);
    let mut extra = [
        additional("/a/Hat.fbx", AttachMode::Parented, hat()),
        additional("/b/Hat.fbx", AttachMode::Parented, hat()),
    ];
    let (merged, _) = merge(&main, &mut extra);
    assert_eq!(names(&merged), ["Body", "Hair", "Hair_Hat", "Hair_Hat_2"]);
    let again = merge(&main, &mut extra.clone());
    assert_eq!(again.0, merged);
}

#[test]
fn parented_goes_to_the_head_and_its_bones_below_it() {
    let main = main_model();
    let hair = model(
        Some(armature(
            "HairRig",
            vec![
                bone("Root", None, [0.0, 0.0, 1.55]),
                bone("Hair_Back", Some("Root"), [0.0, 0.1, 1.55]),
                bone("Head", Some("Root"), [0.0, 0.0, 1.6]),
            ],
        )),
        vec![mesh("Strands", "HairMat")],
        &["HairMat"],
    );
    let mut extra = [additional("/m/Hair.fbx", AttachMode::Parented, hair)];
    let (merged, warnings) = merge(&main, &mut extra);
    assert_eq!(extra[0].attached_to.as_deref(), Some("Head"));
    assert_eq!(parent_of(&merged, "Root"), Some("Head"));
    assert_eq!(parent_of(&merged, "Hair_Back"), Some("Root"));
    // A bone named like a main bone is a new bone here, renamed.
    assert_eq!(extra[0].bones["Head"], "Head_Hair");
    assert_eq!(parent_of(&merged, "Head_Hair"), Some("Root"));
    assert_eq!(names(&merged), ["Body", "Hair", "Strands"]);
    assert_eq!(extra[0].materials["HairMat"], "HairMat_Hair");
    assert!(codes(&warnings).contains(&WARN_BONES_ADDED));
    // The humanoid ignores the added `Head_Hair` and `Head` stays the head.
    let map = map_humanoid(merged.armature.as_ref().unwrap()).0.unwrap();
    assert_eq!(map.get(HumanBone::Head), Some("Head"));
}

#[test]
fn parented_to_the_chosen_bone_or_back_to_the_head_with_a_warning() {
    let main = main_model();
    let prop = || model(None, vec![mesh("Sword", "Metal")], &["Metal"]);
    let mut chosen = additional("/m/Sword.glb", AttachMode::Parented, prop());
    chosen.bone = Some("RightHand".into());
    let mut unknown = additional("/m/Shield.glb", AttachMode::Parented, prop());
    unknown.bone = Some("Nope".into());
    let mut extra = [chosen, unknown];
    let (_, warnings) = merge(&main, &mut extra);
    assert_eq!(extra[0].attached_to.as_deref(), Some("RightHand"));
    assert_eq!(extra[1].attached_to.as_deref(), Some("Head"));
    assert!(codes(&warnings).contains(&WARN_BONE_UNKNOWN));
}

#[test]
fn linked_without_an_armature_is_parented_and_offsets_are_reported() {
    let main = main_model();
    let mut moved = clothing();
    moved.armature.as_mut().unwrap().bones[1].head = [0.0, 0.0, 1.3];
    let mut extra = [
        additional(
            "/m/Ring.fbx",
            AttachMode::ArmatureLinked,
            model(None, vec![mesh("Ring", "Gold")], &["Gold"]),
        ),
        additional("/m/Outfit.fbx", AttachMode::ArmatureLinked, moved),
    ];
    let (_, warnings) = merge(&main, &mut extra);
    assert_eq!(extra[0].attached_to.as_deref(), Some("Head"));
    let c = codes(&warnings);
    assert!(c.contains(&WARN_NO_ARMATURE), "{c:?}");
    let offset = warnings
        .iter()
        .find(|w| w.code == WARN_BONES_OFFSET)
        .unwrap();
    assert_eq!(offset.args["bones"], "Spine");
}

#[test]
fn two_pieces_adding_the_same_bone_keep_them_apart() {
    let main = main_model();
    let mut extra = [
        additional("/m/Outfit.fbx", AttachMode::ArmatureLinked, clothing()),
        additional("/m/Dress.fbx", AttachMode::ArmatureLinked, clothing()),
    ];
    let (merged, _) = merge(&main, &mut extra);
    assert_eq!(extra[1].bones["Skirt"], "Skirt_Dress");
    assert_eq!(parent_of(&merged, "Skirt_Dress"), Some("Hips"));
    assert_eq!(parent_of(&merged, "Skirt.001_Dress"), Some("Skirt_Dress"));
    assert_eq!(extra[1].meshes["Shirt"], "Shirt_Dress");
}

#[test]
fn without_a_main_armature_meshes_are_added_unbound() {
    let mut main = main_model();
    main.armature = None;
    let mut extra = [additional(
        "/m/Outfit.fbx",
        AttachMode::ArmatureLinked,
        clothing(),
    )];
    let (merged, warnings) = merge(&main, &mut extra);
    assert!(merged.armature.is_none());
    assert_eq!(merged.meshes.len(), 4);
    assert_eq!(codes(&warnings), [WARN_MAIN_NO_ARMATURE]);
}

#[test]
fn source_of_finds_the_file_and_its_name() {
    let main = main_model();
    let mut extra = [additional(
        "/m/Outfit.fbx",
        AttachMode::ArmatureLinked,
        clothing(),
    )];
    merge(&main, &mut extra);
    let (m, name) = source_of(&extra, "Shirt").unwrap();
    assert_eq!((m.path.as_str(), name), ("/m/Outfit.fbx", "Shirt"));
    assert!(source_of(&extra, "Body").is_none());
    assert_eq!(suffix("/x/My  Hair v2.blend"), "My_Hair_v2");
    assert_eq!(label("/x/Hair.fbx"), "Hair.fbx");
}
