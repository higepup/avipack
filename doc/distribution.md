# distribution
Naming, updates, signing, license, and scope notes for later.

## naming
Working name: **Avipack** (crate/binary `avipack`; crates.io name free as of 2026-11-28).
The name must be easy to change, so it lives in one place:
- one `identity` module (or `app.toml` read at build time) with: display name, identifier (`avipack`), bundle id (`<org>.avipack`), GitHub owner/repo for updates
- everything else derives from it: window title, storage folders (storage.md), Unity folder `Assets/<Display name>/<avatar>`, Resonite slot names, package file names, `.ftl` strings (the name is a Fluent variable, never typed into translations)
- **never derived from the name**: Unity GUIDs (derived from a fixed namespace UUID + avatar + path), project ids, config keys. Otherwise renaming the app would make reimports duplicate assets instead of overwriting them
- after a rename, the app looks for the old storage folders once and moves them (the old identifier is kept in a list of previous names)

## updates
A core feature. The app checks GitHub releases, downloads the release for its OS, verifies it and replaces itself (Rust: e.g. the `self_update` crate, or `axoupdater` if releases are built with cargo-dist).
- this is the only network access the app has; dependency data (Poiyomi, VRCFury, SDK) still ships with each release (offline)
- checks on start (can be turned off in settings) and from a "check for updates" button; installing always needs the user's click
- the downloaded file is verified against a signature published with the release (e.g. minisign/zipsign key built into the app), not only HTTPS
- shows the release notes before installing
- **private phase**: release assets of a private repo can't be downloaded without a token, and a token must never ship inside the app. Until the repo is public, either:
    - a separate public repo that only holds releases (source stays private), or
    - updates are installed by hand, and the updater is tested against a public test repo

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

## later / low priority: Quest (Android) variants
Assessment: medium effort, mostly reusing existing parts. Could be added as a variant type once the PC path works.
- **reused**: variants, decimation (heavier preset), VRCFury toggles, performance ranking (with VRChat's mobile limits)
- **new work**:
    - materials: VRChat's mobile shaders only (e.g. Toon Lit / Toon Standard); Poiyomi effects (masks, rim, glitter, outlines) are dropped, only base colour, normal, emission (and what the mobile shader supports) carry over
    - limits: much stricter triangles, materials, texture memory and PhysBones; the UI shows which ones fail
    - unity: the same `.unitypackage` contains the Quest prefab variant; the user switches the project to Android to upload it (VRChat expects PC and Quest from the same project)
- the shader list and limits must be checked against the VRChat docs when this is picked up
