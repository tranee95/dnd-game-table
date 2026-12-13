//! The GM window's screens before the map: the start menu, the scene registry with its
//! buttons, tile menu and dialogs, and when an edited scene is saved. Positions are window
//! pixels with the origin at the top left, like [`TileRect`].

use std::path::PathBuf;

use crate::registry::{TileLayout, TileRect};

/// Height of the registry's top: the title and buttons, then the search field.
pub const HEADER_HEIGHT: f32 = 120.0;
/// Margin around the registry's parts.
pub const MARGIN: f32 = 16.0;
/// Seconds after the last change before an edited scene is saved.
pub const AUTOSAVE_DELAY: f64 = 2.0;
/// Longest scene name or tag line the GM can type.
pub const MAX_TYPED: usize = 80;

/// The starting size of an empty scene when no dimensions are entered.
pub const DEFAULT_SCENE_SIZE: (u32, u32) = (30, 20);

/// Parses the new scene's width and height in cells.
#[must_use]
pub fn new_scene_size(width: &str, height: &str) -> Option<crate::grid::GridSize> {
    let side = |value: &str, default| match value.trim() {
        "" => Some(default),
        digits => digits.parse().ok(),
    };
    crate::grid::GridSize::new(
        side(width, DEFAULT_SCENE_SIZE.0)?,
        side(height, DEFAULT_SCENE_SIZE.1)?,
    )
    .ok()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SceneField {
    #[default]
    Name,
    Width,
    Height,
    AutoExpand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloorAction {
    Below,
    Above,
    Add,
    AddBelow,
    Delete,
    Rename,
    ToggleContour,
    ShowOnTable,
    Preview,
}

impl FloorAction {
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Below => crate::tr!("Этаж ниже", "Floor below"),
            Self::Above => crate::tr!("Этаж выше", "Floor above"),
            Self::Add => crate::tr!("Создать этаж выше…", "Create floor above…"),
            Self::AddBelow => crate::tr!("Создать этаж ниже…", "Create floor below…"),
            Self::Delete => crate::tr!("Удалить выбранный этаж…", "Delete selected floor…"),
            Self::Rename => crate::tr!("Имя этажа", "Floor name"),
            Self::Preview => crate::tr!("Предпросмотр", "Preview"),
            Self::ShowOnTable => crate::tr!("Показать этаж на столе", "Show floor on table"),
            Self::ToggleContour => crate::tr!("Контур нижнего этажа", "Lower floor outline"),
        }
    }
}

#[must_use]
pub fn new_scene_fields(r: TileRect) -> [(SceneField, TileRect); 4] {
    let name = TileRect {
        x: r.x + MARGIN,
        y: r.y + 63.0,
        w: r.w - 2.0 * MARGIN,
        h: 32.0,
    };
    let width = TileRect {
        w: (name.w - MARGIN) / 2.0,
        y: name.y + 64.0,
        ..name
    };
    let height = TileRect {
        x: width.x + width.w + MARGIN,
        ..width
    };
    let toggle = TileRect {
        y: width.y + 40.0,
        ..name
    };
    [
        (SceneField::Name, name),
        (SceneField::Width, width),
        (SceneField::Height, height),
        (SceneField::AutoExpand, toggle),
    ]
}

const START_BUTTON: (f32, f32) = (380.0, 70.0);
const START_GAP: f32 = 20.0;
const BUTTON_HEIGHT: f32 = 40.0;
const MENU_ITEM: (f32, f32) = (230.0, 32.0);
const DIALOG: (f32, f32) = (460.0, 200.0);

/// The big buttons of the start menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartItem {
    Editor,
    Session,
}

impl StartItem {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Editor => crate::tr!("Редактор сцен", "Scene editor"),
            Self::Session => crate::tr!("Кампании и сессии", "Campaigns and sessions"),
        }
    }

    /// The small line under the label.
    #[must_use]
    pub fn note(self) -> &'static str {
        match self {
            Self::Editor => crate::tr!(
                "реестр сцен: создать, найти, изменить",
                "Create, find and edit scenes"
            ),
            Self::Session => crate::tr!(
                "продолжить игру с места остановки",
                "Resume play where you left off"
            ),
        }
    }
}

/// The highlighted destination follows pointer movement or the last keyboard step.
#[derive(Debug, Default)]
pub struct StartFocus {
    cursor: Option<(f32, f32)>,
    pointed: Option<StartItem>,
    selected: Option<StartItem>,
}

impl StartFocus {
    pub fn point(&mut self, cursor: Option<(f32, f32)>, pointed: Option<StartItem>) {
        if self.cursor != cursor || self.pointed != pointed {
            self.cursor = cursor;
            self.pointed = pointed;
            self.selected = pointed;
        }
    }

    pub fn step(&mut self, previous: bool) {
        self.selected = Some(match self.selected {
            Some(StartItem::Editor) => StartItem::Session,
            None if previous => StartItem::Session,
            Some(StartItem::Session) | None => StartItem::Editor,
        });
    }

    #[must_use]
    pub const fn selected(&self) -> Option<StartItem> {
        self.selected
    }
}

const UPDATE_CARD_TOP_FROM_BOTTOM: f32 = 120.0;

/// The home update card leaves the running version and a library notice below it.
#[must_use]
pub fn update_card(width: f32, height: f32) -> TileRect {
    let first_action = start_buttons(width, height)[0].1;
    TileRect {
        x: first_action.x,
        y: height - UPDATE_CARD_TOP_FROM_BOTTOM,
        w: first_action.w,
        h: 65.0,
    }
}

/// The same retry bounds are used for drawing and pointer input.
#[must_use]
pub fn update_retry(width: f32, height: f32) -> TileRect {
    let card = update_card(width, height);
    TileRect {
        x: card.x + card.w - 126.0,
        y: card.y + (card.h - 36.0) / 2.0,
        w: 115.0,
        h: 36.0,
    }
}

/// The two start buttons share the window centreline above the footer.
#[must_use]
pub fn start_buttons(width: f32, height: f32) -> [(StartItem, TileRect); 2] {
    let (max_width, h) = START_BUTTON;
    let w = max_width.min((width - 2.0 * MARGIN).max(0.0));
    let x = (width - w) / 2.0;
    let total = 2.0 * h + START_GAP;
    // The footer begins 120 px above the bottom, with an 8 px gap above it.
    let top = ((height - total) / 2.0 + 40.0)
        .min(height - UPDATE_CARD_TOP_FROM_BOTTOM - total - 8.0)
        .max(MARGIN);
    let first = TileRect { x, y: top, w, h };
    [
        (StartItem::Editor, first),
        (
            StartItem::Session,
            TileRect {
                y: top + h + START_GAP,
                ..first
            },
        ),
    ]
}

/// The item whose rectangle holds the point.
#[must_use]
pub fn hit<T: Copy>(items: &[(T, TileRect)], x: f32, y: f32) -> Option<T> {
    items
        .iter()
        .find(|(_, r)| r.contains(x, y))
        .map(|(item, _)| *item)
}

/// The buttons at the top of the registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryButton {
    NewScene,
    Generate,
    Import,
    Trash,
    Back,
}

/// What the registry screen is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryMode {
    /// Making and changing scenes.
    Browse,
    /// Deleted scenes, to bring back.
    Trash,
    /// Choosing a scene to copy into the campaign.
    Pick,
}

/// The label of the way back, the same on every screen.
pub const BACK_LABEL: &str = "← Назад";

#[must_use]
pub fn back_label() -> &'static str {
    crate::tr!(BACK_LABEL, "← Back")
}

/// The way back: the first button, in the top-left corner.
#[must_use]
pub fn back_rect() -> TileRect {
    TileRect {
        x: MARGIN,
        y: MARGIN,
        w: button_width(back_label()),
        h: BUTTON_HEIGHT,
    }
}

/// Where a screen's title starts: after the way back.
#[must_use]
pub fn title_left() -> f32 {
    let back = back_rect();
    back.x + back.w + 16.0
}

/// The way back in the corner, then the other buttons right-aligned.
fn with_back<T>(width: f32, back: T, labels: Vec<(T, String)>) -> Vec<(T, String, TileRect)> {
    let mut buttons = vec![(back, back_label().to_owned(), back_rect())];
    buttons.extend(right_buttons(width, labels));
    buttons
}

fn button_width(label: &str) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let letters = label.chars().count() as f32;
    letters * 9.0 + 32.0
}

/// The registry's buttons: the way back in the corner, the rest right-aligned on the first
/// line, or wrapped below the title when there is insufficient room.
#[must_use]
pub fn header_buttons(
    width: f32,
    mode: RegistryMode,
    trash_count: usize,
) -> Vec<(RegistryButton, String, TileRect)> {
    let labels = match mode {
        RegistryMode::Trash => Vec::new(),
        RegistryMode::Browse | RegistryMode::Pick => vec![
            (
                RegistryButton::NewScene,
                crate::tr!("+ Новая сцена", "+ New scene").to_owned(),
            ),
            (
                RegistryButton::Generate,
                crate::tr!("Генератор…", "Generate…").to_owned(),
            ),
            (
                RegistryButton::Import,
                crate::tr!("Импорт…", "Import…").to_owned(),
            ),
            (
                RegistryButton::Trash,
                crate::tr_format!("Корзина ({trash_count})", "Trash ({trash_count})"),
            ),
        ],
    };
    let labels = labels
        .into_iter()
        .filter(|(button, _)| mode != RegistryMode::Browse || *button != RegistryButton::Trash)
        .collect();
    let mut buttons = with_back(width, RegistryButton::Back, labels);
    // Leave room for the campaign picker title in either language.
    if buttons.get(1).is_some_and(|(_, _, r)| {
        r.x < title_left()
            + if mode == RegistryMode::Pick {
                375.0
            } else {
                170.0
            }
    }) {
        let mut x = MARGIN;
        let mut y = MARGIN + BUTTON_HEIGHT + 10.0;
        for (_, _, rect) in &mut buttons[1..] {
            if x > MARGIN && x + rect.w > width - MARGIN {
                x = MARGIN;
                y += BUTTON_HEIGHT + 10.0;
            }
            rect.x = x;
            rect.y = y;
            x += rect.w + 10.0;
        }
    }
    buttons
}

/// Buttons laid right-aligned on the first line, in order, each as wide as its label.
fn right_buttons<T>(width: f32, labels: Vec<(T, String)>) -> Vec<(T, String, TileRect)> {
    let widths: Vec<f32> = labels
        .iter()
        .map(|(_, label)| button_width(label))
        .collect();
    let gap = 10.0;
    #[allow(clippy::cast_precision_loss)]
    let gaps = gap * widths.len().saturating_sub(1).min(8) as f32;
    let mut x = width - MARGIN - widths.iter().sum::<f32>() - gaps;
    labels
        .into_iter()
        .zip(widths)
        .map(|((button, label), w)| {
            let rect = TileRect {
                x,
                y: MARGIN,
                w,
                h: BUTTON_HEIGHT,
            };
            x += w + gap;
            (button, label, rect)
        })
        .collect()
}

/// The buttons of the campaign screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CampaignButton {
    NewCampaign,
    AddScene,
    Settings,
    Audio,
    Handouts,
    /// Opens the scene play stopped on.
    Continue,
    Back,
}

/// The buttons over the list of campaigns.
#[must_use]
pub fn campaign_list_buttons(width: f32) -> Vec<(CampaignButton, String, TileRect)> {
    with_back(
        width,
        CampaignButton::Back,
        vec![(
            CampaignButton::NewCampaign,
            crate::tr!("+ Новая кампания", "+ New campaign").to_owned(),
        )],
    )
}

/// The buttons inside a campaign; "continue" only when play stopped on a scene.
#[must_use]
pub fn campaign_buttons(width: f32, can_continue: bool) -> Vec<(CampaignButton, String, TileRect)> {
    let mut labels = Vec::new();
    if can_continue {
        labels.push((
            CampaignButton::Continue,
            crate::tr!("▶ Продолжить игру", "▶ Continue game").to_owned(),
        ));
    }
    labels.extend([
        (
            CampaignButton::AddScene,
            crate::tr!("+ Сцена из реестра", "+ Add scene").to_owned(),
        ),
        (
            CampaignButton::Settings,
            crate::tr!("Настройки кампании", "Campaign settings").to_owned(),
        ),
    ]);
    let mut buttons = with_back(width, CampaignButton::Back, labels);
    if buttons[1].2.x < title_left() {
        let mut right = width - MARGIN;
        for (action, label, r) in buttons.iter_mut().rev() {
            match action {
                CampaignButton::Back => *label = "←".into(),
                CampaignButton::Continue => *label = crate::tr!("▶ Игра", "▶ Play").into(),
                CampaignButton::AddScene => *label = crate::tr!("+ Сцена", "+ Scene").into(),
                _ => {}
            }
            r.w = button_width(label) - 16.;
            right -= r.w;
            r.x = if *action == CampaignButton::Back {
                MARGIN
            } else {
                right
            };
            right -= 8.;
        }
    }
    let search = search_rect(width);
    let mut right = width - MARGIN;
    for (button, label) in [
        (CampaignButton::Audio, crate::tr!("Аудио", "Audio")),
        (
            CampaignButton::Handouts,
            crate::tr!("Раздаточные материалы", "Handouts"),
        ),
    ] {
        let w = button_width(label);
        buttons.push((
            button,
            label.to_owned(),
            TileRect {
                x: right - w,
                y: search.y,
                w,
                h: search.h,
            },
        ));
        right -= w + 8.0;
    }
    buttons
}

/// Settings available from a campaign's tile in the registry.
#[must_use]
pub fn campaign_settings_actions() -> Vec<TileAction> {
    vec![TileAction::Open, TileAction::Rename, TileAction::Delete]
}

/// The tile menu of a scene copy.
#[must_use]
pub fn campaign_tile_actions() -> Vec<TileAction> {
    vec![TileAction::Open, TileAction::Rename, TileAction::Delete]
}

/// The search field under the buttons, across the window.
#[must_use]
pub fn search_rect(width: f32) -> TileRect {
    TileRect {
        x: MARGIN,
        y: MARGIN + BUTTON_HEIGHT + 12.0,
        w: (width - 2.0 * MARGIN).max(1.0),
        h: 36.0,
    }
}

/// Centers of the players, last session and locations captions below the toolbar.
#[must_use]
pub fn campaign_caption_centers() -> [f32; 3] {
    let first = MARGIN + BUTTON_HEIGHT + 12.0;
    [first, first + 18.0, first + 36.0]
}

/// Where the tiles go: everything under the header.
#[must_use]
pub fn tiles_layout(width: f32, height: f32, count: usize, scroll: f32) -> TileLayout {
    tiles_below_header(width, height, count, scroll, HEADER_HEIGHT)
}

#[must_use]
pub fn tiles_below_header(
    width: f32,
    height: f32,
    count: usize,
    scroll: f32,
    top: f32,
) -> TileLayout {
    let layout = TileLayout {
        left: MARGIN,
        top,
        width: (width - 2.0 * MARGIN).max(1.0),
        height: (height - top - MARGIN).max(1.0),
        count,
        scroll: 0.0,
    };
    layout.scrolled(scroll)
}

/// What the right button's menu on a tile offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileAction {
    Open,
    Rename,
    Tags,
    Move,
    Delete,
    Restore,
}

impl TileAction {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => crate::tr!("Открыть", "Open"),
            Self::Rename => crate::tr!("Переименовать…", "Rename…"),
            Self::Move => crate::tr!("Переместить в…", "Move to…"),
            Self::Tags => crate::tr!("Теги…", "Tags…"),
            Self::Delete => crate::tr!("Удалить…", "Delete…"),
            Self::Restore => crate::tr!("Вернуть из корзины", "Restore from trash"),
        }
    }
}

/// The tile menu: a scene in the registry, or one in the trash.
#[must_use]
pub fn tile_actions(in_trash: bool) -> Vec<TileAction> {
    if in_trash {
        vec![TileAction::Restore]
    } else {
        vec![
            TileAction::Open,
            TileAction::Rename,
            TileAction::Tags,
            TileAction::Move,
            TileAction::Delete,
        ]
    }
}

/// A destination or navigation row in a scene card's folder menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderChoice {
    Unfiled,
    Folder(usize),
    Previous(usize),
    Next(usize),
}

/// Keep the unfiled destination and page controls accessible even in a short GM window.
#[must_use]
pub fn folder_choices(folders: usize, page: usize, height: f32) -> Vec<FolderChoice> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let capacity = (height / MENU_ITEM.1).floor() as usize;
    let per_page = if folders < capacity {
        folders.max(1)
    } else {
        capacity.saturating_sub(3).max(1)
    };
    let last = folders.saturating_sub(1) / per_page;
    let page = page.min(last);
    let first = page * per_page;
    let mut rows = vec![FolderChoice::Unfiled];
    if page > 0 {
        rows.push(FolderChoice::Previous(page - 1));
    }
    rows.extend((first..first.saturating_add(per_page).min(folders)).map(FolderChoice::Folder));
    if page < last {
        rows.push(FolderChoice::Next(page + 1));
    }
    rows
}

/// The menu's lines from the click down, moved left or up where it would leave the window.
#[must_use]
pub fn menu_rects(x: f32, y: f32, count: usize, width: f32, height: f32) -> Vec<TileRect> {
    let (w, h) = MENU_ITEM;
    #[allow(clippy::cast_precision_loss)]
    let total = count as f32 * h;
    let x = x.min(width - w).max(0.0);
    let y = y.min(height - total).max(0.0);
    (0..count)
        .map(|i| {
            #[allow(clippy::cast_precision_loss)]
            let y = y + i as f32 * h;
            TileRect { x, y, w, h }
        })
        .collect()
}

/// The dialog box in the middle of the window, and its "yes" and "no" buttons.
#[must_use]
pub fn dialog_rects(width: f32, height: f32) -> (TileRect, [(bool, TileRect); 2]) {
    dialog_rects_with_height(width, height, DIALOG.1)
}

#[must_use]
pub fn dialog_rects_with_height(
    width: f32,
    height: f32,
    panel_height: f32,
) -> (TileRect, [(bool, TileRect); 2]) {
    let (w, h) = (DIALOG.0.min(width), panel_height.min(height));
    let dialog = TileRect {
        x: (width - w) / 2.0,
        y: (height - h) / 2.0,
        w,
        h,
    };
    let (bw, bh) = (150.0_f32.min(w / 2.0 - 15.0), BUTTON_HEIGHT);
    let y = dialog.y + h - bh - MARGIN;
    let yes = TileRect {
        x: dialog.x + w - 2.0 * bw - 10.0 - MARGIN,
        y,
        w: bw,
        h: bh,
    };
    let no = TileRect {
        x: dialog.x + w - bw - MARGIN,
        ..yes
    };
    (dialog, [(true, yes), (false, no)])
}

/// Typing into a field: printable letters are added, Backspace takes the last one away, and
/// the text stays at most [`MAX_TYPED`] letters.
pub fn edit_text(text: &mut String, typed: &str, backspace: bool) {
    if backspace {
        text.pop();
    }
    let room = MAX_TYPED.saturating_sub(text.chars().count());
    text.extend(typed.chars().filter(|c| !c.is_control()).take(room));
}

/// When to save an edited scene: a while after the last change, so a stroke of the brush is
/// one write and not hundreds.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Autosave {
    changed_at: Option<f64>,
}

impl Autosave {
    /// The scene changed at `now` seconds.
    pub fn changed(&mut self, now: f64) {
        self.changed_at = Some(now);
    }

    /// Unsaved changes wait.
    #[must_use]
    pub fn pending(&self) -> bool {
        self.changed_at.is_some()
    }

    /// Time to save: changes wait and none came for [`AUTOSAVE_DELAY`] seconds.
    #[must_use]
    pub fn due(&self, now: f64) -> bool {
        self.changed_at.is_some_and(|at| now - at >= AUTOSAVE_DELAY)
    }

    /// The scene was written.
    pub fn saved(&mut self) {
        self.changed_at = None;
    }

    /// The write failed at `now` seconds: the changes still wait, and the next try comes
    /// after [`AUTOSAVE_DELAY`] seconds.
    pub fn failed(&mut self, now: f64) {
        self.changed_at = Some(now);
    }
}

/// Where the Documents folder may be, most likely first. Windows: the profile's `Documents`,
/// then the one `OneDrive` moves it to. Elsewhere: `XDG_DOCUMENTS_DIR`, then `~/Documents`.
#[must_use]
pub fn documents_candidates(windows: bool, var: impl Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let docs = |name: &str| var(name).map(|dir| PathBuf::from(dir).join("Documents"));
    if windows {
        ["USERPROFILE", "OneDrive"]
            .into_iter()
            .filter_map(docs)
            .collect()
    } else {
        var("XDG_DOCUMENTS_DIR")
            .map(PathBuf::from)
            .into_iter()
            .chain(docs("HOME"))
            .collect()
    }
}

/// The campaigns folder inside Documents.
#[must_use]
pub fn campaigns_dir(documents: PathBuf) -> PathBuf {
    data_campaigns_dir(&data_dir(&documents))
}

/// The registry folder inside Documents.
#[must_use]
pub fn registry_dir(documents: PathBuf) -> PathBuf {
    data_scenes_dir(&data_dir(&documents))
}

#[must_use]
pub fn data_dir(documents: &std::path::Path) -> PathBuf {
    documents.join("DnD Table")
}

#[must_use]
pub fn data_scenes_dir(root: &std::path::Path) -> PathBuf {
    root.join("Сцены")
}

#[must_use]
pub fn data_campaigns_dir(root: &std::path::Path) -> PathBuf {
    root.join("Кампании")
}

/// What Esc does on the screens before the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscapeStep {
    CloseDialog,
    CloseMenu,
    ClearSearch,
    GoBack,
    /// Not a menu screen: on the map Esc ends placing or a line instead.
    Nothing,
}

/// Esc closes what is on top: a dialog, a menu, the search (only where it is shown, and
/// not empty), then the screen goes back. `searching` is true where the search field shows.
#[must_use]
#[allow(clippy::fn_params_excessive_bools)] // four independent facts about what is open
pub fn escape_step(
    dialog: bool,
    menu: bool,
    search: &str,
    searching: bool,
    menu_screen: bool,
) -> EscapeStep {
    if dialog {
        EscapeStep::CloseDialog
    } else if menu {
        EscapeStep::CloseMenu
    } else if searching && !search.is_empty() {
        EscapeStep::ClearSearch
    } else if menu_screen {
        EscapeStep::GoBack
    } else {
        EscapeStep::Nothing
    }
}

/// The black cover the GM drops over the table so players see nothing: while the GM looks
/// for something on the map, or before the game starts. The program starts with it closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Curtain {
    closed: bool,
}

impl Default for Curtain {
    fn default() -> Self {
        Self { closed: true }
    }
}

impl Curtain {
    #[must_use]
    pub const fn is_closed(self) -> bool {
        self.closed
    }

    pub const fn toggle(&mut self) {
        self.closed = !self.closed;
    }

    /// Closes it: a scene that is opened does not reach the table until the GM opens the
    /// curtain, so the next scene's secrets are never shown by accident.
    pub const fn close(&mut self) {
        self.closed = true;
    }

    /// The table is black: the curtain is closed, or no map is open yet.
    #[must_use]
    pub const fn covers(self, map_open: bool) -> bool {
        self.closed || !map_open
    }

    /// What the GM's status line says while the table is closed.
    #[must_use]
    pub fn note(self) -> Option<&'static str> {
        if self.closed {
            Some(crate::tr!(
                "Шторка закрыта: игроки видят чёрный стол. Пробел открывает.",
                "Curtain closed. Press Space to show the map to players."
            ))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_scene_dimensions_accept_the_default_and_validate_both_sides() {
        let default = new_scene_size("", "").unwrap();
        assert_eq!((default.cols(), default.rows()), DEFAULT_SCENE_SIZE);
        let custom = new_scene_size(" 1000 ", " 1 ").unwrap();
        assert_eq!((custom.cols(), custom.rows()), (1000, 1));
        assert_eq!(
            new_scene_size("7", "").unwrap().rows(),
            DEFAULT_SCENE_SIZE.1
        );
        assert_eq!(
            new_scene_size("", "9").unwrap().cols(),
            DEFAULT_SCENE_SIZE.0
        );
        for invalid in ["0", "1001", "3×4", "foo"] {
            assert!(new_scene_size(invalid, "1").is_none());
            assert!(new_scene_size("1", invalid).is_none());
        }
    }

    #[test]
    fn esc_closes_what_is_on_top_first() {
        use EscapeStep::{ClearSearch, CloseDialog, CloseMenu, GoBack, Nothing};
        let step = |dialog, menu, search: &str, searching, menu_screen| {
            escape_step(dialog, menu, search, searching, menu_screen)
        };
        assert_eq!(step(true, true, "x", true, true), CloseDialog);
        assert_eq!(step(false, true, "x", true, true), CloseMenu);
        assert_eq!(step(false, false, "x", true, true), ClearSearch);
        assert_eq!(step(false, false, "", true, true), GoBack);
        assert_eq!(step(false, false, "", false, false), Nothing, "on the map");
        // A search typed on the registry, then left: the other screens show no search
        // field, so Esc there goes back and does not clear text nobody can see.
        assert_eq!(step(false, false, "склеп", false, true), GoBack);
    }

    #[test]
    fn closing_the_curtain_closes_it_whatever_it_was() {
        let mut curtain = Curtain::default();
        curtain.toggle();
        assert!(!curtain.is_closed());
        curtain.close();
        assert!(curtain.is_closed());
        curtain.close();
        assert!(
            curtain.is_closed(),
            "closing a closed curtain keeps it closed"
        );
    }

    fn inside(r: TileRect, w: f32, h: f32) -> bool {
        r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= w && r.y + r.h <= h
    }

    #[test]
    fn update_card_aligns_with_the_home_action_column() {
        for width in [420.0, 800.0, 1280.0] {
            let card = update_card(width, 720.0);
            let first = start_buttons(width, 720.0)[0].1;
            assert!((card.x - first.x).abs() < 0.01);
            assert!((card.w - first.w).abs() < 0.01);
        }
    }

    #[test]
    fn update_card_clears_actions_and_footer_at_minimum_window_size() {
        for (width, height) in [(420.0, 448.0), (1280.0, 720.0)] {
            let card = update_card(width, height);
            let retry = update_retry(width, height);
            assert!(
                start_buttons(width, height)
                    .iter()
                    .all(|(_, r)| r.y + r.h < card.y)
            );
            assert!(card.y + card.h <= height - 52.0);
            assert!(card.contains(retry.x, retry.y));
            assert!(card.contains(retry.x + retry.w, retry.y + retry.h));
        }
    }

    #[test]
    fn the_start_menu_has_two_destinations() {
        let buttons = start_buttons(1280.0, 720.0);
        let items: Vec<StartItem> = buttons.iter().map(|(i, _)| *i).collect();
        assert_eq!(items, [StartItem::Editor, StartItem::Session]);
        for (width, height) in [(420.0, 448.0), (1280.0, 720.0)] {
            for (_, r) in start_buttons(width, height) {
                assert!(inside(r, width, height));
                assert!((r.x + r.w / 2.0 - width / 2.0).abs() < 0.01);
                assert!(r.y + r.h <= height - 128.0, "space above the footer");
            }
        }
        assert!(
            buttons[0].1.y + buttons[0].1.h <= buttons[1].1.y,
            "in a column"
        );
        let r = buttons[1].1;
        assert_eq!(
            hit(&buttons, r.x + 5.0, r.y + 5.0),
            Some(StartItem::Session)
        );
        assert_eq!(hit(&buttons, 2.0, 2.0), None);
        assert_eq!(StartItem::Editor.label(), "Редактор сцен");
        assert_ne!(StartItem::Session.note(), "");
    }

    #[test]
    fn start_cards_keep_their_size_and_fit_a_small_window() {
        let [(_, first), (_, second)] = start_buttons(1440.0, 810.0);
        assert_eq!((first.w, first.h), (380.0, 70.0));
        assert_eq!((second.w, second.h), (first.w, first.h));
        let [(_, first), (_, second)] = start_buttons(300.0, 200.0);
        assert!(inside(first, 300.0, 200.0));
        assert!(inside(second, 300.0, 200.0));
        assert!(first.y + first.h < second.y);
    }

    #[test]
    fn start_focus_tracks_reentry_resize_and_keyboard() {
        let mut focus = StartFocus::default();
        let cursor = Some((50.0, 250.0));
        focus.point(cursor, Some(StartItem::Editor));
        focus.step(false);
        focus.point(cursor, Some(StartItem::Editor));
        assert_eq!(focus.selected(), Some(StartItem::Session));
        focus.point(cursor, None);
        assert_eq!(focus.selected(), None);
        focus = StartFocus::default();
        focus.point(cursor, Some(StartItem::Editor));
        assert_eq!(focus.selected(), Some(StartItem::Editor));
        focus.point(None, None);
        focus.step(true);
        assert_eq!(focus.selected(), Some(StartItem::Session));
    }

    #[test]
    fn the_registry_buttons_sit_right_and_the_trash_shows_its_count() {
        let buttons = header_buttons(1280.0, RegistryMode::Pick, 3);
        let kinds: Vec<RegistryButton> = buttons.iter().map(|(b, _, _)| *b).collect();
        assert_eq!(
            kinds,
            [
                RegistryButton::Back,
                RegistryButton::NewScene,
                RegistryButton::Generate,
                RegistryButton::Import,
                RegistryButton::Trash,
            ]
        );
        assert!(buttons[4].1.contains('3'));
        let last = buttons[4].2;
        assert!((last.x + last.w - (1280.0 - MARGIN)).abs() < 1.0);
        for pair in buttons.windows(2) {
            assert!(pair[0].2.x + pair[0].2.w <= pair[1].2.x, "left to right");
        }
        for (_, label, r) in &buttons {
            let letters = u16::try_from(label.chars().count()).unwrap();
            assert!(r.w >= f32::from(letters) * 7.0, "{label} fits");
            assert!(r.y + r.h <= search_rect(1280.0).y, "above the search");
        }
        assert_eq!(
            header_buttons(1280.0, RegistryMode::Browse, 3)
                .last()
                .unwrap()
                .0,
            RegistryButton::Import
        );
        let trash = header_buttons(1280.0, RegistryMode::Trash, 3);
        assert_eq!(trash.len(), 1);
        assert_eq!(trash[0].0, RegistryButton::Back);
    }

    #[test]
    fn every_screen_goes_back_from_the_top_left_corner() {
        let back = back_rect();
        assert!((back.x - MARGIN).abs() < f32::EPSILON);
        assert!((back.y - MARGIN).abs() < f32::EPSILON);
        assert!(
            title_left() >= back.x + back.w + 8.0,
            "the title follows the button"
        );
        let registry = [
            RegistryMode::Browse,
            RegistryMode::Trash,
            RegistryMode::Pick,
        ]
        .map(|mode| header_buttons(1280.0, mode, 0)[0].clone());
        for (button, label, rect) in registry {
            assert_eq!(button, RegistryButton::Back);
            assert_eq!(label, BACK_LABEL);
            assert_eq!(rect, back);
        }
        for buttons in [
            campaign_list_buttons(1280.0),
            campaign_buttons(1280.0, true),
            campaign_buttons(1280.0, false),
        ] {
            let backs: Vec<_> = buttons
                .iter()
                .filter(|(b, _, _)| *b == CampaignButton::Back)
                .collect();
            assert_eq!(backs.len(), 1);
            assert_eq!(backs[0].1, BACK_LABEL);
            assert_eq!(backs[0].2, back);
        }
        assert!(BACK_LABEL.contains("Назад"));
    }

    #[test]
    fn campaign_screens_have_their_buttons() {
        let list = campaign_list_buttons(1280.0);
        let kinds: Vec<CampaignButton> = list.iter().map(|(b, _, _)| *b).collect();
        assert_eq!(kinds, [CampaignButton::Back, CampaignButton::NewCampaign]);
        let inside = campaign_buttons(1280.0, true);
        let kinds: Vec<CampaignButton> = inside.iter().map(|(b, _, _)| *b).collect();
        assert_eq!(
            kinds,
            [
                CampaignButton::Back,
                CampaignButton::Continue,
                CampaignButton::AddScene,
                CampaignButton::Settings,
                CampaignButton::Audio,
                CampaignButton::Handouts,
            ]
        );
        let right_end = inside[3].2;
        assert!((right_end.x + right_end.w - (1280.0 - MARGIN)).abs() < 1.0);
        assert!(
            !campaign_buttons(1280.0, false)
                .iter()
                .any(|(b, _, _)| *b == CampaignButton::Continue)
        );
        assert_eq!(
            campaign_tile_actions(),
            [TileAction::Open, TileAction::Rename, TileAction::Delete]
        );
    }

    #[test]
    fn settings_leaves_all_campaign_header_actions_clickable_on_small_windows() {
        for width in [420., 560., 640.] {
            let buttons = campaign_buttons(width, true);
            let mut end = 0.;
            for (_, _, rect) in &buttons[..4] {
                assert!(rect.x >= end && rect.x + rect.w <= width);
                end = rect.x + rect.w;
            }
        }
    }

    #[test]
    fn campaign_caption_rows_fit_between_the_toolbar_and_scrolling_tiles() {
        let [first, second, heading] = campaign_caption_centers();
        let toolbar_bottom = MARGIN + BUTTON_HEIGHT;
        let half_line = 9.0;
        assert!(first - half_line >= toolbar_bottom + 2.0);
        assert!(second - first >= 2.0 * half_line);
        assert!(heading - second >= 2.0 * half_line);
        assert!(heading + half_line <= HEADER_HEIGHT - 6.0);
    }

    #[test]
    fn tiles_lie_under_the_header() {
        let layout = tiles_layout(1280.0, 720.0, 10, 0.0);
        assert!(layout.top >= HEADER_HEIGHT);
        assert!(layout.top + layout.height <= 720.0);
        assert!((layout.left - MARGIN).abs() < f32::EPSILON);
        assert!(layout.rect(0).y >= search_rect(1280.0).y + search_rect(1280.0).h);
        assert!((tiles_layout(1280.0, 720.0, 100, 50.0).scroll - 50.0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_tile_menu_offers_what_fits_where_the_scene_is() {
        assert_eq!(
            tile_actions(false),
            [
                TileAction::Open,
                TileAction::Rename,
                TileAction::Tags,
                TileAction::Move,
                TileAction::Delete
            ]
        );
        assert_eq!(tile_actions(true), [TileAction::Restore]);
        assert_eq!(TileAction::Delete.label(), "Удалить…");
    }

    #[test]
    fn menus_and_dialogs_stay_inside_the_window() {
        let rects = menu_rects(100.0, 100.0, 4, 1280.0, 720.0);
        assert_eq!(rects.len(), 4);
        assert!((rects[0].x - 100.0).abs() < f32::EPSILON && (rects[0].y - 100.0).abs() < 1.0);
        assert!(rects[0].y + rects[0].h <= rects[1].y);
        for r in menu_rects(1270.0, 710.0, 4, 1280.0, 720.0) {
            assert!(inside(r, 1280.0, 720.0), "{r:?}");
        }
        let (dialog, buttons) = dialog_rects(1280.0, 720.0);
        assert!(inside(dialog, 1280.0, 720.0));
        assert!(buttons[0].0 && !buttons[1].0);
        for (_, b) in buttons {
            assert!(b.x >= dialog.x && b.x + b.w <= dialog.x + dialog.w);
            assert!(b.y >= dialog.y && b.y + b.h <= dialog.y + dialog.h);
        }
        assert_eq!(
            hit(&buttons, buttons[1].1.x + 1.0, buttons[1].1.y + 1.0),
            Some(false)
        );
    }

    #[test]
    fn typing_adds_letters_and_backspace_takes_one_away() {
        let mut text = String::from("Таве");
        edit_text(&mut text, "рна", false);
        assert_eq!(text, "Таверна");
        edit_text(&mut text, "", true);
        assert_eq!(text, "Таверн");
        edit_text(&mut text, "\r\t\u{8}", false);
        assert_eq!(text, "Таверн", "control keys are not letters");
        let mut long = String::new();
        edit_text(&mut long, &"я".repeat(200), false);
        assert_eq!(long.chars().count(), MAX_TYPED);
        let mut empty = String::new();
        edit_text(&mut empty, "", true);
        assert_eq!(empty, "");
    }

    #[test]
    fn an_edited_scene_is_saved_a_while_after_the_last_change() {
        let mut save = Autosave::default();
        assert!(!save.pending() && !save.due(100.0));
        save.changed(10.0);
        assert!(save.pending());
        assert!(!save.due(11.0));
        save.changed(11.5);
        assert!(!save.due(13.0), "a new change waits again");
        assert!(save.due(13.5));
        save.saved();
        assert!(!save.pending() && !save.due(20.0));
    }

    #[test]
    fn a_failed_write_keeps_the_changes_waiting_and_is_tried_again() {
        let mut save = Autosave::default();
        save.changed(10.0);
        save.failed(12.0);
        assert!(save.pending(), "unsaved changes are still unsaved");
        assert!(!save.due(12.5), "no new try on every frame");
        assert!(save.due(14.0));
    }

    #[test]
    fn documents_are_found_in_the_profile_or_onedrive() {
        let vars = |name: &str| match name {
            "USERPROFILE" => Some(r"C:\Users\gm".to_owned()),
            "OneDrive" => Some(r"C:\Users\gm\OneDrive".to_owned()),
            "HOME" => Some("/home/gm".to_owned()),
            _ => None,
        };
        assert_eq!(
            documents_candidates(true, vars),
            [
                PathBuf::from(r"C:\Users\gm").join("Documents"),
                PathBuf::from(r"C:\Users\gm\OneDrive").join("Documents")
            ]
        );
        assert_eq!(
            documents_candidates(false, vars),
            [PathBuf::from("/home/gm").join("Documents")]
        );
        let xdg = |name: &str| match name {
            "XDG_DOCUMENTS_DIR" => Some("/data/docs".to_owned()),
            "HOME" => Some("/home/gm".to_owned()),
            _ => None,
        };
        assert_eq!(
            documents_candidates(false, xdg)[0],
            PathBuf::from("/data/docs")
        );
        assert_eq!(documents_candidates(true, |_| None), Vec::<PathBuf>::new());
        assert_eq!(
            campaigns_dir(PathBuf::from("docs")),
            PathBuf::from("docs").join("DnD Table").join("Кампании")
        );
        assert_eq!(
            registry_dir(PathBuf::from("docs")),
            PathBuf::from("docs").join("DnD Table").join("Сцены")
        );
    }

    #[test]
    fn the_program_starts_with_the_table_closed() {
        let curtain = Curtain::default();
        assert!(curtain.is_closed());
        assert!(curtain.covers(true), "even with a scene open");
    }

    #[test]
    fn the_curtain_opens_and_closes_again() {
        let mut curtain = Curtain::default();
        curtain.toggle();
        assert!(!curtain.is_closed());
        assert!(!curtain.covers(true), "the map shows");
        curtain.toggle();
        assert!(curtain.covers(true));
    }

    #[test]
    fn the_table_stays_black_while_the_gm_is_in_the_menus() {
        let mut curtain = Curtain::default();
        curtain.toggle();
        assert!(curtain.covers(false));
    }

    #[test]
    fn the_gm_is_told_the_table_is_closed() {
        let mut curtain = Curtain::default();
        let note = curtain.note().expect("a closed curtain is shown");
        assert!(note.contains("Шторка") && note.contains("Пробел"), "{note}");
        curtain.toggle();
        assert_eq!(curtain.note(), None);
    }
}
