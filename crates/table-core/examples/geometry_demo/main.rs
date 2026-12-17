//! Run from the workspace root. This writes a QA copy, never a library scene.
mod keep;

fn main() -> std::io::Result<()> {
    let scene = keep::build(&keep::catalog());
    let text = table_core::files::scene_to_ron(&scene)
        .map_err(|err| std::io::Error::other(format!("{err:?}")))?;
    let dir = std::path::Path::new("target/qa/geometry-71");
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join("watchwell.ron"), text)
}
