# 107 toggles: archive those on what the model no longer has
status: done
depends: 072, 073

## goal
A toggle whose actions act on a mesh, shape key or material that is no longer in the model is archived: hidden from
the toggles tree with a count, its settings kept, back as before once the model has it again.

## scope
- in: toggles, cyclers and sliders on the Toggles page; an entry is archived when one action is missing and every
  other is missing too or on a mesh that is Off; the "n entries archived ⓘ" note
- in: the toggle preview box no wider than the side panel
- out: the outputs; other parts' "no longer in the model" handling; a page to see or delete archived entries

## done when
- a UI test: toggles on a lost key and a lost mesh are archived and counted, one still acting on a mesh in the model
  and one not set up yet stay, the config is unchanged
- doc/ui.md updated
- fmt, clippy, workspace tests pass

## spec
- doc/ui.md: built (task 107), built (task 072)
