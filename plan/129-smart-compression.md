# 129 textures: smart compression, the format shown and changeable
status: done
depends: 080, 104, 020

## goal
Every texture gets the compression that is best for performance with the least quality loss, picked from what the
texture is (its role and whether its alpha is used), and the user sees which concrete format each platform will use
and can change it for all textures or per texture. Today task 080's format (Compressed / High quality /
Uncompressed) leaves the format to Unity's automatic choice and Resonite always crunches. Decided with the user
(2026-12-21).

## behaviour (decided with the user)
- **one shared quality intent per texture**: Auto (default) / Small / Balanced / High quality / Uncompressed; a
  value "for all" plus per-texture overrides (task 080's format column and mass edit, with these entries). No
  per-platform setting: each writer turns the intent into its own concrete format
- **the UI shows the compression that will be used in parentheses**: "Auto (DXT1 / BC1)", "High quality (BC7)";
  where the platforms differ, both: "Auto (Unity BC4 · Resonite BC1)". A project for one platform shows only its
  format. The "For all" entry of a row shows the resolved format too ("For all: Auto (DXT5 / BC3)")
- **Auto** = by role (Unity `TextureImporterFormat` number in parentheses; Resonite `TextureCompression` name):

  | role | Unity | Resonite |
  | --- | --- | --- |
  | colour, alpha not used | DXT1 (10) | BC1 |
  | colour, alpha used | DXT5 (12) | BC3 |
  | colour at high quality | BC7 (25) | BC7 |
  | normal map | texture type Normal map, DXT5nm (DXT5, 12); BC5 (27) at high quality | BC3nm (`IsNormalMap`; Resonite has no BC5) |
  | single-channel mask | BC4 (26) | BC1 (most Resonite shaders can't read a red-only texture) |
  | packed masks | DXT1, DXT5 when alpha used; linear | BC1, BC3 when alpha used; `PreferredProfile` Linear |
  | emission | DXT1 (BC7 at high quality) | BC1 (BC7 at high quality) |
  | flat colour | task 104 (used as its colour, no texture) | task 104 |
  | uncompressed | `textureCompression` 0, RGBA32 (4) | `Uncompressed` true |

  Small / Balanced / High quality move along the same table (Small: the smallest block format per role, crunch
  allowed; Balanced: = Auto; High quality: the BC7 / BC5 column). Decide the exact Small column in the task and write
  it into doc/config.md
- **Unity** forces the format through a `Standalone` platform override in the `.meta` (`overridden: 1`,
  `textureFormat: N`) instead of the automatic format; the default platform keeps today's settings. Android (Quest
  variants) keeps ASTC 6x6 at `questMaxSize` as today
- **Resonite** forces it through `StaticTexture2D.PreferredFormat` (today `Value::Null`). Download compression:
  switch from crunch (today `CrunchCompressed` true for every texture) to the LZMA forms (`BC1_LZMA`, `BC3_LZMA`,
  `BC7_LZMA`, ...) by default, since crunch adds loss; **crunch** is an option for all textures (Unity's crunched
  formats, DXT1Crunched / DXT5Crunched, under the same option)
- per-platform differences (normals at high quality, single-channel masks, crunch, Quest ASTC 6x6 for Unity only)
  are resolved automatically and shown in the parentheses, never set per platform
- **the memory estimate** per texture (task 080's column and total) and the performance rank's texture memory
  (task 020) follow the concrete Unity format: bits per pixel (DXT1 / BC1 / BC4 4, DXT5 / BC3 / BC5 / BC7 8, RGBA32
  32; crunched counted as its uncrunched format, VRAM is the same) plus the full mip chain
- **old projects** produce exactly today's output until the user picks an intent. Mapping: the intent is saved
  under new keys (`compression`, `compressionPerTexture`); a config that has only task 080's `format` /
  `formatPerTexture` (or neither, i.e. saved before task 129) reads those values as **legacy** intents:
  `compressed` → "Compressed (as before)" (Unity Normal quality automatic, no override; Resonite crunch, no
  `PreferredFormat`), `highQuality` → "High quality (as before)" (Unity High quality automatic; Resonite as
  compressed), `uncompressed` → Uncompressed as today. Legacy entries show in the dropdowns only while some texture
  uses them; picking any intent replaces them; a new project starts at Auto. Saving writes the new keys and drops
  the old ones once no legacy value is left (no format version change). State the final mapping in doc/config.md
- fix doc/config.md's wrong statement that Resonite has no high-quality choice (`BC7_LZMA` exists); High quality is
  offered for a Resonite-only project too

## scope
- in: config (`config.rs` `TextureFormat` → the intent enum with legacy variants, crunch for all), `textures::size`
  (the resolved per-platform format per used file, one function both writers and the UI call), schema
- in: role detection from the repacking plan (base colour / emission / normal / packed mask / single channel,
  alpha used as `performance.rs` already decides it)
- in: Unity: `unity/meta/texture.rs` writes the `Standalone` override (and crunched formats with crunch on)
- in: Resonite: `resonite/mod.rs` StaticTexture2D (`PreferredFormat`, `CrunchCompressed` from the crunch option,
  `Uncompressed`, `IsNormalMap`, `PreferredProfile` as today); `resonite::expected` follows the writer
- in: `performance.rs` texture memory by concrete format; the Textures page's size / format section
  (`views/config/texture_sizes.rs`): the intent dropdowns with the parenthesised compression, for all and per row,
  mass edit, the crunch option; translations
- out: shipping pre-compressed data to Resonite (not possible: it re-encodes from the PNG); Quest changes beyond
  ASTC 6x6 as today; per-platform intent overrides

## done when
- core tests: the role → format mapping on both writers (each row of the table, high quality, crunch on); the
  `.meta` `Standalone` override and `PreferredFormat` written; old configs (`compressed`, `highQuality`,
  `uncompressed`, and none) give byte-identical `.meta` and StaticTexture2D to today; the memory estimate follows
  the concrete formats
- UI test: the format column shows the parenthesised compression (one platform, both, differing), for all and per
  texture, mass edit, legacy entries shown and replaced
- checked in Unity (doc/testing/unity.md reference import, which records the format each texture got) and in
  Resonite (the imported textures' format), or the steps written when that can't be done
- docs updated (config.md, ui.md, app_control.md, generation.md, resonite_package.md); schema regenerated; fmt,
  clippy, workspace tests pass

## spec
- [config.md](../doc/config.md) textures, size and format; [ui/textures.md](../doc/ui/textures.md) task 080: Texture size /
  format; [app_control.md](../doc/app_control.md) `.meta` import settings, textures; [generation.md](../doc/generation.md)
  texture repacking, performance rank texture memory; [resonite_package.md](../doc/resonite_package.md) StaticTexture2D
- sources for the facts: Unity `TextureImporterFormat` docs / UnityCsReference `TextureImporterEnums.cs`;
  wiki.resonite.com Component:StaticTexture2D, Type:TextureCompression, Texture_Compression_Formats
