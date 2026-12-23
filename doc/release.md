# release builds
How releases are built, signed and published. What the updater expects from them is in distribution.md
(updates); this file is the release side of that contract.

## what a release contains
A version tag `vX.Y.Z` runs `.github/workflows/release.yml`, which creates a **draft** GitHub release with:

| OS | Asset | Contents |
| --- | --- | --- |
| Windows x64 | `avipack-X.Y.Z-x86_64-pc-windows-msvc.zip` | `avipack-X.Y.Z-x86_64-pc-windows-msvc/avipack.exe` (static CRT, no VC++ redistributable needed) + license files |
| Linux x64 | `avipack-X.Y.Z-x86_64-unknown-linux-gnu.tar.gz` | `avipack-X.Y.Z-x86_64-unknown-linux-gnu/avipack` + license files; built on Ubuntu 22.04, so glibc 2.35 or newer |
| macOS (Apple silicon + Intel) | `avipack-X.Y.Z-universal-apple-darwin.zip` | `Avipack.app` with one universal binary in `Contents/MacOS/avipack`, the icon and license files in `Contents/Resources` |

Each archive has a `<archive name>.minisig` next to it. License files in every archive:
- `LICENSE.txt`: the app (MIT)
- `LICENSE-blender-scripts.txt`: the Blender scripts (GPL-2.0-or-later, see distribution.md, license)
- `THIRD-PARTY-LICENSES.html`: every Rust dependency, made by `cargo-about` from `.github/release/about.toml`
  (accepted licenses, all release targets) and `.github/release/about.hbs` (the page template)

All names come from `avipack_core::identity` (`package.sh` reads the constants from `identity.rs`): the
identifier in file names, the display name of the `.app`, the bundle id `<org>.<identifier>` in `Info.plist`.

The icon (distribution.md, app icon) is inside the Windows exe and the macOS bundle; the Windows build fails if it can't
be embedded.

Not produced: an AppImage (the updater replaces its own executable, which can't be done inside a read-only AppImage
mount; the tarball is enough for now), installers, `.dmg`, a Linux `.desktop` file, Linux/Windows ARM builds, OS code signing
(distribution.md, signing). Unsigned builds get SmartScreen / Gatekeeper warnings.

## workflow
`release.yml` jobs, in order:
1. **version**: the tag without `v` must equal `[workspace.package] version` in `Cargo.toml`; a tag with `-`
   (`v1.2.0-rc.1`) makes a pre-release (the updater skips those). Also fails while `RELEASE_PUBLIC_KEY` is not set.
2. **build** (one job per OS): `.github/release/package.sh <version> <target>` builds with `--locked`, generates the
   license page and packs the archive. No secrets in these jobs.
3. **sign** (Ubuntu): downloads the three archives, signs each with the Ubuntu `minisign` package and the
   secret key, then verifies every signature against the public key in `crates/core/src/update/mod.rs` and checks
   that its trusted comment names `file:<archive name>`. This job runs no cargo or build code, so dependency build
   scripts never run next to the key.
4. **publish**: `gh release create <tag> --draft --generate-notes` with the archives and signatures.

The draft is checked by hand (notes, assets) and then published. Only published releases are seen by the updater.

`.github/workflows/ci.yml` runs on every push and pull request: fmt, build, test and clippy (`-D warnings`) on
Windows, Ubuntu 22.04 and macOS, and a `licenses` job that runs cargo-about, so a dependency under a license not
in `about.toml` fails at once rather than at release time. Add a license to `accepted` only after checking that it
allows shipping in an MIT binary. A license that fits only one crate goes in a per-crate table instead (now: `option-ext`, MPL-2.0, pulled in by `directories`).

## updater key (one-time setup)
The updater checks minisign signatures (distribution.md, updates). The key pair is made once, on the release
owner's machine; the secret key never goes into the repository.

1. Install minisign: `winget install jedisct1.minisign`, `scoop install minisign`, `brew install minisign` or
   `apt install minisign`.
2. Create the pair outside the repository:
   ```
   minisign -G -p avipack.pub -s avipack.key
   ```
   It asks for a password (recommended). `-W` creates a key without one.
3. Back up `avipack.key` and its password somewhere safe (password manager). If the key is lost, installed apps
   can't verify new releases any more and have to be updated by hand once to a build with a new key.
4. Put the public key into the app: the second line of `avipack.pub` (the base64 line, not the comment) becomes
   `pub const RELEASE_PUBLIC_KEY: Option<&str> = Some("RW...");` in `crates/core/src/update/mod.rs`. Keep it on
   one line in exactly this form: `.github/release/public-key.sh` reads it from there.
5. Add the repository secrets (Settings > Secrets and variables > Actions, or with the GitHub CLI):
   ```
   gh secret set MINISIGN_SECRET_KEY < avipack.key
   gh secret set MINISIGN_PASSWORD
   ```
   `MINISIGN_SECRET_KEY` is the whole key file (both lines). `MINISIGN_PASSWORD` is only needed when the key has a
   password; it is passed to `minisign` on stdin. Optionally put both into a GitHub environment (e.g. `release`)
   with required reviewers, and add `environment: release` to the `sign` job.

## cutting a release
1. Set the new version in `Cargo.toml` (`[workspace.package] version`), run `cargo build` so `Cargo.lock` follows,
   and commit (e.g. "Release 1.2.0").
2. Tag and push the tag:
   ```
   git tag v1.2.0
   git push origin v1.2.0
   ```
3. Wait for the Release workflow; open the draft release, write or check the notes (the updater shows them before
   installing), check that it has 3 archives + 3 `.minisig` files, then publish it.
4. A failed run: fix, delete the tag (`git push --delete origin v1.2.0`, `git tag -d v1.2.0`) and any draft it
   left, then tag again. Never reuse a version number that was published.

## building locally
```
bash .github/release/package.sh 0.1.0 x86_64-pc-windows-msvc
```
Needs `cargo install cargo-about --locked --features cli`; on Windows 7-Zip on the `PATH` (`7z`), on macOS both
Apple Rust targets for the universal build. Writes `dist/` (ignored by git). Signing a local build by hand:
`minisign -S -s avipack.key -m dist/<archive>` (run with the archive's folder as the current directory or with
the plain file name, so the trusted comment holds just the file name).

## open
- **private phase**: release assets of a private repository can't be downloaded by the updater (distribution.md,
  updates). Decided: manual updates until the repository is public, no separate releases repository. If one is
  chosen later, the `publish` job needs a token for it (a
  fine-grained token with contents write access to that repository only, as a secret), `--repo <owner>/<releases>`
  and, since the tag lives in the source repository, `--target`/no `--verify-tag`; `identity::GITHUB_URL`
  changes to that repository.
- macOS: the updater replaces the binary inside the `.app`; once the bundle is code-signed this needs revisiting
  (distribution.md, signing).
