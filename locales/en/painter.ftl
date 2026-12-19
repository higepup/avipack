# Warnings about Substance 3D Painter projects (avipack_core::painter::codes). Every one has $file, the project's
# file name; $spp (the full path) and, for channels, $label (the user label, may be empty) are there for the UI.

warn-painter-map-missing = { $file }: the { $map } map of texture set { $set } was not exported, so it is not used.
warn-painter-map-empty = { $file }: the { $map } map of texture set { $set } is a single colour. It is used as that colour (written as a small image), unless it changes nothing (a flat normal map, a black emission or a white occlusion map).
warn-painter-channel-empty = { $file }: channel { $channel } of texture set { $set } exported as a single colour. If it should have content, check the channel in Substance 3D Painter.
warn-painter-export-status = { $file }: Substance 3D Painter reported a problem while exporting ({ $status }): { $message }
warn-painter-uv-tiles = { $file }: texture set { $set } uses UDIM tiles, which { $app } does not support yet, so it is skipped.
warn-painter-layered = { $file }: texture set { $set } is a layered material; only its main stack is used.
warn-painter-preset-missing = { $file }: the project's export preset ({ $preset }) is not installed, so its file names can't help to tell what the extra channels are for.
warn-painter-no-texture-sets = { $file } has no texture sets.
warn-painter-not-found = { $file } is a Substance 3D Painter project, but no Substance 3D Painter 11 or newer was found. Set its path in the settings, or export its textures by hand: in Substance 3D Painter, File > Export Textures into a folder, then add that folder as a texture input and remove the .spp file.
warn-painter-unsupported = { $file } needs Substance 3D Painter 11 or newer; the one found is version { $version }. You can also export its textures by hand (File > Export Textures) into a folder and add that folder as a texture input.
warn-painter-skipped = { $file } was not read: you chose not to open Substance 3D Painter for this run. Read the inputs again to export it, or export its textures by hand and add the folder as a texture input.
warn-painter-disabled = { $file } was not read because "Never open Substance 3D Painter" is on in the settings. Export its textures by hand (File > Export Textures) into a folder and add that folder as a texture input.
