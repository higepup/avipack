//! Task 143: the Avatar Standards page as nested parts: "All", its sections and their contexts, each with a checkbox
//! in its title line.

use super::*;
use egui::accesskit::Toggled;

fn toggled(h: &Harness<'_, AvipackApp>, label: &str) -> (Option<Toggled>, bool) {
    let node = h.get(by().label(label).role(Role::CheckBox));
    let node = node.accesskit_node();
    (node.toggled(), !node.is_disabled())
}

fn shown(h: &Harness<'_, AvipackApp>, label: &str) -> usize {
    h.query_all_by_label(label).count()
}

#[test]
fn standard_parts_fold_and_switch_together() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = derived_project(dir.path(), &[]);
    h.set_size(egui::vec2(1500.0, 1000.0));
    read_inputs(&mut h);
    setup(&mut h, "Avatar Standards");
    snapshot(&mut h, "standard-parts-1-first");
    let standard = |h: &Harness<'_, AvipackApp>| saved_config(h).resonite.standard;
    let bones = avipack_core::resonite::standard::Found::of(
        &saved_config(&h),
        h.state()
            .state
            .project
            .as_ref()
            .unwrap()
            .derived
            .as_ref()
            .unwrap(),
    )
    .bones;
    let first = format!("Bone.{}", bones[0]);
    let count = match bones.len() {
        1 => "1 variable".to_owned(),
        n => format!("{n} variables"),
    };

    // a fresh project has nothing to fix: values that are not set are optional and give no mark
    let marks = |h: &Harness<'_, AvipackApp>| {
        [
            "Not a #rrggbb colour",
            "The new slot it goes on needs a name",
            "The slot it points at is not in the package",
            "The away material is not in the package",
        ]
        .map(|t| shown(h, t))
    };
    assert_eq!(marks(&h), [0; 4]);

    // the count shows while a part is closed, its list while it is open; the title opens it like the triangle
    let counts = shown(&h, &count);
    assert!(counts > 0, "{count} on the closed Bones");
    assert_eq!(shown(&h, &first), 0);
    h.get(by().label("Bones").role(Role::Label)).click();
    h.run_steps(2);
    assert!(shown(&h, &first) > 0);
    assert_eq!(shown(&h, &count), counts - 1);
    assert_eq!(
        h.query_all(by().label("Bones").role(Role::Button))
            .last() // after the setup list's
            .unwrap()
            .accesskit_node()
            .data()
            .is_expanded(),
        Some(true)
    );
    snapshot(&mut h, "standard-parts-2-bones-open");

    // a section's checkbox: on, mixed once one of its parts is off, then all on, all off
    let armature = "Write all of Armature";
    assert_eq!(toggled(&h, armature), (Some(Toggled::True), true));
    checkbox_nth(&mut h, "Write Proxies", 0);
    assert_eq!(toggled(&h, armature), (Some(Toggled::Mixed), true));
    assert!(!standard(&h).proxies && standard(&h).bones);
    snapshot(&mut h, "standard-parts-3-mixed");
    checkbox_nth(&mut h, armature, 0);
    assert_eq!(toggled(&h, armature), (Some(Toggled::True), true));
    assert!(standard(&h).proxies);
    checkbox_nth(&mut h, armature, 0);
    assert_eq!(toggled(&h, armature), (Some(Toggled::False), true));
    let s = standard(&h);
    assert!(!(s.bones || s.body_nodes || s.proxies || s.anchors || s.colliders));
    assert!(s.materials, "the other sections stay");

    // All off: greyed, nothing chosen below is lost, and the parts still open and close
    checkbox_nth(&mut h, "Write Bones", 0);
    let before = standard(&h);
    checkbox_nth(&mut h, "Write All", 0);
    assert_eq!(toggled(&h, armature), (Some(Toggled::Mixed), false));
    assert_eq!(toggled(&h, "Write Bones"), (Some(Toggled::True), false));
    open_part(&mut h, "Bones");
    assert_eq!(shown(&h, &first), 0);
    snapshot(&mut h, "standard-parts-4-all-off");
    assert!(!standard(&h).enabled);
    checkbox_nth(&mut h, "Write All", 0);
    assert_eq!(standard(&h), before);

    // something entered that can't be used gives one: on its row, and on the part once that is closed
    open_part(&mut h, "Proposals");
    assert!(shown(&h, "Needs a value") > 0);
    assert_eq!(marks(&h), [0; 4]);
    type_into(&mut h, "Color.Primary value", "#12");
    assert_eq!(marks(&h), [1, 0, 0, 0]);
    snapshot(&mut h, "standard-parts-6-bad-colour");
    open_part(&mut h, "Proposals");
    assert_eq!(marks(&h), [1, 0, 0, 0]);
    checkbox_nth(&mut h, "Write Proposals", 0);
    assert_eq!(marks(&h), [0; 4], "nothing to fix while it is off");

    // the triangle works from the keyboard
    h.get(by().label("All").role(Role::Button)).focus();
    h.run_steps(1);
    h.key_press(egui::Key::Space);
    h.run_steps(2);
    assert_eq!(shown(&h, "Armature"), 0);
    snapshot(&mut h, "standard-parts-5-all-closed");
}
