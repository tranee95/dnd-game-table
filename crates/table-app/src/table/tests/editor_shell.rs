mod audit;

use super::super::gm_bar;
use super::*;
use bevy::ecs::system::RunSystemOnce;
use table_core::palette::{PaletteLayout, Tab, chips, palette};
use table_core::toolbar::Rect;

fn click(app: &mut App, window: Entity, r: Rect) {
    click_xy(app, window, r.x + r.w / 2., r.y + r.h / 2.);
}

fn tool(app: &mut App, window: Entity, command: Command) {
    let world = app.world();
    let info = gm_menu::menu_info(world.resource::<Table>(), world.get_resource::<Pack>());
    let buttons = table_core::ribbon::ribbon(&info);
    let index = buttons
        .iter()
        .position(|b| b.command == Some(command))
        .unwrap();
    let (_, layout) = gm_bar::bars(1280., &buttons);
    click(app, window, layout.rect(index));
}

#[test]
#[allow(clippy::too_many_lines)]
fn ui01_search_rotate_place_and_return_from_hand() {
    let (mut app, window) = editor();
    app.init_resource::<Assets<Image>>()
        .init_resource::<gm_bar::GmBar>()
        .add_systems(
            Update,
            gm_bar::handle_bar
                .after(gm_menu::handle_menu)
                .before(panel::handle_panel),
        );
    app.world_mut().run_system_once(load_pack).unwrap();
    let viewport = app.world().resource::<Table>().session.viewport;
    let original = app.world().resource::<Table>().session.scene.clone();
    tool(&mut app, window, Command::SetToolKind(ToolKind::Props));
    click(
        &mut app,
        window,
        PaletteLayout::place(
            super::super::editor_layout(&Window {
                resolution: (1280, 720).into(),
                ..default()
            })
            .side
            .unwrap(),
            &[],
            0,
            0,
        )
        .search,
    );
    assert!(app.world().resource::<panel::GmPanel>().typing());
    for (code, text) in [
        (KeyCode::Comma, "б"),
        (KeyCode::KeyJ, "о"),
        (KeyCode::KeyX, "ч"),
        (KeyCode::KeyR, "к"),
        (KeyCode::KeyF, "а"),
    ] {
        press(&mut app, window, code, text);
    }
    let world = app.world();
    let table = world.resource::<Table>();
    assert_eq!(table.session.tools.mode(), Mode::PropPlace);
    assert_eq!(table.session.rotation, Rotation::R0);
    assert_eq!(table.session.viewport, viewport);
    let pack = world.resource::<Pack>();
    let items = palette(
        Tab::Props,
        &pack.def,
        ThemeId(0),
        &gm_menu::menu_info(table, Some(pack)),
        table.session.prop,
    );
    let labels = chips(&items)
        .into_iter()
        .map(|(name, _)| name)
        .collect::<Vec<_>>();
    let side = super::super::editor_layout(world.get::<Window>(window).unwrap())
        .side
        .unwrap();
    let found: Vec<_> = items
        .iter()
        .filter(|p| p.name.to_lowercase().contains("бочка"))
        .collect();
    let tile = found.iter().position(|p| p.name == "Бочка").unwrap();
    let layout = PaletteLayout::place_with_recent(side, &labels, found.len(), 0, 0);
    click(&mut app, window, layout.tile(tile).unwrap());
    press(&mut app, window, KeyCode::KeyR, "к");
    let world = app.world();
    let table = world.resource::<Table>();
    assert_eq!(table.session.scene, original);
    assert_eq!(
        world.resource::<Pack>().def.props[table.session.prop].id,
        "barrel"
    );
    assert_eq!(table.session.rotation, Rotation::R90);
    let prop = table.session.prop;
    let (step, x, y) = super::super::gm_map_view(
        world.get::<Window>(window).unwrap(),
        world.resource::<GmView>(),
    )
    .fit(original.grid());
    let cell = CellPos::new(6, 6);
    click_xy(&mut app, window, x + step * 6.5, y + step * 6.5);
    let placed = app.world().resource::<Table>().session.scene.clone();
    let object = placed.object_at(cell).unwrap();
    assert_eq!(object.prop, "barrel");
    assert_eq!(object.rotation, Rotation::R90);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Right);
    app.update();
    let target = app
        .world()
        .resource::<gm_menu::GmMenu>()
        .command_point(Command::MenuFor(
            cell,
            table_core::cell_menu::Thing::Prop(object.id),
        ))
        .unwrap();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .reset(MouseButton::Right);
    click_xy(&mut app, window, target.x, target.y);
    assert!(
        app.world()
            .resource::<gm_menu::GmMenu>()
            .command_point(Command::RemoveObject(object.id))
            .is_some()
    );
    tool(&mut app, window, Command::SetMode(Mode::Hand));
    assert_eq!(
        app.world().resource::<Table>().session.tools.mode(),
        Mode::Hand
    );
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(420., 360.)));
    wheel(&mut app, window, 8.);
    let zoom = app.world().resource::<GmView>().zoom;
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(515., 390.)));
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .reset(MouseButton::Left);
    app.update();
    assert_ne!(app.world().resource::<GmView>().zoom, zoom);
    tool(&mut app, window, Command::SetToolKind(ToolKind::Props));
    let s = &app.world().resource::<Table>().session;
    assert_eq!(
        (s.tools.mode(), s.prop, s.rotation),
        (Mode::PropPlace, prop, Rotation::R90)
    );
    assert_eq!(s.viewport, viewport);
    assert_eq!(s.scene, placed);
    for &mode in ToolKind::Select.modes() {
        tool(&mut app, window, Command::SetMode(mode));
        assert_eq!(app.world().resource::<Table>().session.tools.mode(), mode);
        tool(&mut app, window, Command::SetMode(mode));
        let session = &app.world().resource::<Table>().session;
        assert_eq!(
            (session.tools.mode(), session.prop, session.rotation),
            (Mode::PropPlace, prop, Rotation::R90)
        );
    }
}

#[test]
fn ui01_tall_floor_menu_never_shares_a_hit_target_with_send_to_table() {
    use table_core::screens::FloorAction;
    let mut scene = demo_tavern();
    for i in 1..16 {
        scene
            .add_floor_above(&format!("Длинное название верхнего этажа в таверне {i}"))
            .unwrap();
    }
    let mut menu = gm_menu::GmMenu::default();
    let window = Window {
        resolution: (910, 512).into(),
        ..default()
    };
    menu.open_floor_popup(&scene, false, &window);
    let point = menu
        .command_point(Command::FloorAction(FloorAction::Delete))
        .unwrap();
    let buttons = table_core::layout::floor_buttons(910., 512.);
    assert!(point.y < buttons[0].1.y && point.x < 910., "{point:?}");
}

fn setting(app: &mut App, window: Entity, cmd: Command) {
    let world = app.world();
    let s = &world.resource::<Table>().session;
    let side = super::super::editor_layout(world.get::<Window>(window).unwrap())
        .side
        .unwrap();
    let layout = PaletteLayout::place(side, &[], 0, 0).with_settings(s, None);
    let button = layout
        .settings
        .into_iter()
        .find(|f| f.command == Some(cmd))
        .unwrap_or_else(|| panic!("missing {cmd:?}"));
    click(app, window, button.rect);
}

#[test]
fn ui02_settings_and_groups_are_reachable_without_painting_the_map() {
    use table_core::construction::{WallControl as C, WallShape};
    use table_core::placement::VegetationDensity;
    let (mut app, window) = editor();
    app.init_resource::<gm_bar::GmBar>().add_systems(
        Update,
        gm_bar::handle_bar
            .after(gm_menu::handle_menu)
            .before(panel::handle_panel),
    );
    app.world_mut().run_system_once(load_pack).unwrap();
    let original = app.world().resource::<Table>().session.scene.clone();
    tool(&mut app, window, Command::SetToolKind(ToolKind::Walls));
    tool(&mut app, window, Command::SetMode(Mode::WallRoom));
    setting(
        &mut app,
        window,
        Command::Construction(C::Shape(WallShape::Polygon)),
    );
    setting(&mut app, window, Command::Construction(C::RemoveDividers));
    tool(
        &mut app,
        window,
        Command::Construction(C::Mode(Mode::WoodRail)),
    );
    press(&mut app, window, KeyCode::Digit2, "2");
    assert_eq!(
        app.world().resource::<Table>().session.tools.mode(),
        Mode::IronRail
    );
    tool(&mut app, window, Command::SetToolKind(ToolKind::Doors));
    press(&mut app, window, KeyCode::Digit3, "3");
    assert_eq!(
        app.world().resource::<Table>().session.tools.mode(),
        Mode::Gate
    );
    let axis = Some(table_core::walls::WallAxis::Vertical);
    setting(&mut app, window, Command::Construction(C::Axis(axis)));
    tool(
        &mut app,
        window,
        Command::Construction(C::Mode(Mode::WallRoom)),
    );
    let s = &app.world().resource::<Table>().session;
    assert_eq!(s.wall_shape(), WallShape::Polygon);
    assert_eq!(
        s.room_operation(),
        table_core::construction::RoomOperation::Build
    );
    assert_eq!(s.tools.opening_axis, axis);
    tool(
        &mut app,
        window,
        Command::Construction(C::Mode(Mode::IronRail)),
    );
    assert_eq!(
        app.world().resource::<Table>().session.tools.mode(),
        Mode::IronRail
    );
    tool(&mut app, window, Command::SetToolKind(ToolKind::Props));
    tool(&mut app, window, Command::SetMode(Mode::PropScatter));
    setting(
        &mut app,
        window,
        Command::SetVegetationDensity(VegetationDensity::Dense),
    );
    setting(&mut app, window, Command::BrushBigger);
    let s = &app.world().resource::<Table>().session;
    assert_eq!(s.tools.vegetation_density, VegetationDensity::Dense);
    assert!(s.tools.brush() > 1);
    assert_eq!(s.scene, original);
}

#[test]
fn ui02_shape_hint_updates_without_hovering_the_ribbon() {
    use table_core::construction::WallShape;
    let (mut app, window) = editor();
    app.init_resource::<gm_bar::GmBar>();
    let world = app.world_mut();
    world
        .get_mut::<Window>(window)
        .unwrap()
        .resolution
        .set(1920., 1080.);
    world
        .resource_mut::<Table>()
        .session
        .set_mode(Command::SetMode(Mode::WallRoom));
    for (shape, expected) in [
        (WallShape::Rectangle, "От угла к углу"),
        (WallShape::Polygon, "От центра к вершине"),
    ] {
        world.resource_mut::<Table>().session.set_wall_shape(shape);
        world.run_system_once(gm_bar::redraw_bar).unwrap();
        assert!(
            world
                .query::<&Text2d>()
                .iter(world)
                .any(|t| t.0.starts_with(expected)),
            "missing {expected}"
        );
    }
}

#[test]
fn ui03_fog_confirmation_cancels_or_applies_on_the_current_floor() {
    use table_core::game_tools::GameAction as A;
    let (mut app, window) = editor();
    app.world_mut()
        .resource_mut::<Table>()
        .session
        .set_mode(Command::SetMode(Mode::FogBrush));
    app.update();
    let scene = app.world().resource::<Table>().session.scene.clone();
    let side = super::super::editor_layout(app.world().get::<Window>(window).unwrap())
        .side
        .unwrap();
    for cmd in [Command::Game(A::Cancel), Command::RevealAll] {
        let s = &app.world().resource::<Table>().session;
        let controls = PaletteLayout::place(side, &[], 0, 0).with_game(s, side, 0);
        let ask = controls
            .settings
            .iter()
            .find(|f| f.command == Some(Command::Game(A::AskFog(true))))
            .unwrap();
        click(&mut app, window, ask.rect);
        assert_eq!(app.world().resource::<Table>().session.scene, scene);
        let point = app
            .world()
            .resource::<gm_menu::GmMenu>()
            .command_point(cmd)
            .unwrap();
        click_xy(&mut app, window, point.x, point.y);
    }
    let s = &app.world().resource::<Table>().session;
    assert!(s.scene.fog().is_revealed(scene.grid(), CellPos::new(3, 3)));
}

#[test]
fn ui03_context_removes_smoke_without_touching_lamp_barrel_or_web() {
    use table_core::{
        cell_menu::Thing,
        effects::EffectKind,
        game_tools::GameAction as A,
        spells::{Area, Point, SPELLS},
    };
    let (mut app, window) = editor();
    app.world_mut().run_system_once(load_pack).unwrap();
    let cell = CellPos::new(8, 7);
    find_barrel(&mut app, window);
    let world = app.world();
    let (step, x, y) = super::super::gm_map_view(
        world.get::<Window>(window).unwrap(),
        world.resource::<GmView>(),
    )
    .fit(world.resource::<Table>().session.scene.grid());
    click_xy(&mut app, window, x + step * 8.5, y + step * 7.5);
    let world = app.world_mut();
    let s = &mut world.resource_mut::<Table>().session;
    let barrel = s.scene.object_at(cell).unwrap();
    assert_eq!(barrel.prop, "barrel");
    let object = barrel.id;
    let smoke = s.scene.add_effect(EffectKind::Smoke, cell).unwrap();
    let lamp = s.scene.add_effect(EffectKind::Lamp, cell).unwrap();
    let web = SPELLS.iter().position(|s| s.name == "Паутина").unwrap();
    s.apply(None, Command::ArmSpell(web));
    let armed = s.armed_spell.unwrap();
    assert!(s.cast_spell(
        Area {
            shape: armed.shape,
            reach: armed.reach,
            origin: Point::center(cell),
            angle: 0.
        },
        1.
    ));
    assert!(s.spells[0].cells.contains(&cell));

    world
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Right);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .reset(MouseButton::Right);
    for cmd in [
        Command::MenuFor(cell, Thing::Effect(smoke)),
        Command::Game(A::Remove(smoke)),
    ] {
        let p = app
            .world()
            .resource::<gm_menu::GmMenu>()
            .command_point(cmd)
            .unwrap();
        click_xy(&mut app, window, p.x, p.y);
    }
    let s = &app.world().resource::<Table>().session;
    assert_eq!(s.scene.object_at(cell).unwrap().id, object);
    assert!(s.scene.effects().iter().any(|e| e.id == lamp));
    assert!(!s.scene.effects().iter().any(|e| e.id == smoke));
    assert_eq!(s.spells[0].spell, web);
}

#[test]
fn ui03_fog_action_label_fits_next_to_the_count() {
    let (mut app, _) = editor();
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    s.set_mode(Command::SetMode(Mode::FogBrush));
    let grid = s.scene.grid();
    s.scene.fog_mut().set_all(grid, false);
    let side = Rect {
        x: 570.,
        y: 144.,
        w: 340.,
        h: 240.,
    };
    let layout = PaletteLayout::place(side, &[], 0, 0).with_game(s, side, 0);
    assert!(
        layout
            .settings
            .iter()
            .any(|f| matches!(f.command, Some(Command::ToggleArea(_))))
    );
    for label in &layout.settings {
        assert_eq!(
            super::super::library_draw::fitted_label(&label.text, label.rect.w + 10., 12.),
            label.text
        );
    }
}

#[test]
fn ui03_reselecting_a_directional_spell_resets_only_the_pending_aim() {
    use super::super::spells::{SpellAim, aim_spell};
    let (mut app, window) = editor();
    app.init_resource::<Time>()
        .init_resource::<SpellAim>()
        .add_systems(
            Update,
            aim_spell.after(input::place_on_click).run_if(in_edit),
        );
    let index = table_core::spells::SPELLS
        .iter()
        .position(|s| s.name == "Стена огня")
        .unwrap();
    let select = |app: &mut App, cmd| {
        app.world_mut()
            .resource_mut::<Table>()
            .session
            .apply(None, cmd);
    };
    select(&mut app, Command::ArmSpell(index));
    app.update();
    click_xy(&mut app, window, 420., 360.);
    let origin = app.world().resource::<SpellAim>().origin;
    assert!(origin.is_some());
    select(&mut app, Command::BrushBigger);
    app.update();
    assert_eq!(app.world().resource::<SpellAim>().origin, origin);
    select(&mut app, Command::ArmSpell(index));
    app.update();
    assert!(app.world().resource::<SpellAim>().origin.is_none());
    click_xy(&mut app, window, 470., 360.);
    assert!(app.world().resource::<Table>().session.spells.is_empty());
    assert!(app.world().resource::<SpellAim>().origin.is_some());
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Right);
    app.update();
    assert!(app.world().resource::<SpellAim>().origin.is_none());
    assert!(!app.world().resource::<gm_menu::GmMenu>().is_open());
}

fn find_barrel(app: &mut App, window: Entity) {
    let initial = app.world().resource::<Table>().session.tools.mode();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::ControlLeft);
    press(app, window, KeyCode::KeyF, "а");
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset(KeyCode::ControlLeft);
    assert!(app.world().resource::<gm_menu::GmMenu>().searching());
    for (key, text) in [
        (KeyCode::Comma, "б"),
        (KeyCode::KeyJ, "о"),
        (KeyCode::KeyX, "ч"),
        (KeyCode::KeyR, "к"),
        (KeyCode::KeyF, "а"),
    ] {
        press(app, window, key, text);
    }
    assert_eq!(
        app.world().resource::<Table>().session.tools.mode(),
        initial
    );
    // A final wheel event over the map belongs to the search, even on the Enter frame.
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 0.0,
        y: 1.0,
        window,
        phase: TouchPhase::Moved,
    });
    press(app, window, KeyCode::Enter, "");
    assert_eq!(
        app.world().resource::<Table>().session.rotation,
        Rotation::R0
    );
}

fn occupied_cell() -> (App, Entity, CellPos) {
    let (mut app, window) = editor();
    let cell = CellPos::new(8, 7);
    let world = app.world_mut();
    let (step, x, y) = super::super::gm_map_view(
        world.get::<Window>(window).unwrap(),
        world.resource::<GmView>(),
    )
    .fit(world.resource::<Table>().session.scene.grid());
    world
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(x + 8.5 * step, y + 7.5 * step)));
    let s = &mut world.resource_mut::<Table>().session;
    s.scene
        .add_effect(table_core::effects::EffectKind::Lamp, cell)
        .unwrap();
    s.apply(
        None,
        Command::ArmEffect(table_core::effects::EffectKind::Smoke),
    );
    (app, window, cell)
}

#[test]
fn unified_overlap_double_click_picks_the_original_without_placing_twice() {
    let (mut app, _, cell) = occupied_cell();
    let before = app.world().resource::<Table>().session.scene.clone();
    let id = before.effect_at(cell).unwrap().id;
    click_map(&mut app);
    click_map(&mut app);
    let s = &app.world().resource::<Table>().session;
    assert_eq!(s.carrying, Some(Carry::Effect(id)));
    assert_eq!(s.scene, before);
}

#[test]
fn unified_overlap_grows_only_on_confirmation_and_undo_restores_the_edge() {
    let (mut app, window) = editor();
    let world = app.world_mut();
    world.run_system_once(load_pack).unwrap();
    let prop = world
        .resource::<Pack>()
        .def
        .props
        .iter()
        .position(|p| p.id == "arcane_portal")
        .unwrap();
    let grid = GridSize::new(24, 14).unwrap();
    let edge = CellPos::new(0, grid.rows() - 1);
    let (step, x, y) = super::super::gm_map_view(
        world.get::<Window>(window).unwrap(),
        world.resource::<GmView>(),
    )
    .fit(grid);
    world
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(x + 0.5 * step, y + 13.5 * step)));
    let s = &mut world.resource_mut::<Table>().session;
    s.scene = Scene::new("Edge", grid, ThemeId(0));
    s.scene.auto_expand = true;
    s.scene
        .add_effect(table_core::effects::EffectKind::Smoke, edge)
        .unwrap();
    s.prop = prop;
    s.apply(None, Command::ArmProp);
    let before = s.scene.clone();

    click_map(&mut app);
    assert_eq!(app.world().resource::<Table>().session.scene, before);
    app.world_mut()
        .resource_mut::<Time<Real>>()
        .advance_by(std::time::Duration::from_millis(500));
    app.update();
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    let expanded = s.scene.grid();
    assert!(expanded.rows() > grid.rows());
    let shifted = CellPos::new(expanded.cols() - grid.cols(), edge.y);
    assert!(s.scene.effect_at(shifted).is_some());
    assert!(s.scene.object_at(shifted).is_some());
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, before);
}

#[test]
fn unified_overlap_single_click_still_stacks_once_with_undo() {
    let (mut app, _, cell) = occupied_cell();
    let before = app.world().resource::<Table>().session.scene.clone();
    click_map(&mut app);
    app.world_mut()
        .resource_mut::<Time<Real>>()
        .advance_by(std::time::Duration::from_millis(500));
    app.update();
    app.update();
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    assert_eq!(s.scene.effects().len(), before.effects().len() + 1);
    assert_eq!(
        s.scene.effect_at(cell).unwrap().kind,
        table_core::effects::EffectKind::Smoke
    );
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, before);
}

#[test]
fn unified_pending_undo_or_delete_cancels_only_the_last_click() {
    for key in [KeyCode::KeyZ, KeyCode::Delete, KeyCode::Escape] {
        let (mut app, window, cell) = occupied_cell();
        let s = &mut app.world_mut().resource_mut::<Table>().session;
        s.begin_edit();
        s.scene
            .add_effect(table_core::effects::EffectKind::Wind, cell)
            .unwrap();
        assert!(s.finish_edit());
        let before = s.scene.clone();
        click_map(&mut app);
        if key == KeyCode::KeyZ {
            press(&mut app, window, KeyCode::ControlLeft, "");
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::ControlLeft);
        }
        press(&mut app, window, key, "");
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(std::time::Duration::from_millis(500));
        app.update();
        let s = &mut app.world_mut().resource_mut::<Table>().session;
        assert_eq!(s.scene.effects(), before.effects(), "{key:?}");
        s.apply(None, Command::Undo);
        assert_eq!(s.scene.effects().len() + 1, before.effects().len());
    }
}

#[test]
fn unified_pending_wall_palette_refreshes_caption_after_mode_change() {
    let (mut app, _) = editor();
    app.world_mut().run_system_once(load_pack).unwrap();
    app.world_mut()
        .resource_mut::<Table>()
        .session
        .apply(None, Command::SetMode(Mode::WallCorridor));
    app.update();
    // Scripted changes can occur between input and redraw.
    app.world_mut()
        .resource_mut::<Table>()
        .session
        .apply(None, Command::SetMode(Mode::IronRail));
    app.world_mut()
        .run_system_once(panel::redraw_panel)
        .unwrap();
    app.update();
    let world = app.world_mut();
    world.run_system_once(panel::redraw_panel).unwrap();
    assert!(
        world
            .query::<&Text2d>()
            .iter(world)
            .any(|v| v.0 == "ПЕРИЛА · 3")
    );
}

#[test]
fn unified_pending_rotation_belongs_to_the_next_item() {
    let (mut app, window, cell) = occupied_cell();
    click_map(&mut app);
    press(&mut app, window, KeyCode::KeyR, "к");
    let s = &app.world().resource::<Table>().session;
    let placed = s.scene.effect_at(cell).unwrap();
    assert_eq!(placed.kind, table_core::effects::EffectKind::Smoke);
    assert_eq!(placed.rotation, Rotation::R0);
    assert_eq!(s.effect_turns(), 1);
}

#[test]
fn unified_overlap_delete_skips_hidden_layers() {
    use table_core::layers::Layer;
    let (mut app, window, cell) = occupied_cell();
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    let id = s
        .scene
        .add_object(NewObject {
            prop: "barrel".into(),
            pos: cell,
            width: 1,
            height: 1,
            rotation: Rotation::R0,
            blocks: Blocks::NONE,
        })
        .unwrap();
    app.world_mut()
        .resource_mut::<GmView>()
        .layers
        .toggle(Layer::Props);
    press(&mut app, window, KeyCode::Delete, "");
    let s = &app.world().resource::<Table>().session;
    assert!(s.scene.effect_at(cell).is_none());
    assert_eq!(s.scene.object_at(cell).unwrap().id, id);
}

#[test]
fn unified_shortcuts_zoom_and_delete_only_the_target_and_allow_undo() {
    use table_core::effects::EffectKind;
    let (mut app, window) = editor();
    app.add_systems(
        Update,
        (
            super::super::begin_edit
                .before(input::handle_keys)
                .after(library::screen_input),
            super::super::finish_edit.after(input::place_on_click),
        ),
    );
    let cell = CellPos::new(8, 7);
    let world = app.world_mut();
    let (step, x, y) = super::super::gm_map_view(
        world.get::<Window>(window).unwrap(),
        world.resource::<GmView>(),
    )
    .fit(world.resource::<Table>().session.scene.grid());
    world
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(x + step * 8.5, y + step * 7.5)));
    let zoom = world.resource::<GmView>().zoom;
    let s = &mut world.resource_mut::<Table>().session;
    s.apply(None, Command::ArmProp);
    let smoke = s.scene.add_effect(EffectKind::Smoke, cell).unwrap();
    let add = |s: &mut Session, pos| {
        s.scene
            .add_object(NewObject {
                prop: "barrel".into(),
                pos,
                width: 1,
                height: 1,
                rotation: Rotation::R0,
                blocks: Blocks::NONE,
            })
            .unwrap()
    };
    let under = add(s, cell);
    let top = add(s, cell);
    let picked = add(s, CellPos::new(12, 7));
    let before = s.scene.clone();
    wheel(&mut app, window, 1.);
    assert_ne!(app.world().resource::<GmView>().zoom, zoom);
    assert_eq!(
        app.world().resource::<Table>().session.rotation,
        Rotation::R0
    );
    press(&mut app, window, KeyCode::KeyR, "к");
    assert_eq!(
        app.world().resource::<Table>().session.rotation,
        Rotation::R90
    );
    press(&mut app, window, KeyCode::Delete, "");
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    assert_eq!(s.scene.object_at(cell).unwrap().id, under);
    assert_eq!(s.scene.effect_at(cell).unwrap().id, smoke);
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, before);
    s.apply(None, Command::ArmSelect);
    press(&mut app, window, KeyCode::KeyR, "к");
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    assert_eq!(s.scene.object_at(cell).unwrap().rotation, Rotation::R90);
    assert_eq!(s.scene.effect_at(cell).unwrap().rotation, Rotation::R0);
    assert!(s.pick_object(picked));
    press(&mut app, window, KeyCode::Delete, "");
    let s = &app.world().resource::<Table>().session;
    assert!(s.carrying.is_none());
    assert_eq!(s.scene.object_at(cell).unwrap().id, top);
    assert!(!s.scene.objects().iter().any(|o| o.id == picked));
}

#[test]
fn unified_selection_rotates_effect_preview_and_protects_search_input() {
    use table_core::effects::EffectKind;
    let (mut app, window) = editor();
    let cell = CellPos::new(8, 7);
    let to = CellPos::new(9, 7);
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    let id = s.scene.add_effect(EffectKind::Lamp, cell).unwrap();
    s.apply(
        None,
        Command::Game(table_core::game_tools::GameAction::Move(id)),
    );
    press(&mut app, window, KeyCode::KeyR, "к");
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    assert_eq!(s.rotation, Rotation::R0);
    assert_eq!(s.scene.effect_at(cell).unwrap().rotation, Rotation::R0);
    s.select_at(&[], to);
    assert_eq!(s.scene.effect_at(to).unwrap().rotation, Rotation::R90);
    s.select_at(&[], to);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::ControlRight);
    press(&mut app, window, KeyCode::KeyF, "а");
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset(KeyCode::ControlRight);
    assert!(app.world().resource::<gm_menu::GmMenu>().searching());
    press(&mut app, window, KeyCode::Delete, "");
    assert_eq!(
        app.world().resource::<Table>().session.carrying,
        Some(Carry::Effect(id))
    );
    press(&mut app, window, KeyCode::Escape, "");
    app.update();
    press(&mut app, window, KeyCode::Delete, "");
    let s = &app.world().resource::<Table>().session;
    assert!(s.carrying.is_none());
    assert!(s.scene.effect_at(to).is_none());
}

#[test]
fn ui04_global_search_from_fog_selects_a_prop_without_triggering_shortcuts() {
    let (mut app, window) = editor();
    app.world_mut().run_system_once(load_pack).unwrap();
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    s.apply(None, Command::SetMode(Mode::FogRoom));
    let original = s.scene.clone();
    let table = s.viewport;
    find_barrel(&mut app, window);
    let s = &app.world().resource::<Table>().session;
    assert_eq!(s.tools.mode(), Mode::PropPlace);
    assert_eq!(
        app.world().resource::<Pack>().def.props[s.prop].id,
        "barrel"
    );
    assert_eq!(s.rotation, Rotation::R0);
    assert_eq!(s.scene, original);
    assert_eq!(s.viewport, table);
    click(
        &mut app,
        window,
        table_core::layout::palette_search(1280.).unwrap(),
    );
    assert!(app.world().resource::<gm_menu::GmMenu>().searching());
    press(&mut app, window, KeyCode::Escape, "");
    assert!(!app.world().resource::<gm_menu::GmMenu>().is_open());
    assert_eq!(
        app.world().resource::<Table>().session.tools.mode(),
        Mode::PropPlace
    );
}

#[test]
fn ui04_locked_overview_passive_player_view_and_compare_do_not_edit_the_map() {
    use table_core::palette::mini::MiniView;
    let (mut app, window) = editor();
    let layout = panel::mini_layout(app.world().get::<Window>(window).unwrap(), false);
    let [(_, players), (_, both), (_, lock)] = layout.mini_buttons();
    let scale = layout.table_scale_buttons()[0].1;
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    s.viewport.set_screen(
        ScreenSize {
            width_px: 320,
            height_px: 240,
        },
        s.scene.grid(),
    );
    s.apply(None, Command::SetMode(Mode::TerrainBrush));
    let original = s.scene.clone();
    let viewport = s.viewport;
    click(&mut app, window, lock);
    assert!(app.world().resource::<panel::GmPanel>().mini.locked);
    click(&mut app, window, scale);
    click(&mut app, window, layout.overview());
    assert_eq!(app.world().resource::<Table>().session.viewport, viewport);
    click(&mut app, window, lock);
    click(&mut app, window, players);
    click(&mut app, window, scale);
    click(&mut app, window, layout.overview());
    assert_eq!(app.world().resource::<Table>().session.viewport, viewport);
    click(&mut app, window, both);
    assert_eq!(
        app.world().resource::<panel::GmPanel>().mini.view,
        MiniView::Compare
    );
    click(&mut app, window, layout.comparison());
    assert_eq!(app.world().resource::<Table>().session.scene, original);
    click(&mut app, window, scale);
    assert_eq!(
        app.world()
            .resource::<Table>()
            .session
            .viewport
            .calibration()
            .cell_px(),
        viewport.calibration().cell_px() + 16
    );
}

#[test]
fn ui04_lock_allows_gm_drag_and_global_calibration() {
    let (mut app, window) = editor();
    let layout = panel::mini_layout(app.world().get::<Window>(window).unwrap(), false);
    click(&mut app, window, layout.mini_buttons()[2].1);
    let before = app.world().resource::<Table>().session.viewport;
    app.world_mut().resource_mut::<GmView>().zoom.zoom = 3.;
    let first = app.world().resource::<GmView>().zoom;
    let r = layout.overview();
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(r.x + 10., r.y + r.h * 0.75)));
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Right);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear_just_pressed(MouseButton::Right);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .reset(MouseButton::Right);
    assert_ne!(app.world().resource::<GmView>().zoom, first);
    assert_eq!(app.world().resource::<Table>().session.viewport, before);
    press(&mut app, window, KeyCode::Equal, "+");
    assert_eq!(
        app.world()
            .resource::<Table>()
            .session
            .viewport
            .calibration()
            .cell_px(),
        before.calibration().cell_px() + 16
    );
}

#[test]
fn ui04_notes_switch_scope_and_center_without_sending_the_floor() {
    let (mut app, window) = editor();
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    let first = s.table_floor();
    s.try_insert_floor("Подвал", false, |_| Ok::<_, ()>(()))
        .unwrap();
    let cellar = s.scene.active_floor();
    let cell = CellPos::new(7, 7);
    s.scene.add_note(cell, "Узор мёда").unwrap();
    s.select_floor(first);
    app.world_mut()
        .resource_scope(|world, mut menu: Mut<gm_menu::GmMenu>| {
            menu.start_search(
                table_core::search::Scope::Floor,
                world.resource::<Table>(),
                None,
                world.get::<Window>(window).unwrap(),
            );
        });
    press(&mut app, window, KeyCode::Tab, "");
    press(&mut app, window, KeyCode::KeyH, "h8 меда");
    press(&mut app, window, KeyCode::Enter, "");
    let s = &app.world().resource::<Table>().session;
    assert_eq!(s.scene.active_floor(), cellar);
    assert_eq!(s.table_floor(), first);
    assert!(s.view_wants.contains(&Command::CenterGmOn(cell)));
}

#[test]
fn floating_minimap_expand_button_reserves_its_ruler_space() {
    use super::super::rulers::{GmRulers, RulerPart, redraw_rulers};
    let (mut app, window) = editor();
    let world = app.world_mut();
    world.init_resource::<GmRulers>();
    let window = world.get::<Window>(window).unwrap();
    let button = panel::mini_layout(window, false).fold_button(true);
    let half = window.width() / 2.;
    let covered = |world: &mut World| {
        world.run_system_once(redraw_rulers).unwrap();
        world
            .query_filtered::<(&Text2d, &Transform), With<RulerPart>>()
            .iter(world)
            .any(|(_, t)| t.translation.x + half + table_core::layout::RULER_GAP / 2. > button.x)
    };
    assert!(covered(world));
    world.resource_mut::<panel::GmPanel>().mini.collapsed = true;
    assert!(!covered(world));
    world.resource_mut::<panel::GmPanel>().mini.collapsed = false;
    assert!(covered(world));
}

#[test]
fn floating_minimap_interrupts_a_running_brush() {
    let (mut app, window) = editor();
    app.init_resource::<Time>().add_systems(
        Update,
        super::super::editor::draw_scene.after(input::place_on_click),
    );
    app.world_mut().resource_mut::<GmView>().zoom.zoom = 2.;
    app.world_mut()
        .resource_mut::<Table>()
        .session
        .set_mode(Command::SetMode(Mode::TerrainBrush));
    let mini = panel::mini_layout(app.world().get::<Window>(window).unwrap(), false).minimap;
    let move_to = |app: &mut App, x: f32, y: f32| {
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .set_cursor_position(Some(Vec2::new(x, y)));
    };
    move_to(&mut app, mini.x - 20., mini.y + 60.);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
    assert!(app.world().resource::<Table>().session.brush_last.is_some());
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear_just_pressed(MouseButton::Left);
    move_to(&mut app, mini.x + 120., mini.y + 60.);
    app.update();
    assert!(app.world().resource::<Table>().session.brush_last.is_none());
    move_to(&mut app, mini.x + 120., mini.y + mini.h + 30.);
    app.update();
    assert!(app.world().resource::<Table>().session.brush_last.is_some());
}

#[test]
fn floating_minimap_owns_mouse_until_collapsed_and_remembers_view() {
    let (mut app, window) = editor();
    let mini = panel::mini_layout(app.world().get::<Window>(window).unwrap(), false);
    let original = app.world().resource::<Table>().session.scene.clone();
    let zoom = app.world().resource::<GmView>().zoom;
    click(&mut app, window, mini.mini_buttons()[1].1);
    click(&mut app, window, mini.mini_buttons()[2].1);
    let state = app.world().resource::<panel::GmPanel>().mini;
    assert_eq!(state.view, table_core::palette::mini::MiniView::Compare);
    assert!(state.locked);
    for rect in [mini.overview(), mini.comparison()] {
        click(&mut app, window, rect);
        wheel(&mut app, window, 1.);
        assert_eq!(app.world().resource::<GmView>().zoom, zoom);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.update();
        assert!(!app.world().resource::<gm_menu::GmMenu>().is_open());
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset(MouseButton::Right);
        app.update();
    }
    click(&mut app, window, mini.fold_button(false));
    assert!(app.world().resource::<panel::GmPanel>().mini.collapsed);
    {
        let world = app.world_mut();
        world.run_system_once(panel::redraw_panel).unwrap();
        let label = "Развернуть мини-карту";
        assert!(world.query::<&Text2d>().iter(world).any(|t| t.0 == label));
        let button = mini.fold_button(true);
        assert!(button.w >= table_core::toolbar::label_width(label, 12.));
        let layout = super::super::editor_layout(world.get::<Window>(window).unwrap());
        assert!(button.y + button.h <= layout.map.y);
    }
    click(&mut app, window, mini.fold_button(true));
    assert_eq!(app.world().resource::<panel::GmPanel>().mini, state);
    assert_eq!(app.world().resource::<Table>().session.scene, original);
}

#[test]
fn ui04_shortcuts_cannot_change_cells_behind_the_player_preview() {
    let (mut app, window) = editor();
    app.add_systems(Update, input::remove_props.after(panel::handle_panel));
    let layout = panel::mini_layout(app.world().get::<Window>(window).unwrap(), false);
    click(&mut app, window, layout.mini_buttons()[1].1);
    let r = layout.comparison();
    let cursor = Vec2::new(r.x + r.w / 2., r.y + r.h / 2.);
    let world = app.world_mut();
    let cell = super::super::gm_map_view(
        world.get::<Window>(window).unwrap(),
        world.resource::<GmView>(),
    )
    .cell_at(
        cursor.x,
        cursor.y,
        world.resource::<Table>().session.scene.grid(),
    )
    .unwrap();
    world
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(cursor));
    let gate = CellKind::Gate { open: false };
    let scene = &mut world.resource_mut::<Table>().session.scene;
    scene
        .set_cell(
            cell,
            Cell {
                kind: gate,
                ..default()
            },
        )
        .unwrap();
    let id = scene
        .add_object(NewObject {
            prop: "barrel".into(),
            pos: cell,
            width: 1,
            height: 1,
            rotation: Rotation::R0,
            blocks: Blocks::NONE,
        })
        .unwrap();
    press(&mut app, window, KeyCode::Delete, "");
    press(&mut app, window, KeyCode::KeyD, "в");
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::ShiftLeft);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Right);
    app.update();
    let scene = &app.world().resource::<Table>().session.scene;
    assert_eq!(scene.object_at(cell).map(|o| o.id), Some(id));
    assert_eq!(scene.cell(cell).unwrap().kind, gate);
}

#[test]
fn ui05_context_menu_and_escape_work_at_every_corner_and_scale() {
    let (mut app, window) = editor();
    let mini = panel::mini_layout(app.world().get::<Window>(window).unwrap(), false);
    click(&mut app, window, mini.fold_button(false));
    assert!(app.world().resource::<panel::GmPanel>().mini.collapsed);
    let original = app.world().resource::<Table>().session.scene.clone();
    for (width, height) in [(1366, 768), (1920, 1080)] {
        for scale in [1., 1.25, 1.5] {
            let mut w = app.world_mut().get_mut::<Window>(window).unwrap();
            w.resolution.set_scale_factor_override(Some(scale));
            w.resolution.set_physical_resolution(width, height);
            let world = app.world();
            let (step, x, y) = super::super::gm_map_view(
                world.get::<Window>(window).unwrap(),
                world.resource::<GmView>(),
            )
            .fit(original.grid());
            for col in [0.5, 23.5] {
                for row in [0.5, 13.5] {
                    app.world_mut()
                        .get_mut::<Window>(window)
                        .unwrap()
                        .set_cursor_position(Some(Vec2::new(x + step * col, y + step * row)));
                    app.world_mut()
                        .resource_mut::<ButtonInput<MouseButton>>()
                        .press(MouseButton::Right);
                    app.update();
                    app.world_mut()
                        .resource_mut::<ButtonInput<MouseButton>>()
                        .reset(MouseButton::Right);
                    assert!(
                        app.world().resource::<gm_menu::GmMenu>().is_open(),
                        "{width} {scale} {col} {row}"
                    );
                    let layout = app
                        .world()
                        .resource::<gm_menu::GmMenu>()
                        .open_layout()
                        .unwrap();
                    let w = app.world().get::<Window>(window).unwrap();
                    assert!(layout.left >= 0. && layout.top >= 0.);
                    assert!(layout.left + layout.width() <= w.width() + 0.01);
                    assert!(layout.top + layout.height() <= w.height() + 0.01);
                    press(&mut app, window, KeyCode::Escape, "");
                    assert!(!app.world().resource::<gm_menu::GmMenu>().is_open());
                    assert_eq!(app.world().resource::<Table>().session.scene, original);
                }
            }
        }
    }
}
