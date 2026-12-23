# 163 shorter rows on the Inputs tab
status: done
depends: 037, 043, 044

## goal
The rows on the Inputs tab say only what matters: the user found "folder" next to the `DIR` mark redundant and the
mesh and bone counts not important (2026-12-23).

## scope
- in: `√ read` without counts on the model's and the additional models' rows; the bone pairs matched through the
  humanoid rig on its hover
- in: no "folder" or "texture image" after the name; screen readers still hear "folder"
- out: texture set counts, "not read yet", missing files, changed names, the counts on other pages

## done when
- a read model's row shows `√ read`, a texture folder's row its mark, name and buttons
- the `DIR` mark has the accessible name "folder"

## spec
`doc/ui/inputs.md` "the Inputs tab", "additional models"
