//! Updater tests against a local HTTP server (no real network): the real [`UreqClient`] over plain HTTP on
//! loopback, a throwaway minisign key, and archives built in the test.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Cursor, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use super::*;

/// Minimal HTTP/1.1 server: `GET <path>` returns the registered body or 404.
struct MockServer {
    base: String,
    routes: Arc<Mutex<HashMap<String, Vec<u8>>>>,
}

impl MockServer {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let routes: Arc<Mutex<HashMap<String, Vec<u8>>>> = Arc::default();
        let served = Arc::clone(&routes);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request_line = String::new();
                if reader.read_line(&mut request_line).is_err() {
                    continue;
                }
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                }
                let path = request_line.split_whitespace().nth(1).unwrap_or("");
                let body = served.lock().unwrap().get(path).cloned();
                let (status, body) = match body {
                    Some(b) => ("200 OK", b),
                    None => ("404 Not Found", b"not found".to_vec()),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        Self { base, routes }
    }

    fn serve(&self, path: &str, body: impl Into<Vec<u8>>) {
        self.routes
            .lock()
            .unwrap()
            .insert(path.to_owned(), body.into());
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }
}

struct Key {
    pair: minisign::KeyPair,
}

impl Key {
    fn new() -> Self {
        Self {
            pair: minisign::KeyPair::generate_unencrypted_keypair().unwrap(),
        }
    }

    fn public(&self) -> String {
        self.pair.pk.to_base64()
    }

    /// Signs like the minisign CLI does by default: the trusted comment names the file.
    fn sign(&self, data: &[u8], file_name: &str) -> String {
        let comment = format!("timestamp:1700000000\tfile:{file_name}\thashed");
        minisign::sign(
            Some(&self.pair.pk),
            &self.pair.sk,
            Cursor::new(data),
            Some(&comment),
            None,
        )
        .unwrap()
        .into_string()
    }
}

const NEW_BINARY: &[u8] = b"new avipack binary";

fn os_token() -> &'static str {
    match std::env::consts::OS {
        "windows" => "pc-windows-msvc",
        "macos" => "apple-darwin",
        _ => "unknown-linux-gnu",
    }
}

fn asset_name(version: &str, suffix: &str) -> String {
    format!(
        "{}-{version}-{}-{}{suffix}",
        identity::IDENTIFIER,
        std::env::consts::ARCH,
        os_token()
    )
}

fn zip_with(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn tar_gz_with(files: &[(&str, &[u8])]) -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let mut tar = tar::Builder::new(gz);
    for (name, data) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        tar.append_data(&mut header, name, *data).unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap()
}

/// A local release server and a throwaway signing key.
struct Setup {
    server: MockServer,
    key: Key,
}

impl Setup {
    fn new() -> Self {
        Self {
            server: MockServer::start(),
            key: Key::new(),
        }
    }

    fn release_json(&self, tag: &str, assets: &[(&str, usize)]) -> serde_json::Value {
        let assets: Vec<_> = assets
            .iter()
            .map(|(name, size)| {
                serde_json::json!({
                    "name": name,
                    "size": size,
                    "browser_download_url": self.server.url(&format!("/download/{tag}/{name}")),
                })
            })
            .collect();
        serde_json::json!({
            "tag_name": tag,
            "name": format!("Avipack {tag}"),
            "body": "- faster export",
            "draft": false,
            "prerelease": false,
            "html_url": format!("https://github.com/owner/repo/releases/tag/{tag}"),
            "assets": assets,
        })
    }

    fn publish_releases(&self, releases: &[serde_json::Value]) {
        self.server.serve(
            "/repos/owner/repo/releases?per_page=30",
            serde_json::to_vec(releases).unwrap(),
        );
    }

    /// Publishes release `tag` with `archive` and its correct signature.
    fn publish_signed(&self, tag: &str, name: &str, archive: &[u8]) {
        let sig_name = format!("{name}{SIGNATURE_SUFFIX}");
        let signature = self.key.sign(archive, name);
        self.server
            .serve(&format!("/download/{tag}/{name}"), archive.to_vec());
        self.server
            .serve(&format!("/download/{tag}/{sig_name}"), signature.clone());
        self.publish_releases(&[
            self.release_json("v0.0.1", &[]),
            self.release_json(tag, &[(name, archive.len()), (&sig_name, signature.len())]),
        ]);
    }

    fn updater(&self, current: &str) -> Updater<UreqClient> {
        self.updater_with_key(current, self.key.public())
    }

    fn updater_with_key(&self, current: &str, public_key: String) -> Updater<UreqClient> {
        Updater::new(
            UpdaterConfig {
                api_base: self.server.base.clone(),
                owner: "owner".to_owned(),
                repo: "repo".to_owned(),
                current_version: Version::parse(current).unwrap(),
                target: Target::current(),
                public_key,
                allow_prerelease: false,
            },
            UreqClient::allowing_http(),
        )
    }
}

fn binary_path_in_archive() -> String {
    format!("{}-9.0.0/{}", identity::IDENTIFIER, binary_name())
}

#[test]
fn finds_newer_release_downloads_and_verifies_zip() {
    let s = Setup::new();
    let name = asset_name("9.0.0", ".zip");
    let archive = zip_with(&[
        ("README.md", b"readme"),
        (&binary_path_in_archive(), NEW_BINARY),
    ]);
    s.publish_signed("v9.0.0", &name, &archive);

    let updater = s.updater("1.0.0");
    let update = updater.check().unwrap().expect("an update");
    assert_eq!(update.version, Version::new(9, 0, 0));
    assert_eq!(update.title, "Avipack v9.0.0");
    assert_eq!(update.notes, "- faster export");
    assert_eq!(update.archive.name, name);

    let dir = tempfile::tempdir().unwrap();
    let path = updater.download(&update, dir.path()).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), NEW_BINARY);
    assert!(path.starts_with(dir.path()));
}

#[test]
fn extracts_from_tar_gz() {
    let s = Setup::new();
    let name = asset_name("9.0.0", ".tar.gz");
    let archive = tar_gz_with(&[(&binary_path_in_archive(), NEW_BINARY)]);
    s.publish_signed("v9.0.0", &name, &archive);

    let updater = s.updater("1.0.0");
    let update = updater.check().unwrap().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = updater.download(&update, dir.path()).unwrap();
    assert_eq!(std::fs::read(path).unwrap(), NEW_BINARY);
}

#[test]
fn no_update_when_current_is_newest() {
    let s = Setup::new();
    let name = asset_name("9.0.0", ".zip");
    s.publish_signed("v9.0.0", &name, &zip_with(&[]));
    assert!(s.updater("9.0.0").check().unwrap().is_none());
    assert!(s.updater("10.0.0").check().unwrap().is_none());
}

#[test]
fn tampered_archive_is_rejected_and_nothing_written() {
    let s = Setup::new();
    let name = asset_name("9.0.0", ".zip");
    let archive = zip_with(&[(&binary_path_in_archive(), NEW_BINARY)]);
    s.publish_signed("v9.0.0", &name, &archive);
    // Same size, different content.
    let mut tampered = archive.clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 0xff;
    s.server
        .serve(&format!("/download/v9.0.0/{name}"), tampered);

    let updater = s.updater("1.0.0");
    let update = updater.check().unwrap().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let err = updater.download(&update, dir.path()).unwrap_err();
    assert!(matches!(err, UpdateError::BadSignature(_)), "{err}");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn signature_from_another_key_is_rejected() {
    let s = Setup::new();
    let name = asset_name("9.0.0", ".zip");
    s.publish_signed(
        "v9.0.0",
        &name,
        &zip_with(&[(&binary_path_in_archive(), NEW_BINARY)]),
    );
    let updater = s.updater_with_key("1.0.0", Key::new().public());
    let update = updater.check().unwrap().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let err = updater.download(&update, dir.path()).unwrap_err();
    assert!(matches!(err, UpdateError::BadSignature(_)), "{err}");
}

#[test]
fn signature_for_another_file_name_is_rejected() {
    let s = Setup::new();
    let name = asset_name("9.0.0", ".zip");
    let archive = zip_with(&[(&binary_path_in_archive(), NEW_BINARY)]);
    s.publish_signed("v9.0.0", &name, &archive);
    // A valid signature, but made for a different (e.g. older) asset.
    let other = s.key.sign(&archive, &asset_name("8.0.0", ".zip"));
    s.server.serve(
        &format!("/download/v9.0.0/{name}{SIGNATURE_SUFFIX}"),
        other.clone(),
    );

    let updater = s.updater("1.0.0");
    let mut update = updater.check().unwrap().unwrap();
    update.signature.size = other.len() as u64;
    let dir = tempfile::tempdir().unwrap();
    let err = updater.download(&update, dir.path()).unwrap_err();
    assert!(
        matches!(err, UpdateError::SignedNameMismatch { .. }),
        "{err}"
    );
}

#[test]
fn missing_signature_or_asset_is_reported_on_check() {
    let s = Setup::new();
    let name = asset_name("9.0.0", ".zip");
    s.publish_releases(&[s.release_json("v9.0.0", &[(&name, 10)])]);
    let err = s.updater("1.0.0").check().unwrap_err();
    assert!(matches!(err, UpdateError::MissingSignature { .. }), "{err}");

    s.publish_releases(&[s.release_json("v9.0.0", &[("avipack-9.0.0-riscv64-plan9.zip", 10)])]);
    let err = s.updater("1.0.0").check().unwrap_err();
    assert!(matches!(err, UpdateError::NoAssetForTarget { .. }), "{err}");
}

#[test]
fn archive_without_binary_is_rejected() {
    let s = Setup::new();
    let name = asset_name("9.0.0", ".zip");
    s.publish_signed("v9.0.0", &name, &zip_with(&[("README.md", b"readme")]));
    let updater = s.updater("1.0.0");
    let update = updater.check().unwrap().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let err = updater.download(&update, dir.path()).unwrap_err();
    assert!(matches!(err, UpdateError::BinaryNotFound { .. }), "{err}");
}

#[test]
fn http_errors_are_reported() {
    let s = Setup::new();
    let err = s.updater("1.0.0").check().unwrap_err();
    assert!(
        matches!(err, UpdateError::Http { status: 404, .. }),
        "{err}"
    );
    // A repo without public releases is "no updates for this build", not an error.
    assert!(err.is_unavailable());
    assert!(UpdateError::NoReleaseKey.is_unavailable());
    assert!(
        !UpdateError::Http {
            url: String::new(),
            status: 500
        }
        .is_unavailable()
    );
}

#[test]
fn download_reports_progress_and_can_be_cancelled() {
    let s = Setup::new();
    let name = asset_name("9.0.0", ".zip");
    let big = vec![7u8; 300 * 1024];
    let archive = zip_with(&[(&binary_path_in_archive(), &big)]);
    s.publish_signed("v9.0.0", &name, &archive);
    let updater = s.updater("1.0.0");
    let update = updater.check().unwrap().unwrap();
    let total = archive.len() as u64;
    assert_eq!(update.archive.size, total);

    let dir = tempfile::tempdir().unwrap();
    let mut seen = Vec::new();
    let path = updater
        .download_with_progress(&update, dir.path(), &mut |received, size| {
            seen.push((received, size));
            true
        })
        .unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), big);
    assert_eq!(seen.first(), Some(&(0, Some(total))));
    assert_eq!(seen.last(), Some(&(total, Some(total))));
    assert!(seen.windows(2).all(|w| w[0].0 <= w[1].0));

    // Stopping half way writes nothing.
    let dir = tempfile::tempdir().unwrap();
    let err = updater
        .download_with_progress(&update, dir.path(), &mut |received, _| received < total / 2)
        .unwrap_err();
    assert!(matches!(err, UpdateError::Cancelled), "{err}");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn real_client_refuses_plain_http() {
    let s = Setup::new();
    s.publish_releases(&[]);
    let err = UreqClient::new()
        .get(
            &s.server.url("/repos/owner/repo/releases?per_page=30"),
            "*/*",
            1024,
        )
        .unwrap_err();
    assert!(matches!(err, UpdateError::Network { .. }), "{err}");
}

#[test]
fn oversized_responses_are_cut_off() {
    let s = Setup::new();
    s.server.serve("/big", vec![0u8; 2048]);
    let err = UreqClient::allowing_http()
        .get(&s.server.url("/big"), "*/*", 1024)
        .unwrap_err();
    assert!(matches!(err, UpdateError::TooLarge { .. }), "{err}");
}

#[test]
fn built_in_key_is_valid_or_absent() {
    match RELEASE_PUBLIC_KEY {
        None => assert!(matches!(
            UpdaterConfig::for_this_app(),
            Err(UpdateError::NoReleaseKey)
        )),
        Some(key) => {
            assert!(minisign_verify::PublicKey::from_base64(key).is_ok());
            let config = UpdaterConfig::for_this_app().unwrap();
            assert_eq!(config.owner, identity::github_owner());
            assert_eq!(config.repo, identity::github_repo());
        }
    }
}
