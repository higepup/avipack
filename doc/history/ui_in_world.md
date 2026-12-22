# history: In-world avatar (UI)
What the In-world avatar page once had and replaced; not read by default. The current state is in
[ui/in_world.md](../ui/in_world.md) and, since task 132, on the module pages ([ui/bones.md](../ui/bones.md),
[ui/meshes.md](../ui/meshes.md)).

## the comparison's rows and the Sync buttons on the In-world avatar page (tasks 124, 126; replaced by task 132)
The comparison box listed every row of every module on this page, and syncing dynamic bones happened here. Task 132
moved the rows to each module's page (in-game values next to the app's, Take and Send) and left one count line per
module here. As it was:

### the comparison with the project (task 124)
- a box **Compare with the project** (ⓘ: what it compares, that Refresh compares again, that driven values are
  listed as driven, that nothing is written) under the picked avatar's box: `Variant [ Base avatar ▾ ]` (the base
  avatar and every variant built for Resonite; greyed while the project's side is built) and `[ Compare ]`
  (primary; greyed until a read is in and while anything is read or built). Before the first Compare a muted line
  says to pick the variant the avatar was made from and that the first time exports the model in Blender
- while the project's side is built: "Exporting the model in Blender for the comparison…" (the first time and
  after the project changed) or "Building the project's side…" (another variant). Errors in the warning colour:
  Blender not found, "The project's side could not be built: <why>"; "This variant is not built for Resonite."
- the result, per module (meshes and materials; dynamic bones from task 126): its name bold, then its counts ("2 same · 1 only in
  the project", only the kinds that occur; success colour when nothing differs, else warning); a grid row per
  thing: name (the slot path on hover), kind (Same green; Differs, Only in the project, Only in the world warning;
  Not comparable muted), then muted details one per line: "active: on in the project, off in the world", "shader
  of material 1: XiexeToonMaterial in the project, PBS_Metallic in the world", "Driven in the world: material 1",
  why a row is not comparable
- after Compare, each new read (Refresh) is compared again at once; the project's side is built again only when the
  model, the derived data or the config changed, or for another variant

### syncing dynamic bones (task 126)
- the comparison shows a second part, **Dynamic bones**: a row per chain (its root bone; the host slot path on
  hover), kind, then muted details: each value "Elasticity: 150.0000 in the project, 40.0000 in the world" (named as
  Resonite names them), "bones: …", "radius of <bone>", "collision of <bone>", "<bone> moved by the chain",
  "colliders: …", "Driven in the world: Elasticity", and notes: the chain is replaced (its bones changed), a rest
  pose differs (import only), a collider the world lacks is left out, a bone is not in the world (new import), the
  project's chains on the child bones take the world chain's place
- a part whose module syncs has `[ Sync all ]` after its counts (only while something differs or is only in the
  project; hover: what it writes, that what was built in the world alone stays) and `[ Sync ]` on every row that
  differs or is on one side only, in a column between the kind and the details (hover on a world-only row: it
  removes the chain). Greyed while anything is read, built, planned or written
- Sync plans at once and opens a framed **Write to the avatar in Resonite** box under the part: "These changes will
  be written to <avatar> in your world:", one line per change ("· Change the chain on Tail" with each value
  "Elasticity: 40.0000 → 150.0000" indented, "· Add the chain on Hand.R", "· Remove the chain on …", "· Replace
  the chain on …", "· Put <bone> back at its rest pose"), the notes under them, then the rows left out in the
  warning colour ("Left out: <chain>. <why>"); `[ Write ]` (primary, absent when there is nothing to write: "Nothing
  to write.") and `[ Cancel ]`. Nothing is sent before Write
- after Write: "Writing to the avatar…", then "Reading the avatar again to check what was written…"; the box then
  says "All n changes were written and read back as planned." (success colour) or "w of n changes …" (warning),
  one line per change ("Written: …", "Not written as planned: …" with "Resonite said: <words>" and "<value> reads
  <x>; <y> was written" indented, "Not known whether it was written: …", "Not sent: …"), a batch that failed as a
  whole, and "The change is in your world only: save the avatar in Resonite to keep it (<app> never saves)."
  `[ Close ]` closes it. A refused batch: "Nothing was sent: …" with the guard's reasons
- the comparison runs again on the read after the write by itself, so the synced rows show Same
- the texts that said the page only reads now say nothing is written until the user syncs and confirms (the title
  box's ⓘ, the avatar list's ⓘ, the comparison's ⓘ, the last condition)

## the box "Before you connect" (task 121; replaced by task 141)
- the conditions were a box of their own at the bottom of the page, a list of five lines. The user (2026-12-22) moved
  them into the ⓘ of Connect to Resonite
