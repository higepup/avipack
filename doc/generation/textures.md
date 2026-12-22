# Textures: gathering and repacking
Part of the generation docs ([index](../generation.md)): texture ingest and grouping into sets, height maps, roles, assignment inputs, repacking per target shader.

## image gathering
- substance painter files
    - export images from it without any changes
    - determine what material slots they should be assigned to in the target platforms based on the data from blender, or substance textureset-mesh names, or guessing
- texture files
    - determine which material they should be assigned to based on name, if you cant assign it, this needs to be recorded so ui can show it
    - ingest (`avipack_core::textures::ingest`, task 011): files or folders (recursive), PNG, JPG, TGA, TIFF, EXR, PSD (own reader: flattened composite, gray/RGB, 8/16/32-bit, raw or RLE; a 4th RGB channel is read as alpha; PSB, CMYK, Lab, indexed refused)
        - role from the file-name suffix: the last 1-3 words (split at `_ - . space`), joined and lowercased, looked up in a table (`_BaseColor`, `_Base_Color`, `_Albedo`, `_D`, `_N`, `_Normal_DX`, `_MetallicSmoothness`, `_AO`, ...); trailing numbers and sizes (`1001`, `2k`) are skipped
        - files with a role are grouped into a texture set by the rest of the name, case-insensitively (the folder name when the file name is only a suffix, `Eyes/Normal.png`); a second map of a role already in the set, and files with no known role, stay loose files with a warning. Loose files are not sets: the Textures editor offers each one as "Single files" in a material's source dropdown and texture menus, and picking one adds it as a single map (doc/ui/textures.md, task 042)
        - colour space: EXR always linear; base colour, emission and unknown files sRGB; everything else linear
        - single-colour maps (alpha included) get an info warning (`warn-texture-empty`) and their colour is recorded (`TextureImage::flat_color`). They are still assigned and used as that colour (task 104), unless the colour changes nothing for the map's role (`TextureImage::usable`): a flat normal map (128, 128, 255), a black emission map and a white occlusion map are left out. Decided 2026-12-19: a single colour is a real value (a plain near-black suit's base colour, a full-on or full-off mask, Painter's constant metallic or smoothness); dropping it lost it on the avatar. Files read before the colour was recorded count as used until read again; EXR values above 1 get a warning
        - in folders, hidden files, `Thumbs.db`, `desktop.ini` and Unity `.meta` files are skipped silently; any other non-image file gets an info warning (a warning when given directly)
- height maps are left out of the whole pipeline for now (decided 2026-12-12: the detail is nearly always in the
  normal map already, and a Painter export has a height map for every set, so it turned Poiyomi's parallax on for
  materials nobody wanted it on; to be researched before it comes back). A file named like one (`_Height`,
  `_HeightMap`, `_Displacement`, `_Disp`, `_Bump`) is not read and gets no warning; Painter's height channel is not exported
  on its own (its `Normal_OpenGL` holds it); no shader gets a height map or parallax, in Unity or Resonite.
  `TextureRole::Height` stays only to recognize them; `textures::drop_height_maps` and `AvatarConfig::from_json`
  take them out of older projects when they load
- assignment (`avipack_core::textures::assign`, task 012), pure Rust on the derived data, last step of derive:
    - raw Painter channels (`Channel_userN`, no role): role from the channel's user label (`Outline Mask`, `Glow`, read like a file-name suffix), else from the file name of a project-preset output map that holds only that channel (`L`, `RGB`, `RGBA`; a channel packed with others into one file says nothing). Only opacity, metallic, roughness, smoothness, emission, occlusion, outline mask and shadow ramp mask (one that names height is dropped, see height maps); an unknown mask stays unknown (`warn-texture-channel-unknown`), a role the set already has is not used (`warn-texture-channel-duplicate`, info). Not from the Unity project yet
    - per material of the model, in this order: the user's override (config, confidence 1); the Unity project's material (the model's material remap, else the renderer slot of the mesh holding it, else a project material of the same name): its texture properties (`_MainTex`, `_BumpMap`, `_EmissionMap`, `_OcclusionMap`, `_MetallicGlossMap`, `_AlphaMask`, `_OutlineMask`, `_ShadowRampMask`) are found among the inputs by file stem (case ignored), confidence 1, the set holding the base colour (else most of them) fills the roles the Unity material leaves empty; else texture set names
    - name match, against the material name, the Unity material's name (x0.9) and the name of a mesh whose only material it is (x0.8): same name 1, same apart from case 0.95, same key 0.85 (words split at separators, camelCase and letter/digit changes, lowercased, `M_` `Mat_` `T_` `Tex_` prefixes and `_mat` `_mtl` `_tex` `_texture(s)` `_set` suffixes dropped), same key apart from trailing numbers 0.7 (`Body.001` / `Body`; also `Outfit_1` / `Outfit_2`, so an exact number wins), one key a run of the other's words 0.6 (`Avatar_Body` / `Body`, the shorter at least 3 letters); below 0.45 no match. Ties: the set with more maps, then input order, confidence x0.75 and `warn-assign-ambiguous` (info). One set may feed several materials
    - loose files with a role (name without the role suffix, else the folder name) fill roles still empty, for the material(s) they match best
    - word matching (task 046, `name_words`, `word_score`), the fallback for a material that still has no textures and no override of the user: names are split into words like the name key (spaces, `_ - . ( ) [ ]` and anything else not a letter or digit, camelCase and letter/digit changes, lowercased), the image extension dropped, then words naming a texture slot (every file-name suffix of ingest plus `base` `ambient` `map` `gl` `dx` `main` `shadow` `ramp` ...; the slot comes from the suffix, not from here), the `mat` / `tex` / `set` words, numbers, single ASCII letters and repeats dropped: `Baggy_jeans_-_Black_-_Dragon.png` -> `baggy jeans black dragon`
        - a word counts 1 when the same, 0.6 when one starts with the other and the shorter has 3+ letters (`jean` / `jeans`); score = 0.75 x share of the material's words found + 0.25 x share of the candidate's words found (`Jeans` / that file 0.81, `baggy_jeans_mat` 0.875), times the alias factor (Unity name x0.9, mesh name x0.8); below 0.4 no match
        - candidates: texture sets and loose files (a file without a role is taken as the base colour) that no other match uses, so a word match never takes textures from a name or Unity match or from a file the user gave another material (right-click, source dropdown); a material set to Chosen with "As found" keeps its word match; one candidate may feed several word-matched materials. Ties: more maps, then input order (sets first), confidence x0.75 and `warn-assign-ambiguous`
        - `matchedBy: wordMatch`, confidence 0.2 + 0.2 x score (always below every name match), a `warn-assign-word-match` info note; the UI shows it as "only some words match, check this" (warning tone) with its own hint
    - only maps with content are used, the first of each role in a set
    - warnings (`locales/en/assign.ftl`): a material without textures `warn-assign-material-no-textures` (info when no texture was given at all); a set nothing uses `warn-assign-set-unused`; a map of a used set or a loose file nothing uses `warn-assign-map-unused` (info) / `warn-assign-file-unused`, unless ingest or Painter already warned about that file; overrides naming a material, set or file that is gone `warn-assign-override-unknown-*`
    - `derived.json` keeps the automatic result (no overrides); the UI and the generation call `assign::apply(derived, &config.textures)`, which replaces `assignments` and every `warn-assign-*` warning

## texture repacking
Code: `avipack_core::textures::repack` (`plan`, `run`; pixel rules in `repack/pixels.rs`), task 013. Pure Rust on
`image`, run off the UI thread by the caller, cancellable between files (`cancel` flag), files made in parallel.
- input: the assignment with the user's overrides (`assign::assign(derived, &config.textures)`, run by `plan`),
  i.e. per material role -> image path of loose files and Painter export maps (raw `userN` channels with the role
  the assignment step gave them). Inputs are only read
- per material and target shader: Unity gets Poiyomi Toon (Quest variants reuse its files for VRChat's Toon
  Standard, unity_formats.md, Quest materials: no extra files), Resonite the material's shader (`resonite.materialShaders`,
  else `resonite.shader`). A platform that is not a target (`config.targets`) gets no slots and no files
- output: PNG files in `<project cache>/textures/` (`repack::cache_dir`), emptied at the start of each run, named
  `<material>_<layout>.png` (file-system safe, unique; these are the names `unityMaxSizePerTexture` keys on).
  The same layout from the same source maps is one file, shared by every material and shader using it (Poiyomi's
  `_MainTex` and Xiexe's `MainTexture` are one file). The result lists every file (size, channels, bit depth,
  alpha use) and per material / shader the slots and their file; 017 / 018 / 023 read it. A file's layout and alpha use also pick its compression on each platform (task
  129, `textures::size::TextureUse::of`; the role table in doc/config/textures.md, textures)
- slots and layouts (Poiyomi Toon 10.0.31 property names, checked in its `Poiyomi Toon.shader`; Resonite fields from
  mapping.md):

  | Slot | Poiyomi Toon | XiexeToon | PBS Metallic | PBS Specular | Layout |
  | --- | --- | --- | --- | --- | --- |
  | base colour | `_MainTex` | `MainTexture` | `AlbedoTexture` | `AlbedoTexture` | RGB base colour (sRGB), A opacity: the opacity map, else the base colour's alpha when used, else no alpha channel. PBS Specular with a metallic map: base colour x (1 - metallic) in linear space (`BaseColorSpecular`) |
  | normal | `_BumpMap` | `NormalMap` | `NormalMap` | `NormalMap` | RGB, OpenGL (Y+); DirectX maps get G = 1 - G |
  | metallic | `_MochieMetallicMaps` | `MetallicGlossMap` | `MetallicMap` | `SpecularMap` | Poiyomi: R metallic, G smoothness, B reflection mask 1, A specular mask 1 (the shader's packer order, default channels R / G); Xiexe and PBS Metallic: R metallic, G 0, B 0, A smoothness; PBS Specular: RGB specular colour (sRGB) = lerp(0.04, base colour, metallic) in linear space (Unity's dielectric value), A smoothness |
  | emission | `_EmissionMap` | `EmissionMap` | `EmissiveMap` | `EmissiveMap` | RGB (sRGB) |
  | occlusion | `_LightingAOMaps` (R) | `OcclusionMap` | `OcclusionMap` | `OcclusionMap` | gray |
  | outline mask | `_OutlineMask` (R) | `OutlineMask` | - | - | gray |
  | shadow ramp mask | - | `ShadowRampMask` | - | - | gray |

  A map the shader has no slot for is not used there (`warn-repack-no-slot`, info). Poiyomi's alpha is in
  `_MainTex`, so its `_AlphaMask` is not used; its Reflections & Specular, emission and outline sections
  are turned on by the material writer (018) when the slot is filled
- metallic: the metallic map, else R of a metallic/smoothness map, else 0. Smoothness: the smoothness map, else
  1 - roughness (Painter's roughness is perceptual, as Unity's smoothness is 1 - perceptual roughness), else A of a
  metallic/smoothness map (1 when it has no alpha), else 0.5 (info `warn-repack-smoothness-default`, once per
  material)
- channels: a single-value role (metallic, roughness, masks, AO, opacity) reads the first channel (gray, or R
  of an RGB file). Colour channels (base colour, emission) of a linear source (EXR) are encoded to sRGB; data
  channels are never converted. EXR values are clamped to 0-1; ingest already warns (`warn-texture-values-clipped`)
- bit depth: the deepest source of the file, at most 16 (EXR / float -> 16), at least 8; 8-bit sources stay 8-bit
  and come out bit-exact. Constant channels (Poiyomi's B / A, a default smoothness) don't count
- size: the largest source of the file, scaled down to the file's max size; a file made only of single-colour maps
  is written at 4 x 4 (`size::FLAT_SIZE`, task 104: the colour, at almost no memory; the size table shows the source
  size read and 4 x 4 written) (task 080, doc/config/textures.md, textures: the
  longer side at most that, aspect kept, never enlarged; `textures::size::fit`) for every target; a smaller source
  packed with it is scaled up to that size (bilinear, info `warn-repack-resized`, only when a source is really
  enlarged). Unity also imports the file at its max size (017)
- a source that can't be read is left out of its file (`warn-repack-unreadable`); a file with no readable source is
  not written and its slots stay empty. A file that can't be written stops the run (`RepackError::Write`)
- Resonite normal maps: OpenGL (Y+, green up) like Unity. Resonite renders with Unity's shaders (Xiexe is a Unity
  shader, PBS the Unity Standard shader) and its reference package marks the normal map only with `IsNormalMap`
  (doc/resonite_package.md); not yet checked in Resonite (023 / 029). Its data maps (metallic, occlusion, masks)
  should be linear (`StaticTexture2D` colour profile, 023)
- previews (task 156): `repack::preview` makes one planned file in memory for the UI's thumbnails, with the code `run`
  writes it with (`pixels::compose`), so the two can't differ. Made smaller, the sources are scaled straight to the
  preview's size and packed there: cheaper than packing at the full size, the same up to rounding (PBS Specular's
  tinted colours, mixed in linear space, slightly more). `SourceCache` shares decoded sources between files and sizes
  (256 MB at most, let go when nothing waits). GPU compression is not simulated
- tests (`textures/repack/tests.rs`): per layout known input pixels -> expected output pixels (Poiyomi, XiexeToon,
  PBS Metallic, PBS Specular), DirectX normals, roughness, 16-bit and EXR, scaling, overrides, targets, cancel
