# Shape keys
Part of the UI docs ([index](../ui.md)): the shape keys table, purposes (visemes, eyelids, face tracking), a toggle's off / on values, value, bake.

## shape keys (task 037)
- **shape keys**: one table grouped by mesh and section, columns VRChat / Resonite only for targets that are on;
  clicking a key's name shows its label, menu, start and values under the table (a key that becomes a toggle or a
  slider is picked automatically). Picking Toggle makes an ordinary toggle (2026-12-16; doc/config/toggles.md, shape key
  purposes), the same one the Toggles page lists and edits: its row here edits the toggle's Made for, Saved and
  Hide faces, the box under the table its label (must be unique), menu (free text), start and off / on values,
  with a tip that it is also on the Toggles page. A key moved only by toggles that do more (or by none) shows which
  ones in that box instead. Picking another purpose deletes the toggle that only moved the key. A slider's label
  hint is the key's name
- **a toggle's off / on values** (here and in a shape key action on the Toggles page, decided 2026-12-17):
  picking a key in an action takes the values from its name ("… off": off 1, on 0), and moving one value moves the
  other to its opposite (0 for a value above 0, 1 for 0; `widgets::off_on_sliders`) while the other still is the
  opposite of the old value, so a value the user set apart stays

## purpose, value and bake (tasks 040, 075, 086)
- **shape keys**: the purpose is one dropdown (search field, the visemes and eyelids in their own groups, the key
  that already has one as a note); a viseme shows as "Viseme aa", an eyelid by its name. Visemes and eyelids are made
  for both platforms (VRChat's Avatar Descriptor; Resonite's lip sync and blinking): both parts of "Made for" on,
  with a tip; a lower lid has the Resonite part greyed (Resonite has none). "Face tracking" (offered while Resonite
  is a target) has the VRChat part greyed and, in the Resonite column, a dropdown of Resonite's expression names
  (untranslated, as Resonite shows them; picked from the key's name when it matches the default rule, else the
  first). The rules' notes on visemes, eyelid keys and eye bones are shown for Resonite-only projects too
- **shape key value** (task 075): a "Value" column after "Made for", shared by both platforms (a tip on the header):
  a narrow 0-1 slider per key (drag, or click to type), the weight the key loads at (`defaultValue`, doc/config/default_rules.md).
  Greyed out for a key that is a toggle or slider itself, with a hover saying its own start value decides (set
  below the table); a key another toggle drives keeps the control, the tip says the toggle overrides it
- **Bake** (task 086): a "Bake" checkbox next to each key's value, with a tip (built into the mesh at that value,
  left out of the avatar). Greyed out while the key is used (a purpose, or a toggle / cycler moves it), with a hover
  saying why; it then shows off, but a Bake set before stays in the config
