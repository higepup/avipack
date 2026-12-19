# 113 PhysBone curves and Resonite's per-bone settings
status: done
depends: 110

## goal
Every PhysBone field that takes a curve in VRChat can have one along the chain (0 the root, 1 the end), edited on
the Bones page, written to Unity and read from Unity projects. Resonite has no curves: its chain gets each value
at the chain start, and the Radius curve becomes the per-bone radius modifiers; the Dynamic Bone section gets a
"Per bone" table (radius modifier, collide) for Resonite's per-bone settings.

## scope
- in: config `PhysBoneSettings.curves` (`PbCurves`, `PbCurve` with `keys` and `off`, `CurveKey`),
  `DynamicBoneSettings.bones` (`DynamicBoneBone`: radius modifier, collide); schema
- in: Unity writer: `<field>Curve` with the keys (linear: each key's in / out slope is its neighbouring segment's
  slope); a curve switched off is written empty. Unity reader: the keys (time, value; slopes ignored, lines between)
- in: Resonite: `mapped` multiplies each value by its curve at the chain start; `RadiusModifier` per bone from the
  Radius curve at the bone's depth along the chain (depth / deepest depth below the root), unless `bones` sets it;
  `Collide` from `bones`, else true
- in: UI: a ∿ button after each curve-able field; on, a curve editor under the row (drag points, double-click
  adds, right-click removes, presets Flat / Ramp up / Ramp down / Ease, Remove curve); off keeps the curve; the
  Dynamic Bone section's Per bone table. Mockup: doc/mockups `?tab=bonesCurves`
- out: Unity's curve tangents other than straight lines; the weight-paint preview and Resonite's swing (later)

## done when
- core tests: curve evaluation; the Unity writer writes a curve's keys and slopes, an off curve empty; the reader
  reads them back; Resonite's chain-start values and per-bone radius modifiers from the Radius curve and from
  `bones`
- UI test: the ∿ button adds a curve and opens the editor, a preset changes it, off keeps it; the Per bone table
  sets a bone's modifier
- docs updated; fmt, clippy, workspace tests pass

## spec
- doc/config.md: physbones; doc/mapping.md: physbones; doc/ui.md: built (task 110)
