use table_core::campaign::Campaign;
use table_core::files::{campaign_from_ron, campaign_to_ron, scene_from_ron, scene_to_ron};
use table_core::image_board::{ImageBoard, ImageView};
use table_core::scene::Scene;

#[test]
fn format_two_loads_with_no_image() {
    assert!(old_scene().image_board.is_none());
    let campaign = campaign_from_ron(include_str!("fixtures/campaign_v2.ron")).unwrap();
    assert!(campaign.scenes()[0].scene.image_board.is_none());
}

fn old_scene() -> Scene {
    scene_from_ron(include_str!("fixtures/scene_v2.ron")).unwrap()
}

#[test]
fn image_and_player_markers_survive_scene_and_campaign_saves() {
    let mut scene = old_scene();
    let mut board = ImageBoard::new(vec![0, 128, 255], [4000, 2000]).unwrap();
    assert!(board.add_marker([3999, 1999]));
    assert!(!board.add_marker([4000, 0]));
    assert!(!board.add_marker([3999, 1999]));
    scene.image_board = Some(board);
    let serialized = scene_to_ron(&scene).unwrap();
    assert!(serialized.contains("format: 3"));
    assert_eq!(scene_from_ron(&serialized).unwrap(), scene);
    let mut campaign = Campaign::new("Test");
    campaign.add_scene_copy(&scene, None);
    let serialized = campaign_to_ron(&campaign).unwrap();
    assert!(serialized.contains("format: 3"));
    assert_eq!(campaign_from_ron(&serialized).unwrap(), campaign);
}

#[test]
fn zoom_keeps_the_selected_pixel_and_clips_offscreen_markers() {
    let size = [4000, 2000];
    let screen = [800.0, 600.0];
    let at = [550.0, 300.0];
    let mut view = ImageView::default();
    let fitted = view.frame(size, screen);
    assert_eq!(fitted.pixel_at([400.0, 20.0]), None);
    assert_eq!(fitted.pixel_at(at), Some([2750, 1000]));

    view.zoom_at(size, screen, at, 4.0);
    let zoomed = view.frame(size, screen);
    assert_eq!(zoomed.pixel_at(at), fitted.pixel_at(at));
    assert_eq!(zoomed.marker_at([100, 100]), None);
    assert!(zoomed.marker_at([2750, 1000]).is_some());

    view.pan(size, screen, [100_000.0, 0.0]);
    assert_eq!(view.frame(size, screen).pixel_at([0.0, 300.0]).unwrap()[0], 0);
}
