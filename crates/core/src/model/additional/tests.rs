//! Merging additional models on hand-built model data.

use super::*;
use crate::derived::{Material, ModelKind, RenderMethod};

fn bone(name: &str, parent: Option<&str>, head: [f32; 3]) -> Bone {
    Bone {
        name: name.into(),
        parent: parent.map(Into::into),
        head,
        axes: None,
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
        glb: None,
        kind: ModelKind::Fbx,
        armature: arm,
        meshes,
        materials: materials.iter().map(|m| material(m)).collect(),
        skipped_objects: Vec::new(),
        collections: Vec::new(),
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
        offset: [0.0; 3],
        scene: None,
        data,
        warnings: Vec::new(),
        meshes: Default::default(),
        materials: Default::default(),
        bones: Default::default(),
        added_bones: Vec::new(),
        humanoid_bones: Default::default(),
        placed_bones: Default::default(),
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

/// Clothing rigged on a VRM-named rig (`J_Bip_*`): upper body and legs, no head, a skirt bone and toes the main
/// armature doesn't have.
fn vrm_clothing() -> ModelData {
    let mut bones = vec![
        bone("J_Bip_C_Hips", None, [0.0, 0.0, 1.0]),
        bone("J_Bip_C_Spine", Some("J_Bip_C_Hips"), [0.0, 0.0, 1.1]),
        bone("J_Bip_C_Chest", Some("J_Bip_C_Spine"), [0.0, 0.0, 1.2]),
        bone("Skirt_Front", Some("J_Bip_C_Hips"), [0.0, -0.1, 0.95]),
    ];
    for (s, x) in [("L", 0.2), ("R", -0.2)] {
        let b = |n: &str| format!("J_Bip_{s}_{n}");
        bones.push(bone(&b("UpperArm"), Some("J_Bip_C_Chest"), [x, 0.0, 1.35]));
        bones.push(bone(
            &b("LowerArm"),
            Some(&b("UpperArm")),
            [x * 2.0, 0.0, 1.35],
        ));
        bones.push(bone(
            &b("UpperLeg"),
            Some("J_Bip_C_Hips"),
            [x / 2.0, 0.0, 0.9],
        ));
        bones.push(bone(
            &b("LowerLeg"),
            Some(&b("UpperLeg")),
            [x / 2.0, 0.0, 0.5],
        ));
        bones.push(bone(&b("Foot"), Some(&b("LowerLeg")), [x / 2.0, 0.0, 0.1]));
        bones.push(bone(&b("ToeBase"), Some(&b("Foot")), [x / 2.0, -0.1, 0.0]));
    }
    model(
        Some(armature("Armature", bones)),
        vec![mesh("Dress", "Cloth")],
        &["Cloth"],
    )
}

#[test]
fn same_names_match_by_name_only() {
    let main = main_model();
    let m = match_bones(
        main.armature.as_ref().unwrap(),
        clothing().armature.as_ref().unwrap(),
    );
    assert_eq!(m.by_name.iter().collect::<Vec<_>>(), ["Hips", "Spine"]);
    assert!(m.by_humanoid.is_empty());
    assert!(m.unmatched_humanoid.is_empty());
}

#[test]
fn differing_names_match_through_the_humanoid_rig() {
    // `pelvis` (Unreal style) on the main side, `J_Bip_C_Hips` (VRM) and `Hips` on the pieces
    let main = armature(
        "Armature",
        vec![
            bone("pelvis", None, [0.0, 0.0, 1.0]),
            bone("spine_01", Some("pelvis"), [0.0, 0.0, 1.1]),
            bone("head", Some("spine_01"), [0.0, 0.0, 1.5]),
        ],
    );
    let vrm = armature(
        "Armature",
        vec![
            bone("J_Bip_C_Hips", None, [0.0, 0.0, 1.0]),
            bone("J_Bip_C_Spine", Some("J_Bip_C_Hips"), [0.0, 0.0, 1.1]),
            bone("Ribbon", Some("J_Bip_C_Spine"), [0.0, 0.1, 1.1]),
        ],
    );
    let m = match_bones(&main, &vrm);
    assert!(m.by_name.is_empty());
    let pairs: Vec<(&str, &str)> = m
        .by_humanoid
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    assert_eq!(
        pairs,
        [("J_Bip_C_Hips", "pelvis"), ("J_Bip_C_Spine", "spine_01")]
    );
    assert!(
        m.unmatched_humanoid.is_empty(),
        "Ribbon is no humanoid bone"
    );

    let plain = armature(
        "Armature",
        vec![
            bone("Hips", None, [0.0, 0.0, 1.0]),
            bone("Head", Some("Hips"), [0.0, 0.0, 1.5]),
        ],
    );
    let m = match_bones(&main, &plain);
    assert_eq!(m.by_humanoid["Hips"], "pelvis");
    assert_eq!(m.by_humanoid["Head"], "head");
}

#[test]
fn a_name_match_wins_and_each_main_bone_is_matched_once() {
    let main = main_model();
    // `Hips` matches by name; the main `Hips` is then not matched again through the humanoid rig, the rest is
    let piece = armature(
        "Armature",
        vec![
            bone("Hips", None, [0.0, 0.0, 1.0]),
            bone("J_Bip_C_Spine", Some("Hips"), [0.0, 0.0, 1.1]),
        ],
    );
    let m = match_bones(main.armature.as_ref().unwrap(), &piece);
    assert_eq!(m.by_name.iter().collect::<Vec<_>>(), ["Hips"]);
    assert_eq!(m.by_humanoid.len(), 1);
    assert_eq!(m.by_humanoid["J_Bip_C_Spine"], "Spine");
    // a second hips under another name finds the main hips taken: unmatched
    let piece = armature(
        "Armature",
        vec![
            bone("Hips", None, [0.0, 0.0, 1.0]),
            bone("Hips.001", None, [0.0, 0.0, 1.0]),
            bone("J_Bip_C_Hips", None, [0.0, 0.0, 1.0]),
        ],
    );
    let m = match_bones(main.armature.as_ref().unwrap(), &piece);
    assert!(!m.by_humanoid.values().any(|b| b == "Hips"));
}

#[test]
fn humanoid_matches_bind_to_main_bones_and_the_rest_is_added() {
    let main = main_model();
    let mut extra = [additional(
        "/m/Dress.fbx",
        AttachMode::ArmatureLinked,
        vrm_clothing(),
    )];
    let (merged, warnings) = merge(&main, &mut extra);
    let m = &extra[0];
    assert_eq!(m.bones["J_Bip_C_Hips"], "Hips");
    assert_eq!(m.bones["J_Bip_C_Chest"], "Chest");
    assert_eq!(m.bones["J_Bip_L_UpperArm"], "LeftUpperArm");
    assert_eq!(m.bones["J_Bip_R_Foot"], "RightFoot");
    assert_eq!(m.humanoid_bones["J_Bip_L_LowerLeg"], "LeftLowerLeg");
    // 3 centre bones + 5 per side
    assert_eq!(m.humanoid_bones.len(), 13);
    // the skirt goes under the main hips; the toes have no main bone, so they are added under the foot
    assert_eq!(
        m.added_bones,
        ["Skirt_Front", "J_Bip_L_ToeBase", "J_Bip_R_ToeBase"]
    );
    assert_eq!(parent_of(&merged, "Skirt_Front"), Some("Hips"));
    assert_eq!(parent_of(&merged, "J_Bip_L_ToeBase"), Some("LeftFoot"));
    let arm = merged.armature.as_ref().unwrap();
    assert_eq!(
        arm.bones.len(),
        main.armature.as_ref().unwrap().bones.len() + 3
    );
    assert_eq!(
        codes(&warnings),
        [WARN_BONES_HUMANOID, WARN_BONES_UNMATCHED, WARN_BONES_ADDED]
    );
    let unmatched = &warnings[1];
    assert_eq!(unmatched.severity, Severity::Warning);
    assert_eq!(unmatched.args["bones"], "J_Bip_L_ToeBase, J_Bip_R_ToeBase");
    assert!(
        warnings[0].args["bones"].contains("J_Bip_C_Chest → Chest"),
        "{:?}",
        warnings[0].args
    );
    // matched bones are no clash: nothing renamed
    assert!(!codes(&warnings).contains(&WARN_RENAMED));
    // the main armature still maps alone
    assert!(map_humanoid(arm).0.is_some());
    // merging again gives the same result
    let again = merge(&main, &mut extra.clone());
    assert_eq!(again.0, merged);
}

#[test]
fn humanoid_matches_are_checked_for_offsets() {
    let main = main_model();
    let mut moved = vrm_clothing();
    moved.armature.as_mut().unwrap().bones[2].head = [0.0, 0.0, 1.3];
    let mut extra = [additional(
        "/m/Dress.fbx",
        AttachMode::ArmatureLinked,
        moved,
    )];
    let (_, warnings) = merge(&main, &mut extra);
    let offset = warnings
        .iter()
        .find(|w| w.code == WARN_BONES_OFFSET)
        .unwrap();
    assert_eq!(offset.args["bones"], "Chest");
}

#[test]
fn a_parented_model_never_matches_by_humanoid() {
    let main = main_model();
    let mut extra = [additional(
        "/m/Dress.fbx",
        AttachMode::Parented,
        vrm_clothing(),
    )];
    let (_, warnings) = merge(&main, &mut extra);
    assert!(extra[0].humanoid_bones.is_empty());
    assert_eq!(
        extra[0].added_bones.len(),
        vrm_clothing().armature.unwrap().bones.len()
    );
    let c = codes(&warnings);
    assert!(!c.contains(&WARN_BONES_HUMANOID), "{c:?}");
    assert!(!c.contains(&WARN_BONES_UNMATCHED), "{c:?}");
}

#[test]
fn the_offset_moves_added_bones_and_the_offset_check() {
    let main = main_model();
    // modelled 20 cm too low: every shared bone is off until the offset lifts it back
    let mut low = clothing();
    for b in &mut low.armature.as_mut().unwrap().bones {
        b.head[2] -= 0.2;
    }
    let mut extra = [additional(
        "/m/Outfit.fbx",
        AttachMode::ArmatureLinked,
        low.clone(),
    )];
    let (_, warnings) = merge(&main, &mut extra);
    assert!(codes(&warnings).contains(&WARN_BONES_OFFSET));

    let mut extra = [additional("/m/Outfit.fbx", AttachMode::ArmatureLinked, low)];
    extra[0].offset = [0.0, 0.0, 0.2];
    let (merged, warnings) = merge(&main, &mut extra);
    assert!(
        !codes(&warnings).contains(&WARN_BONES_OFFSET),
        "{warnings:?}"
    );
    let skirt = merged
        .armature
        .as_ref()
        .unwrap()
        .bones
        .iter()
        .find(|b| b.name == "Skirt")
        .unwrap();
    assert!((skirt.head[2] - 0.95).abs() < 1e-5, "{:?}", skirt.head);
    // the file's own data is not moved
    assert_eq!(
        extra[0].data.armature.as_ref().unwrap().bones[2].head[2],
        0.75
    );
}

/// [`main_model`] with what a real base has besides: `<NoIK>` hip bones, toes with a toe bone each.
fn base_model() -> ModelData {
    let mut main = main_model();
    let arm = main.armature.as_mut().unwrap();
    for (s, x) in [("L", 0.1), ("R", -0.1)] {
        let side = if s == "L" { "Left" } else { "Right" };
        arm.bones.extend([
            bone(
                &format!("Hip.{s}<NoIK>"),
                Some("Hips"),
                [x * 0.9, 0.0, 1.05],
            ),
            bone(
                &format!("{side}Toes"),
                Some(&format!("{side}Foot")),
                [x, -0.05, 0.03],
            ),
            bone(
                &format!("Toe_A.{s}"),
                Some(&format!("{side}Toes")),
                [x, -0.1, 0.02],
            ),
        ]);
    }
    main
}

/// Jeans made for [`base_model`] (the bee's `KB Clothing.fbx`, task 055): every bone where the base has one, but
/// named carelessly: `Right_leg` > `Left_knee` > `Left_Foot` > `Toe_End.L` > `Toe_A.L` is the right leg, `Hip_R`
/// is the base's `Hip.R<NoIK>`. Plus a pocket bone the base has no bone for.
fn jeans() -> ModelData {
    let mut bones = vec![
        bone("Hips", None, [0.0, 0.0, 1.0]),
        bone("Spine", Some("Hips"), [0.0, 0.0, 1.1]),
    ];
    for (named, wrong, x) in [("Right", "Left", -0.1), ("Left", "Right", 0.1)] {
        let (n, w) = (&named[..1], &wrong[..1]);
        let leg = format!("{named}_leg");
        let knee = format!("{wrong}_knee");
        let foot = format!("{wrong}_Foot");
        let toes = format!("Toe_End.{w}");
        bones.extend([
            bone(&format!("Hip_{n}"), Some("Hips"), [x * 0.9, 0.0, 1.05]),
            bone(&leg, Some("Hips"), [x, 0.0, 0.9]),
            bone(&knee, Some(&leg), [x, 0.0, 0.5]),
            bone(&foot, Some(&knee), [x, 0.0, 0.1]),
            bone(&toes, Some(&foot), [x, -0.05, 0.03]),
            bone(&format!("Toe_A.{w}"), Some(&toes), [x, -0.1, 0.02]),
        ]);
    }
    bones.push(bone("Pocket", Some("Right_leg"), [-0.15, 0.05, 0.85]));
    model(
        Some(armature("Armature.001", bones)),
        vec![mesh("Jeans", "Denim")],
        &["Denim"],
    )
}

/// The bee's jeans (task 055): bound to the main legs through the humanoid rig even though their names say the
/// wrong side, the toes and hip bones found by place, only the pocket added, below the main upper leg.
#[test]
fn misnamed_clothing_bones_bind_to_the_main_legs() {
    let main = base_model();
    let mut extra = [additional(
        "/m/KB Clothing.fbx",
        AttachMode::ArmatureLinked,
        jeans(),
    )];
    let (merged, warnings) = merge(&main, &mut extra);
    let m = &extra[0];
    for (file, main_bone) in [
        ("Right_leg", "RightUpperLeg"),
        ("Left_knee", "RightLowerLeg"),
        ("Left_Foot", "RightFoot"),
        ("Toe_End.L", "RightToes"),
        ("Left_leg", "LeftUpperLeg"),
        ("Right_knee", "LeftLowerLeg"),
        ("Right_Foot", "LeftFoot"),
        ("Toe_End.R", "LeftToes"),
    ] {
        assert_eq!(m.bones[file], main_bone, "{file}");
        assert_eq!(m.humanoid_bones[file], main_bone, "{file}");
    }
    // `Toe_A.L` is under the right foot here: not the main left toe by name, the right one by place
    assert_eq!(m.bones["Toe_A.L"], "Toe_A.R");
    assert_eq!(m.bones["Toe_A.R"], "Toe_A.L");
    assert_eq!(m.bones["Hip_R"], "Hip.R<NoIK>");
    assert_eq!(m.placed_bones.len(), 4, "{:?}", m.placed_bones);
    assert_eq!(m.added_bones, ["Pocket"]);
    assert_eq!(parent_of(&merged, "Pocket"), Some("RightUpperLeg"));
    // one skeleton: only the pocket is new
    assert_eq!(
        merged.armature.as_ref().unwrap().bones.len(),
        main.armature.as_ref().unwrap().bones.len() + 1
    );
    let c = codes(&warnings);
    assert_eq!(
        c,
        [WARN_BONES_HUMANOID, WARN_BONES_PLACED, WARN_BONES_ADDED],
        "{warnings:?}"
    );
    assert!(warnings[1].args["bones"].contains("Hip_R → Hip.R<NoIK>"));
}

/// A name match must lie below the bone its parent matched; a place match needs the head within 1 cm.
#[test]
fn name_and_place_matches_follow_the_parent() {
    let main = base_model();
    let piece = armature(
        "Armature",
        vec![
            bone("Hips", None, [0.0, 0.0, 1.0]),
            bone("RightUpperLeg", Some("Hips"), [-0.1, 0.0, 0.9]),
            // named like the main left toe, but under the right leg and nowhere near a main bone
            bone("Toe_A.L", Some("RightUpperLeg"), [-0.1, -0.3, 0.5]),
            // 2 cm from the main `Hip.L<NoIK>`
            bone("Strap_L", Some("Hips"), [0.09, 0.02, 1.05]),
        ],
    );
    let m = match_bones(main.armature.as_ref().unwrap(), &piece);
    assert_eq!(
        m.by_name.iter().collect::<Vec<_>>(),
        ["Hips", "RightUpperLeg"]
    );
    assert!(m.by_place.is_empty(), "{:?}", m.by_place);
    assert_eq!(m.target("Toe_A.L"), None);
    assert_eq!(m.target("Strap_L"), None);
}

/// A tail rigged from its own `Hips`, parented to the hips: its root is the main hips, its chain is added below
/// them (no second hips). A root named for another bone is still added, renamed.
#[test]
fn a_parented_root_named_like_its_bone_is_that_bone() {
    let main = main_model();
    let tail = || {
        model(
            Some(armature(
                "Armature",
                vec![
                    bone("Hips", None, [0.0, 0.05, 1.0]),
                    bone("Tail.01", Some("Hips"), [0.0, 0.1, 1.0]),
                    bone("Tail.02", Some("Tail.01"), [0.0, 0.2, 0.95]),
                ],
            )),
            vec![mesh("Tail", "Fur")],
            &["Fur"],
        )
    };
    let mut on_hips = additional("/m/Wolf-tail.fbx", AttachMode::Parented, tail());
    on_hips.bone = Some("Hips".into());
    let mut on_head = additional("/m/Head-tail.fbx", AttachMode::Parented, tail());
    on_head.bone = Some("Head".into());
    let mut extra = [on_hips, on_head];
    let (merged, warnings) = merge(&main, &mut extra);
    assert_eq!(extra[0].bones["Hips"], "Hips");
    assert_eq!(extra[0].added_bones, ["Tail.01", "Tail.02"]);
    assert_eq!(parent_of(&merged, "Tail.01"), Some("Hips"));
    // on the head the root is a bone of its own
    assert_eq!(extra[1].bones["Hips"], "Hips_Head-tail");
    assert_eq!(parent_of(&merged, "Hips_Head-tail"), Some("Head"));
    let renamed: Vec<&str> = warnings
        .iter()
        .filter(|w| w.code == WARN_RENAMED && w.args["kind"] == "bone")
        .map(|w| w.args["from"].as_str())
        .collect();
    assert_eq!(renamed, ["Hips", "Tail.01", "Tail.02"]);

    // a VRM-named head root, parented to the head: the same through the humanoid rig
    let hair = model(
        Some(armature(
            "Armature",
            vec![
                bone("J_Bip_C_Head", None, [0.0, 0.0, 1.5]),
                bone("Hair_Front", Some("J_Bip_C_Head"), [0.0, -0.1, 1.6]),
            ],
        )),
        vec![mesh("Bangs", "HairMat")],
        &["HairMat"],
    );
    let mut extra = [additional("/m/Bangs.fbx", AttachMode::Parented, hair)];
    let (merged, _) = merge(&main, &mut extra);
    assert_eq!(extra[0].bones["J_Bip_C_Head"], "Head");
    assert_eq!(parent_of(&merged, "Hair_Front"), Some("Head"));
}
