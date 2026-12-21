use table_core::campaign_panel::{PanelAction, PanelLayout, Tab};
use table_core::layout::{EditorLayout, SIDE_WIDTH};

#[test]
fn live_panel_leaves_the_palette_and_footer_accessible() {
    let layout = PanelLayout::new(1280.0, 720.0, Some(90.0), true);
    assert!((layout.bounds.x + layout.bounds.w - 1280.).abs() < 0.01);
    assert!(layout.bounds.w > 0. && layout.bounds.x >= SIDE_WIDTH);
    assert!(layout.preview.frame.x >= SIDE_WIDTH);
    assert!(layout.preview.frame.x + layout.preview.frame.w <= layout.bounds.x);
    assert!(layout.bounds.y > 0.0);
    let editor = EditorLayout::new(1280., 720., 90.);
    assert!(layout.bounds.y + layout.bounds.h <= editor.status.y);
    assert!(layout.body.y + layout.body.h <= editor.status.y);
    assert!(layout.preview.frame.y >= layout.bounds.y);
    assert!(layout.preview.show.y + layout.preview.show.h <= layout.bounds.y + layout.bounds.h);
}

#[test]
fn footer_routes_to_scenes_or_live_audio_from_every_tab() {
    let layout = PanelLayout::new(1280.0, 720.0, Some(90.0), true);
    for (active, scenes) in [
        (None, PanelAction::Open(Tab::Scenes)),
        (Some(Tab::Scenes), PanelAction::Close),
        (Some(Tab::Audio), PanelAction::Close),
        (Some(Tab::Handouts), PanelAction::Close),
    ] {
        let hit = |rect: table_core::registry::TileRect| {
            layout.navigation(true, active, rect.x + 1.0, rect.y + 1.0)
        };
        assert_eq!(hit(layout.tab), Some(scenes));
        assert_eq!(hit(layout.audio), Some(PanelAction::LiveAudio));
        assert_eq!(hit(layout.close), active.map(|_| PanelAction::Close));
        assert_eq!(hit(layout.preview.close), None);
        for (rect, tab) in layout
            .tabs
            .into_iter()
            .zip([Tab::Scenes, Tab::Handouts, Tab::Audio])
        {
            assert_eq!(hit(rect), active.map(|_| PanelAction::Open(tab)));
        }
    }
}

#[test]
fn short_dock_pages_keep_each_control_reachable_below_wrapped_tools() {
    let layout = |page| PanelLayout::with_page(420.0, 448.0, Some(238.0), true, page);
    let first = layout(0);
    assert!(first.last_page > 0);
    let on_a_page = |get: fn(&PanelLayout) -> table_core::registry::TileRect| {
        (0..=first.last_page).any(|page| {
            let dock = layout(page);
            dock.body.contains_rect(get(&dock))
        })
    };
    assert!(on_a_page(|dock| dock.search));
    assert!(on_a_page(|dock| dock.row(0).0));
    for page in 0..=first.last_page {
        assert_eq!(layout(page).preview.frame, first.preview.frame);
        assert_eq!(layout(page).preview.show, first.preview.show);
    }
    assert!(on_a_page(|dock| table_core::handouts::PanelLayout::within(
        dock.content
    )
    .row(0)));
    for page in 0..first.last_page {
        let dock = layout(page);
        assert_eq!(
            dock.navigation(true, Some(Tab::Audio), dock.page_down.x, dock.page_down.y),
            Some(PanelAction::BodyPage(page + 1))
        );
    }
}

#[test]
fn scene_names_fit_between_the_drag_handle_today_marker_and_action() {
    for (w, bars) in [(420.0, None), (1280.0, None), (1280.0, Some(124.0))] {
        let dock = PanelLayout::new(w, 720.0, bars, false);
        let (row, drag, action) = dock.row(1);
        for (reorder, today) in [(true, true), (false, true), (false, false)] {
            let (title, marker) = dock.row_labels(1, reorder, today);
            assert!(row.contains_rect(title));
            assert!(dock.body.contains_rect(title));
            assert!(title.w > 0.0);
            assert!(title.x >= if reorder { drag.x + drag.w } else { row.x });
            assert!(title.x + title.w <= marker.map_or(action.x, |m| m.x) + 0.01);
            assert_eq!(marker.is_some(), today && !reorder);
        }
    }
}

#[test]
fn preview_heading_leaves_room_for_dismiss_in_the_narrow_menu() {
    for width in [420.0, 1280.0] {
        let dock = PanelLayout::new(width, 720.0, None, true);
        let title = dock.preview_title();
        assert!(title.x + title.w <= dock.bounds.x);
        assert!(title.w > 0.0);
        assert!(title.x + title.w <= dock.preview.close.x);
    }
}
