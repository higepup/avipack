# 092 avatar standard and custom spaces: check the variables in Resonite
status: todo
depends: 088, 089, 029, 094

## goal
The avatar standard's variables (tasks 087, 088) work in Resonite: every component loads with the members the app
writes, the variables hold what they name, and toggles still work with the meshes under `Renderers`.

## scope
- in: the **to check** rows of doc/resonite_package.md (types outside the reference) read with
  `avipack-probe-types.ts`; fix the writer where Resonite's members differ
- in: a package with every variable on (`config_with_every_variable` in `tests/resonite_avatar.rs` as the model):
  worn, `Avatar/User`, `HasUser`, `Voice`, `EyeData`, `MouthData` are filled; `Volume` moves with the voice; the
  lip sync follows `VisemeAnalyzer.Strength`; `Visible` hides the meshes and every toggle still works; the material
  drivers and the away look (doc/resonite_avatar.md, avatar standard)
- in: custom spaces (089): a system worn on the avatar finds a custom slot variable (a new slot under a bone) and a
  value variable; the new slot's rotation shows the angles typed (Euler order, doc/resonite_avatar.md, custom spaces)
- in: the proposals set up in task 094: `Booper` on a new slot (under a bone and under the head proxy) and
  `MenuToggles` on a slot; `Color.*` hold the colour typed. A new slot placed in the preview (Avatar Standards,
  Place in preview) sits where the preview showed it, turned as shown, in Resonite: under the root, a bone and a
  hand proxy (the preview turns a proxy's slot approximately, doc/ui/resonite_pages.md, task 094)
- out: `IsAway` (needs ProtoFlux)

## done when
- the results are in doc/testing/resonite.md and the **to check** marks of the standard are answered in the docs
- what Resonite does differently is fixed in the writer, with its test
- `cargo test`, `cargo clippy --all-targets`, `cargo fmt` clean

## spec
- doc/resonite_avatar.md: avatar standard; the standard page
- doc/resonite_package.md: types outside the reference
- doc/testing/resonite.md
