use super::*;
use table_core::campaign::Campaign;
use table_core::palette::PaletteLayout;
use table_core::registry::TileRect;
use table_core::toolbar::Rect;

#[test]
fn audio_dock_allows_palette_clicks_and_yields_focus_to_palette_search() {
    let (mut app, gm) = editor();
    let mut campaign = Campaign::new("Pinned controls");
    let id = campaign.add_scene_copy(&app.world().resource::<Table>().session.scene, None);
    let directory = tempfile::tempdir().unwrap();
    let mut library = library::Library::new(directory.path());
    library.campaign = Some("dock".into());
    library.open = Some(library::Opened::Campaign {
        file: "dock".into(),
        id,
    });
    library.campaigns.push(("dock".into(), campaign));
    app.insert_resource(library)
        .init_resource::<Time>()
        .add_systems(
            Update,
            super::super::campaign_panel::input.before(library::screen_input),
        )
        .add_systems(
            Update,
            panel::handle_panel
                .run_if(super::super::palette_with_dock)
                .after(input::place_on_click),
        );
    app.update();
    let dock = super::super::campaign_panel::layout(1280.0, 720.0, true, false);
    click_rect(&mut app, gm, dock.audio);
    let side = super::super::editor_layout(app.world().get::<Window>(gm).unwrap())
        .side
        .unwrap();
    let palette = PaletteLayout::place(side, &[], 0, 0);
    let tile = |Rect { x, y, w, h }| TileRect { x, y, w, h };
    let scale = |app: &App| {
        app.world()
            .resource::<Table>()
            .session
            .viewport
            .calibration()
            .scale()
    };
    let original = scale(&app);
    click_rect(&mut app, gm, tile(palette.table_scale_buttons()[0].1));
    assert_eq!(scale(&app), original + 1);
    click_rect(&mut app, gm, tile(palette.table_scale_buttons()[1].1));
    assert_eq!(scale(&app), original);
    assert!(
        app.world()
            .resource::<library::Library>()
            .audio_panel
            .is_some()
    );
    let curtain = app.world().resource::<Table>().session.curtain;
    press(&mut app, gm, KeyCode::Space, " ");
    assert_eq!(app.world().resource::<Table>().session.curtain, curtain);
    click_rect(&mut app, gm, tile(palette.search));
    assert!(
        app.world()
            .resource::<library::Library>()
            .audio_panel
            .is_none()
    );
    assert!(app.world().resource::<panel::GmPanel>().typing());
}
