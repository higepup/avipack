# 060 inputs: read single parts again
status: done
depends: 024, 043, 052

## goal
The user can read one input again (the model, one additional model, the textures, one `.spp`, the Unity project)
without the rest: forced even when its file is unchanged, while every other input keeps its earlier result as it is,
even when its file changed since. Today "Read files again" reads whatever changed and can do neither.

## scope
- in: the derive request names the inputs to read (`only`); those are read whatever their hash; every other input
  keeps its earlier data, warnings and `inputs.json` record (its old hash, so a later full read still sees it as
  changed); one with nothing earlier to keep (never read, cache cleared, earlier result from another app version)
  is read too, with an info message saying so
- in: loose texture files and folders are read as one group (ingest groups across them): reading one reads them all
- in: what combines the inputs runs every time as before: the additional models' merge into the main model (from the
  main model alone, never from the last merged result) and texture assignment
- in: Inputs tab: a "Read again" button on each input's row (model, each additional model, each texture input, the
  Unity project) and "Read textures again" under the textures; the same action in each row's right-click menu;
  disabled while a job runs or before the first read
- out: telling the user what a read changed and moving settings after a merge rename (task 061)
- out: reading only the inputs whose files changed (that is the plain "Read files again")

## done when
- core tests: an unchanged model given in `only` is read again; a changed model not in `only` keeps its earlier data
  and its old hash, and the next plain read reads it; reading the main model alone re-merges the additional models
  from their kept data without reading them; one loose texture in `only` re-ingests the group; a part with no
  earlier result is read too with the info message
- UI tests: each row's button and right-click item start a derive for that input only; "Read textures again" names
  every texture input; disabled before the first read; snapshots looked at
- fmt, clippy, workspace tests pass

## spec
- doc/generation/model_file.md: blender -> model file (what is skipped when unchanged), additional models
- doc/storage.md: `inputs.json`
- doc/ui/inputs.md: user input section
