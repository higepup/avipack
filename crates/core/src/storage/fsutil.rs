//! Small file helpers. Every write here goes to the app's own folders.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::{Result, StorageError};

/// Reads a JSON file, `None` if it does not exist.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(StorageError::io(path, e)),
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|e| StorageError::json(path, e))
}

/// Writes a JSON file through a temp file next to it and a rename, so a crash never leaves half a file.
pub fn write_json<T: Serialize + ?Sized>(path: &Path, value: &T) -> Result<()> {
    let bytes = json_bytes(path, value)?;
    write_bytes(path, &bytes)
}

/// [`write_json`], but nothing is written when the file already has exactly this content (the project folder's
/// files, so a folder under git only changes when the project did).
pub fn write_json_if_changed<T: Serialize + ?Sized>(path: &Path, value: &T) -> Result<()> {
    let bytes = json_bytes(path, value)?;
    if fs::read(path).is_ok_and(|old| old == bytes) {
        return Ok(());
    }
    write_bytes(path, &bytes)
}

fn json_bytes<T: Serialize + ?Sized>(path: &Path, value: &T) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(|e| StorageError::json(path, e))?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn write_bytes(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| StorageError::io(parent, e))?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = Path::new(&tmp);
    fs::write(tmp, bytes).map_err(|e| StorageError::io(tmp, e))?;
    fs::rename(tmp, path).map_err(|e| {
        let _ = fs::remove_file(tmp);
        StorageError::io(path, e)
    })
}

/// Removes a file; a missing file is fine.
pub fn remove_file(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(StorageError::io(path, e)),
    }
}

/// Removes a folder and its contents; a missing folder is fine.
pub fn remove_dir_all(path: &Path) -> Result<()> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(StorageError::io(path, e)),
    }
}

/// Removes everything inside a folder, keeping the folder; a missing folder is fine.
pub fn clear_dir(path: &Path) -> Result<()> {
    let entries = match fs::read_dir(path) {
        Ok(e) => e,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(StorageError::io(path, e)),
    };
    for entry in entries {
        let entry = entry.map_err(|e| StorageError::io(path, e))?;
        let p = entry.path();
        let is_dir = entry
            .file_type()
            .map_err(|e| StorageError::io(&p, e))?
            .is_dir();
        let r = if is_dir {
            fs::remove_dir_all(&p)
        } else {
            fs::remove_file(&p)
        };
        r.map_err(|e| StorageError::io(&p, e))?;
    }
    Ok(())
}

/// Moves a folder; across volumes it is copied and the source removed.
pub fn move_dir(from: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(|e| StorageError::io(parent, e))?;
    }
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    copy_dir(from, to)?;
    remove_dir_all(from)
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to).map_err(|e| StorageError::io(to, e))?;
    for entry in fs::read_dir(from).map_err(|e| StorageError::io(from, e))? {
        let entry = entry.map_err(|e| StorageError::io(from, e))?;
        let src = entry.path();
        let dst = to.join(entry.file_name());
        if entry
            .file_type()
            .map_err(|e| StorageError::io(&src, e))?
            .is_dir()
        {
            copy_dir(&src, &dst)?;
        } else {
            fs::copy(&src, &dst).map_err(|e| StorageError::io(&src, e))?;
        }
    }
    Ok(())
}

/// A name usable as one folder name on every OS (avatar names come from the user or the model file).
pub fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.').trim();
    let reserved = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    if trimmed.is_empty() || trimmed.chars().all(|c| c == '.') {
        "avatar".to_owned()
    } else if reserved.iter().any(|r| r.eq_ignore_ascii_case(trimmed)) {
        format!("{trimmed}_")
    } else {
        trimmed.to_owned()
    }
}
