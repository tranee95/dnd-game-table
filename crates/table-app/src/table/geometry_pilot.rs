//! Opt-in geometry study with a private checkpoint. Reuse the real GM and table cameras,
//! terrain, openings, light, fog and calibrated grid without activating library edits.
#![allow(clippy::cast_precision_loss)]
use super::{
    GmView, Screen, TABLE_LAYER, Table, TableSet, gm_map_view, library, map_corner, open_scene,
    startup, ui_font,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::RenderLayers,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    window::PrimaryWindow,
};
use image::RgbImage;
use table_core::{
    geometry_pilot::{Action, Study, Tower, surface},
    grid::CellPos,
    scene::Scene,
};

#[derive(Resource, Default)]
pub(super) struct Pilot {
    study: Study,
    start: Option<CellPos>,
    preview: Option<Tower>,
    original_tiles: bool,
    checkpoint: Option<&'static str>,
}

pub(super) fn install(app: &mut App) {
    let automate = std::env::args_os().any(|arg| arg == "--geometry-capture");
    app.init_resource::<Pilot>()
        .configure_sets(Update, TableSet::Screens.run_if(|| false))
        .add_systems(
            Update,
            (
                begin.run_if(run_once),
                library::show_screen,
                input.run_if(move || !automate),
                draw,
            )
                .chain()
                .after(TableSet::Input)
                .before(TableSet::Redraw)
                .run_if(resource_exists::<startup::Ready>.and_then(resource_exists::<Table>)),
        );
    if automate {
        app.insert_resource(bevy::winit::WinitSettings::continuous());
        app.add_systems(
            Update,
            capture
                .after(TableSet::Redraw)
                .run_if(resource_equals(Screen::Edit)),
        );
    }
}

fn begin(mut table: ResMut<Table>, mut screen: ResMut<Screen>, mut view: ResMut<GmView>) {
    open_scene(&mut table, Tower::default().build());
    let session = &mut table.session;
    let grid = session.scene.grid();
    session.viewport.set_calibration(
        table_core::calibration::Calibration::default().smaller(),
        grid,
    );
    session.curtain.toggle();
    view.table_frame = false;
    *screen = Screen::Edit;
}

fn input(
    settings: Res<super::Settings>,
    mut pilot: ResMut<Pilot>,
    mut table: ResMut<Table>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    view: Res<GmView>,
    window: Single<&Window, With<PrimaryWindow>>,
) {
    let cell = window
        .cursor_position()
        .and_then(|p| gm_map_view(&window, &view).cell_at(p.x, p.y, table.session.scene.grid()));
    if !window.focused || keys.just_pressed(KeyCode::Escape) {
        if pilot.start.is_some() {
            pilot.start = None;
            pilot.preview = None;
        }
        return;
    }
    if mouse.just_pressed(MouseButton::Left) && !pilot.original_tiles {
        pilot.checkpoint = None;
        pilot.start = cell;
    }
    if let Some(start) = pilot.start {
        let draft = cell.and_then(|end| Tower::drag(start, end));
        if pilot.preview != draft {
            pilot.preview = draft;
        }
        if mouse.just_released(MouseButton::Left) {
            if let Some(tower) = draft {
                pilot.study.apply(&mut table.session, Action::Build(tower));
            }
            pilot.start = None;
            pilot.preview = None;
        }
        return;
    }
    if keys.just_pressed(KeyCode::Tab) {
        pilot.original_tiles = !pilot.original_tiles;
    }
    let save = keys.just_pressed(KeyCode::F5);
    if save || keys.just_pressed(KeyCode::F9) {
        let dir = settings.geometry_pilot_dir();
        let result = if save {
            pilot.study.save(&table.session, &dir)
        } else {
            pilot.study.load(&mut table.session, &dir)
        };
        pilot.checkpoint = Some(match result {
            Ok(()) if save => crate::tr!("Сцена сохранена", "Scene saved"),
            Ok(()) => crate::tr!("Сцена загружена", "Scene loaded"),
            Err(error) => {
                warn!(%error,"Geometry checkpoint failed");
                if save {
                    crate::tr!("Ошибка сохранения", "Save failed")
                } else {
                    crate::tr!("Ошибка загрузки", "Load failed")
                }
            }
        });
        return;
    }
    let undo = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
        && keys.just_pressed(KeyCode::KeyZ);
    let action = if undo {
        Some(Action::Undo)
    } else {
        [
            (KeyCode::KeyD, Action::Toggle),
            (KeyCode::KeyO, Action::Door),
            (KeyCode::KeyS, Action::Secret),
            (KeyCode::Delete, Action::Remove),
            (KeyCode::KeyB, Action::Break),
            (KeyCode::KeyF, Action::Fog),
            (KeyCode::KeyN, Action::Light),
            (KeyCode::KeyR, Action::Route),
            (KeyCode::Home, Action::Build(Tower::default())),
        ]
        .into_iter()
        .find_map(|(key, action)| keys.just_pressed(key).then_some(action))
    };
    if let Some(action) = action {
        pilot.checkpoint = None;
        pilot.study.apply(&mut table.session, action);
    }
}

struct Materials {
    wall: RgbImage,
    floor: RgbImage,
    outside: RgbImage,
}

impl Materials {
    fn load() -> Option<Self> {
        let root = crate::textures::find_dir("assets/packs/dndavid", "pack.ron")?.join("textures");
        let load = |name| {
            image::open(root.join(name))
                .ok()
                .map(image::DynamicImage::into_rgb8)
        };
        Some(Self {
            wall: load("wall_grey.png")?,
            floor: load("stone_tiles.png")?,
            outside: load("rock_brown.png")?,
        })
    }

    // Bake a small texture only on an edit. Keep one UV frame along the ring.
    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    fn bake(&self, tower: Tower, scene: &Scene, draft: bool) -> Image {
        let scale = if draft { 16 } else { 48 };
        let width = 17 * scale;
        let height = 13 * scale;
        let mut pixels = Vec::with_capacity((4 * width * height) as usize);
        for row in 0..height {
            for col in 0..width {
                let x = (col as f32 + 0.5) / scale as f32;
                let y = (row as f32 + 0.5) / scale as f32;
                let point = surface(tower, scene, x, y);
                let (tile, [u, v], tone) = if point.stone() {
                    (
                        &self.wall,
                        point.uv,
                        if point.depth < 0.045 {
                            0.32
                        } else if point.depth < 0.08 {
                            1.4
                        } else {
                            1.0
                        },
                    )
                } else {
                    (
                        if point.indoors {
                            &self.floor
                        } else {
                            &self.outside
                        },
                        [x, y],
                        (0.52 - point.depth * 3.5).min(1.0),
                    )
                };
                let at =
                    |coord: f32, span: u32| (coord * 64.0).rem_euclid(span as f32) as u32 % span;
                let rgb = tile.get_pixel(at(u, tile.width()), at(v, tile.height())).0;
                let mut rgb = rgb.map(|c| (f32::from(c) * tone) as u8);
                if draft && point.stone() {
                    rgb[0] = rgb[0].saturating_add(85);
                    rgb[1] = rgb[1].saturating_add(44);
                }
                pixels.extend_from_slice(&rgb);
                pixels.push(255);
            }
        }
        Image::new(
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            pixels,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        )
    }
}

#[derive(Component)]
struct Overlay;

type CachedViews = (Scene, Handle<Image>, Handle<Image>);

#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    pilot: Res<Pilot>,
    table: Res<Table>,
    view: Res<GmView>,
    window: Single<Ref<Window>, With<PrimaryWindow>>,
    old: Query<Entity, With<Overlay>>,
    mut materials: Local<Option<Materials>>,
    mut images: ResMut<Assets<Image>>,
    mut last_size: Local<Option<Vec2>>,
    mut cached: Local<Option<CachedViews>>,
) {
    let size = window.size();
    if !pilot.is_changed() && !table.is_changed() && *last_size == Some(size) {
        return;
    }
    *last_size = Some(size);
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let scene = &table.session.scene;
    let (cell, left, top) = gm_map_view(&window, &view).fit(scene.grid());
    let gm_origin = Vec2::new(left - size.x / 2.0, size.y / 2.0 - top);
    let tower = pilot.study.tower;
    if !pilot.original_tiles {
        if materials.is_none() {
            *materials = Materials::load();
        }
        let Some(textures) = materials.as_ref() else {
            error!("Missing pilot textures");
            return;
        };
        if cached.as_ref().is_none_or(|(old, _, _)| old != scene) {
            let start = std::time::Instant::now();
            let gm = images.add(textures.bake(tower, scene, false));
            let public = scene.table_view();
            let player = if public == *scene {
                gm.clone()
            } else {
                images.add(textures.bake(tower, &public, false))
            };
            *cached = Some((scene.clone(), gm, player));
            info!("Geometry bake {:?}", start.elapsed());
        }
        let Some((_, gm, player)) = cached.as_ref() else {
            return;
        };
        let (tx, ty, table_pitch) = map_corner(&table);
        let (gm_image, z) = if let Some(draft) = pilot.preview {
            (
                images.add(textures.bake(draft, &draft.build(), true)),
                -0.36,
            )
        } else {
            (gm.clone(), -0.92)
        };
        for (origin, pitch, layer, image, depth) in [
            (gm_origin, cell, 0, gm_image, z),
            (
                Vec2::new(tx, -ty),
                table_pitch,
                TABLE_LAYER,
                player.clone(),
                -0.83,
            ),
        ] {
            let extent = Vec2::new(17.0, 13.0) * pitch;
            let center = origin + extent * Vec2::new(0.5, -0.5);
            commands.spawn((
                Overlay,
                Sprite {
                    image,
                    custom_size: Some(extent),
                    ..default()
                },
                Transform::from_translation(center.extend(depth)),
                RenderLayers::layer(layer),
            ));
        }
    }
    draw_help(&mut commands, &pilot, &table, cell, gm_origin);
}

fn draw_help(commands: &mut Commands, pilot: &Pilot, table: &Table, cell: f32, gm_origin: Vec2) {
    let title = if pilot.start.is_some() && pilot.preview.is_none() {
        "Вытяните башню слева".to_owned()
    } else if pilot.original_tiles {
        "Исходная сетка".to_owned()
    } else {
        let d = pilot.preview.unwrap_or(pilot.study.tower).diameter();
        format!("Башня  ·  {d} кл.  /  {} фт.", d * 5)
    };
    let route = if table.session.unreachable_target().is_some() {
        "Путь закрыт".into()
    } else if table.session.route.is_empty() {
        "R   Проверить путь".into()
    } else {
        format!("Маршрут   {} фт.", table.session.route_feet())
    };
    let center = gm_origin + Vec2::new(20.5, -3.0) * cell;
    commands.spawn((
        Overlay,
        Sprite::from_color(
            Color::srgba(0.055, 0.045, 0.04, 0.94),
            Vec2::new(6.5, 5.5) * cell,
        ),
        Transform::from_translation(center.extend(1.0)),
    ));
    let checkpoint = pilot
        .checkpoint
        .unwrap_or(crate::tr!("F5 Запись   F9 Загрузка", "F5 Save   F9 Load"));
    commands.spawn((
        Overlay,
        Text2d::new(format!("{title}\nЛКМ   От центра к краю\nD   Открыть / закрыть\nO   Дверь    S   Тайная\nDel   Снять    B   Разрыв\nF   Туман    N   Свет\n{route}\nTab   Сравнить    Ctrl+Z\n{checkpoint}")),
        ui_font((cell*0.43).min(17.0)),
        TextColor(Color::srgb(0.98,0.85,0.60)),
        Transform::from_translation(center.extend(1.1)),
    ));
}

fn capture(
    mut commands: Commands,
    mut frame: Local<u32>,
    mut start: Local<Option<std::time::Instant>>,
    mut pilot: ResMut<Pilot>,
    mut table: ResMut<Table>,
    mut exit: MessageWriter<AppExit>,
    pending: Query<(), With<bevy::render::view::screenshot::Screenshot>>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let dir = std::path::Path::new("target/qa/geometry-storage");
    *frame += 1;
    match *frame {
        1 => pilot.original_tiles = true,
        25 | 110 => *start = Some(std::time::Instant::now()),
        85 | 170 => {
            if let Some(begin) = start.take() {
                info!(
                    "Geometry baseline={} 60 frames in {:?}",
                    pilot.original_tiles,
                    begin.elapsed()
                );
            }
        }
        95 => pilot.original_tiles = false,
        180 => pilot.study.apply(&mut table.session, Action::Toggle),
        195 => pilot.study.apply(&mut table.session, Action::Secret),
        210 => pilot.study.apply(&mut table.session, Action::Remove),
        225 => pilot.study.apply(&mut table.session, Action::Fog),
        240 => {
            pilot.start = Some(CellPos::new(6, 6));
            pilot.preview = Tower::drag(CellPos::new(6, 6), CellPos::new(10, 6));
        }
        260 => {
            pilot.start = None;
            if let Some(tower) = pilot.preview.take() {
                for action in [
                    Action::Build(tower),
                    Action::Fog,
                    Action::Secret,
                    Action::Break,
                ] {
                    pilot.study.apply(&mut table.session, action);
                }
                if let Err(error) = pilot.study.save(&table.session, dir) {
                    error!(%error,"Pilot save failed");
                    exit.write(AppExit::error());
                }
            }
        }
        275 => pilot
            .study
            .apply(&mut table.session, Action::Build(Tower::default())),
        290 => {
            if let Err(error) = pilot.study.load(&mut table.session, dir) {
                error!(%error,"Pilot load failed");
                exit.write(AppExit::error());
            } else {
                info!("Geometry checkpoint loaded");
            }
        }
        315.. if pending.is_empty() => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
    let label = match *frame {
        90 => "baseline",
        175 => "tower",
        190 => "open",
        205 => "secret",
        220 => "wall",
        235 => "fog",
        250 => "draft",
        270 => "saved",
        285 => "reset",
        305 => "loaded",
        _ => return,
    };
    for (camera, name) in [
        (Screenshot::primary_window(), "gm"),
        (Screenshot::window(table.window), "table"),
    ] {
        commands.spawn(camera).observe(save_to_disk(format!(
            "target/qa/geometry-{label}-{name}.png"
        )));
    }
}
