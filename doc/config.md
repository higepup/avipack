- blendshape purposes
- decimation
- clones
- variants, overrides
- physbone/dynamicbone setup
- texture assignment overrides
- texture output settings
- excluded meshes

the JSON schema is dev work, adjusted later by hand.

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
