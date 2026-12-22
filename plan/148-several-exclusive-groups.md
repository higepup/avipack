# 148 a toggle in several exclusive groups
status: done
depends: 147, 150

## goal
Asked for by the user (2026-12-22): a toggle can be in more than one exclusive group. Two toggles turn each other off
when they share at least one group.

| Toggle | Groups | Turning it on turns off |
| --- | --- | --- |
| Shirt | Tops | Dress |
| Pants | Bottoms | Dress |
| Dress | Tops, Bottoms | Shirt, Pants |
| Shoes | Shoes | none of these |

Turning Dress off again brings nothing back (as today in one group).

## scope
- in: the setting, the toggle editor, both writers, start states, takeovers, results text, docs
- out: groups with their own settings ("one must stay on"), cyclers and takeovers as members

## design
### config
- `Toggle::exclusive_groups: Vec<String>` (`exclusiveGroups`, left out while empty) instead of `exclusive_group`.
  Names are trimmed, empty and repeated ones dropped, order kept. The helper for everybody is there since task 150
  (`targets/simulation.rs`): the method `Toggle::exclusive_groups()` (none for a cycler or takeover), with
  `AvatarConfig::excluded_by(i)` for the toggles one turns off. The method reads the new list; the simulation, start
  states and list column work on all of a toggle's groups already. Still on the single field: `unity/prefab/mod.rs`,
  `resonite/toggles.rs`, `targets/takeovers.rs`, the toggle editor
- older files: `exclusiveGroup` (one string) is still read into the list, never written
- (built) a takeover's group with a comma means the toggles that are in all of its parts, as before
- a name can't hold a comma (it separates them in VRCFury): typing one starts the next group. An older name with a
  comma is split when read: Unity already took it as several groups, Resonite as one

### Unity
- `exclusiveTag` gets the names joined with `, `. VRCFury splits the field at commas and builds one layer per tag
  that turns the tag's other toggles off (its `ToggleBuilder.cs`, `GetExclusiveTags` and `ApplyExclusiveTags`, read
  on GitHub 2026-12-22), so it does what the table says. Our writer passes one name on unchanged today
  (`unity/prefab/mod.rs`, `components.rs`)

### Resonite
Still one `ValueField<int>` per group on the group's slot (task 147); no slot moves. A toggle is on when **every** one
of its groups points at it:

| Part | One group (as built) | Several |
| --- | --- | --- |
| button | `ButtonValueSet<int>` on the group's index | one per group |
| `SetValue` of each | index, -1 while on (`BooleanValueDriver<int>`) | the first the same, the others always their index: one group at -1 is enough to turn it off |
| state | `ValueEqualityDriver<int>` drives it | one per group, joined by `BooleanValueDriver<bool>`: the first drives its `State`, the second its `TrueValue`, `FalseValue` is false, its target is the state. A third group: another one in front of `TrueValue` |

- Shirt turned on while Dress is on: Tops points at Shirt, so Dress is off; Bottoms still points at Dress. That does no
  harm: Dress needs both, and Tops points at Dress again only when Dress is pressed. Pants just overwrite it
- only component types already in use. That one press runs several `ButtonValueSet` on a slot, and that they all write
  what was driven before the press, is backed by the Resonite wiki (doc/mapping.md, toggles) but not checked live
- not chosen: every toggle's button writing `false` into the others' states (components grow with the square of the
  group, and a state changed by anything but the button is not exclusive)
- `toggles::Item::group` becomes a list; `Built` and the logic slots stay. The world check
  (doc/testing/resonite.md, menu states) sets one index at a time, which can't turn Dress on: it has to set all the
  indices of a button's slot. `link/src/live.rs` counts `ButtonValueSet` as toggles: count the slot once

### takeovers
- `takes` with a group means every toggle that has it in its list (`targets/takeovers.rs`). Two groups of one takeover
  that both hold Dress, one forced off and one on: the first in the takeover's list wins, as for any field taken twice

### start states
- decided by the user (2026-12-22): of several toggles of a group that start on, the currently selected one stays on,
  else the first in the list; the others go off. Built in task 150 as a core simulation of the toggles that the toggle
  list and both writers use (`AvatarConfig::starts`); it looks at every group `exclusive_groups()` returns
- no warning (`warn-toggle-group-start` was planned here): the user chose a silent rule in the list, whose start boxes show
  the outcome already

### the toggle editor
- **Exclusive groups**: each group as a chip with a remove button, then a field to type a new one and the "Pick"
  dropdown with the groups in use that it doesn't have yet. Multi edit, copy / paste and undo as for the other fields
- under it `Turns off: Shirt, Pants` (the plain toggles that share a group): decided by the user (2026-12-22), built
  for one group in task 150, here for all of them
- the takeover editor's group list and the results' `results-group` text use every group
- the preview draws only the picked entry, so it needs no change

## done when
- config: an older file, a list, repeated names and a comma read as above and round-trip; the schema is up to date
- both writers with the table's toggles: Unity's tags are `Tops, Bottoms`; the drivers run over the
  Resonite package turn off exactly what the table says, also for Shirt, Dress, Pants, Dress, off
- toggles with one group write the same packages as before
- two starting on in one group: the same start states on both platforms
- a takeover forcing Tops off forces Dress too
- UI test: add by typing and by picking, remove, the "Turns off" line
- live in Resonite and in VRChat: the table, by pressing

## spec
`doc/config/toggles.md` "takeovers", `doc/mapping.md` toggles ("exclusive groups") and takeovers, `doc/unity_formats.md`
the VRCFury toggle, `doc/ui/toggle_editor.md`, `plan/147-resonite-assets-page.md` "toggle logic"
