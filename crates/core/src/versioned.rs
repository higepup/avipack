//! Shared loading for the versioned JSON files (`avatar.json`, `derived.json`).
//!
//! Every file carries a `formatVersion`. A file from a newer app is refused instead of being read wrongly;
//! older versions are migrated here once a version 2 exists (none yet).

use std::fmt;

use serde::de::DeserializeOwned;

/// Why a versioned JSON file could not be read.
#[derive(Debug)]
pub enum FormatError {
    /// Not valid JSON, or the content doesn't match the types.
    Json(serde_json::Error),
    /// `formatVersion` is missing or not a number.
    MissingVersion,
    /// Written by a newer app than this one.
    TooNew {
        /// Version in the file.
        found: u32,
        /// Newest version this app reads.
        supported: u32,
    },
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(e) => write!(f, "invalid JSON: {e}"),
            Self::MissingVersion => write!(f, "formatVersion is missing"),
            Self::TooNew { found, supported } => {
                write!(
                    f,
                    "formatVersion {found} is newer than the supported {supported}"
                )
            }
        }
    }
}

impl std::error::Error for FormatError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(e) => Some(e),
            _ => None,
        }
    }
}

impl From<serde_json::Error> for FormatError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}

/// Parse `json` as `T` after checking its `formatVersion` against `supported`.
pub(crate) fn from_json<T: DeserializeOwned>(json: &str, supported: u32) -> Result<T, FormatError> {
    from_value(serde_json::from_str(json)?, supported)
}

/// [`from_json`] on JSON already parsed.
pub(crate) fn from_value<T: DeserializeOwned>(
    value: serde_json::Value,
    supported: u32,
) -> Result<T, FormatError> {
    let found = value
        .get("formatVersion")
        .and_then(serde_json::Value::as_u64)
        .ok_or(FormatError::MissingVersion)?;
    let found = u32::try_from(found).unwrap_or(u32::MAX);
    if found > supported {
        return Err(FormatError::TooNew { found, supported });
    }
    // Migrations from older versions go here, on `value`, once a version 2 exists.
    Ok(serde_json::from_value(value)?)
}
