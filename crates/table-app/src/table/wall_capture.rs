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
    let mut scene = Scene::new("8.5.0 · Геометрия", grid, ThemeId(0));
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
    window: Single<&Window, With<PrimaryWindow>>,
) {
    use table_core::construction::WallEvent;
    *frame += 1;
    if *frame == 1 {
        begin(&mut table, &mut screen, &mut view);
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
    mut frame: Local<u32>,
    table: Res<Table>,
    mut exit: MessageWriter<AppExit>,
    pending: Query<(), With<Screenshot>>,
) {
    *frame += 1;
    let s = &table.session;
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
        250.. if pending.is_empty() => {
            if s.scene.wall_geometry().is_empty() {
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
