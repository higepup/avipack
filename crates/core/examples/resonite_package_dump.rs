//! Dev tool: decodes a `.resonitepackage` into the JSON the in-Resonite check compares against (task 029).
//!
//! ```text
//! cargo run -p avipack-core --example resonite_package_dump -- <package> <out.json>
//! ```
//!
//! Writes `{"package", "name", "versionNumber", "types", "meshes", "tree"}`: `tree` is the main record's data tree
//! (`FrDT`, the BSON as JSON, members as `{"ID", "Data"}`), `types` its type table, `meshes` per MeshX asset
//! (by SHA-256) the vertex, submesh, bone and blendshape names. `test/resonite/check.mjs` reads it
//! (doc/testing/resonite.md). Uses the test-only package reader (`tests/resonite/mod.rs`).

#[path = "../tests/resonite/mod.rs"]
mod reader;

use std::path::PathBuf;

type Error = Box<dyn std::error::Error>;

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Error> {
    let mut args = std::env::args().skip(1);
    let usage = "usage: resonite_package_dump <package> <out.json>";
    let package = PathBuf::from(args.next().ok_or(usage)?);
    let out = PathBuf::from(args.next().ok_or(usage)?);
    let json = reader::dump::dump(&package)?;
    std::fs::write(&out, json)?;
    println!("{}", out.display());
    Ok(())
}
