//! The palette panel on the right of the GM window: tabs of terrain, walls, props and
//! effects with a tile for each. What the tabs hold and where each tile lies comes from
//! `table-core`; this draws them, scrolls them with the wheel and passes a clicked tile's
//! commands on.

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::text::{Justify, LineBreak, TextBounds, TextLayout};
use bevy::window::PrimaryWindow;
use table_core::menu::MenuInfo;
use table_core::palette::{PaletteItem, PaletteLayout, PanelHit, Picture, Tab, palette, tab_of};
use table_core::toolbar::Rect;

use super::gm_menu::{GmMenu, menu_info};
use super::living::Art;
use super::{DOOR_COLOR, Table, apply, editor_layout, scene_theme, ui_font};
use crate::textures::Pack;

const Z_PANEL: f32 = 14.5;
const PANEL_BACK: Color = Color::srgb(0.11, 0.1, 0.09);
const EDGE: Color = Color::srgb(0.23, 0.2, 0.17);
const TILE: Color = Color::srgb(0.165, 0.15, 0.125);
const TILE_HOVER: Color = Color::srgb(0.25, 0.21, 0.15);
const LIT: Color = Color::srgb(0.83, 0.65, 0.29);
const LABEL: Color = Color::srgb(0.93, 0.91, 0.86);
const DIM: Color = Color::srgb(0.62, 0.57, 0.49);
const HINT_BACK: Color = Color::srgba(0.05, 0.045, 0.04, 0.96);
/// Rows scrolled by one notch of the wheel.
const WHEEL_ROWS: f32 = 1.0;
/// Pixels of a touchpad's scroll that make one row.
const PIXELS_PER_ROW: f32 = 60.0;
const NAME_FONT: f32 = 11.0;
/// Height of the name under a tile's picture.
const NAME_HEIGHT: f32 = 28.0;

/// Window size, tab, first row, hover, lit tiles and theme of a drawing.
type Drawn = (u32, u32, Tab, usize, Option<PanelHit>, Vec<bool>, u16);

#[derive(Resource, Default)]
pub(super) struct GmPanel {
    tab: Tab,
    first_row: usize,
    hover: Option<PanelHit>,
    /// The tab of what the left button did last frame: when it changes, the panel shows it.
    followed: Option<Tab>,
    /// Touchpad pixels not yet making a whole row.
    wheel_rest: f32,
    /// Window size, tab, scroll, hover and lit tiles the drawing shows.
    drawn_for: Option<Drawn>,
}

fn items(table: &Table, pack: Option<&Pack>, tab: Tab, info: &MenuInfo) -> Vec<PaletteItem> {
    pack.map_or_else(Vec::new, |p| {
        palette(tab, &p.def, scene_theme(table), info, table.prop)
    })
}

/// The wheel scrolls the tiles, a click on a tab opens it, a click on a tile does its
/// commands. The panel follows the left button to the tab of what it now puts on the map.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_panel(
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    pack: Option<Res<Pack>>,
    mut table: ResMut<Table>,
    mut menu: ResMut<GmMenu>,
    mut panel: ResMut<GmPanel>,
) {
    let info = menu_info(&table, pack.as_deref());
    let follow = tab_of(&info);
    if follow != panel.followed {
        panel.followed = follow;
        if let Some(tab) = follow
            && tab != panel.tab
        {
            panel.tab = tab;
            panel.first_row = 0;
        }
    }
    let Ok(window) = gm_windows.single() else {
        wheel.clear();
        return;
    };
    let Some(side) = editor_layout(window).side else {
        wheel.clear();
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        wheel.clear();
        if panel.hover.is_some() {
            panel.hover = None;
        }
        return;
    };
    let over = side.contains(cursor.x, cursor.y);
    let count = items(&table, pack.as_deref(), panel.tab, &info).len();
    let delta: f32 = wheel
        .read()
        .map(|m| match m.unit {
            MouseScrollUnit::Line => m.y * WHEEL_ROWS,
            MouseScrollUnit::Pixel => m.y / PIXELS_PER_ROW,
        })
        .sum();
    if over && delta != 0.0 && !menu.is_open() {
        let rows = panel.wheel_rest - delta;
        let whole = rows.trunc();
        panel.wheel_rest = rows - whole;
        let max = PaletteLayout::max_first_row(side, count);
        // Small: a few rows a frame.
        #[allow(clippy::cast_possible_truncation)]
        let step = whole as i64;
        let first = i64::try_from(panel.first_row)
            .unwrap_or(0)
            .saturating_add(step)
            .clamp(0, i64::try_from(max).unwrap_or(0));
        panel.first_row = usize::try_from(first).unwrap_or(0);
    }
    let layout = PaletteLayout::place(side, count, panel.first_row);
    let hover = over
        .then(|| layout.at(cursor.x, cursor.y))
        .flatten()
        .filter(|_| !menu.is_open());
    if hover != panel.hover {
        panel.hover = hover;
    }
    if !over || !mouse.just_pressed(MouseButton::Left) || menu.blocks_mouse() {
        return;
    }
    match hover {
        Some(PanelHit::Tab(tab)) => {
            panel.tab = tab;
            panel.first_row = 0;
        }
        Some(PanelHit::Item(i)) => {
            let chosen = items(&table, pack.as_deref(), panel.tab, &info);
            if let Some(item) = chosen.get(i) {
                for &command in &item.commands {
                    apply(&mut table, pack.as_deref(), command);
                }
            }
        }
        None => {}
    }
    // A press on the panel never reaches the map.
    menu.swallow_click();
}

#[derive(Component)]
pub(super) struct PanelPart;

/// Draws the panel again when the window, the tab, the scroll, the hover or the lit tile
/// changed.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(super) fn redraw_panel(
    mut commands: Commands,
    table: Res<Table>,
    pack: Option<Res<Pack>>,
    art: Option<Res<Art>>,
    mut panel: ResMut<GmPanel>,
    old: Query<Entity, With<PanelPart>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
) {
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let info = menu_info(&table, pack.as_deref());
    let list = items(&table, pack.as_deref(), panel.tab, &info);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let key = (
        window.width() as u32,
        window.height() as u32,
        panel.tab,
        panel.first_row,
        panel.hover,
        list.iter().map(|i| i.active).collect::<Vec<bool>>(),
        scene_theme(&table).0,
    );
    if panel.drawn_for.as_ref() == Some(&key) {
        return;
    }
    panel.drawn_for = Some(key);
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let Some(side) = editor_layout(window).side else {
        return;
    };
    let to_world = |x: f32, y: f32| Vec2::new(x - window.width() / 2.0, window.height() / 2.0 - y);
    let rect = |commands: &mut Commands, r: Rect, color: Color, z: f32| {
        let at = to_world(r.x + r.w / 2.0, r.y + r.h / 2.0);
        commands.spawn((
            PanelPart,
            Sprite::from_color(color, Vec2::new(r.w, r.h)),
            Transform::from_xyz(at.x, at.y, z),
        ));
    };
    let text = |commands: &mut Commands, s: &str, x: f32, y: f32, size: f32, color: Color| {
        let at = to_world(x, y);
        commands.spawn((
            PanelPart,
            Text2d::new(s.to_owned()),
            ui_font(size),
            TextColor(color),
            Anchor::CENTER,
            Transform::from_xyz(at.x, at.y, Z_PANEL + 0.3),
        ));
    };
    rect(&mut commands, side, PANEL_BACK, Z_PANEL);
    rect(&mut commands, Rect { w: 1.0, ..side }, EDGE, Z_PANEL + 0.05);
    let layout = PaletteLayout::place(side, list.len(), panel.first_row);
    for tab in Tab::ALL {
        let r = layout.tab(tab);
        let open = tab == panel.tab;
        let hovered = panel.hover == Some(PanelHit::Tab(tab));
        let color = if open || hovered { LIT } else { DIM };
        text(
            &mut commands,
            tab.name(),
            r.x + r.w / 2.0,
            r.y + r.h / 2.0,
            12.5,
            color,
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
    if list.is_empty() {
        let r = layout.tab(Tab::Terrain);
        text(
            &mut commands,
            "Нет набора текстур",
            side.x + side.w / 2.0,
            r.y + r.h + 40.0,
            13.0,
            DIM,
        );
    }
    for (i, item) in list.iter().enumerate() {
        let Some(r) = layout.tile(i) else {
            continue;
        };
        let hovered = panel.hover == Some(PanelHit::Item(i));
        if item.active {
            let frame = Rect {
                x: r.x - 2.0,
                y: r.y - 2.0,
                w: r.w + 4.0,
                h: r.h + 4.0,
            };
            rect(&mut commands, frame, LIT, Z_PANEL + 0.08);
        }
        rect(
            &mut commands,
            r,
            if hovered { TILE_HOVER } else { TILE },
            Z_PANEL + 0.1,
        );
        // The picture fills the tile above its name, keeping its proportions.
        let room = Vec2::new(r.w - 10.0, r.h - NAME_HEIGHT - 8.0);
        let center = to_world(r.x + r.w / 2.0, r.y + 4.0 + room.y / 2.0);
        let fitted = |w: f32, h: f32| {
            let scale = (room.x / w.max(1.0)).min(room.y / h.max(1.0));
            Vec2::new(w * scale, h * scale)
        };
        let sprite = match &item.picture {
            Picture::Material(id) => pack.as_ref().and_then(|p| {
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
            Picture::Prop(id) => pack.as_ref().and_then(|p| {
                let tile = p.props.get(id)?;
                #[allow(clippy::cast_precision_loss)]
                let fit = fitted(tile.width as f32, tile.height as f32);
                Some(Sprite {
                    image: tile.image.clone(),
                    custom_size: Some(fit),
                    ..default()
                })
            }),
            Picture::Effect(look) => art.as_ref().and_then(|a| {
                let (image, aspect) = a.0.get(look)?;
                Some(Sprite {
                    image: image.clone(),
                    custom_size: Some(fitted(1.0, *aspect)),
                    ..default()
                })
            }),
            Picture::Door => Some(Sprite::from_color(
                DOOR_COLOR,
                Vec2::new(room.y * 0.35, room.y * 0.9),
            )),
        };
        if let Some(sprite) = sprite {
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
        if let Some((w, h)) = item.cells {
            let at = to_world(r.x + r.w - 4.0, r.y + 3.0);
            commands.spawn((
                PanelPart,
                Text2d::new(format!("{w}×{h}")),
                ui_font(10.0),
                TextColor(DIM),
                Anchor::TOP_RIGHT,
                Transform::from_xyz(at.x, at.y, Z_PANEL + 0.3),
            ));
        }
    }
    // More tiles below or above: a thin bar on the panel's right edge shows where the
    // shown rows are among all.
    let max = PaletteLayout::max_first_row(side, list.len());
    if max > 0 {
        let rows = list.len().div_ceil(table_core::palette::COLUMNS);
        let shown = PaletteLayout::rows_shown(side);
        let track_top = layout.tab(Tab::Terrain).y + layout.tab(Tab::Terrain).h + 6.0;
        let track = side.y + side.h - track_top - 6.0;
        #[allow(clippy::cast_precision_loss)]
        let (h, y) = (
            track * shown as f32 / rows as f32,
            track_top + track * panel.first_row as f32 / rows as f32,
        );
        rect(
            &mut commands,
            Rect {
                x: side.x + side.w - 4.0,
                y,
                w: 3.0,
                h,
            },
            EDGE,
            Z_PANEL + 0.2,
        );
    }
    // The hovered tile's full name, in case it was cut.
    if let Some(PanelHit::Item(i)) = panel.hover
        && let (Some(item), Some(r)) = (list.get(i), layout.tile(i))
    {
        let label = item.cells.map_or_else(
            || item.name.clone(),
            |(w, h)| format!("{} · {w}×{h} клеток", item.name),
        );
        let width = table_core::toolbar::label_width(&label, 12.0);
        let left =
            (r.x + r.w / 2.0 - width / 2.0).clamp(side.x + 4.0, side.x + side.w - width - 4.0);
        let top = r.y + r.h + 2.0;
        let tip = Rect {
            x: left,
            y: top,
            w: width,
            h: 22.0,
        };
        rect(&mut commands, tip, HINT_BACK, Z_PANEL + 1.0);
        let at = to_world(left + 10.0, top + 11.0);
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
