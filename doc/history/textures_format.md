# history: texture format (task 080)
What the texture output once had and replaced; not read by default. The current state is in
[config/textures.md](../config/textures.md), textures, size and compression.

## the format (task 080; replaced by the compression intents in task 129)
- **format** per texture and for all (`format` / `formatPerTexture`): compressed (default: Unity "Normal quality"
  with its automatic format, DXT1 / DXT5; Resonite's automatic format, crunched), high quality (Unity "High
  quality", automatic, BC7; Resonite as compressed, so a Resonite-only project didn't offer it) or uncompressed
  (Unity "None"; Resonite `Uncompressed`). Every Resonite texture had `CrunchCompressed` on and no
  `PreferredFormat`; no Unity texture had a Standalone override
- the Textures page showed "Format for all" (Compressed / High quality / Uncompressed joined) and per row "For all
  (Compressed)" then the formats, without the concrete format
- a project saved then still loads: its values read as "Compressed (as before)" / "High quality (as before)" /
  Uncompressed and give the same output until the user picks an intent (doc/config/textures.md, textures, old projects)
