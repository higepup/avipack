# Inputs tab
Part of the UI docs ([index](../ui.md)): the inputs (model, additional models, textures, Unity project), reading one input again, collections, what a read changed, the placement preview of additional models.

## inputs
- .blend or model extension file : required
    - depending on which we get we can derive more and do more.
- textures : optional
    - .spp files, texture files or directories are accepted
- unity project folder : optional
    - used to reuse existing GUIDs and settings; without it nothing is derived from unity

## the Inputs tab (task 037)
- **inputs**: one box each for model and textures (type mark or thumbnail, what was read: `√ read · 4 meshes, 92
  bones`, `√ 5 texture sets`), the Unity project on one line; "Read files" / "Read files again" at the bottom right,
  with the "inputs changed" note next to it
- the Unity project input is one line (title, optional, Choose folder…); only one can be chosen

## additional models (task 043)
- **inputs**: an "Additional models" box between the model and the textures (optional, ⓘ explains both modes and
  the renaming). Per file: the type mark, the name, what was read (`√ read · 2 meshes, 2 bones added`, the model's
  own row counts the main model only) and `· n names changed` in the warning colour with the old -> new names on
  hover, the remove `✕`; under it the mode as joined choices `[ Follows the armature │ Attached to a bone ]` and,
  when attached, `Bone [ Automatic (Head) ▾ ]` over the main armature's bones (not the added ones; a bone that is gone
  is shown in the warning colour). "Add models…" opens the file dialog (several files at once). Changing a mode or
  bone marks the inputs as changed ("Read files again"; it needs no Blender run), also when the project is opened
  again
- **meshes & variants**: a mesh from an additional model has its file name next to it (muted), with "From the
  additional model … , where it is called …" on hover when it was renamed
- the warnings of the merge go to the drawer; they have no badge (they are fixed in the Inputs tab, which has none)

## additional models: bones matched through the humanoid rig (task 044)
- **inputs, additional models**: the read line counts the shared bones too (`√ read · 1 mesh, 30 bones matched, 2
  bones added`); when some were matched through the humanoid rig, a muted `· n through the humanoid rig` follows, with
  the file -> model bone pairs on hover (`J_Bip_C_Hips → Hips`). Those pairs are not "names changed" (that stays for
  clashes). What could not be matched stays as before (`bones added`); a humanoid bone without a partner is also a
  warning in the drawer (`warn-additional-bones-unmatched`), the pairs an info (`warn-additional-bones-humanoid`). The
  ⓘ of the section says bones are found by name, else through the humanoid rig

## additional models: change the file (task 045)
- **inputs**: each additional model's row has "Change…" (after what was read; `✕` at the right edge), like the
  model's row; it opens the file
  dialog for one model file and puts it in that entry's place, keeping the mode and bone. The inputs are then changed
  ("Read files again"; the new file is read by Blender). Picking the same file again changes nothing; a file that
  already is the main model or another additional model is refused with a warning ("This file is already one of the
  project's models")
- the config is left as it is, the same rule as for a replaced main model ([shell.md](shell.md), the avatar setup editors, task 025): what referred to the old
  file's meshes or materials stays, shown as "not in the model" / listed as no longer in the model with a remove
  button, so a new version of the same file with the same names keeps its setup (generation/additional_models.md, additional models)
- UI tests can't drive a native file dialog: in test builds `pick_model` takes the file from `AppState::test_picks`
  and never opens one

## additional models placed (task 050)
- **spacing**: the models in the Additional models box have half a section gap, a thin line and another half gap
  between them, and a gap before "Add models…" (they ran together with three rows each)
- **offset**: a third row per model, "Offset ⓘ [X] [Y] [Z] Reset": three sliders in centimetres (dragging covers
  ±50 cm, typing up to ±10 m, one decimal), Blender's axes (X to the model's left, Y to its back, Z up; the ⓘ says
  so), Reset only while one is set. Saved in `inputs.json` like the mode, so it marks the inputs to be read again
  (the merge and the export use it, generation/additional_models.md, additional models). Decided: a translation only; rotation and
  scale were left out (a piece in another scale or turned is better fixed in its file)
- **placement preview**: a box "Placement · <file>" drawn like the material preview: the main model faint, the other
  additional models dimmer, the shown one in the accent colour, each moved by its offset as it is changed (live,
  before reading again; the view is framed on the model and the shown piece when the piece is picked, and does not
  jump while the offset changes). On a wide page it is the column on the right of the Inputs tab (the same rule as
  the material preview); narrower, it sits in the Additional models box under the models. Shown: the first model,
  or the one whose name was clicked or whose settings were changed last; with several, its name is in the accent
  colour. A model not read yet: "<file> was not read yet. Read the files again to see it here."; no main model's
  file: "No preview yet. Read the files to make it."
- the wireframes are each file's own, as the derive wrote them (`wireframe::for_input`, every material together,
  thinned to the context's 20 000 edges), read again when the data revision or an input's hash changes

## one input read again (task 060)
- every input's row that was read has a `[ Read again ]` button (a bracketed button like `[ Change… ]`, not quiet text:
  it did not read as a button; left of `[ Change… ]`, both right after what was read;
  only `✕` sits at the row's right edge, so the buttons stay near the file on a wide window): the model, each additional
  model, each texture input, the Unity project; the textures box has "Read textures again" (every texture input) at
  the right of its add buttons when there are two or more. Not shown before an input was read: its row says "not
  read yet" and "Read files" is the way in
- the same action is in a right-click menu on the row: on the file's name and on the row's empty space. A texture
  input's name and picture keep their texture menu (task 042), so on those rows it is the empty space; the menu's
  target is sensed under the row's own widgets (the row's place from the last frame), so it takes no click from them
- what it does (doc/generation/model_file.md, one input read again): the input is read even when its file is unchanged; every other input keeps what
  was read before, even when its file changed since (it is read by the next "Read files again"). A loose texture
  file or folder reads all of them (ingest groups across them). An input with nothing earlier to keep (just added,
  cache cleared, read by an older app version) is read too, with an info message saying so
- decided: a button per row rather than only "Read files again" with checkboxes: the common case is one file the
  user just re-exported (a `.spp`, the model), and the right-click menu is there for those who look for it

## which collections are read (task 071)
- **inputs**: under the model's row (and each additional model's), only for a `.blend` whose last read found two or
  more collections holding meshes or armatures directly, a quiet `[ Collections: 3 of 5 ▸ ]` with an ⓘ; clicked, the
  tree opens under it (`▾`), one checkbox per collection, indented by depth, with what it holds (`2 meshes, 1
  armature`, muted) and `excluded in Blender` (muted) on those excluded in the outliner. A collection whose parent is
  left out is greyed out (its hover says why) and counts as left out. The count is of the collections read
- a changed checkbox is saved in `inputs.json` right away and marks the inputs to be read again ("Read files again",
  also after opening the project again); the tree shown is the last read's, so it stays while the inputs changed
- not in the Avatar setup: the meshes of a collection left out are not in the model, so the editors list them as no
  longer in the model, like a mesh removed from the file

## what a read changed (task 061)
- after a read, the messages about what it changed in the merge with the additional models come first in the drawer:
  renames, bones now added or now matched, settings moved to a new name, settings that name something gone (texts
  in `locales/en/model.ftl`, `warn-read-*`; rules in generation/additional_models.md, what a read changed, and doc/config/basics.md, names).
  They are kept with the derived data until the next read, so they can be looked at later
- no dialog: a read changes nothing the user has to answer; the moves are done and listed, the rest is in the
  editors as "no longer in the model" as before
