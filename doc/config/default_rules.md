# default rules
Part of the config docs; index: [config.md](../config.md).

what the app guesses before the user edits anything. everything it guesses is shown in the UI and can be changed.

Code: `avipack_core::rules` (`defaults(name, &derived)` -> config, descriptor setup, warnings). Pure Rust on the
derived data, nothing is stored besides the config; warnings in `locales/en/rules.ftl`.

Textures' default rules (bit depth, size and compression, EXR, PSD, packing): [textures.md](textures.md), default rules.

## shape keys
- **visemes**: the 15 VRChat visemes in descriptor order, with the names the VRChat SDK's auto-detect looks for
  (`vrc.v_<code>`): sil `sil`, PP `pp`, FF `ff`, TH `th`, DD `dd`, kk `kk`, CH `ch`, SS `ss`, nn `nn`, RR `rr`,
  aa `aa`, E `e`, I `ih`, O `oh`, U `ou`. A key matches case-insensitively as `vrc.v_<name>`, `v_<name>` or
  `<name>`, where `<name>` is the code or an alias: aa `a` `あ`; E `eh` `え`; I `i` `い`; O `o` `お`;
  U `u` `uu` `う`; sil `silence`. As a last resort, like the SDK's auto-detect, a name that contains
  `v_<code>` (`Mouth_v_aa`). Single consonants (`p`, `k`, ...) are not aliases (too likely to mean something else)
- **face mesh**: visemes and eyelid shapes are only taken from one mesh (the descriptor reads them from one
  renderer): the one with the most distinct viseme / eyelid matches, the first on a tie. Matching keys on other
  meshes stay unassigned
- several keys for one viseme or eyelid: `vrc.v_x` before `v_x` before `x` before a contained `v_x`, then the
  first; the others stay unassigned (info). Fewer than 15 visemes: info with the missing ones; none: info
- **eye keys** (case, `_ . -` and spaces ignored, optional `vrc.` prefix): `blink` / `まばたき` -> blink;
  `blink_left`, `blink_l`, `wink`, `wink_left`, `wink_l`, `ウィンク` -> left; `blink_right`, `blink_r`,
  `wink_right`, `wink_r`, `ウィンク右` -> right; `lowerlid_left/_l`, `lowerlid_right/_r` -> lower lids. A plain
  `wink` is the left eye, as MMD's `ウィンク`
- **face tracking** (Resonite, task 039): a key that is not a viseme, eyelid or toggle and is named after a face
  tracking standard gets the `expression` purpose, on any mesh (several meshes may follow the same expression: a
  tongue on a teeth mesh). Case, `_ . -` and spaces ignored, a last `L` / `R` is `Left` / `Right`. ARKit: `jawOpen`
  `jawForward` `jawLeft` `jawRight` -> `Jaw*`; `mouthSmile*` -> `Smile*`; `mouthFrown*` -> `Frown*`; `mouthDimple*`
  -> `MouthDimple*`; `mouthStretch*` -> `LipStretch*`; `mouthPress*` -> `LipsPress*`; `mouthPucker` -> `Pout`;
  `mouthRollUpper/Lower` -> `LipUnderlayUpper/Lower`; `mouthShrugUpper/Lower` -> `ChinRaiseTop/Bottom`;
  `mouthUpperUp*` -> `LipRaiseUpper*`; `mouthLowerDown*` -> `LipRaiseLower*`; `cheekPuff` -> `CheekPuff`;
  `cheekSquint*` -> `CheekRaise*`; `noseSneer*` -> `NoseWrinkle*`; `tongueOut` -> `TongueOut`. Unified
  Expressions adds: `MouthCornerPull*` -> `Smile*`, `MouthCornerSlant*` -> `Smirk*`, `MouthSad*` -> `Frown*`,
  `MouthRaiserUpper/Lower` -> `ChinRaiseTop/Bottom`, `MouthTightener*` -> `LipTighten*`, `MouthUpper/Lower Left/Right`
  -> `LipMove*`, `LipSuck*` -> `LipUnderlay*`, `LipPucker*` -> `Pout*`, `CheekPuff*`, `CheekSuck*`, `NoseSneer` ->
  `NoseWrinkle`, `TongueUp/Down/Left/Right/Roll`. Eye, brow, `mouthFunnel` and `mouthClose` keys have no Resonite
  expression and stay unassigned (the eyes are the Eye Manager's). Plain names (`Smile`, `Angry`) are not face
  tracking keys. ARKit `eyeBlinkLeft/Right` and Unified Expressions `EyeClosedLeft/Right` are eyelid aliases
  (`blink_left` / `blink_right`). Starting values (rules `shape_keys::expression_match`), tune by testing
- **toggles** (`config::key_toggles`): a key's name is split into words at anything that is not a letter or digit
  and before a capital that follows a small letter or digit (`ShirtOff` -> `Shirt`, `Off`). Whole
  words count, in any case, and only next to another word. A key gets a toggle, one ordinary toggle in `toggles` per
  key, on any mesh (the purpose `toggle`), when
    - its first or last word is "hide" or "show" (task 166: `Hide Collar`, `HideCollar`, `Collar_show`), or
    - its last word is "on", "off" or "toggle" (`Jacket_off`, `Hat On`, `SocksToggle`)

  Values: "hide" or "off": off 1, on 0, starts on; else off 0, on 1, starts off, so the avatar always starts with the
  key at 0 as modelled. Label: the name without these words and the separators next to them, its capitals kept
  (numbered when taken); menu: the key's Blender section. The same naming is used when the user picks Toggle for any
  other key, where the last "on" or "off" anywhere in the name counts for the values (`Off_Jacket`)
    - with both kinds "hide" / "show" decides and both leave the label (`Hide Jacket On`, `Jacket Hide On`: `Jacket`,
      off 1, on 0). The on / off / toggle at the end is taken off first, then "hide" / "show" is looked for as the
      last word, then as the first; it is a name like any other when nothing else is left (`Hide On`: `Hide`)
    - with "hide" and "show" only one counts, the last word before the first, and the other stays in the label
      (`Show/Hide Collar`: "show" on `Hide Collar`)
- **sections** (Blender `-----` separator keys): only used to group the menu, never create toggles on their
  own; separator keys are not listed in the config
- **default value** (task 075): every key can have a `defaultValue` (0 to 1, default 0, left out of the JSON when
  0; added without a format version change, an older file reads as 0): the fixed weight the key has when the avatar
  loads, on both platforms. It is not animated. It goes into `AvatarConfig::baked` under what toggles and sliders
  set, so a toggle or slider built for the platform that drives the key overrides it (the key is driven, not baked)
  and a left-out one's start value wins over it. Resonite: the renderer's start `BlendShapeWeights` element; Unity:
  the prefab's rest weight (`m_BlendShapeWeights`, x 100). A viseme, eyelid or face tracking key is moved at runtime
  by the descriptor / Resonite's drivers on top of it. The default rules never set it
- **bake** (task 086, decided 2026-12-17): `bake: true` on a key (left out of the JSON when off) mixes the key into
  its mesh at its `defaultValue` in the export and leaves the key out of both files (fewer keys, a lighter avatar).
  Only while the key is not used (`AvatarConfig::key_used`): a purpose other than unassigned / ignored, or moved by
  any toggle or cycler action, keeps it a key; the setting stays in the file and applies again once the key is not
  used (`bakes_key`, `baked_keys`). A baked key gets no load weight (`baked`), the Unity writer counts its blend
  shape indices without baked keys, and the re-import check expects the files without them
- everything else: listed in `shapeKeys` as `unassigned`, so the UI shows it. A saved `unassigned` doesn't tell a key
  no rule matched from one the user set back, so a project from before a rule was added keeps it (task 166): the
  rules run only on the first read and on "Reset avatar setup…"

## physbones
- unity project given and it has this avatar: its PhysBones and colliders are taken over as they are, even
  none (the user's existing setup); a chain whose root bone is not in the model is dropped (warning); a chain
  gets the kind its root bone's name suggests while its values are that kind's preset, else `custom` (settings
  unchanged; task 110). Every PhysBone field is read (integration, limits, filters, grab and pose, options)
- otherwise: chains guessed from bone names. The name is split into words (non-alphanumerics, camelCase,
  letters/digits); a bone is of a kind when a word matches (CJK: anywhere in the name):
    - hair: `hair(s)`, `ahoge`, `bang(s)`, `fringe`, `ponytail`, `twintail(s)`, `braid(s)`, `pigtail(s)`, `髪`
    - tail: `tail(s)`, `尻尾`, `しっぽ`, `シッポ`
    - ear: `ear(s)`, `kemomimi`, `耳` (`earring` is no ear)
    - skirt: `skirt(s)`, `スカート`
    - breast: `breast(s)`, `boob(s)`, `bust`, `oppai`, `乳`

  A bone an additional model added whose own name is of no kind takes the kind its file's name has (task 055:
  `Wolftail.01` from `Wolf-tail.fbx` is a tail; a glued `wolftail` is one word and no tail by itself).

  A bone of a kind that is not inside an earlier chain and not mapped to a Unity human bone is a chain root; the
  chain is the root and everything below it. No colliders are guessed. A root without children (a single
  breast bone) needs an endpoint in the PhysBone (task 019). Presets (Simplified values; radius in metres;
  starting values, tune by testing):

  | kind | pull | spring | stiffness | gravity | radius | grabbing |
  | --- | --- | --- | --- | --- | --- | --- |
  | hair | 0.2 | 0.2 | 0.2 | 0.1 | 0.02 | yes |
  | tail | 0.3 | 0.4 | 0.1 | 0.1 | 0.03 | yes |
  | ear | 0.4 | 0.3 | 0.4 | 0 | 0.02 | yes |
  | skirt | 0.15 | 0.1 | 0.2 | 0.25 | 0.03 | no |
  | breast | 0.3 | 0.6 | 0.2 | 0.05 | 0 | no |

  Max stretch 0, no self collision.
- neither: no physbones (info)
- the user can edit, add and remove chains in the UI
