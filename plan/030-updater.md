# 030 updater
status: in progress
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

## progress
Done (`avipack_core::update`, tests against a local mock server, no real network):
- release list from the GitHub API, newest semver release above the running version, drafts / pre-releases skipped
- asset for this OS / arch by name, archive `.zip` / `.tar.gz` / `.tgz`, release notes and title for the UI
- download with size limits, minisign check (key built in, signed `file:` name must match), binary unpacked to a caller-given folder
- `install` (self-replace) and `Restart::spawn`
- asset naming and signing rules documented in doc/distribution.md for task 031

Left:
- the real minisign key: created with task 031, then set `update::RELEASE_PUBLIC_KEY` (until then the updater refuses to run)
- private phase: separate public releases repo or manual updates (still open in doc/distribution.md); then point `identity::GITHUB_OWNER` / `GITHUB_REPO` at it
- UI: "check for updates" button, release notes dialog, install click, restart; translated messages per `UpdateError` variant (needs task 024)
- the "check on start" setting and where the download folder lives (app cache, needs tasks 002 / 024); checks run off the UI thread
- download progress for the UI (the HTTP trait returns the whole body for now)
- end-to-end: update from one test release to the next on Windows, Linux and macOS against a test repo (needs 031's release builds); check that `self-replace` and restart work inside the macOS `.app` bundle
