# 083 Meshes & variants: On / Off, then Full / Decimated and Visible / Hidden
status: done
depends: 079, 082

## goal
A mesh's row has three switches instead of one four-way choice: `[ On | Off ]` first; while on,
`[ Full | Decimated ]` (Decimated shows the keep slider) and `[ Visible | Hidden ]`. Off greys the other two out and
nothing of them is processed. Asked for after 082: Hidden and Decimated are separate questions, and On / Off decides
whether the others matter at all.

## scope
- in: Base `[ On | Off ] [ Full | Decimated ] (keep) [ Visible | Hidden ]`; a variant
  `[ On | Removed ] [ Unchanged | Decimated ] (keep) [ Visible | Hidden ]`
- in: Hidden and Decimated together (082 left them apart): a decimated mesh can start hidden
- in: Off keeps the mesh's decimation and start state in the config (greyed, back when set On); generation leaves
  them out without a warning
- out: a variant's decimated copy after Removed (the copy goes, as before; Decimated starts at the default share
  again)

## done when
- unit tests: the three switches read and write `excludedMeshes`, `decimation` and the toggles' start states
  independently; Off keeps decimation and start state; a decimation on an Off mesh gives no warning
- UI test: Off greys the other switches; Hidden + Decimated in the Base and in a variant
- doc/ui.md and doc/config.md updated
- fmt, clippy, workspace tests pass

## spec
- doc/ui/meshes.md: Meshes & variants; doc/config.md: decimation, variants
