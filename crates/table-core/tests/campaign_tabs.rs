use table_core::campaign_panel::{PanelAction, PanelLayout, Tab};
use table_core::layout::SIDE_WIDTH;

#[test]
fn live_panel_leaves_the_palette_and_footer_accessible() {
    let layout = PanelLayout::new(1280.0, 720.0, Some(90.0), true);
    assert!((layout.bounds.x + layout.bounds.w - (1280.0 - SIDE_WIDTH)).abs() < f32::EPSILON);
    assert!(layout.bounds.y > 0.0);
    assert!(layout.bounds.y + layout.bounds.h <= layout.tab.y);
    assert!(layout.frame.y >= layout.bounds.y);
    assert!(layout.show.y + layout.show.h <= layout.bounds.y + layout.bounds.h);
}

#[test]
fn footer_routes_to_scenes_or_live_audio_from_every_tab() {
    let layout = PanelLayout::new(1280.0, 720.0, Some(90.0), true);
    for active in [
        None,
        Some(Tab::Scenes),
        Some(Tab::Audio),
        Some(Tab::Handouts),
    ] {
        let scenes = if active == Some(Tab::Scenes) {
            PanelAction::Close
        } else {
            PanelAction::Open(Tab::Scenes)
        };
        let hit = |rect: table_core::registry::TileRect| {
            layout.navigation(true, active, rect.x + 1.0, rect.y + 1.0)
        };
        assert_eq!(hit(layout.tab), Some(scenes));
        assert_eq!(hit(layout.audio), Some(PanelAction::LiveAudio));
        assert_eq!(hit(layout.close), active.map(|_| PanelAction::Close));
        assert_eq!(hit(layout.dismiss_preview), None);
        for (rect, tab) in layout
            .tabs
            .into_iter()
            .zip([Tab::Scenes, Tab::Handouts, Tab::Audio])
        {
            assert_eq!(hit(rect), active.map(|_| PanelAction::Open(tab)));
        }
    }
}
