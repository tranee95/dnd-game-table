//! The texture pack that ships in `assets/packs` must always load.

use std::fs;
use std::path::PathBuf;

use table_core::pack::{EFFECT_ART, pack_from_ron};

fn pack_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs/dndavid")
}

/// Width and height from a PNG header, without decoding the picture.
fn png_size(bytes: &[u8]) -> (u32, u32) {
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "not a PNG");
    let be = |i: usize| u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    (be(16), be(20))
}

#[test]
fn shipped_pack_is_valid_with_credits_and_whole_cell_tiles() {
    let dir = pack_dir();
    let text = fs::read_to_string(dir.join("pack.ron")).unwrap();
    let pack = pack_from_ron(&text).unwrap();
    assert_eq!(pack.themes.len(), 3, "bright, neutral and grim");
    let credits = fs::read_to_string(dir.join("CREDITS.md")).unwrap();
    assert!(credits.contains("DnDavid"));
    for m in &pack.materials {
        let bytes = fs::read(dir.join("textures").join(&m.file)).unwrap();
        let (w, h) = png_size(&bytes);
        assert_eq!(pack.check_tile(&m.file, w, h), Ok(()), "{}", m.file);
        assert!(credits.contains(&m.file), "{} has no credit line", m.file);
    }
}

#[test]
fn undergrowth_preview_matches_what_can_be_placed() {
    use table_core::grid::{CellPos, GridSize};
    use table_core::placement::{misplaced, undergrowth};
    use table_core::scene::{Scene, ThemeId};

    let pack = pack_from_ron(&fs::read_to_string(pack_dir().join("pack.ron")).unwrap()).unwrap();
    let grid = GridSize::new(17, 17).unwrap();
    let mut scene = Scene::new("wood", grid, ThemeId(0));
    let cells = table_core::edit::brush_cells(grid, CellPos::new(8, 8), 7);
    let preview = undergrowth(&scene, &pack, &cells);
    assert!(preview.len() > 2);
    for prop in preview {
        scene.add_object(prop).unwrap();
    }
    assert!(misplaced(&scene, &pack.props).is_empty());
    assert!(undergrowth(&scene, &pack, &cells).is_empty());
}

#[test]
fn shipped_props_exist_with_credits() {
    let dir = pack_dir();
    let pack = pack_from_ron(&fs::read_to_string(dir.join("pack.ron")).unwrap()).unwrap();
    assert!(pack.props.len() >= 25, "furniture, containers and trees");
    let credits = fs::read_to_string(dir.join("CREDITS.md")).unwrap();
    for p in &pack.props {
        let bytes = fs::read(dir.join("objects").join(&p.file)).unwrap();
        let (w, h) = png_size(&bytes);
        assert!(w > 0 && h > 0, "{}", p.file);
        assert!(
            credits.contains(&format!("objects/{}", p.file)),
            "{} has no credit line",
            p.file
        );
    }
}

#[test]
fn shipped_water_flows_and_floors_stand_still() {
    let dir = pack_dir();
    let pack = pack_from_ron(&fs::read_to_string(dir.join("pack.ron")).unwrap()).unwrap();
    assert!(pack.material("water").unwrap().flow);
    assert!(pack.material("swamp").unwrap().flow);
    assert!(!pack.material("wood_warm").unwrap().flow);
    // Water drawn inside a room is floor, so light falls on it and passes over it.
    for theme in &pack.themes {
        let flows = theme
            .floor
            .iter()
            .any(|id| pack.material(id).is_some_and(|m| m.flow));
        assert!(flows, "{} has no water to draw on the floor", theme.name);
    }
}

#[test]
fn shipped_fire_pictures_come_from_the_maps_with_credits() {
    let dir = pack_dir();
    let credits = fs::read_to_string(dir.join("CREDITS.md")).unwrap();
    for (look, file) in EFFECT_ART {
        let bytes = fs::read(dir.join("effects").join(file)).unwrap();
        let (w, h) = png_size(&bytes);
        assert!(w >= 32 && h >= 32, "{look:?} {file} is too small");
        assert!(
            credits.contains(&format!("effects/{file}")),
            "{file} has no credit line"
        );
    }
}

#[test]
fn tables_hold_small_props_and_the_demo_tavern_breaks_no_placing_rule() {
    use table_core::placement::{Placement, misplaced};
    let pack = pack_from_ron(&fs::read_to_string(pack_dir().join("pack.ron")).unwrap()).unwrap();
    let surface = |id: &str| pack.props.iter().find(|p| p.id == id).unwrap().surface;
    for table in [
        "table_round_red",
        "table_long",
        "table_wood_round",
        "bar_counter",
        "desk",
    ] {
        assert!(surface(table), "{table} holds mugs and candles");
    }
    assert!(!surface("barrel"));
    let desk = pack.props.iter().find(|p| p.id == "desk").unwrap();
    assert_eq!(
        desk.placement,
        Placement::AgainstWall,
        "a shelf stands by a wall"
    );
    let tavern = table_core::demo::demo_tavern();
    assert_eq!(misplaced(&tavern, &pack.props), []);
}
