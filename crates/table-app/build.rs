use std::env;
use std::path::Path;

fn main() {
    let version = env!("CARGO_PKG_VERSION");
    let display = version
        .strip_suffix("-alpha.1")
        .map_or_else(|| version.to_owned(), |base| format!("{base}a"));
    println!("cargo:rustc-env=DND_RELEASE_TAG={display}");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return;
    }

    let resource = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/branding/app-icon.res");
    println!("cargo:rerun-if-changed={}", resource.display());
    println!("cargo:rustc-link-arg-bin=dnd-table={}", resource.display());
}
