//! Dev tool: makes the Bones preview's dance clips (task 120, `assets/animations/`) from BVH files.
//!
//! ```text
//! cargo run -p avipack-core --example dance_clips -- <bvh dir> [<out dir>]
//! cargo run -p avipack-core --example dance_clips -- --survey <bvh dir>
//! ```
//!
//! The BVH files are the CMU Graphics Lab Motion Capture Database's, in the "CMU BVH" conversion (cgspeed); they are
//! not in the repo: fetch the files named in [`CLIPS`] (e.g. `60_01.bvh`) into one folder. Each clip is the loop of
//! 8 to 15 seconds in its part of the file whose end best runs into its start, at 30 frames a second, the last
//! 0.3 s faded into the start. `<out dir>` defaults to `assets/animations`. Writes `<id>.avclip` per clip and prints
//! each clip's frames, seconds and bytes (for `assets/animations/NOTICE.md`). `--survey` prints how lively each file
//! is, per 10 seconds, to pick the parts.

use std::path::{Path, PathBuf};

use avipack_core::model::wireframe::clip::bvh::{Bvh, Motion};

const FPS: f32 = 30.0;
/// Frames faded into the start (0.3 s).
const FADE: usize = 9;

struct Spec {
    id: &'static str,
    file: &'static str,
    /// The part of the file to look in, seconds.
    from: f32,
    to: f32,
}

/// The clips: id, source file, the part to look in.
const CLIPS: &[Spec] = &[
    Spec {
        id: "slow-dance-1",
        file: "49_09.bvh",
        from: 0.0,
        to: 11.0,
    },
    Spec {
        id: "slow-dance-2",
        file: "49_12.bvh",
        from: 0.0,
        to: 60.0,
    },
    Spec {
        id: "lambada",
        file: "55_02.bvh",
        from: 0.0,
        to: 60.0,
    },
    Spec {
        id: "salsa",
        file: "60_01.bvh",
        from: 0.0,
        to: 60.0,
    },
    Spec {
        id: "chicken-dance",
        file: "18_15.bvh",
        from: 0.0,
        to: 60.0,
    },
    Spec {
        id: "bear-dance",
        file: "55_12.bvh",
        from: 0.0,
        to: 60.0,
    },
    Spec {
        id: "idle-sway",
        file: "137_23.bvh",
        from: 18.0,
        to: 60.0,
    },
    Spec {
        id: "waiting",
        file: "40_10.bvh",
        from: 0.0,
        to: 60.0,
    },
];

fn read(dir: &Path, file: &str) -> Motion {
    let path = dir.join(file);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let bvh = Bvh::parse(&text).unwrap_or_else(|e| panic!("{file}: {e}"));
    Motion::from_bvh(&bvh, FPS).unwrap_or_else(|e| panic!("{file}: {e}"))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--survey") {
        let dir = PathBuf::from(args.get(1).expect("<bvh dir>"));
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .expect("bvh dir")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "bvh"))
            .collect();
        files.sort();
        for p in files {
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            let m = read(&dir, &name);
            let secs = m.turns.len() as f32 / FPS;
            let parts: Vec<String> = (0..(secs / 10.0).ceil() as usize)
                .map(|k| {
                    let (a, b) = (m.frame(k as f32 * 10.0), m.frame((k + 1) as f32 * 10.0));
                    let travel = m.hips[a..b.min(m.hips.len())]
                        .windows(2)
                        .map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt())
                        .sum::<f32>();
                    format!("{:.2}/{:.1}", m.liveliness(a, b), travel)
                })
                .collect();
            println!(
                "{name}: {secs:.1} s, {} bones; per 10 s liveliness/travel: {}",
                m.bones.len(),
                parts.join(" ")
            );
        }
        return;
    }
    let dir = PathBuf::from(args.first().expect("<bvh dir> [<out dir>]"));
    let out = args.get(1).map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/animations")
    });
    std::fs::create_dir_all(&out).expect("out dir");
    let mut total = 0;
    for spec in CLIPS {
        let m = read(&dir, spec.file);
        let (start, end) = m.find_loop(spec.from, spec.to, 8.0, 15.0, FADE);
        let clip = m.clip(start, end, FADE);
        let bytes = clip.encode();
        total += bytes.len();
        std::fs::write(out.join(format!("{}.avclip", spec.id)), &bytes).expect("write");
        println!(
            "{}: {} {:.2}-{:.2} s, {} frames, {:.2} s, {} bones, liveliness {:.2}, {} bytes",
            spec.id,
            spec.file,
            start as f32 / FPS,
            end as f32 / FPS,
            clip.frames.len(),
            clip.duration(),
            clip.bones.len(),
            m.liveliness(start, end),
            bytes.len()
        );
    }
    println!("total {total} bytes");
}
