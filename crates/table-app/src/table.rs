//! The table window: borderless fullscreen on the TV, grid drawn on whole pixels.
//! All the numbers come from `table-core`; this module only shows them.

use bevy::camera::RenderTarget;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::text::FontSource;
use bevy::window::{
    Monitor, MonitorSelection, PrimaryMonitor, PrimaryWindow, WindowMode, WindowRef,
    WindowResolution,
};
use table_core::calibration::Calibration;
use table_core::display::{MonitorInfo, TableMonitor, choose_table_monitor};
use table_core::grid::GridSize;
use table_core::viewport::{ScreenSize, Viewport};

/// Everything drawn for the table lives on this layer, so the GM camera does not see it twice.
const TABLE_LAYER: usize = 1;
const TABLE_BACKGROUND: Color = Color::srgb(0.06, 0.05, 0.07);
const GRID_COLOR: Color = Color::srgba(0.85, 0.8, 0.7, 0.35);
const UI_FONTS: &str = "Segoe UI, Arial, DejaVu Sans, sans-serif";
/// Placeholder scene size until scenes are loaded from files.
const DEMO_SCENE: (u32, u32) = (60, 40);

pub struct TablePlugin;

impl Plugin for TablePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(TABLE_BACKGROUND))
            .add_systems(Startup, setup_gm_window)
            .add_systems(
                Update,
                (
                    open_table_window.run_if(not(resource_exists::<Table>)),
                    (
                        follow_table_size,
                        handle_keys,
                        redraw_grid,
                        update_gm_status,
                    )
                        .chain()
                        .run_if(resource_exists::<Table>),
                ),
            );
    }
}

#[derive(Resource, Debug)]
struct Table {
    window: Entity,
    camera: Entity,
    grid: GridSize,
    viewport: Viewport,
    monitor: TableMonitor,
    monitor_name: String,
}

#[derive(Component)]
struct GridLine;

#[derive(Component)]
struct GmStatus;

fn ui_font(size: f32) -> TextFont {
    TextFont {
        font: FontSource::Families(UI_FONTS.into()),
        font_size: size.into(),
        ..default()
    }
}

fn setup_gm_window(mut commands: Commands) {
    commands.spawn(Camera2d);
    commands.spawn((
        GmStatus,
        Text2d::new("Ищу монитор для стола..."),
        ui_font(22.0),
        TextColor(Color::srgb(0.9, 0.88, 0.82)),
    ));
}

fn open_table_window(
    mut commands: Commands,
    monitors: Query<(Entity, &Monitor, Has<PrimaryMonitor>)>,
) {
    let list: Vec<(Entity, &Monitor, bool)> = monitors.iter().collect();
    if list.is_empty() {
        return;
    }
    let infos: Vec<MonitorInfo> = list
        .iter()
        .map(|(_, m, primary)| MonitorInfo {
            name: m.name.clone().unwrap_or_default(),
            is_primary: *primary,
            width_px: m.physical_width,
            height_px: m.physical_height,
        })
        .collect();
    // Remembering the TV by name comes with the settings file in a later step.
    let choice = choose_table_monitor(&infos, None);
    let (index, mode) = match choice {
        TableMonitor::Separate(i) => (
            i,
            WindowMode::BorderlessFullscreen(MonitorSelection::Entity(list[i].0)),
        ),
        // No TV: open the table as a normal window so the GM can still prepare.
        TableMonitor::OnlyOne(i) => (i, WindowMode::Windowed),
        TableMonitor::NotFound => return,
    };
    let info = &infos[index];
    let (width, height) = match mode {
        WindowMode::Windowed => (1280, 720),
        _ => (info.width_px, info.height_px),
    };
    let window = commands
        .spawn(Window {
            title: "Игровой стол".into(),
            mode,
            // Scale factor 1: one logical pixel is one physical pixel, so cells stay crisp
            // whatever the Windows display scaling is.
            resolution: WindowResolution::new(width, height).with_scale_factor_override(1.0),
            ..default()
        })
        .id();
    let camera = commands
        .spawn((
            Camera2d,
            RenderTarget::Window(WindowRef::Entity(window)),
            RenderLayers::layer(TABLE_LAYER),
        ))
        .id();
    let grid = GridSize::new(DEMO_SCENE.0, DEMO_SCENE.1).unwrap_or_else(|_| unreachable!());
    let screen = ScreenSize {
        width_px: width,
        height_px: height,
    };
    commands.insert_resource(Table {
        window,
        camera,
        grid,
        viewport: Viewport::new(screen, Calibration::default()),
        monitor: choice,
        monitor_name: info.name.clone(),
    });
}

fn follow_table_size(
    mut table: ResMut<Table>,
    windows: Query<&Window>,
    mut cameras: Query<&mut Transform, With<Camera2d>>,
) {
    let Ok(window) = windows.get(table.window) else {
        return;
    };
    let screen = ScreenSize {
        width_px: window.physical_width().max(1),
        height_px: window.physical_height().max(1),
    };
    if screen != table.viewport.screen() {
        let grid = table.grid;
        table.viewport.set_screen(screen, grid);
    }
    // Put world (0, 0) at the top-left pixel of the table, y going down as -y.
    if let Ok(mut transform) = cameras.get_mut(table.camera) {
        #[allow(clippy::cast_precision_loss)]
        let target = Vec3::new(
            screen.width_px as f32 / 2.0,
            -(screen.height_px as f32) / 2.0,
            0.0,
        );
        if transform.translation != target {
            transform.translation = target;
        }
    }
}

fn handle_keys(keys: Res<ButtonInput<KeyCode>>, mut table: ResMut<Table>) {
    let grid = table.grid;
    let step = |code| i32::from(keys.just_pressed(code));
    let dx = step(KeyCode::ArrowRight) - step(KeyCode::ArrowLeft);
    let dy = step(KeyCode::ArrowDown) - step(KeyCode::ArrowUp);
    if dx != 0 || dy != 0 {
        table.viewport.pan_by(dx, dy, grid);
    }
    let calibration = table.viewport.calibration();
    if keys.any_just_pressed([KeyCode::Equal, KeyCode::NumpadAdd]) {
        table.viewport.set_calibration(calibration.bigger(), grid);
    }
    if keys.any_just_pressed([KeyCode::Minus, KeyCode::NumpadSubtract]) {
        table.viewport.set_calibration(calibration.smaller(), grid);
    }
}

fn redraw_grid(mut commands: Commands, table: Res<Table>, lines: Query<Entity, With<GridLine>>) {
    if !table.is_changed() {
        return;
    }
    for entity in &lines {
        commands.entity(entity).despawn();
    }
    for rect in table.viewport.grid_lines(table.grid).rects() {
        #[allow(clippy::cast_precision_loss)]
        let (x, y, w, h) = (
            rect.x as f32,
            rect.y as f32,
            rect.width as f32,
            rect.height as f32,
        );
        commands.spawn((
            GridLine,
            Sprite::from_color(GRID_COLOR, Vec2::new(w, h)),
            Transform::from_xyz(x + w / 2.0, -(y + h / 2.0), 0.0),
            RenderLayers::layer(TABLE_LAYER),
        ));
    }
}

fn update_gm_status(
    table: Res<Table>,
    mut status: Query<&mut Text2d, With<GmStatus>>,
    gm_window: Query<(), With<PrimaryWindow>>,
) {
    if !table.is_changed() || gm_window.is_empty() {
        return;
    }
    let Ok(mut text) = status.single_mut() else {
        return;
    };
    let v = &table.viewport;
    let screen = v.screen();
    let monitor = match table.monitor {
        TableMonitor::Separate(_) => format!(
            "Стол на мониторе «{}», {}×{} px.",
            table.monitor_name, screen.width_px, screen.height_px
        ),
        TableMonitor::OnlyOne(_) => "Виден только один монитор. Если телевизор подключён, \
             нажмите Win+P и выберите «Расширить»."
            .to_owned(),
        TableMonitor::NotFound => "Мониторы не найдены.".to_owned(),
    };
    let shown = v.shown(table.grid);
    text.0 = format!(
        "{monitor}\n\nКлетка: {} px. Видно {}×{} клеток из {}×{}.\nВерхняя левая клетка: {}, {}.\n\n\
         Стрелки двигают карту на столе.\n+ и − меняют размер клетки.",
        v.calibration().cell_px(),
        shown.cols,
        shown.rows,
        table.grid.cols(),
        table.grid.rows(),
        shown.first.x,
        shown.first.y,
    );
}
