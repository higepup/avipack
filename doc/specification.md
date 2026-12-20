avatar generator app specification:
# summary
**Avipack** (working name, see Naming in [distribution.md](distribution.md)) is an app that builds a unitypackage and/or a resonitepackage.

this is for public use, for any non-technical VRChat or Resonite player who wants a playable avatar in any of these platforms.
What the app is built for: the platforms it runs on, the tools it reads from and the targets it produces.

| Area | Target |
| --- | --- |
| App language | Rust |
| App platforms | Windows, Linux, macOS |
| App UI | egui (eframe); every UI string translatable (Fluent), language switchable at runtime, English only for now |
| Updates | built in, from GitHub releases (see [distribution.md](distribution.md)) |
| License | MIT (Blender scripts possibly GPL, see [distribution.md](distribution.md)) |
| Low priority / later | Quest/Android variants (see [distribution.md](distribution.md)) |
| Model files to read | `.blend`, FBX, glTF, GLB (all through Blender 5.x, headless); input only, never written |
| Texture files to read/create | `.spp` (through Substance 3D Painter 11), PNG, JPG, TGA, TIFF, EXR, PSD |
| Optional input | Unity project folder (existing GUIDs and settings); without it nothing is derived from Unity |
| Target: VRChat | Unity 2022.3 and Unity 6 with VRChat Avatars SDK 3.x, VRCFury, Poiyomi Toon (free), all user-installed |
| Target: Resonite | Current Resonite release; shaders selectable: XiexeToon, PBS Metallic, PBS Specular |
| Output formats | FBX, textures (PNG), `.unitypackage`, one `.resonitepackage` per variant |
| Config formats | JSON |
| Embedded scripting | Python (Blender, Painter). No scripts in Unity: every Unity asset is written as a finished file |
| Targets per project | Unity (VRChat), Resonite, or both (default); at least one. A project for one platform only generates, shows and warns about nothing for the other |
| Not used | MCP, live connections to Unity; to Resonite only the optional live link (ResoniteLink, [resonite_link.md](resonite_link.md)), apart from the package path |
# rules
dont edit input files that the user gives

**Input files are never changed, and nothing but the project folder and the outputs is written next to them.** A project is a folder of its own (`<project name>.avipack`), by default next to the main model so it can be sent or kept under git with it, or in a folder the user picks (task 125). Caches, temp files and what only this computer needs go in the OS app-data folders; outputs go to a folder the user picks. Details in [storage.md](storage.md)

**No user setup for blender, substance painter.** The user only owns the apps and their licenses. No plugins, add-ons, mods, ports or settings to configure. [references.md](../references/references.md) has code that might help
- **Substance Painter** is the only app the tool launches with a window.
- **Blender** runs headless and is required for every model input (`.blend`, FBX, glTF, GLB).
- **Unity** is never launched or connected to; the tool only reads the project's files and writes a `.unitypackage`.
- **Resonite** is never launched; the tool writes a `.resonitepackage`. The one exception to "never connected to" is the optional live link ([resonite_link.md](resonite_link.md)): the user switches ResoniteLink on in a session they host, picks an avatar in the world, and the app reads and compares it (later syncs parts of it, one module at a time).
# user_story
the user opens the app, inputs the files that they have.
these could be files from an already existing project for vrchat, could be an avatar they got online.
at minimum they need to input model file of sorts. for textures they might input a directory, or specific substance files, or specific texture files. after the import the app will start deriving information from these files, and the app will show what it found, and gives the user the possibility to then edit the configuration of the generation. for example they can define how blendshapes should be interpreted, as toggles, sliders, etc. they can determine decimation, or clones of meshes with decimation that can be used for variants. 

for unity they can create variants which they can customize settings for. 
variants should not be new exports.
all variants are prefab variants of 1 main prefab. a variant lists what it removes: meshes, and mesh clones it doesn't need. a removed mesh is gone from that variant completely (unity: the prefab variant removes the GameObject; the shared FBX still holds every mesh, but VRChat only uploads the avatar's hierarchy). for example a light variant removes the full body mesh and keeps its decimated clone, which then shows in its place.

resonite has no prefabs, so it gets one package per variant, without the meshes that variant removes.

while working on the config they can also see the expected result for unity and resonite, the toggles, the material/texture assignments. they will see how well the program matched these, which might be useful if they know the avatar already.

on the ui they can also see warnings, errors, about what cant be assigned, what we dont know what to do with, this mostly goes for textures.