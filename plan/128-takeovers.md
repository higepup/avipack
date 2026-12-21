# 128 takeovers: a toggle that takes over others while it is on
status: done
depends: 078, 057, 097

## goal
A third kind next to toggles and cyclers: a **takeover** has its own actions that apply only while it is on; they
win over the targets' own state. When it goes off, every target shows its own state again (what it was, not reset).
Example: "Bikini" shows the bikini mesh, sets "Chubby tummy" to 100 and forces the toggles of the group "clothes"
off; turning it off brings back the clothes that were on and the tummy slider's own value. Asked for by the user
(2026-12-21; "takeover", like a mixing desk's solo but customizable).

## behaviour (decided with the user; defaults where noted)
- **targets**, each with what it does while the takeover is on:
  - a group of toggles (by their exclusive group name): forced off, or on
  - one toggle, as a whole: forced off, or on
  - a mesh: shown or hidden; a shape key: a value; a material slot: a material (the actions toggles and cyclers
    already have)
- **wins over** normal toggles, sliders and cyclers on the same field while on; their own state is never written
- **several takeovers on one target** (default): a fixed order, the takeover higher in the takeovers' order wins;
  not "last turned on" (needs extra machinery on both platforms, harder to predict)
- **a taken-over toggle flipped while the takeover is on** (default): its own state changes and is remembered, but
  it stays forced until the takeover ends
- **the menu** shows each toggle's own state (a forced toggle may show on); greyed while forced where the platform
  allows (check)
- a takeover has a start state like a toggle; variants and platform exclusion as for toggles (left out of a platform:
  baked like a left-out toggle's start state)

## scope
- in: config: a toggle kind `takeover` with `takes` (the targets above) and its place in a takeovers order;
  old projects read unchanged; schema
- in: toggles page: the kind (icon, task 097 style; grey details as task 099/102), the target editor (the action
  editor plus group and whole-toggle targets), the order (drag in the tree or an order list), the toggle preview
  (task 103) showing the takeover's result
- in: Resonite writer: each target field picks between its own driven value and the takeovers' values (a
  multiplexer or conditional driver per field, indexed by the highest active takeover); this extends the
  one-driver-per-field rule (mapping.md cyclers, claims): the field's driver stays one, the takeover layer sits in
  front of it. Write the decided form into doc/mapping.md (new section "takeovers") and check it in Resonite
- in: Unity writer: one FX layer per takeover after the toggles' and sliders' layers (layer order = takeover order),
  writing its targets while on and nothing while off (check with VRCFury how to place such a layer: a VRCFury
  "Full Controller" or a toggle feature with the right layer order); saved parameters untouched. Write the form into
  doc/mapping.md and doc/unity_formats.md
- in: `resonite::expected` follows the writer (the live comparison sees takeovers; no sync module for them yet)
- out: "last on wins"; a takeover resetting targets to their defaults (that is a reset action, not a takeover);
  ResoniteLink sync of takeovers (a later module)

## done when
- core tests: config round trip and old configs; Resonite: a target driven by a toggle and a takeover gives the
  toggle's value while the takeover is off and the takeover's while on; two takeovers on one target follow the
  order; the toggle's own variable is never driven by the takeover; Unity: the layer order and the written states
- UI tests: making a takeover, adding each target kind, ordering, the preview
- checked once in Resonite and in Unity (doc/testing/: how), or the steps written when that can't be done
- docs updated; schema regenerated; fmt, clippy, workspace tests pass

## outcome
Built as specified (doc/mapping.md, takeovers; doc/unity_formats.md, takeovers; doc/ui/toggle_editor.md, takeovers). Resonite:
the semantics are tested offline by running the drivers over the package; the in-world check is written down
(doc/testing/resonite.md, takeovers), not done. Unity: the import check with `--build` ran (layer order, Write
Defaults off, the optimizer leaving the takeover alone, the clip's paths resolved); pressing it in VRChat is not
done (doc/testing/unity.md, takeovers).

## spec
- [mapping.md](../doc/mapping.md) toggles, cyclers, (new) takeovers; [config.md](../doc/config.md) toggles;
  [ui.md](../doc/ui.md) toggles page; [unity_formats.md](../doc/unity_formats.md) VRCFury
