# 082 Meshes & variants: Hidden, a mesh that is in the avatar but starts off
status: done
depends: 025, 034, 078

## goal
A mesh's row on Meshes & variants gets a Hidden choice beside Full / Decimated (Unchanged / Decimated in a
variant): the mesh is in the avatar and starts hidden, so its toggle starts off. Full and Decimated start it shown.
So the toggles' start states can be set from the meshes table.

## scope
- in: Base `[ Full | Decimated | Hidden | Off ]`, a variant `[ Unchanged | Decimated | Hidden | Removed ]`
- in: Hidden sets the start state of every plain toggle with a mesh action on the mesh so it hides the mesh (the
  Base: `defaultOn`; a variant: `toggleDefaults`); Full / Unchanged / Decimated set it to show the mesh. A mesh with
  no such toggle gets one, named after the mesh, showing it while on
- out: cyclers (their start option is set on the Toggles page); a Hidden mesh that is also decimated (Hidden is the
  full mesh)

## done when
- unit tests: the modes read and write the toggles' start states, a toggle is made when there is none, a variant's
  override is dropped when it equals the Base's
- UI test: picking Hidden in the Base and in a variant saves the start states
- doc/ui.md and doc/config.md updated
- fmt, clippy, workspace tests pass

## spec
- doc/ui/meshes.md: Meshes & variants; doc/config.md: toggles, variants, excluding toggles
