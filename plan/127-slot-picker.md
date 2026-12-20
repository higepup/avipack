# 127 one slot picker for new slots and targets: colour, slot, path below
status: todo
depends: 094, 109

## goal
Every place in the app that picks where a NEW slot goes, or a TARGET something is added to (variables, components),
uses one shared picker widget: `[colour][slot][suffix]`. Asked for by the user (2026-12-21).

## the picker
- **colour**: a square showing the colour; it colours the name of the slot the picker makes, written with Resonite's
  rich text colour tag (`<color=#rrggbb>Name</color>`, see wiki.resonite.com/Text_formatting; check the exact form
  and which forms Resonite accepts). No colour (the default): the plain name. Shown only when the picker makes a slot
- **slot**: a searchable dropdown of the avatar's slots (as the current slot dropdowns list them: root, Systems, the
  context menu, proxies, meshes, bones); default the avatar's root
- **suffix**: a path below the picked slot, `/` between levels; every slot it names that does not exist is made
  (at build, and later by a sync), shown as new. Its default depends on where the picker is used
- **new slot** (the picker places a slot): the suffix is required, its last part is the new slot's name (the slot
  dropdown only decides the first parent); empty suffix is an error on the field
- **target** (variables or components are added to the result): the suffix may be empty (they go on the picked slot);
  when the result is still the avatar root, an info note: components are better not added to the avatar root
- no prefix field (dropped by the user; the dropdown already gives the path down to the picked slot)

## scope
- in: the widget in `crates/app/src/widgets/` (one implementation, used everywhere below), its config type in core
  replacing `SlotRef` where these places use it, with old projects read unchanged (an old value maps to slot + empty
  suffix, a `NewSlot { name }` to root + `name`)
- in: where it is used (the user's rule: new slots and add-to targets; a slot only referenced keeps the simple
  dropdown):
  - Avatar Standards placement (where a context's variables go: target; "a new slot" = new slot)
  - custom spaces' placement (target) and their `Slot (new)` values (new slot, with its position and rotation)
  - the standard's slot variables (`Booper`, `MenuToggles`) when set to "A new slot" (new slot); pointing at an
    existing slot stays the simple dropdown
- in: the Resonite writer makes the suffix's missing slots and writes the colour tag into the made slot's name;
  `resonite::expected` follows (the live comparison keys use the plain name? decide and document: the slot's name in
  Resonite includes the tag, so keys must match what Resonite stores)
- in: doc/config.md (the new type), doc/ui.md (the widget, where it is used, the notes), doc/resonite_avatar.md where
  placements are described
- out: the toggles page's mesh slot dropdown and other fields that only reference a slot (simple selection stays);
  future fields: ask the user which picker they get

## done when
- core tests: old configs read into the new type; the writer makes every missing slot of a suffix once (two pickers
  naming the same path share it); the colour tag lands in the made slot's name; a new-slot picker with an empty
  suffix is reported, not written
- UI tests: the picker in each place above; the AvatarRoot note for a target; the required-suffix error for a new slot
- schema regenerated; fmt, clippy, workspace tests pass

## spec
- [ui.md](../doc/ui.md) Avatar Standards, custom spaces; [config.md](../doc/config.md); [resonite_avatar.md](../doc/resonite_avatar.md)
  avatar standard, custom spaces
