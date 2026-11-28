//! The menu bar and the button row at the top of the GM window. What they hold and where
//! each button lies comes from `table-core`; this draws them, opens a menu's list under its
//! title and passes a pressed button's command on.

use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::window::PrimaryWindow;
use table_core::menu::MenuInfo;
use table_core::screens::BACK_LABEL;
use table_core::toolbar::{
    BarLayout, MENU_TITLES, Rect, back_button, label_width, menu_bar, toolbar,
};

use super::gm_menu::{GmMenu, menu_info};
use super::{GM_MARGIN, Table, apply, ui_font};
use crate::textures::Pack;

const Z_BAR: f32 = 15.0;
const FONT: f32 = 15.0;
const BAR_BACK: Color = Color::srgb(0.11, 0.1, 0.09);
const BUTTON: Color = Color::srgb(0.17, 0.155, 0.135);
const BUTTON_HOVER: Color = Color::srgb(0.27, 0.22, 0.15);
const BUTTON_ON: Color = Color::srgb(0.55, 0.4, 0.17);
const LABEL: Color = Color::srgb(0.93, 0.91, 0.86);
const HINT_BACK: Color = Color::srgba(0.05, 0.045, 0.04, 0.96);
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
    let buttons = toolbar(&MenuInfo::default());
    let widths: Vec<f32> = buttons
        .iter()
        .map(|b| label_width(&b.label, FONT))
        .collect();
    let groups: Vec<bool> = buttons.iter().map(|b| b.group).collect();
    let tools = BarLayout::place(
        &widths,
        &groups,
        GM_MARGIN,
        ROW_GAP + menus.height() + ROW_GAP,
        max,
    );
    (menus, tools)
}

/// The bottom of the button row: the status text starts here.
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
            if let Some(button) = toolbar(&info).into_iter().nth(i) {
                apply(&mut table, pack.as_deref(), button.command);
            }
            menu.swallow_click();
        }
        // A press on the bar between buttons must not reach the map below it.
        None if cursor.y < bars_bottom(window.width()) => menu.swallow_click(),
        None => {}
    }
}

/// Draws the bars, again only when the window, the lit buttons or the hover changed.
pub(super) fn redraw_bar(
    mut commands: Commands,
    table: Res<Table>,
    pack: Option<Res<Pack>>,
    mut bar: ResMut<GmBar>,
    old: Query<Entity, With<BarPart>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
) {
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let info = menu_info(&table, pack.as_deref());
    let buttons = toolbar(&info);
    let mut state: Vec<bool> = buttons.iter().map(|b| b.active).collect();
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
    for (i, button) in buttons.iter().enumerate() {
        let back = if button.active {
            BUTTON_ON
        } else if bar.hover == Some(Hover::Button(i)) {
            BUTTON_HOVER
        } else {
            BUTTON
        };
        draw(&mut commands, tools.rect(i), &button.label, back);
    }
    // The hint of the button under the mouse, just below it.
    let hinted = match bar.hover {
        Some(Hover::Button(i)) => buttons.get(i).map(|b| (b, tools.rect(i))),
        Some(Hover::Back) => Some((&way_back, menus.rect(0))),
        _ => None,
    };
    if let Some((button, r)) = hinted {
        let width = label_width(&button.hint, 13.0);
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
            Text2d::new(button.hint.clone()),
            ui_font(13.0),
            TextColor(LABEL),
            Anchor::CENTER_LEFT,
            Transform::from_xyz(at.x, at.y, Z_BAR + 1.1),
        ));
    }
}
