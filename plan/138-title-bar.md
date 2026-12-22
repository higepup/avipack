# 138 the top bar is the window's title bar
status: done
depends: 037

## goal
Asked for by the user (2026-12-22): "move the very top row of the app, into the top app bar". The row with the app
name, project menu, "Make for" chips, update button and settings becomes the window's title bar; there is no
separate OS title strip above it.

## scope
- in: Windows and Linux: an undecorated window with our own minimize, maximize / restore and close buttons, dragging
  and double click on the bar's empty space, resizing on every edge and corner; macOS: the native traffic lights over
  a full-size content view; narrow windows; the start screen; accessible names and hover texts
- out: the bar's other contents, margins of the rest of the app (task 137)

## done when
- UI tests: the buttons send the right window commands, double click maximizes / restores, a drag moves the window
  only from empty bar space, the edges resize and not while maximized, a narrow window keeps the buttons and some
  space to drag by
- the live check list in doc/ui/shell.md (a person: drag, resize, snap, second monitor)
- `cargo test -p avipack`, `cargo fmt --check`, `cargo clippy -p avipack --all-targets -- -D warnings`

## spec
- [ui/shell.md](../doc/ui/shell.md) "the app as built from the mockups" (top bar)
- [architecture.md](../doc/architecture.md) "UI"
