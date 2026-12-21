//! The two windows: the GM window's camera and size, and the table window on the TV, its
//! monitor choice, fullscreen mode and size.

// These files were cut from `table.rs` and share its imports and constants.
use super::settings::{Displays, Settings};
#[allow(clippy::wildcard_imports)]
use super::*;

/// Only this layer presents the finished player frame to the physical display.
const PRESENT_LAYER: usize = 3;

#[derive(Component)]
pub(super) struct TableDisplay;

#[derive(Resource)]
pub(super) struct PlayerFrame(pub Handle<Image>);

fn player_texture(width: u32, height: u32) -> Image {
    use bevy::render::render_resource::TextureFormat;
    let mut image = Image::new_target_texture(
        width,
        height,
        TextureFormat::Rgba8Unorm,
        Some(TextureFormat::Rgba8UnormSrgb),
    );
    image.sampler = bevy::image::ImageSampler::nearest();
    image
}

pub(super) fn setup_gm_window(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        GmCamera,
        RenderLayers::layer(library::SCREEN_LAYER),
    ));
    commands.spawn((
        GmStatus,
        Text2d::new(crate::tr!(
            "Ищу монитор для стола...",
            "Looking for a player display…"
        )),
        ui_font(GM_STATUS_FONT),
        TextColor(Color::srgb(0.9, 0.88, 0.82)),
        Anchor::CENTER_LEFT,
        Transform::default(),
    ));
}

fn table_display(displays: &Displays, index: usize) -> (TableMonitor, WindowMode) {
    if displays.ids.len() == 1 {
        (TableMonitor::OnlyOne(index), WindowMode::Windowed)
    } else {
        (
            TableMonitor::Separate(index),
            WindowMode::BorderlessFullscreen(MonitorSelection::Entity(displays.entities[index])),
        )
    }
}

#[allow(clippy::too_many_lines)]
pub(super) fn open_table_window(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    settings: Res<Settings>,
    displays: Res<Displays>,
) {
    let Some((_, index)) = displays.assignment(&settings.preferences) else {
        return;
    };
    let (choice, mode) = table_display(&displays, index);
    let info = &displays.ids[index];
    let [width, height] = match mode {
        WindowMode::Windowed => [1280, 720],
        _ => info.size,
    };
    let window = commands
        .spawn(Window {
            title: crate::tr!("Игровой стол", "D&D Table").into(),
            mode,
            // Scale factor 1: one logical pixel is one physical pixel, so cells stay crisp
            // whatever the Windows display scaling is.
            resolution: WindowResolution::new(width, height).with_scale_factor_override(1.0),
            ..default()
        })
        .id();
    // Draw the public world once. Both the unscaled display and the small GM
    // preview sample that result, including the curtain and particle layers.
    let frame = images.add(player_texture(width, height));
    commands.insert_resource(PlayerFrame(frame.clone()));
    commands.spawn((
        Camera2d,
        RenderTarget::Window(WindowRef::Entity(window)),
        RenderLayers::layer(PRESENT_LAYER),
    ));
    commands.spawn((
        TableDisplay,
        Sprite::from_image(frame.clone()),
        RenderLayers::layer(PRESENT_LAYER),
    ));
    let camera = commands
        .spawn((
            Camera2d,
            Camera {
                order: -1,
                ..default()
            },
            RenderTarget::Image(frame.into()),
            RenderLayers::layer(TABLE_LAYER),
        ))
        .id();

    let scene = demo_tavern();
    let map_image = images.add(cell_image(&scene));
    let map = commands
        .spawn((
            Sprite::from_image(map_image.clone()),
            Transform::default(),
            RenderLayers::layer(TABLE_LAYER),
        ))
        .id();
    // Light shade and fog lie over the map, hidden until a texture pack needs them.
    let mut overlay = |image: &Handle<Image>| {
        commands
            .spawn((
                Sprite::from_image(image.clone()),
                Transform::default(),
                Visibility::Hidden,
                RenderLayers::layer(TABLE_LAYER),
            ))
            .id()
    };
    let shade_image = images.add(smooth_cell_image(&scene));
    let shade = overlay(&shade_image);
    let fog_image = images.add(cell_image(&scene));
    let fog = overlay(&fog_image);
    let gm_image = images.add(cell_image(&scene));
    let gm_map = commands
        .spawn((Sprite::from_image(gm_image.clone()), Transform::default()))
        .id();
    let screen = ScreenSize {
        width_px: width,
        height_px: height,
    };
    commands.insert_resource(Table {
        window,
        camera,
        session: Session::new(scene, Viewport::new(screen, Calibration::default())),
        map,
        map_image,
        gm_map,
        gm_image,
        shade,
        shade_image,
        fog,
        fog_image,
        monitor: choice,
        monitor_name: info.name.clone(),
    });
}

pub(super) fn apply_display_settings(
    settings: Res<Settings>,
    displays: Res<Displays>,
    mut table: ResMut<Table>,
    mut windows: Query<&mut Window>,
    gm_window: Single<Entity, With<PrimaryWindow>>,
    mut last_gm: Local<Option<Entity>>,
) {
    let Some((gm, player)) = displays.assignment(&settings.preferences) else {
        if table.monitor != TableMonitor::NotFound {
            table.monitor = TableMonitor::NotFound;
        }
        return;
    };
    let gm_display = displays.entities[gm];
    if let Ok(mut window) = windows.get_mut(*gm_window) {
        let title = crate::tr!("Игровой стол: окно мастера", "D&D Table: GM window");
        if window.title != title {
            window.title = title.into();
        }
        if *last_gm != Some(gm_display) {
            window.position.center(MonitorSelection::Entity(gm_display));
            *last_gm = Some(gm_display);
        }
    }
    let (selection, mode) = table_display(&displays, player);
    let name = &displays.ids[player].name;
    if table.monitor != selection || table.monitor_name != *name {
        table.monitor = selection;
        table.monitor_name.clone_from(name);
    }
    if let Ok(mut window) = windows.get_mut(table.window) {
        let title = crate::tr!("Игровой стол", "D&D Table");
        if window.title != title {
            window.title = title.into();
        }
        if window.mode != mode {
            window.mode = mode;
            if mode == WindowMode::Windowed {
                window
                    .position
                    .center(MonitorSelection::Entity(displays.entities[player]));
            }
        }
    }
}

pub(super) fn follow_table_size(
    mut frame: ResMut<PlayerFrame>,
    mut display: Single<&mut Sprite, With<TableDisplay>>,
    mut images: ResMut<Assets<Image>>,
    mut table: ResMut<Table>,
    windows: Query<&Window>,
    mut cameras: Query<(&mut Transform, &mut RenderTarget), With<Camera2d>>,
) {
    let Ok(window) = windows.get(table.window) else {
        return;
    };
    let screen = ScreenSize {
        width_px: window.physical_width().max(1),
        height_px: window.physical_height().max(1),
    };
    let Ok((mut transform, mut target)) = cameras.get_mut(table.camera) else {
        return;
    };
    if images
        .get(&frame.0)
        .is_none_or(|i| i.width() != screen.width_px || i.height() != screen.height_px)
    {
        // A sprite can keep sampling the old GPU texture when its asset ID
        // is reused. Switch the camera, display and preview to one new image.
        frame.0 = images.add(player_texture(screen.width_px, screen.height_px));
        *target = RenderTarget::Image(frame.0.clone().into());
        display.image = frame.0.clone();
    }
    if screen != table.session.viewport.screen() {
        let grid = table.session.scene.grid();
        table.session.viewport.set_screen(screen, grid);
    }
    // Put world (0, 0) at the top-left pixel of the map's turned frame, y going down as -y,
    // and turn the camera so the map turns clockwise on the table.
    let view = table.session.viewport.view_size();
    #[allow(clippy::cast_precision_loss)]
    let target = Vec3::new(
        view.width_px as f32 / 2.0,
        -(view.height_px as f32) / 2.0,
        0.0,
    );
    let turn = Quat::from_rotation_z(
        f32::from(table.session.viewport.turn()) * std::f32::consts::FRAC_PI_2,
    );
    if transform.translation != target || transform.rotation != turn {
        transform.translation = target;
        transform.rotation = turn;
    }
}

/// When the GM window changes size, the map preview moves (the buttons may wrap): redraw it.
pub(super) fn follow_gm_size(
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    mut last: Local<Option<(u32, u32)>>,
    mut table: ResMut<Table>,
) {
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let size = (window.physical_width(), window.physical_height());
    if *last != Some(size) {
        *last = Some(size);
        table.set_changed();
    }
}

/// With two FIFO swapchains one slow present can stall the whole editor.
/// Request the latest complete frame on both, then pace the shared event loop.
pub(super) fn pace_windows(
    mut windows: Query<(&mut Window, Option<&bevy::window::OnMonitor>)>,
    monitors: Query<&bevy::window::Monitor>,
    mut settings: ResMut<bevy::winit::WinitSettings>,
) {
    use bevy::window::PresentMode;
    use bevy::winit::UpdateMode;
    use std::time::Duration;

    const MAX_MILLIHZ: u32 = 60_000;
    const BACKGROUND_MILLIHZ: u32 = 30_000;
    let mut fastest = 0;
    for (mut window, display) in &mut windows {
        if window.is_added() {
            window.present_mode = PresentMode::Mailbox;
        }
        if let Some(rate) = display
            .and_then(|id| monitors.get(id.0).ok())
            .and_then(|monitor| monitor.refresh_rate_millihertz)
        {
            fastest = fastest.max(rate);
        }
    }
    // Debug captures measure raw throughput in explicitly continuous mode.
    if settings.focused_mode == UpdateMode::Continuous
        && settings.unfocused_mode == UpdateMode::Continuous
    {
        return;
    }
    // OnMonitor can arrive after Window. Keep the UI responsive during setup.
    let rate = if fastest == 0 {
        MAX_MILLIHZ
    } else {
        fastest.clamp(BACKGROUND_MILLIHZ, MAX_MILLIHZ)
    };
    let paced = |millihertz: u32| UpdateMode::Reactive {
        wait: Duration::from_secs_f64(1000.0 / f64::from(millihertz)),
        // Queue input until the next tick, even on high polling rate mice.
        react_to_device_events: false,
        react_to_window_events: false,
        react_to_user_events: true,
    };
    let focused = paced(rate);
    let background = paced(BACKGROUND_MILLIHZ);
    if settings.focused_mode != focused || settings.unfocused_mode != background {
        settings.focused_mode = focused;
        settings.unfocused_mode = background;
        info!(
            rate_millihertz = rate,
            "Frame pacing: Mailbox requested for both windows"
        );
    }
}

#[cfg(test)]
mod tests {
    use bevy::{
        prelude::*,
        window::{Monitor, OnMonitor, PresentMode, PrimaryWindow},
        winit::{UpdateMode, WinitSettings},
    };
    use std::time::Duration;

    fn table_app() -> App {
        use table_core::preferences::DisplayId;

        let mut app = App::new();
        app.init_resource::<Assets<Image>>()
            .init_resource::<super::Settings>()
            .insert_resource(super::Displays {
                ids: vec![DisplayId {
                    name: "Test".into(),
                    position: [0, 0],
                    size: [1280, 720],
                }],
                entities: vec![Entity::PLACEHOLDER],
                primary: Some(0),
            })
            .add_systems(Startup, super::open_table_window)
            .add_systems(Update, super::follow_table_size);
        app
    }

    #[test]
    #[allow(clippy::unwrap_used)]
    fn ui06_player_previews_follow_a_recreated_frame_at_the_same_resolution() {
        use super::super::{GmView, panel};
        use bevy::ecs::system::RunSystemOnce;
        use table_core::palette::mini::MiniView;

        for view in [MiniView::Players, MiniView::Compare] {
            let mut app = table_app();
            app.init_resource::<GmView>()
                .init_resource::<panel::GmPanel>();
            app.world_mut().spawn((Window::default(), PrimaryWindow));
            app.world_mut().resource_mut::<panel::GmPanel>().mini.view = view;
            app.update();
            let window = app.world().resource::<super::Table>().window;
            let preview = |app: &mut App| {
                let world = app.world_mut();
                world.run_system_once(panel::redraw_panel).unwrap();
                let current = world.resource::<super::PlayerFrame>().0.clone();
                let mut sprites = world.query_filtered::<&Sprite, With<panel::PanelPart>>();
                assert_eq!(
                    sprites.iter(world).filter(|s| s.image == current).count(),
                    1,
                    "{view:?} must show the live player frame"
                );
                current
            };
            let initial = preview(&mut app);
            // The player window can resize while the editor panel isn't drawing.
            for (w, h) in [(1920, 1080), (1280, 720)] {
                app.world_mut()
                    .get_mut::<Window>(window)
                    .unwrap()
                    .resolution
                    .set_physical_resolution(w, h);
                app.update();
            }
            let restored = preview(&mut app);
            assert_ne!(restored, initial);
            app.update();
            assert_eq!(preview(&mut app), restored);
        }
    }

    #[test]
    #[allow(clippy::unwrap_used)]
    fn frame_pacing_resize_rebinds_the_player_camera_and_display_once() {
        use bevy::camera::{RenderTarget, visibility::RenderLayers};
        let mut app = table_app();
        app.update();
        let initial = app.world().resource::<super::PlayerFrame>().0.clone();
        let table = app.world().resource::<super::Table>();
        let (window, camera) = (table.window, table.camera);
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set_physical_resolution(2560, 1440);
        app.update();
        let current = app.world().resource::<super::PlayerFrame>().0.clone();
        assert_ne!(
            current, initial,
            "display can keep sampling the old GPU texture"
        );
        let Some(RenderTarget::Image(target)) = app.world().get::<RenderTarget>(camera) else {
            panic!("player camera has no image");
        };
        assert_eq!(target.handle, current);
        let images = app.world().resource::<Assets<Image>>();
        assert_eq!(images.get(&current).unwrap().size(), UVec2::new(2560, 1440));
        let mut sprites = app.world_mut().query::<(&Sprite, &RenderLayers)>();
        assert!(sprites.iter(app.world()).any(|(sprite, layers)| {
            layers.intersects(&RenderLayers::layer(super::PRESENT_LAYER)) && sprite.image == current
        }));
        app.update();
        assert_eq!(app.world().resource::<super::PlayerFrame>().0, current);
    }

    fn display(rate: Option<u32>) -> Monitor {
        Monitor {
            name: None,
            physical_width: 2560,
            physical_height: 1440,
            physical_position: IVec2::ZERO,
            refresh_rate_millihertz: rate,
            scale_factor: 1.,
            video_modes: vec![],
        }
    }

    #[test]
    fn frame_pacing_keeps_diagnostic_benchmarks_uncapped() {
        let mut app = App::new();
        app.insert_resource(WinitSettings::continuous())
            .add_plugins(super::super::TablePlugin);
        let world = app.world_mut();
        let id = world.spawn(Window::default()).id();
        world.run_schedule(Last);
        let settings = world.resource::<WinitSettings>();
        assert_eq!(settings.focused_mode, UpdateMode::Continuous);
        assert_eq!(settings.unfocused_mode, UpdateMode::Continuous);
        assert_eq!(
            world.get::<Window>(id).map(|w| w.present_mode),
            Some(PresentMode::Mailbox)
        );
    }

    fn check_rate(world: &mut World, rate: f64) {
        world.run_schedule(Last);
        let settings = world.resource::<WinitSettings>();
        for (mode, hz) in [
            (settings.focused_mode, rate),
            (settings.unfocused_mode, 30.),
        ] {
            let UpdateMode::Reactive {
                wait,
                react_to_device_events,
                react_to_window_events,
                ..
            } = mode
            else {
                panic!("unbounded frame loop");
            };
            assert_eq!(wait, Duration::from_secs_f64(1. / hz));
            assert!(!react_to_device_events && !react_to_window_events);
        }
    }

    #[test]
    fn frame_pacing_covers_both_windows_and_tracks_the_displays_in_use() {
        let mut app = App::new();
        app.init_resource::<WinitSettings>()
            .add_plugins(super::super::TablePlugin);
        let world = app.world_mut();
        let slow = world.spawn(display(Some(32_000))).id();
        let fast = world.spawn(display(Some(144_000))).id();
        let gm = world
            .spawn((Window::default(), PrimaryWindow, OnMonitor(slow)))
            .id();
        check_rate(world, 32.);
        let table = world.spawn((Window::default(), OnMonitor(slow))).id();
        check_rate(world, 32.);
        for id in [gm, table] {
            assert_eq!(
                world.get::<Window>(id).map(|w| w.present_mode),
                Some(PresentMode::Mailbox)
            );
        }
        world.entity_mut(table).insert(OnMonitor(fast));
        check_rate(world, 60.);
        world.entity_mut(fast).insert(display(Some(59_940)));
        check_rate(world, 59.94);
        world.entity_mut(table).insert(OnMonitor(slow));
        check_rate(world, 32.);
        for rate in [None, Some(0)] {
            world.entity_mut(slow).insert(display(rate));
            check_rate(world, 60.);
        }
    }
}
