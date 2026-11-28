//! The start menu and the scene registry in the GM window: what they hold, the mouse and
//! keys on them, opening a scene in the editor and saving it back. Layouts and rules come
//! from `table-core`; `library_draw` draws them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, TryRecvError};

use bevy::camera::visibility::RenderLayers;
use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::window::{
    CursorIcon, FileDragAndDrop, PrimaryWindow, SystemCursorIcon, WindowCloseRequested,
};
use table_core::demo::demo_tavern;
use table_core::grid::GridSize;
use table_core::light::LightLevel;
use table_core::menu::Command;
use table_core::registry::{SceneEntry, file_name_for, filtered, parse_tags};
use table_core::scene::{Scene, ThemeId};
use table_core::screens::{
    Autosave, RegistryButton, RegistryMode, StartItem, TileAction, dialog_rects,
    documents_candidates, edit_text, header_buttons, hit, menu_rects, registry_dir, start_buttons,
    tile_actions, tiles_layout,
};
use table_core::store::{
    TRASH, import_scene, load_registry, restore_scene, save_scene, trash_scene,
};

use super::{GmCamera, TABLE_LAYER, Table, open_scene};
use crate::textures::Pack;

/// The start menu and the registry are drawn on this layer, which the GM camera sees only
/// while no scene is open.
pub(crate) const SCREEN_LAYER: usize = 2;
/// Size of a new scene in cells: a room of 150 by 100 feet.
const NEW_SCENE: (u32, u32) = (30, 20);
/// Pixels scrolled by one notch of the mouse wheel.
const WHEEL_LINE: f32 = 60.0;

/// What the GM window shows.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Screen {
    #[default]
    Start,
    Registry,
    Edit,
}

/// A question over the registry that waits for an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Dialog {
    Delete { file: String, name: String },
    Rename { file: String, text: String },
    Tags { file: String, text: String },
}

/// What the mouse is over, so it can be lit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hover {
    Start(StartItem),
    Button(RegistryButton),
    Tile(usize),
    MenuItem(usize),
    Answer(bool),
}

/// The registry's scenes and the state of its screen.
#[derive(Resource)]
pub(super) struct Library {
    pub dir: PathBuf,
    pub scenes: Vec<(SceneEntry, Scene)>,
    pub trash: Vec<(SceneEntry, Scene)>,
    pub search: String,
    pub scroll: f32,
    pub in_trash: bool,
    /// The tile menu: which scene, and where it opened.
    pub menu: Option<(String, Vec2)>,
    pub dialog: Option<Dialog>,
    pub hover: Option<Hover>,
    /// The last thing that happened, shown at the bottom: imports, errors.
    pub notice: Option<String>,
    /// Scene pictures by file; trashed ones under `trash/file`.
    pub previews: HashMap<String, Handle<Image>>,
    /// The file of the scene open in the editor, and how it was last written.
    pub open: Option<String>,
    saved_copy: Option<Scene>,
    autosave: Autosave,
    /// Files chosen in the system's open dialog, which runs on its own thread.
    picker: Option<Mutex<Receiver<Vec<PathBuf>>>>,
}

impl Library {
    fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            scenes: Vec::new(),
            trash: Vec::new(),
            search: String::new(),
            scroll: 0.0,
            in_trash: false,
            menu: None,
            dialog: None,
            hover: None,
            notice: None,
            previews: HashMap::new(),
            open: None,
            saved_copy: None,
            autosave: Autosave::default(),
            picker: None,
        }
    }

    /// Reads the folder and the trash again; pictures are made anew when drawn.
    fn reload(&mut self) {
        let (scenes, errors) = load_registry(&self.dir);
        let (trash, _) = load_registry(&self.dir.join(TRASH));
        self.scenes = scenes;
        self.trash = trash;
        self.previews.clear();
        self.menu = None;
        if !errors.is_empty() {
            let list: Vec<String> = errors.iter().map(|(f, e)| format!("{f}: {e}")).collect();
            self.notice = Some(format!("Не прочитаны: {}", list.join("; ")));
        }
    }

    /// The scenes the screen shows, in order: the registry filtered by the search, or the
    /// trash.
    pub fn shown(&self, theme_names: &[String]) -> Vec<(&SceneEntry, &Scene)> {
        let list = if self.in_trash {
            &self.trash
        } else {
            &self.scenes
        };
        let entries: Vec<SceneEntry> = list.iter().map(|(e, _)| e.clone()).collect();
        let text = if self.in_trash { "" } else { &self.search };
        filtered(&entries, text, theme_names)
            .into_iter()
            .filter_map(|e| list.iter().find(|(x, _)| x.file == e.file))
            .map(|(e, s)| (e, s))
            .collect()
    }

    /// What the registry screen shows now.
    pub fn mode(&self) -> RegistryMode {
        if self.in_trash {
            RegistryMode::Trash
        } else {
            RegistryMode::Browse
        }
    }

    fn scene(&self, file: &str) -> Option<&Scene> {
        self.scenes
            .iter()
            .find(|(e, _)| e.file == file)
            .map(|(_, s)| s)
    }

    fn taken(&self) -> Vec<String> {
        self.scenes.iter().map(|(e, _)| e.file.clone()).collect()
    }
}

/// The theme names of the pack, for searching by theme.
pub(super) fn theme_names(pack: Option<&Pack>) -> Vec<String> {
    pack.map(|p| p.def.themes.iter().map(|t| t.name.clone()).collect())
        .unwrap_or_default()
}

/// Documents, found from the environment; the program's folder when there is none.
fn documents() -> PathBuf {
    let candidates = documents_candidates(cfg!(windows), |name| std::env::var(name).ok());
    candidates
        .iter()
        .find(|dir| dir.is_dir())
        .or(candidates.first())
        .cloned()
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Reads the registry at start. An empty one gets the demo tavern, so there is something to
/// open. Also hangs the black cover over the table, shown until a scene is open.
pub(super) fn setup_library(mut commands: Commands) {
    let mut library = Library::new(registry_dir(documents()));
    library.reload();
    if library.scenes.is_empty() && library.trash.is_empty() {
        let demo = demo_tavern();
        let file = file_name_for(&demo.name, &[]);
        match save_scene(&library.dir, &file, &demo) {
            Ok(()) => library.reload(),
            Err(e) => library.notice = Some(format!("Папка сцен недоступна: {e}")),
        }
    }
    info!("scene registry: {}", library.dir.display());
    commands.insert_resource(library);
    commands.spawn((
        TableCover,
        Sprite::from_color(Color::BLACK, Vec2::splat(100_000.0)),
        Transform::from_xyz(0.0, 0.0, 50.0),
        RenderLayers::layer(TABLE_LAYER),
    ));
}

/// Black over the whole table while the GM picks a scene.
#[derive(Component)]
pub(super) struct TableCover;

/// The GM camera sees the map or the menus, and the table is covered outside the editor.
pub(super) fn show_screen(
    screen: Res<Screen>,
    mut cameras: Query<&mut RenderLayers, With<GmCamera>>,
    mut covers: Query<&mut Visibility, With<TableCover>>,
) {
    if !screen.is_changed() {
        return;
    }
    let layer = if *screen == Screen::Edit {
        0
    } else {
        SCREEN_LAYER
    };
    for mut layers in &mut cameras {
        *layers = RenderLayers::layer(layer);
    }
    for mut visibility in &mut covers {
        *visibility = if *screen == Screen::Edit {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
}

/// A hand over what can be clicked, an arrow elsewhere.
fn set_cursor(commands: &mut Commands, window: Entity, current: Option<&CursorIcon>, hand: bool) {
    let wanted = CursorIcon::System(if hand {
        SystemCursorIcon::Pointer
    } else {
        SystemCursorIcon::Default
    });
    if current != Some(&wanted) {
        commands.entity(window).insert(wanted);
    }
}

fn set_hover(library: &mut ResMut<Library>, hover: Option<Hover>) {
    if library.hover != hover {
        library.hover = hover;
    }
}

/// The start menu: the editor opens the registry, import opens it with the file dialog.
pub(super) fn start_input(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    mut screen: ResMut<Screen>,
    mut library: ResMut<Library>,
    gm_windows: Query<(Entity, &Window, Option<&CursorIcon>), With<PrimaryWindow>>,
) {
    let Ok((entity, window, icon)) = gm_windows.single() else {
        return;
    };
    // The click that brought this screen up belongs to the one before.
    if screen.is_changed() {
        return;
    }
    let item = window
        .cursor_position()
        .and_then(|c| hit(&start_buttons(window.width(), window.height()), c.x, c.y))
        .filter(|i| i.enabled());
    set_hover(&mut library, item.map(Hover::Start));
    set_cursor(&mut commands, entity, icon, item.is_some());
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    match item {
        Some(StartItem::Editor) => *screen = Screen::Registry,
        Some(StartItem::Import) => {
            *screen = Screen::Registry;
            start_picker(&mut library);
        }
        Some(StartItem::Session) | None => {}
    }
}

/// Opens the system's dialog for choosing scene files, without stopping the window.
fn start_picker(library: &mut Library) {
    if library.picker.is_some() {
        return;
    }
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let files = rfd::FileDialog::new()
            .set_title("Импорт сцен")
            .add_filter("Сцена", &["ron"])
            .pick_files()
            .unwrap_or_default();
        let _ = send.send(files);
    });
    library.picker = Some(Mutex::new(receive));
}

/// Copies scene files into the registry after checking them, and says what came in.
fn import_files(library: &mut Library, files: &[PathBuf]) {
    if files.is_empty() {
        return;
    }
    let mut added = Vec::new();
    let mut refused = Vec::new();
    for path in files {
        match import_scene(&library.dir, path) {
            Ok(name) => added.push(name),
            Err(e) => refused.push(format!("{}: {e}", file_label(path))),
        }
    }
    library.reload();
    library.in_trash = false;
    let mut notice = Vec::new();
    if !added.is_empty() {
        notice.push(format!("Добавлено: {}", added.join(", ")));
    }
    if !refused.is_empty() {
        notice.push(format!("Не подошли: {}", refused.join("; ")));
    }
    library.notice = Some(notice.join(". "));
}

fn file_label(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The keys typed into the search or a dialog's field; Enter and Esc answer a dialog.
fn type_keys(
    library: &mut ResMut<Library>,
    keys: &mut MessageReader<KeyboardInput>,
) -> Option<bool> {
    let mut answer = None;
    for key in keys.read() {
        if key.state != ButtonState::Pressed {
            continue;
        }
        let backspace = key.key_code == KeyCode::Backspace;
        match key.key_code {
            KeyCode::Enter | KeyCode::NumpadEnter if library.dialog.is_some() => {
                answer = Some(true);
            }
            KeyCode::Escape => {
                if library.dialog.is_some() {
                    answer = Some(false);
                } else if library.menu.is_some() {
                    library.menu = None;
                } else if library.in_trash {
                    library.in_trash = false;
                } else if !library.search.is_empty() {
                    library.search.clear();
                }
            }
            _ => {
                let typed = key.text.as_deref().unwrap_or("");
                if typed.is_empty() && !backspace {
                    continue;
                }
                match library.dialog.as_mut() {
                    Some(Dialog::Rename { text, .. } | Dialog::Tags { text, .. }) => {
                        edit_text(text, typed, backspace);
                    }
                    Some(Dialog::Delete { .. }) => {}
                    None => {
                        edit_text(&mut library.search, typed, backspace);
                        library.scroll = 0.0;
                    }
                }
            }
        }
    }
    answer
}

/// Does what the dialog asked, if the answer is yes, and closes it.
fn answer_dialog(library: &mut Library, yes: bool) {
    let Some(dialog) = library.dialog.take() else {
        return;
    };
    if !yes {
        return;
    }
    let dir = library.dir.clone();
    let result = match dialog {
        Dialog::Delete { file, name } => {
            trash_scene(&dir, &file).map(|()| format!("«{name}» в корзине; вернуть можно оттуда"))
        }
        Dialog::Rename { file, text } => {
            let name = text.trim().to_owned();
            match library.scene(&file).cloned() {
                Some(mut scene) if !name.is_empty() => {
                    scene.name.clone_from(&name);
                    save_scene(&dir, &file, &scene).map(|()| format!("Теперь «{name}»"))
                }
                _ => return,
            }
        }
        Dialog::Tags { file, text } => match library.scene(&file).cloned() {
            Some(mut scene) => {
                scene.tags = parse_tags(&text);
                save_scene(&dir, &file, &scene).map(|()| "Теги сохранены".to_owned())
            }
            None => return,
        },
    };
    library.reload();
    library.notice = Some(result.unwrap_or_else(|e| format!("Не вышло: {e}")));
}

/// Opens a scene of the registry in the editor.
fn open_in_editor(
    library: &mut Library,
    file: &str,
    table: &mut Table,
    images: &mut Assets<Image>,
    screen: &mut Screen,
) {
    let Some(scene) = library.scene(file).cloned() else {
        return;
    };
    library.open = Some(file.to_owned());
    library.saved_copy = Some(scene.clone());
    library.autosave = Autosave::default();
    library.menu = None;
    open_scene(table, images, scene);
    *screen = Screen::Edit;
}

/// Makes an empty scene under a free name, saves it and opens it.
fn new_scene(
    library: &mut Library,
    table: &mut Table,
    images: &mut Assets<Image>,
    screen: &mut Screen,
) {
    let Ok(grid) = GridSize::new(NEW_SCENE.0, NEW_SCENE.1) else {
        return;
    };
    let file = file_name_for("Новая сцена", &library.taken());
    let mut scene = Scene::new(file.clone(), grid, ThemeId(0));
    // A new scene is built in the open; the GM hides parts of it for the players later.
    scene.fog_mut().set_all(grid, true);
    scene.ambient = LightLevel::Bright;
    if let Err(e) = save_scene(&library.dir, &file, &scene) {
        library.notice = Some(format!("Не вышло создать сцену: {e}"));
        return;
    }
    library.reload();
    open_in_editor(library, &file, table, images, screen);
}

/// Does a tile menu action on a scene.
fn tile_action(
    library: &mut Library,
    action: TileAction,
    file: &str,
    table: Option<&mut Table>,
    images: &mut Assets<Image>,
    screen: &mut Screen,
) {
    library.menu = None;
    let file = file.to_owned();
    let scene = library.scene(&file).cloned();
    match action {
        TileAction::Open => {
            if let Some(table) = table {
                open_in_editor(library, &file, table, images, screen);
            }
        }
        TileAction::Rename => {
            if let Some(scene) = scene {
                library.dialog = Some(Dialog::Rename {
                    file,
                    text: scene.name,
                });
            }
        }
        TileAction::Tags => {
            if let Some(scene) = scene {
                let text = scene.tags.join(", ");
                library.dialog = Some(Dialog::Tags { file, text });
            }
        }
        TileAction::Delete => {
            if let Some(scene) = scene {
                library.dialog = Some(Dialog::Delete {
                    file,
                    name: scene.name,
                });
            }
        }
        TileAction::Restore => {
            library.notice = Some(match restore_scene(&library.dir, &file) {
                Ok(name) => format!("«{name}» снова в реестре"),
                Err(e) => format!("Не вышло вернуть: {e}"),
            });
            library.reload();
            if library.trash.is_empty() {
                library.in_trash = false;
            }
        }
    }
}

/// What lies under the mouse on the registry screen, top layer first.
fn registry_hover(library: &Library, window: &Window, cursor: Vec2, count: usize) -> Option<Hover> {
    let (w, h) = (window.width(), window.height());
    if library.dialog.is_some() {
        let (_, answers) = dialog_rects(w, h);
        return hit(&answers, cursor.x, cursor.y).map(Hover::Answer);
    }
    if let Some((_, at)) = &library.menu {
        let actions = tile_actions(library.in_trash);
        let rects = menu_rects(at.x, at.y, actions.len(), w, h);
        return rects
            .iter()
            .position(|r| r.contains(cursor.x, cursor.y))
            .map(Hover::MenuItem);
    }
    let trash = library.trash.len();
    let buttons: Vec<_> = header_buttons(w, library.mode(), trash)
        .into_iter()
        .map(|(b, _, r)| (b, r))
        .collect();
    hit(&buttons, cursor.x, cursor.y)
        .map(Hover::Button)
        .or_else(|| {
            tiles_layout(w, h, count, library.scroll)
                .at(cursor.x, cursor.y)
                .map(Hover::Tile)
        })
}

/// The registry screen: typing searches, the wheel scrolls, a click opens a scene, the right
/// button opens a tile's menu, files dropped on the window are imported.
#[allow(clippy::too_many_arguments)]
pub(super) fn registry_input(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    mut keys: MessageReader<KeyboardInput>,
    mut wheel: MessageReader<MouseWheel>,
    mut dropped: MessageReader<FileDragAndDrop>,
    mut screen: ResMut<Screen>,
    mut library: ResMut<Library>,
    mut table: Option<ResMut<Table>>,
    mut images: ResMut<Assets<Image>>,
    pack: Option<Res<Pack>>,
    gm_windows: Query<(Entity, &Window, Option<&CursorIcon>), With<PrimaryWindow>>,
) {
    let Ok((entity, window, icon)) = gm_windows.single() else {
        return;
    };
    // The click that brought this screen up belongs to the one before.
    if screen.is_changed() {
        keys.clear();
        wheel.clear();
        return;
    }
    let files: Vec<PathBuf> = dropped
        .read()
        .filter_map(|d| match d {
            FileDragAndDrop::DroppedFile { path_buf, .. } => Some(path_buf.clone()),
            _ => None,
        })
        .collect();
    import_files(&mut library, &files);
    poll_picker(&mut library);
    if let Some(yes) = type_keys(&mut library, &mut keys) {
        answer_dialog(&mut library, yes);
    }
    let themes = theme_names(pack.as_deref());
    let shown: Vec<String> = library
        .shown(&themes)
        .iter()
        .map(|(e, _)| e.file.clone())
        .collect();
    let (w, h) = (window.width(), window.height());
    let delta: f32 = wheel
        .read()
        .map(|m| match m.unit {
            MouseScrollUnit::Line => m.y * WHEEL_LINE,
            MouseScrollUnit::Pixel => m.y,
        })
        .sum();
    if delta != 0.0 && library.dialog.is_none() {
        let scroll = tiles_layout(w, h, shown.len(), library.scroll - delta).scroll;
        if (scroll - library.scroll).abs() > f32::EPSILON {
            library.scroll = scroll;
            library.menu = None;
        }
    }
    let Some(cursor) = window.cursor_position() else {
        set_hover(&mut library, None);
        return;
    };
    let hover = registry_hover(&library, window, cursor, shown.len());
    set_hover(&mut library, hover);
    set_cursor(&mut commands, entity, icon, hover.is_some());
    let table = table.as_deref_mut();
    if mouse.just_pressed(MouseButton::Right) && library.dialog.is_none() {
        library.menu = match hover {
            Some(Hover::Tile(i)) => shown.get(i).map(|f| (f.clone(), cursor)),
            _ => None,
        };
    } else if mouse.just_pressed(MouseButton::Left) {
        registry_click(&mut library, hover, &shown, table, &mut images, &mut screen);
    }
}

/// A left click on the registry screen.
fn registry_click(
    library: &mut Library,
    hover: Option<Hover>,
    shown: &[String],
    table: Option<&mut Table>,
    images: &mut Assets<Image>,
    screen: &mut Screen,
) {
    match hover {
        Some(Hover::Answer(yes)) => answer_dialog(library, yes),
        Some(Hover::MenuItem(i)) => {
            let action = tile_actions(library.in_trash).get(i).copied();
            if let (Some(action), Some((file, _))) = (action, library.menu.clone()) {
                tile_action(library, action, &file, table, images, screen);
            }
        }
        Some(Hover::Button(button)) => match button {
            RegistryButton::NewScene => {
                if let Some(table) = table {
                    new_scene(library, table, images, screen);
                }
            }
            RegistryButton::Import => start_picker(library),
            RegistryButton::Trash => {
                library.in_trash = true;
                library.scroll = 0.0;
            }
            RegistryButton::Back => {
                if library.in_trash {
                    library.in_trash = false;
                    library.scroll = 0.0;
                } else {
                    *screen = Screen::Start;
                }
            }
        },
        Some(Hover::Tile(i)) => {
            if let Some(file) = shown.get(i) {
                let action = if library.in_trash {
                    TileAction::Restore
                } else {
                    TileAction::Open
                };
                tile_action(library, action, file, table, images, screen);
            }
        }
        Some(Hover::Start(_)) => {}
        // A click beside the menu closes it; one beside a dialog leaves it open.
        None => library.menu = None,
    }
}

/// Imports what the file dialog chose, once it is closed.
fn poll_picker(library: &mut Library) {
    let got = match library
        .picker
        .as_ref()
        .map(|p| p.lock().map(|r| r.try_recv()))
    {
        Some(Ok(Ok(files))) => Some(files),
        Some(Ok(Err(TryRecvError::Empty))) | None => return,
        Some(Ok(Err(TryRecvError::Disconnected)) | Err(_)) => Some(Vec::new()),
    };
    library.picker = None;
    if let Some(files) = got {
        import_files(library, &files);
    }
}

/// Writes the open scene a while after it changed, at once on Ctrl+S, before going back to
/// the registry and when the window is closed.
pub(super) fn autosave(
    time: Res<Time>,
    mut closing: MessageReader<WindowCloseRequested>,
    mut table: ResMut<Table>,
    mut library: ResMut<Library>,
    mut screen: ResMut<Screen>,
) {
    let now = time.elapsed_secs_f64();
    if table.is_changed() && library.saved_copy.as_ref() != Some(&table.scene) {
        library.autosave.changed(now);
    }
    let wants = table.bypass_change_detection().wants.take();
    let closing = closing.read().count() > 0;
    let now_please = wants.is_some() || closing;
    let mut written = true;
    if library.autosave.pending() && (now_please || library.autosave.due(now)) {
        written = write_open_scene(&mut library, &mut table);
    }
    // A scene that could not be written stays open, with the reason in the status line.
    if wants == Some(Command::ToRegistry) && written {
        library.open = None;
        library.saved_copy = None;
        library.reload();
        *screen = Screen::Registry;
    }
}

/// Writes the open scene to its file; false when that failed.
fn write_open_scene(library: &mut Library, table: &mut Table) -> bool {
    let Some(file) = library.open.clone() else {
        library.autosave.saved();
        return true;
    };
    match save_scene(&library.dir, &file, &table.scene) {
        Ok(()) => {
            library.saved_copy = Some(table.scene.clone());
            library.autosave.saved();
            library.previews.remove(&file);
            if table.save_note.is_some() {
                table.save_note = None;
            }
            true
        }
        Err(e) => {
            warn!("scene not saved: {e}");
            // Tried again after the next change, or the next Ctrl+S.
            library.autosave.saved();
            table.save_note = Some(e.to_string());
            false
        }
    }
}
