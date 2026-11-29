//! The `.resonitepackage` container (doc/resonite_package.md, ZIP layout): `Assets/<sha256>` stored, the main
//! asset (`FrDT`, Brotli, BSON) after them, `R-Main.record` (JSON, deflate) last.

use std::io::{Seek, Write};

use serde::Serialize;
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

use super::bson;
use super::record::Tree;

/// Brotli quality of the main asset (any quality decodes the same; 9 is a good speed / size balance).
const BROTLI_QUALITY: u32 = 9;
const BROTLI_WINDOW: u32 = 22;
/// The data tree header: magic, version 0, compression 3 (Brotli).
const DATA_TREE_HEADER: &[u8] = b"FrDT\0\0\0\0\x03";

/// Packed assets, each stored once under its SHA-256.
#[derive(Debug, Clone, Default)]
pub struct Assets {
    list: Vec<(String, Vec<u8>)>,
}

impl Assets {
    /// Adds an asset (stored byte for byte) and returns its `@packdb:///<sha256>` URL.
    pub fn add(&mut self, bytes: Vec<u8>) -> String {
        let hash = sha256_hex(&bytes);
        if !self.list.iter().any(|(h, _)| *h == hash) {
            self.list.push((hash.clone(), bytes));
        }
        format!("@packdb:///{hash}")
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Record metadata.
#[derive(Debug, Clone)]
pub struct RecordInfo {
    /// The item's name in the inventory.
    pub name: String,
    /// `lastModificationTime` / `creationTime`, ISO 8601 UTC (`2026-11-28T15:25:45.0000000Z`).
    pub time: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Record<'a> {
    id: &'a str,
    owner_id: String,
    asset_uri: String,
    version: Version,
    name: &'a str,
    description: Option<()>,
    record_type: &'a str,
    owner_name: Option<()>,
    tags: Option<()>,
    path: Option<()>,
    thumbnail_uri: Option<()>,
    last_modification_time: &'a str,
    creation_time: &'a str,
    first_publish_time: Option<()>,
    is_deleted: bool,
    is_public: bool,
    is_for_patrons: bool,
    is_listed: bool,
    is_read_only: bool,
    visits: u32,
    rating: u32,
    random_order: u32,
    submissions: Option<()>,
    asset_manifest: Vec<ManifestEntry>,
    migration_metadata: Option<()>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Version {
    global_version: u32,
    local_version: u32,
    last_modifying_user_id: Option<()>,
    last_modifying_machine_id: Option<()>,
}

#[derive(Serialize)]
struct ManifestEntry {
    hash: String,
    bytes: u64,
}

/// The owner written into the record: a fixed placeholder (no Resonite user; doc/resonite_package.md).
pub fn owner_id() -> String {
    format!("U-{}", crate::identity::IDENTIFIER)
}

/// The main asset: the tree as BSON, Brotli-compressed behind the `FrDT` header.
pub fn data_tree(tree: &Tree) -> Vec<u8> {
    let raw = bson::encode(&tree.to_doc());
    let mut out = DATA_TREE_HEADER.to_vec();
    {
        let mut w = brotli::CompressorWriter::new(&mut out, 1 << 16, BROTLI_QUALITY, BROTLI_WINDOW);
        w.write_all(&raw).expect("writing to memory");
    }
    out
}

/// Writes the package: every asset, the main asset, the record.
pub fn write<W: Write + Seek>(
    out: W,
    tree: &Tree,
    assets: &Assets,
    info: &RecordInfo,
) -> zip::result::ZipResult<W> {
    let main = data_tree(tree);
    let main_hash = sha256_hex(&main);
    // a fixed time stamp keeps the output the same for the same input
    let time = DateTime::from_date_and_time(2000, 1, 1, 0, 0, 0).unwrap_or_default();
    let stored = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .last_modified_time(time);
    let deflated = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(time);
    let mut zip = ZipWriter::new(out);
    for (hash, bytes) in &assets.list {
        if *hash == main_hash {
            continue;
        }
        zip.start_file(format!("Assets/{hash}"), stored)?;
        zip.write_all(bytes)?;
    }
    zip.start_file(format!("Assets/{main_hash}"), stored)?;
    zip.write_all(&main)?;
    let record = Record {
        id: "R-Main",
        owner_id: owner_id(),
        asset_uri: format!("packdb:///{main_hash}"),
        version: Version {
            global_version: 0,
            local_version: 0,
            last_modifying_user_id: None,
            last_modifying_machine_id: None,
        },
        name: &info.name,
        description: None,
        record_type: "object",
        owner_name: None,
        tags: None,
        path: None,
        thumbnail_uri: None,
        last_modification_time: &info.time,
        creation_time: &info.time,
        first_publish_time: None,
        is_deleted: false,
        is_public: false,
        is_for_patrons: false,
        is_listed: false,
        is_read_only: false,
        visits: 0,
        rating: 0,
        random_order: 0,
        submissions: None,
        asset_manifest: assets
            .list
            .iter()
            .filter(|(h, _)| *h != main_hash)
            .map(|(h, b)| ManifestEntry {
                hash: h.clone(),
                bytes: b.len() as u64,
            })
            .collect(),
        migration_metadata: None,
    };
    zip.start_file("R-Main.record", deflated)?;
    zip.write_all(&serde_json::to_vec(&record).expect("record JSON"))?;
    zip.finish()
}

/// `SystemTime` as the record's ISO 8601 UTC time.
pub fn iso_time(t: std::time::SystemTime) -> String {
    let d = t.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let secs = d.as_secs();
    let (days, rem) = ((secs / 86_400) as i64, secs % 86_400);
    // civil from days (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:07}Z",
        rem / 3600,
        rem / 60 % 60,
        rem % 60,
        d.subsec_nanos() / 100
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn iso_time_is_utc() {
        let t = UNIX_EPOCH + Duration::new(1_795_879_545, 821_120_600);
        assert_eq!(iso_time(t), "2026-11-28T15:25:45.8211206Z");
        assert_eq!(iso_time(UNIX_EPOCH), "1970-01-01T00:00:00.0000000Z");
    }

    #[test]
    fn assets_are_stored_once() {
        let mut a = Assets::default();
        let u1 = a.add(b"x".to_vec());
        let u2 = a.add(b"x".to_vec());
        assert_eq!(u1, u2);
        assert_eq!(a.len(), 1);
        assert_eq!(
            u1,
            "@packdb:///2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881"
        );
    }
}
