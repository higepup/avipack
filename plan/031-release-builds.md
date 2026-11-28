# 031 release builds
status: todo
depends: 001

## goal
Build and publish releases for Windows, Linux and macOS.

## scope
- in: CI builds for the three OSes, bundled dependency license texts (`cargo-about`), release signing key for the updater, packaging (installer/zip, AppImage or tarball, .app)
- out: code signing certificates (decision in doc/distribution.md)

## done when
- a tagged commit produces updater-signed release assets for all three OSes

## spec
- doc/distribution.md: updates, signing, license
