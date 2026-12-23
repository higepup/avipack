# distribution
Naming, updates, signing, license, and scope notes for later.

## naming
Working name: **Avipack** (crate/binary `avipack`; crates.io name free as of 2026-11-28).
The name must be easy to change, so it lives in one place:
- one `identity` module (or `app.toml` read at build time) with: display name, identifier (`avipack`), bundle id (`<org>.avipack`), GitHub owner/repo for updates
- everything else derives from it: window title, storage folders (storage.md), Unity folder `Assets/<Display name>/<avatar>`, Resonite slot names, package file names, `.ftl` strings (the name is a Fluent variable, never typed into translations)
- **never derived from the name**: Unity GUIDs (derived from a fixed namespace UUID + avatar + path), project ids, config keys. Otherwise renaming the app would make reimports duplicate assets instead of overwriting them
- after a rename, the app looks for the old storage folders once and moves them (the old identifier is kept in a list of previous names)

## app icon
Pixel art, drawn by hand at 16 and 32 px (task 162). Everything is in `assets/icon/`:
- `icon-16.aseprite`, `icon-32.aseprite`: the sources (Aseprite, with layers)
- `icon-16.png`, `icon-32.png`: the same drawings flattened, pixel for pixel
- `icon.ico` (Windows), `icon.icns` (macOS): made from the two PNGs and committed, so builds need no extra tools

**Rule**: other sizes are a drawing enlarged by a whole number, never smoothed: 48 from the 16 px drawing; 64, 128, 256, 512 and 1024 from the 32 px one. No whole step gives 20, 24 or 40, so the `.ico` leaves them out and Windows scales the next larger entry. At 24 px (the taskbar at 100 %) that is the 32 px drawing, a little soft but filling its place; the 16 px drawing centred in 24 px was sharp but clearly smaller than other apps' icons.

After changing a drawing:
```
aseprite -b assets/icon/icon-16.aseprite --save-as assets/icon/icon-16.png
aseprite -b assets/icon/icon-32.aseprite --save-as assets/icon/icon-32.png
cargo run -p avipack --example app_icon
```
A test of the example fails while the committed `.ico` / `.icns` don't match the PNGs.

Where each OS gets it:
- **Windows**: `crates/app/build.rs` puts `icon.ico` and the version info (name and version only) into the exe with `winresource`; Explorer and shortcuts read it there. The window loads the same resource at the exact sizes (`crates/app/src/icon.rs`), because eframe would smooth one image to them. Without a resource compiler the build only warns, and the window gets the Linux icon; release builds set `AVIPACK_REQUIRE_ICON`, which makes it an error
- **macOS**: `package.sh` copies `icon.icns` into the bundle, named in `Info.plist` (`CFBundleIconFile`). The app sets no icon at runtime, so the bundle's stays; the bare binary has none
- **Linux**: the window icon on X11 (the 32 px drawing at 128 px). Wayland takes icons only from an installed `.desktop` file, and the tarball has none

## updates
A core feature. The app checks GitHub releases, downloads the release for its OS, verifies it and replaces itself. Implemented in `avipack_core::update` with our own small code (GitHub API + `ureq`, `minisign-verify`, `self-replace`) instead of `self_update` / `axoupdater`, so the signature rules below are ours and the HTTP layer can be swapped for a local mock server in tests.
- this is the only network access the app has; dependency data (Poiyomi, VRCFury, SDK) still ships with each release (offline)
- checks on start (can be turned off in settings) and from a "check for updates" button; installing always needs the user's click
- the downloaded file is verified against a signature published with the release, not only HTTPS: **minisign** (Ed25519, pre-hashed), public key built into the app (`update::RELEASE_PUBLIC_KEY`, still a placeholder; until it is set the updater refuses to run). The secret key is created and kept by the release owner (task 031), never in the repo
- shows the release notes before installing
- which release: the newest by semver tag (`v1.2.3` or `1.2.3`) above the running version; drafts, non-semver tags and pre-releases are skipped (pre-releases can be allowed later, e.g. as a setting)
- release assets (task 031 must produce exactly this):
    - one archive per target, `avipack-<version>-<target triple>.<zip|tar.gz|tgz>` (e.g. `avipack-1.2.0-x86_64-pc-windows-msvc.zip`, `avipack-1.2.0-aarch64-apple-darwin.tar.gz`); the OS and arch are matched by name tokens (`windows` / `linux` / `macos`, `darwin`, `apple`; `x86_64`, `amd64`, `x64` / `aarch64`, `arm64`; macOS `universal` matches both). The name must start with the identifier and contain the release version. `.tar.xz` is not supported
    - the archive holds the executable `avipack` / `avipack.exe` at any depth
    - next to it `<archive name>.minisig`, made with the minisign CLI's default trusted comment, which contains `file:<archive name>`. The updater requires that field to equal the downloaded name, and the name to carry the version, so a validly signed older archive can't be served as a newer release
- in the UI (`crates/app/src/update.rs`, the `UpdateService` seam like the deriver's; `CoreUpdates` is the real one, `StubUpdates` the test fake):
    - checks and downloads run as their own `Job` (off the UI thread, apart from the project's step, so a check never blocks reading or building)
    - the check on start runs once per start when "Check for updates on start" is on (Settings, default on). Its result is quiet: a found release shows as "Update to x.y.z" in the top bar; it never opens a dialog and a failure only shows in Settings
    - Settings › Updates: the setting, "Check now", this version, and what the last check said. A check that found a release opens the update dialog
    - a check that fails only because no updates are published for this build (`UpdateError::is_unavailable`: no release key, HTTP 404) is a muted note in Settings, never an error dialog or a message in the drawer; other failures show in the error colour there
    - the update dialog: version, the version the user has, release title and notes (plain text, scrolling), a link to the release page, "Install and restart" / "Later". Install is greyed while a project step runs (the restart would end it). While it downloads: a progress bar (MB received of the release's listed size) and Cancel, which stops before anything is replaced; then "Installing…", and the new version starts while this window closes. A download or install failure stays in the dialog, so it can be tried again
    - every `UpdateError` variant has its own Fluent message (`update-error-*`, `update::error_message`)
    - the download goes to `update/` in the app cache (doc/storage.md); the unpacked binary is removed after it replaced the executable
- install: the binary is unpacked to a folder the caller gives (the app cache), the running executable is replaced (`self-replace`, works on Windows while running), then the new one is started with the same arguments and the app closes. On macOS this replaces the binary inside the `.app`; with a signed bundle (see signing) that needs revisiting
- **private phase**: release assets of a private repo can't be downloaded without a token, and a token must never ship inside the app. Until the repo is public, either:
    - a separate public repo that only holds releases (source stays private), or
    - updates are installed by hand, and the updater is tested against a public test repo

    **Decided (2026-11-28): manual updates** while the repo is private; no separate releases repo for now. Testers install new builds by hand; the updater is tested end-to-end against a public test repo. `identity::GITHUB_URL` keeps pointing at the source repo, so update checks fail (HTTP 404) until it goes public, and then work without a code change. The UI shows a failed check as a quiet notice, not an error dialog. If a releases repo is wanted later, only that constant changes.

## signing
Unsigned apps get warnings from SmartScreen on Windows and are blocked by Gatekeeper on macOS until the user approves them in System Settings.
- **Windows** options: SignPath Foundation (free signing for open-source projects, needs an application), Azure Trusted Signing (Microsoft's service, roughly USD 10/month, eligibility depends on country/identity checks), or an OV certificate (a few hundred USD/year, hardware token or cloud HSM required). EV certificates no longer skip SmartScreen reputation.
- **macOS**: Apple Developer Program (USD 99/year) for a Developer ID certificate + notarization. No free route.
- **Linux**: no signing needed (AppImage / Flatpak / tarball).
- private phase: unsigned is fine. Before the public release: decide, with costs, which of these to use. Prices and eligibility need checking at that time.

## license
MIT for the app (decided; MPL-2.0 was considered). Things to keep in mind:
- MIT allows anyone, including closed forks and paid repacks, to reuse the code.
- binaries given to anyone (also testers) include the license texts of the Rust dependencies (e.g. collected with `cargo-about`)
- the Python scripts that run inside Blender use Blender's `bpy` API; the Blender Foundation considers such scripts GPL. Keep them in their own folder under GPL-2.0-or-later, the rest of the app stays MIT. They are separate programs run by Blender, so the Rust app is not affected.
- Painter scripts use Adobe's API; that's fine under MIT.
- Poiyomi, VRCFury and the VRChat SDK are not shipped, only their GUIDs and property names are referenced.
- the Bones preview's dance clips (`assets/animations/`, task 120) are embedded in the app but stay under their
  sources' terms, not MIT: converted from the CMU Graphics Lab Motion Capture Database (free for any use, with the
  credit line kept in `assets/animations/NOTICE.md`). Binaries carry that notice with the other license texts. Not
  used as sources (licenses unclear or not free): Mixamo, AIST++, LAFAN1, Bandai Namco, Motorica, store assets

## later / low priority: Quest (Android) variants
Assessment: medium effort, mostly reusing existing parts. Could be added as a variant type once the PC path works.
- **reused**: variants, decimation (heavier preset), VRCFury toggles, performance ranking (with VRChat's mobile limits)
- **new work**:
    - materials: VRChat's mobile shaders only (e.g. Toon Lit / Toon Standard); Poiyomi effects (masks, rim, glitter, outlines) are dropped, only base colour, normal, emission (and what the mobile shader supports) carry over
    - limits: much stricter triangles, materials, texture memory and PhysBones; the UI shows which ones fail
    - unity: the same `.unitypackage` contains the Quest prefab variant; the user switches the project to Android to upload it (VRChat expects PC and Quest from the same project)
- the shader list and limits must be checked against the VRChat docs when this is picked up
- **built in task 032** (checked against creators.vrchat.com on 2026-11-30: "Performance Ranks", updated
  2026-10-21; "Android Content Limitations", updated 2025-10-08; "Quest Content Optimization", updated 2026-10-07):
  a variant type (doc/config/targets_variants.md, Quest variants) with VRChat's `Toon Standard` mobile shader (doc/unity_formats.md,
  Quest materials), the mobile rank limits (doc/generation/build.md, performance rank), the textures' Android override
  (doc/app_control.md, import settings) and a decimation preset of about 10 000 triangles. Allowed avatar shaders
  on Android are the SDK's `VRChat/Mobile` ones only (Toon Standard, Standard Lite, Bumped Diffuse, Bumped Mapped
  Specular, Diffuse, Matcap Lit, Toon Lit, Particles Additive / Multiply; Toon Standard's outline version is PC
  only). Limits to keep in mind: an avatar above 10 MB after build compression can't be uploaded or worn on
  Android (5-8 MB advised; not estimated by the app); above the Poor PhysBone / contact / constraint limits all of
  them are removed; Poor and Very Poor avatars are hidden by default on mobile
