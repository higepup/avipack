//! Tool versions: parsing them from `blender --version`, macOS `Info.plist` files and Windows executables.

use std::fmt;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use serde::{Deserialize, Serialize};

/// A `major.minor.patch` version. Missing parts are 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Parses the first `N[.N[.N]]` at the start of `text` (after leading spaces or a `v`), e.g. `5.1.2`,
    /// `11.0`, `5.1.2 LTS`, `v4.2`.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim_start().trim_start_matches(['v', 'V']);
        let mut parts = [0u32; 3];
        let mut count = 0;
        for piece in text.split('.') {
            let digits: String = piece.chars().take_while(char::is_ascii_digit).collect();
            if digits.is_empty() {
                break;
            }
            parts[count] = digits.parse().ok()?;
            count += 1;
            if count == 3 || digits.len() != piece.len() {
                break;
            }
        }
        (count > 0).then(|| Self::new(parts[0], parts[1], parts[2]))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// The version from the output of `blender --version` (first line `Blender 5.1.2`).
pub fn parse_blender_version_output(output: &str) -> Option<Version> {
    output
        .lines()
        .find_map(|line| line.trim().strip_prefix("Blender "))
        .and_then(Version::parse)
}

/// `CFBundleShortVersionString` (or `CFBundleVersion`) from the text of a macOS `Info.plist`.
pub fn parse_plist_version(plist: &str) -> Option<Version> {
    ["CFBundleShortVersionString", "CFBundleVersion"]
        .iter()
        .find_map(|key| {
            let after_key = &plist[plist.find(&format!("<key>{key}</key>"))?..];
            let start = after_key.find("<string>")? + "<string>".len();
            let end = after_key[start..].find("</string>")? + start;
            Version::parse(&after_key[start..end])
        })
}

/// The version of a macOS app from its bundle, given the executable inside `Contents/MacOS/`.
pub fn macos_bundle_version(exe: &Path) -> Option<Version> {
    let plist = exe.parent()?.parent()?.join("Info.plist");
    parse_plist_version(&std::fs::read_to_string(plist).ok()?)
}

/// The file version from a Windows executable's version resource (`VS_FIXEDFILEINFO`).
///
/// Only the `.rsrc` section is scanned, so large executables are cheap to read.
pub fn pe_file_version(exe: &Path) -> io::Result<Option<Version>> {
    let mut file = File::open(exe)?;
    let Some((offset, size)) = rsrc_section(&mut file)? else {
        return Ok(None);
    };
    file.seek(SeekFrom::Start(u64::from(offset)))?;
    let mut data = Vec::new();
    file.take(u64::from(size)).read_to_end(&mut data)?;
    Ok(find_fixed_file_info(&data))
}

/// File offset and size of the `.rsrc` section of a PE file.
fn rsrc_section(file: &mut File) -> io::Result<Option<(u32, u32)>> {
    let mut dos = [0u8; 64];
    if file.read_exact(&mut dos).is_err() || &dos[..2] != b"MZ" {
        return Ok(None);
    }
    let pe_offset = u32::from_le_bytes([dos[60], dos[61], dos[62], dos[63]]);
    file.seek(SeekFrom::Start(u64::from(pe_offset)))?;
    let mut header = [0u8; 24];
    if file.read_exact(&mut header).is_err() || &header[..4] != b"PE\0\0" {
        return Ok(None);
    }
    let sections = u16::from_le_bytes([header[6], header[7]]);
    let optional_size = u16::from_le_bytes([header[20], header[21]]);
    file.seek(SeekFrom::Current(i64::from(optional_size)))?;
    for _ in 0..sections {
        let mut section = [0u8; 40];
        file.read_exact(&mut section)?;
        if &section[..6] == b".rsrc\0" {
            let size = u32::from_le_bytes([section[16], section[17], section[18], section[19]]);
            let offset = u32::from_le_bytes([section[20], section[21], section[22], section[23]]);
            return Ok(Some((offset, size)));
        }
    }
    Ok(None)
}

/// Finds `VS_FIXEDFILEINFO` (signature `0xFEEF04BD`, struct version 1.0) and reads its file version.
fn find_fixed_file_info(data: &[u8]) -> Option<Version> {
    const SIGNATURE: [u8; 4] = 0xFEEF_04BDu32.to_le_bytes();
    const STRUCT_VERSION: [u8; 4] = 0x0001_0000u32.to_le_bytes();
    let word = |at: usize| u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
    (0..data.len().saturating_sub(16)).find_map(|i| {
        if data[i..i + 4] != SIGNATURE || data[i + 4..i + 8] != STRUCT_VERSION {
            return None;
        }
        let (ms, ls) = (word(i + 8), word(i + 12));
        Some(Version::new(ms >> 16, ms & 0xFFFF, ls >> 16))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_versions() {
        assert_eq!(Version::parse("5.1.2"), Some(Version::new(5, 1, 2)));
        assert_eq!(Version::parse("11.0"), Some(Version::new(11, 0, 0)));
        assert_eq!(Version::parse("5.1.2 LTS"), Some(Version::new(5, 1, 2)));
        assert_eq!(Version::parse("v4.2"), Some(Version::new(4, 2, 0)));
        assert_eq!(Version::parse("4.2a"), Some(Version::new(4, 2, 0)));
        assert_eq!(Version::parse("Blender 5"), None);
        assert_eq!(Version::parse(""), None);
        assert!(Version::new(5, 1, 0) > Version::new(4, 5, 9));
        assert_eq!(Version::new(11, 0, 2).to_string(), "11.0.2");
    }

    #[test]
    fn parses_blender_output() {
        let out = "Blender 5.1.2\n\tbuild date: 2026-05-19\n\tbuild time: 01:37:34\n";
        assert_eq!(
            parse_blender_version_output(out),
            Some(Version::new(5, 1, 2))
        );
        let noisy = "Color management: using fallback mode\nBlender 4.2.3 LTS\n";
        assert_eq!(
            parse_blender_version_output(noisy),
            Some(Version::new(4, 2, 3))
        );
        assert_eq!(parse_blender_version_output("error"), None);
    }

    #[test]
    fn parses_plist() {
        let plist = r#"<?xml version="1.0"?><plist><dict>
            <key>CFBundleName</key><string>Painter</string>
            <key>CFBundleShortVersionString</key>
            <string>11.0.2</string>
        </dict></plist>"#;
        assert_eq!(parse_plist_version(plist), Some(Version::new(11, 0, 2)));
        assert_eq!(parse_plist_version("<plist></plist>"), None);
    }

    #[test]
    fn finds_fixed_file_info() {
        let mut data = vec![0u8; 100];
        data.extend_from_slice(&0xFEEF_04BDu32.to_le_bytes());
        data.extend_from_slice(&0x0001_0000u32.to_le_bytes());
        data.extend_from_slice(&(11u32 << 16).to_le_bytes());
        data.extend_from_slice(&((2u32 << 16) | 7).to_le_bytes());
        data.extend_from_slice(&[0u8; 32]);
        assert_eq!(find_fixed_file_info(&data), Some(Version::new(11, 0, 2)));
        assert_eq!(find_fixed_file_info(&[0u8; 64]), None);
    }

    #[cfg(windows)]
    #[test]
    fn reads_version_of_a_windows_executable() {
        // Every Windows install has notepad; its version is the Windows build (10.0.x).
        let windir = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let exe = Path::new(&windir).join("System32").join("notepad.exe");
        if exe.is_file() {
            let version = pe_file_version(&exe).unwrap();
            assert!(version.is_some_and(|v| v.major >= 6), "{version:?}");
        }
    }
}
