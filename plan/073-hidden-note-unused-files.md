# 073 hidden-entries note, unused files dropdown, no "no longer in the model" materials
status: done
depends: 072

## goal
Small polish of Avatar setup from the user's feedback:
1. The note "51 entries hidden: they only belong to meshes that are Off in Meshes & variants." becomes short:
   "51 entries hidden" with an (i) info marker; the reason shows on hover.
2. Textures: "Unused files" is a collapsible dropdown, closed by default (its thumbnails are not drawn while closed,
   for performance), with a yellow counter of the unused files next to its title.
3. Textures and the Resonite part: the "These materials are set up but no longer in the model" lists go. Their
   config is kept: a material that comes back in the model just works with its old setup.

## scope
- in: `hidden_note` in views/config/mod.rs and its strings; the Unused files section in views/config/textures.rs;
  the stale material lists in views/config/textures.rs and views/config/resonite.rs and their strings
- out: the other "no longer in the model" lists (meshes, shape keys, first person) stay

## done when
- UI tests updated / added: the short note with its hover text, Unused files closed by default with its count,
  opening it shows the files, no stale materials list while the config keeps the entry
- doc/ui.md says what changed
- fmt, clippy, workspace tests pass

## spec
- doc/ui/textures.md: textures, the note of hidden entries (task 072)
