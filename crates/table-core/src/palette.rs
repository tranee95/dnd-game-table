//! The palette on the right of the GM window: tabs of floors and grounds, walls and doors,
//! props and effects, each shown as a tile with its picture. A click on a tile chooses what
//! the left button puts on the map.

use crate::edit::Paint;
use crate::effects::EffectKind;
use crate::menu::{Command, MenuInfo, Placing};
use crate::pack::TexturePack;
use crate::particles::Look;
use crate::scene::{CellKind, ThemeId};
use crate::toolbar::Rect;

/// Height of the tab row.
pub const TAB_HEIGHT: f32 = 30.0;
/// Tiles in a row.
pub const COLUMNS: usize = 4;
/// Height of a tile: the picture and its name under it.
pub const TILE_HEIGHT: f32 = 84.0;
/// Space between tiles and round the panel's edge.
pub const GAP: f32 = 6.0;
pub const PAD: f32 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Tab {
    /// Floors inside and grounds outside.
    #[default]
    Terrain,
    /// Walls and doors.
    Walls,
    Props,
    Effects,
}

impl Tab {
    pub const ALL: [Self; 4] = [Self::Terrain, Self::Walls, Self::Props, Self::Effects];

    #[must_use]
    pub const fn name(self) -> &'static str {
        unimplemented!()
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteItem {
    pub name: String,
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
        unimplemented!()
}

/// The tiles of a tab for a scene of this theme. `prop` is the index of the chosen prop.
#[must_use]
pub fn palette(
    tab: Tab,
    pack: &TexturePack,
    theme: ThemeId,
    info: &MenuInfo,
    prop: usize,
) -> Vec<PaletteItem> {
        unimplemented!()
}

/// The tab that holds what the left button puts on the map now, so the panel opens on it.
#[must_use]
pub fn tab_of(info: &MenuInfo) -> Option<Tab> {
        unimplemented!()
}

/// What lies under a point of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelHit {
    Tab(Tab),
    Item(usize),
}

/// Where the tabs and the tiles lie in the panel. The tiles scroll by whole rows: those
/// above the first shown row or past the panel's bottom are not shown.
#[derive(Debug, Clone, PartialEq)]
pub struct PaletteLayout {
    tabs: Vec<Rect>,
    tiles: Vec<Option<Rect>>,
}

impl PaletteLayout {
    /// The rows of tiles that fit in the panel under the tabs.
    #[must_use]
    pub fn rows_shown(panel: Rect) -> usize {
        unimplemented!()
    }

    /// The last first row worth scrolling to: the last tiles just fit.
    #[must_use]
    pub fn max_first_row(panel: Rect, items: usize) -> usize {
        unimplemented!()
    }

    #[must_use]
    pub fn place(panel: Rect, items: usize, first_row: usize) -> Self {
        unimplemented!()
    }

    /// # Panics
    /// When there is no such tab.
    #[must_use]
    pub fn tab(&self, tab: Tab) -> Rect {
        unimplemented!()
    }

    /// The tile of an item, if it is shown.
    #[must_use]
    pub fn tile(&self, item: usize) -> Option<Rect> {
        unimplemented!()
    }

    #[must_use]
    pub fn at(&self, x: f32, y: f32) -> Option<PanelHit> {
        unimplemented!()
    }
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

    fn panel() -> Rect {
        Rect {
            x: 1260.0,
            y: 90.0,
            w: 340.0,
            h: 600.0,
        }
    }

    #[test]
    fn terrain_holds_the_themes_floors_then_its_grounds() {
        let p = pack();
        let items = palette(Tab::Terrain, &p, ThemeId(0), &info(), 0);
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
        let light = palette(Tab::Terrain, &p, ThemeId(0), &info(), 0);
        let grim = palette(Tab::Terrain, &p, ThemeId(2), &info(), 0);
        assert_ne!(light[0].picture, grim[0].picture);
    }

    #[test]
    fn walls_hold_the_walls_and_a_door() {
        let p = pack();
        let drawing_doors = MenuInfo {
            paint: Paint::Door,
            ..info()
        };
        let items = palette(Tab::Walls, &p, ThemeId(1), &drawing_doors, 0);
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
        let items = palette(Tab::Props, &p, ThemeId(0), &placing, 2);
        assert_eq!(items.len(), p.props.len());
        assert_eq!(items[2].commands, [Command::ChooseProp(2)]);
        assert_eq!(items[0].cells, Some((p.props[0].width, p.props[0].height)));
        let lit: Vec<usize> = (0..items.len()).filter(|&i| items[i].active).collect();
        assert_eq!(lit, [2]);
        let drawing = palette(Tab::Props, &p, ThemeId(0), &info(), 2);
        assert!(!drawing.iter().any(|i| i.active), "not placing: nothing lit");
    }

    #[test]
    fn effects_are_every_kind_with_its_picture() {
        let p = pack();
        let armed = MenuInfo {
            placing: Some(Placing::Effect(EffectKind::Lamp)),
            ..info()
        };
        let items = palette(Tab::Effects, &p, ThemeId(0), &armed, 0);
        assert_eq!(items.len(), EffectKind::ALL.len());
        for (item, kind) in items.iter().zip(EffectKind::ALL) {
            assert_eq!(item.commands, [Command::ArmEffect(kind)]);
            assert_eq!(item.name, kind.name());
            assert_eq!(item.active, kind == EffectKind::Lamp);
        }
        assert_eq!(effect_look(EffectKind::Campfire), Look::FirePit);
        assert_eq!(effect_look(EffectKind::Fireplace), Look::Hearth);
    }

    #[test]
    fn nothing_is_lit_while_opening_fog() {
        let p = pack();
        let fog = MenuInfo {
            editing: false,
            ..info()
        };
        for tab in Tab::ALL {
            assert!(!palette(tab, &p, ThemeId(0), &fog, 0).iter().any(|i| i.active));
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
        let fx = MenuInfo {
            placing: Some(Placing::Effect(EffectKind::Smoke)),
            ..info()
        };
        assert_eq!(tab_of(&fx), Some(Tab::Effects));
        let fog = MenuInfo {
            editing: false,
            ..info()
        };
        assert_eq!(tab_of(&fog), None);
    }

    #[test]
    fn tabs_lie_in_a_row_and_tiles_in_four_columns_under_them() {
        let l = PaletteLayout::place(panel(), 10, 0);
        let terrain = l.tab(Tab::Terrain);
        let effects = l.tab(Tab::Effects);
        assert!((terrain.y - effects.y).abs() < 0.01 && terrain.x < effects.x);
        assert!(effects.x + effects.w <= panel().x + panel().w + 0.01);
        let t: Vec<Rect> = (0..10).map(|i| l.tile(i).unwrap()).collect();
        assert!((t[0].y - t[3].y).abs() < 0.01, "first row");
        assert!(t[4].y > t[0].y + t[0].h, "fifth on the next row");
        assert!((t[4].x - t[0].x).abs() < 0.01);
        assert!(t[0].y >= terrain.y + terrain.h);
        for r in &t {
            assert!(r.x >= panel().x && r.x + r.w <= panel().x + panel().w + 0.01);
        }
        assert_eq!(
            l.at(t[5].x + 1.0, t[5].y + 1.0),
            Some(PanelHit::Item(5))
        );
        assert_eq!(
            l.at(effects.x + 2.0, effects.y + 2.0),
            Some(PanelHit::Tab(Tab::Effects))
        );
        assert_eq!(l.at(panel().x + 1.0, panel().y + panel().h - 1.0), None);
    }

    #[test]
    fn tiles_past_the_bottom_hide_and_scrolling_shows_them() {
        let rows = PaletteLayout::rows_shown(panel());
        assert!(rows >= 4, "{rows}");
        let items = COLUMNS * (rows + 3) - 1;
        let top = PaletteLayout::place(panel(), items, 0);
        assert!(top.tile(0).is_some());
        assert!(top.tile(items - 1).is_none(), "below the panel");
        let bottom_edge = panel().y + panel().h;
        for i in 0..items {
            if let Some(r) = top.tile(i) {
                assert!(r.y + r.h <= bottom_edge + 0.01, "{i}");
            }
        }
        assert_eq!(PaletteLayout::max_first_row(panel(), items), 3);
        let down = PaletteLayout::place(panel(), items, 99);
        assert!(down.tile(0).is_none(), "scrolled past");
        assert!(down.tile(items - 1).is_some(), "the last row shows");
        assert_eq!(down.tile(COLUMNS * 3), top.tile(0), "a whole row up");
        assert_eq!(PaletteLayout::max_first_row(panel(), 3), 0);
    }
}
