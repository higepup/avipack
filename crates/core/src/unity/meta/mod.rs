//! Import settings in the assets' `.meta` files (doc/app_control.md, Unity row).
//!
//! No script runs in Unity, so everything an asset needs to import correctly is in its `.meta`: the FBX's
//! ModelImporter (humanoid rig with the bone mapping and rest pose, blendshapes, scale, no material import) and each texture's
//! TextureImporter (colour space, normal map, max size, compression).
//!
//! One `.unitypackage` serves Unity 2022.3 and Unity 6, so the `.meta` files use the 2022.3 serialization
//! (ModelImporter `serializedVersion: 22200`, TextureImporter `serializedVersion: 12`). Unity upgrades older
//! serialized versions on import and fills keys that are missing with their defaults; Unity 6 writes
//! TextureImporter version 13 and a few extra keys back into the project's copy, without changing a setting.
//! Checked in Unity 2022.3 (task 028: the `.meta` files stay as written, the FBX imports as a humanoid with the
//! rest pose in its skeleton); Unity 6 is checked by task 027.

mod humanoid;
mod model;
mod skeleton;
mod texture;

pub use humanoid::{Finger, HumanBone, HumanoidMap, Limb, Side, humanoid_bones, map_humanoid};
pub use model::{MODEL_AVATAR_FILE_ID, MODEL_PREFAB_FILE_ID, ModelImport, Rig, model_meta};
pub use skeleton::{SkeletonBone, rest_pose};
pub use texture::{
    ANDROID_FORMAT_ASTC_6X6, TextureImport, TextureKind, android_max_size, menu_icon_meta,
    texture_meta, unity_max_size,
};

/// A YAML scalar for a name the user controls (bone names): plain when that reads back as the same string,
/// otherwise double-quoted with escapes (non-ASCII as `\u`, which Unity reads like any YAML parser).
pub(crate) fn yaml_str(s: &str) -> String {
    let plain = !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b' '))
        && !s.starts_with([' ', '-', '.'])
        && !s.ends_with(' ')
        && !matches!(
            s.to_ascii_lowercase().as_str(),
            "true" | "false" | "yes" | "no" | "on" | "off" | "null" | "y" | "n"
        );
    if plain {
        return s.to_owned();
    }
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            ' '..='~' => out.push(c),
            c if (c as u32) <= 0xffff => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push_str(&format!("\\U{:08X}", c as u32)),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests;
