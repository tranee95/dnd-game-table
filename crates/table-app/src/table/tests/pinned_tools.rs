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
        press(&mut app, gm, KeyCode::Escape, "");
        assert!(!app.world().resource::<gm_menu::GmMenu>().floor_popup);
        click_rect(&mut app, gm, stack);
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

fn dock_editor() -> (App, Entity, tempfile::TempDir) {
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
    (app, gm, directory)
}

#[test]
fn floating_minimap_ignores_click_that_closed_scene_preview() {
    let (mut app, gm, _directory) = dock_editor();
    app.world_mut()
        .get_mut::<Window>(gm)
        .unwrap()
        .resolution
        .set(1366., 768.);
    app.update();
    let dock = super::super::campaign_panel::layout(1366., 768., true, true);
    click_rect(&mut app, gm, dock.tab);
    let library = &mut app.world_mut().resource_mut::<library::Library>();
    let Some(library::Opened::Campaign { id, .. }) = library.open.clone() else {
        panic!()
    };
    super::super::campaign_panel::select(library, id);
    app.update();
    assert!(
        app.world()
            .resource::<library::Library>()
            .scene_panel
            .selection
            .selected()
            .is_some()
    );
    let before = app.world().resource::<panel::GmPanel>().mini;
    click_rect(&mut app, gm, dock.preview.close);
    assert!(
        app.world()
            .resource::<library::Library>()
            .scene_panel
            .selection
            .selected()
            .is_none()
    );
    assert_eq!(app.world().resource::<panel::GmPanel>().mini, before);
}

#[test]
fn unified_search_from_audio_dock_does_not_change_the_tool() {
    let (mut app, gm, _directory) = dock_editor();
    let dock = super::super::campaign_panel::layout(1280.0, 720.0, true, false);
    click_rect(&mut app, gm, dock.audio);
    assert!(
        app.world()
            .resource::<library::Library>()
            .audio_panel
            .is_some()
    );
    let mode = app.world().resource::<Table>().session.tools.mode();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::ControlLeft);
    press(&mut app, gm, KeyCode::KeyF, "а");
    assert!(app.world().resource::<gm_menu::GmMenu>().searching());
    assert!(
        app.world()
            .resource::<library::Library>()
            .audio_panel
            .is_none()
    );
    assert_eq!(app.world().resource::<Table>().session.tools.mode(), mode);
}

#[test]
fn audio_dock_allows_palette_clicks_and_yields_focus_to_palette_search() {
    let (mut app, gm, _directory) = dock_editor();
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
            .cell_px()
    };
    let original = scale(&app);
    let mini = panel::mini_layout(app.world().get::<Window>(gm).unwrap(), true);
    assert!(mini.minimap.x + mini.minimap.w <= dock.bounds.x);
    click_rect(&mut app, gm, tile(mini.table_scale_buttons()[0].1));
    assert_eq!(scale(&app), original + 4);
    click_rect(&mut app, gm, tile(mini.table_scale_buttons()[1].1));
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

#[test]
fn ui03_scene_dock_preserves_undo_and_yields_to_fog_confirmation() {
    use table_core::game_tools::GameAction;
    let (mut app, gm) = editor();
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    s.set_mode(Command::SetMode(Mode::FogRoom));
    let original = s.scene.clone();
    let mut campaign = Campaign::new("Pinned fog");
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
        .add_systems(
            Update,
            super::super::campaign_panel::input.before(library::screen_input),
        )
        .add_systems(Update, super::super::finish_edit.after(panel::handle_panel));
    app.update();
    let dock = super::super::campaign_panel::layout(1280., 720., true, false);
    let side = super::super::editor_layout(app.world().get::<Window>(gm).unwrap())
        .side
        .unwrap();
    let layout = PaletteLayout::place(side, &[], 0, 0).with_game(
        &app.world().resource::<Table>().session,
        side,
        0,
    );
    let click_action = |app: &mut App, cmd| {
        if !super::super::dock_open(app.world().resource::<library::Library>()) {
            click_rect(app, gm, dock.tab);
        }
        assert!(super::super::dock_open(
            app.world().resource::<library::Library>()
        ));
        let r = layout
            .settings
            .iter()
            .find(|f| f.command == Some(cmd))
            .unwrap()
            .rect;
        click_xy(app, gm, r.x + r.w / 2., r.y + r.h / 2.);
    };
    click_action(&mut app, Command::ToggleArea(original.fog().areas()[0].id));
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    assert_ne!(s.scene, original);
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, original, "area edit must be undoable");
    click_action(&mut app, Command::Game(GameAction::AskFog(true)));
    app.update();
    assert!(
        app.world()
            .resource::<gm_menu::GmMenu>()
            .command_point(Command::RevealAll)
            .is_some()
    );
    assert_eq!(app.world().resource::<Table>().session.scene, original);
}
