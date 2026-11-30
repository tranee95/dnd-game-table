use table_core::edit::place_gate;
use table_core::grid::{CellPos, GridSize};
use table_core::light::{LightLevel, compute_scene_lightmap};
use table_core::menu::Command;
use table_core::pack::pack_from_ron;
use table_core::placement::{fits, ghost};
use table_core::scene::{Cell, CellKind, Rotation, Scene, ThemeId};
use table_core::tools::{Mode, ToolKind};
use table_core::walls::{WallAxis, wall_axis};

fn cell(scene: &mut Scene, x: u32, y: u32, kind: CellKind) {
    scene
        .set_cell(
            CellPos::new(x, y),
            Cell {
                kind,
                ..Cell::default()
            },
        )
        .unwrap();
}

#[test]
fn a_gate_takes_two_wall_cells_and_both_open_together() {
    let mut scene = Scene::new("gate", GridSize::new(8, 8).unwrap(), ThemeId(0));
    for x in 2..6 {
        cell(&mut scene, x, 3, CellKind::Wall);
    }
    let left = CellPos::new(3, 3);
    let right = CellPos::new(4, 3);
    assert!(place_gate(&mut scene, left));
    assert_eq!(scene.cell(left).unwrap().kind.opening(), Some(false));
    assert_eq!(scene.cell(right).unwrap().kind.opening(), Some(false));
    assert!(scene.toggle_door(right).unwrap());
    assert_eq!(scene.cell(left).unwrap().kind.opening(), Some(true));
    assert!(!scene.toggle_door(left).unwrap());
    assert_eq!(scene.cell(right).unwrap().kind.opening(), Some(false));
}

#[test]
fn enclosed_floors_are_dark_and_a_window_or_breach_lets_daylight_in() {
    let mut scene = Scene::new("room", GridSize::new(9, 9).unwrap(), ThemeId(0));
    for y in 1..8 {
        for x in 1..8 {
            let kind = if x == 1 || x == 7 || y == 1 || y == 7 {
                CellKind::Wall
            } else {
                CellKind::Floor
            };
            cell(&mut scene, x, y, kind);
        }
    }
    let inside = CellPos::new(2, 4);
    assert_eq!(
        compute_scene_lightmap(&scene, LightLevel::Bright, &[]).get(inside),
        LightLevel::Dark
    );
    for kind in [
        CellKind::Window,
        CellKind::Breach,
        CellKind::Door {
            open: true,
            secret: false,
        },
    ] {
        cell(&mut scene, 1, 4, kind);
        assert!(
            compute_scene_lightmap(&scene, LightLevel::Bright, &[]).get(inside) > LightLevel::Dark
        );
    }
}

#[test]
fn a_vertical_wall_has_one_orientation_over_its_whole_run() {
    let mut scene = Scene::new("wall", GridSize::new(8, 8).unwrap(), ThemeId(0));
    for y in 1..7 {
        cell(&mut scene, 4, y, CellKind::Wall);
    }
    for y in 1..7 {
        assert_eq!(wall_axis(&scene, CellPos::new(4, y)), WallAxis::Vertical);
    }
}

#[test]
fn hand_is_next_to_pointer_and_minimap_has_table_calibration() {
    let modes = ToolKind::Select.modes();
    assert!(
        modes
            .windows(2)
            .any(|pair| pair == [Mode::Pointer, Mode::Hand])
    );
    let panel = table_core::palette::PanelHit::TableLarger;
    assert_eq!(panel.calibration_command(), Some(Command::CellBigger));
}

#[test]
fn all_nature_props_can_overlap_and_watercraft_have_playable_footprints() {
    let pack = pack_from_ron(include_str!("../../../assets/packs/dndavid/pack.ron")).unwrap();
    let mut scene = Scene::new("forest", GridSize::new(16, 16).unwrap(), ThemeId(0));
    let pos = CellPos::new(3, 3);
    scene
        .add_object(pack.prop("stump").unwrap().place(pos, Rotation::R0))
        .unwrap();
    for prop in pack.props.iter().filter(|prop| prop.category == "nature") {
        assert!(fits(
            &scene,
            &pack.props,
            &ghost(&prop.place(pos, Rotation::R0)),
            prop.placement
        ));
    }
    let boat = pack.prop("rowboat").unwrap();
    assert_eq!((boat.width, boat.height), (2, 2));
    let ship = pack.prop("sailing_ship").unwrap();
    assert!(ship.width >= 10 && ship.height >= 4);
}
