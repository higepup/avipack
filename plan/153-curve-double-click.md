# 153 curve editor: a double-click changes the tangent type
status: done
depends: 116, 146

## goal
Asked for by the user (2026-12-22): a double-click on a tangent's point changes that tangent's type, a double-click on
a key changes both, which then have the same type.

## scope
- in: Free -> Linear -> Constant -> Free on a side (its point) or both sides (the key)
- in: a point on Linear and Constant sides too, its shape showing the type, always where it can be hit
- in: hints on keys and points, the ⓘ under the graph
- out: weighted tangents, several keys at once, changing the types without the right-click menu or the mouse

## done when
- UI tests: the cycle on a side, on a key, on a key with different sides, one undo step, empty space still adds a key,
  dragging a Linear point makes that side Free
- a test places the points for keys at any distance, at the graph's edges too

## spec
`doc/ui/bones.md` "Unity's key and tangent controls in the curve editor", `doc/ui/shell.md` "hints"
