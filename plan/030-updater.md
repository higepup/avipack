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
- download progress (`HttpClient::get_with_progress`, `Updater::download_with_progress`; returning `false` stops
  with `UpdateError::Cancelled` before anything is written), `UpdateError::is_unavailable` (no key / HTTP 404)
- `install` (self-replace) and `Restart::spawn`
- asset naming and signing rules documented in doc/distribution.md for task 031

Done (UI, `crates/app/src/update.rs`, `views/update_dialog.rs`, Settings, top bar; doc/distribution.md, updates):
- "Check for updates on start" setting (default on) and "Check now" in Settings; the check on start runs once per
  start, its result quiet (a found release as "Update to x.y.z" in the top bar)
- update dialog: release title and notes, release page link, "Install and restart" (greyed while a project step
  runs) / "Later"; download progress with Cancel; then install and restart (the window closes)
- a translated message per `UpdateError` variant; a failed check because no updates are published (no key, HTTP
  404) is a muted note in Settings, not an error
- checks and downloads run as their own job, off the UI thread; the download goes to `update/` in the app cache
- tests: `update::tests` (every error translated, check then install, quiet no-key, setting off) and UI tests
  `an_update_found_on_start_shows_its_notes_and_installs`, `checking_for_updates_from_the_settings` (stub updater)

Left:
- the real minisign key: created with task 031, then set `update::RELEASE_PUBLIC_KEY` (until then the updater refuses
  to run and Settings shows "not published for this build"). Deferred until the public-release decision
- private phase: decided, manual updates until the repo is public (doc/distribution.md)
- end-to-end: update from one test release to the next on Windows, Linux and macOS against a test repo (needs 031's
  release builds); check that `self-replace` and restart work inside the macOS `.app` bundle
