# 162 app icon
status: done
depends: 001, 031

## goal
The app has its own icon everywhere: the pixel art drawn by the user at 16 and 32 px (2026-12-23), instead of the
default icons of eframe and the OS.

## scope
- in: the sources and their PNGs in `assets/icon/`, a dev tool that makes the `.ico` and `.icns` from them
- in: the icon and version info inside the Windows exe, the window's icon, the macOS bundle's icon
- in: sizes only by whole-number enlargement, never smoothed
- out: a Linux `.desktop` file (the release packs none), installers, an icon drawn for macOS' own icon shape

## done when
- the icon read back from the release exe equals the drawings at 16, 32, 48, 64, 128 and 256 px
- the running window's small and big icons equal the 16 and 32 px drawings (Windows at 100 %)
- a test fails when the committed `.ico` / `.icns` don't match the PNGs
- the license check accepts the new build dependency

## spec
`doc/distribution.md` "app icon", `doc/release.md` "what a release contains"
