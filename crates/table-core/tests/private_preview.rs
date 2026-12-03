use table_core::campaign_panel::PanelLayout;

#[test]
fn private_preview_keeps_the_scene_list_in_place() {
    for bars in [None, Some(90.0)] {
        let list = PanelLayout::new(1280.0, 720.0, bars, false);
        let selected = PanelLayout::new(1280.0, 720.0, bars, true);
        assert_eq!(selected.rows, list.rows);
        assert!(selected.frame.w > 0.0 && selected.frame.h > 0.0);
        assert!(selected.frame.x + selected.frame.w <= list.bounds.x);
    }
}
