# 030 updater
status: todo
depends: 001

## goal
The app updates itself from GitHub releases.

## scope
- in: check on start (can be turned off) and by button, release notes, download for this OS, signature check, replace and restart, the private-phase setup (public releases repo or manual)
- out: building releases (031)

## done when
- updating from one test release to the next works on all three OSes against a test repo

## spec
- doc/distribution.md: updates
