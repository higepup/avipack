//! Puts the app icon and the version info into the Windows executable (doc/distribution.md, app icon). Does nothing
//! for other targets.
//!
//! Without a resource compiler (`rc.exe` of the Windows SDK, `llvm-rc` or `windres`) the build goes on with a
//! warning and the exe has no icon; with `AVIPACK_REQUIRE_ICON` set, as for releases, it fails instead.

#[allow(dead_code)]
#[path = "../core/src/identity.rs"]
mod identity;

const ICON: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/icon/icon.ico");

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../core/src/identity.rs");
    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rerun-if-env-changed=AVIPACK_REQUIRE_ICON");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let result = winresource::WindowsResource::new()
        .set_icon(ICON) // as resource 1, which `src/icon.rs` loads
        .set_language(0x0409) // English (United States)
        .set("ProductName", identity::DISPLAY_NAME)
        .set("FileDescription", identity::DISPLAY_NAME)
        .compile_for(identity::IDENTIFIER);
    if let Err(error) = result {
        assert!(
            std::env::var_os("AVIPACK_REQUIRE_ICON").is_none(),
            "the exe's icon can't be embedded: {error}"
        );
        println!("cargo:warning=the exe is built without its icon: {error}");
    }
}
