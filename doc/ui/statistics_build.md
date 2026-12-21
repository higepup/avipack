# Statistics and Build tabs
Part of the UI docs ([index](../ui.md)): the variant boxes (validation), what the build comes out as, dependencies, the Build tab.

## result
- show the user the derived data, also the results of their config, whats expected in unity(hierarchy, toggles,physbones,material assignments,texture assignments), and whats expected in resonite mostly the platform specific things
    - for meshes show vertex/face information and compare it to the original
    - unity version shows Avatar Performance Ranking estimation based on VRChat documentation
    - importance depends on wether its relevant for the user to see if the app detected everything properly, and also to see if the users input effected the generation template and derivation properly.

## dependencies
- show which versions the unitypackage is built against (Poiyomi Toon free, VRCFury, VRChat Avatars SDK) and where to get them
- if a unity project was given and its installed versions differ, show a warning

## validation (design)
- **validation** (was "check"): every variant has its own box (the base first): every mesh and copy, the ones not in that variant
  greyed and struck through, then VRChat and Resonite side by side with that variant's numbers (VRChat: performance rank, triangles, materials, PhysBones, toggles;
  Resonite: package, triangles, menu items). A variant not made for a platform says so in that platform's columns
- validation, textures: per material where its textures come from and, per platform, the shader and which of its texture
  slots are filled (thumbnails); a map the shader has no slot for, or a slot with no map, is greyed and struck
  through with the reason on hover

## validation (task 037)
- **validation**: per variant the meshes (Off ones left out), and per platform: VRChat rank (PC; "Rank (Quest)" with
  the mobile limits for a Quest variant), triangles, material
  slots, PhysBone components (as the rank counts them: copies that are off count too), toggles built for it;
  Resonite package name and triangles (platform-specific removals of left-out toggles counted). The rank (task 020,
  generation/build.md, performance rank) is coloured by how good it is, followed by "set by <stat> (<value>)" for the
  stats that set it; its ⓘ lists every stat with its value and rank, `≈` before estimated values. Resonite menu
  items are the toggles and sliders the package gets (`resonite::toggles::menu_items`, the writer's own rule, task
  023). Textures: the
  source in plain words and per shader every slot (filled with a thumbnail of its source map, empty ones struck
  through), plus the maps the shader has no slot for

## validation: the Resonite avatar (task 040)
- **validation**: the Resonite column of each variant box says "Avatar wearable" or "not wearable" with the reason
  (the bones don't map to a humanoid), and "Without" the face parts the package goes without: eye look (no eye
  bones, only while eye look is on), lip sync (no visemes in that variant), blinking (no blink keys)
  (`resonite::avatar::missing`). A Quest variant's Resonite column says "Not made for Resonite" and that a Quest
  variant is made for VRChat only

## Build tab and Statistics (task 026)
- **Build tab** (`views/build.rs`): the output folder (the one picked for the project, kept in `settings.json`,
  else the model's folder, see storage.md, outputs) with "Choose folder…" and "Open folder"; the files a build writes
  (`generate::outputs`; loose PNGs as one line with their count), each one already in the folder marked "replaced";
  "Build packages", greyed with the reason while a step runs, the inputs changed since the last read, no folder
  is chosen, the folder is in an input folder or a file would replace an input file (`AppState::output_conflict`).
  When files would be replaced a dialog lists them first ("Replace and build" / Cancel). The build runs
  as a job (progress, Cancel); its result: "Last build · 2026-12-01 14:05" (when it finished, local date and time to
  the minute, `build::local_date_time`; the Fluent string orders them), every file written with its size, the total,
  "Open folder", and how many warnings it gave. The build's warnings are listed first in the messages drawer. The
  last build is kept for the session only (`OpenProject::last_build`, not in a project file)
- **Statistics** (`views/results.rs`, below the variant boxes, worked out once per revision and config):
    - Meshes: every mesh and copy with vertices and triangles in the model and as the last build exported them
      ("not built yet" before one). Meshes that are Off are not listed in the table (decided 2026-12-17: they are
      not in the avatar): a fold-out under it, "▸ n meshes that are Off", closed at first (not saved), lists them
      struck through and marked off
    - VRChat · Unity package: the Base prefab's hierarchy (root with the descriptor, the `Toggles` object with
      the number of VRCFury toggles, the armature with its bone count, the bones that carry a PhysBone or collider, every mesh and copy
      with its materials and the toggles that switch it), and the toggles with their menu path and start state
    - Resonite · base package: the context menu items (menu path, start state, slider step, exclusive group;
      `resonite::toggles::resolve`, the writer's own rule), the dynamic bone chains with how many bones swing (a chain split per
      child: one line per child, task 076), and
      each material's shader
    - Dependencies (Unity on): Poiyomi Toon, VRCFury, the VRChat Avatars and Base SDK with the versions the package
      is built for (`unity::project::BUILT_AGAINST`), the version in the Unity project with same / older / newer /
      missing (or "no Unity project given"), and a link where to get each; the reader's mismatch warnings stay in
      the messages
    - the Resonite menu items in the variant boxes come from the writer (023); the performance rank uses the
      exported triangle counts once a build ran
