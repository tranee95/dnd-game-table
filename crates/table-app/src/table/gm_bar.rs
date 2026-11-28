//! The menu bar and the ribbon at the top of the GM window. What they hold and where each
//! button lies comes from `table-core`; this draws them, with pixel icons and texture
//! swatches, opens a menu's list under its title and passes a pressed button's command on.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;
use bevy::window::PrimaryWindow;
use table_core::edit::Paint;
use table_core::menu::MenuInfo;
use table_core::ribbon::{Face, ICON_SIDE, Icon, icon_rows, ribbon, ribbon_layout};
use table_core::scene::CellKind;
use table_core::screens::BACK_LABEL;
use table_core::toolbar::{BarLayout, MENU_TITLES, Rect, back_button, label_width, menu_bar};

use super::gm_menu::{GmMenu, menu_info};
use super::{DOOR_COLOR, GM_MARGIN, Table, apply, scene_theme, ui_font};
use crate::textures::Pack;

const Z_BAR: f32 = 15.0;
const FONT: f32 = 15.0;
const BAR_BACK: Color = Color::srgb(0.11, 0.1, 0.09);
const BUTTON: Color = Color::srgb(0.17, 0.155, 0.135);
const BUTTON_HOVER: Color = Color::srgb(0.27, 0.22, 0.15);
const BUTTON_ON: Color = Color::srgb(0.55, 0.4, 0.17);
const LABEL: Color = Color::srgb(0.93, 0.91, 0.86);
const HINT_BACK: Color = Color::srgba(0.05, 0.045, 0.04, 0.96);
const KEY: Color = Color::srgb(0.62, 0.57, 0.49);
const ICON_INK: Color = Color::srgb(0.93, 0.91, 0.86);
const ICON_LIT: Color = Color::srgb(1.0, 0.86, 0.5);
const VOID_SWATCH: Color = Color::srgb(0.07, 0.07, 0.08);
/// Icons are drawn this many screen pixels per icon pixel.
const ICON_SCALE: f32 = 2.0;
/// Space between the menu bar and the buttons, and under the buttons.
const ROW_GAP: f32 = 6.0;

/// Where the menu titles and the buttons lie in a GM window this wide. The first place of
/// the menu row is the way back, the menu titles follow it.
pub(super) fn bars(window_width: f32) -> (BarLayout, BarLayout) {
    let max = (window_width - 2.0 * GM_MARGIN).max(1.0);
    let titles: Vec<f32> = std::iter::once(BACK_LABEL)
        .chain(MENU_TITLES)
        .map(|t| label_width(t, FONT))
        .collect();
    let menus = BarLayout::place(&titles, &[], GM_MARGIN, ROW_GAP, max);
    let tools = ribbon_layout(
        &ribbon(&MenuInfo::default()),
        GM_MARGIN,
        ROW_GAP + menus.height() + ROW_GAP,
        max,
    );
    (menus, tools)
}

/// The bottom of the ribbon: the rulers, the map and the panel start here.
pub(super) fn bars_bottom(window_width: f32) -> f32 {
    let (menus, tools) = bars(window_width);
    ROW_GAP + menus.height() + ROW_GAP + tools.height() + ROW_GAP
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hover {
    Back,
    Title(usize),
    Button(usize),
}

#[derive(Resource, Default)]
pub(super) struct GmBar {
    hover: Option<Hover>,
    /// Size of the window and state of the table the drawing shows.
    drawn_for: Option<(u32, u32, Vec<bool>)>,
}

/// The ribbon's icons as pictures, made once at start.
#[derive(Resource)]
pub(super) struct Icons(HashMap<Icon, Handle<Image>>);

/// Turns each icon's rows into a small crisp picture: white where drawn, so a sprite's
/// colour tints it.
pub(super) fn make_icons(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mut map = HashMap::new();
    for icon in Icon::ALL {
        let pixels: Vec<u8> = icon_rows(icon)
            .iter()
            .flat_map(|row| row.bytes())
            .flat_map(|b| if b == b'#' { [255; 4] } else { [0; 4] })
            .collect();
        #[allow(clippy::cast_possible_truncation)]
        let side = ICON_SIDE as u32;
        let mut image = Image::new(
            Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            pixels,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.sampler = ImageSampler::nearest();
        map.insert(icon, images.add(image));
    }
    commands.insert_resource(Icons(map));
}

/// The texture a material swatch shows: the material the left button would draw, one cell
/// of it.
fn swatch(table: &Table, pack: &Pack, paint: Paint) -> Option<(Handle<Image>, bevy::math::Rect)> {
    let kind = match paint {
        Paint::Floor => CellKind::Floor,
        Paint::Wall => CellKind::Wall,
        Paint::Void => CellKind::Void,
        Paint::Door => return None,
    };
    let look = if table.paint == paint { table.look } else { 0 };
    let choices = pack.def.choices(scene_theme(table), kind);
    let material = choices.get(usize::from(look)).or_else(|| choices.first())?;
    let tile = pack.tiles.get(&material.id)?;
    #[allow(clippy::cast_precision_loss)]
    let side = pack.def.cell_px as f32;
    Some((
        tile.image.clone(),
        bevy::math::Rect::new(0.0, 0.0, side, side),
    ))
}

/// A piece of the drawn bars.
#[derive(Component)]
pub(super) struct BarPart;

/// A click on a menu title opens its list; a click on a button does its command.
pub(super) fn handle_bar(
    mouse: Res<ButtonInput<MouseButton>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    pack: Option<Res<Pack>>,
    mut table: ResMut<Table>,
    mut menu: ResMut<GmMenu>,
    mut bar: ResMut<GmBar>,
) {
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        bar.hover = None;
        return;
    };
    let (menus, tools) = bars(window.width());
    let hover = menus
        .at(cursor.x, cursor.y)
        .map(|i| i.checked_sub(1).map_or(Hover::Back, Hover::Title))
        .or_else(|| tools.at(cursor.x, cursor.y).map(Hover::Button));
    if hover != bar.hover {
        bar.hover = hover;
    }
    // The open menu or a click it just took owns this press.
    if !mouse.just_pressed(MouseButton::Left) || menu.blocks_mouse() {
        return;
    }
    let info = menu_info(&table, pack.as_deref());
    match hover {
        Some(Hover::Back) => {
            apply(&mut table, pack.as_deref(), back_button(&info).command);
            menu.swallow_click();
        }
        Some(Hover::Title(i)) => {
            let all = menu_bar(&table.scene, &info);
            if let Some(list) = all.into_iter().nth(i) {
                let r = menus.rect(i + 1);
                menu.open_at(list.entries, r.x, r.y + r.h, window);
            }
        }
        Some(Hover::Button(i)) => {
            if let Some(command) = ribbon(&info).into_iter().nth(i).and_then(|b| b.command) {
                apply(&mut table, pack.as_deref(), command);
            }
            menu.swallow_click();
        }
        // A press on the bar between buttons must not reach the map below it.
        None if cursor.y < bars_bottom(window.width()) => menu.swallow_click(),
        None => {}
    }
}

/// Draws the bars, again only when the window, the lit buttons or the hover changed.
#[allow(clippy::too_many_lines)]
pub(super) fn redraw_bar(
    mut commands: Commands,
    table: Res<Table>,
    pack: Option<Res<Pack>>,
    icons: Option<Res<Icons>>,
    mut bar: ResMut<GmBar>,
    old: Query<Entity, With<BarPart>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
) {
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let info = menu_info(&table, pack.as_deref());
    let buttons = ribbon(&info);
    let mut state: Vec<bool> = buttons.iter().map(|b| b.active).collect();
    // The brush size and the swatches' textures are drawn too.
    let shown = [
        table.brush,
        u32::from(table.look),
        u32::from(scene_theme(&table).0),
    ];
    state.extend(
        shown
            .iter()
            .flat_map(|v| (0..8).map(move |bit| v >> bit & 1 == 1)),
    );
    state.extend([
        table.paint == Paint::Floor,
        table.paint == Paint::Wall,
        table.paint == Paint::Void,
    ]);
    // Hover is part of what is drawn: encode it after the lit flags.
    let hover_code = match bar.hover {
        None => 0,
        Some(Hover::Back) => 99,
        Some(Hover::Title(i)) => 1 + i,
        Some(Hover::Button(i)) => 100 + i,
    };
    state.extend((0..8).map(|bit| hover_code >> bit & 1 == 1));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let key = (window.width() as u32, window.height() as u32, state);
    if bar.drawn_for.as_ref() == Some(&key) {
        return;
    }
    bar.drawn_for = Some(key);
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let (menus, tools) = bars(window.width());
    // GM camera: world origin at the window center, y up.
    let to_world = |x: f32, y: f32| Vec2::new(x - window.width() / 2.0, window.height() / 2.0 - y);
    let strip = |commands: &mut Commands, top: f32, height: f32| {
        let at = to_world(window.width() / 2.0, top + height / 2.0);
        commands.spawn((
            BarPart,
            Sprite::from_color(BAR_BACK, Vec2::new(window.width(), height)),
            Transform::from_xyz(at.x, at.y, Z_BAR),
        ));
    };
    strip(&mut commands, 0.0, menus.height() + 2.0 * ROW_GAP);
    let draw = |commands: &mut Commands, r: Rect, label: &str, back: Color| {
        let at = to_world(r.x + r.w / 2.0, r.y + r.h / 2.0);
        commands.spawn((
            BarPart,
            Sprite::from_color(back, Vec2::new(r.w, r.h)),
            Transform::from_xyz(at.x, at.y, Z_BAR + 0.1),
        ));
        commands.spawn((
            BarPart,
            Text2d::new(label.to_owned()),
            ui_font(FONT),
            TextColor(LABEL),
            Anchor::CENTER,
            Transform::from_xyz(at.x, at.y, Z_BAR + 0.2),
        ));
    };
    let way_back = back_button(&info);
    let back = if bar.hover == Some(Hover::Back) {
        BUTTON_HOVER
    } else {
        BUTTON
    };
    draw(&mut commands, menus.rect(0), &way_back.label, back);
    for (i, title) in MENU_TITLES.iter().enumerate() {
        let back = if bar.hover == Some(Hover::Title(i)) {
            BUTTON_HOVER
        } else {
            BAR_BACK
        };
        draw(&mut commands, menus.rect(i + 1), title, back);
    }
    strip(
        &mut commands,
        menus.height() + 2.0 * ROW_GAP,
        tools.height() + ROW_GAP,
    );
    for (i, button) in buttons.iter().enumerate() {
        let r = tools.rect(i);
        let back = if button.active {
            BUTTON_ON
        } else if bar.hover == Some(Hover::Button(i)) {
            BUTTON_HOVER
        } else if matches!(button.face, Face::Number(_)) {
            BAR_BACK
        } else {
            BUTTON
        };
        let at = to_world(r.x + r.w / 2.0, r.y + r.h / 2.0);
        commands.spawn((
            BarPart,
            Sprite::from_color(back, Vec2::new(r.w, r.h)),
            Transform::from_xyz(at.x, at.y, Z_BAR + 0.1),
        ));
        match button.face {
            Face::Icon(icon) => {
                if let Some(image) = icons.as_ref().and_then(|i| i.0.get(&icon)) {
                    #[allow(clippy::cast_precision_loss)]
                    let side = ICON_SIDE as f32 * ICON_SCALE;
                    commands.spawn((
                        BarPart,
                        Sprite {
                            image: image.clone(),
                            color: if button.active { ICON_LIT } else { ICON_INK },
                            custom_size: Some(Vec2::splat(side)),
                            ..default()
                        },
                        Transform::from_xyz(at.x, at.y, Z_BAR + 0.2),
                    ));
                }
            }
            Face::Swatch(paint) => {
                // Inset, so the lit or hovered button shows round it as a frame.
                let size = Vec2::new(r.w - 6.0, r.h - 6.0);
                let texture = pack.as_ref().and_then(|p| swatch(&table, p, paint));
                let sprite = match (texture, paint) {
                    (Some((image, rect)), _) => Sprite {
                        image,
                        rect: Some(rect),
                        custom_size: Some(size),
                        ..default()
                    },
                    (None, Paint::Door) => Sprite::from_color(DOOR_COLOR, size),
                    (None, Paint::Void) => Sprite::from_color(VOID_SWATCH, size),
                    (None, _) => Sprite::from_color(BUTTON, size),
                };
                commands.spawn((
                    BarPart,
                    sprite,
                    Transform::from_xyz(at.x, at.y, Z_BAR + 0.2),
                ));
            }
            Face::Number(n) => {
                commands.spawn((
                    BarPart,
                    Text2d::new(n.to_string()),
                    ui_font(FONT + 2.0),
                    TextColor(LABEL),
                    Anchor::CENTER,
                    Transform::from_xyz(at.x, at.y, Z_BAR + 0.2),
                ));
            }
        }
        if !button.key.is_empty() {
            let corner = to_world(r.x + r.w - 3.0, r.y + r.h - 1.0);
            commands.spawn((
                BarPart,
                Text2d::new(button.key),
                ui_font(10.0),
                TextColor(KEY),
                Anchor::BOTTOM_RIGHT,
                Transform::from_xyz(corner.x, corner.y, Z_BAR + 0.3),
            ));
        }
    }
    // The hint of the button under the mouse, just below it.
    let hinted = match bar.hover {
        Some(Hover::Button(i)) => buttons.get(i).map(|b| (b.hint.as_str(), tools.rect(i))),
        Some(Hover::Back) => Some((way_back.hint.as_str(), menus.rect(0))),
        _ => None,
    };
    if let Some((hint, r)) = hinted {
        let width = label_width(hint, 13.0);
        let left = r.x.min(window.width() - width - GM_MARGIN).max(0.0);
        let top = r.y + r.h + 4.0;
        let at = to_world(left + width / 2.0, top + 12.0);
        commands.spawn((
            BarPart,
            Sprite::from_color(HINT_BACK, Vec2::new(width, 24.0)),
            Transform::from_xyz(at.x, at.y, Z_BAR + 1.0),
        ));
        let at = to_world(left + 10.0, top + 12.0);
        commands.spawn((
            BarPart,
            Text2d::new(hint.to_owned()),
            ui_font(13.0),
            TextColor(LABEL),
            Anchor::CENTER_LEFT,
            Transform::from_xyz(at.x, at.y, Z_BAR + 1.1),
        ));
    }
}
