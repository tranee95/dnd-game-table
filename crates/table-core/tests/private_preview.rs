use table_core::campaign_panel::PanelLayout;

#[test]
fn private_preview_keeps_the_scene_list_in_place() {
    let list = PanelLayout::new(1280.0, 720.0, false);
    let selected = PanelLayout::new(1280.0, 720.0, true);
    assert_eq!(selected.rows, list.rows);
    assert!(selected.frame.w > 0.0 && selected.frame.h > 0.0);
    assert!(selected.frame.x + selected.frame.w <= list.bounds.x);
}

#[test]
fn picture_and_controls_fit_the_map_beside_the_list() {
    use table_core::campaign_panel::PrivatePreviewLayout;
    use table_core::handouts::PanelLayout as Handouts;
    use table_core::layout::EditorLayout;

    for (width,height,bar_bottom) in [(420.0,448.0,218.0),(1280.0,720.0,98.0)] {
        let map = EditorLayout::new(width,height,bar_bottom).map;
        let scene_list = PanelLayout::new(width,height,false).bounds;
        let handout_list = Handouts::new(width,height,false).panel;
        for list in [scene_list,handout_list] {
            let preview = PrivatePreviewLayout::in_workspace(map,list.x);
            for r in [preview.frame,preview.close,preview.show] {
                assert!(r.x >= map.x && r.x+r.w <= list.x && r.y >= map.y && r.y+r.h <= map.y+map.h);
            }
            assert!(preview.frame.w >= 112.0 && preview.show.w >= 112.0);
            assert!(preview.frame.h >= 64.0);
        }
    }
}

#[test]
fn entry_outline_uses_square_cells_and_the_calibrated_rotated_view() {
    use table_core::calibration::Calibration;
    use table_core::campaign_panel::map_and_player_frame;
    use table_core::grid::GridSize;
    use table_core::registry::TileRect;
    use table_core::viewport::{Viewport, ScreenSize};
    let bounds = TileRect { x: 20.0,y:40.0,w:600.0,h:300.0 };
    let grid = GridSize::new(1000,5).unwrap();
    let mut viewport = Viewport::new(ScreenSize { width_px:640,height_px:320 },Calibration::default());
    let (map,outline) = map_and_player_frame(bounds, grid, viewport);
    assert!((map.h-3.0).abs()<0.001);
    assert!((outline.w-6.0).abs()<0.001);
    viewport.turn_clockwise(grid);
    let (_,rotated) = map_and_player_frame(bounds, grid, viewport);
    assert!((rotated.w-3.0).abs()<0.001);
    viewport.set_calibration(Calibration::from_measured_px(32.0).unwrap(),grid);
    let (_,scaled) = map_and_player_frame(bounds, grid, viewport);
    assert_eq!(scaled,outline);
    let (small,full) = map_and_player_frame(bounds,GridSize::new(2,1).unwrap(),viewport);
    assert_eq!(small,full);
}
