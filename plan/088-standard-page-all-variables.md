# 088 avatar standard page: every variable, set up or a field to set it up
status: done
depends: 087, 091

## goal
The Avatar Standards tab lists every variable the Resonite avatar standard names. The ones the app knows are set up
already; the ones Resonite fills on equip are an on/off switch; the ones that need a value show the field for it;
proposals sit in a closed box, off by default.

## scope
- in: the full variable list by section (user-assigned, armature, other, proposals) with a status per row
  (written / switched off / needs a value / not written and why)
- in: the writer for the "already known" ones task 087 left out (`Proxy.*`, `Anchor.*`, the collider flags,
  `VisemeAnalyzer*`, `Volume`), the switched ones (`User`, `HasUser`, `Voice`, `EyeData`, `MouthData`, `IsAway`,
  `Renderer.<mesh>.Enabled`, `Visible` + `Renderers`) and the value ones (`Base`, `Base.Variant`,
  `Material.<n>.Away`, `Blendshape.<n>`, menu colour / icon)
- in: config and schema for the new switches and values
- in: types shown in Resonite's type colours (doc/resonite_avatar.md, type colours)
- out: custom spaces (089), reading a system (090); proposals beyond showing them (each its own task when wanted)

## done when
- every variable of the standard shows a row with its status or field (UI test)
- written packages carry the new variables; unset values write nothing; all off is as before (unit tests)
- the new components are checked in Resonite (doc/testing/resonite.md); `Visible` with toggles still working:
  moved to [092](092-standard-live-check.md) (Resonite was not installed where 088 ran)
- `cargo test`, `cargo clippy --all-targets`, `cargo fmt` clean

## spec
- doc/resonite_avatar.md: the standard page and custom spaces; avatar standard
- doc/config.md: Resonite avatar standard
- doc/ui.md: Resonite tabs

## notes (2026-12-18)
- built as doc/resonite_avatar.md, the standard page, describes. `IsAway` is listed as not written (no component
  gives the away state to a field; it needs ProtoFlux), not as a switch
- the component members that come from the wiki are marked **to check** in doc/resonite_package.md; the check in
  Resonite is task 092
