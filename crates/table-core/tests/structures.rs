#![allow(clippy::unwrap_used)]

use table_core::edit::{place_gate, place_window};
use table_core::files::{
    CAMPAIGN_FORMAT, SCENE_FORMAT, campaign_from_ron, scene_from_ron, scene_to_ron,
};
use table_core::grid::CellPos;
use table_core::pack::pack_from_ron;
use table_core::scene::{Cell, CellKind};

#[test]
fn older_files_keep_player_images_and_new_structures_survive_saving() {
    let mut scene = scene_from_ron(include_str!("fixtures/scene_v3.ron")).unwrap();
    assert_eq!(scene.image_board.as_ref().unwrap().markers(), &[[0, 0]]);
    let campaign = campaign_from_ron(include_str!("fixtures/campaign_v3.ron")).unwrap();
    assert_eq!(campaign.scenes()[0].scene.image_board, scene.image_board);
    assert_eq!((SCENE_FORMAT, CAMPAIGN_FORMAT), (4, 4));

    let window = CellPos::new(0, 0);
    let gate = CellPos::new(1, 0);
    assert!(!place_window(&mut scene, window));
    for cell in [window, gate] {
        scene
            .set_cell(
                cell,
                Cell {
                    kind: CellKind::Wall,
                    ..Cell::default()
                },
            )
            .unwrap();
    }
    assert!(place_window(&mut scene, window));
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
