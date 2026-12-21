use super::*;
use table_core::campaign::Campaign;
use table_core::palette::PaletteLayout;
use table_core::registry::TileRect;
use table_core::toolbar::Rect;

#[test]
fn floor_shortcuts_work_once_and_keep_each_live_campaign_tab_open() {
    let (mut app, gm) = editor();
    let session = &mut app.world_mut().resource_mut::<Table>().session;
    session
        .try_add_floor_above("Gallery", |_| Ok::<_, ()>(()))
        .unwrap();
    session
        .try_add_floor_above("Attic", |_| Ok::<_, ()>(()))
        .unwrap();
    session.select_floor(0);
    session.curtain.close();
    let original = session.scene.clone();
    let viewport = session.viewport;

    let mut campaign = Campaign::new("Floors");
    let id = campaign.add_scene_copy(&original, None);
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
        .init_resource::<super::super::gm_bar::GmBar>()
        .add_systems(
            Update,
            super::super::campaign_panel::input.before(library::screen_input),
        )
        .add_systems(
            Update,
            super::super::gm_bar::handle_bar
                .run_if(in_edit)
                .run_if(super::super::editor_tools_free)
                .after(gm_menu::handle_menu)
                .before(panel::handle_panel),
        );
    app.update();
    let dock = super::super::campaign_panel::layout(1280.0, 720.0, true, false);
    let [stack, _, eye] = table_core::layout::floor_buttons(1280., 720.0)
        .map(|(_, Rect { x, y, w, h })| TileRect { x, y, w, h });
    click_rect(&mut app, gm, dock.tab);
    for (tab, rect) in dock.tabs.into_iter().enumerate() {
        click_rect(&mut app, gm, rect);
        let selected = (tab + 1) % 3;
        click_rect(&mut app, gm, stack);
        assert!(
            app.world().resource::<gm_menu::GmMenu>().floor_popup,
            "stack failed to open on tab {tab}"
        );
        click_floor_row(&mut app, gm, Command::SelectFloor(selected), false);
        let session = &app.world().resource::<Table>().session;
        assert_eq!(session.scene.active_floor(), selected);
        assert_eq!(session.table_floor(), tab);
        click_rect(&mut app, gm, eye);
        let session = &app.world().resource::<Table>().session;
        assert_eq!(session.table_floor(), selected);
        assert!(session.curtain.is_closed());
        assert_eq!(session.viewport, viewport);
        let mut expected_scene = original.clone();
        expected_scene.select_floor(selected);
        assert_eq!(session.scene, expected_scene);
        let library = app.world().resource::<library::Library>();
        assert_eq!(library.scene_panel.is_open(), tab == 0);
        assert_eq!(library.handouts.panel.is_some(), tab == 1);
        assert_eq!(library.audio_panel.is_some(), tab == 2);
    }
}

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
    app.world_mut()
        .resource_mut::<Table>()
        .session
        .set_mode(Command::SetMode(Mode::TerrainErase));
    click_rect(&mut app, gm, tile(palette.search));
    assert!(
        app.world()
            .resource::<library::Library>()
            .audio_panel
            .is_some()
    );
    assert!(!app.world().resource::<panel::GmPanel>().typing());
    app.world_mut()
        .resource_mut::<Table>()
        .session
        .set_mode(Command::SetMode(Mode::TerrainBrush));
    click_rect(&mut app, gm, tile(palette.search));
    assert!(
        app.world()
            .resource::<library::Library>()
            .audio_panel
            .is_none()
    );
    assert!(app.world().resource::<panel::GmPanel>().typing());
}
