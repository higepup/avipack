# 046 texture assignment: word matching fallback
status: done
depends: 012

## goal
When no texture set or file matches a material by name, pick the closest one by the words the names share
(`Baggy_jeans_-_Black_-_Dragon.png` -> baggy, jeans, black, dragon), marked as a low-confidence match.

## scope
- in: a word splitter for file, set, material and mesh names (separators, camelCase, letter/digit changes,
  lowercased, extension, slot words such as basecolor / normal / ao / mask and filler words dropped); a word
  overlap score with partial prefix matches and a minimum; the fallback in `assign` for materials still without
  textures, among sets and files no other match uses; a new match source with low confidence, a
  `warn-assign-word-match` note and its own text in the UI's match display
- out: changing the existing name, Unity or override matching; guessing the role of a role-less file beyond
  base colour

## done when
- unit tests: the example file name splits into baggy, jeans, black, dragon; materials `Jeans` and
  `baggy_jeans_mat` get it as a word match; unrelated names get nothing; existing name matches unaffected and
  their textures not taken; ties reported; materials the user set to none skipped
- the UI shows word matches as "check this" (UI test of the match text)

## spec
- doc/generation/textures.md: image gathering (assignment, word matching)
- doc/ui.md: match quality in plain words
