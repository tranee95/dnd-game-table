use std::env;
use std::path::Path;

#[expect(
    clippy::print_stdout,
    reason = "Cargo reads build directives from stdout"
)]
fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return;
    }

    let resource = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/branding/app-icon.res");
    println!("cargo:rerun-if-changed={}", resource.display());
    println!("cargo:rustc-link-arg-bin=dnd-table={}", resource.display());
}
