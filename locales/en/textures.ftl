# Texture ingest warnings (avipack_core::textures::ingest::codes). $file is the file name.

warn-texture-input-missing = Texture input not found or not readable: { $file }
warn-texture-unsupported-file = { $file } is not a supported texture format (PNG, JPG, TGA, TIFF, EXR, PSD) and is skipped.
warn-texture-unreadable = { $file } could not be read. It may be damaged or use a variant of its format that is not supported.
warn-texture-unknown-role = Could not tell from its name what { $file } is for. Choose its role or material by hand.
warn-texture-duplicate-role = { $file } is a second { $role ->
        [baseColor] base colour
        [opacity] opacity
        [normal] normal
        [normalDirectX] normal (DirectX)
        [metallic] metallic
        [roughness] roughness
        [smoothness] smoothness
        [metallicSmoothness] metallic/smoothness
        [emission] emission
        [occlusion] ambient occlusion
        [height] height
        [outlineMask] outline mask
        [shadowRampMask] shadow ramp mask
       *[other] mask
    } map in texture set { $set }; only the first one is used.
warn-texture-empty = { $file } is a single colour, so it is not assigned anywhere.
warn-texture-values-clipped = { $file } has values above 1; they are clipped to 1 in the output.
