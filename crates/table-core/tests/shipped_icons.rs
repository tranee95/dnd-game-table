//! Every ribbon icon comes from the icon pack that ships in `assets/packs`, with credits.

use std::fs;
use std::path::PathBuf;

use table_core::ribbon::{ICON_PACK, Icon, icon_file};

fn pack_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(ICON_PACK)
}

#[test]
fn every_ribbon_icon_is_a_credited_svg_of_the_shipped_pack() {
    let dir = pack_dir();
    let credits = fs::read_to_string(dir.join("CREDITS.md")).unwrap();
    assert!(credits.contains("CC BY 3.0"));
    assert!(credits.contains("Icons made by"));
    assert!(dir.join("license.txt").is_file());
    for icon in Icon::ALL {
        let file = icon_file(icon);
        let svg = fs::read_to_string(dir.join("icons").join(file))
            .unwrap_or_else(|e| panic!("{icon:?}: {file}: {e}"));
        assert!(svg.starts_with("<svg"), "{icon:?}: {file}");
        assert!(svg.contains("<path"), "{icon:?}: {file}");
        assert!(
            credits.contains(file),
            "{icon:?}: {file} is not in CREDITS.md"
        );
    }
}

#[test]
fn the_whole_pack_ships() {
    let count = fs::read_dir(pack_dir().join("icons")).unwrap().count();
    assert!(count > 4000, "only {count} icons");
}
