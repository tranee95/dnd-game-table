#![allow(clippy::unwrap_used)]

mod editor_shell;
mod pinned_tools;

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key as LogicalKey, KeyboardInput};
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::prelude::*;
use bevy::window::{FileDragAndDrop, PrimaryWindow};
use table_core::calibration::Calibration;
use table_core::demo::demo_tavern;
use table_core::display::TableMonitor;
use table_core::grid::{CellPos, GridSize};
use table_core::menu::Command;
use table_core::scene::{Blocks, Cell, CellKind, NewObject, Rotation, Scene, ThemeId};
use table_core::session::{Carry, Session};
use table_core::tools::{Mode, ToolKind};
use table_core::viewport::{ScreenSize, Viewport};

use super::{GmView, Screen, Table, gm_menu, in_edit, input, library, map_view, panel, terrain};
use crate::textures::{Pack, load_pack};

#[test]
fn editor_condition_waits_for_the_player_window() {
    let mut app = App::new();
    app.init_resource::<Screen>().add_systems(
        Update,
        (|| panic!("editor ran before the player window was created")).run_if(in_edit),
    );
    app.update();
}

pub(super) fn editor() -> (App, Entity) {
    let mut app = App::new();
    let screen = ScreenSize {
        width_px: 1280,
        height_px: 720,
    };
    let mut window = Window {
        resolution: (screen.width_px, screen.height_px).into(),
        ..default()
    };
    window.set_cursor_position(Some(Vec2::new(420.0, 360.0)));
    let window = app.world_mut().spawn((window, PrimaryWindow)).id();
    app.init_resource::<Assets<Image>>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<Time<Real>>()
        .init_resource::<GmView>()
        .init_resource::<input::ObjectClicks>()
        .init_resource::<gm_menu::GmMenu>()
        .init_resource::<panel::GmPanel>()
        .init_resource::<map_view::GmMapState>()
        .insert_non_send(super::audio::Preview::default())
        .add_message::<KeyboardInput>()
        .add_message::<MouseWheel>()
        .add_message::<FileDragAndDrop>()
        .insert_resource(Screen::Edit)
        .insert_resource(library::Library::new(&std::env::temp_dir()))
        .insert_resource(Table {
            session: Session::new(demo_tavern(), Viewport::new(screen, Calibration::default())),
            window,
            camera: Entity::PLACEHOLDER,
            map: Entity::PLACEHOLDER,
            gm_map: Entity::PLACEHOLDER,
            shade: Entity::PLACEHOLDER,
            fog: Entity::PLACEHOLDER,
            map_image: Handle::default(),
            gm_image: Handle::default(),
            shade_image: Handle::default(),
            fog_image: Handle::default(),
            monitor: TableMonitor::NotFound,
            monitor_name: String::new(),
        })
        .add_systems(
            Update,
            (
                library::screen_input,
                input::handle_keys.run_if(in_edit),
                gm_menu::handle_menu.run_if(in_edit),
                panel::handle_panel.run_if(in_edit),
                map_view::drag_table_frame.run_if(in_edit),
                input::pick_on_double_click.run_if(in_edit),
                map_view::zoom_and_drag.run_if(in_edit),
                input::place_on_click.run_if(in_edit),
            )
                .chain(),
        );
    app.update();
    (app, window)
}

#[test]
fn page_keys_move_one_gm_floor_without_wrapping() {
    let (mut app, _) = editor();
    let session = &mut app.world_mut().resource_mut::<Table>().session;
    session
        .try_add_floor_above("Gallery", |_| Ok::<_, ()>(()))
        .unwrap();
    session.select_floor(0);
    for (key, expected) in [
        (KeyCode::PageUp, 1),
        (KeyCode::PageUp, 1),
        (KeyCode::PageDown, 0),
        (KeyCode::PageDown, 0),
    ] {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        let session = &app.world().resource::<Table>().session;
        assert_eq!(session.scene.active_floor(), expected);
        assert_eq!(session.table_floor(), 0);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset(key);
    }
}

#[test]
fn quick_floor_buttons_switch_gm_then_show_the_floor_behind_the_curtain() {
    let (mut app, window) = editor();
    app.init_resource::<super::gm_bar::GmBar>().add_systems(
        Update,
        super::gm_bar::handle_bar
            .after(gm_menu::handle_menu)
            .before(panel::handle_panel)
            .run_if(in_edit),
    );
    app.update();
    let session = &mut app.world_mut().resource_mut::<Table>().session;
    session
        .try_add_floor_above("Gallery", |_| Ok::<_, ()>(()))
        .unwrap();
    session.select_floor(0);
    session.curtain.close();
    let viewport = session.viewport;
    let [(_, stack), _, (_, eye)] = table_core::layout::floor_buttons(1280., 720.0);
    let click = |app: &mut App, r: table_core::toolbar::Rect| {
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .set_cursor_position(Some(Vec2::new(r.x + r.w / 2.0, r.y + r.h / 2.0)));
        click_map(app);
    };
    click(&mut app, stack);
    click_floor_row(&mut app, window, Command::SelectFloor(1), false);
    let session = &app.world().resource::<Table>().session;
    assert_eq!(session.scene.active_floor(), 1);
    assert_eq!(session.table_floor(), 0);
    click(&mut app, eye);
    let session = &app.world().resource::<Table>().session;
    assert_eq!(session.table_floor(), 1);
    assert!(session.curtain.is_closed());
    assert_eq!(session.viewport, viewport);
}

#[test]
fn deleting_the_displayed_basement_requires_confirmation_and_closes_the_curtain() {
    use table_core::screens::FloorAction;
    let (mut app, window) = editor();
    app.init_resource::<Time>()
        .init_resource::<super::gm_bar::GmBar>()
        .add_systems(Update, library::autosave.before(library::screen_input))
        .add_systems(
            Update,
            super::gm_bar::handle_bar
                .after(gm_menu::handle_menu)
                .run_if(in_edit),
        );
    app.update();
    floor_button(&mut app, window, FloorAction::AddBelow);
    press(&mut app, window, KeyCode::KeyB, "Basement");
    press(&mut app, window, KeyCode::Enter, "");
    app.update();
    app.update();
    floor_button(&mut app, window, FloorAction::ShowOnTable);
    let session = &mut app.world_mut().resource_mut::<Table>().session;
    assert_eq!(session.table_scene().floor().name, "Basement");
    if session.curtain.is_closed() {
        session.curtain.toggle();
    }
    floor_button(&mut app, window, FloorAction::Delete);
    assert!(
        matches!(app.world().resource::<library::Library>().dialog.as_ref(), Some(library::Dialog::DeleteFloor {name, ..}) if name == "Basement")
    );
    press(&mut app, window, KeyCode::Escape, "");
    app.update();
    assert_eq!(
        app.world().resource::<Table>().session.scene.floors().len(),
        2
    );
    floor_button(&mut app, window, FloorAction::Delete);
    press(&mut app, window, KeyCode::Enter, "");
    app.update();
    let session = &app.world().resource::<Table>().session;
    assert_eq!(session.scene.floors().len(), 1);
    assert_eq!(session.table_floor(), 0);
    assert!(session.curtain.is_closed());
}

#[test]
fn fireball_from_gallery_is_previewed_before_applying_once() {
    use table_core::scene::{BalconyMark, GateSide};
    let (mut app, window) = editor();
    app.init_resource::<Time>()
        .init_resource::<super::spells::SpellAim>()
        .add_systems(
            Update,
            super::spells::aim_spell
                .after(input::place_on_click)
                .run_if(in_edit),
        );
    let mut scene = Scene::new("Hall", GridSize::new(12, 12).unwrap(), ThemeId(0));
    for floor in 0..2 {
        if floor == 1 {
            scene.add_floor_above("Gallery").unwrap();
        }
        for y in 0..12 {
            for x in 0..12 {
                scene
                    .set_cell(
                        CellPos::new(x, y),
                        Cell {
                            kind: CellKind::Floor,
                            ..Cell::default()
                        },
                    )
                    .unwrap();
            }
        }
    }
    let caster = CellPos::new(6, 6);
    scene.set_balcony_mark(caster, BalconyMark::OpenEdge(GateSide::West), true);
    let session = &mut app.world_mut().resource_mut::<Table>().session;
    session.open_scene(scene, session.viewport);
    app.init_resource::<super::gm_bar::GmBar>().add_systems(
        Update,
        super::gm_bar::handle_bar.after(gm_menu::handle_menu),
    );
    let table = app.world().resource::<Table>();
    let buttons = table_core::ribbon::ribbon(&gm_menu::menu_info(table, None));
    let picker = buttons
        .iter()
        .position(|button| {
            button.command == Some(Command::SetToolKind(table_core::tools::ToolKind::Spells))
        })
        .unwrap();
    let (_, ribbon) = super::gm_bar::bars(1280.0, &buttons);
    let button = ribbon.rect(picker);
    click_xy(
        &mut app,
        window,
        button.x + button.w / 2.0,
        button.y + button.h / 2.0,
    );
    assert!(!app.world().resource::<gm_menu::GmMenu>().is_open());
    let side = super::editor_layout(app.world().get::<Window>(window).unwrap())
        .side
        .unwrap();
    let catalog = table_core::palette::game::spells(&gm_menu::menu_info(
        app.world().resource::<Table>(),
        None,
    ));
    let labels = table_core::palette::chips(&catalog)
        .into_iter()
        .map(|(l, _)| l)
        .collect::<Vec<_>>();
    let fireball =
        table_core::palette::PaletteLayout::place_with_recent(side, &labels, catalog.len(), 0, 0)
            .tile(0)
            .unwrap();
    click_xy(&mut app, window, fireball.x + 10., fireball.y + 10.);
    let cursor = |app: &mut App, x: f32, y: f32| {
        let world = app.world_mut();
        let (step, left, top) = super::gm_map_view(
            world.get::<Window>(window).unwrap(),
            world.resource::<GmView>(),
        )
        .fit(world.resource::<Table>().session.scene.grid());
        world
            .get_mut::<Window>(window)
            .unwrap()
            .set_cursor_position(Some(Vec2::new(left + x * step, top + y * step)));
    };
    cursor(&mut app, 6.5, 6.5);
    app.update();
    click_map(&mut app);
    let session = &app.world().resource::<Table>().session;
    assert_eq!(session.spells.len(), 1);
    assert!(session.spells[0].cells.contains(&caster));
    assert_eq!(session.spells_on_floor(0), []);
}

fn click_map(app: &mut App) {
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
    let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
    mouse.clear_just_pressed(MouseButton::Left);
    mouse.release(MouseButton::Left);
    app.world_mut()
        .resource_mut::<Time<Real>>()
        .advance_by(std::time::Duration::from_millis(100));
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear_just_released(MouseButton::Left);
}

#[test]
fn double_click_selects_the_top_object_without_moving_it_and_ignores_bare_cells() {
    let (mut app, window) = editor();
    let world = app.world_mut();
    let view = super::gm_map_view(
        world.get::<Window>(window).unwrap(),
        world.resource::<GmView>(),
    );
    // Aim at the second column of the prop, independent of where the panel is docked.
    let grid = world.resource::<Table>().session.scene.grid();
    let (pitch, left, top) = view.fit(grid);
    let cursor = Vec2::new(left + 10.5 * pitch, top + 5.5 * pitch);
    world
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(cursor));
    let cell = view.cell_at(cursor.x, cursor.y, grid).unwrap();
    let mut table = world.resource_mut::<Table>();
    table
        .session
        .apply(None, Command::SetMode(Mode::TerrainBrush));
    assert!(table.session.scene.object_at(cell).is_none());
    click_map(&mut app);
    click_map(&mut app);
    let mut table = app.world_mut().resource_mut::<Table>();
    assert_eq!(table.session.tools.mode(), Mode::TerrainBrush);
    assert!(table.session.carrying.is_none());
    let pos = CellPos::new(cell.x - 1, cell.y);
    let object = || NewObject {
        prop: "tree_small".to_owned(),
        pos,
        width: 2,
        height: 2,
        rotation: Rotation::R0,
        blocks: Blocks::NONE,
    };
    table.session.scene.add_object(object()).unwrap();
    let top = table.session.scene.add_object(object()).unwrap();
    click_map(&mut app);
    click_map(&mut app);
    let session = &app.world().resource::<Table>().session;
    assert_eq!(session.tools.mode(), Mode::Select);
    assert_eq!(session.carrying, Some(Carry::Object(top)));
    assert_eq!(session.carried_object().unwrap().pos, pos);
    let zoom = app.world().resource::<GmView>().zoom;
    wheel(&mut app, window, 1.);
    assert_ne!(app.world().resource::<GmView>().zoom, zoom);
    assert_eq!(
        app.world()
            .resource::<Table>()
            .session
            .carried_object_at(cell)
            .unwrap()
            .rotation,
        Rotation::R0
    );
    press(&mut app, window, KeyCode::KeyR, "к");
    let session = &app.world().resource::<Table>().session;
    assert_eq!(
        session.carried_object_at(cell).unwrap().rotation,
        Rotation::R90
    );
    wheel(&mut app, window, -1.);
    press(&mut app, window, KeyCode::Escape, "");
    assert!(app.world().resource::<Table>().session.carrying.is_none());
    // In Select, a regular click picks up the object. The second press must keep it held.
    click_map(&mut app);
    click_map(&mut app);
    let session = &app.world().resource::<Table>().session;
    assert_eq!(session.carrying, Some(Carry::Object(top)));
    assert_eq!(session.carried_object().unwrap().pos, pos);
}

fn press(app: &mut App, window: Entity, code: KeyCode, text: &str) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(code);
    app.world_mut().write_message(KeyboardInput {
        key_code: code,
        logical_key: LogicalKey::Character(text.into()),
        state: ButtonState::Pressed,
        text: Some(text.into()),
        repeat: false,
        window,
    });
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset(code);
}

#[test]
fn keyboard_messages_reach_editor_in_the_frame_they_are_pressed() {
    let (mut app, window) = editor();
    assert!(app.world().resource::<Table>().session.curtain.is_closed());
    press(&mut app, window, KeyCode::Space, " ");
    assert!(!app.world().resource::<Table>().session.curtain.is_closed());
    press(&mut app, window, KeyCode::Space, " ");
    assert!(app.world().resource::<Table>().session.curtain.is_closed());
    press(&mut app, window, KeyCode::KeyH, "р");
    assert_eq!(
        app.world().resource::<Table>().session.tools.mode(),
        Mode::Hand
    );
    press(&mut app, window, KeyCode::KeyO, "щ");
    assert_eq!(
        app.world().resource::<Table>().session.tools.tool(),
        ToolKind::Doors
    );
}

#[test]
fn d_toggles_the_gate_under_the_cursor() {
    let (mut app, window) = editor();
    let world = app.world_mut();
    let view = super::gm_map_view(
        world.get::<Window>(window).unwrap(),
        world.resource::<GmView>(),
    );
    let mut table = world.resource_mut::<Table>();
    let cell = view
        .cell_at(420.0, 360.0, table.session.scene.grid())
        .unwrap();
    table
        .session
        .scene
        .set_cell(
            cell,
            Cell {
                kind: CellKind::Gate { open: false },
                ..Cell::default()
            },
        )
        .unwrap();
    press(&mut app, window, KeyCode::KeyD, "в");
    let gate = app
        .world()
        .resource::<Table>()
        .session
        .scene
        .cell(cell)
        .unwrap();
    assert_eq!(gate.kind, CellKind::Gate { open: true });
}

fn wheel(app: &mut App, window: Entity, y: f32) {
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 0.0,
        y,
        window,
        phase: TouchPhase::Moved,
    });
    app.update();
}

#[test]
fn alt_wheel_changes_brush_and_unmodified_wheel_zooms() {
    let (mut app, window) = editor();
    let mut table = app.world_mut().resource_mut::<Table>();
    table
        .session
        .apply(None, Command::SetMode(Mode::TerrainBrush));
    let original = table.session.tools.brush();
    let before = app.world().resource::<GmView>().zoom;
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::AltLeft);
    wheel(&mut app, window, 2.0);
    assert_eq!(
        app.world().resource::<Table>().session.tools.brush(),
        original + 4
    );
    assert_eq!(app.world().resource::<GmView>().zoom, before);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset(KeyCode::AltLeft);
    wheel(&mut app, window, 2.0);
    assert_ne!(app.world().resource::<GmView>().zoom, before);
    assert_eq!(
        app.world().resource::<Table>().session.tools.brush(),
        original + 4
    );
}

#[test]
fn the_hand_drags_only_the_gm_camera() {
    let (mut app, window) = editor();
    press(&mut app, window, KeyCode::KeyH, "h");
    wheel(&mut app, window, 8.0);
    let zoom = app.world().resource::<GmView>().zoom;
    let viewport = app.world().resource::<Table>().session.viewport;
    let scene = app.world().resource::<Table>().session.scene.clone();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(515.0, 390.0)));
    app.update();
    assert_ne!(app.world().resource::<GmView>().zoom, zoom);
    assert_eq!(app.world().resource::<Table>().session.viewport, viewport);
    assert_eq!(app.world().resource::<Table>().session.scene, scene);
}

#[test]
fn the_table_label_and_minimap_move_the_same_player_viewport() {
    use table_core::palette::minimap_fit;

    let (mut app, window) = editor();
    let grid = GridSize::new(30, 20).unwrap();
    let scene = Scene::new("Hall", grid, ThemeId(0));
    let world = app.world_mut();
    let session = &mut world.resource_mut::<Table>().session;
    let mut viewport = session.viewport;
    viewport.set_screen(
        ScreenSize {
            width_px: 512,
            height_px: 320,
        },
        grid,
    );
    session.open_scene(scene.clone(), viewport);
    let gm = world.resource::<GmView>();
    let zoom = gm.zoom;
    let window_ref = world.get::<Window>(window).unwrap();
    let (cell, left, top) = super::gm_map_view(window_ref, gm).fit(grid);
    let mini = super::panel::mini_layout(window_ref, false).overview();
    let (mini_cell, mini_left, mini_top) = minimap_fit(mini, grid.cols(), grid.rows());

    let set_cursor = |app: &mut App, cursor| {
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .set_cursor_position(Some(cursor));
    };
    let pan = |app: &App| app.world().resource::<Table>().session.viewport.pan();
    for (start, step, before, after) in [
        (
            Vec2::new(left + 10.0, top + 10.0),
            cell,
            CellPos::new(0, 0),
            CellPos::new(3, 2),
        ),
        (
            Vec2::new(mini_left + mini_cell * 4.25, mini_top + mini_cell * 2.25),
            mini_cell,
            CellPos::new(4, 2),
            CellPos::new(7, 4),
        ),
    ] {
        set_cursor(&mut app, start);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        assert_eq!(pan(&app), before);
        assert!(app.world().resource::<gm_menu::GmMenu>().blocks_mouse());
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear_just_pressed(MouseButton::Left);
        set_cursor(&mut app, start + Vec2::new(3.0, 2.0) * step);
        app.update();
        assert_eq!(pan(&app), after);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
        set_cursor(&mut app, start + Vec2::new(4.0, 2.0) * step);
        app.update();
        let released = CellPos::new(after.x + 1, after.y);
        assert_eq!(pan(&app), released);
        set_cursor(&mut app, start);
        app.update();
        assert_eq!(pan(&app), released);
    }
    set_cursor(
        &mut app,
        Vec2::new(mini_left + mini_cell * 20.5, mini_top + mini_cell * 12.5),
    );
    click_map(&mut app);
    assert_eq!(pan(&app), CellPos::new(16, 10));
    let session = &app.world().resource::<Table>().session;
    assert_eq!(session.scene, scene);
    assert_eq!(session.viewport.calibration(), viewport.calibration());
    assert_eq!(app.world().resource::<GmView>().zoom, zoom);
}

#[test]
fn minimap_plus_changes_table_calibration_by_one_step() {
    let (mut app, window) = editor();
    let world = app.world_mut();
    let window_ref = world.get::<Window>(window).unwrap();
    let layout = super::panel::mini_layout(window_ref, false);
    let (_, button) = layout.table_scale_buttons()[0];
    let old = world.resource::<Table>().session.viewport.calibration();
    world
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(
            button.x + button.w / 2.0,
            button.y + button.h / 2.0,
        )));
    world
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
    assert_eq!(
        app.world()
            .resource::<Table>()
            .session
            .viewport
            .calibration(),
        old.bigger()
    );
    assert_eq!(
        app.world().resource::<GmView>().zoom,
        table_core::viewport::GmZoom::FIT
    );
}

#[test]
fn a_table_shore_uses_only_revealed_land_and_water() {
    let mut app = App::new();
    app.init_resource::<Assets<Image>>()
        .add_systems(Startup, load_pack);
    app.update();
    let world = app.world_mut();
    let grid = GridSize::new(2, 1).unwrap();
    let mut scene = Scene::new("shore", grid, ThemeId(0));
    let shore = CellPos::new(0, 0);
    let water = CellPos::new(1, 0);
    scene
        .set_cell(
            water,
            Cell {
                look: 2,
                ..Cell::default()
            },
        )
        .unwrap();
    scene.fog_mut().set_revealed(grid, water, true);
    let mut edges = terrain::TerrainTransitions::default();
    world.resource_scope(|world, mut images: Mut<Assets<Image>>| {
        let pack = world.resource::<Pack>();
        assert!(
            edges
                .texture(&mut images, pack, &scene, water, true)
                .is_none()
        );
        assert!(
            edges
                .texture(&mut images, pack, &scene, water, false)
                .is_some()
        );
        scene.fog_mut().set_revealed(grid, shore, true);
        let texture = edges
            .texture(&mut images, pack, &scene, water, true)
            .unwrap();
        let pixels = images.get(&texture.image).unwrap().data.as_ref().unwrap();
        assert!(pixels.as_chunks::<4>().0.iter().any(|pixel| pixel[3] > 200));
    });
}

#[test]
#[allow(clippy::too_many_lines)]
fn campaign_panel_actions_keep_the_player_scene_until_show() {
    use table_core::campaign::Campaign;
    use table_core::campaign_settings::{Action, Layout, Tab};
    use table_core::registry::TileRect;
    use table_core::store::load_campaigns;

    let (mut app, window) = editor();
    let directory = tempfile::tempdir().unwrap();
    let mut library = library::Library::new(directory.path());
    let mut campaign = Campaign::new("Campaign");
    let grid = GridSize::new(10, 8).unwrap();
    let mut tavern = Scene::new("Таверна", grid, ThemeId(0));
    let tavern_id = campaign.add_scene_copy(&tavern, None);
    campaign
        .curtains
        .push(table_core::campaign::CampaignCurtain {
            name: "Market".into(),
            image: table_core::image_board::ImageBoard::new(vec![42], [1, 1]).unwrap(),
        });
    let castle_id = campaign.add_scene_copy(&Scene::new("Замок", grid, ThemeId(0)), None);
    let mill_id = campaign.add_scene_copy(&Scene::new("Мельница", grid, ThemeId(0)), None);
    assert!(campaign.add_today(castle_id));
    assert!(campaign.add_today(tavern_id));
    library.campaign = Some("demo".into());
    library.campaigns.push(("demo".into(), campaign));
    app.insert_resource(library)
        .insert_resource(Screen::Campaign)
        .init_resource::<Time>()
        .add_systems(
            Update,
            super::campaign_panel::input.before(library::screen_input),
        )
        .add_systems(Update, library::show_curtain.after(library::screen_input));
    let cover = app
        .world_mut()
        .spawn((library::TableCover, Visibility::Inherited))
        .id();
    app.update();

    let closed = super::campaign_panel::layout(1280.0, 720.0, false, false);
    let preview = super::campaign_panel::layout(1280.0, 720.0, false, true).preview;
    let center = |r: TileRect| Vec2::new(r.x + r.w / 2.0, r.y + r.h / 2.0);
    let point_at = |app: &mut App, r| {
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .set_cursor_position(Some(center(r)));
    };
    let click = |app: &mut App, r| {
        point_at(app, r);
        click_map(app);
    };
    click(&mut app, closed.tabs[2]);
    click(&mut app, closed.tabs[0]);
    let players = table_core::screens::campaign_buttons(1280.0, false)
        .into_iter()
        .find(|(id, _, _)| *id == table_core::screens::CampaignButton::Settings)
        .unwrap()
        .2;
    click(&mut app, players);
    assert!(matches!(
        app.world().resource::<library::Library>().dialog,
        Some(library::Dialog::CampaignSettings(_))
    ));
    press(&mut app, window, KeyCode::Escape, "");
    click(&mut app, players);
    let setting = |app: &mut App, action| {
        let library = app.world().resource::<library::Library>();
        let Some(library::Dialog::CampaignSettings(state)) = &library.dialog else {
            panic!("settings closed")
        };
        let layout = Layout::new(1280., 720., state, library.current_campaign().unwrap().1);
        let rect = layout
            .controls
            .iter()
            .find(|(id, _)| *id == action)
            .unwrap()
            .1;
        click(app, rect);
    };
    setting(&mut app, Action::Row(1));
    let current = |app: &App| {
        app.world()
            .resource::<library::Library>()
            .current_campaign()
            .unwrap()
            .1
            .active_curtain
    };
    assert_eq!(current(&app), None);
    setting(&mut app, Action::Apply);
    assert_eq!(current(&app), Some(0));
    setting(&mut app, Action::Delete);
    setting(&mut app, Action::CancelDelete);
    assert_eq!(current(&app), Some(0));
    setting(&mut app, Action::Delete);
    setting(&mut app, Action::ConfirmDelete);
    assert_eq!(current(&app), None);
    setting(&mut app, Action::Tab(Tab::Players));
    press(&mut app, window, KeyCode::KeyM, "Mira, Lena");
    setting(&mut app, Action::AddPlayer);
    press(&mut app, window, KeyCode::KeyA, "Al");
    setting(&mut app, Action::AddPlayer);
    press(&mut app, window, KeyCode::KeyB, "Bob");
    setting(&mut app, Action::RemovePlayer(1));
    setting(&mut app, Action::Player(0));
    press(&mut app, window, KeyCode::KeyA, " Jr.");
    setting(&mut app, Action::AddPlayer);
    press(&mut app, window, KeyCode::KeyB, "bob");
    setting(&mut app, Action::Apply);
    let lib = app.world().resource::<library::Library>();
    let (saved, errors) = load_campaigns(&lib.campaigns_dir);
    assert!(errors.is_empty());
    assert_eq!(saved[0].1.players, ["Mira, Lena Jr.", "Bob"]);
    let Some(library::Dialog::CampaignSettings(state)) = &lib.dialog else {
        panic!("settings closed")
    };
    assert_eq!(state.names, saved[0].1.players);
    assert!(state.focused_player < state.names.len());
    assert_eq!(saved[0].1.curtains, []);
    setting(&mut app, Action::Close);
    point_at(&mut app, closed.row(2).1);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
    point_at(&mut app, closed.row(1).0);
    {
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.clear_just_pressed(MouseButton::Left);
        mouse.release(MouseButton::Left);
    }
    app.update();
    click(&mut app, closed.row(1).0);
    assert_eq!(
        app.world().get::<Visibility>(cover),
        Some(&Visibility::Inherited)
    );
    click(&mut app, preview.show);
    assert_eq!(
        app.world().get::<Visibility>(cover),
        Some(&Visibility::Hidden)
    );
    assert_eq!(
        app.world().resource::<Table>().session.scene.name,
        "Таверна"
    );

    let cell = CellPos::new(0, 0);
    tavern.fog_mut().set_revealed(grid, cell, true);
    app.world_mut().resource_mut::<Table>().session.scene = tavern;
    let path = app
        .world()
        .resource::<library::Library>()
        .campaigns_dir
        .clone();
    let before_cancel = std::fs::read(path.join("demo.ron")).unwrap();
    let closed = super::campaign_panel::layout(1280.0, 720.0, true, false);
    let preview = super::campaign_panel::layout(1280.0, 720.0, true, true).preview;
    click(&mut app, closed.tab);
    press(&mut app, window, KeyCode::KeyM, "МЕЛЬНИЦА");
    click(&mut app, closed.row(1).0);
    click(&mut app, preview.close);
    assert_eq!(std::fs::read(path.join("demo.ron")).unwrap(), before_cancel);
    assert_eq!(
        app.world().get::<Visibility>(cover),
        Some(&Visibility::Hidden)
    );
    assert_eq!(
        app.world().resource::<Table>().session.scene.name,
        "Таверна"
    );
    click(&mut app, closed.row(1).0);
    click(&mut app, preview.show);
    assert_eq!(
        app.world().resource::<Table>().session.scene.name,
        "Мельница"
    );

    click(&mut app, closed.tab);
    click(&mut app, closed.previous);
    {
        let library = app.world().resource::<library::Library>();
        let (_, campaign) = library.current_campaign().unwrap();
        let tavern_preview = library.scene_panel.selection.preview(campaign).unwrap();
        assert!(tavern_preview.fog().is_revealed(grid, cell));
        assert_eq!(campaign.current(), Some(mill_id));
    }
    press(&mut app, window, KeyCode::Escape, "");
    click(&mut app, closed.row(2).0);
    click(&mut app, preview.show);
    assert_eq!(app.world().resource::<Table>().session.scene.name, "Замок");
    let (reopened, errors) = load_campaigns(&path);
    assert_eq!(errors.len(), 0, "{errors:?}");
    let (_, campaign) = &reopened[0];
    assert_eq!(campaign.today(), &[tavern_id, castle_id]);
    assert_eq!(campaign.previous(), Some(mill_id));
    assert_eq!(
        campaign.journal()[0].scenes,
        ["Таверна", "Мельница", "Замок"]
    );

    // Start another app from the saved campaign and browse the previous card.
    let (mut app, window) = editor();
    let mut library = library::Library::new(directory.path());
    library.reload();
    library.campaign = Some("demo".into());
    app.insert_resource(library)
        .insert_resource(Screen::Campaign)
        .init_resource::<Time>()
        .add_systems(
            Update,
            super::campaign_panel::input.before(library::screen_input),
        )
        .add_systems(Update, library::show_curtain.after(input::handle_keys));
    let cover = app
        .world_mut()
        .spawn((library::TableCover, Visibility::Inherited))
        .id();
    // An earlier session may have left the curtain open behind the library screen.
    app.world_mut()
        .resource_mut::<Table>()
        .session
        .curtain
        .toggle();
    app.update();
    let closed = super::campaign_panel::layout(1280.0, 720.0, false, false);
    click_rect(&mut app, window, closed.previous);
    assert_eq!(
        app.world()
            .resource::<library::Library>()
            .scene_panel
            .selection
            .selected(),
        Some(mill_id)
    );
    press(&mut app, window, KeyCode::Escape, "");

    let (_, _, resume) = table_core::screens::campaign_buttons(1280.0, true)
        .into_iter()
        .find(|(action, _, _)| *action == table_core::screens::CampaignButton::Continue)
        .unwrap();
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(center(resume)));
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
    assert_eq!(*app.world().resource::<Screen>(), Screen::Edit);
    assert_eq!(app.world().resource::<Table>().session.scene.name, "Замок");
    assert_eq!(
        app.world().get::<Visibility>(cover),
        Some(&Visibility::Inherited)
    );
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .reset(MouseButton::Left);
    app.update();
    assert_eq!(
        app.world().get::<Visibility>(cover),
        Some(&Visibility::Inherited)
    );
    press(&mut app, window, KeyCode::Space, " ");
    assert_eq!(
        app.world().get::<Visibility>(cover),
        Some(&Visibility::Hidden)
    );
}

#[test]
fn registry_creates_named_scenes_and_renames_the_saved_entry() {
    use table_core::screens::{
        RegistryButton, RegistryMode, TileAction, header_buttons, menu_rects, tile_actions,
    };
    use table_core::store::{load_registry, read_scene, scene_path};

    let (mut app, window) = editor();
    let root = tempfile::tempdir().unwrap();
    let lib = library::Library::new(root.path());
    let dir = lib.dir.clone();
    std::fs::create_dir_all(&dir).unwrap();
    app.insert_resource(lib).insert_resource(Screen::Registry);
    app.update();

    let (_, _, create) = header_buttons(1280.0, RegistryMode::Browse, 0)
        .into_iter()
        .find(|(button, _, _)| *button == RegistryButton::NewScene)
        .unwrap();
    click_rect(&mut app, window, create);
    assert!(matches!(
        app.world().resource::<library::Library>().dialog,
        Some(library::Dialog::NewScene(_))
    ));
    press(&mut app, window, KeyCode::Enter, "");
    assert_eq!(*app.world().resource::<Screen>(), Screen::Registry);
    assert_eq!(load_registry(&dir).0.as_slice(), []);
    press(&mut app, window, KeyCode::Escape, "");
    assert!(app.world().resource::<library::Library>().dialog.is_none());
    assert_eq!(load_registry(&dir).0.as_slice(), []);

    click_rect(&mut app, window, create);
    let title = "Мост: север";
    press(&mut app, window, KeyCode::KeyM, title);
    press(&mut app, window, KeyCode::Enter, "");
    assert_eq!(*app.world().resource::<Screen>(), Screen::Edit);
    assert_eq!(app.world().resource::<Table>().session.scene.name, title);

    let (loaded, errors) = load_registry(&dir);
    assert!(errors.is_empty());
    let [(entry, original)] = loaded.as_slice() else {
        panic!("expected one saved scene");
    };
    assert_eq!(original.name, title);
    assert_eq!(entry.file, "Мост_ север");
    let path = scene_path(&dir, &entry.file);

    app.insert_resource(Screen::Registry);
    app.update();
    let card = table_core::registry::organizer::grid(
        1280.0,
        720.0,
        1,
        0.0,
        table_core::screens::HEADER_HEIGHT + table_core::registry::organizer::BANNER,
    )
    .rect(0);
    let cursor = Vec2::new(card.x + card.w / 2.0, card.y + card.h / 2.0);
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(cursor));
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Right);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .reset(MouseButton::Right);
    let actions = tile_actions(false);
    let rename = actions
        .iter()
        .position(|&action| action == TileAction::Rename)
        .unwrap();
    click_rect(
        &mut app,
        window,
        menu_rects(cursor.x, cursor.y, actions.len(), 1280.0, 720.0)[rename],
    );
    for _ in title.chars() {
        press(&mut app, window, KeyCode::Backspace, "");
    }
    press(&mut app, window, KeyCode::KeyM, "Мост: юг");
    press(&mut app, window, KeyCode::Enter, "");

    let saved = read_scene(&path).unwrap();
    let mut expected = original.clone();
    expected.name = "Мост: юг".to_owned();
    assert_eq!(saved.name, expected.name);
    assert!(saved.same_content(&expected));
    assert_eq!(load_registry(&dir).0.len(), 1);
}

#[test]
#[allow(clippy::too_many_lines)]
fn floor_dialogs_edit_the_selected_map_and_save_the_campaign_copy() {
    use table_core::campaign::Campaign;
    use table_core::scene::Ceiling;
    use table_core::screens::{FloorAction, RegistryButton, RegistryMode, header_buttons};
    use table_core::store::{load_campaigns, save_campaign};

    let (mut app, window) = editor();
    let root = tempfile::tempdir().unwrap();
    let lib = library::Library::new(root.path());
    std::fs::create_dir_all(&lib.dir).unwrap();
    std::fs::create_dir_all(&lib.campaigns_dir).unwrap();
    app.insert_resource(lib)
        .insert_resource(Screen::Registry)
        .init_resource::<Time>()
        .init_resource::<super::gm_bar::GmBar>()
        .add_systems(Update, library::autosave.before(library::screen_input))
        .add_systems(
            Update,
            super::gm_bar::handle_bar
                .after(gm_menu::handle_menu)
                .run_if(in_edit),
        )
        .add_systems(
            Update,
            super::editor::draw_scene
                .after(super::gm_bar::handle_bar)
                .run_if(in_edit),
        );
    app.update();

    let (_, _, button) = header_buttons(1280.0, RegistryMode::Browse, 0)
        .into_iter()
        .find(|(button, _, _)| *button == RegistryButton::NewScene)
        .unwrap();
    click_rect(&mut app, window, button);
    press(&mut app, window, KeyCode::KeyH, "Hall");
    press(&mut app, window, KeyCode::Tab, "");
    press(&mut app, window, KeyCode::Digit1, "12");
    press(&mut app, window, KeyCode::Tab, "");
    press(&mut app, window, KeyCode::Digit1, "10");
    let dialog = app
        .world()
        .resource::<library::Library>()
        .dialog
        .as_ref()
        .unwrap();
    let (panel, _) = dialog.rects(1280.0, 720.0);
    let checkbox = table_core::screens::new_scene_fields(panel)
        .into_iter()
        .find(|(field, _)| *field == table_core::screens::SceneField::AutoExpand)
        .unwrap()
        .1;
    click_rect(&mut app, window, checkbox);
    press(&mut app, window, KeyCode::Space, " ");
    press(&mut app, window, KeyCode::Enter, "");

    let initial = app.world().resource::<Table>().session.scene.clone();
    assert!(!initial.auto_expand);
    assert_eq!(initial.grid(), GridSize::new(12, 10).unwrap());
    assert_eq!(initial.floor().ceiling, Ceiling::default());

    let mut campaign = Campaign::new("Demo");
    let id = campaign.add_scene_copy(&initial, None);
    let mut lib = app.world_mut().resource_mut::<library::Library>();
    let directory = lib.campaigns_dir.clone();
    save_campaign(&directory, "demo", &campaign).unwrap();
    lib.campaigns.push(("demo".to_owned(), campaign));
    lib.open = Some(library::Opened::Campaign {
        file: "demo".to_owned(),
        id,
    });

    floor_button(&mut app, window, FloorAction::Rename);
    press(&mut app, window, KeyCode::Backspace, "");
    press(&mut app, window, KeyCode::KeyH, "Hall");
    press(&mut app, window, KeyCode::Enter, "");
    press(&mut app, window, KeyCode::Escape, "");
    app.update();
    let same_cell = CellPos::new(3, 3);
    paint_floor(&mut app, window, same_cell);
    floor_button(&mut app, window, FloorAction::Add);
    press(&mut app, window, KeyCode::KeyG, "Gallery");
    press(&mut app, window, KeyCode::Enter, "");
    app.update();
    let [_, (_, contour), _] = table_core::layout::floor_buttons(1280., 720.0);
    click_xy(
        &mut app,
        window,
        contour.x + contour.w / 2.0,
        contour.y + contour.h / 2.0,
    );
    let session = &app.world().resource::<Table>().session;
    assert!(
        session.show_lower_floor && session.curtain.is_closed(),
        "floor={} contour={} curtain={} dialog={:?}",
        session.scene.floor().name,
        session.show_lower_floor,
        session.curtain.is_closed(),
        app.world().resource::<library::Library>().dialog
    );
    assert_eq!(session.table_scene().floor().name, "Hall");
    let viewport = session.viewport;
    assert_eq!(session.scene.floor().elevation_ft, 30);
    assert_eq!(
        session
            .scene
            .lower_floor_cell(CellPos::new(3, 3))
            .unwrap()
            .kind,
        CellKind::Floor
    );
    assert_eq!(
        session.scene.cell(CellPos::new(3, 3)).unwrap().kind,
        CellKind::Void
    );
    app.update();
    floor_button(&mut app, window, FloorAction::Preview);
    app.update();
    assert!(matches!(
        app.world().resource::<library::Library>().dialog,
        Some(library::Dialog::FloorPreview)
    ));
    press(&mut app, window, KeyCode::Escape, "");
    assert_eq!(
        app.world()
            .resource::<Table>()
            .session
            .table_scene()
            .floor()
            .name,
        "Hall"
    );
    floor_button(&mut app, window, FloorAction::ShowOnTable);
    let session = &app.world().resource::<Table>().session;
    assert_eq!(session.table_scene().floor().name, "Gallery");
    assert_eq!(session.viewport, viewport);
    assert!(session.curtain.is_closed());
    press(&mut app, window, KeyCode::Escape, "");
    app.update();
    paint_floor(&mut app, window, CellPos::new(8, 4));
    paint_floor(&mut app, window, same_cell);
    open_floor_position(&mut app, window, same_cell);
    press(&mut app, window, KeyCode::KeyS, "Scout");
    press(&mut app, window, KeyCode::Enter, "");
    app.update();
    floor_button(&mut app, window, FloorAction::Below);
    assert_eq!(
        app.world()
            .resource::<Table>()
            .session
            .table_scene()
            .floor()
            .name,
        "Gallery"
    );
    floor_button(&mut app, window, FloorAction::ShowOnTable);
    press(&mut app, window, KeyCode::Escape, "");
    app.update();
    open_floor_position(&mut app, window, same_cell);
    press(&mut app, window, KeyCode::KeyC, "Companion");
    press(&mut app, window, KeyCode::Enter, "");
    app.update();

    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::ControlLeft);
    press(&mut app, window, KeyCode::KeyS, "");
    app.update();
    let (loaded, errors) = load_campaigns(&directory);
    assert!(errors.is_empty(), "{errors:?}");
    let mut copy = loaded[0].1.scenes()[0].scene.clone();
    assert_eq!(copy.floor().name, "Hall");
    assert_eq!(copy.floor_positions()[0].label, "Companion");
    assert_eq!(copy.floor_positions()[0].pos, same_cell);
    assert_eq!(copy.floor().ceiling, Ceiling::default());
    assert_eq!(copy.cell(CellPos::new(8, 4)).unwrap().kind, CellKind::Void);
    assert!(copy.select_floor(1));
    assert_eq!(copy.floor().name, "Gallery");
    assert_eq!(copy.floor_positions()[0].label, "Scout");
    assert_eq!(copy.floor_positions()[0].pos, same_cell);
    assert_eq!(copy.floor().elevation_ft, 30);
    assert_eq!(copy.cell(CellPos::new(8, 4)).unwrap().kind, CellKind::Floor);
}

#[test]
fn holding_a_library_click_does_not_paint_the_opened_scene() {
    let (mut app, window) = editor();
    let root = tempfile::tempdir().unwrap();
    let mut library = library::Library::new(root.path());
    std::fs::create_dir_all(&library.dir).unwrap();
    let scene = Scene::new("Hall", GridSize::new(14, 10).unwrap(), ThemeId(0));
    table_core::store::save_scene(&library.dir, "hall", &scene).unwrap();
    library.reload();
    app.insert_resource(library)
        .insert_resource(Screen::Registry)
        .init_resource::<Time>()
        .add_systems(
            Update,
            (super::editor::grow_map, super::editor::draw_scene)
                .chain()
                .after(input::place_on_click)
                .run_if(in_edit),
        );
    app.update();

    let tile = table_core::registry::organizer::grid(
        1280.0,
        720.0,
        1,
        0.0,
        table_core::screens::HEADER_HEIGHT,
    )
    .rect(0);
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(
            tile.x + tile.w / 2.0,
            tile.y + tile.h / 2.0,
        )));
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
    assert_eq!(*app.world().resource::<Screen>(), Screen::Registry);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .release(MouseButton::Left);
    app.update();
    assert_eq!(*app.world().resource::<Screen>(), Screen::Edit);
    app.update();
    let opened = &app.world().resource::<Table>().session.scene;
    assert!(opened.same_content(&scene));
}

#[test]
#[allow(clippy::too_many_lines)]
fn registry_card_moves_by_drag_and_context_menu_without_opening_the_editor() {
    use table_core::{
        registry::organizer::{self, Control},
        screens::{HEADER_HEIGHT, TileAction, menu_rects, search_rect, tile_actions},
    };
    let (mut app, window) = editor();
    let root = tempfile::tempdir().unwrap();
    let mut lib = library::Library::new(root.path());
    let scene = Scene::new("Bridge", GridSize::new(4, 4).unwrap(), ThemeId(0));
    table_core::store::save_scene(&lib.dir, "bridge", &scene).unwrap();
    lib.reload();
    app.insert_resource(lib).insert_resource(Screen::Registry);
    app.update();
    let controls = organizer::controls(1280.0, 720.0, search_rect(1280.0), 1, 0, false);
    let rect = |c| {
        controls
            .iter()
            .find(|(control, _)| *control == c)
            .unwrap()
            .1
    };
    click_rect(&mut app, window, rect(Control::Create));
    press(&mut app, window, KeyCode::KeyD, "Docks");
    press(&mut app, window, KeyCode::Enter, "");
    click_rect(&mut app, window, rect(Control::All));
    let tile = organizer::grid(1280.0, 720.0, 1, 0.0, HEADER_HEIGHT).rect(0);
    let center = Vec2::new(tile.x + 40.0, tile.y + 30.0);
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(center));
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
    let folder = rect(Control::Folder(0));
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(folder.x + 10.0, folder.y + 10.0)));
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear_just_pressed(MouseButton::Left);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .release(MouseButton::Left);
    app.update();
    assert_eq!(*app.world().resource::<Screen>(), Screen::Registry);
    click_rect(&mut app, window, folder);
    assert_eq!(
        library::page(
            app.world().resource::<library::Library>(),
            Screen::Registry,
            1280.0,
            &[]
        )
        .tiles
        .len(),
        1
    );
    let choose_at_card = |app: &mut App, destination: usize| {
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .set_cursor_position(Some(center));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset(MouseButton::Right);
        let actions = tile_actions(false);
        let index = actions.iter().position(|a| *a == TileAction::Move).unwrap();
        click_rect(
            app,
            window,
            menu_rects(center.x, center.y, actions.len(), 1280.0, 720.0)[index],
        );
        // The destination list replaces the action list at the card.
        click_rect(
            app,
            window,
            menu_rects(center.x, center.y, 2, 1280.0, 720.0)[destination],
        );
    };
    choose_at_card(&mut app, 0);
    let lib = app.world().resource::<library::Library>();
    assert_eq!(lib.organization.last, None);
    assert!(
        library::page(lib, Screen::Registry, 1280.0, &[])
            .tiles
            .is_empty()
    );
    assert_eq!(lib.scene("bridge"), Some(&scene));
    click_rect(&mut app, window, rect(Control::Unfiled));
    choose_at_card(&mut app, 1);
    click_rect(&mut app, window, folder);
    let lib = app.world().resource::<library::Library>();
    assert_eq!(
        library::page(lib, Screen::Registry, 1280.0, &[]).tiles[0].key,
        "bridge"
    );
}

#[test]
fn folder_menu_renames_and_deletes_a_populated_folder() {
    use table_core::{
        registry::organizer::{self, Control},
        screens::{menu_rects, search_rect},
    };
    let (mut app, window) = editor();
    let root = tempfile::tempdir().unwrap();
    let mut lib = library::Library::new(root.path());
    let scene = Scene::new("Bridge", GridSize::new(4, 4).unwrap(), ThemeId(0));
    table_core::store::save_scene(&lib.dir, "bridge", &scene).unwrap();
    lib.reload();
    lib.create_folder("A".into());
    assert!(lib.organize(|state| state.move_to("bridge", Some("A"))));
    app.insert_resource(lib).insert_resource(Screen::Registry);
    app.update();
    let (_, r) = organizer::controls(1280.0, 720.0, search_rect(1280.0), 1, 0, false)
        .into_iter()
        .find(|(c, _)| *c == Control::Folder(0))
        .unwrap();
    let at = Vec2::new(r.x + 8.0, r.y + 8.0);
    let select = |app: &mut App, i: usize| {
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .set_cursor_position(Some(at));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset(MouseButton::Right);
        assert!(
            app.world().resource::<library::Library>().menu.is_some(),
            "folder should open its own menu"
        );
        click_rect(app, window, menu_rects(at.x, at.y, 2, 1280.0, 720.0)[i]);
    };
    select(&mut app, 0);
    press(&mut app, window, KeyCode::Backspace, "");
    press(&mut app, window, KeyCode::KeyB, "Берег");
    press(&mut app, window, KeyCode::Enter, "");
    let lib = app.world().resource::<library::Library>();
    assert_eq!(lib.folder.as_deref(), Some("Берег"));
    assert_eq!(
        library::page(lib, Screen::Registry, 1280.0, &[]).tiles[0].key,
        "bridge"
    );
    select(&mut app, 1);
    press(&mut app, window, KeyCode::Escape, "");
    assert_eq!(
        app.world()
            .resource::<library::Library>()
            .organization
            .folders,
        ["Берег"]
    );
    select(&mut app, 1);
    press(&mut app, window, KeyCode::Enter, "");
    let mut reopened = library::Library::new(root.path());
    reopened.reload();
    assert_eq!(reopened.organization.folders, Vec::<String>::new());
    reopened.folder = Some(String::new());
    assert_eq!(
        library::page(&reopened, Screen::Registry, 1280.0, &[]).tiles[0].key,
        "bridge"
    );
    assert_eq!(reopened.scene("bridge"), Some(&scene));
}

fn click_rect(app: &mut App, window: Entity, r: table_core::registry::TileRect) {
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(r.x + r.w / 2.0, r.y + r.h / 2.0)));
    click_map(app);
}

fn floor_button(app: &mut App, window: Entity, action: table_core::screens::FloorAction) {
    use table_core::screens::FloorAction;
    app.update();
    let [(_, stack), _, (_, eye)] = table_core::layout::floor_buttons(1280., 720.0);
    let command = Command::FloorAction(action);
    match action {
        FloorAction::ShowOnTable => {
            click_xy(app, window, eye.x + 4.0, eye.y + 4.0);
            return;
        }
        FloorAction::Preview | FloorAction::Add | FloorAction::AddBelow | FloorAction::Delete => {
            app.world_mut()
                .get_mut::<Window>(window)
                .unwrap()
                .set_cursor_position(Some(Vec2::new(stack.x + 4.0, stack.y + 4.0)));
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .press(MouseButton::Right);
            app.update();
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .reset(MouseButton::Right);
            click_floor_row(app, window, command, true);
            return;
        }
        FloorAction::Above | FloorAction::Below => {
            let floor = app
                .world()
                .resource::<Table>()
                .session
                .scene
                .adjacent_floor(action == FloorAction::Above)
                .unwrap();
            click_xy(app, window, stack.x + 4.0, stack.y + 4.0);
            click_floor_row(app, window, Command::SelectFloor(floor), false);
            return;
        }
        _ => {}
    }
    let (menus, _) = super::gm_bar::bars(1280.0, &[]);
    let table = app.world().resource::<Table>();
    let bar = table_core::toolbar::menu_bar(&table.session.scene, &gm_menu::menu_info(table, None));
    let index = bar
        .iter()
        .position(|m| m.entries.iter().any(|e| e.command == Some(command)))
        .unwrap();
    let title = menus.rect(index + 1);
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(title.x + 12.0, title.y + 12.0)));
    click_map(app);
    let item = app
        .world()
        .resource::<gm_menu::GmMenu>()
        .command_point(command)
        .unwrap_or_else(|| panic!("menu failed to open for {action:?}"));
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(item));
    click_map(app);
}

fn click_xy(app: &mut App, window: Entity, x: f32, y: f32) {
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(x, y)));
    click_map(app);
}

fn click_floor_row(app: &mut App, window: Entity, command: Command, manage: bool) {
    use table_core::menu::{MenuLayout, ROW_HEIGHT};
    let entries =
        table_core::toolbar::floor_popup(&app.world().resource::<Table>().session.scene, manage);
    let row = entries
        .iter()
        .position(|e| e.command == Some(command) && e.label != "↑" && e.label != "↓")
        .unwrap();
    let (_, button) = table_core::layout::floor_buttons(1280., 720.0)[0];
    #[allow(clippy::cast_precision_loss)]
    let layout = MenuLayout::place(
        button.x,
        button.y - entries.len() as f32 * ROW_HEIGHT,
        entries.len(),
        1280.0,
        720.0,
    );
    let (x, y) = layout.row_corner(row);
    click_xy(app, window, x + 10.0, y + ROW_HEIGHT / 2.0);
}

fn click_cell_menu(
    app: &mut App,
    window: Entity,
    cell: CellPos,
    command: Command,
) -> table_core::menu::MenuLayout {
    use table_core::cell_menu::{Here, context_menu};
    use table_core::menu::{MenuLayout, ROW_HEIGHT};

    let world = app.world_mut();
    let window_data = world.get::<Window>(window).unwrap();
    let scene = &world.resource::<Table>().session.scene;
    let (size, left, top) =
        super::gm_map_view(window_data, world.resource::<GmView>()).fit(scene.grid());
    #[allow(clippy::cast_precision_loss)]
    let cursor = Vec2::new(
        left + (cell.x as f32 + 0.5) * size,
        top + (cell.y as f32 + 0.5) * size,
    );
    let entries = context_menu(scene, Some(cell), &Here::default());
    let row = entries
        .iter()
        .position(|entry| entry.command == Some(command))
        .unwrap();
    let layout = MenuLayout::place(
        cursor.x,
        cursor.y,
        entries.len(),
        window_data.width(),
        window_data.height(),
    );
    world
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(cursor));
    world
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Right);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .reset(MouseButton::Right);
    let (x, y) = layout.row_corner(row);
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(x + 12.0, y + ROW_HEIGHT / 2.0)));
    click_map(app);
    layout
}

fn open_floor_position(app: &mut App, window: Entity, cell: CellPos) {
    click_cell_menu(app, window, cell, Command::FloorPosition(cell));
    assert!(matches!(
        app.world().resource::<library::Library>().dialog,
        Some(library::Dialog::FloorPosition { .. })
    ));
}

fn paint_floor(app: &mut App, window: Entity, cell: CellPos) {
    let world = app.world_mut();
    let view = super::gm_map_view(
        world.get::<Window>(window).unwrap(),
        world.resource::<GmView>(),
    );
    let mut table = world.resource_mut::<Table>();
    table
        .session
        .apply(None, Command::SetMode(Mode::TerrainBrush));
    let (size, left, top) = view.fit(table.session.scene.grid());
    let x = left + size * (f32::from(u16::try_from(cell.x).unwrap()) + 0.5);
    let y = top + size * (f32::from(u16::try_from(cell.y).unwrap()) + 0.5);
    world
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(x, y)));
    click_map(app);
}

#[test]
#[allow(clippy::too_many_lines)]
fn campaign_audio_actions_open_in_the_gm_window_and_save_the_scene_settings() {
    use table_core::audio::{AudioGroup, AudioTransition, import_audio};
    use table_core::campaign::Campaign;
    use table_core::store::load_campaigns;

    let (mut app, window) = editor();
    let directory = tempfile::tempdir().unwrap();
    let recording = directory.path().join("Bell.wav");
    std::fs::write(
        &recording,
        b"RIFF\x26\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x02\0\0\0\x01\0",
    )
    .unwrap();
    let mut library = library::Library::new(directory.path());
    let mut campaign = Campaign::new("Campaign");
    let scene = demo_tavern();
    let scene_id = campaign.add_scene_copy(&scene, None);
    let track = import_audio(&library.campaigns_dir, "demo", &mut campaign, &[recording])
        .unwrap()
        .added[0];
    library.campaign = Some("demo".into());
    library.campaigns.push(("demo".into(), campaign));
    app.insert_resource(library)
        .insert_resource(Screen::Campaign)
        .init_resource::<Time>()
        .add_systems(
            Update,
            library::autosave
                .after(library::screen_input)
                .run_if(resource_equals(Screen::Edit)),
        );
    app.add_systems(
        Update,
        super::campaign_panel::input.before(library::screen_input),
    );
    let camera = app
        .world_mut()
        .spawn((
            super::GmCamera,
            bevy::camera::visibility::RenderLayers::default(),
        ))
        .id();
    app.add_systems(Update, library::show_screen.after(library::screen_input));
    app.update();

    let click = |app: &mut App, x, y| {
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .set_cursor_position(Some(Vec2::new(x, y)));
        click_map(app);
    };
    let button = super::campaign_panel::layout(1280.0, 720.0, false, false).tabs[2];
    click(
        &mut app,
        button.x + button.w / 2.0,
        button.y + button.h / 2.0,
    );
    assert!(
        app.world()
            .resource::<library::Library>()
            .audio_captures_input()
    );
    press(&mut app, window, KeyCode::Escape, "");
    assert_eq!(*app.world().resource::<Screen>(), Screen::Campaign);

    app.insert_resource(Screen::Edit);
    app.world_mut().resource_mut::<library::Library>().open = Some(library::Opened::Campaign {
        file: "demo".into(),
        id: scene_id,
    });
    app.world_mut()
        .resource_mut::<Table>()
        .session
        .apply(None, Command::SceneAudio);
    app.update();
    assert!(
        app.world()
            .resource::<library::Library>()
            .audio_captures_input()
    );

    let layers = app
        .world()
        .get::<bevy::camera::visibility::RenderLayers>(camera)
        .unwrap();
    assert!(layers.intersects(&bevy::camera::visibility::RenderLayers::layer(0)));
    assert!(
        layers.intersects(&bevy::camera::visibility::RenderLayers::layer(
            library::SCREEN_LAYER
        ))
    );
    let body = super::campaign_panel::layout(1280.0, 720.0, true, false).content;
    let audio =
        |app: &mut App, fraction: f32, y: f32| click(app, body.x + fraction * body.w, body.y + y);
    let footer = body.h - 52.0;
    audio(&mut app, 0.5, footer); // Assign recording
    press(&mut app, window, KeyCode::KeyB, "bell");
    audio(&mut app, 0.5, 224.0); // Search result
    audio(&mut app, 0.75, footer); // Assign
    audio(&mut app, 0.625, footer); // Edit
    press(&mut app, window, KeyCode::KeyT, " Toll");
    audio(&mut app, 0.5, 274.0); // Loop
    audio(&mut app, 0.5, footer); // Save
    audio(&mut app, 0.833, 188.0); // Start selected

    let dir = &app.world().resource::<library::Library>().campaigns_dir;
    let (loaded, errors) = load_campaigns(dir);
    assert!(errors.is_empty(), "{errors:?}");
    let audio = loaded[0].1.audio().scene(scene_id).unwrap();
    let (&button, assignment) = audio.sounds(AudioGroup::Music).first_key_value().unwrap();
    assert_eq!(assignment.track, track);
    assert_eq!(assignment.label, "Bell Toll");
    assert!(AudioGroup::Music.repeats(assignment));
    assert_eq!(
        audio.transition(AudioGroup::Music),
        AudioTransition::Start(button)
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn campaign_handout_clicks_present_only_public_content_and_restore_the_battle() {
    use bevy::camera::visibility::RenderLayers;
    use table_core::campaign::Campaign;
    use table_core::handouts::{HandoutKind, PanelLayout};
    use table_core::registry::TileRect;
    use table_core::store::load_campaigns;

    let (mut app, gm) = editor();
    let directory = tempfile::tempdir().unwrap();
    let png = directory.path().join("City map.png");
    let jpeg = directory.path().join("The culprit.jpg");
    let broken = directory.path().join("Broken.png");
    for (path, format) in [
        (&png, image::ImageFormat::Png),
        (&jpeg, image::ImageFormat::Jpeg),
    ] {
        image::save_buffer_with_format(
            path,
            &[75; 8 * 4 * 3],
            8,
            4,
            image::ColorType::Rgb8,
            format,
        )
        .unwrap();
    }
    std::fs::write(&broken, b"invalid image").unwrap();
    let mut lib = library::Library::new(directory.path());
    let mut campaign = Campaign::new("City");
    let scene_id = campaign.add_scene_copy(&demo_tavern(), None);
    lib.campaign = Some("city".into());
    lib.campaigns.push(("city".into(), campaign));
    let camera = app.world_mut().spawn((Camera2d, Transform::IDENTITY)).id();
    let tv = app.world_mut().spawn(Window::default()).id();
    let cover = app
        .world_mut()
        .spawn((library::TableCover, Visibility::Inherited))
        .id();
    {
        let mut table = app.world_mut().resource_mut::<Table>();
        table.window = tv;
        table.camera = camera;
    }
    app.insert_resource(lib)
        .insert_resource(Screen::Campaign)
        .init_resource::<Time>()
        .init_resource::<super::image_board::Presentation>()
        .init_resource::<super::image_board::SharedPictures>()
        .add_systems(
            Update,
            (
                library::autosave.run_if(resource_equals(Screen::Edit)),
                super::handouts::menu_picture,
                super::image_board::handle_input,
                super::image_board::draw,
                library::show_curtain,
            )
                .chain()
                .after(input::place_on_click),
        );
    app.add_systems(
        Update,
        super::campaign_panel::input.before(library::screen_input),
    );
    app.update();

    let click = |app: &mut App, x, y| {
        app.world_mut()
            .get_mut::<Window>(gm)
            .unwrap()
            .set_cursor_position(Some(Vec2::new(x, y)));
        click_map(app);
    };
    let click_rect =
        |app: &mut App, rect: TileRect| click(app, rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);
    let button = super::campaign_panel::layout(1280.0, 720.0, false, false).tabs[1];
    click_rect(&mut app, button);
    {
        let mut library = app.world_mut().resource_mut::<library::Library>();
        let snapshot = library.campaigns[0].1.clone();
        library
            .handouts
            .panel
            .as_mut()
            .unwrap()
            .accept_files(snapshot, &[png.clone(), broken, jpeg.clone()]);
    }
    // A tab click while files are being published keeps their receiver alive.
    click_rect(
        &mut app,
        super::campaign_panel::layout(1280.0, 720.0, false, false).tabs[2],
    );
    assert!(
        app.world()
            .resource::<library::Library>()
            .handouts
            .panel
            .is_some()
    );
    std::fs::remove_file(&png).unwrap();
    std::fs::remove_file(&jpeg).unwrap();
    let dir = app
        .world()
        .resource::<library::Library>()
        .campaigns_dir
        .clone();
    let (files, errors) = load_campaigns(&dir);
    assert!(errors.is_empty());
    let imported = files[0].1.handouts();
    assert_eq!(imported.search("", None).count(), 2);
    let map = imported.search("City", None).next().unwrap().id();
    let portrait = imported.search("culprit", None).next().unwrap().id();

    let dock = super::campaign_panel::layout(1280.0, 720.0, false, true);
    let side = PanelLayout::within(table_core::registry::TileRect {
        x: dock.bounds.x,
        w: dock.bounds.w,
        ..dock.content
    });
    let private = dock.preview;
    let menu_image = |app: &mut App| {
        let world = app.world_mut();
        world
            .query_filtered::<&Sprite, With<super::handouts::MenuPicture>>()
            .iter(world)
            .find(|sprite| sprite.image != Handle::default())
            .map(|sprite| sprite.image.clone())
    };
    click_rect(&mut app, side.row(0));
    assert!(menu_image(&mut app).is_none());
    click_rect(&mut app, private.show);
    let presented = menu_image(&mut app).unwrap();
    click_rect(&mut app, side.row(1));
    click_rect(&mut app, private.close);
    assert_eq!(menu_image(&mut app), Some(presented));

    {
        let mut lib = app.world_mut().resource_mut::<library::Library>();
        let campaign = &mut lib.campaigns[0].1;
        assert!(
            campaign
                .handouts_mut()
                .edit(map, "City Map", HandoutKind::Map, "Secret gate")
        );
        assert!(campaign.handouts_mut().edit(
            portrait,
            "The culprit",
            HandoutKind::Portrait,
            "The miller"
        ));
        let spare = campaign.handouts().card(portrait).unwrap().image().clone();
        for index in 0..12 {
            assert!(
                campaign
                    .handouts_mut()
                    .add(format!("Letter {index}"), HandoutKind::Note, spare.clone())
                    .is_some()
            );
        }
    }
    press(&mut app, gm, KeyCode::Escape, "");
    app.insert_resource(Screen::Edit);
    app.world_mut().resource_mut::<library::Library>().open = Some(library::Opened::Campaign {
        file: "city".into(),
        id: scene_id,
    });
    let (battle, player_view) = {
        let mut table = app.world_mut().resource_mut::<Table>();
        table.session.scene.add_floor_above("Gallery").unwrap();
        table.session.apply(None, Command::TurnClockwise);
        table.session.apply(None, Command::ToggleCurtain);
        table.session.apply(None, Command::PrepareHandouts);
        (table.session.scene.clone(), table.session.viewport)
    };
    app.update();
    let dock = super::campaign_panel::layout(1280.0, 720.0, true, false);
    let layout = PanelLayout::within(dock.content);
    click(&mut app, layout.panel.x + 70.0, layout.panel.y + 108.0); // From campaign
    click_rect(&mut app, layout.row(0)); // Attach city map
    click(&mut app, layout.panel.x + 70.0, layout.panel.y + 108.0); // Scene selection
    click_rect(&mut app, layout.row(0)); // Prepare its frame

    let tv_contents = |app: &mut App| {
        let world = app.world_mut();
        let mut query = world.query_filtered::<(&RenderLayers, Option<&Text2d>, Option<&Sprite>), With<super::image_board::BoardPart>>();
        let tv = RenderLayers::layer(super::TABLE_LAYER);
        query
            .iter(world)
            .filter(|(layer, _, _)| layer.intersects(&tv))
            .fold((0, Vec::new()), |(count, mut labels), (_, text, sprite)| {
                labels.extend(text.map(|text| text.0.clone()));
                labels.sort_unstable();
                (
                    count
                        + usize::from(
                            sprite.is_some_and(|sprite| sprite.image != Handle::default()),
                        ),
                    labels,
                )
            })
    };
    assert_eq!(tv_contents(&mut app), (0, vec![]));

    let click_board_button = |app: &mut App, label: &str| {
        let world = app.world_mut();
        let mut buttons =
            world.query_filtered::<(&Text2d, &Transform), With<super::image_board::BoardPart>>();
        let (_, pos) = buttons
            .iter(world)
            .find(|(text, _)| text.0 == label)
            .unwrap();
        let pos = pos.translation;
        click(app, 640.0 + pos.x, 360.0 - pos.y);
    };
    click(&mut app, 600.0, 350.0);
    click_board_button(
        &mut app,
        crate::tr!("Сохранить начальный кадр", "Save initial frame"),
    );
    click_board_button(
        &mut app,
        crate::tr!("К материалам сцены", "Back to scene handouts"),
    );
    press(&mut app, gm, KeyCode::Escape, "");
    app.world_mut()
        .resource_mut::<Table>()
        .session
        .apply(None, Command::CampaignHandouts);
    app.update();
    let private = super::campaign_panel::layout(1280.0, 720.0, true, true).preview;
    click_rect(&mut app, layout.row(0));
    assert!(
        app.world()
            .resource::<Table>()
            .session
            .active_handout()
            .is_none()
    );
    click_rect(&mut app, private.show);
    assert_eq!(
        app.world().resource::<Table>().session.active_handout(),
        Some(map)
    );
    assert_eq!(
        app.world().get::<Visibility>(cover),
        Some(&Visibility::Hidden)
    );
    assert_eq!(tv_contents(&mut app), (2, vec!["1".into()]));

    click_board_button(&mut app, crate::tr!("Группа здесь", "Party is here"));
    click(&mut app, 540.0, 360.0);
    click(&mut app, 730.0, 360.0);
    assert_eq!(tv_contents(&mut app), (3, vec!["1".into(), "●".into()]));

    click_board_button(
        &mut app,
        crate::tr!("Материалы кампании", "Campaign handouts"),
    );
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 0.0,
        y: -1.0,
        window: gm,
        phase: TouchPhase::Moved,
    });
    app.update();
    assert_eq!(
        app.world().resource::<Table>().session.active_handout(),
        Some(map)
    );
    assert_eq!(tv_contents(&mut app), (3, vec!["1".into(), "●".into()]));
    press(&mut app, gm, KeyCode::KeyC, "Culprit");
    assert_eq!(tv_contents(&mut app), (3, vec!["1".into(), "●".into()]));
    click_rect(&mut app, layout.row(0));
    click_rect(&mut app, private.close);
    assert_eq!(
        app.world().resource::<Table>().session.active_handout(),
        Some(map)
    );
    click_rect(&mut app, layout.row(0));
    click_rect(&mut app, private.show);
    assert_eq!(
        app.world().resource::<Table>().session.active_handout(),
        Some(portrait)
    );
    assert_eq!(tv_contents(&mut app), (1, vec![]));

    click_board_button(
        &mut app,
        crate::tr!("Материалы кампании", "Campaign handouts"),
    );
    click_rect(&mut app, layout.row(0));
    click_rect(&mut app, private.show);
    assert_eq!(tv_contents(&mut app), (3, vec!["1".into(), "●".into()]));
    click_board_button(&mut app, crate::tr!("Вернуться к карте", "Return to map"));
    assert_eq!(tv_contents(&mut app), (0, vec![]));
    let session = &app.world().resource::<Table>().session;
    assert_eq!(session.scene, battle);
    assert_eq!(session.viewport, player_view);
    assert!(!session.curtain.is_closed());

    press(&mut app, gm, KeyCode::Space, " ");
    app.world_mut()
        .resource_mut::<Table>()
        .session
        .apply(None, Command::CampaignHandouts);
    app.update();
    click_rect(&mut app, layout.row(0));
    click_rect(&mut app, private.show);
    assert_eq!(
        app.world().get::<Visibility>(cover),
        Some(&Visibility::Inherited)
    );
    assert_eq!(tv_contents(&mut app), (0, vec![]));
    press(&mut app, gm, KeyCode::Escape, "");
    let session = &app.world().resource::<Table>().session;
    assert_eq!(session.scene, battle);
    assert_eq!(session.viewport, player_view);
    assert!(session.curtain.is_closed());

    let (files, errors) = load_campaigns(&dir);
    assert!(errors.is_empty());
    assert_eq!(
        files[0]
            .1
            .handouts()
            .picture(scene_id, map)
            .unwrap()
            .party
            .unwrap()[0],
        4
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn evening_in_a_migrated_campaign() {
    use table_core::audio::{
        AudioGroup, AudioTransition, PlaybackChannel, SceneSound, import_audio,
    };
    use table_core::handouts::{HandoutKind, PanelLayout as HandoutLayout};
    use table_core::image_board::ImageBoard;
    use table_core::registry::TileRect;

    let (mut app, gm) = editor();
    let directory = tempfile::tempdir().unwrap();
    let recordings = ["Minstrel", "Rain", "Mug", "Brawl"].map(|name| {
        let path = directory.path().join(format!("{name}.wav"));
        std::fs::write(
            &path,
            b"RIFF\x26\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x02\0\0\0\x01\0",
        )
        .unwrap();
        path
    });
    let mut library = library::Library::new(directory.path());
    std::fs::create_dir_all(&library.campaigns_dir).unwrap();
    std::fs::write(
        library.campaigns_dir.join("city.ron"),
        include_bytes!("../../../table-core/tests/fixtures/campaign_v11_stairs.ron"),
    )
    .unwrap();
    library.reload();
    let (_, mut campaign) = library.campaigns.pop().unwrap();
    let tavern = campaign.current().unwrap();
    assert_eq!(campaign.scene(tavern).unwrap().name, "Tavern");
    let grid = GridSize::new(10, 8).unwrap();
    let street = campaign.add_scene_copy(&Scene::new("Street", grid, ThemeId(0)), None);
    campaign.open_scene(street);
    assert!(campaign.add_today(tavern));
    assert!(campaign.add_today(street));
    let tracks = import_audio(&library.campaigns_dir, "city", &mut campaign, &recordings)
        .unwrap()
        .added;
    let mut assign = |scene, group, index| {
        let sound = SceneSound::new(campaign.audio().track(tracks[index]).unwrap());
        campaign.set_sound(scene, group, sound).unwrap()
    };
    let music = assign(tavern, AudioGroup::Music, 0);
    let rain = assign(tavern, AudioGroup::Ambience, 1);
    let street_rain = assign(street, AudioGroup::Ambience, 1);
    assign(tavern, AudioGroup::Effects, 2);
    assign(tavern, AudioGroup::Music, 3);
    for (scene, group, rule) in [
        (tavern, AudioGroup::Music, AudioTransition::Start(music)),
        (tavern, AudioGroup::Ambience, AudioTransition::Start(rain)),
        (street, AudioGroup::Music, AudioTransition::FadeOut),
        (
            street,
            AudioGroup::Ambience,
            AudioTransition::Start(street_rain),
        ),
    ] {
        assert!(campaign.set_audio_transition(scene, group, rule));
    }
    let letter = directory.path().join("city-map.png");
    image::save_buffer(&letter, &[210; 2 * 2 * 3], 2, 2, image::ColorType::Rgb8).unwrap();
    let letter = campaign
        .handouts_mut()
        .add(
            "City map",
            HandoutKind::Map,
            ImageBoard::new(std::fs::read(letter).unwrap(), [2, 2]).unwrap(),
        )
        .unwrap();
    library.campaign = Some("city".into());
    library.campaigns.push(("city".into(), campaign));
    app.insert_resource(library)
        .insert_resource(Screen::Campaign)
        .init_resource::<Time>()
        .init_resource::<super::image_board::Presentation>()
        .init_resource::<super::image_board::SharedPictures>()
        .add_systems(
            Update,
            super::campaign_panel::input.before(library::screen_input),
        )
        .add_systems(
            Update,
            (
                library::autosave.run_if(resource_equals(Screen::Edit)),
                super::image_board::handle_input,
            )
                .chain()
                .after(input::place_on_click),
        );
    app.update();

    let click = |app: &mut App, x, y| {
        app.world_mut()
            .get_mut::<Window>(gm)
            .unwrap()
            .set_cursor_position(Some(Vec2::new(x, y)));
        click_map(app);
    };
    let click_rect =
        |app: &mut App, rect: TileRect| click(app, rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
    let layout = super::campaign_panel::layout(1280.0, 720.0, false, false);
    let preview = super::campaign_panel::layout(1280.0, 720.0, false, true).preview;
    let current = |app: &App, channel| {
        app.world()
            .resource::<library::Library>()
            .live_audio
            .current(channel)
            .cloned()
    };
    let music = PlaybackChannel::Music;
    let ambience = PlaybackChannel::Ambience;
    click_rect(&mut app, layout.row(1).0);
    assert!(current(&app, music).is_none());
    assert!(current(&app, ambience).is_none());
    click_rect(&mut app, preview.show);
    assert_eq!(current(&app, music).unwrap().track, tracks[0]);
    let rain = current(&app, ambience).unwrap().id;
    let layout = super::campaign_panel::layout(1280.0, 720.0, true, false);
    let preview = super::campaign_panel::layout(1280.0, 720.0, true, true).preview;
    click_rect(&mut app, layout.audio);
    let body = layout.content;
    let audio = |app: &mut App, x: f32, y: f32| click(app, body.x + x, body.y + y);
    audio(&mut app, body.w / 2.0, 268.0); // Brawl
    audio(&mut app, body.w - 156.0, 114.0); // Lower ambience volume
    audio(&mut app, body.w * 0.83, 190.0); // Effects tab
    audio(&mut app, body.w / 2.0, 232.0); // Mug
    let effects = app
        .world_mut()
        .resource_mut::<library::Library>()
        .live_audio
        .take_effects();
    assert_eq!(effects.len(), 1);
    assert_eq!(effects[0].track, tracks[2]);
    let playing_music = current(&app, music).unwrap();
    assert_eq!(playing_music.track, tracks[3]);
    press(&mut app, gm, KeyCode::Escape, "");

    app.world_mut()
        .resource_mut::<Table>()
        .session
        .apply(None, Command::CampaignHandouts);
    app.update();
    click_rect(&mut app, HandoutLayout::within(layout.content).row(0));
    click_rect(&mut app, preview.show);
    assert_eq!(
        app.world().resource::<Table>().session.active_handout(),
        Some(letter)
    );
    assert_eq!(current(&app, music), Some(playing_music.clone()));
    press(&mut app, gm, KeyCode::Escape, "");
    assert!(
        app.world()
            .resource::<Table>()
            .session
            .active_handout()
            .is_none()
    );

    evening_on_the_stairs(&mut app);
    click_rect(&mut app, layout.audio);
    audio(&mut app, body.w * 0.75, 156.0); // Silence
    press(&mut app, gm, KeyCode::Escape, "");
    click_rect(&mut app, layout.tab);
    click_rect(&mut app, layout.row(2).0);
    assert_eq!(
        app.world()
            .resource::<library::Library>()
            .scene_panel
            .selection
            .selected(),
        Some(street)
    );
    assert_eq!(current(&app, music), Some(playing_music));
    assert_eq!(current(&app, ambience).unwrap().id, rain);
    let preview = layout.preview;
    click_rect(&mut app, preview.show);
    assert_eq!(
        app.world().resource::<Table>().session.scene.name,
        "Street",
        "{:?}",
        app.world().resource::<library::Library>().scene_panel.error
    );
    assert!(current(&app, music).is_none());
    let continuing_rain = current(&app, ambience).unwrap();
    assert_eq!(continuing_rain.id, rain);
    assert_eq!(continuing_rain.volume, 90);
    assert!(
        app.world()
            .resource::<library::Library>()
            .live_audio
            .silent()
    );

    click_rect(&mut app, layout.audio);
    audio(&mut app, body.w * 0.75, 156.0); // Restore sound
    app.world_mut()
        .get_mut::<Window>(gm)
        .unwrap()
        .resolution
        .set(420.0, 448.0);
    // Page through the short dock to the requested audio control.
    let compact_click = |app: &mut App, x: f32, y: f32| {
        for _ in 0..20 {
            let dock = app
                .world()
                .resource::<library::Library>()
                .scene_panel
                .layout(420.0, 448.0, true, false);
            let middle = dock.content.y + y;
            if middle - 16.0 >= dock.body.y && middle + 16.0 <= dock.body.y + dock.body.h {
                click(app, dock.content.x + x, middle);
                return;
            }
            let scroll = if middle < dock.body.y + 16.0 {
                assert!(dock.page > 0);
                dock.page_up
            } else {
                assert!(dock.page < dock.last_page);
                dock.page_down
            };
            click_rect(app, scroll);
        }
        panic!("compact audio control at {x}, {y} was unreachable");
    };
    let compact = super::campaign_panel::layout(420.0, 448.0, true, false);
    let width = compact.content.w;
    compact_click(&mut app, width * 0.25, 156.0); // Open the library
    compact_click(&mut app, width * 0.5, 224.0); // Select the first recording
    compact_click(&mut app, width * 0.2, compact.content.h - 88.0); // Play as music on the table
    assert_eq!(current(&app, music).unwrap().track, tracks[0]);
    assert_eq!(current(&app, ambience).unwrap().id, rain);
    assert!(
        !app.world()
            .resource::<library::Library>()
            .live_audio
            .silent()
    );

    let mut restarted = library::Library::new(directory.path());
    restarted.reload();
    assert_eq!(restarted.campaigns.len(), 1);
    assert!(restarted.live_audio.current(music).is_none());
    assert!(restarted.live_audio.current(ambience).is_none());
    let saved = restarted.campaigns[0].1.scene(tavern).unwrap();
    assert_eq!(saved.stairs()[0].positions[0].feet, 5);
    evening_generated_scene(&mut app, gm);
}

fn evening_on_the_stairs(app: &mut App) {
    use table_core::light::{LightLevel, LightSource};
    use table_core::spells::{Area, Point, light_on_floor};
    let session = &mut app.world_mut().resource_mut::<Table>().session;
    let pos = CellPos::new(0, 0);
    assert_eq!(session.scene.name, "Tavern");
    assert!(session.stop_on_stair(pos, "Lyra", 5));
    assert_eq!(session.scene.stairs()[0].positions[0].name, "Lyra");
    session.scene.ambient = LightLevel::Dark;
    session.select_floor(1);
    session.scene.ambient = LightLevel::Dark;
    assert_eq!(session.scene.floor_positions()[0].label, "Mira");
    assert_eq!(
        light_on_floor(&session.scene.at_floor(0), |_| vec![]).get(pos),
        LightLevel::Dark
    );
    session.scene.add_light(LightSource::torch(pos)).unwrap();
    assert_eq!(
        light_on_floor(&session.scene.at_floor(0), |_| vec![]).get(pos),
        LightLevel::Dim
    );
    session.apply(None, Command::ArmSpell(4));
    let armed = session.armed_spell.unwrap();
    session.select_floor(0);
    assert!(session.cast_spell(
        Area {
            shape: armed.shape,
            reach: armed.reach,
            origin: Point::center(pos),
            angle: 0.0,
        },
        1.0,
    ));
    assert!(session.spells[0].cells.contains(&pos));
    assert_eq!(session.table_floor(), 0);
}

fn evening_generated_scene(app: &mut App, gm: Entity) {
    use super::generator::{Action, Layout};
    use bevy::ecs::system::RunSystemOnce;
    use table_core::screens::{RegistryButton, RegistryMode, header_buttons};
    for _ in 0..2 {
        if app
            .world()
            .resource::<library::Library>()
            .audio_panel
            .is_some()
        {
            press(app, gm, KeyCode::Escape, "");
        }
    }
    assert!(
        app.world()
            .resource::<library::Library>()
            .audio_panel
            .is_none()
    );
    app.world_mut().run_system_once(load_pack).unwrap();
    app.world_mut()
        .get_mut::<Window>(gm)
        .unwrap()
        .resolution
        .set(1280.0, 800.0);
    app.insert_resource(Screen::Registry);
    app.update();
    let open = header_buttons(1280.0, RegistryMode::Browse, 0)
        .into_iter()
        .find(|(button, _, _)| *button == RegistryButton::Generate)
        .unwrap()
        .2;
    click_rect(app, gm, open);
    for action in [Action::Preview, Action::Create] {
        let generator = app
            .world()
            .resource::<library::Library>()
            .generator
            .as_ref()
            .unwrap();
        let rect = Layout::new(1280.0, 800.0, generator)
            .items
            .into_iter()
            .find(|(a, _)| *a == action)
            .unwrap()
            .1;
        click_rect(app, gm, rect);
    }
    assert_eq!(*app.world().resource::<Screen>(), Screen::Edit);
    let lib = app.world().resource::<library::Library>();
    let saved = table_core::store::load_registry(&lib.dir).0;
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].1, app.world().resource::<Table>().session.scene);
}

#[test]
fn stair_menu_and_route_hover_keep_the_hall_on_the_player_table() {
    use table_core::screens::FloorAction;
    let (mut app, window) = editor();
    app.init_resource::<Time>()
        .init_resource::<super::gm_bar::GmBar>()
        .add_systems(Update, library::autosave.before(library::screen_input))
        .add_systems(
            Update,
            super::gm_bar::handle_bar
                .after(gm_menu::handle_menu)
                .run_if(in_edit),
        );
    let mut scene = Scene::new("Hall", GridSize::new(12, 10).unwrap(), ThemeId(0));
    scene.add_floor_above("Gallery").unwrap();
    let pos = |x| CellPos::new(x, 4);
    for x in 4..=6 {
        scene
            .set_cell(
                pos(x),
                Cell {
                    kind: CellKind::Floor,
                    ..Cell::default()
                },
            )
            .unwrap();
    }
    scene.select_floor(0);
    let session = &mut app.world_mut().resource_mut::<Table>().session;
    session.open_scene(scene, session.viewport);
    let switch = |app: &mut App, action| {
        floor_button(app, window, action);
        app.update();
    };
    stair_click(&mut app, window, pos(4), Command::LinkStair(pos(4), true));
    assert_eq!(
        app.world().resource::<Table>().session.scene.stairs().len(),
        1
    );
    app.world_mut()
        .resource_mut::<Table>()
        .session
        .apply(None, Command::SetMode(Mode::Route));
    let hover = |app: &mut App, x: u16| {
        let world = app.world_mut();
        let w = world.get::<Window>(window).unwrap();
        let (side, left, top) = super::gm_map_view(w, world.resource::<GmView>())
            .fit(world.resource::<Table>().session.scene.grid());
        world
            .get_mut::<Window>(window)
            .unwrap()
            .set_cursor_position(Some(Vec2::new(
                left + (f32::from(x) + 0.5) * side,
                top + 4.5 * side,
            )));
        app.update();
    };
    hover(&mut app, 0);
    click_map(&mut app);
    switch(&mut app, FloorAction::Above);
    hover(&mut app, 6);
    let gm = &app.world().resource::<Table>().session;
    assert_eq!(gm.measured_points().last().unwrap().1.feet, 60);
    assert_eq!(gm.route_feet(), 0);
    let info = gm_menu::menu_info(app.world().resource::<Table>(), None);
    let cursor = table_core::cursor::cursor_look(&gm.scene, &info, Some(pos(6)), false, None, None);
    assert_eq!(cursor.tag, "Маршрут · 60 фт");
    assert_eq!(gm.table_floor(), 0);
    click_map(&mut app);
    assert_eq!(app.world().resource::<Table>().session.route_feet(), 60);

    stop_and_resume_from_scale(&mut app, window, pos(4));
    hover(&mut app, 4);
    let gm = &app.world().resource::<Table>().session;
    assert_eq!(gm.measured_points().last().unwrap().1.feet, 20);
    assert_eq!(gm.scene.stairs()[0].positions[0].feet, 10);
}

#[test]
fn confirmed_stair_stop_autosaves_without_another_input() {
    use table_core::files::scene_from_ron;
    use table_core::store::{save_scene, scene_path};
    let (mut editor, _) = editor();
    let mut app = App::new();
    app.insert_resource(editor.world_mut().remove_resource::<Table>().unwrap())
        .insert_resource(Screen::Edit);
    let root = tempfile::tempdir().unwrap();
    let mut lib = library::Library::new(root.path());
    let scene = scene_from_ron(include_str!(
        "../../../table-core/tests/fixtures/scene_v9_stairs.ron"
    ))
    .unwrap();
    let cell = CellPos::new(0, 0);
    let gm = &mut app.world_mut().resource_mut::<Table>().session;
    gm.open_scene(scene, gm.viewport);
    assert!(gm.stop_on_stair(cell, "Lyra", 10));
    save_scene(&lib.dir, "hall", &gm.scene).unwrap();
    let path = scene_path(&lib.dir, "hall");
    lib.open = Some(library::Opened::Registry("hall".into()));
    lib.saved_copy = Some(gm.scene.clone());
    app.insert_resource(lib)
        .init_resource::<Time>()
        .add_systems(Update, library::autosave);
    app.update();
    let gm = &mut app.world_mut().resource_mut::<Table>().session;
    gm.apply(None, Command::ResumeStair(cell, 0));
    gm.apply(None, Command::StopOnStair(cell, 5));
    assert_eq!(gm.scene.stairs()[0].positions[0].feet, 5);
    app.update();
    assert!(
        app.world()
            .resource::<library::Library>()
            .autosave
            .pending()
    );
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_secs(3));
    app.update();
    assert_eq!(app.world().resource::<Table>().session.save_note, None);
    assert!(
        !app.world()
            .resource::<library::Library>()
            .autosave
            .pending()
    );
    let saved = scene_from_ron(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(saved.stairs()[0].positions[0].feet, 5);
}

fn stair_click(
    app: &mut App,
    window: Entity,
    cell: CellPos,
    command: Command,
) -> table_core::menu::MenuLayout {
    use table_core::cell_menu::stair_menu;
    use table_core::menu::{MenuLayout, ROW_HEIGHT};
    let first = click_cell_menu(app, window, cell, Command::StairMenu(cell));
    let entries = stair_menu(&app.world().resource::<Table>().session, cell, None);
    let row = entries
        .iter()
        .position(|e| e.command == Some(command))
        .unwrap_or_else(|| panic!("missing stair action {command:?} at {cell:?}: {entries:?}"));
    let layout = MenuLayout::place(first.left, first.top, entries.len(), 1280.0, 720.0);
    let (x, y) = layout.row_corner(row);
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(x + 12.0, y + ROW_HEIGHT / 2.0)));
    click_map(app);
    layout
}
fn scale_click(
    app: &mut App,
    window: Entity,
    cell: CellPos,
    parent: table_core::menu::MenuLayout,
    feet: u64,
    command: Command,
) -> table_core::menu::MenuLayout {
    use table_core::menu::{MenuLayout, ROW_HEIGHT};
    let rows =
        table_core::cell_menu::stair_scale(&app.world().resource::<Table>().session, cell, feet);
    let row = rows
        .iter()
        .position(|entry| entry.command == Some(command))
        .unwrap();
    let layout = MenuLayout::place(parent.left, parent.top, rows.len(), 1280.0, 720.0);
    let (x, y) = layout.row_corner(row);
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(x + 12.0, y + ROW_HEIGHT / 2.0)));
    click_map(app);
    layout
}

fn stop_and_resume_from_scale(app: &mut App, window: Entity, cell: CellPos) {
    let menu = stair_click(app, window, cell, Command::StairScale(cell, 0));
    let menu = scale_click(app, window, cell, menu, 0, Command::StairScale(cell, 5));
    let menu = scale_click(app, window, cell, menu, 5, Command::StairScale(cell, 10));
    scale_click(app, window, cell, menu, 10, Command::StopOnStair(cell, 10));
    assert!(matches!(
        app.world().resource::<library::Library>().dialog,
        Some(library::Dialog::StairPosition { .. })
    ));
    press(app, window, KeyCode::KeyL, "Лира");
    press(app, window, KeyCode::Enter, "");
    app.update();
    assert_eq!(
        app.world().resource::<Table>().session.scene.stairs()[0].positions[0].feet,
        10
    );
    let menu = stair_click(app, window, cell, Command::StairScale(cell, 0));
    scale_click(app, window, cell, menu, 0, Command::ResumeStair(cell, 0));
}

#[test]
fn hovering_retry_keeps_home_keyboard_navigation() {
    use table_core::screens::{StartItem, update_retry};

    for (select, activate, item, destination) in [
        (
            KeyCode::Tab,
            KeyCode::Enter,
            StartItem::Editor,
            Screen::Registry,
        ),
        (
            KeyCode::ArrowUp,
            KeyCode::Space,
            StartItem::Session,
            Screen::Campaigns,
        ),
        (
            KeyCode::ArrowDown,
            KeyCode::Enter,
            StartItem::Editor,
            Screen::Registry,
        ),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let mut app = App::new();
        let mut window = Window {
            resolution: (1280, 720).into(),
            ..default()
        };
        let retry = update_retry(window.width(), window.height());
        window.set_cursor_position(Some(Vec2::new(retry.x + 1.0, retry.y + 1.0)));
        app.world_mut().spawn((window, PrimaryWindow));
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<super::settings::Settings>()
            .init_resource::<crate::updater::Updater>()
            .insert_resource(Screen::Start)
            .insert_resource(library::Library::new(directory.path()))
            .add_systems(Update, library::start_input);
        app.world_mut()
            .resource_mut::<crate::updater::Updater>()
            .failed = true;
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(select);
        app.update();
        assert_eq!(
            app.world().resource::<library::Library>().hover,
            Some(library::Hover::Start(item))
        );
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(activate);
        app.update();
        assert_eq!(*app.world().resource::<Screen>(), destination);
        assert!(app.world().resource::<crate::updater::Updater>().failed);
    }
}

#[test]
fn update_worker_starts_only_after_the_first_ready_menu() {
    let mut app = App::new();
    app.init_resource::<crate::updater::Updater>()
        .add_plugins(super::background_updates);
    app.update();
    assert_eq!(
        app.world()
            .resource::<crate::updater::Updater>()
            .status
            .label,
        ""
    );
    app.insert_resource(super::startup::Ready);
    app.update();
    // Even a worker that finished instantly cannot install before this frame renders.
    assert_ne!(
        app.world()
            .resource::<crate::updater::Updater>()
            .status
            .label,
        ""
    );
}

#[test]
fn minimap_reuses_pixels_for_ambient_light_and_fog() {
    let (mut app, _) = editor();
    app.add_systems(Update, panel::redraw_panel);
    app.update();
    let id = app
        .world()
        .resource::<Assets<Image>>()
        .iter()
        .find(|(_, i)| i.texture_descriptor.label == Some("dnd_scene_preview"))
        .map(|(id, _)| id)
        .unwrap();
    app.world_mut()
        .resource_mut::<Assets<Image>>()
        .get_mut(id)
        .unwrap()
        .texture_descriptor
        .label = Some("cached minimap");
    for command in [Command::NextLight, Command::RevealAll, Command::HideAll] {
        app.world_mut()
            .resource_mut::<Table>()
            .session
            .apply(None, command);
        app.update();
        assert_eq!(
            app.world()
                .resource::<Assets<Image>>()
                .get(id)
                .unwrap()
                .texture_descriptor
                .label,
            Some("cached minimap"),
            "{command:?} rebuilt the minimap"
        );
    }
    let pos = CellPos::new(1, 1);
    let mut table = app.world_mut().resource_mut::<Table>();
    let mut cell = table.session.scene.cell(pos).unwrap();
    cell.look = cell.look.wrapping_add(1);
    table.session.scene.set_cell(pos, cell).unwrap();
    app.update();
    assert_ne!(
        app.world()
            .resource::<Assets<Image>>()
            .get(id)
            .unwrap()
            .texture_descriptor
            .label,
        Some("cached minimap")
    );
}

// The Windows UI uses the installed Segoe UI face for persistent labels.
#[cfg(windows)]
#[test]
fn editor_redraws_reuse_the_system_font_behind_live_labels() {
    use bevy::text::FontCx;

    let mut app = App::new();
    app.init_resource::<FontCx>()
        .add_plugins(super::TablePlugin);
    let mut cx = app.world_mut().resource_mut::<FontCx>();
    let family = cx.collection.family_by_name("Segoe UI").unwrap();
    let source = family.default_font().unwrap().source();
    let live_label = cx.source_cache.get(source).unwrap();
    cx.source_cache.prune(0, false);
    let redrawn_label = cx.source_cache.get(source).unwrap();
    assert_eq!(live_label.id(), redrawn_label.id());
}

#[test]
fn regular_editor_builds_only_on_release_and_discards_unfocused_drags() {
    use table_core::construction::WallShape;
    let (mut app, window) = editor();
    app.init_resource::<Time>().add_systems(
        Update,
        (
            super::begin_edit,
            super::editor::grow_map,
            super::editor::draw_scene,
            super::finish_edit,
        )
            .chain()
            .after(input::place_on_click),
    );
    let original = Scene::new("Hall", GridSize::new(18, 16).unwrap(), ThemeId(0));
    let mut table = app.world_mut().resource_mut::<Table>();
    super::open_scene(&mut table, original.clone());
    table.session.apply(None, Command::SetMode(Mode::WallRoom));
    table.session.set_wall_shape(WallShape::Circle);
    let view = super::gm_map_view(
        app.world().get::<Window>(window).unwrap(),
        app.world().resource::<GmView>(),
    );
    let (pitch, x, y) = view.fit(original.grid());
    let at = |col: f32| Vec2::new(x + pitch * (col + 0.5), y + pitch * 6.5);
    for focused in [false, true] {
        let mut w = app.world_mut().get_mut::<Window>(window).unwrap();
        w.focused = true;
        w.set_cursor_position(Some(at(2.0)));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .set_cursor_position(Some(at(6.0)));
        app.update();
        let s = &app.world().resource::<Table>().session;
        assert_eq!(s.scene, original);
        assert_eq!(s.construction_preview().unwrap().grid.cols(), 20);
        if !focused {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::ShiftLeft);
            app.world_mut()
                .get_mut::<Window>(window)
                .unwrap()
                .set_cursor_position(Some(at(10.0)));
            app.update();
            let s = &app.world().resource::<Table>().session;
            assert_eq!(s.wall_center(), Some((6, 6)));
            assert_eq!(s.construction_preview().unwrap().grid, original.grid());
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .release(KeyCode::ShiftLeft);
        }
        app.world_mut().get_mut::<Window>(window).unwrap().focused = focused;
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
        let s = &app.world().resource::<Table>().session;
        if focused {
            assert_eq!(s.scene.grid().cols(), 20);
            assert_eq!(
                s.scene.cell(CellPos::new(4, 6)).unwrap().kind,
                CellKind::Floor
            );
        } else {
            assert_eq!(s.scene, original);
        }
    }
}

#[test]
fn gate_mouse_release_places_both_leaves_once_and_escape_cancels() {
    let (mut app, window) = editor();
    app.init_resource::<Time>().add_systems(
        Update,
        (
            super::begin_edit,
            super::editor::grow_map,
            super::editor::draw_scene,
            super::finish_edit,
        )
            .chain()
            .after(input::place_on_click),
    );
    let mut original = Scene::new("Gate", GridSize::new(18, 16).unwrap(), ThemeId(0));
    for x in 1..12 {
        original
            .set_cell(
                CellPos::new(x, 6),
                Cell {
                    kind: CellKind::Wall,
                    ..Cell::default()
                },
            )
            .unwrap();
    }
    let mut table = app.world_mut().resource_mut::<Table>();
    super::open_scene(&mut table, original.clone());
    table.session.apply(None, Command::SetMode(Mode::Gate));
    let view = super::gm_map_view(
        app.world().get::<Window>(window).unwrap(),
        app.world().resource::<GmView>(),
    );
    let (pitch, x, y) = view.fit(original.grid());
    let mut w = app.world_mut().get_mut::<Window>(window).unwrap();
    w.focused = true;
    w.set_cursor_position(Some(Vec2::new(x + 5.5 * pitch, y + 6.5 * pitch)));
    for cancel in [true, false] {
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
        assert_eq!(app.world().resource::<Table>().session.scene, original);
        if cancel {
            let _ = app.world_mut().resource_mut::<Table>().session.escape();
        }
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
        let mut table = app.world_mut().resource_mut::<Table>();
        if !cancel {
            for col in [5, 6] {
                assert!(matches!(
                    table.session.scene.cell(CellPos::new(col, 6)).unwrap().kind,
                    CellKind::GateLeaf { .. }
                ));
            }
            table.session.apply(None, Command::Undo);
        }
        assert_eq!(table.session.scene, original);
    }
}

#[test]
fn terrain_point_events_keep_the_draft_private_until_the_closing_release() {
    use table_core::construction::{WallControl, WallShape};
    let (mut app, window) = editor();
    app.init_resource::<Time>().add_systems(
        Update,
        (
            super::begin_edit,
            super::editor::grow_map,
            super::editor::draw_scene,
            super::finish_edit,
        )
            .chain()
            .after(input::place_on_click),
    );
    let original = Scene::new("Ground", GridSize::new(18, 16).unwrap(), ThemeId(0));
    let mut table = app.world_mut().resource_mut::<Table>();
    super::open_scene(&mut table, original.clone());
    table
        .session
        .apply(None, Command::SetMode(Mode::TerrainBrush));
    table
        .session
        .wall_control(WallControl::Shape(WallShape::Points));
    let view = super::gm_map_view(
        app.world().get::<Window>(window).unwrap(),
        app.world().resource::<GmView>(),
    );
    let (pitch, x, y) = view.fit(original.grid());
    let click = |app: &mut App, col: f32, row: f32, button: MouseButton| {
        let mut w = app.world_mut().get_mut::<Window>(window).unwrap();
        w.focused = true;
        w.set_cursor_position(Some(Vec2::new(
            x + pitch * (col + 0.5),
            y + pitch * (row + 0.5),
        )));
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(button);
        app.update();
        assert_eq!(app.world().resource::<Table>().session.scene, original);
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.clear();
        mouse.release(button);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
        app.world().resource::<Table>().session.wall_points().len()
    };
    assert_eq!(click(&mut app, 2., 2., MouseButton::Left), 1);
    // The minimap covers this cell. Its click must neither add nor discard a point.
    assert_eq!(click(&mut app, 13., 2., MouseButton::Left), 1);
    let fold = super::panel::mini_layout(app.world().get::<Window>(window).unwrap(), false)
        .fold_button(false);
    click_xy(&mut app, window, fold.x + 2., fold.y + 2.);
    assert_eq!(click(&mut app, 13., 2., MouseButton::Left), 2);
    assert_eq!(click(&mut app, 13., 10., MouseButton::Left), 3);
    assert_eq!(click(&mut app, 13., 10., MouseButton::Right), 2);
    assert_eq!(click(&mut app, 2., 10., MouseButton::Left), 3);
    assert_eq!(click(&mut app, 2., 2., MouseButton::Left), 0);
    let s = &mut app.world_mut().resource_mut::<Table>().session;
    assert_eq!(
        s.scene.cell(CellPos::new(4, 4)).unwrap().kind,
        CellKind::Floor
    );
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, original);
}
