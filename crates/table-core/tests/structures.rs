#![allow(clippy::unwrap_used)]

use table_core::edit::{place_gate, place_window};
use table_core::files::{
    CAMPAIGN_FORMAT, SCENE_FORMAT, campaign_from_ron, scene_from_ron, scene_to_ron,
};
use table_core::grid::{CellPos, GridSize};
use table_core::pack::pack_from_ron;
use table_core::scene::{Cell, CellKind, Scene, ThemeId};

#[test]
fn older_files_keep_player_images_and_new_structures_survive_saving() {
    let scene = scene_from_ron(include_str!("fixtures/scene_with_image_v4.ron")).unwrap();
    assert_eq!(scene.image_board.as_ref().unwrap().markers(), &[[0, 0]]);
    let campaign = campaign_from_ron(include_str!("fixtures/campaign_with_image_v4.ron")).unwrap();
    assert_eq!(campaign.scenes()[0].scene.image_board, scene.image_board);
    assert_eq!((SCENE_FORMAT, CAMPAIGN_FORMAT), (18, 23));

    let mut scene = Scene::new("structures", GridSize::new(3, 1).unwrap(), ThemeId(0));
    let window = CellPos::new(0, 0);
    let gate = CellPos::new(1, 0);
    assert!(!place_window(&mut scene, window));
    for cell in [window, gate, CellPos::new(2, 0)] {
        scene
            .set_cell(
                cell,
                Cell {
                    kind: CellKind::Wall,
                    look: 2,
                    ..Cell::default()
                },
            )
            .unwrap();
    }
    let wall = scene.cell(window);
    assert!(place_window(&mut scene, window));
    assert_eq!(scene.terrain_cell(window), wall);
    assert!(scene.blocks_at(window).movement);
    assert!(!scene.blocks_at(window).light);
    assert!(place_gate(&mut scene, gate));
    assert!(scene.blocks_at(gate).movement);
    assert!(scene.toggle_door(gate).unwrap());
    assert!(!scene.blocks_at(gate).movement);
    assert_eq!(
        scene_from_ron(&scene_to_ron(&scene).unwrap()).unwrap(),
        scene
    );
}

#[test]
fn original_gate_and_boat_migrate_to_format_five() {
    let scene = scene_from_ron(include_str!("fixtures/scene_v4.ron")).unwrap();
    assert_eq!(
        scene.cell(CellPos::new(3, 1)).unwrap().kind,
        CellKind::Gate { open: true }
    );
    assert_eq!(scene.objects()[0].footprint(), (2, 2));
    let campaign = campaign_from_ron(include_str!("fixtures/campaign_v4.ron")).unwrap();
    assert_eq!(
        campaign.scenes()[0]
            .scene
            .cell(CellPos::new(0, 0))
            .unwrap()
            .kind,
        CellKind::Gate { open: false }
    );
}

#[test]
fn the_pack_includes_a_bridge_and_both_paintable_surfaces() {
    let pack = pack_from_ron(include_str!("../../../assets/packs/dndavid/pack.ron")).unwrap();
    assert!(pack.prop("wood_bridge").is_some());
    for id in ["road_stone", "trail_dirt"] {
        assert!(
            pack.catalog(CellKind::Void)
                .iter()
                .any(|(_, _, material)| material.id == id)
        );
    }
}

#[test]
fn a_route_can_cross_water_only_where_a_bridge_spans_it() {
    use table_core::calibration::Calibration;
    use table_core::grid::GridSize;
    use table_core::menu::Command;
    use table_core::scene::{Scene, ThemeId};
    use table_core::session::Session;
    use table_core::viewport::{ScreenSize, Viewport};

    let pack = pack_from_ron(include_str!("../../../assets/packs/dndavid/pack.ron")).unwrap();
    let grid = GridSize::new(5, 1).unwrap();
    let mut scene = Scene::new("crossing", grid, ThemeId(0));
    for x in 1..4 {
        scene
            .set_cell(
                CellPos::new(x, 0),
                Cell {
                    look: 2,
                    ..Cell::default()
                },
            )
            .unwrap();
    }
    let screen = ScreenSize {
        width_px: 1280,
        height_px: 720,
    };
    let mut session = Session::new(scene, Viewport::new(screen, Calibration::default()));
    let from = CellPos::new(0, 0);
    let to = CellPos::new(4, 0);
    session.apply(Some(&pack), Command::RoutePoint(from));
    session.apply(Some(&pack), Command::RoutePoint(to));
    assert_eq!(session.route_unreachable, Some(to));
    let bridge = pack
        .props
        .iter()
        .position(|prop| prop.id == "wood_bridge")
        .unwrap();
    session.apply(Some(&pack), Command::ChooseProp(bridge));
    session.apply(Some(&pack), Command::PlacePropAt(CellPos::new(1, 0)));
    session.apply(Some(&pack), Command::RoutePoint(to));
    assert_eq!(session.route_unreachable, None);
    assert_eq!(session.route_feet(), 20);
}
