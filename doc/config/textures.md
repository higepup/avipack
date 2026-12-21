# textures: data model and default rules
Part of the config docs; index: [config.md](../config.md).

## data model
- texture overrides per material: a texture set, single maps by role, or no textures. Output: the max size and the compression of the textures, for all (`maxSize` 2048, `compression` auto, `crunch` off) and per output file (`maxSizePerTexture`, `compressionPerTexture`; tasks 080, 129, see textures below), the Android max size for Quest variants (`questMaxSize`, 1024), and whether to write the loose files
- derived texture assignments record how they were matched and a confidence (0-1) for the UI; `derived.json` holds the automatic ones, the user's overrides are applied on top when needed (`textures::assign::apply`, rules in generation/textures.md, image gathering). An override names a texture set by name and single maps by image path; `none` gives the material no textures

## default rules
- **bit depth**: PNG, same bit depth as the source channel, capped at 16-bit (8-bit sources stay 8-bit, so packages don't grow for nothing)
- **size and compression** (tasks 080, 129, `avipack_core::textures::size`): a texture is an output file of the repacking
  (`Body_BaseColor.png`), named by its file name; the settings are per file, else the value for all. Keyed by the
  output file and not by the source map, because one source can end up in several files (Poiyomi's packed map, PBS
  Specular's base colour) and one file can mix sources; a file whose name changes (a renamed material, another
  shader) falls back to the values for all, and an entry for a file no longer written stays in the config, unused
    - **max size**: 2048 by default; the longer side of the texture at most this many pixels, rounded down to one of
      Unity's sizes (32-16384). It is a property of the written file, for every target: the repacking scales a
      larger file down to it (aspect kept, never enlarged), Unity imports it at that max size (`.meta`), Resonite gets
      the smaller file. One setting for both platforms because the file is
      shared by Unity and Resonite materials; a platform-specific size would need two files. Before task 080 these
      were `unityMaxSize` / `unityMaxSizePerTexture` (Unity only); those names still load (serde aliases, no format
      version change) and are saved under the new ones
    - **compression** (task 129, decided with the user 2026-12-21; replaces task 080's format,
      doc/history/textures_format.md; the old values still load, below): one quality intent per texture for both platforms, no
      per-platform setting: Auto (default), Small, Balanced, High quality, Uncompressed (`TextureQuality`). Each
      writer turns it into its own concrete format by what the texture holds (`TextureUse`, from the repacking
      plan's layout and whether the alpha is used), in one place, `textures::size::unity_format` /
      `resonite_format`, which the writers, the memory estimate and the Textures page all call. Auto by role
      (Unity `TextureImporterFormat` number, Resonite `TextureCompression`):

      | role (layouts) | Unity | Resonite |
      | --- | --- | --- |
      | colour, alpha not used (BaseColor, BaseColorSpecular, SpecularGloss) | DXT1 (10) | `BC1_LZMA` |
      | colour, alpha used | DXT5 (12) | `BC3_LZMA` |
      | normal map | texture type Normal map, DXT5 (12, Unity stores it as DXT5nm) | `BC3nm_LZMA`, `IsNormalMap` |
      | single-channel mask (Occlusion, OutlineMask, ShadowRampMask) | BC4 (26; Poiyomi reads `_LightingAOMaps` and `_OutlineMask` from R, generation/textures.md) | `BC1_LZMA` (most Resonite shaders can't read a red-only texture) |
      | packed masks (PoiyomiPacked, MetallicGloss) | DXT1, DXT5 when alpha used; linear | `BC1_LZMA`, `BC3_LZMA` when alpha used; `PreferredProfile` Linear |
      | emission | DXT1 (10) | `BC1_LZMA` |
      | flat colour | task 104 (a 4 x 4 file of its colour) | task 104 |

      - **Balanced** = Auto. **Small** = Auto's block formats, always crunched: those are already the smallest
        that keep each role's channels (DXT1 / BC4 at 4 bits a pixel; DXT5 only where the alpha or a normal map
        needs it, and dropping to DXT1 there would lose the alpha or break the normal map), so Small saves download
        size (crunch), not GPU memory. Unity DXT1Crunched (28) / DXT5Crunched (29) for the DXT formats, BC4
        stays BC4 (not crunchable); Resonite `BC1_Crunched` / `BC3_Crunched` / `BC3nm_Crunched`, `CrunchCompressed`
        on. **High quality**: BC7 (25) / `BC7_LZMA` for every colour, packed map and emission; normal maps BC5
        (27) in Unity and `BC3nm_LZMA` in Resonite (no BC5 there); single-channel masks BC4 in Unity (one channel
        at 4 bits a pixel already keeps it well), `BC7_LZMA` in Resonite. High quality is offered for a
        Resonite-only project too (`BC7_LZMA` exists).
        **Uncompressed**: Unity `textureCompression` 0 with its automatic uncompressed format (RGBA32, 4) and no
        override; Resonite `Uncompressed` true, `PreferredFormat` none
      - **crunch** (`crunch`, off by default): one option for all textures. With it Auto and Balanced crunch as
        Small does; High quality and Uncompressed never crunch (BC7 / BC5 / BC4 / RGBA can't be crunched, and
        crunch adds loss). Without it Resonite gets the LZMA forms and `CrunchCompressed` off. Crunch shrinks the download only; GPU memory is the uncrunched format's
      - Unity forces the format through a `Standalone` platform override in the `.meta` (doc/app_control.md,
        import settings); the default platform entry keeps the settings of before (`textureCompression` 1, 2
        for High quality, 0 uncompressed; automatic format). Android (Quest variants) keeps ASTC 6x6 at
        `questMaxSize`. Resonite gets it through `StaticTexture2D.PreferredFormat` (doc/resonite_package.md).
        Resonite re-encodes from the PNG; no pre-compressed data is shipped
      - per-platform differences (normal maps at high quality, single-channel masks, Quest) are resolved by these
        rules and shown in the Textures page's parentheses (doc/ui/textures.md), never set per platform
      - the writers read whether the alpha is used from the written pixels (`OutputFile::alpha_used`); the
        estimate and the Textures page from the source images, by the estimate's rule (doc/generation/build.md,
        texture memory). They agree unless an opacity map is white everywhere
      - **old projects** (saved before task 129): read through `TextureOutputFile`. A file without `compression`
        reads task 080's `format` / `formatPerTexture` (missing = compressed) as: `compressed` -> "Compressed (as
        before)" (`compressedAsBefore`: Unity Normal quality, automatic format, no override; Resonite
        `PreferredFormat` none, crunched), `highQuality` -> "High quality (as before)" (`highQualityAsBefore`:
        Unity High quality, automatic; Resonite as compressed), `uncompressed` -> Uncompressed. So an old
        project writes byte-identical `.meta` files and `StaticTexture2D`s until the user picks an intent; the
        memory estimate counts them as before (DXT1 / DXT5, BC7). The legacy entries show in the dropdowns only
        while the value for all or some texture's own value is one; picking an intent replaces that value. A
        save writes `compression` / `compressionPerTexture` / `crunch` only (a legacy value is saved under its
        own name, `compressedAsBefore` / `highQualityAsBefore`, so it survives until replaced) and drops the old
        keys at once, rather than keeping them while a legacy value is left: one set of keys to read, the same
        result. No format version change. A new project starts at Auto. A file with both keys reads the new ones
      - not checked in Resonite yet (steps in doc/testing/resonite.md, texture compression): whether Resonite
        loads each `PreferredFormat` as named, and how it treats `CrunchCompressed` on an `*_LZMA` format (the
        writer sets them consistently, so it doesn't matter)
      - sources: Unity `TextureImporterFormat` (UnityCsReference `TextureImporterEnums.cs`); wiki.resonite.com
        Component:StaticTexture2D (`PreferredFormat` replaces the automatic choice; crunch goes on top of it and
        changes the download size only), Type:TextureCompression (the names above)
- **EXR / HDR**: clamped to 0-1 and written as 16-bit PNG (colour maps converted to sRGB); a warning in the UI when values above 1 were clipped (mostly emission)
- **PSD**: the flattened composite image, layers are not read
- **packing per shader**: generation/textures.md, texture repacking (task 013)
