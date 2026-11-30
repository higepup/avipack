//! Dev tool: replaces a user id in a `.resonitepackage` exported from Resonite, so a reference package can be a
//! test fixture without the exporting user's id (task 038).
//!
//! ```text
//! cargo run -p avipack-core --example resonite_package_scrub -- <in> <out> <user id> <replacement>
//! ```
//!
//! The replacement must have the same length (the BSON lengths stay as they are). Every occurrence in the record
//! and in the main asset's data tree is replaced; the main asset gets its new SHA-256 name and the record points at
//! it. Other assets are copied unchanged.

use std::io::{Read, Write};

use avipack_core::resonite::package::sha256_hex;

type Error = Box<dyn std::error::Error>;

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn replace(bytes: &[u8], from: &[u8], to: &[u8]) -> (Vec<u8>, usize) {
    let mut out = Vec::with_capacity(bytes.len());
    let mut n = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i..].starts_with(from) {
            out.extend_from_slice(to);
            i += from.len();
            n += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    (out, n)
}

fn run() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, output, from, to] = args.as_slice() else {
        return Err("usage: resonite_package_scrub <in> <out> <user id> <replacement>".into());
    };
    if from.len() != to.len() {
        return Err("the replacement must have the same length".into());
    }
    let mut zip = zip::ZipArchive::new(std::fs::File::open(input)?)?;
    let mut entries = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i)?;
        let mut data = Vec::new();
        f.read_to_end(&mut data)?;
        entries.push((f.name().to_owned(), f.compression(), data));
    }
    let record = entries
        .iter()
        .find(|e| e.0 == "R-Main.record")
        .ok_or("no R-Main.record")?;
    let record: serde_json::Value = serde_json::from_slice(&record.2)?;
    let main = record["assetUri"]
        .as_str()
        .and_then(|u| u.strip_prefix("packdb:///"))
        .ok_or("no assetUri")?
        .to_owned();
    let mut new_main = main.clone();
    for e in &mut entries {
        if e.0 == format!("Assets/{main}") {
            // FrDT, int32 version, compression byte (3 = Brotli), then the BSON document
            let (head, body) = e.2.split_at(9);
            if &head[..4] != b"FrDT" || head[8] != 3 {
                return Err("main asset is not a Brotli data tree".into());
            }
            let mut bson = Vec::new();
            brotli::BrotliDecompress(&mut &body[..], &mut bson)?;
            let (bson, n) = replace(&bson, from.as_bytes(), to.as_bytes());
            eprintln!("data tree: {n} replaced");
            let mut packed = head.to_vec();
            let params = brotli::enc::BrotliEncoderParams::default();
            brotli::BrotliCompress(&mut &bson[..], &mut packed, &params)?;
            new_main = sha256_hex(&packed);
            e.0 = format!("Assets/{new_main}");
            e.2 = packed;
        }
    }
    for e in &mut entries {
        if e.0 == "R-Main.record" {
            let (r, n) = replace(&e.2, from.as_bytes(), to.as_bytes());
            let (r, _) = replace(&r, main.as_bytes(), new_main.as_bytes());
            eprintln!("record: {n} replaced");
            e.2 = r;
        }
    }
    let mut out = zip::ZipWriter::new(std::fs::File::create(output)?);
    for (name, method, data) in entries {
        let opts = zip::write::SimpleFileOptions::default().compression_method(method);
        out.start_file(name, opts)?;
        out.write_all(&data)?;
    }
    out.finish()?;
    Ok(())
}
