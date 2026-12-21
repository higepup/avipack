# 045 additional models: change the file
status: done
depends: 043

## goal
Let the user change an additional model's file in the Inputs tab, like the main model's "Change…", without losing
the entry's settings (mode, bone) or its place in the list.

## scope
- in: "Change…" on each additional model's row (left of its remove `✕`, as on the model's row), one model file from
  the file dialog; `InputSet::replace_additional` (same place, same settings, absolute path; the same file again is
  no change, a file that already is the main or another additional model is refused with a warning); `inputs.json`
  gets the new path without a hash, so the next derive reads and merges it again
- in: config entries that referred to the old file's meshes or materials are handled like after a replaced main
  model: left as they are, shown as not in the model with their remove buttons
- out: carrying config entries over to renamed meshes of the new file (a name map), changing a file by dropping it
  (a dropped model still replaces the main one)

## done when
- unit tests of the inputs record update (place, settings, absolute path, the old record gone, the new one unread,
  the others' hashes kept, same file, refused files)
- a UI test driving "Change…" (the file dialog's pick queued in `AppState::test_picks`): settings and place kept,
  `inputs.json` updated, read again and merged, the old mesh's setting listed as no longer in the model, the same
  file and a taken file; the snapshot renders looked at
- `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace -j 2`

## spec
- [ui.md, task 045](../doc/ui/inputs.md#additional-models-change-the-file-task-045)
- [generation.md, additional models](../doc/generation/additional_models.md#additional-models-task-043)
- [storage.md, what goes where](../doc/storage.md#what-goes-where)
