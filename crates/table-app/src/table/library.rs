//! The screens before the map in the GM window: the start menu, the scene registry, the
//! campaigns and a campaign's scenes. This holds what they show, the mouse and keys on them
//! and saving the open scene; `library_actions` does what their buttons ask and
//! `library_draw` draws them. Layouts and rules come from `table-core`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::Receiver;

use bevy::camera::visibility::RenderLayers;
use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::window::{
    CursorIcon, FileDragAndDrop, PrimaryWindow, SystemCursorIcon, WindowCloseRequested,
};
use table_core::campaign::{Campaign, CampaignSceneId};
use table_core::demo::starter::seed_library;
use table_core::grid::CellPos;
use table_core::menu::Command;
use table_core::nav::Nav;
use table_core::registry::{SceneEntry, TileRect, filtered};
use table_core::scene::Scene;
use table_core::screens::{
    Autosave, CampaignButton, EscapeStep, HEADER_HEIGHT, MARGIN, RegistryButton, RegistryMode,
    StartFocus, StartItem, TileAction, campaign_buttons, campaign_list_buttons,
    campaign_tile_actions, data_campaigns_dir, data_scenes_dir, dialog_rects_with_height,
    edit_text, escape_step, header_buttons, hit, menu_rects, start_buttons, tile_actions,
    tiles_below_header,
};
use table_core::store::{TRASH, load_registry};

use table_core::scene::FloorDetails;
use table_core::screens::{FloorAction, SceneField, floor_panel_buttons, new_scene_fields};

use super::library_actions::{
    answer_dialog, button_pressed, import_files, poll_picker, tile_pressed, write_open_scene,
};
use super::{GmCamera, TABLE_LAYER, Table};
use crate::textures::Pack;

/// The menus are drawn on this layer. The GM camera sees it instead of the map while no
/// scene is open, and over the map while a dialog asks something there.
pub(crate) const SCREEN_LAYER: usize = 2;
/// Pixels scrolled by one notch of the mouse wheel.
const WHEEL_LINE: f32 = 60.0;

/// What the GM window shows.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Screen {
    #[default]
    Start,
    Registry,
    Campaigns,
    Campaign,
    Edit,
}

impl From<Screen> for table_core::nav::Screen {
    fn from(screen: Screen) -> Self {
        match screen {
            Screen::Start => Self::Start,
            Screen::Registry => Self::Registry,
            Screen::Campaigns => Self::Campaigns,
            Screen::Campaign => Self::Campaign,
            Screen::Edit => Self::Edit,
        }
    }
}

impl From<table_core::nav::Screen> for Screen {
    fn from(screen: table_core::nav::Screen) -> Self {
        use table_core::nav::Screen as Core;
        match screen {
            Core::Start => Self::Start,
            Core::Registry => Self::Registry,
            Core::Campaigns => Self::Campaigns,
            Core::Campaign => Self::Campaign,
            Core::Edit => Self::Edit,
        }
    }
}

/// Runs a move of `table_core::nav::Nav` on the screen and the library's two modes, and
/// writes the result back. Returns what the move returned.
pub(super) fn navigate<R>(
    library: &mut Library,
    screen: &mut Screen,
    mv: impl FnOnce(&mut Nav) -> R,
) -> R {
    let mut nav = Nav {
        screen: (*screen).into(),
        in_trash: library.in_trash,
        picking: library.picking,
    };
    let out = mv(&mut nav);
    *screen = nav.screen.into();
    library.in_trash = nav.in_trash;
    library.picking = nav.picking;
    out
}

/// A question that waits for an answer: yes or no, or a line of text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Dialog {
    NewScene(NewScene),
    Floors(FloorPanel),
    FloorPreview,
    FloorValue {
        action: FloorAction,
        text: String,
        open_sky: bool,
        error: Option<String>,
    },
    DeleteScene {
        file: String,
        name: String,
    },
    RenameScene {
        file: String,
        text: String,
    },
    Tags {
        file: String,
        text: String,
    },
    NewCampaign {
        text: String,
    },
    RenameCampaign {
        file: String,
        text: String,
    },
    DeleteCampaign {
        file: String,
        name: String,
    },
    Players {
        text: String,
    },
    RenameCopy {
        id: CampaignSceneId,
        text: String,
    },
    RemoveCopy {
        id: CampaignSceneId,
        name: String,
    },
    Note {
        cell: CellPos,
        text: String,
    },
    StairPosition {
        cell: CellPos,
        feet: u64,
        text: String,
    },
    FloorPosition {
        cell: CellPos,
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct NewScene {
    pub size: String,
    pub ceiling: String,
    pub open_sky: bool,
    pub focus: SceneField,
    pub invalid: bool,
}

impl Default for NewScene {
    fn default() -> Self {
        Self {
            size: String::new(),
            ceiling: String::new(),
            open_sky: false,
            focus: SceneField::Size,
            invalid: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FloorPanel {
    pub floor: FloorDetails,
    pub table_name: String,
    pub gm_floor: usize,
    pub table_floor: usize,
    pub below: bool,
    pub above: bool,
    pub contour: bool,
}

impl FloorPanel {
    pub fn enabled(&self, action: FloorAction) -> bool {
        match action {
            FloorAction::Below | FloorAction::ToggleContour => self.below,
            FloorAction::Above => self.above,
            FloorAction::ShowOnTable => self.gm_floor != self.table_floor,
            FloorAction::Preview => self.below || self.above,
            _ => true,
        }
    }
}

impl Dialog {
    pub fn floor_panel(session: &table_core::session::Session) -> Self {
        Self::Floors(FloorPanel {
            floor: session.scene.floor().clone(),
            table_name: session.table_scene().floor().name.clone(),
            gm_floor: session.scene.active_floor(),
            table_floor: session.table_floor(),
            below: session.scene.adjacent_floor(false).is_some(),
            above: session.scene.adjacent_floor(true).is_some(),
            contour: session.show_lower_floor,
        })
    }

    pub fn rects(&self, w: f32, h: f32) -> (TileRect, [(bool, TileRect); 2]) {
        let height = match self {
            Self::NewScene(_) => 250.0,
            Self::Floors(_) => 373.0,
            Self::FloorPreview => 370.0,
            _ => 200.0,
        };
        dialog_rects_with_height(w, h, height)
    }

    fn scene_field(&mut self, field: SceneField) {
        match self {
            Self::NewScene(scene) => match field {
                SceneField::Size => scene.focus = field,
                SceneField::Ceiling if !scene.open_sky => scene.focus = field,
                SceneField::OpenSky => {
                    scene.open_sky = !scene.open_sky;
                    scene.focus = if scene.open_sky {
                        SceneField::Size
                    } else {
                        SceneField::Ceiling
                    };
                    scene.invalid = false;
                }
                SceneField::Ceiling => {}
            },
            Self::FloorValue {
                open_sky, error, ..
            } if field == SceneField::OpenSky => {
                *open_sky = !*open_sky;
                *error = None;
            }
            _ => {}
        }
    }

    pub fn ceiling_toggle(&self, r: TileRect) -> Option<(bool, TileRect)> {
        match self {
            Self::FloorValue {
                action: FloorAction::Ceiling,
                open_sky,
                ..
            } => {
                let (_, rect) = new_scene_fields(r)[2];
                Some((
                    *open_sky,
                    TileRect {
                        y: r.y + 58.0,
                        ..rect
                    },
                ))
            }
            _ => None,
        }
    }

    /// The line the GM types into, if the dialog has one.
    pub fn text(&self) -> Option<&String> {
        match self {
            Self::RenameScene { text, .. }
            | Self::FloorValue { text, .. }
            | Self::Tags { text, .. }
            | Self::NewCampaign { text }
            | Self::RenameCampaign { text, .. }
            | Self::Players { text }
            | Self::RenameCopy { text, .. }
            | Self::Note { text, .. }
            | Self::StairPosition { text, .. }
            | Self::FloorPosition { text, .. } => Some(text),
            Self::NewScene(_)
            | Self::Floors(_)
            | Self::FloorPreview
            | Self::DeleteScene { .. }
            | Self::DeleteCampaign { .. }
            | Self::RemoveCopy { .. } => None,
        }
    }

    fn text_mut(&mut self) -> Option<&mut String> {
        match self {
            Self::NewScene(scene) => {
                scene.invalid = false;
                if scene.focus == SceneField::Ceiling {
                    Some(&mut scene.ceiling)
                } else {
                    Some(&mut scene.size)
                }
            }
            Self::FloorValue {
                text,
                error,
                open_sky,
                ..
            } => {
                *error = None;
                (!*open_sky).then_some(text)
            }
            Self::RenameScene { text, .. }
            | Self::Tags { text, .. }
            | Self::NewCampaign { text }
            | Self::RenameCampaign { text, .. }
            | Self::Players { text }
            | Self::RenameCopy { text, .. }
            | Self::Note { text, .. }
            | Self::StairPosition { text, .. }
            | Self::FloorPosition { text, .. } => Some(text),
            Self::Floors(_)
            | Self::FloorPreview
            | Self::DeleteScene { .. }
            | Self::DeleteCampaign { .. }
            | Self::RemoveCopy { .. } => None,
        }
    }
}

/// A button on top of a screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Button {
    Registry(RegistryButton),
    Campaign(CampaignButton),
}

/// What the mouse is over, so it can be lit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hover {
    Start(StartItem),
    Button(Button),
    Tile(usize),
    MenuItem(usize),
    Answer(bool),
    Floor(FloorAction),
    SceneField(SceneField),
}

/// The scene open on the map, and where it is saved.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum Opened {
    Registry(String),
    Campaign { file: String, id: CampaignSceneId },
}

/// A dismissed panel owns the key or click that closed it until the next input frame.
#[derive(Default)]
pub(super) struct ClosedPanels {
    dialog: bool,
    pub(super) audio: bool,
}

/// The scenes, campaigns and the state of their screens.
#[derive(Resource)]
pub(super) struct Library {
    pub resources: Option<table_core::pack::SceneResources>,
    pub unavailable: HashMap<Opened, String>,
    pub dir: PathBuf,
    pub campaigns_dir: PathBuf,
    pub scenes: Vec<(SceneEntry, Scene)>,
    pub trash: Vec<(SceneEntry, Scene)>,
    pub campaigns: Vec<(String, Campaign)>,
    /// The campaign whose screen is shown or whose scene is played.
    pub campaign: Option<String>,
    pub scene_panel: super::campaign_panel::ScenePanel,
    pub search: String,
    pub scroll: f32,
    pub in_trash: bool,
    /// The registry is shown to choose a scene for the campaign.
    pub picking: bool,
    /// The tile menu: which tile, and where it opened.
    pub menu: Option<(String, Vec2)>,
    pub dialog: Option<Dialog>,
    pub(super) closed_this_frame: ClosedPanels,
    pub generator: Option<super::generator::Generator>,
    pub audio_panel: Option<super::audio::Panel>,
    pub live_audio: table_core::audio::LiveAudio,
    pub live_output: Option<rodio::cpal::DeviceId>,
    pub live_audio_error: Option<String>,
    pub handouts: super::handouts::HandoutUi,
    pub audio_output: Option<super::audio::Output>,
    note_text_history: std::collections::VecDeque<String>,
    pub hover: Option<Hover>,
    /// The last thing that happened, shown at the bottom: imports, errors.
    pub notice: Option<String>,
    /// Retry a failed snapshot on menu entry or when the deadline is reached.
    pending_load: Option<(std::time::Instant, String)>,
    /// Pictures by tile key, made when first drawn.
    pub previews: HashMap<String, Handle<Image>>,
    pub open: Option<Opened>,
    /// The open scene as last written.
    pub saved_copy: Option<Scene>,
    pub autosave: Autosave,
    /// Files chosen in the system's open dialog, which runs on its own thread.
    pub picker: Option<Mutex<Receiver<Vec<PathBuf>>>>,
}

impl Library {
    pub(super) fn new(root: &std::path::Path) -> Self {
        let dir = data_scenes_dir(root);
        let campaigns_dir = data_campaigns_dir(root);
        let notice = table_core::store::recover_campaign_entry(&dir, &campaigns_dir)
            .err()
            .map(|error| {
                crate::tr_format!(
                    "Не удалось восстановить добавление сцены: {error}",
                    "Could not recover a scene addition: {error}"
                )
            });
        Self {
            resources: None,
            unavailable: HashMap::new(),
            dir,
            campaigns_dir,
            scenes: Vec::new(),
            trash: Vec::new(),
            campaigns: Vec::new(),
            campaign: None,
            scene_panel: super::campaign_panel::ScenePanel::default(),
            search: String::new(),
            scroll: 0.0,
            in_trash: false,
            picking: false,
            menu: None,
            dialog: None,
            closed_this_frame: ClosedPanels::default(),
            generator: None,
            audio_panel: None,
            live_audio: table_core::audio::LiveAudio::default(),
            live_output: None,
            live_audio_error: None,
            handouts: super::handouts::HandoutUi::default(),
            audio_output: None,
            note_text_history: std::collections::VecDeque::new(),
            hover: None,
            pending_load: notice
                .as_ref()
                .map(|message| (std::time::Instant::now(), message.clone())),
            notice,
            previews: HashMap::new(),
            open: None,
            saved_copy: None,
            autosave: Autosave::default(),
            picker: None,
        }
    }

    pub fn dialog_captures_input(&self) -> bool {
        self.dialog.is_some() || self.closed_this_frame.dialog
    }

    pub fn handouts_capture_input(&self) -> bool {
        self.handouts.panel.is_some()
            || self.handouts.closed_this_frame
            || self.handouts.preparing.is_some()
    }

    pub fn audio_captures_input(&self) -> bool {
        self.audio_panel.is_some() || self.closed_this_frame.audio
    }

    fn load_due(&self, entering_menu: bool) -> bool {
        self.pending_load
            .as_ref()
            .is_some_and(|(next, _)| entering_menu || std::time::Instant::now() >= *next)
    }

    /// Reads the folders again; pictures are made anew when drawn.
    pub fn reload(&mut self) {
        let ((scenes, errors), (campaigns, campaign_errors)) =
            match table_core::store::load_registry_and_campaigns(&self.dir, &self.campaigns_dir) {
                Ok(snapshot) => snapshot,
                Err(error) => {
                    let notice = crate::tr_format!(
                        "Повторяем загрузку реестра и кампаний: {error}",
                        "Retrying the scene and campaign lists: {error}"
                    );
                    self.notice = Some(notice.clone());
                    self.pending_load = Some((
                        std::time::Instant::now() + std::time::Duration::from_secs(1),
                        notice,
                    ));
                    return;
                }
            };
        let (trash, _) = load_registry(&self.dir.join(TRASH));
        if let Some((_, old_notice)) = self.pending_load.take()
            && self.notice.as_ref() == Some(&old_notice)
        {
            self.notice = None;
        }
        self.scenes = scenes;
        self.trash = trash;
        self.campaigns = campaigns;
        self.unavailable.clear();
        if let Some(resources) = &self.resources {
            let registry = self
                .scenes
                .iter()
                .map(|(entry, scene)| (Opened::Registry(entry.file.clone()), scene));
            let copies = self.campaigns.iter().flat_map(|(file, campaign)| {
                campaign.scenes().iter().map(move |s| {
                    (
                        Opened::Campaign {
                            file: file.clone(),
                            id: s.id,
                        },
                        &s.scene,
                    )
                })
            });
            for (key, scene) in registry.chain(copies) {
                let missing = resources.missing(scene);
                if !missing.is_empty() {
                    let ids = missing.into_iter().collect::<Vec<_>>().join(", ");
                    self.unavailable.insert(
                        key,
                        crate::tr_format!("Недоступна: {ids}", "Unavailable: {ids}"),
                    );
                }
            }
        }
        self.previews.clear();
        self.menu = None;
        let list: Vec<String> = errors
            .iter()
            .chain(&campaign_errors)
            .map(|(f, e)| format!("{f}: {e}"))
            .collect();
        if !list.is_empty() {
            self.notice = Some(crate::tr_format!(
                "Не прочитаны: {}",
                "Could not read: {}",
                list.join("; ")
            ));
        }
    }

    /// What the registry screen shows now.
    pub fn mode(&self) -> RegistryMode {
        if self.in_trash {
            RegistryMode::Trash
        } else if self.picking {
            RegistryMode::Pick
        } else {
            RegistryMode::Browse
        }
    }

    pub fn scene(&self, file: &str) -> Option<&Scene> {
        self.scenes
            .iter()
            .find(|(e, _)| e.file == file)
            .map(|(_, s)| s)
    }

    /// The campaign whose screen is open.
    pub fn current_campaign(&self) -> Option<(&String, &Campaign)> {
        let file = self.campaign.as_ref()?;
        self.campaigns
            .iter()
            .find(|(f, _)| f == file)
            .map(|(f, c)| (f, c))
    }

    pub fn campaign_mut(&mut self, file: &str) -> Option<&mut Campaign> {
        self.campaigns
            .iter_mut()
            .find(|(f, _)| f == file)
            .map(|(_, c)| c)
    }
}

/// A tile of a screen: a scene, a trashed scene, a campaign or a campaign's scene.
pub(super) struct TileItem<'a> {
    /// What the tile stands for: a file name, or a campaign scene's id.
    pub key: String,
    pub name: String,
    /// The small line under the name.
    pub about: String,
    /// What the picture shows; a campaign without scenes has none.
    pub scene: Option<&'a Scene>,
    /// Where play stopped.
    pub marked: bool,
}

/// What a screen shows: its title, lines under it, buttons, tiles and the tile menu.
pub(super) struct Page<'a> {
    pub title: String,
    /// Shown where the registry has its search field.
    pub lines: Vec<String>,
    pub search: bool,
    pub buttons: Vec<(Button, String, TileRect)>,
    pub tiles: Vec<TileItem<'a>>,
    /// The right button's menu on a tile; empty for none.
    pub actions: Vec<TileAction>,
    /// Said when there are no tiles.
    pub empty: &'static str,
    /// Where a scroll of the picture key starts: the same file in the registry and in the
    /// trash is not the same picture.
    pub preview_prefix: String,
}

/// The size, tags and theme of a scene in one short line.
fn about(entry: &SceneEntry, themes: &[String]) -> String {
    let mut parts = vec![format!("{}×{}", entry.cols, entry.rows)];
    if !entry.tags.is_empty() {
        let tags: Vec<String> = entry.tags.iter().map(|t| format!("#{t}")).collect();
        parts.push(tags.join(" "));
    }
    // The theme's short name: "Мрачная" of "Мрачная: склеп и пещера".
    if let Some(short) = themes
        .get(usize::from(entry.theme.0))
        .and_then(|t| t.split(':').next())
        .filter(|t| !t.is_empty())
    {
        parts.push(short.to_owned());
    }
    parts.join(" · ")
}

impl Page<'_> {
    pub(super) fn header_offset(&self) -> f32 {
        self.buttons
            .iter()
            .filter_map(|(button, _, r)| {
                matches!(button, Button::Registry(_)).then_some(r.y - MARGIN)
            })
            .fold(0.0, f32::max)
    }
}

/// The page of the screen: the registry, the campaigns or a campaign.
pub(super) fn page<'a>(
    library: &'a Library,
    screen: Screen,
    width: f32,
    themes: &[String],
) -> Page<'a> {
    match screen {
        Screen::Campaigns => campaigns_page(library, width),
        Screen::Campaign => campaign_page(library, width),
        _ => registry_page(library, width, themes),
    }
}

fn registry_page<'a>(library: &'a Library, width: f32, themes: &[String]) -> Page<'a> {
    let mode = library.mode();
    let campaign = library.current_campaign();
    let trash_count = if library.picking {
        campaign.map_or(0, |(_, c)| c.trash().len())
    } else {
        library.trash.len()
    };
    let buttons = header_buttons(width, mode, trash_count)
        .into_iter()
        .map(|(b, l, r)| (Button::Registry(b), l, r))
        .collect();
    if library.picking && mode == RegistryMode::Trash {
        let name = campaign.map_or("", |(_, c)| c.name.as_str());
        let tiles = campaign
            .into_iter()
            .flat_map(|(_, c)| c.trash())
            .map(|copy| TileItem {
                key: copy.id.0.to_string(),
                name: copy.scene.name.clone(),
                about: copy.source.clone().unwrap_or_default(),
                scene: Some(&copy.scene),
                marked: false,
            })
            .collect();
        return Page {
            title: crate::tr_format!("Корзина кампании «{name}»", "Trash for “{name}”"),
            lines: vec![
                crate::tr!(
                    "Нажмите на сцену, чтобы восстановить её в кампанию.",
                    "Click a scene to restore it to the campaign."
                )
                .to_owned(),
            ],
            search: false,
            buttons,
            tiles,
            actions: tile_actions(true),
            empty: crate::tr!("Корзина пуста", "Trash is empty"),
            preview_prefix: format!(
                "campaign-trash/{}/",
                library.campaign.as_deref().unwrap_or_default()
            ),
        };
    }
    let (title, actions, empty) = match mode {
        RegistryMode::Trash => (
            crate::tr!(
                "Корзина: щелчок по сцене возвращает её",
                "Trash: click a scene to restore it"
            ),
            tile_actions(true),
            crate::tr!("Корзина пуста", "Trash is empty"),
        ),
        RegistryMode::Pick => (
            crate::tr!("Добавить сцену в кампанию", "Add a scene to the campaign"),
            Vec::new(),
            crate::tr!(
                "Ничего не нашлось: Esc очищает поиск",
                "No results. Press Esc to clear the search"
            ),
        ),
        RegistryMode::Browse => (
            crate::tr!("Реестр сцен", "Scene library"),
            tile_actions(false),
            if library.search.is_empty() {
                crate::tr!(
                    "Сцен пока нет: «+ Новая сцена» или перетащите файлы .ron в окно",
                    "No scenes yet. Create a scene or drag .ron files into this window"
                )
            } else {
                crate::tr!(
                    "Ничего не нашлось: Esc очищает поиск",
                    "No results. Press Esc to clear the search"
                )
            },
        ),
    };
    Page {
        title: title.to_owned(),
        lines: Vec::new(),
        search: mode != RegistryMode::Trash,
        buttons,
        tiles: registry_tiles(library, mode, themes),
        actions,
        empty,
        preview_prefix: if mode == RegistryMode::Trash {
            "trash/".to_owned()
        } else {
            String::new()
        },
    }
}

fn registry_tiles<'a>(
    library: &'a Library,
    mode: RegistryMode,
    themes: &[String],
) -> Vec<TileItem<'a>> {
    let list = if mode == RegistryMode::Trash {
        &library.trash
    } else {
        &library.scenes
    };
    let entries: Vec<SceneEntry> = list.iter().map(|(e, _)| e.clone()).collect();
    let text = if mode == RegistryMode::Trash {
        ""
    } else {
        &library.search
    };
    filtered(&entries, text, themes)
        .into_iter()
        .filter_map(|e| list.iter().find(|(x, _)| x.file == e.file))
        .map(|(e, s)| TileItem {
            key: e.file.clone(),
            name: e.name.clone(),
            about: library
                .unavailable
                .get(&Opened::Registry(e.file.clone()))
                .filter(|_| mode != RegistryMode::Trash)
                .cloned()
                .unwrap_or_else(|| about(e, themes)),
            scene: Some(s),
            marked: false,
        })
        .collect()
}

fn campaigns_page(library: &Library, width: f32) -> Page<'_> {
    let tiles = library
        .campaigns
        .iter()
        .map(|(file, c)| {
            let shown = c
                .current()
                .and_then(|id| c.scene(id))
                .or_else(|| c.scenes().first().map(|s| &s.scene));
            let last = c.journal().last().map(|e| format!(" · {}", e.date));
            TileItem {
                key: file.clone(),
                name: c.name.clone(),
                about: crate::tr_format!(
                    "сцен: {}, игроков: {}{}",
                    "Scenes: {}, players: {}{}",
                    c.scenes().len(),
                    c.players.len(),
                    last.unwrap_or_default()
                ),
                scene: shown,
                marked: false,
            }
        })
        .collect();
    Page {
        title: crate::tr!("Кампании", "Campaigns").to_owned(),
        lines: Vec::new(),
        search: false,
        buttons: campaign_list_buttons(width)
            .into_iter()
            .map(|(b, l, r)| (Button::Campaign(b), l, r))
            .collect(),
        tiles,
        actions: campaign_tile_actions(),
        empty: crate::tr!(
            "Кампаний пока нет: «+ Новая кампания»",
            "No campaigns yet. Select “+ New campaign”"
        ),
        preview_prefix: "campaigns/".to_owned(),
    }
}

fn campaign_page(library: &Library, width: f32) -> Page<'_> {
    let Some((file, campaign)) = library.current_campaign() else {
        return campaigns_page(library, width);
    };
    let tiles = campaign
        .scenes()
        .iter()
        .map(|s| TileItem {
            key: s.id.0.to_string(),
            name: s.scene.name.clone(),
            about: library
                .unavailable
                .get(&Opened::Campaign {
                    file: file.clone(),
                    id: s.id,
                })
                .cloned()
                .unwrap_or_else(|| format!("{}×{}", s.scene.grid().cols(), s.scene.grid().rows())),
            scene: Some(&s.scene),
            marked: campaign.current() == Some(s.id),
        })
        .collect();
    let players = if campaign.players.is_empty() {
        crate::tr!(
            "Игроки: пока никого, «Игроки…» добавит",
            "No players yet. Select “Players…” to add them"
        )
        .to_owned()
    } else {
        crate::tr_format!("Игроки: {}", "Players: {}", campaign.players.join(", "))
    };
    let last = campaign.journal().last().map_or_else(
        || crate::tr!("Сессий ещё не было", "No sessions yet").to_owned(),
        |e| {
            if e.scenes.is_empty() {
                crate::tr_format!("Последний вечер {}", "Last session: {}", e.date)
            } else {
                crate::tr_format!(
                    "Последний вечер {}: {}",
                    "Last session {}: {}",
                    e.date,
                    e.scenes.join(" → ")
                )
            }
        },
    );
    Page {
        title: campaign.name.clone(),
        lines: vec![
            players,
            last,
            crate::tr!("Все локации", "All locations").to_owned(),
        ],
        search: false,
        buttons: campaign_buttons(width, campaign.current().is_some())
            .into_iter()
            .filter(|(b, _, _)| !matches!(b, CampaignButton::Audio | CampaignButton::Handouts))
            .map(|(b, l, r)| (Button::Campaign(b), l, r))
            .collect(),
        tiles,
        actions: campaign_tile_actions(),
        empty: crate::tr!(
            "В кампании нет сцен: «+ Сцена из реестра»",
            "No campaign scenes yet. Select “+ Add scene”"
        ),
        preview_prefix: format!("{file}/"),
    }
}

/// The theme names of the pack, for searching by theme.
pub(super) fn theme_names(pack: Option<&Pack>) -> Vec<String> {
    pack.map(|p| {
        p.def
            .themes
            .iter()
            .map(|t| t.display_name().to_owned())
            .collect()
    })
    .unwrap_or_default()
}

/// Creates the default library on first run and hangs the table cover.
pub(super) fn setup_library(
    mut commands: Commands,
    mut screen: ResMut<Screen>,
    settings: Res<super::settings::Settings>,
    pack: Option<Res<Pack>>,
) {
    let mut library = Library::new(settings.data_dir());
    library.resources = pack.as_deref().map(|p| {
        table_core::pack::SceneResources::new(
            &p.def,
            p.tiles.keys().cloned().collect(),
            p.props.keys().cloned().collect(),
        )
    });
    if settings.preferences.data_dir.is_none()
        && let Some(pack) = pack
    {
        let seeded = seed_library(&library.dir, &pack.def).and_then(|starter| {
            let atlas = crate::textures::find_dir("assets", "packs/dndavid/pack.ron")
                .ok_or("Missing assets directory for the scene atlas")?
                .join("scene-atlas");
            table_core::demo::starter::install_atlas(&library.dir, &atlas)
                .map(|added| starter || added)
        });
        match seeded {
            Ok(true) => *screen = Screen::Registry,
            Ok(false) => {}
            Err(e) => {
                warn!("could not create starter scenes: {e}");
                library.notice = Some(crate::tr_format!(
                    "Не удалось добавить стартовые сцены: {e}",
                    "Could not add starter scenes: {e}"
                ));
            }
        }
    }
    library.reload();
    info!(
        scenes = library.scenes.len(),
        unavailable = library.unavailable.len(),
        ?screen,
        "scene registry: {}",
        library.dir.display()
    );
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

/// The table is covered outside the editor and while the curtain is closed.
pub(super) fn show_curtain(
    screen: Res<Screen>,
    table: Res<Table>,
    library: Res<Library>,
    mut covers: Query<(&mut Visibility, Has<super::logo::CurtainLogo>), With<TableCover>>,
) {
    let covered = table.session.curtain.covers(*screen == Screen::Edit);
    let menu_handout = *screen == Screen::Campaign
        && library
            .handouts
            .menu_picture
            .as_ref()
            .is_some_and(|(file, _)| library.campaign.as_ref() == Some(file));
    for (mut visibility, logo) in &mut covers {
        let wanted = if covered && !(logo && menu_handout) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != wanted {
            *visibility = wanted;
        }
    }
}

/// Editor panels share the GM camera with the map and tool palette.
pub(super) fn show_screen(
    screen: Res<Screen>,
    library: Res<Library>,
    mut cameras: Query<&mut RenderLayers, With<GmCamera>>,
) {
    if !screen.is_changed() && !library.is_changed() {
        return;
    }
    let layers = if *screen == Screen::Edit {
        // Dialogs asked over the map are drawn on the menus' layer.
        RenderLayers::from_layers(&[0, SCREEN_LAYER])
    } else {
        RenderLayers::layer(SCREEN_LAYER)
    };
    for mut camera in &mut cameras {
        if *camera != layers {
            *camera = layers.clone();
        }
    }
}

/// A hand over what can be clicked, an arrow elsewhere.
pub(super) fn set_cursor(
    commands: &mut Commands,
    window: Entity,
    current: Option<&CursorIcon>,
    hand: bool,
) {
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

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct StartControls<'w, 's> {
    mouse: Res<'w, ButtonInput<MouseButton>>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    focus: Local<'s, StartFocus>,
}

/// The start menu: mouse and keyboard activate the same destinations.
pub(super) fn start_input(
    mut updater: ResMut<crate::updater::Updater>,
    mut commands: Commands,
    StartControls {
        mouse,
        keys,
        mut focus,
    }: StartControls,
    mut screen: ResMut<Screen>,
    mut library: ResMut<Library>,
    mut settings: ResMut<super::settings::Settings>,
    gm_windows: Query<(Entity, &Window, Option<&CursorIcon>), With<PrimaryWindow>>,
) {
    let Ok((entity, window, icon)) = gm_windows.single() else {
        return;
    };
    if library.load_due(screen.is_changed()) {
        library.reload();
    }
    // The click that brought this screen up belongs to the one before.
    if screen.is_changed() || settings.open || settings.closed_this_frame || !window.focused {
        *focus = StartFocus::default();
        return;
    }
    let cursor = window.cursor_position();
    let over_retry = updater.failed
        && cursor.is_some_and(|p| {
            table_core::screens::update_retry(window.width(), window.height()).contains(p.x, p.y)
        });
    if over_retry && mouse.just_pressed(MouseButton::Left) {
        set_cursor(&mut commands, entity, icon, true);
        updater.start();
        return;
    }
    let over_settings = cursor
        .is_some_and(|c| table_core::preferences::settings_gear(window.width()).contains(c.x, c.y));
    if over_settings && mouse.just_pressed(MouseButton::Left) {
        set_hover(&mut library, None);
        set_cursor(&mut commands, entity, icon, true);
        settings.open = true;
        return;
    }
    let pointed =
        cursor.and_then(|c| hit(&start_buttons(window.width(), window.height()), c.x, c.y));
    focus.point(cursor.map(|p| (p.x, p.y)), pointed);
    set_cursor(
        &mut commands,
        entity,
        icon,
        over_retry || over_settings || pointed.is_some(),
    );
    let previous = keys.just_pressed(KeyCode::ArrowUp)
        || (keys.just_pressed(KeyCode::Tab)
            && (keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight)));
    if previous || keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::Tab) {
        focus.step(previous);
    }
    set_hover(&mut library, focus.selected().map(Hover::Start));
    let activate = if mouse.just_pressed(MouseButton::Left) {
        pointed
    } else if keys.just_pressed(KeyCode::Enter)
        || keys.just_pressed(KeyCode::NumpadEnter)
        || keys.just_pressed(KeyCode::Space)
    {
        focus.selected()
    } else {
        None
    };
    if let Some(item) = activate {
        navigate(&mut library, &mut screen, |nav| nav.start(item));
    }
}

/// The keys typed into the search or a dialog's field; Enter and Esc answer a dialog.
fn type_keys(
    library: &mut ResMut<Library>,
    keys: &mut MessageReader<KeyboardInput>,
    screen: &mut Screen,
    ctrl: bool,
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
            KeyCode::Tab if matches!(library.dialog, Some(Dialog::NewScene(_))) => {
                if let Some(Dialog::NewScene(scene)) = &mut library.dialog
                    && !scene.open_sky
                {
                    scene.focus = if scene.focus == SceneField::Size {
                        SceneField::Ceiling
                    } else {
                        SceneField::Size
                    };
                }
            }
            KeyCode::Escape => escape(library, screen, &mut answer),
            KeyCode::KeyZ if ctrl => {
                let library = &mut **library;
                if let Some(Dialog::Note { text, .. }) = &mut library.dialog
                    && let Some(previous) = library.note_text_history.pop_back()
                {
                    *text = previous;
                }
            }
            _ => {
                let typed = key.text.as_deref().unwrap_or("");
                if typed.is_empty() && !backspace {
                    continue;
                }
                let searching = navigate(library, screen, |nav| nav.searching());
                if let Some(Dialog::Note { text, .. }) = &mut library.dialog {
                    let before = text.clone();
                    edit_text(text, typed, backspace);
                    if *text != before {
                        if library.note_text_history.len() == 30 {
                            library.note_text_history.pop_front();
                        }
                        library.note_text_history.push_back(before);
                    }
                } else if let Some(text) = library.dialog.as_mut().and_then(Dialog::text_mut) {
                    edit_text(text, typed, backspace);
                } else if library.dialog.is_none() && searching {
                    edit_text(&mut library.search, typed, backspace);
                    library.scroll = 0.0;
                }
            }
        }
    }
    answer
}

/// Esc closes what is on top; the order is decided in `table-core` (`escape_step`).
fn escape(library: &mut ResMut<Library>, screen: &mut Screen, answer: &mut Option<bool>) {
    let (searching, menu_screen) =
        navigate(library, screen, |nav| (nav.searching(), nav.is_menu()));
    match escape_step(
        library.dialog.is_some(),
        library.menu.is_some(),
        &library.search,
        searching,
        menu_screen,
    ) {
        EscapeStep::CloseDialog => *answer = Some(false),
        EscapeStep::CloseMenu => library.menu = None,
        EscapeStep::ClearSearch => library.search.clear(),
        EscapeStep::GoBack => {
            library.scroll = 0.0;
            navigate(library, screen, Nav::back);
        }
        EscapeStep::Nothing => {}
    }
}

/// The campaign list reserves the right side of the scene tiles.
pub(super) fn tiles_width(screen: Screen, w: f32, h: f32) -> f32 {
    if screen == Screen::Campaign {
        super::campaign_panel::layout(w, h, false, false).bounds.x
    } else {
        w
    }
}

/// What lies under the mouse, top layer first.
fn hover_at(
    library: &Library,
    page: &Page,
    window: &Window,
    cursor: Vec2,
    tile_width: f32,
) -> Option<Hover> {
    let (w, h) = (window.width(), window.height());
    if let Some(dialog) = &library.dialog {
        let (r, answers) = dialog.rects(w, h);
        let at = (cursor.x, cursor.y);
        return match dialog {
            Dialog::NewScene(_) => hit(&new_scene_fields(r), at.0, at.1).map(Hover::SceneField),
            Dialog::Floors(panel) => hit(&floor_panel_buttons(r), at.0, at.1)
                .filter(|action| panel.enabled(*action))
                .map(Hover::Floor),
            _ => dialog
                .ceiling_toggle(r)
                .filter(|(_, rect)| rect.contains(at.0, at.1))
                .map(|_| Hover::SceneField(SceneField::OpenSky)),
        }
        .or_else(|| {
            hit(&answers, at.0, at.1)
                .filter(|yes| *yes || !matches!(dialog, Dialog::Floors(_) | Dialog::FloorPreview))
                .map(Hover::Answer)
        });
    }
    if let Some((_, at)) = &library.menu {
        let rects = menu_rects(at.x, at.y, page.actions.len(), w, h);
        return rects
            .iter()
            .position(|r| r.contains(cursor.x, cursor.y))
            .map(Hover::MenuItem);
    }
    let buttons: Vec<(Button, TileRect)> = page.buttons.iter().map(|(b, _, r)| (*b, *r)).collect();
    hit(&buttons, cursor.x, cursor.y)
        .map(Hover::Button)
        .or_else(|| {
            tiles_below_header(
                tile_width,
                h,
                page.tiles.len(),
                library.scroll,
                HEADER_HEIGHT + page.header_offset(),
            )
            .at(cursor.x, cursor.y)
            .map(Hover::Tile)
        })
}

fn import_dropped(
    library: &mut ResMut<Library>,
    dropped: &mut MessageReader<FileDragAndDrop>,
    screen: &mut ResMut<Screen>,
) -> bool {
    let files: Vec<PathBuf> = dropped
        .read()
        .filter_map(|d| match d {
            FileDragAndDrop::DroppedFile { path_buf, .. } => Some(path_buf.clone()),
            _ => None,
        })
        .collect();
    // Each of these borrows the library mutably, which redraws the screen: only when needed.
    if files.is_empty()
        || library.dialog.is_some()
        || **screen != Screen::Registry
        || (library.picking && library.in_trash)
    {
        return false;
    }
    if import_files(library, &files) && library.picking {
        navigate(library, screen, Nav::back);
        return true;
    }
    false
}

/// The registry and campaign screens: typing, the wheel, clicks on buttons and tiles, the
/// right button's menu, and files dropped on the window.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(super) fn screen_input(
    mut commands: Commands,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut keys: MessageReader<KeyboardInput>,
    mut keyboard: ResMut<ButtonInput<KeyCode>>,
    mut wheel: MessageReader<MouseWheel>,
    mut dropped: MessageReader<FileDragAndDrop>,
    mut audio_preview: NonSendMut<super::audio::Preview>,
    mut screen: ResMut<Screen>,
    mut library: ResMut<Library>,
    mut table: Option<ResMut<Table>>,
    pack: Option<Res<Pack>>,
    gm_windows: Query<(Entity, &Window, Option<&CursorIcon>), With<PrimaryWindow>>,
) {
    let Ok((entity, window, icon)) = gm_windows.single() else {
        return;
    };
    library.bypass_change_detection().closed_this_frame.dialog = false;
    if *screen != Screen::Edit && library.load_due(screen.is_changed()) {
        library.reload();
    }
    if audio_panel_input(
        &mut library,
        &mut audio_preview,
        (entity, window, icon),
        &mouse,
        &mut keys,
        &mut commands,
    ) {
        wheel.clear();
        dropped.clear();
        return;
    }
    if library.handouts.closed_this_frame {
        library.handouts.closed_this_frame = false;
    }
    if library.handouts.panel.is_some() {
        super::handouts::panel_input(
            &mut library,
            table.as_deref_mut(),
            (entity, window, icon),
            &mouse,
            &mut keys,
            &mut wheel,
            &mut commands,
        );
        dropped.clear();
        return;
    }
    // The click that brought this screen up belongs to the one before.
    if screen.is_changed() || library.scene_panel.consumed() {
        dropped.clear();
        keys.clear();
        wheel.clear();
        return;
    }
    // Dialog and tile actions can leave the current screen in place. Only a
    // genuine transition should suppress the following frame's editor input.
    let mut next_screen = *screen;
    if library.generator.is_some() {
        let action = generator_input(
            &mut library,
            &mut commands,
            (entity, window, icon),
            &keyboard,
            &mouse,
            &mut keys,
        );
        if let Some(action) = action {
            let mut ctx = Ctx {
                library: &mut library,
                table: table.as_deref_mut(),
                screen: &mut next_screen,
            };
            generator_action(&mut ctx, action, pack.as_deref());
            if *ctx.screen == Screen::Edit {
                mouse.reset(MouseButton::Left);
            }
            screen.set_if_neq(next_screen);
        }
        wheel.clear();
        dropped.clear();
        return;
    }
    if library.picker.is_some() {
        if poll_picker(&mut library) && library.picking {
            navigate(&mut library, &mut screen, Nav::back);
        }
        keys.clear();
        wheel.clear();
        dropped.clear();
        return;
    }
    if import_dropped(&mut library, &mut dropped, &mut screen) {
        keys.clear();
        wheel.clear();
        return;
    }
    // The editor and the image board own keyboard input while no library dialog is open.
    // Passing a key through navigation would mark Screen changed and skip the editor systems.
    if *screen == Screen::Edit && library.dialog.is_none() {
        keys.clear();
        wheel.clear();
        return;
    }
    // The table is borrowed only when used: borrowing it mutably marks it changed.
    let editor_dialog = *screen == Screen::Edit && library.dialog.is_some();
    let ctrl = super::input::ctrl_active(&keyboard);
    if let Some(yes) = type_keys(&mut library, &mut keys, &mut next_screen, ctrl) {
        if *screen == Screen::Edit {
            // This frame's key presses belong to the dialog, including the key that closed it.
            keyboard.clear();
        }
        answer_dialog(
            &mut Ctx {
                library: &mut library,
                table: table.as_deref_mut(),
                screen: &mut next_screen,
            },
            yes,
        );
    }
    screen.set_if_neq(next_screen);
    // A key that dismisses a dialog belongs to that dialog for this frame.
    if *screen == Screen::Edit && library.dialog.is_none() {
        library.bypass_change_detection().closed_this_frame.dialog = editor_dialog;
        return;
    }
    let themes = theme_names(pack.as_deref());
    let (w, h) = (window.width(), window.height());
    let tile_width = tiles_width(*screen, w, h);
    let snapshot = page(&library, *screen, w, &themes);
    let keys_of: Vec<String> = snapshot.tiles.iter().map(|t| t.key.clone()).collect();
    let actions = snapshot.actions.clone();
    let top = HEADER_HEIGHT + snapshot.header_offset();
    let hover = window
        .cursor_position()
        .and_then(|c| hover_at(&library, &snapshot, window, c, tile_width));
    drop(snapshot);
    scroll_registry(&mut library, &mut wheel, tile_width, h, keys_of.len(), top);
    set_hover(&mut library, hover);
    set_cursor(&mut commands, entity, icon, hover.is_some());
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    if mouse.just_pressed(MouseButton::Right) && library.dialog.is_none() {
        library.menu = match hover {
            Some(Hover::Tile(i)) if !actions.is_empty() => {
                keys_of.get(i).map(|k| (k.clone(), cursor))
            }
            _ => None,
        };
    } else if mouse.just_pressed(MouseButton::Left) {
        let mut ctx = Ctx {
            library: &mut library,
            table: table.as_deref_mut(),
            screen: &mut next_screen,
        };
        click(&mut ctx, hover, &keys_of, &actions, pack.as_deref());
        // A held click that opens the map or dismisses a dialog belongs to the library.
        if *ctx.screen == Screen::Edit {
            mouse.reset(MouseButton::Left);
        }
        if editor_dialog && library.dialog.is_none() {
            library.bypass_change_detection().closed_this_frame.dialog = true;
        }
        screen.set_if_neq(next_screen);
    }
}

/// What an action on a screen may change.
pub(super) struct Ctx<'a, 'w> {
    pub library: &'a mut ResMut<'w, Library>,
    pub table: Option<&'a mut Table>,
    pub screen: &'a mut Screen,
}

fn scroll_registry(
    library: &mut ResMut<Library>,
    wheel: &mut MessageReader<MouseWheel>,
    width: f32,
    height: f32,
    entries: usize,
    top: f32,
) {
    let delta: f32 = wheel
        .read()
        .map(|m| match m.unit {
            MouseScrollUnit::Line => m.y * WHEEL_LINE,
            MouseScrollUnit::Pixel => m.y,
        })
        .sum();
    if delta != 0.0 && library.dialog.is_none() {
        let scroll = tiles_below_header(width, height, entries, library.scroll - delta, top).scroll;
        if (scroll - library.scroll).abs() > f32::EPSILON {
            library.scroll = scroll;
            library.menu = None;
        }
    }
}

fn audio_panel_input(
    library: &mut ResMut<Library>,
    audio_preview: &mut super::audio::Preview,
    (entity, window, icon): (Entity, &Window, Option<&CursorIcon>),
    mouse: &ButtonInput<MouseButton>,
    keys: &mut MessageReader<KeyboardInput>,
    commands: &mut Commands,
) -> bool {
    if library.closed_this_frame.audio {
        library.closed_this_frame.audio = false;
    }
    if library.audio_panel.is_none() {
        return false;
    }
    let input = keys
        .read()
        .filter(|key| key.window == entity)
        .cloned()
        .collect();
    let on_button = super::audio::Panel::update(library, audio_preview, window, mouse, input);
    set_cursor(commands, entity, icon, on_button);
    true
}

fn open_generator(ctx: &mut Ctx, pack: Option<&Pack>) {
    ctx.library.menu = None;
    ctx.library.notice = None;
    ctx.library.generator =
        pack.and_then(|pack| super::generator::Generator::new(ctx.table.as_deref(), pack));
    if ctx.library.generator.is_none() {
        ctx.library.notice = Some(
            crate::tr!(
                "Нет доступных тем генерации",
                "No scene generation themes are available"
            )
            .to_owned(),
        );
    }
}

fn generator_input(
    library: &mut ResMut<Library>,
    commands: &mut Commands,
    (entity, window, icon): (Entity, &Window, Option<&CursorIcon>),
    keyboard: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
    keys: &mut MessageReader<KeyboardInput>,
) -> Option<super::generator::Action> {
    let generator = library.generator.as_ref()?;
    let layout = super::generator::Layout::new(window.width(), window.height(), generator);
    let hover = window
        .cursor_position()
        .and_then(|pos| layout.action_at(pos));
    set_cursor(commands, entity, icon, hover.is_some());
    let ctrl = super::input::ctrl_active(keyboard);
    keys.read()
        .filter(|key| key.window == entity && key.state == ButtonState::Pressed)
        .find_map(|key| library.generator.as_mut()?.key(key, ctrl))
        .or_else(|| {
            mouse
                .just_pressed(MouseButton::Left)
                .then_some(hover)
                .flatten()
        })
}

fn generator_action(ctx: &mut Ctx, action: super::generator::Action, pack: Option<&Pack>) {
    use super::generator::{Action, Problem};
    match action {
        Action::Cancel => ctx.library.generator = None,
        Action::Create => {
            let Some(scene) = ctx
                .library
                .generator
                .as_ref()
                .and_then(|generator| generator.draft.as_ref())
                .map(|draft| draft.scene.clone())
            else {
                return;
            };
            if super::library_actions::save_new_scene(ctx, scene) {
                ctx.library.generator = None;
            } else if let Some(generator) = &mut ctx.library.generator {
                generator.problem = Some(Problem::Save);
            }
        }
        action => {
            if let (Some(generator), Some(pack)) = (&mut ctx.library.generator, pack) {
                generator.action(action, pack);
            }
        }
    }
}

/// A left click on a screen.
fn click(
    ctx: &mut Ctx,
    hover: Option<Hover>,
    keys: &[String],
    actions: &[TileAction],
    pack: Option<&Pack>,
) {
    match hover {
        Some(Hover::Answer(yes)) => answer_dialog(ctx, yes),
        Some(Hover::Floor(action)) => super::library_actions::floor_action(ctx, action),
        Some(Hover::SceneField(field)) => {
            if let Some(dialog) = &mut ctx.library.dialog {
                dialog.scene_field(field);
            }
        }
        Some(Hover::MenuItem(i)) => {
            if let (Some(action), Some((key, _))) = (actions.get(i), ctx.library.menu.clone()) {
                ctx.library.menu = None;
                tile_pressed(ctx, *action, &key);
            }
        }
        Some(Hover::Button(Button::Registry(RegistryButton::Generate))) => {
            open_generator(ctx, pack);
        }
        Some(Hover::Button(button)) => button_pressed(ctx, button),
        Some(Hover::Tile(i)) => {
            if let Some(key) = keys.get(i) {
                let action = if ctx.library.in_trash && *ctx.screen == Screen::Registry {
                    TileAction::Restore
                } else {
                    TileAction::Open
                };
                tile_pressed(ctx, action, key);
            }
        }
        Some(Hover::Start(_)) => {}
        // A click beside the menu closes it; one beside a dialog leaves it open.
        None => ctx.library.menu = None,
    }
}

/// Writes the open scene a while after it changed, at once on Ctrl+S, before leaving it and
/// when the window is closed; opens the note dialog a menu command asked for.
pub(super) fn autosave(
    time: Res<Time>,
    mut table: ResMut<Table>,
    mut library: ResMut<Library>,
    mut screen: ResMut<Screen>,
) {
    let now = time.elapsed_secs_f64();
    if table.is_changed()
        && library
            .saved_copy
            .as_ref()
            .is_none_or(|scene| !scene.same_content(&table.session.scene))
    {
        library.autosave.changed(now);
    }
    let wants = table.bypass_change_detection().session.wants.take();
    if wants == Some(Command::Floors) {
        library.dialog = Some(Dialog::floor_panel(&table.session));
        return;
    }
    if let Some(Command::FloorAction(action)) = wants {
        super::library_actions::floor_action(
            &mut Ctx {
                library: &mut library,
                table: Some(&mut table),
                screen: &mut screen,
            },
            action,
        );
        return;
    }
    if let Some(Command::CampaignHandouts | Command::PrepareHandouts) = wants {
        super::handouts::open_for_scene(&mut library, wants == Some(Command::PrepareHandouts));
        return;
    }
    if wants == Some(Command::SceneAudio)
        && let Some(Opened::Campaign { file, id }) = library.open.clone()
    {
        library.audio_panel = Some(super::audio::Panel::new(file, Some(id)));
        return;
    }
    if let Some(Command::StopOnStair(cell, feet)) = wants {
        library.dialog = Some(Dialog::StairPosition {
            cell,
            feet,
            text: String::new(),
        });
        return;
    }
    if let Some(Command::FloorPosition(cell)) = wants {
        let text = table
            .session
            .scene
            .floor_positions()
            .iter()
            .find(|position| position.pos == cell)
            .map(|position| position.label.clone())
            .unwrap_or_default();
        library.dialog = Some(Dialog::FloorPosition { cell, text });
        return;
    }
    if let Some(Command::AddNoteAt(cell) | Command::EditNoteAt(cell)) = wants {
        let text = table
            .session
            .scene
            .note_at(cell)
            .map(|n| n.text.clone())
            .unwrap_or_default();
        library.note_text_history.clear();
        library.dialog = Some(Dialog::Note { cell, text });
        return;
    }
    let mut written = true;
    if library.autosave.pending() && (wants.is_some() || library.autosave.due(now)) {
        written = write_open_scene(&mut library, &mut table, now);
    }
    // A scene that could not be written stays open, with the reason in the status line.
    if wants == Some(Command::ToRegistry) && written {
        let back = match library.open.take() {
            Some(Opened::Campaign { .. }) => Screen::Campaign,
            _ => Screen::Registry,
        };
        library.saved_copy = None;
        library.reload();
        *screen = back;
    }
}

/// The primary window's close button: the open scene is written first, and if that fails the
/// program stays open with the reason in the status line; a second press leaves anyway. The
/// table window's close button only closes that window.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_close(
    mut closing: MessageReader<WindowCloseRequested>,
    primary: Query<(), With<PrimaryWindow>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    time: Res<Time>,
    screen: Res<Screen>,
    table: Option<ResMut<Table>>,
    mut library: ResMut<Library>,
    mut warned: Local<bool>,
) {
    let mut table = table;
    for request in closing.read() {
        if !primary.contains(request.window) {
            commands.entity(request.window).despawn();
            continue;
        }
        let mut written = true;
        if let Some(table) = table.as_deref_mut()
            && *screen == Screen::Edit
            && library.autosave.pending()
        {
            written = write_open_scene(&mut library, table, time.elapsed_secs_f64());
        }
        if written || *warned {
            exit.write(AppExit::Success);
        } else {
            *warned = true;
            if let Some(table) = table.as_deref_mut() {
                let why = table.session.save_note.take().unwrap_or_default();
                table.session.save_note = Some(crate::tr_format!(
                    "Не сохранено: {why}. Закрой окно ещё раз, чтобы выйти без сохранения",
                    "Could not save: {why}. Close the window again to exit without saving"
                ));
            }
        }
    }
}

#[cfg(test)]
mod generator_tests;
