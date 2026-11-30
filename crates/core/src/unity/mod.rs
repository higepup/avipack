//! Unity output: the `.unitypackage` container and the GUIDs of its assets.
//!
//! Unity is never launched or connected to (doc/app_control.md, Unity row). The app writes finished asset files
//! into a package that the user imports; reimports overwrite in place because every asset keeps its GUID.

pub mod fileid;
pub mod guid;
pub mod meta;
pub mod model_ids;
pub mod package;
pub mod poiyomi;
pub mod prefab;
pub mod project;
pub mod quest;

pub use guid::{GuidError, UnityGuid};
pub use package::{AvatarPackage, Meta, PackageEntry, PackageError, read_package};
