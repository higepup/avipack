//! Dev tool: runs the Unity project reader (015) on a project folder and prints what it found as JSON.
//!
//! ```text
//! cargo run -p avipack-core --example unity_project_read -- <project folder> [<avatar name>]
//! ```
//!
//! Only reads the folder (doc/app_control.md, Unity project reader), so it is safe on a project that is open in the
//! editor. Prints `{"unityProject": ..., "warnings": [...], "guidCount": <assets indexed>}`.

use std::path::PathBuf;

use avipack_core::unity::project::{UnityProject, read};

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(root) = args.next().map(PathBuf::from) else {
        eprintln!("usage: unity_project_read <project folder> [<avatar name>]");
        std::process::exit(2);
    };
    let avatar = args.next().unwrap_or_default();
    let run = || -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        let (data, warnings) = read(&root, &avatar)?;
        let project = UnityProject::open(&root)?;
        Ok(serde_json::json!({
            "unityProject": data,
            "warnings": warnings,
            "guidCount": project.guids_under("Assets").len() + project.guids_under("Packages").len(),
        }))
    };
    match run() {
        Ok(v) => println!("{}", serde_json::to_string_pretty(&v).expect("JSON")),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
