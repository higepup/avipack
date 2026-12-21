# 061 inputs: what a read changed, settings follow merge renames
status: done
depends: 060

## goal
After a read the user sees what changed in the merged model that their settings may depend on, and settings follow a
name the merge only changed because of a clash. Re-reading the main model can change the additional models' merge
(task 043 / 044 / 055) without any of their files changing: a clash rename goes away or appears (`Skirt_Dress` back
to `Skirt`), a piece's bone that was the main armature's bone (matched by name, humanoid or place) is now added, or
the other way round, an attach bone is gone.

## scope
- in: a comparison of the merged model before and after a read: meshes, materials and bones that are new or gone,
  an additional model's mesh / material / bone whose merged name changed, bones that went from matched to added or
  back; shown as messages after the read (one summary line, the details listed), nothing when nothing changed
- in: settings keyed by a merged name that the merge only renamed (same additional model file, same original name,
  new merged name, and the new name not used by a setting already) move to the new name; each move is listed
- in: settings left pointing at nothing are counted in the summary (they already show as "no longer in the model")
- out: guessing a rename of the user's own model (a mesh renamed in Blender is new + gone)

## done when
- core tests for the comparison (rename, matched -> added, added -> matched, new / gone) and for moving settings
  (moved when unambiguous, left when the new name is taken or the original name changed)
- a UI test: a read that renames an additional model's bone moves its PhysBone setting and shows the summary
- fmt, clippy, workspace tests pass

## spec
- doc/generation/additional_models.md: additional models (name clashes, bones)
- doc/config.md
- doc/ui.md: messages
