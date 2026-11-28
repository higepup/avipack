# 031 release builds
status: in progress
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

## progress
Done: CI workflow (`.github/workflows/ci.yml`), release workflow (`.github/workflows/release.yml`), packaging
script, cargo-about config and the release/key docs in doc/release.md. Checked locally: the Windows archive built
with `package.sh`, unpacked and matched by the updater's own code; cargo-about accepts the dependency tree;
workflow YAML parses (no actionlint available, reviewed by hand). Not run on GitHub yet.

Left (needs the release owner):
- create the minisign key pair, set `RELEASE_PUBLIC_KEY`, add the `MINISIGN_SECRET_KEY` (and
  `MINISIGN_PASSWORD`) secrets (doc/release.md, updater key)
- first tagged release: check that all three builds, the signing and the draft release work
- private-phase releases: decided, manual updates until the repo is public (doc/distribution.md)
