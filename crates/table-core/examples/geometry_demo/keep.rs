//! Use the same authored plan for the acceptance tests, export and starting library.
#![allow(clippy::unwrap_used)]
use table_core::{
    demo::starter::{PACKS, append_pack},
    pack::{TexturePack, pack_from_ron},
    scene::Scene,
};

pub fn catalog() -> TexturePack {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs");
    let load = |folder: &str| {
        pack_from_ron(&std::fs::read_to_string(root.join(folder).join("pack.ron")).unwrap())
            .unwrap()
    };
    let mut pack = load("dndavid");
    for folder in PACKS {
        append_pack(&mut pack, load(folder)).unwrap();
    }
    pack
}

#[cfg(test)]
pub fn session(scene: Scene) -> table_core::session::Session {
    use table_core::{
        calibration::Calibration,
        session::Session,
        viewport::{ScreenSize, Viewport},
    };
    Session::new(
        scene,
        Viewport::new(
            ScreenSize {
                width_px: 1920,
                height_px: 1080,
            },
            Calibration::default(),
        ),
    )
}

pub fn build(pack: &TexturePack) -> Scene {
    table_core::demo::starter::watchwell(pack).unwrap()
}
