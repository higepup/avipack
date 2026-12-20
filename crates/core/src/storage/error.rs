use std::path::{Path, PathBuf};

pub type Result<T, E = StorageError> = std::result::Result<T, E>;

/// Storage errors. These are internal; the UI maps them to translated messages.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("no home folder found for the current user")]
    NoHome,
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{}: {source}", path.display())]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("invalid project id {0:?}")]
    InvalidProjectId(String),
    #[error("not a project folder: {}", .0.display())]
    NotAProject(PathBuf),
    /// A project folder can't be made or moved there (doc/storage.md, project folder).
    #[error("the project folder can't go there: {0:?}")]
    Refused(super::PlaceRefusal),
    /// Renaming the project folder would replace another folder.
    #[error("{} is already there", .0.display())]
    FolderTaken(PathBuf),
    /// The folder picked to locate a project is another project.
    #[error("{} is another project", .0.display())]
    OtherProject(PathBuf),
}

impl StorageError {
    pub(crate) fn io(path: &Path, source: std::io::Error) -> Self {
        Self::Io {
            path: path.to_path_buf(),
            source,
        }
    }

    pub(crate) fn json(path: &Path, source: serde_json::Error) -> Self {
        Self::Json {
            path: path.to_path_buf(),
            source,
        }
    }
}
