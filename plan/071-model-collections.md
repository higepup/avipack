# 071 model collections: pick which ones are read
status: done
depends: 005, 043, 060

## goal
A `.blend` often holds more than the avatar: an old version of the outfit, reference models, a posed copy for
thumbnails, props. When the scene has two or more collections with meshes or armatures, the user picks which ones
the app reads; the rest is left out of derive, export and the previews as if it were not in the file.

## scope
- in: `.blend` inputs, the main model and each additional model (each its own pick). FBX / glTF / GLB have no
  collections worth picking (the importers put everything in one), so nothing changes for them
- in: derive reports the active scene's collection tree (name, parent, how many meshes and armatures each holds
  directly, whether it is excluded in the view layer) with the model data, so the UI can show it without another
  Blender run
- in: what is read: an object is read when it sits directly in the scene's own (master) collection or in at least one
  picked collection; a collection is only picked when its parents are. The main armature is chosen among what is
  read. Objects left out are listed in `skippedObjects` with the reason "collection not picked"; a read mesh deformed
  by an armature that is left out gets a warning (it is then treated like a mesh without that armature)
- in: the default, before the user picks anything: every collection except those **excluded** in the view layer (the
  checkbox in Blender's outliner). Hidden collections (the eye) stay picked, since hidden outfit parts are toggles.
  Note: this changes what is read for a file with excluded collections, which today are read too
- in: the choice is saved in the input's `inputs.json` record as overrides of the default only
  (`collections: {"<name>": true | false}`), so a collection added to the file later follows the default; an override
  naming a collection that is gone is dropped at the next read with an info message. Changing the choice marks that
  input to be read again (like the additional model's offset, task 050); "Read again" / "Read files" applies it
- in: the UI, on the model's row of the inputs page (and each additional model's row), only when the file has two or
  more collections holding meshes or armatures: a quiet "Collections: 3 of 5" that opens the tree with a checkbox
  per collection, the counts beside each name, unpicking a parent greys out its children; "excluded in Blender"
  noted on those that are. Every string in Fluent
- out: picking the scene of a file with several scenes (it stays the active scene, with the existing notice); picking
  single objects; collections in FBX / glTF; linked library collections beyond what the scene already shows

## done when
- a Blender test file with nested collections, one excluded in the view layer, one holding an old outfit mesh and
  one holding a second armature: derive reports the tree and counts; the default leaves out the excluded one;
  unpicking a collection leaves its meshes out of `derived.json`, the export and the wireframe, with the
  `skippedObjects` reason; unpicking a parent leaves its children out; a mesh whose armature is left out warns
- core unit tests: overrides on top of the default, an override for a gone collection dropped, the `inputs.json`
  record read and written (older records without `collections` read unchanged)
- a UI test: the row shows "Collections" only with two or more; a checkbox changed marks the input to be read again;
  an additional model keeps its own pick
- fmt, clippy, workspace tests pass

## spec
- doc/generation/model_file.md: derive (which objects are read), additional models
- doc/storage.md: `inputs.json`
- doc/ui/inputs.md: user input section, task 060: one input read again
