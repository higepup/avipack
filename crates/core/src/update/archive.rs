//! Taking the app binary out of a verified release archive (`.zip`, `.tar.gz` / `.tgz`).

use std::io::{Cursor, Read};

use super::UpdateError;

/// Largest binary the updater unpacks.
const MAX_BINARY_BYTES: u64 = 512 * 1024 * 1024;

/// Returns the bytes of the file called `binary_name` (anywhere in the archive; the first one found).
pub fn extract_binary(
    archive_name: &str,
    archive: &[u8],
    binary_name: &str,
) -> Result<Vec<u8>, UpdateError> {
    let lower = archive_name.to_ascii_lowercase();
    let found = if lower.ends_with(".zip") {
        from_zip(archive, binary_name)?
    } else if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        from_tar_gz(archive, binary_name)?
    } else {
        return Err(UpdateError::Archive(format!(
            "unsupported archive type: {archive_name}"
        )));
    };
    found.ok_or_else(|| UpdateError::BinaryNotFound {
        archive: archive_name.to_owned(),
        binary: binary_name.to_owned(),
    })
}

fn read_limited(mut reader: impl Read) -> Result<Vec<u8>, UpdateError> {
    let mut out = Vec::new();
    (&mut reader)
        .take(MAX_BINARY_BYTES + 1)
        .read_to_end(&mut out)
        .map_err(|e| UpdateError::Archive(e.to_string()))?;
    if out.len() as u64 > MAX_BINARY_BYTES {
        return Err(UpdateError::Archive("binary too large".to_owned()));
    }
    Ok(out)
}

fn from_zip(archive: &[u8], binary_name: &str) -> Result<Option<Vec<u8>>, UpdateError> {
    let mut zip = zip::ZipArchive::new(Cursor::new(archive))
        .map_err(|e| UpdateError::Archive(e.to_string()))?;
    for i in 0..zip.len() {
        let file = zip
            .by_index(i)
            .map_err(|e| UpdateError::Archive(e.to_string()))?;
        let matches = file.is_file()
            && file
                .enclosed_name()
                .is_some_and(|p| p.file_name().is_some_and(|n| n == binary_name));
        if matches {
            return read_limited(file).map(Some);
        }
    }
    Ok(None)
}

fn from_tar_gz(archive: &[u8], binary_name: &str) -> Result<Option<Vec<u8>>, UpdateError> {
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    let entries = tar
        .entries()
        .map_err(|e| UpdateError::Archive(e.to_string()))?;
    for entry in entries {
        let entry = entry.map_err(|e| UpdateError::Archive(e.to_string()))?;
        let matches = entry.header().entry_type().is_file()
            && entry
                .path()
                .ok()
                .is_some_and(|p| p.file_name().is_some_and(|n| n == binary_name));
        if matches {
            return read_limited(entry).map(Some);
        }
    }
    Ok(None)
}
