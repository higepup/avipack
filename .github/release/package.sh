#!/usr/bin/env bash
# Builds the release binary for one target and packs it the way the updater expects (doc/release.md).
#
#   .github/release/package.sh <version> <target>
#
# <target>: x86_64-pc-windows-msvc | x86_64-unknown-linux-gnu | universal-apple-darwin (any other Rust target
# triple also works; Windows targets give a .zip, Apple targets a zipped .app, everything else a .tar.gz).
# Writes dist/<identifier>-<version>-<target>.<zip|tar.gz>. Needs cargo-about; on Windows 7-Zip (`7z`),
# on macOS both Apple Rust targets (aarch64-apple-darwin, x86_64-apple-darwin) for the universal binary.
# Signing happens later, in a job without the build (see .github/workflows/release.yml).
set -euo pipefail

[ $# -eq 2 ] || { echo "usage: $0 <version> <target>" >&2; exit 2; }
version=$1
target=$2
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"

# Names come from the identity module (doc/distribution.md, naming), never typed here.
identity=crates/core/src/identity.rs
const() { sed -n "s/^pub const $1: &str = \"\(.*\)\";\$/\1/p" "$identity"; }
display=$(const DISPLAY_NAME)
id=$(const IDENTIFIER)
org=$(const ORGANIZATION)
for v in display id org; do
  [ -n "${!v}" ] || { echo "error: could not read $v from $identity" >&2; exit 1; }
done

workspace_version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"$/\1/p' Cargo.toml)
if [ "$version" != "$workspace_version" ]; then
  echo "error: version $version does not match the workspace version $workspace_version in Cargo.toml" >&2
  exit 1
fi

name="$id-$version-$target"
dist="$root/dist"
stage="$dist/stage/$name"
rm -rf "$stage" "$dist/$name".*
mkdir -p "$stage"

# The cargo binary (crates/app/Cargo.toml) must carry the identifier: the updater looks for `<identifier>[.exe]`.
build() {
  cargo build --release --locked -p avipack --target "$1"
}
case "$target" in
  *-windows-*)
    # Static CRT, so the exe runs without the Visual C++ redistributable.
    # A release without its icon is an error (crates/app/build.rs).
    AVIPACK_REQUIRE_ICON=1 RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+crt-static" build "$target"
    bin="target/$target/release/$id.exe"
    ;;
  universal-apple-darwin)
    build aarch64-apple-darwin
    build x86_64-apple-darwin
    bin="target/universal-apple-darwin/$id"
    mkdir -p "$(dirname "$bin")"
    lipo -create -output "$bin" "target/aarch64-apple-darwin/release/$id" "target/x86_64-apple-darwin/release/$id"
    ;;
  *)
    build "$target"
    bin="target/$target/release/$id"
    ;;
esac
[ -f "$bin" ] || { echo "error: $bin not built; does the cargo binary name match identity::IDENTIFIER ($id)?" >&2; exit 1; }

# License texts: the app (MIT), the Blender scripts (GPL), every Rust dependency (cargo-about).
licenses() {
  cp LICENSE "$1/LICENSE.txt"
  cp scripts/blender/LICENSE "$1/LICENSE-blender-scripts.txt"
  cargo about generate --locked --fail -c .github/release/about.toml \
    -o "$1/THIRD-PARTY-LICENSES.html" .github/release/about.hbs
}

case "$target" in
  *-windows-*)
    cp "$bin" "$stage/"
    licenses "$stage"
    archive="$name.zip"
    # 7-Zip writes `/` separators; Windows PowerShell 5.1's Compress-Archive writes `\`, which the updater's
    # zip reader would not see as folders.
    (cd "$dist/stage" && 7z a -tzip -mx=9 "$dist/$archive" "$name" >/dev/null)
    ;;
  *-apple-darwin)
    app="$stage/$display.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    cp "$bin" "$app/Contents/MacOS/$id"
    chmod 755 "$app/Contents/MacOS/$id"
    cp assets/icon/icon.icns "$app/Contents/Resources/$id.icns"
    licenses "$app/Contents/Resources"
    cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleDisplayName</key><string>$display</string>
  <key>CFBundleExecutable</key><string>$id</string>
  <key>CFBundleIconFile</key><string>$id</string>
  <key>CFBundleIdentifier</key><string>$org.$id</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>$display</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
    archive="$name.zip"
    # ditto keeps the bundle's permissions and structure; the zip holds only <Display name>.app.
    ditto -c -k --keepParent "$app" "$dist/$archive"
    ;;
  *)
    cp "$bin" "$stage/"
    chmod 755 "$stage/$id"
    licenses "$stage"
    archive="$name.tar.gz"
    tar -C "$dist/stage" -czf "$dist/$archive" "$name"
    ;;
esac

rm -rf "$dist/stage"
echo "$dist/$archive"
