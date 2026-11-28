- blendshape purposes
- decimation
- clones
- variants, overrides
- physbone/dynamicbone setup
- texture assignment overrides
- texture output settings
- excluded meshes

the JSON schema is dev work, adjusted later by hand.

# data model
Types in `avipack-core`: `config` (`avatar.json`, the user's decisions) and `derived` (`derived.json`, what was read from the inputs). The JSON schemas in `schema/` are generated from the types; a test fails when they are out of date (`UPDATE_SCHEMA=1 cargo test -p avipack-core --test model` rewrites them).

Choices made where the docs left things open (change freely, the schema follows the types):
- both files carry `formatVersion` (now 1); a file from a newer app is refused, older versions get migrated in `versioned.rs` once a version 2 exists
- JSON keys are camelCase; enums with data are tagged with `"type"`
- every config field has a default, so a hand-edited `avatar.json` may leave fields out; unknown config fields are an error (typos are not ignored). `derived.json` ignores unknown fields and unknown enum values (`renderMethod` -> `unknown`)
- meshes, materials, shape keys and bones are referenced by name; maps keyed by name use JSON objects (sorted)
- shape key purposes (`shapeKeys`): unassigned, ignored, viseme, eyelid, toggle, slider. A toggle or slider on a single key is set right on the key (what the default rules produce); toggles with several targets, mesh on/off or material swaps are in `toggles`, each with `actions`. Toggles with the same `exclusiveGroup` exclude each other
- the slider's Resonite step (`resoniteStep`, default 0.1) is stored per slider
- `uvDiscard` on a shape key toggle / action: also hide the moved faces with Poiyomi UV tile discard (Unity only)
- decimation is a share of triangles kept (`ratio`, 0-1); clones are extra meshes with their own optional decimation, off in the base avatar
- the base avatar is not a variant; a variant only lists overrides: meshes shown/hidden, toggle start states, and whether it is built for Unity and/or Resonite
- physbones: chains (root bone, ignored bones, kind, origin, PhysBone values) and named colliders the chains refer to
- texture overrides per material: a texture set, single maps by role, or no textures. Output: Unity max size for all (2048) and per output file, and whether to write the loose files
- Resonite shader: one for all materials plus per-material overrides
- derived warnings hold a Fluent key, its arguments and the thing they are about, never display text
- derived texture assignments record how they were matched and a confidence (0-1) for the UI

# default rules
what the app guesses before the user edits anything. everything it guesses is shown in the UI and can be changed.

## shape keys
- **visemes**: the 15 VRChat visemes (sil, PP, FF, TH, DD, kk, CH, SS, nn, RR, aa, E, I, O, U), matched case-insensitively on `vrc.v_<name>`, `v_<name>` and `<name>` (also common aliases like `a`/`aa`, `oh`/`O`, `ou`/`U`, `ih`/`I`, `ch`/`CH`). Check the list against the VRChat docs and the SDK's own auto-detect when implementing.
- **eye keys**: `vrc.blink_left/right`, `vrc.lowerlid_left/right`, `blink`, `wink`: set as the descriptor's eyelid shapes
- **toggles**: only shape keys whose name ends in `_off`, `_on` or `_toggle` (case-insensitive), one toggle per shape key. `_on` keys default off-state 0 and on-state 1, `_off` keys the reverse; `_toggle` like `_on`
- **sections** (Blender `-----` separator keys): only used to group the menu, never create toggles on their own
- everything else: unassigned, listed in the UI

## physbones
- unity project given and it has this avatar: its PhysBones are taken over (and converted for resonite, see mapping.md)
- otherwise: chains guessed from bone names (hair, tail, ear, skirt, breast, ...), each with a preset of settings for that kind
- neither: no physbones
- the user can edit, add and remove chains in the UI

## textures
- **bit depth**: PNG, same bit depth as the source channel, capped at 16-bit (8-bit sources stay 8-bit, so packages don't grow for nothing)
- **unity max size**: 2048 by default, per texture or for all; compressed (Unity default)
- **EXR / HDR**: clamped to 0-1 and written as 16-bit PNG (colour maps converted to sRGB); a warning in the UI when values above 1 were clipped (mostly emission)
- **PSD**: the flattened composite image, layers are not read
