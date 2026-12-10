//! Loads a scene image and presents the GM's crop on the player display.

use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use table_core::art::image_marker;
use table_core::files::{campaign_to_ron, scene_to_ron};
use table_core::handouts::{HandoutId, HandoutKind, HandoutPicture};
use table_core::image_board::{
    ImageBoard, ImageFrame, ImageView, MAX_IMAGE_BYTES, MAX_IMAGE_SIDE, supported_size,
};
use table_core::toolbar::{BarLayout, label_width};

use super::handouts;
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
    picture: Option<Arc<Picture>>,
    source: Option<HandoutMode>,
    placing_party: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HandoutMode {
    id: HandoutId,
    preparing: bool,
    is_map: bool,
}

struct ActiveHandout<'a> {
    mode: HandoutMode,
    file: &'a str,
    scene: table_core::campaign::CampaignSceneId,
    picture: HandoutPicture<'a>,
}

fn active_handout<'a>(table: &Table, library: &'a Library) -> Option<ActiveHandout<'a>> {
    let Some(Opened::Campaign { file, id: scene }) = library.open.as_ref() else {
        return None;
    };
    let (id, preparing) = library.handouts.preparing.map_or_else(
        || table.session.active_handout().map(|id| (id, false)),
        |id| Some((id, true)),
    )?;
    let collection = handouts::campaign(library, file)?.handouts();
    Some(ActiveHandout {
        mode: HandoutMode {
            id,
            preparing,
            is_map: collection.card(id)?.kind() == HandoutKind::Map,
        },
        file,
        scene: *scene,
        picture: collection.picture(*scene, id)?,
    })
}

pub(super) struct Picture {
    bytes: Arc<[u8]>,
    pub(super) size: [u32; 2],
    pub(super) texture: Option<Handle<Image>>,
}

impl Picture {
    pub(super) fn matches(&self, board: &ImageBoard) -> bool {
        Arc::ptr_eq(&board.shared_bytes(), &self.bytes) && self.size == board.size()
    }
}

/// A viewer owns the texture. The lookup table only links simultaneous viewers.
#[derive(Resource, Default)]
pub(super) struct SharedPictures(Vec<std::sync::Weak<Picture>>);

impl SharedPictures {
    pub(super) fn get(&mut self, images: &mut Assets<Image>, board: &ImageBoard) -> Arc<Picture> {
        self.0.retain(|entry| entry.strong_count() > 0);
        if let Some(picture) = self
            .0
            .iter()
            .filter_map(std::sync::Weak::upgrade)
            .find(|p| p.matches(board))
        {
            return picture;
        }
        let texture = decode(board.bytes())
            .ok()
            .filter(|(size, _)| *size == board.size())
            .map(|(_, image)| images.add(image));
        let picture = Arc::new(Picture {
            bytes: board.shared_bytes(),
            size: board.size(),
            texture,
        });
        self.0.push(Arc::downgrade(&picture));
        picture
    }
}

#[derive(Clone, Copy)]
enum Action {
    Back,
    Load,
    Fit,
    Curtain,
    Remove,
    Browse,
    SaveFrame,
    PlaceParty,
}

struct Controls {
    buttons: Vec<(Action, &'static str)>,
    bar: BarLayout,
    top: f32,
    size: Vec2,
}

impl Controls {
    fn new(window: &Window, table: &Table, state: &Presentation) -> Self {
        let buttons = if let Some(mode) = state.source {
            Self::handout_buttons(table, mode, state.placing_party)
        } else {
            Self::legacy_buttons(table, state)
        };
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

    fn handout_buttons(
        table: &Table,
        mode: HandoutMode,
        placing_party: bool,
    ) -> Vec<(Action, &'static str)> {
        let mut buttons = vec![(
            Action::Back,
            if mode.preparing {
                crate::tr!("К материалам сцены", "Back to scene handouts")
            } else {
                crate::tr!("Вернуться к карте", "Return to map")
            },
        )];
        buttons.push((Action::Fit, crate::tr!("По размеру окна", "Fit to window")));
        if mode.preparing {
            buttons.push((
                Action::SaveFrame,
                crate::tr!("Сохранить начальный кадр", "Save initial frame"),
            ));
        } else {
            buttons.push((
                Action::Browse,
                crate::tr!("Материалы кампании", "Campaign handouts"),
            ));
            buttons.push((Action::Curtain, curtain_label(table)));
            if mode.is_map {
                let label = if placing_party {
                    crate::tr!("Укажите место группы", "Click the party location")
                } else {
                    crate::tr!("Группа здесь", "Party is here")
                };
                buttons.push((Action::PlaceParty, label));
            }
        }
        buttons
    }

    fn legacy_buttons(table: &Table, state: &Presentation) -> Vec<(Action, &'static str)> {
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
            buttons.push((Action::Curtain, curtain_label(table)));
            buttons.push((
                Action::Remove,
                crate::tr!("Удалить изображение", "Remove image"),
            ));
        }
        buttons
    }

    fn point(&self, cursor: Vec2) -> Option<Vec2> {
        let point = cursor - Vec2::new(0.0, self.top);
        (point.cmpge(Vec2::ZERO).all() && point.cmplt(self.size).all()).then_some(point)
    }
}

fn curtain_label(table: &Table) -> &'static str {
    if table.session.curtain.is_closed() {
        crate::tr!("Показать игрокам", "Show players")
    } else {
        crate::tr!("Скрыть от игроков", "Hide from players")
    }
}

pub(super) fn decode(bytes: &[u8]) -> Result<([u32; 2], Image), String> {
    let rgba = decode_rgba(bytes)?;
    let size = [rgba.width(), rgba.height()];
    Ok((size, rgba_texture(size, rgba.into_raw())))
}

fn decode_rgba(bytes: &[u8]) -> Result<image::RgbaImage, String> {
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
    reader
        .decode()
        .map(image::DynamicImage::into_rgba8)
        .map_err(|e| e.to_string())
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

fn read_image(path: &Path) -> Result<Vec<u8>, String> {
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
    Ok(bytes)
}

fn load(path: &Path) -> Result<Loaded, String> {
    let bytes = read_image(path)?;
    let (size, texture) = decode(&bytes)?;
    Ok(Loaded {
        board: make_board(bytes, size)?,
        texture,
    })
}

pub(super) fn load_handout(path: &Path) -> Result<ImageBoard, String> {
    let bytes = read_image(path)?;
    let rgba = decode_rgba(&bytes)?;
    let board = make_board(bytes, [rgba.width(), rgba.height()])?;
    let _ = board.thumbnail(|| Some(make_thumbnail(rgba)));
    Ok(board)
}

fn make_board(bytes: Vec<u8>, size: [u32; 2]) -> Result<ImageBoard, String> {
    ImageBoard::new(bytes, size)
        .ok_or_else(|| crate::tr!("Пустое изображение", "Empty image").into())
}

fn make_thumbnail(rgba: image::RgbaImage) -> table_core::preview::Picture {
    let thumb = image::DynamicImage::ImageRgba8(rgba)
        .thumbnail(192, 128)
        .into_rgba8();
    table_core::preview::Picture {
        width: thumb.width(),
        height: thumb.height(),
        pixels: thumb.into_raw(),
    }
}

/// Older saved images prepare their thumbnail lazily on first display.
pub(super) fn thumbnail(board: &ImageBoard) -> Option<(Image, [u32; 2])> {
    let thumb = board.thumbnail(|| decode_rgba(board.bytes()).ok().map(make_thumbnail))?;
    let size = [thumb.width, thumb.height];
    Some((rgba_texture(size, thumb.pixels.clone()), size))
}

pub(super) fn image_dialog() -> rfd::FileDialog {
    rfd::FileDialog::new()
        .set_title(crate::tr!("Изображение для игроков", "Image for players"))
        .add_filter(
            crate::tr!("Изображения PNG и JPEG", "PNG and JPEG images"),
            &["png", "jpg", "jpeg"],
        )
}

fn choose_image(state: &mut Presentation) {
    if state.picker.is_some() {
        return;
    }
    let (send, receive) = channel();
    std::thread::spawn(move || {
        let chosen = image_dialog()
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
            state.picture = Some(Arc::new(Picture {
                bytes: board.shared_bytes(),
                size: board.size(),
                texture: Some(images.add(texture)),
            }));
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

fn sync_picture(
    state: &mut Presentation,
    board: Option<&ImageBoard>,
    images: &mut Assets<Image>,
    shared: &mut SharedPictures,
) {
    let Some(board) = board else {
        state.picture = None;
        return;
    };
    if state
        .picture
        .as_ref()
        .is_some_and(|picture| picture.matches(board))
    {
        return;
    }
    let picture = shared.get(images, board);
    if picture.texture.is_none() {
        state.notice = Some(
            crate::tr!(
                "Не удалось открыть сохранённое изображение",
                "Could not open the saved image"
            )
            .into(),
        );
    }
    state.picture = Some(picture);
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

fn save_handout_change(
    state: &mut Presentation,
    library: &mut Library,
    table: &Table,
    edit: impl FnOnce(
        &mut table_core::handouts::Handouts,
        table_core::campaign::CampaignSceneId,
        HandoutId,
    ) -> bool,
) {
    let Some(active) = active_handout(table, library) else {
        return;
    };
    let (file, scene, id) = (active.file.to_owned(), active.scene, active.mode.id);
    state.notice = match handouts::change_campaign(library, &file, |campaign| {
        edit(campaign.handouts_mut(), scene, id)
    }) {
        Ok(true) => Some(crate::tr!("Сохранено", "Saved").into()),
        Ok(false) => None,
        Err(error) => Some(crate::tr_format!(
            "Ошибка сохранения · {error}",
            "Save failed · {error}"
        )),
    };
}

fn perform(action: Action, state: &mut Presentation, table: &mut Table, library: &mut Library) {
    match action {
        Action::Back => match state.source {
            Some(mode) if mode.preparing => {
                library.handouts.preparing = None;
                handouts::open_for_scene(library, true);
            }
            Some(_) => table.session.return_from_handout(),
            None => table.session.apply(None, Command::ToggleImageBoard),
        },
        Action::Browse => handouts::open_for_scene(library, false),
        Action::SaveFrame => {
            let view = state.view;
            save_handout_change(state, library, table, |handouts, scene, id| {
                handouts.save_frame(scene, id, view)
            });
        }
        Action::PlaceParty => {
            state.placing_party = !state.placing_party;
            state.notice = None;
        }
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
    mut library: ResMut<Library>,
    gm: Query<(Entity, &Window, Option<&bevy::window::CursorIcon>), With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    mut state: ResMut<Presentation>,
    mut shared: ResMut<SharedPictures>,
    mut table: ResMut<Table>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    let active = *screen == Screen::Edit
        && (table.session.showing_image || library.handouts.preparing.is_some());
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
    let handout = active_handout(&table, &library);
    let source = handout.as_ref().map(|handout| handout.mode);
    let initial_view = handout.map_or_else(ImageView::default, |handout| handout.picture.view);
    let entering = !state.active || source != state.source || library.handouts.restart;
    if library.handouts.restart {
        library.handouts.restart = false;
    }
    if entering {
        *state = Presentation {
            active: true,
            source,
            view: initial_view,
            picture: state.picture.take(),
            ..default()
        };
    }
    if state.picker.is_some() {
        poll_image(&mut state, &mut table, &library, &mut images);
    }
    let board = active_handout(&table, &library)
        .map_or(table.session.scene.image_board.as_ref(), |handout| {
            Some(handout.picture.image)
        });
    sync_picture(&mut state, board, &mut images, &mut shared);
    if entering
        || !window.focused
        || library.dialog_captures_input()
        || library.scene_panel.captures_input()
        || library.handouts.panel.is_some()
        || library.handouts.closed_this_frame
        || library.audio_captures_input()
    {
        state.drag = None;
        wheel.clear();
        return;
    }
    let wanted = bevy::window::CursorIcon::System(bevy::window::SystemCursorIcon::Default);
    if icon.is_some_and(|icon| *icon != wanted) {
        commands.entity(entity).insert(wanted);
    }
    let ctrl = super::input::ctrl_active(&keys);
    if keys.just_pressed(KeyCode::Escape) {
        perform(Action::Back, &mut state, &mut table, &mut library);
        wheel.clear();
        return;
    }
    if ctrl && keys.just_pressed(KeyCode::KeyS) {
        table.session.apply(None, Command::SaveScene);
    }
    if source.is_none() && ctrl && keys.just_pressed(KeyCode::KeyZ) {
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
            &mut shared,
        );
    }
    if !source.is_some_and(|mode| mode.preparing)
        && keys.just_pressed(KeyCode::Space)
        && state.picture.as_ref().is_some_and(|p| p.texture.is_some())
    {
        perform(Action::Curtain, &mut state, &mut table, &mut library);
    }
    if keys.just_pressed(KeyCode::Home) {
        perform(Action::Fit, &mut state, &mut table, &mut library);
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
            perform(action, &mut state, &mut table, &mut library);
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
        if let Some(source) = source {
            handout_marks(
                &mut state,
                &mut library,
                &table,
                source,
                point,
                frame,
                &mouse,
            );
        } else {
            edit_markers(&mut table, point, frame, &mouse);
        }
    }
}

fn handout_marks(
    state: &mut Presentation,
    library: &mut Library,
    table: &Table,
    mode: HandoutMode,
    point: Vec2,
    frame: ImageFrame,
    mouse: &ButtonInput<MouseButton>,
) {
    let left = mouse.just_pressed(MouseButton::Left);
    let at = point.to_array();
    if mode.preparing {
        if left && let Some(pixel) = frame.pixel_at(at) {
            save_handout_change(state, library, table, |handouts, scene, id| {
                handouts.add_marker(scene, id, pixel)
            });
        } else if !left
            && let Some(handout) = active_handout(table, library)
            && let Some(index) = frame.marker_near(handout.picture.markers, at, MARK_DIAMETER / 2.0)
        {
            save_handout_change(state, library, table, |handouts, scene, id| {
                handouts.remove_marker(scene, id, index)
            });
        }
    } else if state.placing_party
        && left
        && let Some(pixel) = frame.pixel_at(at)
    {
        save_handout_change(state, library, table, |handouts, _, id| {
            handouts.place_party(id, pixel)
        });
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
        drawn: &Drawn,
        offset: Vec2,
        size: Vec2,
    ) {
        let Some(texture) = &picture.texture else {
            return;
        };
        let frame = drawn.view.frame(picture.size, size.to_array());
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
        for (index, &pixel) in drawn.markers.iter().enumerate() {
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
        if let Some(point) = drawn.party.and_then(|pixel| frame.marker_at(pixel)) {
            let center = offset + Vec2::from_array(point);
            self.sprite(
                commands,
                Sprite {
                    image: self.marker.clone(),
                    color: Color::srgb(0.42, 0.95, 1.0),
                    custom_size: Some(Vec2::splat(MARK_DIAMETER)),
                    ..default()
                },
                center,
                Z_BOARD + 2.4,
            );
            self.text(
                commands,
                "●",
                center,
                Z_BOARD + 2.6,
                Color::BLACK,
                Anchor::CENTER,
            );
        }
    }
}

#[derive(Debug, PartialEq)]
pub(super) struct Drawn {
    markers: Vec<[u32; 2]>,
    party: Option<[u32; 2]>,
    source: Option<HandoutMode>,
    placing_party: bool,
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
    library: Res<Library>,
    gm: Query<&Window, With<PrimaryWindow>>,
    windows: Query<&Window>,
    cameras: Query<&Transform, With<Camera2d>>,
    parts: Query<Entity, With<BoardPart>>,
    mut last: Local<Option<Drawn>>,
    mut marker: Local<Option<Handle<Image>>>,
    mut images: ResMut<Assets<Image>>,
) {
    if *screen != Screen::Edit
        || (!table.session.showing_image && library.handouts.preparing.is_none())
    {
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
    let active = active_handout(&table, &library);
    let players = (!active
        .as_ref()
        .is_some_and(|handout| handout.mode.preparing))
    .then(|| windows.get(table.window).ok())
    .flatten()
    .zip(cameras.get(table.camera).ok())
    .map(|(window, camera)| (Vec2::new(window.width(), window.height()), *camera));
    let controls = Controls::new(gm, &table, &state);
    let next = Drawn {
        markers: active.as_ref().map_or_else(
            || {
                table
                    .session
                    .scene
                    .image_board
                    .as_ref()
                    .map_or_else(Vec::new, |board| board.markers().to_vec())
            },
            |handout| handout.picture.markers.to_vec(),
        ),
        party: active.as_ref().and_then(|handout| handout.picture.party),
        source: state.source,
        placing_party: state.placing_party,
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
    if let Some(picture) = &state.picture {
        surface.contents(
            &mut commands,
            picture,
            &next,
            Vec2::new(0.0, controls.top),
            controls.size,
        );
        if !next.closed
            && let Some(players) = players
        {
            players.contents(&mut commands, picture, &next, Vec2::ZERO, players.size);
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
    let help = if let Some(mode) = drawn.source {
        if mode.preparing {
            crate::tr!(
                "ЛКМ / ПКМ — добавить / убрать метку · Колесо — масштаб · Средняя кнопка — сдвиг",
                "Left / right click to add / remove marker · Wheel to zoom · Middle drag to pan"
            )
        } else {
            crate::tr!(
                "Колесо — масштаб · Средняя кнопка — сдвиг",
                "Wheel to zoom · Middle drag to pan"
            )
        }
    } else if drawn.texture.is_some() {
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
