//! Left tool palette and floating minimap in the top right of the GM map.
//! Geometry and hit testing come from table-core.

use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::text::{Justify, LineBreak, TextBounds, TextLayout};
use bevy::window::PrimaryWindow;
use table_core::files::atomic_write;
use table_core::grid::CellPos;
use table_core::menu::{Command, MenuInfo};
use table_core::palette::building::shows_materials;
use table_core::palette::mini::{MiniLayout, MiniState, MiniView};
use table_core::palette::{
    CHIP_FONT, COLUMNS, FAVORITES_FILE, Filter, HOTKEYS, PAD, PaletteItem, PaletteLayout, PanelHit,
    Picture, RECENT_MAX, TAB_FONT, Tab, caption, chips, favorites_from_text, favorites_to_text,
    minimap_fit, minimap_point, palette, remember, shown, tab_of, toggle_favorite,
};
use table_core::scene::Scene;
use table_core::screens::edit_text;
use table_core::toolbar::{Rect, label_width};
use table_core::viewport::TableFrameDrag;

use super::gm_menu::{GmMenu, menu_info};
use super::library::Library;
use super::library_draw::make_minimap;
use super::living::Art;
use super::{GmView, Table, apply, editor_layout, gm_map_view, scene_theme, ui_font};
use crate::textures::Pack;

pub(super) const Z_PANEL: f32 = 14.5;
const PANEL_BACK: Color = Color::srgb(0.11, 0.1, 0.09);
const EDGE: Color = Color::srgb(0.23, 0.2, 0.17);
const TILE: Color = Color::srgb(0.165, 0.15, 0.125);
const TILE_HOVER: Color = Color::srgb(0.25, 0.21, 0.15);
const FIELD: Color = Color::srgb(0.075, 0.07, 0.065);
const LIT: Color = Color::srgb(0.83, 0.65, 0.29);
const CHIP_ON: Color = Color::srgb(0.3, 0.23, 0.12);
const LABEL: Color = Color::srgb(0.93, 0.91, 0.86);
const DIM: Color = Color::srgb(0.62, 0.57, 0.49);
const HINT_BACK: Color = Color::srgba(0.05, 0.045, 0.04, 0.96);
const MINIMAP_BACK: Color = Color::srgb(0.05, 0.045, 0.04);
const SCALE_BUTTON_BACK: Color = Color::srgba(0.05, 0.045, 0.04, 0.8);
const GM_FRAME: Color = Color::srgb(0.96, 0.96, 0.94);
const GM_FRAME_OUTLINE: Color = Color::srgb(0.0, 0.0, 0.0);
pub(super) const TABLE_FRAME: Color = Color::srgb(0.9, 0.7, 0.3);
/// Rows scrolled by one notch of the wheel.
const WHEEL_ROWS: f32 = 1.0;
/// Pixels of a touchpad's scroll that make one row.
const PIXELS_PER_ROW: f32 = 60.0;
const NAME_FONT: f32 = 11.0;
/// Height of the name under a tile's picture.
const NAME_HEIGHT: f32 = 28.0;
const DIGITS: [KeyCode; HOTKEYS] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

/// Which frame a drag on the minimap moves.
#[derive(Debug, Clone, Copy)]
enum MinimapDrag {
    /// The left button: what the table shows.
    Table(TableFrameDrag),
    /// The right button: what the GM window shows.
    Gm,
}

// A floor filter is only meaningful while this group offers room floors.
// Temporary tools must not clear the saved room or railing palette.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum WallPalette {
    #[default]
    Standard,
    WithFloor,
    Railings,
}

#[derive(Default)]
struct PaletteState {
    filter: Filter,
    search: String,
    first_row: usize,
    recent: Vec<PaletteItem>,
}

#[derive(Resource, Default)]
pub(super) struct GmPanel {
    saved: std::collections::HashMap<(Tab, WallPalette), PaletteState>,
    walls: WallPalette,
    tab: Tab,
    filter: Filter,
    search: String,
    /// Keys go to the search line.
    typing: bool,
    first_row: usize,
    hover: Option<PanelHit>,
    favorites: Vec<String>,
    favorites_file: Option<std::path::PathBuf>,
    language: table_core::preferences::Language,
    recent: Vec<PaletteItem>,
    drag: Option<MinimapDrag>,
    /// The tab of what the left button did last frame: when it changes, the panel shows it.
    followed: Option<Tab>,
    list_offset: usize,
    /// Quick tools can scroll their own lists without losing the previous page.
    suspended_offset: usize,
    /// Touchpad pixels not yet making a whole row.
    wheel_rest: f32,
    /// The minimap's picture and the scene it shows.
    minimap: Option<Handle<Image>>,
    fog_mask: Option<Handle<Image>>,
    pub(super) mini: MiniState,
    minimap_scene: Option<Scene>,
    /// What the drawing shows.
    drawn_for: Option<String>,
}

pub(super) fn mini_layout(window: &Window, dock: bool) -> MiniLayout {
    let mut map = editor_layout(window).map;
    if dock {
        let right = super::campaign_panel::layout(window.width(), window.height(), true, false)
            .bounds
            .x;
        map.w = right - map.x;
    }
    MiniLayout::new(map)
}

pub(super) fn private_preview(library: Option<&Library>) -> bool {
    library.is_some_and(|l| {
        (l.scene_panel.is_open() && l.scene_panel.selection.selected().is_some())
            || l.handouts
                .panel
                .as_ref()
                .is_some_and(super::handouts::Panel::preview_open)
    })
}

impl GmPanel {
    pub(super) fn over_minimap(&self, window: &Window) -> bool {
        let editor = editor_layout(window);
        editor.side.is_some()
            && window
                .cursor_position()
                .is_some_and(|p| MiniLayout::new(editor.map).covers(self.mini, p.x, p.y))
    }

    fn visible_recent<'a>(
        &'a self,
        all: &'a [PaletteItem],
    ) -> impl Iterator<Item = &'a PaletteItem> {
        self.recent
            .iter()
            .filter_map(|r| all.iter().find(|it| it.key == r.key))
    }

    fn caption(&self) -> String {
        if self.filter == Filter::All {
            match self.tab {
                Tab::Walls if self.walls == WallPalette::Railings => {
                    return crate::tr!("ПЕРИЛА", "RAILINGS").into();
                }
                Tab::Spells => return crate::tr!("ЗАКЛИНАНИЯ", "SPELLS").into(),
                Tab::Terrain => return crate::tr!("ПОВЕРХНОСТИ", "SURFACES").into(),
                Tab::Doors => return crate::tr!("ДВЕРИ И ОКНА", "DOORS AND WINDOWS").into(),
                _ => (),
            }
        }
        caption(self.tab, &self.filter)
    }

    /// Keys go to the search line, not to the map's tools.
    pub(super) const fn typing(&self) -> bool {
        self.typing
    }
}

fn items(table: &Table, pack: Option<&Pack>, tab: Tab, info: &MenuInfo) -> Vec<PaletteItem> {
    pack.map_or_else(Vec::new, |p| {
        let mut items = palette(
            tab,
            &p.def,
            table
                .session
                .stroke_theme()
                .unwrap_or_else(|| scene_theme(table)),
            info,
            table.session.prop,
        );
        if tab == Tab::Walls && table.session.creating_room_floor() {
            let mut floor = info.clone();
            floor.tools.set_mode(table_core::tools::Mode::TerrainBrush);
            floor.paint = table_core::edit::Paint::Floor;
            let (theme, look) = table.session.room_floor_material();
            floor.look = look;
            let theme = theme.unwrap_or_else(|| scene_theme(table));
            items.extend(
                palette(Tab::Terrain, &p.def, theme, &floor, table.session.prop)
                    .into_iter()
                    .filter(|i| i.group == "floor"),
            );
        }
        items
    })
}

/// The tiles of the open tab, its chips, and which tiles are shown.
type Listing = (Vec<PaletteItem>, Vec<usize>, Vec<(String, Filter)>);

fn listing(table: &Table, pack: Option<&Pack>, panel: &GmPanel, info: &MenuInfo) -> Listing {
    if !shows_materials(&info.tools) {
        return (vec![], vec![], vec![]);
    }
    let all = if panel.tab == Tab::Spells {
        table_core::palette::game::spells(info)
    } else {
        items(table, pack, panel.tab, info)
    };
    let chip_list = chips(&all);
    let list = shown(&all, &panel.filter, &panel.search, &panel.favorites);
    (all, list, chip_list)
}

fn panel_layout(
    side: Rect,
    table: &Table,
    pack: Option<&Pack>,
    panel: &GmPanel,
    all: &[PaletteItem],
    count: usize,
    chip_list: &[(String, Filter)],
) -> PaletteLayout {
    let labels: Vec<String> = chip_list.iter().map(|(l, _)| l.clone()).collect();
    PaletteLayout::place_with_recent(
        side,
        &labels,
        count,
        panel.first_row,
        panel.visible_recent(all).count(),
    )
    .with_settings(
        &table.session,
        pack.and_then(|p| p.def.props.get(table.session.prop)),
    )
    .with_game_pack(
        &table.session,
        side,
        panel.list_offset,
        pack.map(|p| &p.def),
    )
}

fn favorites_path(library: Option<&Library>) -> Option<std::path::PathBuf> {
    library.map(|l| l.dir.join(FAVORITES_FILE))
}

fn open_tab(panel: &mut GmPanel, tab: Tab, walls: WallPalette) {
    if (panel.tab, panel.walls) == (tab, walls) {
        return;
    }
    let previous = PaletteState {
        filter: std::mem::take(&mut panel.filter),
        search: std::mem::take(&mut panel.search),
        first_row: panel.first_row,
        recent: std::mem::take(&mut panel.recent),
    };
    panel.saved.insert((panel.tab, panel.walls), previous);
    let state = panel.saved.remove(&(tab, walls)).unwrap_or_default();
    panel.tab = tab;
    panel.walls = walls;
    panel.filter = state.filter;
    panel.search = state.search;
    panel.first_row = state.first_row;
    panel.recent = state.recent;
    panel.typing = false;
    panel.hover = None;
    panel.wheel_rest = 0.;
}

/// Does a tile's commands and keeps it among the recent ones.
fn choose(table: &mut Table, pack: Option<&Pack>, panel: &mut GmPanel, item: &PaletteItem) {
    if panel.tab == Tab::Walls
        && table.session.creating_room_floor()
        && item.group == "floor"
        && let [_, table_core::menu::Command::SetMaterial(theme, look)] = item.commands.as_slice()
    {
        table.session.set_room_floor(*theme, *look);
        remember(&mut panel.recent, item);
        return;
    }
    for &command in &item.commands {
        apply(table, pack, command);
    }
    remember(&mut panel.recent, item);
}

/// Typing into the search line: Esc or Enter ends it.
fn type_search(panel: &mut GmPanel, typed: &mut MessageReader<KeyboardInput>) {
    if !panel.typing {
        typed.clear();
        return;
    }
    for key in typed.read() {
        if key.state != ButtonState::Pressed {
            continue;
        }
        match key.key_code {
            KeyCode::Escape | KeyCode::Enter | KeyCode::NumpadEnter => panel.typing = false,
            code => {
                let text = key.text.as_deref().unwrap_or("");
                let backspace = code == KeyCode::Backspace;
                if !text.is_empty() || backspace {
                    edit_text(&mut panel.search, text, backspace);
                    panel.first_row = 0;
                }
            }
        }
    }
}

/// The wheel scrolls the tiles, clicks open tabs and chips and choose tiles, a right click
/// keeps a tile among the favourites, keys 1 to 9 choose the first tiles in sight and a
/// drag on the minimap moves the table's frame (left button) or the GM's (right button).
/// The panel follows the left button to the tab of what it now puts on the map.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(super) fn handle_panel(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut typed: MessageReader<KeyboardInput>,
    mut wheel: MessageReader<MouseWheel>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    pack: Option<Res<Pack>>,
    library: Option<Res<Library>>,
    mut gm_view: ResMut<GmView>,
    mut table: ResMut<Table>,
    mut menu: ResMut<GmMenu>,
    mut panel: ResMut<GmPanel>,
) {
    let pack = pack.as_deref();
    let favorites_file = favorites_path(library.as_deref());
    let language = table_core::preferences::language();
    if panel.language != language || panel.favorites_file != favorites_file {
        panel.recent.clear();
        panel.saved.clear();
        panel.language = language;
    }
    if panel.favorites_file != favorites_file {
        panel.favorites = favorites_file
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map_or_else(Vec::new, |text| favorites_from_text(&text));
        panel.favorites_file = favorites_file;
    }
    let info = menu_info(&table, pack);
    let follow = tab_of(&info);
    let walls = if info.tools.railing() {
        WallPalette::Railings
    } else if table.session.creating_room_floor() {
        WallPalette::WithFloor
    } else {
        WallPalette::Standard
    };
    if follow != panel.followed || panel.walls != walls {
        if follow.is_none() && panel.followed.is_some() {
            panel.suspended_offset = panel.list_offset;
        }
        panel.list_offset =
            if panel.followed.is_none() && info.tools.on_map && follow == Some(panel.tab) {
                panel.suspended_offset
            } else {
                0
            };
        panel.followed = follow;
        if let Some(tab) = follow {
            open_tab(&mut panel, tab, walls);
        } else if panel.tab == Tab::Walls {
            open_tab(&mut panel, Tab::Walls, WallPalette::Standard);
        }
    }
    if let Some(key) = menu.chosen_tile.take() {
        let (all, _, _) = listing(&table, pack, &panel, &info);
        if let Some(index) = all.iter().position(|item| item.key == key) {
            panel.filter = Filter::All;
            panel.search.clear();
            panel.first_row = index / COLUMNS;
            panel.typing = false;
            remember(&mut panel.recent, &all[index]);
        }
    }
    if menu.searching() || !shows_materials(&info.tools) {
        panel.typing = false;
    }
    let dock_open = library.as_ref().is_some_and(|l| super::dock_open(l));
    if dock_open {
        panel.typing = false;
        typed.clear();
        if !menu.floor_popup {
            menu.close();
        }
        if !mouse.pressed(MouseButton::Left) {
            menu.release_click();
        }
    } else {
        type_search(&mut panel, &mut typed);
    }
    let Ok(window) = gm_windows.single() else {
        wheel.clear();
        return;
    };
    if !window.focused {
        wheel.clear();
        panel.drag = None;
        return;
    }
    let Some(side) = editor_layout(window).side else {
        wheel.clear();
        panel.drag = None;
        panel.typing = false;
        return;
    };
    let (all, list, chip_list) = listing(&table, pack, &panel, &info);
    let layout = panel_layout(side, &table, pack, &panel, &all, list.len(), &chip_list);

    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    if !dock_open
        && !panel.typing
        && !ctrl
        && !menu.is_open()
        && (info.editing || info.placing.is_some())
    {
        let sight = layout.in_sight();
        for (n, key) in DIGITS.iter().enumerate() {
            if keys.just_pressed(*key)
                && let Some(&at) = sight.get(n).and_then(|&i| list.get(i))
            {
                let item = all[at].clone();
                choose(&mut table, pack, &mut panel, &item);
            }
        }
    }
    let grid = table.session.scene.grid();
    let floating = mini_layout(window, dock_open);
    let show_mini = !private_preview(library.as_deref());
    if !show_mini || panel.mini.collapsed {
        panel.drag = None;
    }
    let projection @ (cell_px, left, top) =
        minimap_fit(floating.overview(), grid.cols(), grid.rows());
    // A drag on the minimap goes on while its button is held, wherever the mouse is.
    if let Some(drag) = panel.drag {
        let held = match drag {
            MinimapDrag::Table(_) => MouseButton::Left,
            MinimapDrag::Gm => MouseButton::Right,
        };
        let down = mouse.pressed(held);
        let table_released = held == MouseButton::Left && mouse.just_released(held);
        if (!down && !table_released) || mouse.just_pressed(held) || menu.is_open() {
            panel.drag = None;
        } else if let Some(cursor) = window.cursor_position() {
            match drag {
                MinimapDrag::Table(drag) => {
                    let viewport = table.session.viewport;
                    let after = drag.moved(
                        viewport,
                        grid,
                        ((cursor.x - left) / cell_px, (cursor.y - top) / cell_px),
                    );
                    if after != viewport {
                        table.session.viewport = after;
                    }
                }
                MinimapDrag::Gm => {
                    let (fx, fy) = minimap_point(
                        floating.overview(),
                        grid.cols(),
                        grid.rows(),
                        cursor.x,
                        cursor.y,
                    );
                    let view = gm_map_view(window, &gm_view);
                    let zoom = gm_view.zoom.centered(view, grid, fx, fy);
                    if zoom != gm_view.zoom {
                        gm_view.zoom = zoom;
                    }
                }
            }
            menu.swallow_click();
        }
        if !down {
            panel.drag = None;
        }
    }
    let Some(cursor) = window.cursor_position() else {
        wheel.clear();
        if panel.hover.is_some() {
            panel.hover = None;
        }
        return;
    };
    let over_mini = show_mini && floating.covers(panel.mini, cursor.x, cursor.y);
    let over = side.contains(cursor.x, cursor.y) || over_mini;
    if !over {
        // The wheel over the map is the map's.
        if mouse.just_pressed(MouseButton::Left) && panel.typing {
            panel.typing = false;
        }
        if panel.hover.is_some() {
            panel.hover = None;
        }
        return;
    }
    let delta: f32 = wheel
        .read()
        .map(|m| match m.unit {
            MouseScrollUnit::Line => m.y * WHEEL_ROWS,
            MouseScrollUnit::Pixel => m.y / PIXELS_PER_ROW,
        })
        .sum();
    if delta != 0.0 && !over_mini && !menu.blocks_panel() {
        let rows = panel.wheel_rest - delta;
        let whole = rows.trunc();
        panel.wheel_rest = rows - whole;
        let (max, offset) = if layout.hide_materials {
            (layout.list_max, &mut panel.list_offset)
        } else {
            (layout.max_first_row(list.len()), &mut panel.first_row)
        };
        // Small: a few rows a frame.
        #[allow(clippy::cast_possible_truncation)]
        let step = whole as i64;
        let first = i64::try_from((*offset).min(max))
            .unwrap_or(0)
            .saturating_add(step)
            .clamp(0, i64::try_from(max).unwrap_or(0));
        *offset = usize::try_from(first).unwrap_or(0);
    }
    let hover = if over_mini {
        floating.at(panel.mini, cursor.x, cursor.y)
    } else {
        layout.at(cursor.x, cursor.y)
    }
    .filter(|_| !menu.is_open());
    if hover != panel.hover {
        panel.hover = hover;
    }
    if menu.blocks_panel() {
        return;
    }
    if mouse.just_pressed(MouseButton::Right) {
        match hover {
            Some(PanelHit::Item(i)) => {
                if let Some(&at) = list.get(i) {
                    toggle_favorite(&mut panel.favorites, &all[at].key);
                    if let Some(path) = favorites_path(library.as_deref()) {
                        // A favourite that fails to save is still kept until the program ends.
                        let _ = atomic_write(&path, favorites_to_text(&panel.favorites).as_bytes());
                    }
                }
            }
            Some(PanelHit::Minimap) if panel.mini.view != MiniView::Players => {
                panel.drag = Some(MinimapDrag::Gm);
            }
            _ => {}
        }
        return;
    }
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    panel.typing = hover == Some(PanelHit::Search);
    if over_mini {
        menu.swallow_click();
    }
    match hover {
        Some(PanelHit::FoldMini) => {
            panel.drag = None;
            panel.mini.collapsed = !panel.mini.collapsed;
        }
        Some(hit @ (PanelHit::Lock | PanelHit::Players | PanelHit::Compare)) => {
            panel.drag = None;
            panel.mini.toggle(hit);
            menu.swallow_click();
        }
        Some(PanelHit::TableLarger | PanelHit::TableSmaller | PanelHit::Minimap)
            if !panel.mini.can_move_table() =>
        {
            menu.swallow_click();
        }
        Some(hit @ (PanelHit::TableLarger | PanelHit::TableSmaller)) => {
            if let Some(command) = hit.calibration_command() {
                apply(&mut table, pack, command);
            }
        }
        Some(PanelHit::Minimap) => {
            let mut viewport = table.session.viewport;
            let frame = viewport.shown(grid).projected(projection);
            let point = ((cursor.x - left) / cell_px, (cursor.y - top) / cell_px);
            if !frame.contains(cursor.x, cursor.y) {
                let (fx, fy) = minimap_point(
                    floating.overview(),
                    grid.cols(),
                    grid.rows(),
                    cursor.x,
                    cursor.y,
                );
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    clippy::cast_precision_loss
                )]
                let cell = CellPos::new(
                    ((fx * grid.cols() as f32) as u32).min(grid.cols() - 1),
                    ((fy * grid.rows() as f32) as u32).min(grid.rows() - 1),
                );
                viewport.center_on(cell, grid);
                if viewport != table.session.viewport {
                    table.session.viewport = viewport;
                }
            }
            panel.drag = Some(MinimapDrag::Table(TableFrameDrag::new(viewport, point)));
            menu.swallow_click();
        }
        Some(PanelHit::Setting(i)) => {
            use table_core::game_tools::{GameAction as A, fog_confirmation};
            match layout.settings[i].command {
                Some(Command::Game(A::AskFog(reveal))) => {
                    menu.open_at(fog_confirmation(reveal), cursor.x, cursor.y, window);
                }
                Some(Command::Game(A::Scroll(first))) => panel.list_offset = first,
                Some(cmd) => {
                    // The open campaign dock bypasses the editor's normal begin_edit system.
                    if dock_open
                        && matches!(
                            cmd,
                            Command::RemoveObject(_)
                                | Command::ToggleArea(_)
                                | Command::Game(
                                    A::Turn(..)
                                        | A::Remove(_)
                                        | A::RemoveLight(_)
                                        | A::RemoveCast(_)
                                )
                        )
                    {
                        table.session.begin_edit();
                    }
                    if matches!(cmd, Command::Game(A::List(_))) {
                        panel.list_offset = 0;
                    }
                    apply(&mut table, pack, cmd);
                }
                None => (),
            }
        }
        Some(PanelHit::Tab(tab @ (Tab::Fog | Tab::Spells))) => {
            use table_core::tools::Mode;
            apply(
                &mut table,
                pack,
                Command::SetMode(if tab == Tab::Fog {
                    Mode::FogBrush
                } else {
                    Mode::SpellCast
                }),
            );
        }
        Some(PanelHit::Tab(tab)) => open_tab(&mut panel, tab, WallPalette::Standard),
        Some(PanelHit::Chip(i)) => {
            let index = if layout.chip(1).is_none() && chip_list.len() > 1 {
                let current = chip_list
                    .iter()
                    .position(|(_, f)| *f == panel.filter)
                    .unwrap_or(0);
                (current + 1) % chip_list.len()
            } else {
                i
            };
            if let Some((_, filter)) = chip_list.get(index) {
                panel.filter = filter.clone();
                panel.first_row = 0;
            }
        }
        Some(PanelHit::Recent(i)) => {
            let recent = panel.visible_recent(&all).nth(i).cloned();
            if let Some(item) = recent {
                choose(&mut table, pack, &mut panel, &item);
            }
        }
        Some(PanelHit::Item(i)) => {
            if let Some(&at) = list.get(i) {
                choose(&mut table, pack, &mut panel, &all[at]);
            }
        }
        Some(PanelHit::Search) | None => {}
    }
    // A press on the panel never reaches the map.
    menu.swallow_click();
}

#[derive(Component)]
pub(super) struct PanelPart;

/// The picture of a tile fitted in `room`, keeping its proportions.
pub(super) fn picture_sprite(
    picture: &Picture,
    room: Vec2,
    pack: Option<&Pack>,
    art: Option<&Art>,
    icons: Option<&super::gm_bar::Icons>,
) -> Option<Sprite> {
    let fitted = |w: f32, h: f32| {
        let scale = (room.x / w.max(1.0)).min(room.y / h.max(1.0));
        Vec2::new(w * scale, h * scale)
    };
    match picture {
        Picture::Material(id) => pack.and_then(|p| {
            let tile = p.tiles.get(id)?;
            #[allow(clippy::cast_precision_loss)]
            let cell = p.def.cell_px as f32;
            Some(Sprite {
                image: tile.image.clone(),
                rect: Some(bevy::math::Rect::new(0.0, 0.0, cell, cell)),
                custom_size: Some(Vec2::splat(room.x.min(room.y))),
                ..default()
            })
        }),
        Picture::Prop(id) => pack.and_then(|p| {
            let tile = p.props.get(id)?;
            #[allow(clippy::cast_precision_loss)]
            let fit = fitted(tile.width as f32, tile.height as f32);
            Some(Sprite {
                image: tile.image.clone(),
                custom_size: Some(fit),
                ..default()
            })
        }),
        Picture::Effect(look) => art.and_then(|a| {
            let (image, aspect) = a.0.get(look)?;
            Some(Sprite {
                image: image.clone(),
                custom_size: Some(fitted(1.0, *aspect)),
                ..default()
            })
        }),
        Picture::Opening(icon) => Some(Sprite {
            image: icons?.0.get(icon)?.clone(),
            custom_size: Some(fitted(1., 1.) * 0.88),
            color: Color::srgb(0.93, 0.91, 0.86),
            ..default()
        }),
    }
}

/// The pieces of a dashed frame round `r`, `w` thick.
pub(super) fn dashed(r: Rect, w: f32, dash: f32, gap: f32) -> Vec<Rect> {
    let mut out = Vec::new();
    let mut x = r.x;
    while x < r.x + r.w {
        let len = dash.min(r.x + r.w - x);
        out.push(Rect {
            x,
            y: r.y,
            w: len,
            h: w,
        });
        out.push(Rect {
            x,
            y: r.y + r.h - w,
            w: len,
            h: w,
        });
        x += dash + gap;
    }
    let mut y = r.y;
    while y < r.y + r.h {
        let len = dash.min(r.y + r.h - y);
        out.push(Rect {
            x: r.x,
            y,
            w,
            h: len,
        });
        out.push(Rect {
            x: r.x + r.w - w,
            y,
            w,
            h: len,
        });
        y += dash + gap;
    }
    out
}

/// The four sides of a frame round `r`, `w` thick.
const fn frame(r: Rect, w: f32) -> [Rect; 4] {
    [
        Rect {
            x: r.x,
            y: r.y,
            w: r.w,
            h: w,
        },
        Rect {
            x: r.x,
            y: r.y + r.h - w,
            w: r.w,
            h: w,
        },
        Rect {
            x: r.x,
            y: r.y,
            w,
            h: r.h,
        },
        Rect {
            x: r.x + r.w - w,
            y: r.y,
            w,
            h: r.h,
        },
    ]
}

const fn grown(r: Rect, by: f32) -> Rect {
    Rect {
        x: r.x - by,
        y: r.y - by,
        w: r.w + 2.0 * by,
        h: r.h + 2.0 * by,
    }
}

/// The text of a tooltip and the part of the panel it hangs under.
fn tooltip(
    panel: &GmPanel,
    floating: &MiniLayout,
    layout: &PaletteLayout,
    all: &[PaletteItem],
    list: &[usize],
) -> Option<(String, Rect)> {
    match panel.hover? {
        PanelHit::Item(place) => {
            let item = &all[*list.get(place)?];
            let size = item.cells.map_or_else(String::new, |(w, h)| {
                crate::tr_format!(" · {w}×{h} клеток", " · {w}×{h} cells")
            });
            Some((
                crate::tr_format!(
                    "{}{size}\nПКМ — в избранное",
                    "{}{size}\nRight click to favorite",
                    item.name
                ),
                layout.tile(place)?,
            ))
        }
        PanelHit::Recent(i) => Some((
            panel.visible_recent(all).nth(i)?.name.clone(),
            layout.recent(i)?,
        )),
        hit @ (PanelHit::Lock | PanelHit::Players | PanelHit::Compare) => {
            let rect = floating
                .mini_buttons()
                .into_iter()
                .find(|(h, _)| *h == hit)?
                .1;
            let description = match hit {
                PanelHit::Lock => crate::tr!(
                    "Блокировать сдвиг и масштаб стола на мини-карте",
                    "Lock table movement and scale on this panel"
                ),
                PanelHit::Players => crate::tr!(
                    "Переключить обзор и вид игроков",
                    "Switch overview and player view"
                ),
                _ => crate::tr!(
                    "Сравнить обзор с экраном игроков",
                    "Compare overview with player display"
                ),
            };
            Some((description.into(), rect))
        }
        PanelHit::Minimap if panel.mini.view == MiniView::Players => None,
        PanelHit::Minimap if panel.mini.locked => Some((
            crate::tr!(
                "Стол заблокирован · ПКМ — камера мастера",
                "Table locked · right drag moves GM"
            )
            .into(),
            floating.minimap,
        )),
        PanelHit::Minimap => Some((
            crate::tr!(
                "ЛКМ — перейти или потянуть рамку стола\nПКМ — двигать вид ведущего",
                "Left click to jump or drag the table frame\nRight drag to move the GM view"
            )
            .to_owned(),
            Rect {
                y: floating.minimap.y + floating.minimap.h - 22.0,
                h: 0.0,
                ..floating.minimap
            },
        )),
        PanelHit::TableLarger | PanelHit::TableSmaller => {
            let hit = panel.hover?;
            let (_, rect) = floating
                .table_scale_buttons()
                .into_iter()
                .find(|(button, _)| *button == hit)?;
            let description = if hit == PanelHit::TableLarger {
                crate::tr!("Увеличить клетку на столе", "Increase table cell size")
            } else {
                crate::tr!("Уменьшить клетку на столе", "Decrease table cell size")
            };
            Some((description.to_owned(), rect))
        }
        PanelHit::Setting(i) => {
            let field = layout.settings.get(i)?;
            (field.command.is_some()
                || field.hint != field.text
                || label_width(&field.text, 12.) > field.rect.w)
                .then(|| (field.hint.clone(), field.rect))
        }
        PanelHit::FoldMini | PanelHit::Tab(_) | PanelHit::Search | PanelHit::Chip(_) => None,
    }
}

/// Draws the panel again when anything it shows changed.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(super) fn redraw_panel(
    library: Option<Res<Library>>,
    player: Option<Res<super::window::PlayerFrame>>,
    mut commands: Commands,
    table: Res<Table>,
    gm_view: Res<GmView>,
    pack: Option<Res<Pack>>,
    art: Option<Res<Art>>,
    icons: Option<Res<super::gm_bar::Icons>>,
    mut images: ResMut<Assets<Image>>,
    mut panel: ResMut<GmPanel>,
    old: Query<Entity, With<PanelPart>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
) {
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let pack_changed = pack.as_ref().is_some_and(Res::is_changed);
    let pack = pack.as_deref();
    let art = art.as_deref();
    let shown_floor = table.session.table_floor();
    let world = table.session.scene.at_floor(shown_floor);
    let cached = panel.minimap_scene.as_ref();
    let new_picture = pack_changed
        || cached.is_none_or(|previous| table.is_changed() && !previous.same_minimap(&world));
    let fog_changed = new_picture
        || cached.is_none_or(|previous| table.is_changed() && !previous.same_floor_fog(&world));
    if new_picture {
        let image = make_minimap(&world, pack);
        if let Some(handle) = &panel.minimap {
            let _ = images.insert(handle, image);
        } else {
            panel.minimap = Some(images.add(image));
        }
    }
    if fog_changed {
        let mut image =
            super::library_draw::preview_image(table_core::palette::mini::fog_mask(&world));
        image.texture_descriptor.label = Some("dnd_minimap_fog");
        if let Some(handle) = &panel.fog_mask {
            let _ = images.insert(handle, image);
        } else {
            panel.fog_mask = Some(images.add(image));
        }
        panel.minimap_scene = Some(world.into_owned());
    }
    let Some(side) = editor_layout(window).side else {
        if panel.drawn_for.take().is_some() {
            for entity in &old {
                commands.entity(entity).despawn();
            }
        }
        return;
    };
    let info = menu_info(&table, pack);
    let (all, list, chip_list) = listing(&table, pack, &panel, &info);
    let layout = panel_layout(side, &table, pack, &panel, &all, list.len(), &chip_list);
    let grid = table.session.scene.grid();
    let view = gm_map_view(window, &gm_view);
    let shown_cells = table.session.viewport.shown(grid);
    let dock = library.as_deref().is_some_and(super::dock_open);
    let floating = mini_layout(window, dock);
    let show_mini = !private_preview(library.as_deref());
    let mini_state = (
        dock,
        show_mini,
        panel.mini,
        // A recreated player frame can have the same dimensions as the old one.
        player.as_ref().map(|frame| frame.0.id()),
        table.session.viewport.calibration().cell_px(),
        table.session.viewport.turn(),
        table.session.viewport.screen(),
        table.session.scene.active_floor(),
        shown_floor,
        table.session.curtain.is_closed(),
    );
    let key = format!(
        "{mini_state:?} {}x{} {:?} {:?} {:?} {:?} {} {} {:?} {:?} {:?} {:?} {:?} {:?} {} {} {}",
        window.width(),
        window.height(),
        layout.settings,
        (panel.tab, panel.walls),
        panel.filter,
        panel.search,
        panel.typing,
        panel.first_row,
        panel.hover,
        all.iter().map(|i| i.active).collect::<Vec<bool>>(),
        panel.favorites,
        panel.recent.iter().map(|r| &r.key).collect::<Vec<_>>(),
        view.visible(grid),
        shown_cells,
        scene_theme(&table).0,
        pack.is_some(),
        gm_view.table_frame,
    );
    if !new_picture && panel.drawn_for.as_ref() == Some(&key) {
        return;
    }
    panel.drawn_for = Some(key);
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let to_world = |x: f32, y: f32| Vec2::new(x - window.width() / 2.0, window.height() / 2.0 - y);
    let rect = |commands: &mut Commands, r: Rect, color: Color, z: f32| {
        if r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let at = to_world(r.x + r.w / 2.0, r.y + r.h / 2.0);
        commands.spawn((
            PanelPart,
            Sprite::from_color(color, Vec2::new(r.w, r.h)),
            Transform::from_xyz(at.x, at.y, z),
        ));
    };
    let text = |commands: &mut Commands,
                s: &str,
                (x, y): (f32, f32),
                size: f32,
                color: Color,
                anchor: Anchor| {
        let at = to_world(x, y);
        commands.spawn((
            PanelPart,
            Text2d::new(s.to_owned()),
            ui_font(size),
            TextColor(color),
            anchor,
            Transform::from_xyz(at.x, at.y, Z_PANEL + 0.3),
        ));
    };
    rect(&mut commands, side, PANEL_BACK, Z_PANEL);
    rect(
        &mut commands,
        Rect {
            x: side.x + side.w - 1.,
            w: 1.0,
            ..side
        },
        EDGE,
        Z_PANEL + 0.05,
    );

    if show_mini {
        let button = floating.fold_button(panel.mini.collapsed);
        let label = MiniLayout::fold_label(panel.mini.collapsed);
        let background = if panel.mini.collapsed { CHIP_ON } else { EDGE };
        rect(&mut commands, button, background, Z_PANEL + 0.21);
        text(
            &mut commands,
            label,
            (button.x + button.w / 2., button.y + button.h / 2.),
            12.,
            if panel.hover == Some(PanelHit::FoldMini) {
                LIT
            } else {
                LABEL
            },
            Anchor::CENTER,
        );
    }
    if show_mini && !panel.mini.collapsed {
        let layout = &floating;
        let mini = floating.minimap;
        rect(&mut commands, mini, MINIMAP_BACK, Z_PANEL + 0.05);
        let image_at = |commands: &mut Commands, image: Handle<Image>, r: Rect, z: f32| {
            let at = to_world(r.x + r.w / 2., r.y + r.h / 2.);
            commands.spawn((
                PanelPart,
                Sprite {
                    image,
                    custom_size: Some(Vec2::new(r.w, r.h)),
                    ..default()
                },
                Transform::from_xyz(at.x, at.y, z),
            ));
        };
        let same = shown_floor == table.session.scene.active_floor();
        if panel.mini.view != MiniView::Players {
            let (cell, left, top) = minimap_fit(layout.overview(), grid.cols(), grid.rows());
            #[allow(clippy::cast_precision_loss)]
            let picture = Rect {
                x: left,
                y: top,
                w: grid.cols() as f32 * cell,
                h: grid.rows() as f32 * cell,
            };
            if let Some(image) = panel.minimap.clone() {
                image_at(&mut commands, image, picture, Z_PANEL + 0.1);
            }
            if let Some(mask) = panel.fog_mask.clone() {
                image_at(&mut commands, mask, picture, Z_PANEL + 0.12);
            }
            if same {
                let (x0, y0, x1, y1) = view.visible(grid);
                let gm = Rect {
                    x: left + x0 * cell,
                    y: top + y0 * cell,
                    w: (x1 - x0) * cell,
                    h: (y1 - y0) * cell,
                };
                for r in frame(grown(gm, 1.), 4.) {
                    rect(&mut commands, r, GM_FRAME_OUTLINE, Z_PANEL + 0.15);
                }
                for r in frame(gm, 2.) {
                    rect(&mut commands, r, GM_FRAME, Z_PANEL + 0.16);
                }
            }
            let tabletop = shown_cells.projected((cell, left, top));
            for r in dashed(tabletop, 2., 6., 4.) {
                rect(&mut commands, r, TABLE_FRAME, Z_PANEL + 0.17);
            }
            let turn = table.session.viewport.turn();
            let (x, y) = table_core::palette::mini::direction(tabletop, turn);
            // Rasterize the triangle in logical pixels so it works without symbol fonts.
            for n in 0_u8..7 {
                let d = f32::from(n);
                let w = 13. - d * 2.;
                let marker = match turn {
                    0 => Rect {
                        x: x - w / 2.,
                        y: y + 5. - d,
                        w,
                        h: 1.2,
                    },
                    1 => Rect {
                        x: x + 5. - d,
                        y: y - w / 2.,
                        w: 1.2,
                        h: w,
                    },
                    2 => Rect {
                        x: x - w / 2.,
                        y: y - 5. + d,
                        w,
                        h: 1.2,
                    },
                    _ => Rect {
                        x: x - 5. + d,
                        y: y - w / 2.,
                        w: 1.2,
                        h: w,
                    },
                };
                rect(&mut commands, marker, TABLE_FRAME, Z_PANEL + 0.2);
            }
        }
        if panel.mini.view != MiniView::Overview
            && let Some(source) = player
        {
            let area = if panel.mini.view == MiniView::Compare {
                layout.comparison()
            } else {
                layout.overview()
            };
            let screen = table.session.viewport.screen();
            let (px, x, y) = minimap_fit(area, screen.width_px, screen.height_px);
            #[allow(clippy::cast_precision_loss)]
            let preview_bounds = Rect {
                x,
                y,
                w: px * screen.width_px as f32,
                h: px * screen.height_px as f32,
            };
            rect(&mut commands, grown(area, 2.), EDGE, Z_PANEL + 0.08);
            rect(&mut commands, area, Color::BLACK, Z_PANEL + 0.09);
            image_at(
                &mut commands,
                source.0.clone(),
                preview_bounds,
                Z_PANEL + 0.12,
            );
        }
        for (hit, button) in layout.mini_buttons() {
            let (name, on) = match hit {
                PanelHit::Players => (
                    if panel.mini.view == MiniView::Players {
                        crate::tr!("Обзор", "Overview")
                    } else {
                        crate::tr!("Игроки", "Players")
                    },
                    panel.mini.view == MiniView::Players,
                ),
                PanelHit::Compare => (
                    crate::tr!("Рядом", "Compare"),
                    panel.mini.view == MiniView::Compare,
                ),
                _ => (crate::tr!("Замок", "Lock"), panel.mini.locked),
            };
            rect(
                &mut commands,
                button,
                if on {
                    Color::srgb(0.46, 0.32, 0.11)
                } else {
                    EDGE
                },
                Z_PANEL + 0.21,
            );
            text(
                &mut commands,
                name,
                (button.x + button.w / 2., button.y + button.h / 2.),
                12.,
                if on || panel.hover == Some(hit) {
                    Color::WHITE
                } else {
                    LABEL
                },
                Anchor::CENTER,
            );
        }
        if mini.h >= 136. {
            let px = table.session.viewport.calibration().cell_px();
            let stats = crate::tr_format!("{px} пкс", "{px} px");
            text(
                &mut commands,
                &stats,
                (mini.x + mini.w - 35., mini.y + 125.),
                11.,
                DIM,
                Anchor::CENTER,
            );
        }
        for (hit, button) in layout.table_scale_buttons() {
            rect(&mut commands, button, SCALE_BUTTON_BACK, Z_PANEL + 0.2);
            text(
                &mut commands,
                if hit == PanelHit::TableLarger {
                    "+"
                } else {
                    "−"
                },
                (button.x + button.w / 2.0, button.y + button.h / 2.0),
                20.0,
                if !panel.mini.can_move_table() {
                    DIM
                } else if panel.hover == Some(hit) {
                    LIT
                } else {
                    LABEL
                },
                Anchor::CENTER,
            );
        }
    }
    if layout.settings.is_empty() {
        // The tabs.
        for tab in Tab::ALL {
            let r = layout.tab(tab);
            let open = tab == panel.tab;
            let hovered = panel.hover == Some(PanelHit::Tab(tab));
            text(
                &mut commands,
                tab.name(),
                (r.x + r.w / 2.0, r.y + r.h / 2.0),
                TAB_FONT,
                if open || hovered { LIT } else { DIM },
                Anchor::CENTER,
            );
            let underline = Rect {
                y: r.y + r.h - 2.0,
                h: 2.0,
                ..r
            };
            rect(
                &mut commands,
                underline,
                if open { LIT } else { EDGE },
                Z_PANEL + 0.1,
            );
        }
    } else {
        for (i, field) in layout.settings.iter().enumerate() {
            let r = field.rect;
            let center = (r.x + r.w / 2., r.y + r.h / 2.);
            let ink = if field.active { LIT } else { LABEL };
            if field.command.is_some() {
                let hover = panel.hover == Some(PanelHit::Setting(i));
                rect(
                    &mut commands,
                    r,
                    if field.active { LIT } else { EDGE },
                    Z_PANEL + 0.08,
                );
                rect(
                    &mut commands,
                    grown(r, -1.),
                    if field.active {
                        CHIP_ON
                    } else if hover {
                        TILE_HOVER
                    } else {
                        TILE
                    },
                    Z_PANEL + 0.1,
                );
            }
            if field.text.is_empty()
                && let Some(Command::Construction(action)) = field.command
                && let Some((_, image)) = icons
                    .as_ref()
                    .and_then(|icons| icons.1.iter().find(|(a, _)| *a == action))
            {
                let at = to_world(center.0, center.1);
                commands.spawn((
                    PanelPart,
                    Sprite {
                        image: image.clone(),
                        color: ink,
                        custom_size: Some(Vec2::splat((r.h - 4.).min(21.))),
                        ..default()
                    },
                    Transform::from_xyz(at.x, at.y, Z_PANEL + 0.2),
                ));
            } else {
                let label = super::library_draw::fitted_label(&field.text, r.w + 10., 12.);
                text(&mut commands, &label, center, 12., ink, Anchor::CENTER);
            }
        }
    }
    if !layout.hide_materials {
        // The search line.
        let s = layout.search;
        rect(
            &mut commands,
            s,
            if panel.typing { LIT } else { EDGE },
            Z_PANEL + 0.08,
        );
        rect(&mut commands, grown(s, -1.0), FIELD, Z_PANEL + 0.1);
        let (search_text, search_color) = if panel.typing {
            (format!("{}|", panel.search), LABEL)
        } else if panel.search.is_empty() {
            (
                if s.w < 200. {
                    crate::tr!("Поиск…", "Search…")
                } else {
                    match panel.tab {
                        Tab::Terrain | Tab::Walls if panel.walls != WallPalette::Railings => {
                            crate::tr!("Поиск материала…", "Search materials…")
                        }
                        Tab::Props => crate::tr!("Поиск предмета…", "Search objects…"),
                        _ => crate::tr!("Поиск по названию…", "Search by name…"),
                    }
                }
                .to_owned(),
                DIM,
            )
        } else {
            (panel.search.clone(), LABEL)
        };
        text(
            &mut commands,
            &super::library_draw::fitted_label(&search_text, s.w - 8., 12.),
            (s.x + 10.0, s.y + s.h / 2.0),
            12.0,
            search_color,
            Anchor::CENTER_LEFT,
        );

        // The chips.
        for (i, (label, filter)) in chip_list.iter().enumerate() {
            let Some(r) = layout.chip(i) else {
                continue;
            };
            let compact = layout.chip(1).is_none() && chip_list.len() > 1;
            let cycle;
            let label = if compact {
                cycle = if r.w < 200. {
                    format!(
                        "{} ›",
                        super::library_draw::fitted_label(&panel.caption(), r.w - 10., CHIP_FONT)
                    )
                } else {
                    crate::tr_format!("Фильтр: {}  ›", "Filter: {}  ›", panel.caption())
                };
                &cycle
            } else {
                label
            };
            let on = !compact && *filter == panel.filter;
            let hovered = panel.hover == Some(PanelHit::Chip(i));
            rect(
                &mut commands,
                r,
                if on { LIT } else { EDGE },
                Z_PANEL + 0.08,
            );
            let back = if on {
                CHIP_ON
            } else if hovered {
                TILE_HOVER
            } else {
                TILE
            };
            rect(&mut commands, grown(r, -1.0), back, Z_PANEL + 0.1);
            text(
                &mut commands,
                label,
                (r.x + r.w / 2.0, r.y + r.h / 2.0),
                CHIP_FONT,
                if on { LIT } else { LABEL },
                Anchor::CENTER,
            );
        }

        // The recently chosen tiles.
        if layout.recent(0).is_some() {
            text(
                &mut commands,
                crate::tr!("НЕДАВНИЕ", "RECENT"),
                (side.x + PAD, layout.recent_caption + 10.0),
                10.0,
                DIM,
                Anchor::CENTER_LEFT,
            );
            for i in 0..RECENT_MAX {
                let Some(r) = layout.recent(i) else {
                    continue;
                };
                let hovered = panel.hover == Some(PanelHit::Recent(i));
                rect(
                    &mut commands,
                    r,
                    if hovered { TILE_HOVER } else { TILE },
                    Z_PANEL + 0.1,
                );
                if let Some(item) = panel.visible_recent(&all).nth(i)
                    && let Some(sprite) = picture_sprite(
                        &item.picture,
                        Vec2::new(r.w - 6.0, r.h - 6.0),
                        pack,
                        art,
                        icons.as_deref(),
                    )
                {
                    let at = to_world(r.x + r.w / 2.0, r.y + r.h / 2.0);
                    commands.spawn((
                        PanelPart,
                        sprite,
                        Transform::from_xyz(at.x, at.y, Z_PANEL + 0.2),
                    ));
                }
            }
        }
        // The caption and the tiles.
        if layout.caption < layout.tiles_area.y {
            text(
                &mut commands,
                &format!("{} · {}", panel.caption(), list.len()),
                (side.x + PAD, layout.caption + 10.0),
                10.0,
                DIM,
                Anchor::CENTER_LEFT,
            );
        }
        let empty = if pack.is_none() && panel.tab != Tab::Spells {
            Some(crate::tr!("Нет набора текстур", "No texture pack"))
        } else if list.is_empty() && panel.filter == Filter::Favorites && panel.search.is_empty() {
            Some(crate::tr!(
                "ПКМ по плитке — в избранное",
                "Right click a tile to favorite it"
            ))
        } else if list.is_empty() {
            Some(crate::tr!("Ничего не нашлось", "No results"))
        } else {
            None
        };
        if let Some(note) = empty {
            text(
                &mut commands,
                note,
                (side.x + side.w / 2.0, layout.tiles_area.y + 30.0),
                12.0,
                DIM,
                Anchor::CENTER,
            );
        }
        let sight = layout.in_sight();
        for (place, &at) in list.iter().enumerate() {
            let Some(r) = layout.tile(place) else {
                continue;
            };
            let item = &all[at];
            let hovered = panel.hover == Some(PanelHit::Item(place));
            if item.active {
                rect(&mut commands, grown(r, 2.0), LIT, Z_PANEL + 0.08);
            }
            rect(
                &mut commands,
                r,
                if hovered { TILE_HOVER } else { TILE },
                Z_PANEL + 0.1,
            );
            let room = Vec2::new(r.w - 10.0, r.h - NAME_HEIGHT - 8.0);
            if let Some(sprite) = picture_sprite(&item.picture, room, pack, art, icons.as_deref()) {
                let center = to_world(r.x + r.w / 2.0, r.y + 4.0 + room.y / 2.0);
                commands.spawn((
                    PanelPart,
                    sprite,
                    Transform::from_xyz(center.x, center.y, Z_PANEL + 0.2),
                ));
            }
            let name_at = to_world(r.x + r.w / 2.0, r.y + r.h - NAME_HEIGHT / 2.0 - 2.0);
            commands.spawn((
                PanelPart,
                Text2d::new(item.name.clone()),
                ui_font(NAME_FONT),
                TextColor(if item.active { LIT } else { LABEL }),
                TextLayout::new(Justify::Center, LineBreak::WordBoundary),
                TextBounds::new(r.w - 4.0, NAME_HEIGHT),
                Anchor::CENTER,
                Transform::from_xyz(name_at.x, name_at.y, Z_PANEL + 0.3),
            ));
            if let Some(n) = sight
                .iter()
                .position(|&s| s == place)
                .filter(|&n| n < HOTKEYS)
            {
                text(
                    &mut commands,
                    &(n + 1).to_string(),
                    (r.x + 4.0, r.y + 3.0),
                    10.0,
                    DIM,
                    Anchor::TOP_LEFT,
                );
            }
            if let Some((w, h)) = item.cells {
                text(
                    &mut commands,
                    &format!("{w}×{h}"),
                    (r.x + r.w - 4.0, r.y + 3.0),
                    10.0,
                    DIM,
                    Anchor::TOP_RIGHT,
                );
            }
            if panel.favorites.contains(&item.key) {
                text(
                    &mut commands,
                    "★",
                    (r.x + r.w - 4.0, r.y + r.h - NAME_HEIGHT - 2.0),
                    12.0,
                    LIT,
                    Anchor::BOTTOM_RIGHT,
                );
            }
        }
        // More tiles below or above: a thin bar on the panel's right edge shows where the
        // shown rows are among all.
        let max = layout.max_first_row(list.len());
        if max > 0 {
            let rows = list.len().div_ceil(COLUMNS);
            let area = layout.tiles_area;
            let first = panel.first_row.min(max);
            #[allow(clippy::cast_precision_loss)]
            let (h, y) = (
                area.h * layout.rows_shown() as f32 / rows as f32,
                area.y + area.h * first as f32 / rows as f32,
            );
            rect(
                &mut commands,
                Rect {
                    x: side.x + side.w - 5.0,
                    y,
                    w: 3.0,
                    h,
                },
                DIM,
                Z_PANEL + 0.2,
            );
        }
    }
    // The hovered part's full name or what it does.
    if let Some((label, r)) = tooltip(&panel, &floating, &layout, &all, &list) {
        let side = if r.x >= side.x + side.w {
            Rect {
                x: floating.minimap.x,
                w: floating.minimap.w,
                ..side
            }
        } else {
            side
        };
        let mut wrapped = String::new();
        for line in label.lines() {
            let mut row = String::new();
            for word in line.split_whitespace() {
                if !row.is_empty() && label_width(&format!("{row} {word}"), 12.) > side.w - 12. {
                    wrapped.push_str(&row);
                    wrapped.push('\n');
                    row.clear();
                }
                if !row.is_empty() {
                    row.push(' ');
                }
                row.push_str(word);
            }
            wrapped.push_str(&row);
            wrapped.push('\n');
        }
        let label = wrapped.trim_end();
        let width = label
            .lines()
            .map(|l| label_width(l, 12.0))
            .fold(0.0, f32::max)
            .min(side.w - 8.0);
        #[allow(clippy::cast_precision_loss)]
        let height = label.lines().count().max(1) as f32 * 16.0 + 6.0;
        let left = (r.x + r.w / 2.0 - width / 2.0)
            .min(side.x + side.w - width - 4.0)
            .max(side.x + 4.0);
        let top = if r.y + r.h + 2. + height > side.y + side.h {
            r.y - height - 2.
        } else {
            r.y + r.h + 2.
        };
        rect(
            &mut commands,
            Rect {
                x: left,
                y: top,
                w: width,
                h: height,
            },
            HINT_BACK,
            Z_PANEL + 1.0,
        );
        let at = to_world(left + 10.0, top + height / 2.0);
        commands.spawn((
            PanelPart,
            Text2d::new(label),
            ui_font(12.0),
            TextColor(LABEL),
            Anchor::CENTER_LEFT,
            Transform::from_xyz(at.x, at.y, Z_PANEL + 1.1),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui02_group_switch_restores_filter_search_and_scroll_without_focus() {
        let mut p = GmPanel::default();
        open_tab(&mut p, Tab::Walls, WallPalette::WithFloor);
        p.filter = Filter::Group("floor".into());
        p.search = "доски".into();
        p.typing = true;
        p.first_row = 2;
        open_tab(&mut p, Tab::Walls, WallPalette::Railings);
        assert_eq!(p.filter, Filter::All);
        assert!(p.search.is_empty() && !p.typing);
        p.filter = Filter::Favorites;
        open_tab(&mut p, Tab::Doors, WallPalette::Standard);
        open_tab(&mut p, Tab::Walls, WallPalette::WithFloor);
        assert_eq!(p.first_row, 2);
        assert_eq!(p.filter, Filter::Group("floor".into()));
        assert_eq!(p.search, "доски");
        assert!(!p.typing);
        open_tab(&mut p, Tab::Walls, WallPalette::Railings);
        assert_eq!(p.filter, Filter::Favorites);
    }

    #[test]
    fn ui02_hand_keeps_room_floor_filter() {
        use crate::table::tests::editor;
        use table_core::tools::Mode;
        let (mut app, _) = editor();
        app.world_mut()
            .resource_mut::<Table>()
            .session
            .set_mode(Command::SetMode(Mode::WallRoom));
        app.update();
        let mut panel = app.world_mut().resource_mut::<GmPanel>();
        panel.filter = Filter::Group("floor".into());
        panel.first_row = 2;
        for mode in [Mode::Hand, Mode::WallRoom] {
            app.world_mut()
                .resource_mut::<Table>()
                .session
                .set_mode(Command::SetMode(mode));
            app.update();
        }
        let panel = app.world().resource::<GmPanel>();
        assert_eq!(panel.filter, Filter::Group("floor".into()));
        assert_eq!(panel.first_row, 2);
    }
}
