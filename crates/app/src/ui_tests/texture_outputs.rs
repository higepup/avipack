//! Thumbnails and the lightbox show used textures as the engine gets them (task 156).

use avipack_core::config::Targets;

use super::*;
use crate::thumbnails::{Channels, lightbox};

const MAP: &str = "Skin_MetallicSmoothness.png";

/// The sample project with a base colour, a metallic + smoothness map with smoothness 0 everywhere, and a loose file.
fn project(dir: &Path) -> (Harness<'static, AvipackApp>, Vec<PathBuf>) {
    let save = |name: &str, f: fn(u8, u8) -> [u8; 4]| {
        let p = dir.join(name);
        image::RgbaImage::from_fn(128, 128, |x, y| image::Rgba(f(x as u8, y as u8)))
            .save(&p)
            .unwrap();
        p
    };
    let paths = vec![
        save("Skin_BaseColor.png", |x, y| [x * 2, y * 2, 90, 255]),
        save(MAP, |x, y| {
            [
                if (x / 16 + y / 16) % 2 == 0 { 230 } else { 40 },
                x * 2,
                200,
                0,
            ]
        }),
        save("body_2D_View.png", |x, _| [x * 2, 0, 0, 255]),
    ];
    let mut h = derived_project(dir, &paths);
    read_inputs(&mut h);
    {
        let state = &mut h.state_mut().state;
        let d = state.project.as_mut().unwrap().derived.as_mut().unwrap();
        let ing = avipack_core::textures::ingest::ingest(&paths);
        d.texture_sets = ing.texture_sets;
        d.texture_files = ing.texture_files;
        avipack_core::textures::assign::apply(d, &Default::default());
        state.revision += 1;
    }
    h.run_steps(3);
    (h, paths)
}

/// Clicks the first thumbnail of `source` once it is loaded, and waits for `shown` in the lightbox.
fn open(h: &mut Harness<'_, AvipackApp>, source: &Path, shown: &str) {
    let label = source.display().to_string();
    step_until(h, "thumbnail loaded", |h| {
        h.query_all(by().label(&label).role(Role::Image))
            .next()
            .is_some()
    });
    h.get_all(by().label(&label).role(Role::Image))
        .next()
        .unwrap()
        .click();
    h.run_steps(2);
    wait_preview(h, shown);
}

fn wait_preview(h: &mut Harness<'_, AvipackApp>, shown: &str) {
    let label = format!("Preview of {shown}");
    step_until(h, &label, |h| {
        h.query(by().label(&label).role(Role::Image)).is_some()
    });
    h.run_steps(3);
}

fn close(h: &mut Harness<'_, AvipackApp>) {
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(lightbox(&h.ctx).is_none());
}

fn part<'a>(h: &'a Harness<'_, AvipackApp>, name: &'a str) -> Option<egui_kittest::Node<'a>> {
    h.query(by().label(name).role(Role::RadioButton))
}

#[test]
fn used_textures_show_what_each_engine_gets() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, paths) = project(dir.path());
    let before: Vec<Vec<u8>> = paths.iter().map(|p| std::fs::read(p).unwrap()).collect();
    let listed = |dir: &Path| std::fs::read_dir(dir).unwrap().count();
    let files = listed(dir.path());
    setup(&mut h, "Textures");
    h.set_size(egui::vec2(1500.0, 1000.0));
    h.run_steps(3);

    // Both engines, different files: Unity's first, the switch shows Resonite's.
    open(&mut h, &paths[1], "Skin_PoiyomiPacked.png");
    snapshot(&mut h, "156-lightbox-unity");
    assert!(part(&h, "Unity").is_some());
    assert!(
        h.query_by_label_contains(&format!("Made from: {MAP}"))
            .is_some()
    );
    part(&h, "Resonite").unwrap().click();
    h.run_steps(2);
    wait_preview(&mut h, "Skin_MetallicGloss.png");
    assert_eq!(lightbox(&h.ctx).unwrap().channels, Channels::Rgba);
    snapshot(&mut h, "156-lightbox-resonite");
    part(&h, "RGB").unwrap().click();
    h.run_steps(2);
    std::thread::sleep(Duration::from_millis(200));
    h.run_steps(2);
    snapshot(&mut h, "156-lightbox-resonite-rgb");
    for width in [480.0, 320.0] {
        h.set_size(egui::vec2(width, 500.0));
        h.run_steps(4);
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 500.0));
        for name in ["Unity", "Resonite", "RGBA", "A"] {
            let rect = part(&h, name).unwrap().rect();
            assert!(window.contains_rect(rect), "{name} at {width}: {rect:?}");
        }
        let picture = h
            .get(by().label("Preview of Skin_MetallicGloss.png"))
            .rect();
        assert!(window.contains_rect(picture), "at {width}: {picture:?}");
        snapshot(&mut h, &format!("156-lightbox-{width}"));
    }
    h.set_size(egui::vec2(1500.0, 1000.0));
    h.run_steps(4);
    close(&mut h);
    snapshot(&mut h, "156-table");

    // One file for both: no switch, both named. A smaller max size shows at once.
    open(&mut h, &paths[0], "Skin_BaseColor.png");
    assert!(part(&h, "Unity").is_none());
    assert!(h.query_by_label("Unity, Resonite").is_some());
    assert!(h.query_by_label("128 × 128 px").is_some());
    close(&mut h);
    let mut config = saved_config(&h);
    config.textures.output.max_size = 32;
    h.state_mut().state.set_config(config.clone());
    h.run_steps(2);
    open(&mut h, &paths[0], "Skin_BaseColor.png");
    step_until(&mut h, "the new size", |h| {
        h.query_by_label("32 × 32 px").is_some()
    });
    close(&mut h);

    // One platform: its file, no switch.
    config.targets = Targets::new(false, true).unwrap();
    h.state_mut().state.set_config(config);
    h.run_steps(2);
    open(&mut h, &paths[1], "Skin_MetallicGloss.png");
    assert!(part(&h, "Unity").is_none());
    close(&mut h);

    // A file nothing uses is shown as it is.
    click(&mut h, "Show the unused files");
    open(&mut h, &paths[2], "body_2D_View.png");
    assert!(h.query_by_label("128 × 128 px").is_some());
    assert!(h.query_by_label_contains("Made from").is_none());
    close(&mut h);

    let after: Vec<Vec<u8>> = paths.iter().map(|p| std::fs::read(p).unwrap()).collect();
    assert!(before == after, "the inputs are only read");
    assert_eq!(listed(dir.path()), files, "nothing is written next to them");
}

/// Hovering a used map names the file the engine gets, and the files it is made from.
#[test]
fn the_hover_names_the_output_and_its_sources() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, paths) = project(dir.path());
    setup(&mut h, "Textures");
    let label = paths[1].display().to_string();
    let thumb = || by().label(label.as_str()).role(Role::Image);
    step_until(&mut h, "thumbnail loaded", |h| {
        h.query_all(thumb()).next().is_some()
    });
    let at = h.get_all(thumb()).next().unwrap().rect().center();
    h.hover_at(at);
    step_until(&mut h, "hover preview", |h| {
        h.query_by_label("Preview of Skin_PoiyomiPacked.png")
            .is_some()
    });
    h.run_steps(3);
    snapshot(&mut h, "156-hover");
    assert!(
        h.query_by_label("Skin_PoiyomiPacked.png · Unity · 128 × 128 px")
            .is_some()
    );
    assert!(
        h.query_by_label_contains(&format!("Made from:\n{label}"))
            .is_some()
    );

    // Statistics has the same pictures, one engine per column
    h.hover_at(egui::pos2(5.0, 5.0));
    h.set_size(egui::vec2(1500.0, 1600.0));
    h.state_mut().state.tab = ProjectTab::Statistics;
    step_until(&mut h, "the slots' pictures", |h| {
        h.query_all(thumb()).count() >= 2
    });
    h.run_steps(3);
    snapshot(&mut h, "156-statistics");
}
