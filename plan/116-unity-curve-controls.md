# 116 PhysBone curves: Unity's key and tangent controls
status: done
depends: 113

## goal
The PhysBone curve editor works like Unity's curve editor: keys are picked and moved, have tangent modes (Clamped
Auto, Auto, Free Smooth, Flat, Broken, and per side Free / Linear / Constant) set from a right-click menu, and Free
tangents are dragged by their handles. The curves are written to and read from Unity with their slopes and tangent
modes, and Resonite takes the smooth curve's values. "Remove curve" goes: the ∿ switch already turns a curve off and
keeps it.

## scope
- in: config `CurveKey` gains `inSlope`, `outSlope`, `left`, `right` (`TangentMode`: linear (default), clampedAuto,
  auto, free, constant), `broken`, each left out while default so older files read and write as before; schema.
  `PbCurve::modes` / `slopes`, `eval` as Hermite between keys (straight lines for Linear, a step for Constant)
- in: Unity writer: each key's effective slopes (`Infinity` for Constant) and `tangentMode` (broken bit, left and
  right modes in Unity's numbers); reader: the slopes and modes back (tangentMode 0 straight keys as Linear)
- in: UI: click picks a key, drag a key or a picked key's tangent handles; right-click on a key: Delete key, Edit
  key… (time and value fields), Clamped Auto, Auto, Free Smooth, Flat, Broken, Left / Right / Both tangents ▸
  Free / Linear / Constant; right-click on empty space: Add key; new keys Clamped Auto; Ease preset smooth; no
  "Remove curve"
- out: weighted tangents (Unity's `weightedMode`, weight handles), several keys picked at once, zoom, values
  outside 0 to 1

## done when
- core tests: slopes per mode, Hermite eval, Constant step, Clamped Auto does not overshoot, old JSON unchanged;
  the Unity writer's `tangentMode` and slopes (Infinity, 136, 69); the reader's modes and a write / read round trip
- UI test: Add key from the empty-space menu (Clamped Auto), a key set to Both tangents ▸ Constant, Free Smooth,
  Delete key; "Remove curve" is gone
- docs updated; fmt, clippy, workspace tests pass

## spec
- doc/ui.md: built (task 116); doc/unity_formats.md: PhysBone; doc/config.md: physbones (curves)
