//! The palette on the right of the GM window, under the minimap: tabs of terrain, walls,
//! props, effects and light, a search line, filter chips, the recently chosen tiles and the
//! tiles of the open tab with their pictures. A click on a tile chooses what the left button
//! puts on the map; the first nine shown tiles also answer to keys 1 to 9.

use crate::edit::Paint;
use crate::effects::EffectKind;
use crate::grid::CellPos;
use crate::light::LightLevel;
use crate::menu::{Command, MenuInfo, Placing};
use crate::pack::TexturePack;
use crate::particles::Look;
use crate::scene::{CellKind, ThemeId};
use crate::toolbar::{Rect, label_width};

/// Height of the minimap at the top of the panel.
pub const MINIMAP_HEIGHT: f32 = 180.0;
/// Height of the tab row.
pub const TAB_HEIGHT: f32 = 30.0;
/// Height of the search line.
pub const SEARCH_HEIGHT: f32 = 30.0;
/// Height of a row of filter chips.
pub const CHIP_HEIGHT: f32 = 22.0;
pub const CHIP_FONT: f32 = 11.0;
/// Height of a small caption over the recent tiles and over the tiles.
pub const CAPTION_HEIGHT: f32 = 20.0;
/// Side of a recently chosen tile, and how many are kept.
pub const RECENT_SIDE: f32 = 38.0;
pub const RECENT_MAX: usize = 6;
/// Tiles in a row.
pub const COLUMNS: usize = 4;
/// Height of a tile: the picture and its name under it.
pub const TILE_HEIGHT: f32 = 76.0;
/// Space between parts and between tiles, and round the panel's edge.
pub const GAP: f32 = 6.0;
pub const PAD: f32 = 10.0;
/// Shown tiles that answer to the keys 1 to 9.
pub const HOTKEYS: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Tab {
    /// Floors inside and grounds outside.
    #[default]
    Terrain,
    /// Walls and doors.
    Walls,
    Props,
    /// Smoke, flies, birds and wind.
    Effects,
    /// Fires and lamps, and the light of the whole scene.
    Light,
}

impl Tab {
    pub const ALL: [Self; 5] = [
        Self::Terrain,
        Self::Walls,
        Self::Props,
        Self::Effects,
        Self::Light,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Terrain => "Местность",
            Self::Walls => "Стены",
            Self::Props => "Предметы",
            Self::Effects => "Эффекты",
            Self::Light => "Свет",
        }
    }
}

/// The picture of a tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picture {
    /// A material's texture, by material id.
    Material(String),
    /// A prop's picture, by prop id.
    Prop(String),
    /// The picture an effect is drawn with.
    Effect(Look),
    /// A closed door.
    Door,
    /// The light of the whole scene.
    Ambient(LightLevel),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteItem {
    /// Stays the same between themes and runs: favourites and recent tiles keep it.
    pub key: String,
    pub name: String,
    /// The filter chip it falls under.
    pub group: String,
    pub picture: Picture,
    /// Width and height in cells, for props.
    pub cells: Option<(u32, u32)>,
    /// Done in order when the tile is clicked.
    pub commands: Vec<Command>,
    /// Lit: the left button puts this on the map now.
    pub active: bool,
}

/// The picture that shows an effect in the palette.
#[must_use]
pub const fn effect_look(kind: EffectKind) -> Look {
    match kind {
        EffectKind::Campfire => Look::FirePit,
        EffectKind::Fireplace => Look::Hearth,
        EffectKind::Lamp => Look::Lantern,
        EffectKind::Smoke => Look::Puff,
        EffectKind::Flies => Look::Fly,
        EffectKind::Birds => Look::Bird,
        EffectKind::Wind => Look::Leaf,
    }
}

/// The name of a group on its filter chip.
#[must_use]
pub fn group_name(group: &str) -> String {
    match group {
        "floor" => "Пол",
        "outside" => "Снаружи",
        "wall" => "Стены",
        "door" => "Двери",
        "furniture" => "Мебель",
        "container" => "Склад",
        "nature" => "Природа",
        "decor" => "Декор",
        "obstacle" => "Препятствия",
        "source" => "Огни",
        "ambient" => "Общий свет",
        "living" => "Живое",
        other => other,
    }
    .to_owned()
}

fn gives_light(kind: EffectKind) -> bool {
    kind.light(CellPos::new(0, 0)).is_some()
}

/// The tiles of a tab for a scene of this theme. `prop` is the index of the chosen prop,
/// `ambient` the scene's light.
#[must_use]
pub fn palette(
    tab: Tab,
    pack: &TexturePack,
    theme: ThemeId,
    info: &MenuInfo,
    prop: usize,
    ambient: LightLevel,
) -> Vec<PaletteItem> {
    let drawing = info.editing && info.placing.is_none();
    let materials = |kind: CellKind, paint: Paint, group: &str| -> Vec<PaletteItem> {
        pack.choices(theme, kind)
            .into_iter()
            .enumerate()
            .filter_map(|(i, m)| {
                let look = u8::try_from(i).ok()?;
                Some(PaletteItem {
                    key: format!("{group}:{}", m.id),
                    name: m.name.clone(),
                    group: group.to_owned(),
                    picture: Picture::Material(m.id.clone()),
                    cells: None,
                    commands: vec![Command::SetPaint(paint), Command::SetLook(look)],
                    active: drawing && info.paint == paint && info.look == look,
                })
            })
            .collect()
    };
    let effect = |kind: EffectKind, group: &str| PaletteItem {
        key: format!("effect:{kind:?}"),
        name: kind.name().to_owned(),
        group: group.to_owned(),
        picture: Picture::Effect(effect_look(kind)),
        cells: None,
        commands: vec![Command::ArmEffect(kind)],
        active: info.placing == Some(Placing::Effect(kind)),
    };
    match tab {
        Tab::Terrain => {
            let mut items = materials(CellKind::Floor, Paint::Floor, "floor");
            items.extend(materials(CellKind::Void, Paint::Void, "outside"));
            items
        }
        Tab::Walls => {
            let mut items = materials(CellKind::Wall, Paint::Wall, "wall");
            items.push(PaletteItem {
                key: "door".to_owned(),
                name: "Дверь".to_owned(),
                group: "door".to_owned(),
                picture: Picture::Door,
                cells: None,
                commands: vec![Command::SetPaint(Paint::Door)],
                active: drawing && info.paint == Paint::Door,
            });
            items
        }
        Tab::Props => pack
            .props
            .iter()
            .enumerate()
            .map(|(i, p)| PaletteItem {
                key: format!("prop:{}", p.id),
                name: p.name.clone(),
                group: p.category.clone(),
                picture: Picture::Prop(p.id.clone()),
                cells: Some((p.width, p.height)),
                commands: vec![Command::ChooseProp(i)],
                active: info.placing == Some(Placing::Prop) && prop == i,
            })
            .collect(),
        Tab::Effects => EffectKind::ALL
            .into_iter()
            .filter(|&k| !gives_light(k))
            .map(|k| effect(k, "living"))
            .collect(),
        Tab::Light => {
            let mut items: Vec<PaletteItem> = EffectKind::ALL
                .into_iter()
                .filter(|&k| gives_light(k))
                .map(|k| effect(k, "source"))
                .collect();
            for (level, name) in [
                (LightLevel::Dark, "Темнота"),
                (LightLevel::Dim, "Сумерки"),
                (LightLevel::Bright, "День"),
            ] {
                items.push(PaletteItem {
                    key: format!("ambient:{level:?}"),
                    name: name.to_owned(),
                    group: "ambient".to_owned(),
                    picture: Picture::Ambient(level),
                    cells: None,
                    commands: vec![Command::SetAmbient(level)],
                    active: ambient == level,
                });
            }
            items
        }
    }
}

/// The tab that holds what the left button puts on the map now, so the panel opens on it.
#[must_use]
pub fn tab_of(info: &MenuInfo) -> Option<Tab> {
    match info.placing {
        Some(Placing::Prop) => Some(Tab::Props),
        Some(Placing::Effect(kind)) => Some(if gives_light(kind) {
            Tab::Light
        } else {
            Tab::Effects
        }),
        None if info.editing => Some(match info.paint {
            Paint::Floor | Paint::Void => Tab::Terrain,
            Paint::Wall | Paint::Door => Tab::Walls,
        }),
        Some(Placing::Select | Placing::Erase | Placing::Spell(_)) | None => None,
    }
}

/// Which tiles of a tab are shown.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    All,
    Group(String),
    Favorites,
}

/// The filter chips of a tab: all, each of its groups when it has more than one, and the
/// favourites.
#[must_use]
pub fn chips(items: &[PaletteItem]) -> Vec<(String, Filter)> {
    let mut groups: Vec<&str> = Vec::new();
    for item in items {
        if !groups.contains(&item.group.as_str()) {
            groups.push(&item.group);
        }
    }
    let mut out = vec![("Все".to_owned(), Filter::All)];
    if groups.len() > 1 {
        out.extend(
            groups
                .iter()
                .map(|g| (group_name(g), Filter::Group((*g).to_owned()))),
        );
    }
    out.push(("★ Избранное".to_owned(), Filter::Favorites));
    out
}

/// The caption over the tiles: the chosen chip's name, or the tab's.
#[must_use]
pub fn caption(tab: Tab, filter: &Filter) -> String {
    match filter {
        Filter::All => tab.name().to_uppercase(),
        Filter::Group(g) => group_name(g).to_uppercase(),
        Filter::Favorites => "ИЗБРАННОЕ".to_owned(),
    }
}

/// The indices of the items shown: those under the filter whose name holds the search text,
/// in any case.
#[must_use]
pub fn shown(
    items: &[PaletteItem],
    filter: &Filter,
    search: &str,
    favorites: &[String],
) -> Vec<usize> {
    let search = search.trim().to_lowercase();
    items
        .iter()
        .enumerate()
        .filter(|(_, item)| match filter {
            Filter::All => true,
            Filter::Group(g) => &item.group == g,
            Filter::Favorites => favorites.contains(&item.key),
        })
        .filter(|(_, item)| search.is_empty() || item.name.to_lowercase().contains(&search))
        .map(|(i, _)| i)
        .collect()
}

/// Remembers a chosen tile among the recent ones: first, without repeating, at most
/// [`RECENT_MAX`].
pub fn remember(recent: &mut Vec<PaletteItem>, item: &PaletteItem) {
    recent.retain(|r| r.key != item.key);
    recent.insert(0, item.clone());
    recent.truncate(RECENT_MAX);
}

/// Adds a tile to the favourites, or takes it away.
pub fn toggle_favorite(favorites: &mut Vec<String>, key: &str) {
    if let Some(i) = favorites.iter().position(|k| k == key) {
        favorites.remove(i);
    } else {
        favorites.push(key.to_owned());
    }
}

/// Most favourites kept, and the file they are kept in, next to the scenes.
pub const MAX_FAVORITES: usize = 200;
pub const FAVORITES_FILE: &str = "palette-favorites.txt";

/// The favourites as a file: one key per line.
#[must_use]
pub fn favorites_to_text(favorites: &[String]) -> String {
    let mut text = favorites.join("\n");
    text.push('\n');
    text
}

/// The favourites read back from their file: blank lines and repeats dropped, at most
/// [`MAX_FAVORITES`].
#[must_use]
pub fn favorites_from_text(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if out.len() < MAX_FAVORITES && !out.iter().any(|k| k == line) {
            out.push(line.to_owned());
        }
    }
    out
}

/// What lies under a point of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelHit {
    Minimap,
    Tab(Tab),
    Search,
    Chip(usize),
    Recent(usize),
    /// The shown tile at this place among the shown ones.
    Item(usize),
}

/// Where everything lies in the panel, top to bottom: minimap, tabs, search, chips, recent
/// tiles, caption and tiles. The tiles scroll by whole rows: those above the first shown row
/// or past the panel's bottom are not shown.
#[derive(Debug, Clone, PartialEq)]
pub struct PaletteLayout {
    pub minimap: Rect,
    tabs: Vec<Rect>,
    pub search: Rect,
    chips: Vec<Rect>,
    /// Top of the caption over the recent tiles.
    pub recent_caption: f32,
    recent: Vec<Rect>,
    /// Top of the caption over the tiles.
    pub caption: f32,
    tiles: Vec<Option<Rect>>,
    /// The rectangle the tiles scroll in.
    pub tiles_area: Rect,
}

impl PaletteLayout {
    /// Lays the panel out for chips with these labels and this many shown tiles, scrolled to
    /// `first_row` (cut to the last row worth scrolling to).
    #[must_use]
    pub fn place(panel: Rect, chip_labels: &[String], items: usize, first_row: usize) -> Self {
        let inner = panel.w - 2.0 * PAD;
        let minimap = Rect {
            x: panel.x + PAD,
            y: panel.y + PAD,
            w: inner,
            h: MINIMAP_HEIGHT,
        };
        let mut y = minimap.y + minimap.h + GAP;
        #[allow(clippy::cast_precision_loss)]
        let tab_w = inner / Tab::ALL.len() as f32;
        #[allow(clippy::cast_precision_loss)]
        let tabs = (0..Tab::ALL.len())
            .map(|i| Rect {
                x: panel.x + PAD + i as f32 * tab_w,
                y,
                w: tab_w,
                h: TAB_HEIGHT,
            })
            .collect();
        y += TAB_HEIGHT + GAP + 2.0;
        let search = Rect {
            x: panel.x + PAD,
            y,
            w: inner,
            h: SEARCH_HEIGHT,
        };
        y += SEARCH_HEIGHT + GAP;
        let mut chips = Vec::with_capacity(chip_labels.len());
        let mut x = panel.x + PAD;
        for label in chip_labels {
            let w = label_width(label, CHIP_FONT);
            if x > panel.x + PAD && x + w > panel.x + PAD + inner {
                x = panel.x + PAD;
                y += CHIP_HEIGHT + 5.0;
            }
            chips.push(Rect {
                x,
                y,
                w,
                h: CHIP_HEIGHT,
            });
            x += w + 5.0;
        }
        y += CHIP_HEIGHT + GAP;
        let recent_caption = y;
        y += CAPTION_HEIGHT;
        #[allow(clippy::cast_precision_loss)]
        let recent = (0..RECENT_MAX)
            .map(|i| Rect {
                x: panel.x + PAD + i as f32 * (RECENT_SIDE + 5.0),
                y,
                w: RECENT_SIDE,
                h: RECENT_SIDE,
            })
            .collect();
        y += RECENT_SIDE + GAP;
        let caption = y;
        y += CAPTION_HEIGHT;
        let tiles_area = Rect {
            x: panel.x + PAD,
            y,
            w: inner,
            h: (panel.y + panel.h - PAD - y).max(0.0),
        };
        let rows = Self::rows_in(tiles_area.h);
        let first_row = first_row.min(items.div_ceil(COLUMNS).saturating_sub(rows.max(1)));
        #[allow(clippy::cast_precision_loss)]
        let tile_w = (inner - (COLUMNS as f32 - 1.0) * GAP) / COLUMNS as f32;
        let tiles = (0..items)
            .map(|i| {
                let (row, col) = (i / COLUMNS, i % COLUMNS);
                let shown = row.checked_sub(first_row).filter(|&r| r < rows)?;
                #[allow(clippy::cast_precision_loss)]
                Some(Rect {
                    x: tiles_area.x + col as f32 * (tile_w + GAP),
                    y: tiles_area.y + shown as f32 * (TILE_HEIGHT + GAP),
                    w: tile_w,
                    h: TILE_HEIGHT,
                })
            })
            .collect();
        Self {
            minimap,
            tabs,
            search,
            chips,
            recent_caption,
            recent,
            caption,
            tiles,
            tiles_area,
        }
    }

    fn rows_in(height: f32) -> usize {
        // Non-negative and small.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let rows = ((height + GAP) / (TILE_HEIGHT + GAP)).floor().max(0.0) as usize;
        rows
    }

    /// The rows of tiles that fit.
    #[must_use]
    pub fn rows_shown(&self) -> usize {
        Self::rows_in(self.tiles_area.h)
    }

    /// The last first row worth scrolling to: the last tiles just fit.
    #[must_use]
    pub fn max_first_row(&self, items: usize) -> usize {
        items
            .div_ceil(COLUMNS)
            .saturating_sub(self.rows_shown().max(1))
    }

    #[must_use]
    pub fn tab(&self, tab: Tab) -> Rect {
        let i = Tab::ALL.iter().position(|&t| t == tab).unwrap_or(0);
        self.tabs[i]
    }

    #[must_use]
    pub fn chip(&self, i: usize) -> Option<Rect> {
        self.chips.get(i).copied()
    }

    #[must_use]
    pub fn recent(&self, i: usize) -> Option<Rect> {
        self.recent.get(i).copied()
    }

    /// The tile at this place among the shown ones, if it is in sight.
    #[must_use]
    pub fn tile(&self, item: usize) -> Option<Rect> {
        self.tiles.get(item).copied().flatten()
    }

    /// The places of the tiles in sight, top-left first: the first [`HOTKEYS`] answer to
    /// the keys 1 to 9.
    #[must_use]
    pub fn in_sight(&self) -> Vec<usize> {
        (0..self.tiles.len())
            .filter(|&i| self.tiles[i].is_some())
            .collect()
    }

    #[must_use]
    pub fn at(&self, x: f32, y: f32) -> Option<PanelHit> {
        if self.minimap.contains(x, y) {
            return Some(PanelHit::Minimap);
        }
        if let Some(i) = self.tabs.iter().position(|r| r.contains(x, y)) {
            return Some(PanelHit::Tab(Tab::ALL[i]));
        }
        if self.search.contains(x, y) {
            return Some(PanelHit::Search);
        }
        if let Some(i) = self.chips.iter().position(|r| r.contains(x, y)) {
            return Some(PanelHit::Chip(i));
        }
        if let Some(i) = self.recent.iter().position(|r| r.contains(x, y)) {
            return Some(PanelHit::Recent(i));
        }
        self.tiles
            .iter()
            .position(|r| r.is_some_and(|r| r.contains(x, y)))
            .map(PanelHit::Item)
    }
}

/// The share of the scene, across and down, under a point of the minimap showing a scene of
/// `cols × rows` cells fitted and centered in it.
#[must_use]
pub fn minimap_point(minimap: Rect, cols: u32, rows: u32, x: f32, y: f32) -> (f32, f32) {
    let (cell, left, top) = minimap_fit(minimap, cols, rows);
    #[allow(clippy::cast_precision_loss)]
    let (w, h) = (cols as f32 * cell, rows as f32 * cell);
    if w <= 0.0 || h <= 0.0 {
        return (0.5, 0.5);
    }
    (
        ((x - left) / w).clamp(0.0, 1.0),
        ((y - top) / h).clamp(0.0, 1.0),
    )
}

/// Side of a cell and the top-left corner of a scene of `cols × rows` cells fitted and
/// centered in the minimap.
#[must_use]
pub fn minimap_fit(minimap: Rect, cols: u32, rows: u32) -> (f32, f32, f32) {
    #[allow(clippy::cast_precision_loss)]
    let (c, r) = (cols.max(1) as f32, rows.max(1) as f32);
    let cell = (minimap.w / c).min(minimap.h / r).max(0.0);
    (
        cell,
        minimap.x + (minimap.w - c * cell) / 2.0,
        minimap.y + (minimap.h - r * cell) / 2.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::Tool;

    const PACK: &str = include_str!("../../../assets/packs/dndavid/pack.ron");

    fn pack() -> TexturePack {
        crate::pack::pack_from_ron(PACK).unwrap()
    }

    fn info() -> MenuInfo {
        MenuInfo {
            editing: true,
            tool: Tool::Brush,
            paint: Paint::Floor,
            ..MenuInfo::default()
        }
    }

    fn items(tab: Tab, info: &MenuInfo) -> Vec<PaletteItem> {
        palette(tab, &pack(), ThemeId(0), info, 0, LightLevel::Dark)
    }

    fn panel() -> Rect {
        Rect {
            x: 1260.0,
            y: 90.0,
            w: 340.0,
            h: 780.0,
        }
    }

    #[test]
    fn terrain_holds_the_themes_floors_then_its_grounds() {
        let p = pack();
        let items = items(Tab::Terrain, &info());
        let floors = p.choices(ThemeId(0), CellKind::Floor);
        let grounds = p.choices(ThemeId(0), CellKind::Void);
        assert_eq!(items.len(), floors.len() + grounds.len());
        assert_eq!(items[0].picture, Picture::Material(floors[0].id.clone()));
        assert_eq!(
            items[1].commands,
            [Command::SetPaint(Paint::Floor), Command::SetLook(1)]
        );
        let first_ground = &items[floors.len()];
        assert_eq!(first_ground.name, grounds[0].name);
        assert_eq!(first_ground.group, "outside");
        assert_eq!(
            first_ground.commands,
            [Command::SetPaint(Paint::Void), Command::SetLook(0)]
        );
        let lit: Vec<usize> = (0..items.len()).filter(|&i| items[i].active).collect();
        assert_eq!(lit, [0], "the default floor is drawn now");
    }

    #[test]
    fn another_theme_shows_its_own_textures() {
        let p = pack();
        let light = palette(Tab::Terrain, &p, ThemeId(0), &info(), 0, LightLevel::Dark);
        let grim = palette(Tab::Terrain, &p, ThemeId(2), &info(), 0, LightLevel::Dark);
        assert_ne!(light[0].picture, grim[0].picture);
    }

    #[test]
    fn walls_hold_the_walls_and_a_door() {
        let drawing_doors = MenuInfo {
            paint: Paint::Door,
            ..info()
        };
        let items = items(Tab::Walls, &drawing_doors);
        assert_eq!(items.last().unwrap().picture, Picture::Door);
        assert!(items.last().unwrap().active);
        assert_eq!(
            items[0].commands,
            [Command::SetPaint(Paint::Wall), Command::SetLook(0)]
        );
        assert_eq!(items.iter().filter(|i| i.active).count(), 1);
    }

    #[test]
    fn props_show_their_size_and_the_chosen_one_is_lit_while_placing() {
        let p = pack();
        let placing = MenuInfo {
            placing: Some(Placing::Prop),
            ..info()
        };
        let items = palette(Tab::Props, &p, ThemeId(0), &placing, 2, LightLevel::Dark);
        assert_eq!(items.len(), p.props.len());
        assert_eq!(items[2].commands, [Command::ChooseProp(2)]);
        assert_eq!(items[0].cells, Some((p.props[0].width, p.props[0].height)));
        assert_eq!(items[0].group, p.props[0].category);
        let lit: Vec<usize> = (0..items.len()).filter(|&i| items[i].active).collect();
        assert_eq!(lit, [2]);
        let drawing = palette(Tab::Props, &p, ThemeId(0), &info(), 2, LightLevel::Dark);
        assert!(
            !drawing.iter().any(|i| i.active),
            "not placing: nothing lit"
        );
    }

    #[test]
    fn fires_and_lamps_are_light_and_the_rest_are_effects() {
        let armed = MenuInfo {
            placing: Some(Placing::Effect(EffectKind::Lamp)),
            ..info()
        };
        let effects = items(Tab::Effects, &armed);
        let light = items(Tab::Light, &armed);
        let kinds = |items: &[PaletteItem]| -> Vec<EffectKind> {
            items
                .iter()
                .filter_map(|i| match i.commands[..] {
                    [Command::ArmEffect(k)] => Some(k),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(
            kinds(&effects),
            [
                EffectKind::Smoke,
                EffectKind::Flies,
                EffectKind::Birds,
                EffectKind::Wind
            ]
        );
        assert_eq!(
            kinds(&light),
            [
                EffectKind::Campfire,
                EffectKind::Fireplace,
                EffectKind::Lamp
            ]
        );
        let lamp = light
            .iter()
            .find(|i| i.commands == [Command::ArmEffect(EffectKind::Lamp)])
            .unwrap();
        assert!(lamp.active && lamp.picture == Picture::Effect(Look::Lantern));
        assert_eq!(effect_look(EffectKind::Campfire), Look::FirePit);
    }

    #[test]
    fn the_light_tab_sets_the_scenes_light_and_lights_the_current_one() {
        let p = pack();
        let light = palette(Tab::Light, &p, ThemeId(0), &info(), 0, LightLevel::Dim);
        let ambient: Vec<&PaletteItem> = light.iter().filter(|i| i.group == "ambient").collect();
        assert_eq!(ambient.len(), 3);
        assert_eq!(ambient[1].commands, [Command::SetAmbient(LightLevel::Dim)]);
        assert!(ambient[1].active && !ambient[0].active && !ambient[2].active);
        assert_eq!(ambient[2].picture, Picture::Ambient(LightLevel::Bright));
    }

    #[test]
    fn nothing_is_lit_while_opening_fog_but_the_scenes_light() {
        let fog = MenuInfo {
            editing: false,
            ..info()
        };
        for tab in Tab::ALL {
            let lit: Vec<PaletteItem> = items(tab, &fog).into_iter().filter(|i| i.active).collect();
            assert!(lit.iter().all(|i| i.group == "ambient"), "{tab:?}");
        }
    }

    #[test]
    fn the_panel_opens_on_the_tab_of_what_the_left_button_does() {
        assert_eq!(tab_of(&info()), Some(Tab::Terrain));
        let wall = MenuInfo {
            paint: Paint::Wall,
            ..info()
        };
        assert_eq!(tab_of(&wall), Some(Tab::Walls));
        let prop = MenuInfo {
            placing: Some(Placing::Prop),
            ..info()
        };
        assert_eq!(tab_of(&prop), Some(Tab::Props));
        let smoke = MenuInfo {
            placing: Some(Placing::Effect(EffectKind::Smoke)),
            ..info()
        };
        assert_eq!(tab_of(&smoke), Some(Tab::Effects));
        let fire = MenuInfo {
            placing: Some(Placing::Effect(EffectKind::Campfire)),
            ..info()
        };
        assert_eq!(tab_of(&fire), Some(Tab::Light));
        for other in [Placing::Select, Placing::Erase] {
            let i = MenuInfo {
                placing: Some(other),
                ..info()
            };
            assert_eq!(tab_of(&i), None);
        }
        let fog = MenuInfo {
            editing: false,
            ..info()
        };
        assert_eq!(tab_of(&fog), None);
    }

    #[test]
    fn keys_stay_the_same_and_never_repeat_in_a_tab() {
        for tab in Tab::ALL {
            let list = items(tab, &info());
            for (i, item) in list.iter().enumerate() {
                assert!(
                    !list[i + 1..].iter().any(|o| o.key == item.key),
                    "{}",
                    item.key
                );
            }
        }
        assert_eq!(items(Tab::Props, &info())[0].key, "prop:table_round_chairs");
    }

    #[test]
    fn chips_are_all_the_groups_and_favourites() {
        let props = items(Tab::Props, &info());
        let labels: Vec<String> = chips(&props).into_iter().map(|(l, _)| l).collect();
        assert_eq!(labels.first().map(String::as_str), Some("Все"));
        assert_eq!(labels.last().map(String::as_str), Some("★ Избранное"));
        assert!(labels.contains(&"Мебель".to_owned()));
        assert!(labels.contains(&"Природа".to_owned()));
        let walls = items(Tab::Walls, &info());
        assert!(chips(&walls).len() >= 2);
        let effects = items(Tab::Effects, &info());
        assert_eq!(chips(&effects).len(), 2, "one group: no chip for it");
        assert_eq!(caption(Tab::Props, &Filter::All), "ПРЕДМЕТЫ");
        assert_eq!(
            caption(Tab::Props, &Filter::Group("furniture".into())),
            "МЕБЕЛЬ"
        );
    }

    #[test]
    fn search_and_filters_narrow_the_tiles() {
        let props = items(Tab::Props, &info());
        let all = shown(&props, &Filter::All, "", &[]);
        assert_eq!(all.len(), props.len());
        let barrels = shown(&props, &Filter::All, "  БОЧК ", &[]);
        assert_ne!(barrels, Vec::<usize>::new());
        assert!(
            barrels
                .iter()
                .all(|&i| props[i].name.to_lowercase().contains("бочк"))
        );
        let nature = shown(&props, &Filter::Group("nature".into()), "", &[]);
        assert!(!nature.is_empty() && nature.iter().all(|&i| props[i].group == "nature"));
        let mut favorites = Vec::new();
        toggle_favorite(&mut favorites, "prop:barrel");
        toggle_favorite(&mut favorites, "prop:crate");
        let fav = shown(&props, &Filter::Favorites, "", &favorites);
        assert_eq!(fav.len(), 2);
        toggle_favorite(&mut favorites, "prop:barrel");
        assert_eq!(favorites, ["prop:crate"]);
        assert_eq!(
            shown(&props, &Filter::All, "нет такого", &[]),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn favourites_go_to_a_file_and_back() {
        let favs = vec!["prop:barrel".to_owned(), "door".to_owned()];
        let text = favorites_to_text(&favs);
        assert_eq!(favorites_from_text(&text), favs);
        assert_eq!(
            favorites_from_text("  a \n\n a\nb\r\n"),
            ["a".to_owned(), "b".to_owned()]
        );
        let many: String = (0..500)
            .flat_map(|i| [format!("k{i}"), "\n".to_owned()])
            .collect();
        assert_eq!(favorites_from_text(&many).len(), MAX_FAVORITES);
    }

    #[test]
    fn recent_tiles_come_first_without_repeats() {
        let props = items(Tab::Props, &info());
        let mut recent = Vec::new();
        for i in [0, 1, 2, 1, 3, 4, 5, 6, 7] {
            remember(&mut recent, &props[i]);
        }
        let keys: Vec<&str> = recent.iter().map(|r| r.key.as_str()).collect();
        assert_eq!(recent.len(), RECENT_MAX);
        assert_eq!(keys[0], props[7].key);
        assert_eq!(keys.iter().filter(|k| **k == props[1].key).count(), 1);
        assert!(!keys.contains(&props[0].key.as_str()), "the oldest went");
    }

    #[test]
    fn the_panel_lies_top_to_bottom_without_overlaps() {
        let labels: Vec<String> = ["Все", "Мебель", "Природа", "★ Избранное"]
            .map(String::from)
            .to_vec();
        let l = PaletteLayout::place(panel(), &labels, 30, 0);
        let p = panel();
        assert!(l.minimap.y >= p.y && (l.minimap.h - MINIMAP_HEIGHT).abs() < 0.01);
        let terrain = l.tab(Tab::Terrain);
        let light = l.tab(Tab::Light);
        assert!(terrain.y > l.minimap.y + l.minimap.h);
        assert!((terrain.y - light.y).abs() < 0.01 && light.x + light.w <= p.x + p.w);
        assert!(l.search.y > terrain.y + terrain.h);
        let chip = l.chip(0).unwrap();
        assert!(chip.y >= l.search.y + l.search.h);
        assert!(l.recent_caption >= chip.y + chip.h);
        let recent = l.recent(0).unwrap();
        assert!(recent.y >= l.recent_caption);
        let last_recent = l.recent(RECENT_MAX - 1).unwrap();
        assert!(last_recent.x + last_recent.w <= p.x + p.w);
        assert!(l.caption >= recent.y + recent.h);
        let tile = l.tile(0).unwrap();
        assert!(tile.y >= l.caption);
        assert!(
            (l.tile(3).unwrap().y - tile.y).abs() < 0.01,
            "four in a row"
        );
        assert!(l.tile(4).unwrap().y > tile.y + tile.h);
        for i in l.in_sight() {
            let r = l.tile(i).unwrap();
            assert!(r.y + r.h <= p.y + p.h + 0.01 && r.x + r.w <= p.x + p.w + 0.01);
        }
        let hits = [
            (l.minimap, PanelHit::Minimap),
            (light, PanelHit::Tab(Tab::Light)),
            (l.search, PanelHit::Search),
            (l.chip(2).unwrap(), PanelHit::Chip(2)),
            (l.recent(1).unwrap(), PanelHit::Recent(1)),
            (l.tile(5).unwrap(), PanelHit::Item(5)),
        ];
        for (r, hit) in hits {
            assert_eq!(l.at(r.x + 2.0, r.y + 2.0), Some(hit));
        }
    }

    #[test]
    fn many_chips_wrap_inside_the_panel() {
        let labels: Vec<String> = (0..10).map(|i| format!("Группа {i}")).collect();
        let l = PaletteLayout::place(panel(), &labels, 4, 0);
        let first = l.chip(0).unwrap();
        let last = l.chip(9).unwrap();
        assert!(last.y > first.y, "wrapped");
        for i in 0..10 {
            let c = l.chip(i).unwrap();
            assert!(c.x + c.w <= panel().x + panel().w);
        }
        assert!(l.recent_caption >= last.y + last.h);
    }

    #[test]
    fn tiles_past_the_bottom_hide_and_scrolling_shows_them() {
        let labels = vec!["Все".to_owned()];
        let probe = PaletteLayout::place(panel(), &labels, 0, 0);
        let rows = probe.rows_shown();
        assert!(rows >= 2, "{rows}");
        let items = COLUMNS * (rows + 3) - 1;
        let top = PaletteLayout::place(panel(), &labels, items, 0);
        assert!(top.tile(0).is_some());
        assert!(top.tile(items - 1).is_none(), "below the panel");
        assert_eq!(top.in_sight().len(), rows * COLUMNS);
        assert_eq!(top.max_first_row(items), 3);
        let down = PaletteLayout::place(panel(), &labels, items, 99);
        assert!(down.tile(0).is_none(), "scrolled past");
        assert!(down.tile(items - 1).is_some(), "the last row shows");
        assert_eq!(down.tile(COLUMNS * 3), top.tile(0), "a whole row up");
        assert_eq!(down.in_sight()[0], COLUMNS * 3);
    }

    #[test]
    fn a_minimap_point_is_a_share_of_the_scene() {
        let m = Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 100.0,
        };
        // 20×20 cells: 5 px each, centered across.
        let (cell, left, top) = minimap_fit(m, 20, 20);
        assert!((cell - 5.0).abs() < 1e-4 && (left - 50.0).abs() < 1e-4 && top.abs() < 1e-4);
        assert_eq!(minimap_point(m, 20, 20, 100.0, 50.0), (0.5, 0.5));
        assert_eq!(minimap_point(m, 20, 20, 0.0, 0.0), (0.0, 0.0));
        assert_eq!(minimap_point(m, 20, 20, 175.0, 100.0), (1.0, 1.0));
    }
}
