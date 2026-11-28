//! Embeds every `locales/<lang>/*.ftl` file of the workspace, so a new language needs no code change.
use std::{env, fs, path::PathBuf};

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../locales");
    let root = fs::canonicalize(&root).expect("locales/ folder at the workspace root");
    println!("cargo:rerun-if-changed={}", root.display());

    let mut langs: Vec<(String, Vec<PathBuf>)> = Vec::new();
    for entry in fs::read_dir(&root).unwrap() {
        let dir = entry.unwrap().path();
        if !dir.is_dir() {
            continue;
        }
        println!("cargo:rerun-if-changed={}", dir.display());
        let mut files: Vec<PathBuf> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "ftl"))
            .collect();
        files.sort();
        let lang = dir.file_name().unwrap().to_string_lossy().into_owned();
        langs.push((lang, files));
    }
    langs.sort();

    let mut out =
        String::from("/// `(language id, [(file name, file text)])` of every embedded locale.\n");
    out.push_str("pub static LOCALES: &[(&str, &[(&str, &str)])] = &[\n");
    for (lang, files) in &langs {
        out.push_str(&format!("    ({lang:?}, &[\n"));
        for f in files {
            let name = f.file_name().unwrap().to_string_lossy();
            out.push_str(&format!(
                "        ({name:?}, include_str!({:?})),\n",
                f.display().to_string()
            ));
        }
        out.push_str("    ]),\n");
    }
    out.push_str("];\n");
    fs::write(
        PathBuf::from(env::var("OUT_DIR").unwrap()).join("locales.rs"),
        out,
    )
    .unwrap();
}
