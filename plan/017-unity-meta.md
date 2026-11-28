# 017 unity import settings (.meta)
status: in progress
depends: 016

## goal
Write the `.meta` import settings so assets import correctly without the user touching anything.

## scope
- in: FBX (humanoid rig with bone mapping, blendshape import, scale, material import off), textures (sRGB/linear, normal map, max size from config with 2048 default, compression)
- out: prefabs (019)

## done when
- the FBX imports as a humanoid with a valid avatar; textures have the expected settings (checked through the test workflows)

## spec
- doc/app_control.md: Unity row
- doc/config.md: textures

## notes
- `.meta` writers, humanoid mapping and warnings done (`avipack_core::unity::meta`, unit tests with pinned output in `crates/core/src/unity/meta/testdata/`); decisions in doc/app_control.md (import settings)
- **still open**: the import check in Unity 2022.3 and Unity 6 (tasks 027 / 028; the test projects aren't installed yet). Verify there: the avatar builds from an empty `skeleton` (else write the rest pose), the 2022.3 serialization imports unchanged in Unity 6, and the fileIDs `100100000` / `9000000`
- **2022.3 checked** (task 028): the `.meta` files stay byte-for-byte as written; texture settings (sRGB, normal map type, max size incl. a per-file 512, mipmaps + streaming, no crunch, alpha is transparency) read as written; fileIDs `100100000` (model prefab, from a prefab variant's `m_SourcePrefab`) and `9000000` (Avatar) confirmed. Found and fixed: an empty `skeleton` fails the humanoid avatar, so the rest pose is written (`ModelImport::with_rest_pose`, from the export's rest matrices), checked against the imported transforms and Unity's T-pose muscles. Unity 6 (027) still open, so `in progress`
