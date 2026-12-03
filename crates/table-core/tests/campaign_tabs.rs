use table_core::campaign_panel::PanelLayout;
use table_core::layout::SIDE_WIDTH;

#[test]
fn live_panel_leaves_the_palette_and_footer_accessible() {
    let layout = PanelLayout::new(1280.0, 720.0, true);
    assert_eq!(layout.bounds.x + layout.bounds.w, 1280.0 - SIDE_WIDTH);
    assert!(layout.bounds.y > 0.0);
    assert!(layout.bounds.y + layout.bounds.h <= layout.tab.y);
    assert!(layout.frame.y >= layout.bounds.y);
    assert!(layout.show.y + layout.show.h <= layout.bounds.y + layout.bounds.h);
}
