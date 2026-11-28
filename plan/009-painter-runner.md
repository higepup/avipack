# 009 painter runner
status: todo
depends: 004

## goal
Start our own Painter instance safely and open a copy of the user's .spp.

## scope
- in: copy .spp to cache, check port 60041 before launch (ask the user to close a Painter that already has remote scripting), launch with `--enable-remote-scripting`, wait until idle, PID check on every script, warn about unsaved changes in an open original, close our instance without saving
- out: what gets exported (010)

## done when
- works next to an open Painter without remote scripting; stops cleanly with a message when one with remote scripting is open
- the user's .spp is byte-identical before and after

## spec
- doc/app_control.md: Painter row
