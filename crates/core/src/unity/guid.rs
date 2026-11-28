//! Unity asset GUIDs.
//!
//! A Unity GUID is 32 lowercase hex digits (128 bits) in the asset's `.meta` file. Ours are UUID v5 values: a fixed
//! namespace UUID plus a key made of the avatar and the asset's path inside the avatar folder. The key never
//! contains the app's name or the Unity folder the app name lives in (doc/distribution.md, naming), so a rename of
//! the app does not change any GUID. GUIDs read from a Unity project (task 015) take precedence over derived ones.

use std::fmt;
use std::str::FromStr;

use uuid::Uuid;

/// Fixed namespace of every derived GUID. Never change it: every derived GUID would change with it and reimports
/// would duplicate assets instead of overwriting them.
pub const GUID_NAMESPACE: Uuid = Uuid::from_u128(0xa8c9_04c2_f280_4afc_b430_ee1d_5257_3c16);

/// A Unity asset GUID.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnityGuid([u8; 16]);

impl UnityGuid {
    /// GUID of an asset of `avatar` at `path`, relative to the avatar folder (`""` is the avatar folder itself).
    pub fn for_avatar_asset(avatar: &str, path: &str) -> Self {
        Self::derive(&["avatar", avatar, path])
    }

    /// GUID of the app's own folder (`Assets/<display name>`), shared by every avatar.
    pub fn for_app_folder() -> Self {
        Self::derive(&["app-folder"])
    }

    /// v5 UUID of the parts, joined with NUL so `("a/b", "c")` and `("a", "b/c")` differ.
    fn derive(parts: &[&str]) -> Self {
        let name = parts.join("\0");
        Self(*Uuid::new_v5(&GUID_NAMESPACE, name.as_bytes()).as_bytes())
    }

    pub fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    /// Unity's null GUID (all zero), never valid for an asset.
    pub fn is_nil(&self) -> bool {
        self.0 == [0; 16]
    }
}

impl fmt::Display for UnityGuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for b in self.0 {
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for UnityGuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "UnityGuid({self})")
    }
}

/// A GUID string that is not 32 hex digits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuidError(pub String);

impl fmt::Display for GuidError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not a Unity GUID (32 hex digits): {:?}", self.0)
    }
}

impl std::error::Error for GuidError {}

impl FromStr for UnityGuid {
    type Err = GuidError;

    /// Parses the 32 hex digits of a `.meta` file (upper case accepted).
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = || GuidError(s.to_owned());
        let s = s.trim();
        if s.len() != 32 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(err());
        }
        let mut bytes = [0u8; 16];
        for (i, b) in bytes.iter_mut().enumerate() {
            *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).map_err(|_| err())?;
        }
        Ok(Self(bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derived_guids_are_fixed() {
        // Pinned values: if this fails, reimports of existing packages would duplicate assets.
        assert_eq!(
            UnityGuid::for_avatar_asset("Example", "Textures/Body_BaseMap.png").to_string(),
            "127b784413bf59b382cf4759d5c57505"
        );
        assert_eq!(
            UnityGuid::for_app_folder().to_string(),
            "37c51540700a5f189556b5cdb0a63e71"
        );
    }

    #[test]
    fn derived_guids_depend_on_avatar_and_path() {
        let a = UnityGuid::for_avatar_asset("A", "x.png");
        assert_eq!(a, UnityGuid::for_avatar_asset("A", "x.png"));
        assert_ne!(a, UnityGuid::for_avatar_asset("B", "x.png"));
        assert_ne!(a, UnityGuid::for_avatar_asset("A", "y.png"));
        assert_ne!(
            UnityGuid::for_avatar_asset("a/b", "c"),
            UnityGuid::for_avatar_asset("a", "b/c")
        );
        assert_ne!(
            UnityGuid::for_avatar_asset("A", ""),
            UnityGuid::for_app_folder()
        );
    }

    #[test]
    fn parse_round_trip() {
        let g = UnityGuid::for_avatar_asset("A", "x.png");
        let s = g.to_string();
        assert_eq!(s.len(), 32);
        assert!(
            s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        );
        assert_eq!(s.parse::<UnityGuid>().unwrap(), g);
        assert_eq!(s.to_uppercase().parse::<UnityGuid>().unwrap(), g);
        assert!("123".parse::<UnityGuid>().is_err());
        assert!("zz".repeat(16).parse::<UnityGuid>().is_err());
        assert!("0".repeat(32).parse::<UnityGuid>().unwrap().is_nil());
    }
}
