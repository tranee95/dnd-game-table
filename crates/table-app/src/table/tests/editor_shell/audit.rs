use super::*;

#[test]
fn audit_search_rails() {
    let (mut app, _) = editor();
    app.world_mut().run_system_once(load_pack).unwrap();
    let w = app.world();
    let t = w.resource::<Table>();
    let p = w.resource::<Pack>();
    let catalog = table_core::search::catalog(
        &gm_menu::menu_info(t, Some(p)),
        Some(&p.def),
        super::super::super::scene_theme(t),
    );
    for term in [
        "перила",
        "снять проём",
        "от руки",
        "вырезать проём",
        "каменные перила",
        "туман комната",
    ] {
        let hits = table_core::search::matches(&catalog, term);
        assert!(!hits.is_empty(), "{term}");
    }
    for mode in [Mode::WoodRail, Mode::IronRail, Mode::StoneRail] {
        assert!(
            catalog
                .iter()
                .any(|c| c.commands.contains(&Command::SetMode(mode)))
        );
    }
    let commands = &catalog[table_core::search::matches(&catalog, "снять проем")[0]].commands;
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    for _ in 0..2 {
        for &command in commands {
            s.apply(None, command);
        }
        assert_eq!(s.tools.tool(), ToolKind::Doors);
        assert!(s.tools.restore_opening);
    }
}

#[test]
fn audit_fog_cancel() {
    use table_core::game_tools::GameAction as A;
    let (mut app, window) = editor();
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    s.set_mode(Command::SetMode(Mode::FogBrush));
    let grid = s.scene.grid();
    s.scene.fog_mut().set_all(grid, false);
    if s.curtain.is_closed() {
        s.curtain.toggle();
    }
    app.update();
    let before = app.world().resource::<Table>().session.scene.clone();
    let side = super::super::super::editor_layout(app.world().get::<Window>(window).unwrap())
        .side
        .unwrap();
    let layout = PaletteLayout::place(side, &[], 0, 0).with_game(
        &app.world().resource::<Table>().session,
        side,
        0,
    );
    click(
        &mut app,
        window,
        layout
            .settings
            .iter()
            .find(|v| v.command == Some(Command::Game(A::AskFog(true))))
            .unwrap()
            .rect,
    );
    assert!(app.world().resource::<gm_menu::GmMenu>().is_open());
    for key in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3] {
        press(&mut app, window, key, "");
    }
    assert!(app.world().resource::<gm_menu::GmMenu>().is_open());
    press(&mut app, window, KeyCode::Escape, "");
    assert!(!app.world().resource::<gm_menu::GmMenu>().is_open());
    let after = &app.world().resource::<Table>().session.scene;
    assert!(after == &before, "cells exposed with unconfirmed prompt");
    click(
        &mut app,
        window,
        layout
            .settings
            .iter()
            .find(|v| v.command == Some(Command::Game(A::AskFog(true))))
            .unwrap()
            .rect,
    );
    assert!(app.world().resource::<gm_menu::GmMenu>().is_open());
    click_xy(&mut app, window, 420., 360.);
    assert!(!app.world().resource::<gm_menu::GmMenu>().is_open());
    assert_eq!(app.world().resource::<Table>().session.scene, before);
}

#[test]
fn audit_reopen_section_after_windows() {
    let (mut app, window) = editor();
    app.world_mut().run_system_once(load_pack).unwrap();
    app.init_resource::<gm_bar::GmBar>().add_systems(
        Update,
        gm_bar::handle_bar
            .after(gm_menu::handle_menu)
            .before(panel::handle_panel),
    );
    tool(&mut app, window, Command::SetToolKind(ToolKind::Walls));
    tool(&mut app, window, Command::SetToolKind(ToolKind::Doors));
    press(&mut app, window, KeyCode::Digit4, "4");
    assert_eq!(
        app.world().resource::<Table>().session.tools.mode(),
        Mode::Window
    );
    tool(&mut app, window, Command::SetToolKind(ToolKind::Props));
    tool(&mut app, window, Command::SetToolKind(ToolKind::Walls));
    assert_eq!(
        app.world().resource::<Table>().session.tools.mode(),
        Mode::Window,
        "last mode of Walls and openings lost"
    );
    for (key, expected) in [
        (KeyCode::KeyP, ToolKind::Props),
        (KeyCode::KeyO, ToolKind::Doors),
        (KeyCode::KeyW, ToolKind::Walls),
    ] {
        press(&mut app, window, key, "");
        assert_eq!(
            app.world().resource::<Table>().session.tools.tool(),
            expected
        );
    }
}

#[test]
fn audit_hand_returns_to_active_spell_list() {
    use table_core::game_tools::GameAction as A;
    let (mut app, window) = editor();
    app.init_resource::<gm_bar::GmBar>().add_systems(
        Update,
        gm_bar::handle_bar
            .after(gm_menu::handle_menu)
            .before(panel::handle_panel),
    );
    tool(&mut app, window, Command::SetToolKind(ToolKind::Spells));
    tool(&mut app, window, Command::Game(A::List(true)));
    assert!(app.world().resource::<Table>().session.tools.on_map);
    tool(&mut app, window, Command::SetMode(Mode::Hand));
    tool(&mut app, window, Command::SetMode(Mode::Hand));
    assert!(
        app.world().resource::<Table>().session.tools.on_map,
        "active spell list was closed"
    );
}

#[test]
fn audit_fog_direction() {
    let (mut app, window) = editor();
    app.add_systems(Update, input::paint_fog.after(panel::handle_panel));
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    s.apply(None, Command::SetMode(Mode::FogBrush));
    s.apply(
        None,
        Command::Game(table_core::game_tools::GameAction::FogHide(true)),
    );
    let grid = s.scene.grid();
    s.scene.fog_mut().set_all(grid, true);
    let before = s.scene.clone();
    click(
        &mut app,
        window,
        table_core::layout::palette_search(1280.).unwrap(),
    );
    press(&mut app, window, KeyCode::KeyG, "показать кистью");
    press(&mut app, window, KeyCode::Enter, "");
    assert!(!app.world().resource::<gm_menu::GmMenu>().searching());
    click_xy(&mut app, window, 420., 360.);
    assert!(
        app.world().resource::<Table>().session.scene == before,
        "Reveal with brush actually hid previously visible cells"
    );
    for (query, mode, hide) in [
        ("скрыть комнату", Mode::FogRoom, true),
        ("показать комнату", Mode::FogRoom, false),
        ("скрыть кистью", Mode::FogBrush, true),
    ] {
        click(
            &mut app,
            window,
            table_core::layout::palette_search(1280.).unwrap(),
        );
        press(&mut app, window, KeyCode::KeyG, query);
        press(&mut app, window, KeyCode::Enter, "");
        let tools = &app.world().resource::<Table>().session.tools;
        assert_eq!((tools.mode(), tools.fog_hide), (mode, hide));
    }
}

#[test]
fn audit_old_scene_lights() {
    let (mut app, window) = editor();
    app.world_mut().run_system_once(load_pack).unwrap();
    let scene = table_core::demo::starter::starter_scenes(&app.world().resource::<Pack>().def)
        .unwrap()
        .into_iter()
        .find(|s| s.name.contains("Шахта семи"))
        .unwrap();
    let side = super::super::super::editor_layout(app.world().get::<Window>(window).unwrap())
        .side
        .unwrap();
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    s.scene = scene;
    s.set_mode(Command::SetMode(Mode::LightSource));
    s.apply(
        None,
        Command::Game(table_core::game_tools::GameAction::List(true)),
    );
    let controls = PaletteLayout::place(side, &[], 0, 0).with_game(s, side, 0);
    let p = CellPos::new(17, 10);
    assert!(
        controls
            .settings
            .iter()
            .any(|field| field.command == Some(Command::CenterGmOn(p)))
    );
    assert!(s.scene.lights().iter().any(|l| l.source.pos == p));
    s.set_mode(Command::SetMode(Mode::Select));
    s.select_at(&[], p);
    let id = s.scene.light_at(p).unwrap().id;
    assert_eq!(s.carrying, Some(table_core::session::Carry::Light(id)));
    let before = s.scene.clone();
    s.begin_edit();
    let target = CellPos::new(18, 10);
    s.select_at(&[], target);
    assert!(s.finish_edit());
    assert_eq!(s.scene.light_at(target).unwrap().id, id);
    assert_eq!(s.scene.light_at(p), None);
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, before);
}

#[test]
fn audit_stacked_lights() {
    use table_core::cell_menu::{Here, Thing, thing_menu, things_at};
    use table_core::game_tools::GameAction as A;
    let (mut app, _) = editor();
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    let p = CellPos::new(6, 6);
    for _ in 0..2 {
        s.scene
            .add_light(table_core::light::LightSource::torch(p))
            .unwrap();
    }
    let count = s.scene.lights().len();
    let before = s.scene.clone();
    let first = s.scene.lights()[count - 2].id;
    let top = s.scene.lights()[count - 1].id;
    let here = Here::default();
    let targets = things_at(&s.scene, p, &here);
    assert!(targets.contains(&Thing::Light(first)) && targets.contains(&Thing::Light(top)));
    let remove = Command::Game(A::RemoveLight(first));
    assert!(
        thing_menu(&s.scene, p, Thing::Light(first), &here)
            .iter()
            .any(|e| e.command == Some(remove))
    );
    s.begin_edit();
    s.apply(None, remove);
    assert!(s.finish_edit());
    assert_eq!(s.scene.light_at(p).unwrap().id, top);
    assert_eq!(s.scene.lights().len(), count - 1);
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, before);
    s.apply(None, Command::RemoveLightAt(p));
    assert_eq!(
        count - s.scene.lights().len(),
        1,
        "single removal affected several lights"
    );
}

#[test]
fn audit_filter_barrel() {
    let (mut app, window) = editor();
    app.world_mut().run_system_once(load_pack).unwrap();
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    s.set_mode(Command::SetMode(Mode::PropPlace));
    app.update();
    let side = super::super::super::editor_layout(app.world().get::<Window>(window).unwrap())
        .side
        .unwrap();
    click(
        &mut app,
        window,
        PaletteLayout::place(side, &[], 0, 0).search,
    );
    press(&mut app, window, KeyCode::KeyC, "стол");
    press(&mut app, window, KeyCode::Enter, "");
    find_barrel(&mut app, window);
    let w = app.world_mut();
    assert_eq!(
        w.resource::<Pack>().def.props[w.resource::<Table>().session.prop].id,
        "barrel"
    );
    w.run_system_once(panel::redraw_panel).unwrap();
    let labels = w
        .query::<&Text2d>()
        .iter(w)
        .map(|x| x.0.clone())
        .collect::<Vec<_>>();
    assert!(
        labels
            .iter()
            .skip_while(|v| !v.starts_with("ПРЕДМЕТЫ ·"))
            .any(|v| v == "Бочка"),
        "active barrel is not among visible tiles"
    );
}

#[test]
fn audit_corridor_right_click() {
    let (mut app, window) = editor();
    app.init_resource::<Time>().add_systems(
        Update,
        (
            super::super::super::begin_edit,
            super::super::super::editor::grow_map,
            super::super::super::editor::draw_scene,
            super::super::super::finish_edit,
        )
            .chain()
            .after(input::place_on_click),
    );
    app.world_mut()
        .resource_mut::<Table>()
        .session
        .apply(None, Command::SetMode(Mode::WallCorridor));
    click_xy(&mut app, window, 420., 360.);
    assert!(app.world().resource::<Table>().session.wall_active());
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Right);
    app.update();
    assert!(!app.world().resource::<Table>().session.wall_active());
    assert!(
        !app.world().resource::<gm_menu::GmMenu>().is_open(),
        "first right click opened the menu while cancelling a corridor"
    );
    let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
    mouse.reset(MouseButton::Right);
    mouse.press(MouseButton::Right);
    app.update();
    assert!(app.world().resource::<gm_menu::GmMenu>().is_open());
}
#[test]
fn audit_hand_returns_to_second_page_of_lights() {
    use table_core::game_tools::GameAction as A;
    let (mut app, window) = editor();
    let side = super::super::super::editor_layout(app.world().get::<Window>(window).unwrap())
        .side
        .unwrap();
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    s.set_mode(Command::SetMode(Mode::LightSource));
    for _ in 0..30 {
        s.scene
            .add_light(table_core::light::LightSource::torch(CellPos::new(6, 6)))
            .unwrap();
    }
    s.apply(None, Command::Game(A::List(true)));
    app.update();
    let layout = |app: &App, offset| {
        PaletteLayout::place(side, &[], 0, 0).with_game(
            &app.world().resource::<Table>().session,
            side,
            offset,
        )
    };
    let (page, button) = layout(&app, 0)
        .settings
        .iter()
        .find_map(|field| match field.command {
            Some(Command::Game(A::Scroll(first))) if first > 0 => Some((first, field.rect)),
            _ => None,
        })
        .unwrap();
    click(&mut app, window, button);
    let (target, remove) = layout(&app, page)
        .settings
        .iter()
        .find_map(|field| match field.command {
            Some(Command::Game(A::RemoveLight(id))) => Some((id, field.rect)),
            _ => None,
        })
        .unwrap();
    for _ in 0..2 {
        press(&mut app, window, KeyCode::KeyH, "");
    }
    assert!(app.world().resource::<Table>().session.tools.on_map);
    click(&mut app, window, remove);
    assert!(
        !app.world()
            .resource::<Table>()
            .session
            .scene
            .lights()
            .iter()
            .any(|l| l.id == target)
    );
}
