//! Loads a scene image and presents the GM's crop on the player display.

use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use table_core::art::image_marker;
use table_core::files::{campaign_to_ron, scene_to_ron};
use table_core::image_board::{
    ImageBoard, ImageFrame, ImageView, MAX_IMAGE_BYTES, MAX_IMAGE_SIDE, supported_size,
};
use table_core::toolbar::{BarLayout, label_width};

use super::library::{Library, Opened};
#[allow(clippy::wildcard_imports)]
use super::*;

const Z_BOARD: f32 = 30.0;
const FONT: f32 = 15.0;
const MARGIN: f32 = 10.0;
const FOOTER: f32 = 30.0;
const MARK_DIAMETER: f32 = 28.0;
const BACK: Color = Color::srgb(0.06, 0.06, 0.07);
const BUTTON: Color = Color::srgb(0.21, 0.19, 0.15);
const BUTTON_HOVER: Color = Color::srgb(0.34, 0.28, 0.18);
const MARK: Color = Color::srgb(1.0, 0.76, 0.30);

struct Loaded {
    board: ImageBoard,
    texture: Image,
}

type PickerResult = Result<Option<Loaded>, String>;

#[derive(Resource, Default)]
pub(super) struct Presentation {
    active: bool,
    view: ImageView,
    drag: Option<Vec2>,
    picker: Option<Mutex<Receiver<PickerResult>>>,
    notice: Option<String>,
    picture: Option<Picture>,
}

struct Picture {
    bytes: Arc<[u8]>,
    size: [u32; 2],
    texture: Option<Handle<Image>>,
}

#[derive(Clone, Copy)]
enum Action {
    Back,
    Load,
    Fit,
    Curtain,
    Remove,
}

struct Controls {
    buttons: Vec<(Action, &'static str)>,
    bar: BarLayout,
    top: f32,
    size: Vec2,
}

impl Controls {
    fn new(window: &Window, table: &Table, state: &Presentation) -> Self {
        let mut buttons = vec![
            (Action::Back, crate::tr!("К сцене", "Back to scene")),
            (
                Action::Load,
                if state.picker.is_some() {
                    crate::tr!("Загрузка…", "Loading…")
                } else {
                    crate::tr!("Загрузить изображение", "Load image")
                },
            ),
        ];
        if table.session.scene.image_board.is_some() {
            buttons.push((Action::Fit, crate::tr!("По размеру окна", "Fit to window")));
            buttons.push((
                Action::Curtain,
                if table.session.curtain.is_closed() {
                    crate::tr!("Показать игрокам", "Show players")
                } else {
                    crate::tr!("Скрыть от игроков", "Hide from players")
                },
            ));
            buttons.push((
                Action::Remove,
                crate::tr!("Удалить изображение", "Remove image"),
            ));
        }
        let widths: Vec<_> = buttons
            .iter()
            .map(|(_, label)| label_width(label, FONT))
            .collect();
        let bar = BarLayout::place(
            &widths,
            &[],
            MARGIN,
            MARGIN,
            (window.width() - 2.0 * MARGIN).max(1.0),
        );
        let top = bar.height() + 2.0 * MARGIN;
        let size = Vec2::new(
            window.width().max(1.0),
            (window.height() - top - FOOTER).max(1.0),
        );
        Self {
            buttons,
            bar,
            top,
            size,
        }
    }

    fn point(&self, cursor: Vec2) -> Option<Vec2> {
        let point = cursor - Vec2::new(0.0, self.top);
        (point.cmpge(Vec2::ZERO).all() && point.cmplt(self.size).all()).then_some(point)
    }
}

fn decode(bytes: &[u8]) -> Result<([u32; 2], Image), String> {
    let format = image::guess_format(bytes).map_err(|e| e.to_string())?;
    if !matches!(format, image::ImageFormat::Png | image::ImageFormat::Jpeg) {
        return Err(crate::tr!("Выберите файл PNG или JPEG", "Choose a PNG or JPEG file").into());
    }
    let reader = || image::ImageReader::with_format(Cursor::new(bytes), format);
    let (w, h) = reader().into_dimensions().map_err(|e| e.to_string())?;
    if !supported_size([w, h]) {
        return Err(crate::tr!(
            "Допускается до 8192 пикселей по стороне и до 32 млн пикселей всего",
            "Maximum 8,192 pixels per side and 32 million pixels total"
        )
        .into());
    }
    let mut reader = reader();
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_SIDE);
    limits.max_image_height = Some(MAX_IMAGE_SIDE);
    reader.limits(limits);
    let rgba = reader.decode().map_err(|e| e.to_string())?.into_rgba8();
    Ok(([w, h], rgba_texture([w, h], rgba.into_raw())))
}

fn rgba_texture([width, height]: [u32; 2], pixels: Vec<u8>) -> Image {
    let mut texture = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    texture.sampler = ImageSampler::linear();
    texture
}

fn load(path: &Path) -> Result<Loaded, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.take((MAX_IMAGE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(crate::tr!(
            "Файл изображения должен быть до 12 МиБ",
            "The image file must be at most 12 MiB"
        )
        .into());
    }
    let (size, texture) = decode(&bytes)?;
    let board =
        ImageBoard::new(bytes, size).ok_or(crate::tr!("Пустое изображение", "Empty image"))?;
    Ok(Loaded { board, texture })
}

fn choose_image(state: &mut Presentation) {
    if state.picker.is_some() {
        return;
    }
    let (send, receive) = channel();
    std::thread::spawn(move || {
        let chosen = rfd::FileDialog::new()
            .set_title(crate::tr!("Изображение для игроков", "Image for players"))
            .add_filter(
                crate::tr!("Изображения PNG и JPEG", "PNG and JPEG images"),
                &["png", "jpg", "jpeg"],
            )
            .pick_file()
            .map(|path| load(&path))
            .transpose();
        let _ = send.send(chosen);
    });
    state.notice = None;
    state.picker = Some(Mutex::new(receive));
}

/// The image is embedded in the save. Check the whole document before accepting a replacement.
fn fits_save(library: &Library, scene: &Scene) -> Result<(), String> {
    let result = if let Some(Opened::Campaign { file, id }) = &library.open {
        let (_, campaign) = library
            .campaigns
            .iter()
            .find(|(name, _)| name == file)
            .ok_or(crate::tr!("Кампания недоступна", "Campaign is unavailable"))?;
        let mut campaign = campaign.clone();
        *campaign.scene_mut(*id).ok_or(crate::tr!(
            "Сцена кампании недоступна",
            "Campaign scene is unavailable"
        ))? = scene.clone();
        campaign_to_ron(&campaign)
    } else {
        scene_to_ron(scene)
    };
    result.map(|_| ()).map_err(|e| {
        crate::tr_format!(
            "Изображение не помещается в сохранение: {e}",
            "The image is too large to save: {e}"
        )
    })
}

fn poll_image(
    state: &mut Presentation,
    table: &mut ResMut<Table>,
    library: &Library,
    images: &mut Assets<Image>,
) {
    let Some(picker) = state.picker.as_mut() else {
        return;
    };
    let result = match picker.get_mut() {
        Ok(receiver) => match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Err(crate::tr!("Не удалось прочитать изображение", "Could not read image").into())
            }
        },
        Err(_) => {
            Err(crate::tr!("Не удалось прочитать изображение", "Could not read image").into())
        }
    };
    state.picker = None;
    let replacement = result.and_then(|loaded| {
        if let Some(loaded) = &loaded {
            let mut scene = table.session.scene.clone();
            scene.image_board = Some(loaded.board.clone());
            fits_save(library, &scene)?;
        }
        Ok(loaded)
    });
    match replacement {
        Ok(Some(Loaded { board, texture })) => {
            state.picture = Some(Picture {
                bytes: board.shared_bytes(),
                size: board.size(),
                texture: Some(images.add(texture)),
            });
            state.view = ImageView::default();
            table.session.begin_edit();
            table.session.scene.image_board = Some(board);
            table.session.finish_edit();
            table.session.curtain.close();
        }
        Ok(None) => {}
        Err(error) => {
            state.notice = Some(crate::tr_format!(
                "Ошибка загрузки · {error}",
                "Load failed · {error}"
            ));
        }
    }
}

fn sync_picture(state: &mut Presentation, board: Option<&ImageBoard>, images: &mut Assets<Image>) {
    let Some(board) = board else {
        state.picture = None;
        return;
    };
    let bytes = board.shared_bytes();
    if state
        .picture
        .as_ref()
        .is_some_and(|picture| Arc::ptr_eq(&bytes, &picture.bytes) && picture.size == board.size())
    {
        return;
    }
    let texture = match decode(&bytes) {
        Ok((size, image)) if size == board.size() => Some(images.add(image)),
        _ => {
            state.notice = Some(
                crate::tr!(
                    "Не удалось открыть сохранённое изображение",
                    "Could not open the saved image"
                )
                .into(),
            );
            None
        }
    };
    state.picture = Some(Picture {
        bytes,
        size: board.size(),
        texture,
    });
}

fn edit_markers(
    table: &mut Table,
    point: Vec2,
    frame: ImageFrame,
    mouse: &ButtonInput<MouseButton>,
) {
    let Some(board) = table.session.scene.image_board.as_ref() else {
        return;
    };
    let mut changed = board.clone();
    if mouse.just_pressed(MouseButton::Left) {
        if let Some(pixel) = frame.pixel_at(point.to_array()) {
            changed.add_marker(pixel);
        }
    } else if mouse.just_pressed(MouseButton::Right)
        && let Some(index) =
            frame.marker_near(board.markers(), point.to_array(), MARK_DIAMETER / 2.0)
    {
        changed.remove_marker(index);
    }
    if changed != *board {
        table.session.begin_edit();
        table.session.scene.image_board = Some(changed);
        table.session.finish_edit();
    }
}

fn perform(action: Action, state: &mut Presentation, table: &mut Table) {
    match action {
        Action::Back => table.session.apply(None, Command::ToggleImageBoard),
        Action::Load => choose_image(state),
        Action::Fit => state.view = ImageView::default(),
        Action::Curtain => table.session.apply(None, Command::ToggleCurtain),
        Action::Remove => {
            table.session.begin_edit();
            table.session.scene.image_board = None;
            table.session.finish_edit();
            table.session.curtain.close();
            state.notice = None;
            state.view = ImageView::default();
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(super) fn handle_input(
    screen: Res<Screen>,
    library: Res<Library>,
    gm: Query<(Entity, &Window, Option<&bevy::window::CursorIcon>), With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    mut state: ResMut<Presentation>,
    mut table: ResMut<Table>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    let active = *screen == Screen::Edit && table.session.showing_image;
    if !active {
        if state.active {
            *state = Presentation::default();
        }
        wheel.clear();
        return;
    }
    let Ok((entity, window, icon)) = gm.single() else {
        return;
    };
    let wanted = bevy::window::CursorIcon::System(bevy::window::SystemCursorIcon::Default);
    if icon.is_some_and(|icon| *icon != wanted) {
        commands.entity(entity).insert(wanted);
    }
    if !state.active {
        state.active = true;
        wheel.clear();
        return;
    }
    if state.picker.is_some() {
        poll_image(&mut state, &mut table, &library, &mut images);
    }
    sync_picture(
        &mut state,
        table.session.scene.image_board.as_ref(),
        &mut images,
    );
    if !window.focused || library.dialog.is_some() || library.scene_panel.captures_input() {
        state.drag = None;
        wheel.clear();
        return;
    }
    let ctrl = super::input::ctrl_active(&keys);
    if keys.just_pressed(KeyCode::Escape) {
        perform(Action::Back, &mut state, &mut table);
        wheel.clear();
        return;
    }
    if ctrl && keys.just_pressed(KeyCode::KeyS) {
        table.session.apply(None, Command::SaveScene);
    }
    if ctrl && keys.just_pressed(KeyCode::KeyZ) {
        let before = table
            .session
            .scene
            .image_board
            .as_ref()
            .map(ImageBoard::shared_bytes);
        table.session.apply(None, Command::Undo);
        let after = table
            .session
            .scene
            .image_board
            .as_ref()
            .map(ImageBoard::shared_bytes);
        if !matches!((before, after), (Some(a), Some(b)) if Arc::ptr_eq(&a, &b)) {
            state.view = ImageView::default();
            table.session.curtain.close();
        }
        state.notice = None;
        sync_picture(
            &mut state,
            table.session.scene.image_board.as_ref(),
            &mut images,
        );
    }
    if keys.just_pressed(KeyCode::Space)
        && state.picture.as_ref().is_some_and(|p| p.texture.is_some())
    {
        perform(Action::Curtain, &mut state, &mut table);
    }
    if keys.just_pressed(KeyCode::Home) {
        perform(Action::Fit, &mut state, &mut table);
    }
    let controls = Controls::new(window, &table, &state);
    let cursor = window.cursor_position();
    if mouse.just_pressed(MouseButton::Left)
        && let Some(index) = cursor.and_then(|p| controls.bar.at(p.x, p.y))
    {
        let (action, _) = controls.buttons[index];
        if !matches!(action, Action::Curtain)
            || state.picture.as_ref().is_some_and(|p| p.texture.is_some())
        {
            perform(action, &mut state, &mut table);
        }
        wheel.clear();
        return;
    }
    let Some((size, point)) = state.picture.as_ref().and_then(|picture| {
        picture.texture.as_ref()?;
        Some((picture.size, controls.point(cursor?)?))
    }) else {
        state.drag = None;
        wheel.clear();
        return;
    };
    for event in wheel.read().filter(|event| event.window == entity) {
        let step = match event.unit {
            MouseScrollUnit::Line => event.y,
            MouseScrollUnit::Pixel => event.y / 60.0,
        };
        state.view.zoom_at(
            size,
            controls.size.to_array(),
            point.to_array(),
            1.25_f32.powf(step.clamp(-8.0, 8.0)),
        );
    }
    let previous = state.drag;
    state.drag = mouse.pressed(MouseButton::Middle).then_some(point);
    if let (Some(previous), Some(current)) = (previous, state.drag) {
        state.view.pan(
            size,
            controls.size.to_array(),
            (current - previous).to_array(),
        );
    }
    if !mouse.pressed(MouseButton::Middle)
        && mouse.any_just_pressed([MouseButton::Left, MouseButton::Right])
    {
        let frame = state.view.frame(size, controls.size.to_array());
        edit_markers(&mut table, point, frame, &mouse);
    }
}

#[derive(Component)]
pub(super) struct BoardPart;

struct Surface<'a> {
    size: Vec2,
    camera: Transform,
    layer: usize,
    marker: &'a Handle<Image>,
}

impl Surface<'_> {
    fn at(&self, pos: Vec2, z: f32) -> Transform {
        let p = pos - self.size * 0.5;
        let offset = self.camera.rotation * Vec3::new(p.x, -p.y, 0.0);
        Transform {
            translation: self.camera.translation.truncate().extend(z) + offset,
            rotation: self.camera.rotation,
            ..default()
        }
    }

    fn sprite(&self, commands: &mut Commands, sprite: Sprite, center: Vec2, z: f32) {
        commands.spawn((
            BoardPart,
            sprite,
            self.at(center, z),
            RenderLayers::layer(self.layer),
        ));
    }

    fn text(
        &self,
        commands: &mut Commands,
        text: &str,
        center: Vec2,
        z: f32,
        color: Color,
        anchor: Anchor,
    ) {
        commands.spawn((
            BoardPart,
            Text2d::new(text),
            ui_font(FONT),
            TextColor(color),
            anchor,
            self.at(center, z),
            RenderLayers::layer(self.layer),
        ));
    }

    fn contents(
        &self,
        commands: &mut Commands,
        picture: &Picture,
        board: &ImageBoard,
        view: ImageView,
        offset: Vec2,
        size: Vec2,
    ) {
        let Some(texture) = &picture.texture else {
            return;
        };
        let frame = view.frame(board.size(), size.to_array());
        let min = Vec2::from_array(frame.screen_min);
        let max = Vec2::from_array(frame.screen_max);
        self.sprite(
            commands,
            Sprite {
                image: texture.clone(),
                rect: Some(Rect::from_corners(
                    Vec2::from_array(frame.source_min),
                    Vec2::from_array(frame.source_max),
                )),
                custom_size: Some(max - min),
                ..default()
            },
            offset + (min + max) * 0.5,
            Z_BOARD + 1.0,
        );
        for (index, &pixel) in board.markers().iter().enumerate() {
            let Some(point) = frame.marker_at(pixel) else {
                continue;
            };
            let center = offset + Vec2::from_array(point);
            self.sprite(
                commands,
                Sprite {
                    image: self.marker.clone(),
                    custom_size: Some(Vec2::splat(MARK_DIAMETER)),
                    ..default()
                },
                center,
                Z_BOARD + 2.0,
            );
            self.text(
                commands,
                &(index + 1).to_string(),
                center,
                Z_BOARD + 2.2,
                Color::BLACK,
                Anchor::CENTER,
            );
        }
    }
}

#[derive(Debug, PartialEq)]
pub(super) struct Drawn {
    board: Option<ImageBoard>,
    view: ImageView,
    gm_size: Vec2,
    players: Option<(Vec2, Transform)>,
    texture: Option<Handle<Image>>,
    hover: Option<usize>,
    pending: bool,
    closed: bool,
    notice: Option<String>,
    save_note: Option<String>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    mut commands: Commands,
    screen: Res<Screen>,
    table: Res<Table>,
    state: Res<Presentation>,
    gm: Query<&Window, With<PrimaryWindow>>,
    windows: Query<&Window>,
    cameras: Query<&Transform, With<Camera2d>>,
    parts: Query<Entity, With<BoardPart>>,
    mut last: Local<Option<Drawn>>,
    mut marker: Local<Option<Handle<Image>>>,
    mut images: ResMut<Assets<Image>>,
) {
    if *screen != Screen::Edit || !table.session.showing_image {
        if last.take().is_some() {
            for part in &parts {
                commands.entity(part).despawn();
            }
        }
        return;
    }
    let Ok(gm) = gm.single() else {
        return;
    };
    let players = windows
        .get(table.window)
        .ok()
        .zip(cameras.get(table.camera).ok())
        .map(|(window, camera)| (Vec2::new(window.width(), window.height()), *camera));
    let controls = Controls::new(gm, &table, &state);
    let next = Drawn {
        board: table.session.scene.image_board.clone(),
        view: state.view,
        gm_size: Vec2::new(gm.width(), gm.height()),
        players,
        texture: state.picture.as_ref().and_then(|p| p.texture.clone()),
        hover: gm.cursor_position().and_then(|p| controls.bar.at(p.x, p.y)),
        pending: state.picker.is_some(),
        closed: table.session.curtain.is_closed(),
        notice: state.notice.clone(),
        save_note: table.session.save_note.clone(),
    };
    if last.as_ref() == Some(&next) {
        return;
    }
    for part in &parts {
        commands.entity(part).despawn();
    }
    let marker = marker.get_or_insert_with(|| {
        let picture = image_marker();
        images.add(rgba_texture(
            [picture.width, picture.height],
            picture.pixels,
        ))
    });
    let surface = Surface {
        size: next.gm_size,
        camera: Transform::IDENTITY,
        layer: 0,
        marker,
    };
    let players = next.players.map(|(size, camera)| Surface {
        size,
        camera,
        layer: TABLE_LAYER,
        marker,
    });
    for target in std::iter::once(&surface).chain(players.as_ref()) {
        target.sprite(
            &mut commands,
            Sprite::from_color(BACK, target.size),
            target.size * 0.5,
            Z_BOARD,
        );
    }
    if let (Some(board), Some(picture)) = (&next.board, &state.picture) {
        surface.contents(
            &mut commands,
            picture,
            board,
            state.view,
            Vec2::new(0.0, controls.top),
            controls.size,
        );
        if !next.closed
            && let Some(players) = players
        {
            players.contents(
                &mut commands,
                picture,
                board,
                state.view,
                Vec2::ZERO,
                players.size,
            );
        }
    }
    draw_controls(&mut commands, &surface, &controls, &next);
    *last = Some(next);
}

fn draw_controls(
    commands: &mut Commands,
    surface: &Surface<'_>,
    controls: &Controls,
    drawn: &Drawn,
) {
    surface.sprite(
        commands,
        Sprite::from_color(BACK, Vec2::new(surface.size.x, controls.top)),
        Vec2::new(surface.size.x * 0.5, controls.top * 0.5),
        Z_BOARD + 3.0,
    );
    surface.sprite(
        commands,
        Sprite::from_color(BACK, Vec2::new(surface.size.x, FOOTER)),
        Vec2::new(surface.size.x * 0.5, surface.size.y - FOOTER * 0.5),
        Z_BOARD + 3.0,
    );
    for (i, (_, label)) in controls.buttons.iter().enumerate() {
        let r = controls.bar.rect(i);
        let center = Vec2::new(r.x + r.w * 0.5, r.y + r.h * 0.5);
        let color = if drawn.hover == Some(i) {
            BUTTON_HOVER
        } else {
            BUTTON
        };
        surface.sprite(
            commands,
            Sprite::from_color(color, Vec2::new(r.w, r.h)),
            center,
            Z_BOARD + 4.0,
        );
        surface.text(
            commands,
            label,
            center,
            Z_BOARD + 5.0,
            Color::WHITE,
            Anchor::CENTER,
        );
    }
    let help = if drawn.board.is_some() {
        crate::tr!(
            "ЛКМ — поставить метку · ПКМ — убрать метку · Колесо — масштаб · Средняя кнопка — сдвиг",
            "Left click to add marker · Right click to remove · Wheel to zoom · Middle drag to pan"
        )
    } else {
        crate::tr!(
            "Выберите карту, иллюстрацию или фотографию в формате PNG или JPEG",
            "Choose a map, illustration or photo in PNG or JPEG format"
        )
    };
    let detail = drawn.save_note.as_deref().or(drawn.notice.as_deref());
    surface.text(
        commands,
        detail.unwrap_or(help),
        Vec2::new(MARGIN, surface.size.y - FOOTER * 0.5),
        Z_BOARD + 5.0,
        if detail.is_some() { MARK } else { Color::WHITE },
        Anchor::CENTER_LEFT,
    );
}
