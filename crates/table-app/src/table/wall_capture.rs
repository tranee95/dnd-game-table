//! Deterministic debug screenshots using normal wall events and cameras.
//! No library scene is opened or saved.
use super::{GmView, Screen, Table, TableSet, gm_map_view, library, open_scene, startup};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::PrimaryWindow,
};
use table_core::{
    construction::WallShape,
    grid::GridSize,
    menu::Command,
    scene::{Scene, ThemeId},
    tools::Mode,
};

#[derive(Resource, Default)]
pub(super) struct Capture(pub Option<Vec2>);

pub(super) fn install(app: &mut App) {
    app.init_resource::<Capture>()
        .insert_resource(bevy::winit::WinitSettings::continuous())
        .configure_sets(Update, TableSet::Screens.run_if(|| false))
        .add_systems(
            Update,
            (gesture, library::show_screen)
                .chain()
                .after(TableSet::Input)
                .before(TableSet::Redraw)
                .run_if(resource_exists::<startup::Ready>.and_then(resource_exists::<Table>)),
        )
        .add_systems(
            Update,
            capture
                .after(TableSet::Redraw)
                .run_if(resource_exists::<startup::Ready>.and_then(resource_exists::<Table>)),
        );
}

fn begin(table: &mut Table, screen: &mut Screen, view: &mut GmView) {
    let Ok(grid) = GridSize::new(22, 13) else {
        return;
    };
    let mut scene = Scene::new("Геометрия", grid, ThemeId(0));
    scene.fog_mut().set_all(grid, true);
    scene.ambient = table_core::light::LightLevel::Bright;
    open_scene(table, scene);
    let s = &mut table.session;
    s.viewport.set_calibration(
        table_core::calibration::Calibration::default().smaller(),
        grid,
    );
    if s.curtain.is_closed() {
        s.curtain.toggle();
    }
    s.apply(None, Command::SetMode(Mode::WallRoom));
    s.set_wall_shape(WallShape::Circle);
    view.table_frame = false;
    *screen = Screen::Edit;
}

fn gesture(
    mut frame: Local<u32>,
    mut table: ResMut<Table>,
    mut view: ResMut<GmView>,
    mut screen: ResMut<Screen>,
    mut script: ResMut<Capture>,
    pack: Option<Res<crate::textures::Pack>>,
    window: Single<&Window, With<PrimaryWindow>>,
) {
    use table_core::construction::WallEvent;
    *frame += 1;
    if *frame == 1 {
        begin(&mut table, &mut screen, &mut view);
    }
    if *frame >= 940 {
        if *frame == 940 {
            begin(&mut table, &mut screen, &mut view);
            script.0 = None;
        }
        editor_details(*frame, &mut table.session, &mut script, &window, &view);
        return;
    }
    if *frame >= 456 {
        if matches!(*frame, 456 | 502 | 558 | 620 | 720 | 820 | 846) {
            begin(&mut table, &mut screen, &mut view);
            view.grid = false;
            script.0 = None;
        }
        if *frame >= 846 {
            paved_passage(*frame, &mut table, &mut script, &window);
        } else if *frame >= 620 {
            operations(*frame, &mut table, pack.as_deref());
        } else {
            areas(*frame, &mut table);
        }
        return;
    }
    if *frame >= 384 {
        if *frame == 384 {
            begin(&mut table, &mut screen, &mut view);
            script.0 = None;
        }
        roof_study(*frame, &mut table);
        return;
    }
    if *frame >= 246 {
        if *frame == 246 {
            begin(&mut table, &mut screen, &mut view);
        }
        if *frame == 336 {
            view.grid = false;
        }
        opening_study(*frame, &mut table, &mut script, &window, &view);
        return;
    }
    let (px, x, y) = gm_map_view(&window, &view).fit(table.session.scene.grid());
    let (col, row): (u16, u16) = match *frame {
        16 | 137..=152 => (5, 5),
        17..=21 => (10, 5),
        22..=35 | 183 => (11, 6),
        51 => {
            table.session.set_wall_shape(WallShape::Rectangle);
            (13, 2)
        }
        52..=66 => (20, 10),
        82 => {
            table.session.apply(None, Command::SetMode(Mode::WallLine));
            (12, 11)
        }
        83 => (12, 11),
        84..=100 => (16, 12),
        115 => {
            table.session.apply(None, Command::Undo);
            return;
        }
        128 => {
            table.session.apply(None, Command::SetMode(Mode::WallRoom));
            table.session.set_wall_shape(WallShape::Circle);
            (6, 6)
        }
        129..=136 => (6, 6),
        169 => {
            begin(&mut table, &mut screen, &mut view);
            table
                .session
                .apply(None, Command::SetMode(Mode::WallFreehand));
            return;
        }
        180 => (3, 9),
        181 => (3, 3),
        182 => (8, 3),
        184 => (14, 6),
        185 => (14, 9),
        186..=203 => (18, 9),
        220 => {
            table.session.apply(None, Command::SetMode(Mode::WallRoom));
            table.session.set_wall_shape(WallShape::Rectangle);
            table
                .session
                .wall_control(table_core::construction::WallControl::Floor);
            (6, 7)
        }
        221..=230 => (10, 10),
        _ => return,
    };
    script.0 = Some(Vec2::new(
        x + px * (f32::from(col) + 0.5),
        y + px * (f32::from(row) + 0.5),
    ));
    let point = (i64::from(col), i64::from(row));
    let event = match *frame {
        22 => WallEvent::Translate(point),
        16 | 51 | 82 | 99 | 136 | 180 | 220 => WallEvent::Press(point),
        35 | 66 | 83 | 100 | 152 | 203 | 230 => WallEvent::Release(point),
        _ => WallEvent::Move(point),
    };
    table.session.wall_event(event, None);
}

fn capture(
    mut commands: Commands,
    mut panel: ResMut<super::panel::GmPanel>,
    mut frame: Local<u32>,
    table: Res<Table>,
    mut exit: MessageWriter<AppExit>,
    pending: Query<(), With<Screenshot>>,
) {
    *frame += 1;
    let s = &table.session;
    if matches!(*frame, 613 | 618) {
        panel.mini.collapsed = *frame == 613;
    }
    let label = match *frame {
        12 => "empty",
        27 => "draft",
        45 => "circle",
        60 => "rect",
        76 => "room",
        93 => "line",
        109 => "joined",
        125 => "undo",
        133 => "handle",
        145 => "moving",
        162 => "moved",
        175 => "before-stroke",
        196 => "stroke",
        214 => "freehand",
        239 => "outline",
        255 => "masonry",
        270 => "secret",
        285 => "gate-preview",
        300 => "gates",
        315 => "open",
        330 => "restored",
        346 => "unlined",
        362 => "partial",
        378 => "partial-secret",
        398 => "eaves",
        414 => "lower-outline",
        430 => "roof-cut",
        446 => "upper-outline",
        468 => "ellipse",
        482 => "polygon",
        496 => "shape-roofs",
        512 => "before-cave",
        528 => "cave-preview",
        544 => "cave",
        552 => "cave-loaded",
        570 => "points-preview",
        584 => "points",
        598 => "terrain-preview",
        612 => "terrain",
        617 => "minimap-collapsed",
        630 => "base-room",
        644 => "build-overlap",
        660 => "merge-preview",
        672 => "merged",
        688 => "subtract-preview",
        700 => "courtyard",
        714 => "courtyard-roof",
        734 => "before-corridor",
        748 => "corridor-preview",
        762 => "corridor",
        778 => "corridor-roof",
        795 => "cave-grass",
        811 => "cave-earth",
        832 => "landscape",
        857 => "room-icons",
        874 => "paved-preview",
        890 => "paved-corridor",
        901 => "railings",
        911 => "openings",
        921 => "prop-placement",
        931 => "effect-selection",
        951 => "window-light",
        966 => "route-total",
        982 => "breach-daylight",
        995.. if pending.is_empty() => {
            if s.scene.at_floor(0).wall_geometry().is_empty() {
                error!("No walls built");
                exit.write(AppExit::error());
            } else {
                exit.write(AppExit::Success);
            }
            return;
        }
        _ => return,
    };
    info!(
        "Wall editor {label} cells={} preview={}",
        s.scene.wall_geometry().len(),
        s.wall_label()
    );
    for (camera, name) in [
        (Screenshot::primary_window(), "gm"),
        (Screenshot::window(table.window), "table"),
    ] {
        commands
            .spawn(camera)
            .observe(save_to_disk(format!("target/qa/editor-{label}-{name}.png")));
    }
}

fn editor_details(
    frame: u32,
    s: &mut table_core::session::Session,
    script: &mut Capture,
    window: &Window,
    view: &GmView,
) {
    use table_core::{
        construction::{WallControl, WallEvent},
        grid::CellPos,
        light::LightLevel,
    };
    let p = CellPos::new;
    match frame {
        940 => {
            s.apply(None, Command::CellSmaller);
            s.set_wall_shape(WallShape::Rectangle);
            if !s.creating_room_floor() {
                s.wall_control(WallControl::Floor);
            }
            s.wall_event(WallEvent::Press((5, 2)), None);
            s.wall_event(WallEvent::Release((16, 8)), None);
            s.apply(None, Command::SetMode(Mode::Window));
            for pos in [p(5, 5), p(10, 8), p(16, 5)] {
                if let Ok(plan) = s.opening_plan(pos) {
                    let _ = s.commit_opening(&plan, None);
                }
            }
            s.scene.ambient = LightLevel::Dark;
            for x in 6..16 {
                for y in 3..8 {
                    s.scene.set_light_zone(p(x, y), Some(LightLevel::Bright));
                }
            }
            s.apply(None, Command::SetMode(Mode::TerrainRect));
        }
        956 => {
            s.apply(None, Command::SetMode(Mode::Route));
            s.apply(None, Command::RoutePoint(p(6, 3)));
            s.apply(None, Command::RoutePoint(p(12, 3)));
            let (px, x, y) = gm_map_view(window, view).fit(s.scene.grid());
            script.0 = Some(Vec2::new(x + 12.5 * px, y + 6.5 * px));
        }
        957..=970 => s.preview_route(None, Some(p(12, 6))),
        971 => {
            script.0 = None;
            s.apply(None, Command::ClearRoute);
            s.apply(None, Command::SetMode(Mode::TerrainRect));
            for x in 6..16 {
                for y in 3..8 {
                    s.scene.set_light_zone(p(x, y), None);
                }
            }
            s.apply(None, Command::SetAmbient(LightLevel::Bright));
            s.apply(None, Command::BreachWallAt(p(7, 8)));
        }
        _ => {}
    }
}

fn paved_passage(frame: u32, table: &mut Table, script: &mut Capture, window: &Window) {
    use table_core::construction::{
        RoomOperation, WallControl,
        WallEvent::{Move, Press, Release},
    };
    let s = &mut table.session;
    let draw = |s: &mut table_core::session::Session, a, b| {
        s.wall_event(Press(a), None);
        s.wall_event(Release(b), None);
    };
    match frame {
        846 => {
            s.wall_control(WallControl::Mode(Mode::TerrainRect));
            s.set_wall_shape(WallShape::Rectangle);
            s.set_room_floor(ThemeId(2), 0);
            draw(s, (0, 0), (21, 12));
            s.wall_control(WallControl::Mode(Mode::WallRoom));
            s.set_wall_shape(WallShape::Rectangle);
            s.wall_control(WallControl::Operation(RoomOperation::Merge));
            if !s.creating_room_floor() {
                s.wall_control(WallControl::Floor);
            }
            draw(s, (3, 0), (16, 4));
            draw(s, (4, 8), (17, 12));
        }
        862 => {
            s.wall_control(WallControl::Mode(Mode::WallCorridor));
            s.wall_control(WallControl::Width(4));
            s.set_room_floor(ThemeId(0), 0);
            s.wall_event(Press((9, 10)), None);
            s.wall_event(Move((9, 2)), None);
        }
        879 => {
            s.wall_event(Release((9, 2)), None);
        }
        895 => s.apply(None, Command::SetMode(Mode::IronRail)),
        905 => s.apply(None, Command::SetMode(Mode::Door)),
        915 => s.apply(None, Command::ArmProp),
        925 => {
            let pos = table_core::grid::CellPos::new(9, 3);
            if let Ok(id) = s
                .scene
                .add_effect(table_core::effects::EffectKind::Lamp, pos)
            {
                s.apply(
                    None,
                    Command::Game(table_core::game_tools::GameAction::Move(id)),
                );
                s.apply(None, Command::TurnProp);
            }
        }
        _ => {}
    }
    if frame == 846 {
        use table_core::ribbon::rows::{action_end, bars, wall_buttons};
        let buttons = table_core::ribbon::ribbon(&super::gm_menu::menu_info(table, None));
        let (_, tools) = bars(window.width(), &buttons);
        script.0 = wall_buttons(&table.session, window.width(), action_end(&buttons, &tools))
            .iter()
            .find(|b| b.action == WallControl::RemoveDividers)
            .map(|b| Vec2::new(b.rect.x + 12., b.rect.y + 10.));
    } else if frame == 862 {
        script.0 = None;
    }
}

fn operations(frame: u32, table: &mut Table, pack: Option<&crate::textures::Pack>) {
    use table_core::construction::{
        RoomOperation, WallControl,
        WallEvent::{Move, Press, Release},
    };
    let s = &mut table.session;
    let draw = |s: &mut table_core::session::Session, a, b| {
        s.wall_event(Press(a), None);
        s.wall_event(Release(b), None);
    };
    match frame {
        820 => landscape(s),
        620 => {
            s.set_wall_shape(WallShape::Rectangle);
            s.wall_control(WallControl::Operation(RoomOperation::Build));
            if !s.creating_room_floor() {
                s.wall_control(WallControl::Floor);
            }
            s.wall_theme = Some(ThemeId(0));
            s.wall_look = 0;
            s.set_room_floor(ThemeId(0), 0);
            draw(s, (1, 1), (12, 11));
        }
        636 => {
            s.set_room_floor(ThemeId(2), 0);
            draw(s, (8, 3), (20, 9));
        }
        650 => {
            s.apply(None, Command::Undo);
            s.wall_control(WallControl::Operation(RoomOperation::Merge));
            s.wall_event(Press((8, 3)), None);
            s.wall_event(Move((20, 9)), None);
        }
        666 => {
            s.wall_event(Release((20, 9)), None);
        }
        678 => {
            s.wall_control(WallControl::Operation(RoomOperation::Subtract));
            s.wall_event(Press((4, 4)), None);
            s.wall_event(Move((9, 8)), None);
        }
        694 => {
            s.wall_event(Release((9, 8)), None);
        }
        705 | 769 => {
            let _ = s.try_add_floor_above("Upper", |_| Ok::<(), ()>(()));
            s.show_selected_floor();
            s.show_lower_floor = false;
        }
        720 => {
            if let Some(pack) = pack {
                s.init_natural_materials(&pack.def);
            }
            s.wall_control(WallControl::Operation(RoomOperation::Build));
            if !s.creating_room_floor() {
                s.wall_control(WallControl::Floor);
            }
            s.set_room_floor(ThemeId(0), 0);
            s.set_wall_shape(WallShape::Circle);
            draw(s, (4, 4), (8, 4));
            s.set_wall_shape(WallShape::Cave);
            draw(s, (13, 4), (21, 12));
        }
        736 => {
            s.wall_control(WallControl::Mode(Mode::WallCorridor));
            s.wall_control(WallControl::Width(2));
            s.wall_theme = Some(ThemeId(0));
        }
        785 | 801 => {
            use table_core::{
                grid::CellPos,
                scene::{RoofEdit, RoofMaterial},
            };
            let style = if frame == 785 {
                RoofMaterial::Grass
            } else {
                RoofMaterial::Earth
            };
            s.scene
                .edit_roof(0, CellPos::new(17, 8), RoofEdit::Finish(style));
            s.scene
                .edit_roof(0, CellPos::new(4, 4), RoofEdit::Finish(RoofMaterial::Slate));
        }
        740 => {
            draw(s, (5, 4), (5, 4));
            s.wall_event(Move((11, 8)), None);
        }
        754 => {
            draw(s, (11, 8), (11, 8));
            draw(s, (17, 8), (17, 8));
            s.cancel_wall_gesture();
        }
        _ => {}
    }
}

fn landscape(s: &mut table_core::session::Session) {
    use table_core::{construction::WallEvent, grid::CellPos, scene::Cell};
    for y in 0..13u32 {
        for x in 0..22u32 {
            let (theme, look) = if x < 5 + y / 2 {
                (0, 1)
            } else if x < 11 + y / 3 {
                (1, 1)
            } else if x < 18 - y / 3 {
                (2, 1)
            } else {
                (0, 0)
            };
            let _ = s.scene.set_cell(
                CellPos::new(x, y),
                Cell {
                    theme: ThemeId(theme),
                    look,
                    ..Cell::default()
                },
            );
        }
    }
    s.set_wall_shape(WallShape::Circle);
    s.wall_event(WallEvent::Press((4, 6)), None);
    s.wall_event(WallEvent::Release((6, 6)), None);
}

fn areas(frame: u32, table: &mut Table) {
    use table_core::construction::{
        WallControl,
        WallEvent::{Move, Press, Release},
    };
    let s = &mut table.session;
    match frame {
        456 => {
            s.wall_theme = Some(ThemeId(0));
            s.wall_look = 0;
            s.set_wall_shape(WallShape::Ellipse);
            s.wall_event(Press((1, 2)), None);
            s.wall_event(Release((11, 9)), None);
        }
        474 => {
            s.set_wall_shape(WallShape::Polygon);
            s.wall_control(WallControl::Sides(6));
            s.wall_event(Press((16, 6)), None);
            s.wall_event(Release((20, 7)), None);
        }
        488 => {
            let _ = s.try_add_floor_above("Upper", |_| Ok::<(), ()>(()));
            s.show_selected_floor();
            s.show_lower_floor = true;
        }
        502 => {
            s.set_wall_shape(WallShape::Cave);
            s.wall_control(WallControl::Roughness(4));
            s.wall_theme = Some(ThemeId(5));
        }
        518 => {
            s.wall_event(Press((1, 0)), None);
            s.wall_event(Move((20, 12)), None);
        }
        534 => {
            s.wall_event(Release((20, 12)), None);
        }
        548 => {
            use table_core::files::{scene_from_ron, scene_to_ron};
            if let Ok(scene) = scene_to_ron(&s.scene).and_then(|text| scene_from_ron(&text)) {
                s.open_scene(scene, s.viewport);
            } else {
                error!("Cave round trip failed");
            }
        }
        558 => {
            s.wall_theme = Some(ThemeId(0));
            s.set_wall_shape(WallShape::Points);
            for p in [(2, 2), (16, 2), (16, 6), (9, 6), (9, 10), (2, 10)] {
                s.wall_event(Press(p), None);
                s.wall_event(Release(p), None);
            }
            s.wall_event(Move((2, 2)), None);
        }
        576 => {
            s.wall_event(Press((2, 2)), None);
            s.wall_event(Release((2, 2)), None);
        }
        590 => {
            s.apply(None, Command::SetMode(Mode::TerrainRect));
            s.set_wall_shape(WallShape::Ellipse);
            s.apply(None, Command::SetMaterial(ThemeId(2), 0));
            s.wall_event(Press((6, 4)), None);
            s.wall_event(Move((20, 11)), None);
        }
        604 => {
            s.wall_event(Release((20, 11)), None);
        }
        _ => {}
    }
}
fn roof_study(frame: u32, table: &mut Table) {
    use table_core::{
        construction::WallEvent,
        grid::CellPos,
        scene::{Cell, CellKind, RoofEdit, RoofMaterial},
    };
    let s = &mut table.session;
    match frame {
        384 => {
            for y in 2..11 {
                for x in 12..(y + 10) {
                    let _ = s.scene.set_cell(
                        CellPos::new(x, y),
                        Cell {
                            kind: CellKind::Floor,
                            ..Cell::default()
                        },
                    );
                }
            }
            for (mode, a, b) in [
                (Mode::WallRoom, (5, 5), (9, 5)),
                (Mode::WallRoom, (1, 10), (9, 12)),
                (Mode::WallLine, (11, 1), (20, 10)),
                (Mode::WallLine, (20, 10), (11, 10)),
                (Mode::WallLine, (11, 10), (11, 1)),
            ] {
                s.apply(None, Command::SetMode(mode));
                s.wall_event(WallEvent::Press(a), None);
                s.wall_event(WallEvent::Release(b), None);
                s.cancel_wall_gesture();
                s.set_wall_shape(WallShape::Rectangle);
            }
            s.scene.edit_roof(
                0,
                CellPos::new(13, 8),
                RoofEdit::Finish(RoofMaterial::Slate),
            );
            s.apply(None, Command::SetMode(Mode::Select));
            let _ = s.try_add_floor_above("Upper", |_| Ok::<(), ()>(()));
            s.show_selected_floor();
            s.show_lower_floor = false;
        }
        404 => s.show_lower_floor = true,
        420 => {
            s.scene
                .edit_roof(0, CellPos::new(5, 5), RoofEdit::RemoveCell);
            s.show_lower_floor = false;
        }
        436 => {
            s.select_floor(0);
            let _ = s.try_insert_floor("Basement", false, |_| Ok::<(), ()>(()));
            s.show_upper_floor = true;
        }
        _ => {}
    }
}

fn opening_study(
    frame: u32,
    table: &mut Table,
    script: &mut Capture,
    window: &Window,
    view: &GmView,
) {
    use table_core::{construction::WallEvent, grid::CellPos};
    let s = &mut table.session;
    let gate = CellPos::new(15, 5);
    let secret = CellPos::new(6, 1);
    let point = if frame < 277 { secret } else { gate };
    let (px, x, y) = gm_map_view(window, view).fit(s.scene.grid());
    #[allow(clippy::cast_precision_loss)]
    {
        script.0 = Some(Vec2::new(
            x + px * (point.x as f32 + 0.5),
            y + px * (point.y as f32 + 0.5),
        ));
    }
    if (292..352).contains(&frame) {
        script.0 = None;
    }
    let fit = |s: &mut table_core::session::Session, mode, p| {
        s.apply(None, Command::SetMode(mode));
        if let Ok(plan) = s.opening_plan(p)
            && s.commit_opening(&plan, None).is_ok()
        {
            return;
        }
        error!("Opening failed at {p:?}");
    };
    match frame {
        246 => {
            if !s.creating_room_floor() {
                s.wall_control(table_core::construction::WallControl::Floor);
            }
            for (mode, a, b, theme) in [
                (Mode::WallRoom, (6, 6), (11, 6), 0),
                (Mode::WallLine, (11, 6), (13, 6), 0),
                (Mode::WallLine, (12, 2), (20, 10), 1),
                (Mode::WallLine, (13, 11), (20, 4), 2),
                (Mode::WallLine, (13, 1), (15, 1), 1),
                (Mode::WallLine, (16, 1), (17, 1), 0),
                (Mode::WallLine, (18, 1), (19, 1), 1),
                (Mode::WallLine, (20, 1), (21, 1), 5),
            ] {
                s.wall_look = u8::from(a == (16, 1));
                s.wall_theme = Some(ThemeId(theme));
                s.apply(None, Command::SetMode(mode));
                s.wall_event(WallEvent::Press(a), None);
                s.wall_event(WallEvent::Release(b), None);
                s.cancel_wall_gesture();
            }
            let _ = s
                .scene
                .add_light(table_core::light::LightSource::torch(CellPos::new(6, 6)));
            s.apply(None, Command::SetMode(Mode::SecretDoor));
        }
        261 => fit(s, Mode::SecretDoor, secret),
        277 => s.apply(None, Command::SetMode(Mode::Gate)),
        291 => {
            fit(s, Mode::Window, CellPos::new(1, 6));
            fit(s, Mode::Door, CellPos::new(6, 11));
            fit(s, Mode::Gate, gate);
        }
        306 => {
            s.apply(None, Command::ToggleDoor(gate));
            s.apply(None, Command::ToggleDoor(CellPos::new(6, 11)));
            s.apply(None, Command::SetMode(Mode::WallLine));
        }
        321 => {
            s.apply(None, Command::SetMode(Mode::Gate));
            s.wall_control(table_core::construction::WallControl::Restore);
            for pos in [gate, secret, CellPos::new(6, 11), CellPos::new(1, 6)] {
                if let Ok(plan) = s.opening_plan(pos) {
                    let _ = s.commit_opening(&plan, None);
                }
            }
        }
        336 => {
            script.0 = None;
            s.apply(None, Command::SetMode(Mode::WallLine));
        }
        352 => {
            let grid = s.scene.grid();
            for x in 16..grid.cols() {
                for y in 0..grid.rows() {
                    s.scene
                        .fog_mut()
                        .set_revealed(grid, CellPos::new(x, y), false);
                }
            }
            s.apply(None, Command::SetMode(Mode::SecretDoor));
        }
        368 => fit(s, Mode::SecretDoor, gate),
        _ => {}
    }
}
