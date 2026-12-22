# history: resonite pages (UI)
What the UI once had and replaced; not read by default. The current state is in [ui/resonite_pages.md](../ui/resonite_pages.md).

## Avatar Standards as first built (task 087; the editable names were replaced by the fixed names of task 093, the table by task 088)
- **Avatar Standards**: a box "Resonite avatar standard" with an ⓘ (what the standard is), "Follow the avatar
  standard" (the master switch) and "n variables written". Then a box per context in the standard's order (Avatar,
  Materials, Meshes, Bones, Body parts, Menu; a context with nothing is not shown) with an ⓘ on what it is for and
  "n variables" after the title: "Write these" (the context's switch, greyed while the master is off), then a table
  `☑ | Avatar/[name] | Type | Points at`. The checkbox switches the one variable (read out by its default name);
  the name field shows the standard's name as its hint, typing sets the user's name (cleared: the standard's again);
  a name whose characters the standard doesn't allow shows what is written instead, muted. Rows grey out while their
  context or the master is off. A context with more than 12 variables (bones, body parts) starts closed behind
  "Show the list" / "Hide the list", so the switch stays reachable

## First person, Materials and Menu as pages, what was found, the eye look switch (tasks 040, 087, 091; replaced by task 141)
- the setup list had five Resonite pages: Avatar, First person, Materials (a box for all materials, a box per
  material), Menu, Avatar Standards. The user (2026-12-22) moved First person, Materials and Menu into Avatar as
  sections
- the Avatar box listed what was found for the setup: humanoid bones ("not found" in the warning colour, the reason on
  hover), eye bones, visemes "n of 15", face tracking keys. Removed by the user; the humanoid's reason went into the
  warning `warn-resonite-no-humanoid`
- "Eyes look around" (`resonite.eyeLook`, on by default; off: no eye pivots and no `EyeRotationDriver`). Removed: eye
  look is always set up ([config/resonite.md](../config/resonite.md), avatar setup)

## Avatar Standards as a list of boxes (task 088; replaced by the nested parts of task 143)
- the box "Resonite avatar standard" (master switch, "n variables written") stays first. Then a heading per section
  with an ⓘ: **Filled when worn** (The wearer), **Armature** (Bones, Body parts, Proxies, Tool anchors, Colliders),
  **Avatar** (Avatar, Materials, Meshes, Shape keys, Voice, Menu); a box per context as before ("Write these", read
  out as "Write these: <context>"; more than 12 rows start closed). A context with nothing is not shown, except Shape
  keys (its picker)
- "Show the list" / "Hide the list" opened a long table; the count was every variable listed, written or not.
  "User-Assigned" was called "Filled when worn"
- **Proposals**: a closed box at the end (`▸`), "n variables", with "Write these" since task 094
- a box **Custom spaces** with "n spaces", then a box per space beside it, none of them folding

## the slot picker as first built (task 127; replaced by task 145)
- the text field was called "path" ("Path below (optional)" for a target). The colour square was hidden for a target
  with an empty path, so the row moved while typing
- "A slot of the avatar" started on the avatar root with an empty path; under the row an info note said "Components are
  better not added to the avatar root: pick a slot or type a path below it"
- the ⓘ of "Add to" was after the picker

## "Add to" with a kind of place first (tasks 093, 108, 109, 127; replaced by task 157)
- the row was `Add to [ New slot ▾ ] ⓘ [colour][ slot ▾ ] / [ name ]`. The first dropdown had **New slot** (the default
  since task 108), **Each on its part** (the default before: a bone's variable on the bone, a material's on its slot;
  written as `{"type":"own"}`, no picker) and **A slot of the avatar** (a target: `{"type":"slot"}`, the name could be
  empty for the slot itself)
- the user (2026-12-22): "remove the first option picker. it should always be a new slot." The ⓘ became the label's
  hover. How older files read: [config/resonite.md](../config/resonite.md), slot picker
