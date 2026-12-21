# Generation step, performance rank, avatar setup
Part of the generation docs ([index](../generation.md)): the generation step, the VRChat performance rank estimate, the avatar setup outside the config.

## generation (task 026)
Code: `avipack_core::generate` (`outputs`, `run`); the UI runs it as a job (`crates/app/src/generate.rs`).
- `outputs(derived, config)`: the files a run writes, relative to the output folder, before running it: the
  `.unitypackage` (Unity on), one `.resonitepackage` per `resonite::plan` entry (Resonite on), and with
  `textures.output.writeLooseFiles` the export's model files (`<avatar>.fbx` / `.glb`) and the repacking plan's PNGs
  in `Textures/`
- `run`: Blender (settings, else auto-detect), the export (006-008) into the cache, repacking (013) with the user's
  texture overrides, then the Unity package (FBX with its `.meta`: rig, rest pose, name table; Poiyomi materials and
  textures; Base and variant prefabs, 016-019; GUIDs from the Unity project win), the Resonite packages (022/023),
  the loose files. Only the targets that are on. Every file through a temp file and a rename; existing files only
  with `replace`. Cancel between steps (a running Blender is killed, repacking and the Resonite writer stop between
  files). The run's cache files are removed at the end (storage.md)
- the result has every written file with its size, the warnings of the export, repacking and writers (each once),
  and the triangle counts: `decimation` and `exportedMeshes` (every exported mesh and copy, vertices and triangles
  after modifiers and decimation) are saved into `derived.json`, so the performance rank uses the exported counts
  and Statistics shows them against the model's
- test: `crates/core/tests/generate.rs` (the test humanoid with textures: every planned file and nothing else,
  the package contents, decimation, the cache cleaned, the inputs untouched, the refusal to replace, Unity only)

## performance rank
Code: `avipack_core::performance` (`estimate`, `unity_meshes`), task 020. Pure Rust on the derived data, the config
and the texture repacking plan (`repack::plan`), recomputed when shown, never stored. VRChat PC, and mobile for a
Quest variant (task 032, below).
- limits: VRChat's "Performance Ranks" page, creators.vrchat.com/avatars/avatar-performance-ranking-system ("Last
  updated on Oct 21, 2026", read 2026-11-29), PC table, shipped in `Stat::limits`. A value above a rank's limit
  moves to the next rank, above Poor is Very Poor; the overall rank is the worst stat's, and the stats with that rank
  are the ones that "set" it (none when Excellent). When VRChat changes the table, update `Stat::limits` and the
  date here
- what counts: every object of the Unity prefab, **disabled ones included** (the page: all GameObjects and
  components, also disabled ones, count). So the base avatar counts every mesh copy (they are in the base prefab,
  off), a variant only the copies it keeps. Removals of the variant and of left-out toggles (`removed_for`) are gone
- stats: triangles (the export's count per mesh / copy from `derived.decimation` when its ratio is the config's,
  else triangles x ratio: an estimate), skinned meshes (every mesh when there is an armature; without one, the
  meshes with shape keys), basic meshes (the rest), material slots (non-empty slots, the FBX keeps no empty ones),
  PhysBone components (chains on a bone of the model), PhysBone transforms (root and everything below it, ignored
  bones and their children left out), PhysBone colliders (config colliders on a bone of the model; 019 writes one
  component each), collision checks (per chain: (transforms - 1) x its colliders; the root does not move),
  animators (1: the model's root Animator; VRCFury adds none), bones (every bone of the armature, as Unity's skinned
  renderers list them), texture memory. Everything else in VRChat's table (lights, particles, cloth, contacts,
  constraints, audio, raycasts, ...) is 0 in the app's output. Bounds are not estimated (they never block an avatar)
- texture memory: the files of the Poiyomi slots of the materials on the prefab's renderers (a slot a left-out toggle
  swaps at start counts the swapped material), each file once, as Unity imports it (`.meta`, 017): the size it is
  written at (the largest source map's, scaled down to the file's max size), each side to the nearest power of two
  (`nPOTScale` ToNearest), scaled to the max size, full mip chain; at the bits a pixel of the file's concrete Unity
  format (task 129, `textures::size::unity_format`, doc/config/textures.md, textures): DXT1 / BC4 4 (8 bytes per 4 x 4
  block), DXT5 / BC5 / BC7 8 (16 bytes a block), RGBA32 32 (4 bytes a pixel; an estimate, not checked against the
  SDK); crunched counts as its uncrunched format (the GPU memory is the same). The role and alpha come from the
  plan (`performance::alpha_used`): a base colour's alpha is used with an opacity map or a base colour whose alpha
  is used, the metallic / specular maps always (smoothness in A), Poiyomi's packed map never (its alpha is 1
  everywhere, which Unity drops). An old project's intents count as before (Compressed DXT1 / DXT5, High quality
  BC7), the same numbers Auto gives. Plus `POIYOMI_DEFAULT_TEXTURE_BYTES`
  (5 046 864 bytes, ~4.8 MB): Poiyomi Toon 10.0.31's default textures (text glyphs 1024 x 1024 RGBA32, LUTs, ramps,
  distortion maps), on every Poiyomi material and counted once; measured, so re-measure with a new Poiyomi version
- marked as estimates (`≈` in the UI): texture memory, PhysBone transforms and collision checks (rules that matched
  the SDK on the reference avatar, not the SDK's code), bones, and triangles while a decimation was not exported yet
- checked against the SDK (test `tests/performance_reference.rs`, fixture
  `tests/fixtures/unity2022-reference/performance.json` from `test/unity2022/performance_check.py`, VRChat SDK
  3.10.6, Unity 2022.3.22): the reference avatar's base prefab and variant give the SDK's value and rating for every
  stat and the SDK's overall rank (base Medium, set by its 3 skinned meshes; the variant without Glasses Good, set
  by 2), texture memory within 0.01 MB (the SDK's Profiler sizes add a few hundred
  bytes per texture). Found there: disabled meshes count (Hat is off), all 26 bones are in every renderer, the Tail
  chain (Tail, Tail.001; Tail.002 ignored) is 2 transforms with 2 colliders and 2 collision checks
- **Quest variants** (task 032): the same stats, ranked against the page's "Mobile Limits" (`Stat::mobile_limits`,
  same page and date; `Estimate::mobile`). The UI labels it "Rank (Quest)". Texture memory: the files of the slots
  the Quest materials take over (base colour, normal, metallic, emission, occlusion; unity_formats.md, Quest
  materials), each once, as Android imports them: the size the file is written at, the Android max size
  (`questMaxSize`, never above the file's max size),
  ASTC 6x6 (16 bytes per 6 x 6 block, alpha or not), full mip chain; no Poiyomi default textures (Toon Standard's
  shadow ramp, 256 x 32, is not counted). Above Poor on a PhysBone stat VRChat removes every PhysBone on mobile
  (`Stat::mobile_hard_limit`). Not checked against the SDK's mobile numbers yet (`performance_check.py` runs the PC
  stats)

## avatar setup
- unity: the avatar descriptor is set up automatically, nothing for the user to configure:
    - visemes from shape key names (doc/config/default_rules.md, default rules), lip sync and eyelids on the face mesh
    - eye look from the eye bones of the humanoid mapping (none when the rig doesn't map)
    - view position from the head / eye position (`avipack_core::rules::avatar_setup`, recomputed, not stored):
      between the eye bones' heads, 3 cm x scale forward (-Y in Blender); without eyes the head bone's head 8 cm
      x scale up and forward (info); scale = head bone height / 1.5 m. No head: none (warning; the descriptor
      then keeps the SDK's default (0, 1.6, 0.2)). Starting values; the prefab writer (019) puts them into the
      descriptor; on the test avatar the view position sat right in the 019 upload check
    - written by `unity::prefab` (task 019, doc/unity_formats.md, the writer): the Base prefab with the descriptor,
      PhysBones, colliders and one VRCFury component per toggle / slider, and the variant prefabs
    - humanoid rig from the bone names; a non-standard rig gets a notice in the UI, the app does not try to fix it
- resonite: the package is a ready-to-wear avatar (decided 2026-11-30; it was "the user does the avatar setup in
  Resonite" before). Besides meshes, materials, toggles, sliders and dynamic bones (023) it gets what Resonite's
  Avatar Creator adds: avatar root, rig and VRIK, proxies, voice, visemes, eyes, colliders, hands, protection
  (tasks 038-040). What each part needs and what the app derives it from: doc/resonite_avatar.md. Derived from the
  same data as Unity's descriptor: the humanoid mapping (rig, VRIK, hands, eyes), the config's visemes and eyelids
  (lip sync, blinking), the view position (head proxy)
