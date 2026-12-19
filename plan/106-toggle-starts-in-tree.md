# 106 toggles tree: each toggle's Starts on its row, the preview fills the panel
status: done
depends: 059, 102, 103

## goal
Changing many toggles' start state is quick: each toggle row in the tree has its Starts switch `[ Off | On ]`, and a
drag over the switches paints them all. The toggle preview takes the rest of the side panel.

## scope
- in: the switch on every toggle row (not cyclers or sliders), lined up at the right so drag to paint works; one
  undo step per drag
- in: the toggle preview box as wide as the side panel and as tall as the visible space under the settings
- out: a start value between off and on

## done when
- a UI test: the switches line up, a click sets one, a drag sets every row passed, one undo restores the drag
- doc/ui.md updated
- fmt, clippy, workspace tests pass

## spec
- doc/ui.md: built (task 106), built (task 103)
