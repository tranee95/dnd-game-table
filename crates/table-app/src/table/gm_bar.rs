//! The menu bar and the ribbon at the top of the GM window. What they hold and where each
//! button lies comes from `table-core`; this draws them, with icons from the icon pack and texture
//! swatches, opens a menu's list under its title and passes a pressed button's command on.

mod drawing_icons;

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;
use bevy::window::PrimaryWindow;
use table_core::construction::WallControl;
use table_core::menu::{Command, MenuInfo};
use table_core::ribbon::{
    Face, ICON_PACK, Icon, RibbonButton, icon_file, ribbon, ribbon_layout, slider_part, slider_size,
};
use table_core::screens::back_label;
use table_core::toolbar::{
    BarLayout, Rect, back_button, label_width, menu_bar, menu_titles, scene_line,
};
use table_core::tools::ToolKind;

use super::gm_menu::{GmMenu, menu_info, with_view};
use super::{GM_MARGIN, GmView, Table, apply, ui_font};
use crate::textures::{Pack, find_dir};

const Z_BAR: f32 = 15.0;
const FONT: f32 = 15.0;
const BAR_BACK: Color = Color::srgb(0.11, 0.1, 0.09);
const BUTTON: Color = Color::srgb(0.17, 0.155, 0.135);
const BUTTON_HOVER: Color = Color::srgb(0.27, 0.22, 0.15);
const BUTTON_ON: Color = Color::srgb(0.55, 0.4, 0.17);
const LABEL: Color = Color::srgb(0.93, 0.91, 0.86);
const HINT_BACK: Color = Color::srgba(0.05, 0.045, 0.04, 0.96);
const KEY: Color = Color::srgb(0.62, 0.57, 0.49);
const MENU_BACK: Color = Color::srgb(0.05, 0.047, 0.043);
const EDGE: Color = Color::srgb(0.23, 0.2, 0.17);
const LIT: Color = Color::srgb(0.83, 0.65, 0.29);
const MODE_ON_TEXT: Color = Color::srgb(0.1, 0.08, 0.03);
/// Room at each end of the brush slider's groove: the left for the knob, the right for the
/// number.
const SLIDER_LEFT: f32 = 8.0;
const SLIDER_RIGHT: f32 = 22.0;
const ICON_INK: Color = Color::srgb(0.93, 0.91, 0.86);
const ICON_LIT: Color = Color::srgb(1.0, 0.86, 0.5);
/// Side of an icon on a ribbon button and on a layer's eye, in screen pixels.
const ICON_PX: f32 = 28.0;
const EYE_ICON_PX: f32 = 18.0;
/// Icons are rendered this many pixels across, then shrunk smoothly.
const ICON_RENDER: u32 = 64;
/// Space between the menu bar and the buttons, and under the buttons.
const ROW_GAP: f32 = 6.0;
const CONTEXT_HEIGHT: f32 = 32.0;

/// Where the menu titles and the buttons lie in a GM window this wide. The first place of
/// the menu row is the way back, the menu titles follow it.
pub(super) fn bars(window_width: f32, buttons: &[RibbonButton]) -> (BarLayout, BarLayout) {
    let max = (window_width - 2.0 * GM_MARGIN).max(1.0);
    let titles: Vec<f32> = std::iter::once(back_label())
        .chain(menu_titles())
        .map(|t| label_width(t, FONT))
        .collect();
    let menus = BarLayout::place(&titles, &[], GM_MARGIN, ROW_GAP, max);
    let tools = ribbon_layout(buttons, GM_MARGIN, ROW_GAP + menus.height() + ROW_GAP, max);
    (menus, tools)
}

/// The bottom of the ribbon: the rulers, the map and the panel start here. It is the same
/// whichever tool is in hand, so the map never jumps when the ribbon changes.
pub(super) fn bars_bottom(window_width: f32) -> f32 {
    use table_core::preferences::{Language, language};
    thread_local! { static LAST: std::cell::Cell<Option<(u32,Language,f32)>> = const {std::cell::Cell::new(None)}; }
    let lang = language();
    if let Some((width, old_lang, bottom)) = LAST.get()
        && width == window_width.to_bits()
        && old_lang == lang
    {
        return bottom;
    }
    let mut highest = 0.0_f32;
    let mut menus_height = 0.0;
    for tool in ToolKind::ALL {
        for &mode in tool.modes() {
            let mut info = MenuInfo {
                ambient: match lang {
                    Language::Russian => table_core::light::LightLevel::Dim,
                    Language::English => table_core::light::LightLevel::Bright,
                },
                ..MenuInfo::default()
            };
            info.tools.set_mode(mode);
            let (menus, tools) = bars(window_width, &ribbon(&info));
            menus_height = menus.height();
            highest = highest.max(tools.height());
        }
    }
    let bottom = ROW_GAP + menus_height + ROW_GAP + highest + ROW_GAP + CONTEXT_HEIGHT;
    LAST.set(Some((window_width.to_bits(), lang, bottom)));
    bottom
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hover {
    Back,
    Floor(Command),
    Title(usize),
    Button(usize),
    Wall(usize, WallControl),
}

#[derive(Resource, Default)]
pub(super) struct GmBar {
    hover: Option<Hover>,
    /// The brush slider is being dragged.
    sliding: bool,
    /// Size of the window and state of the table the drawing shows.
    drawn_for: Option<(u32, u32, String)>,
}

/// The ribbon's icons as pictures, made once at start.
#[derive(Resource)]
pub(super) struct Icons(
    HashMap<Icon, Handle<Image>>,
    Vec<(WallControl, Handle<Image>)>,
);

/// Renders each icon's SVG from the icon pack into a picture: white where drawn, so a
/// sprite's colour tints it. An icon whose file is missing is simply not drawn.
pub(super) fn make_icons(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mut map = HashMap::new();
    let mut drawing = Vec::new();
    for &(action, path) in drawing_icons::STROKES {
        match drawing_icons::render(path) {
            Ok(pixels) => drawing.push((action, images.add(icon_image(pixels)))),
            Err(e) => warn!("drawing icon {action:?}: {e}"),
        }
    }
    let Some(dir) = find_dir(ICON_PACK, "CREDITS.md") else {
        warn!("icon pack {ICON_PACK} not found, the ribbon shows no icons");
        commands.insert_resource(Icons(map, drawing));
        return;
    };
    for icon in Icon::ALL {
        let path = dir.join("icons").join(icon_file(icon));
        match std::fs::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|data| render_svg(&data, ICON_RENDER))
        {
            Ok(pixels) => {
                map.insert(icon, images.add(icon_image(pixels)));
            }
            Err(e) => warn!("icon {icon:?}: {e}"),
        }
    }
    commands.insert_resource(Icons(map, drawing));
}

fn icon_image(pixels: Vec<u8>) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: ICON_RENDER,
            height: ICON_RENDER,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    image
}

fn render_svg(data: &[u8], side: u32) -> Result<Vec<u8>, String> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_data(data, &usvg::Options::default()).map_err(|e| e.to_string())?;
    let mut pixmap =
        tiny_skia::Pixmap::new(side, side).ok_or_else(|| "empty picture".to_owned())?;
    let view = tree.size();
    #[allow(clippy::cast_precision_loss)]
    let scale = side as f32 / view.width().max(view.height());
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Ok(pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect())
}

/// A piece of the drawn bars.
#[derive(Component)]
pub(super) struct BarPart;

/// A click on a menu title opens its list; a click on a button does its command.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(super) fn handle_bar(
    gm_view: Res<GmView>,
    mouse: Res<ButtonInput<MouseButton>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    pack: Option<Res<Pack>>,
    mut table: ResMut<Table>,
    mut menu: ResMut<GmMenu>,
    mut bar: ResMut<GmBar>,
    #[cfg(debug_assertions)] capture: Option<Res<super::wall_capture::Capture>>,
) {
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let cursor = window.cursor_position();
    #[cfg(debug_assertions)]
    let cursor = capture.as_ref().map_or(cursor, |script| script.0);
    let Some(cursor) = cursor else {
        bar.hover = None;
        return;
    };
    let info = with_view(menu_info(&table, pack.as_deref()), &gm_view);
    let buttons = ribbon(&info);
    let (menus, tools) = bars(window.width(), &buttons);
    // A drag on the brush slider sets the size while the button is held.
    if bar.sliding {
        if mouse.pressed(MouseButton::Left) {
            if let Some(i) = buttons
                .iter()
                .position(|b| matches!(b.face, Face::Slider(_)))
            {
                let r = tools.rect(i);
                let size = slider_size(
                    r.x + SLIDER_LEFT,
                    r.w - SLIDER_LEFT - SLIDER_RIGHT,
                    cursor.x,
                );
                if size != table.session.tools.brush() {
                    apply(&mut table, pack.as_deref(), Command::SetBrush(size));
                }
            }
        } else {
            bar.sliding = false;
        }
    }
    let hover = menus
        .at(cursor.x, cursor.y)
        .map(|i| i.checked_sub(1).map_or(Hover::Back, Hover::Title))
        .or_else(|| tools.at(cursor.x, cursor.y).map(Hover::Button));
    let hover = hover.or_else(|| {
        table
            .session
            .wall_controls(window.width(), bars_bottom(window.width()) - CONTEXT_HEIGHT)
            .iter()
            .enumerate()
            .find(|(_, b)| b.rect.contains(cursor.x, cursor.y))
            .map(|(i, b)| Hover::Wall(i, b.action))
    });
    let hover = hover.or_else(|| {
        table_core::layout::floor_command_at(window.height(), cursor.x, cursor.y).map(Hover::Floor)
    });
    if hover != bar.hover {
        bar.hover = hover;
    }
    // The open menu or a click it just took owns this press.
    if !mouse.just_pressed(MouseButton::Left) || menu.blocks_mouse() {
        return;
    }
    match hover {
        Some(Hover::Wall(_, action)) => {
            table.session.wall_control(action);
            if table.session.room_kind() == table_core::construction::RoomKind::Natural
                && let Some(pack) = pack.as_deref()
            {
                table.session.init_natural_materials(&pack.def);
            }
            menu.swallow_click();
        }
        Some(Hover::Floor(Command::CycleFloor)) => {
            menu.open_floor_popup(&table.session.scene, false, window);
            menu.swallow_click();
        }
        Some(Hover::Floor(command)) => {
            apply(&mut table, pack.as_deref(), command);
            menu.swallow_click();
        }
        Some(Hover::Back) => {
            apply(&mut table, pack.as_deref(), back_button(&info).command);
            menu.swallow_click();
        }
        Some(Hover::Title(i)) => {
            let all = menu_bar(&table.session.scene, &info);
            if let Some(list) = all.into_iter().nth(i) {
                let r = menus.rect(i + 1);
                menu.open_at(list.entries, r.x, r.y + r.h, window);
            }
        }
        Some(Hover::Button(i)) => {
            if let Some(button) = buttons.get(i) {
                if let Face::Slider(_) = button.face {
                    let r = tools.rect(i);
                    let size = slider_size(
                        r.x + SLIDER_LEFT,
                        r.w - SLIDER_LEFT - SLIDER_RIGHT,
                        cursor.x,
                    );
                    apply(&mut table, pack.as_deref(), Command::SetBrush(size));
                    bar.sliding = true;
                } else if let Some(command) = button.command {
                    apply(&mut table, pack.as_deref(), command);
                    if matches!(
                        command,
                        Command::SetMode(table_core::tools::Mode::SpellCast)
                            | Command::SetToolKind(ToolKind::Spells)
                    ) {
                        let r = tools.rect(i);
                        let current = menu_info(&table, pack.as_deref());
                        menu.open_at(
                            table_core::toolbar::spell_picker(&current),
                            r.x,
                            r.y + r.h,
                            window,
                        );
                    }
                }
            }
            menu.swallow_click();
        }
        // A press on the bar between buttons must not reach the map below it.
        None if cursor.y < bars_bottom(window.width()) => menu.swallow_click(),
        None => {}
    }
}

/// Draws the bars, again only when the window, the buttons or the hover changed.
#[allow(clippy::too_many_lines, clippy::too_many_arguments)]
pub(super) fn redraw_bar(
    mut commands: Commands,
    table: Res<Table>,
    gm_view: Res<GmView>,
    pack: Option<Res<Pack>>,
    icons: Option<Res<Icons>>,
    mut bar: ResMut<GmBar>,
    old: Query<Entity, With<BarPart>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
) {
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let info = with_view(menu_info(&table, pack.as_deref()), &gm_view);
    let buttons = ribbon(&info);
    let grid = table.session.scene.grid();
    let line = scene_line(&table.session.scene.name, grid.cols(), grid.rows());
    let floor_name = |index| {
        let name = table
            .session
            .scene
            .floors()
            .nth(index)
            .map_or("", |floor| &floor.name);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let limit = ((window.width() - 290.0) / 30.0).clamp(1.0, 40.0) as usize;
        super::library_draw::clip(name, limit)
    };
    let gm_floor = floor_name(table.session.scene.active_floor());
    let shown_floor = floor_name(table.session.table_floor());
    let floor_line = crate::tr_format!(
        "У мастера: {gm_floor}   ·   На столе: {shown_floor}",
        "GM: {gm_floor}   ·   On table: {shown_floor}"
    );
    let contour_hint = match (
        table.session.show_lower_floor,
        table.session.show_upper_floor,
    ) {
        (false, false) => crate::tr!("Контуры стен: выключены", "Wall outlines: off"),
        (true, false) => crate::tr!("Контуры стен: этаж ниже", "Wall outlines: floor below"),
        (false, true) => crate::tr!("Контуры стен: этаж выше", "Wall outlines: floor above"),
        (true, true) => crate::tr!("Контуры стен: оба этажа", "Wall outlines: both floors"),
    };
    // Everything drawn goes into the key: the buttons, the swatches' textures, the hover.
    let context_y = bars_bottom(window.width()) - CONTEXT_HEIGHT;
    let controls = table.session.wall_controls(window.width(), context_y);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let key = (
        window.width() as u32,
        window.height() as u32,
        format!(
            "{buttons:?}{controls:?}{:?}{}{:?}{line}{floor_line}{contour_hint}",
            bar.hover, table.session.look, table.session.paint
        ),
    );
    if bar.drawn_for.as_ref() == Some(&key) {
        return;
    }
    bar.drawn_for = Some(key);
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let (menus, tools) = bars(window.width(), &buttons);
    // GM camera: world origin at the window center, y up.
    let to_world = |x: f32, y: f32| Vec2::new(x - window.width() / 2.0, window.height() / 2.0 - y);
    let rect = |commands: &mut Commands, r: Rect, color: Color, z: f32| {
        let at = to_world(r.x + r.w / 2.0, r.y + r.h / 2.0);
        commands.spawn((
            BarPart,
            Sprite::from_color(color, Vec2::new(r.w, r.h)),
            Transform::from_xyz(at.x, at.y, z),
        ));
    };
    let text = |commands: &mut Commands,
                s: &str,
                x: f32,
                y: f32,
                size: f32,
                color: Color,
                anchor: Anchor| {
        let at = to_world(x, y);
        commands.spawn((
            BarPart,
            Text2d::new(s.to_owned()),
            ui_font(size),
            TextColor(color),
            anchor,
            Transform::from_xyz(at.x, at.y, Z_BAR + 0.3),
        ));
    };
    rect(
        &mut commands,
        Rect {
            x: 0.0,
            y: context_y,
            w: window.width(),
            h: CONTEXT_HEIGHT,
        },
        MENU_BACK,
        Z_BAR,
    );
    let mut next = GM_MARGIN;
    for (i, b) in controls.iter().enumerate() {
        let r = b.rect;
        let hovered = bar.hover == Some(Hover::Wall(i, b.action));
        if i > 0 && r.x - (controls[i - 1].rect.x + controls[i - 1].rect.w) > 7. {
            rect(
                &mut commands,
                Rect {
                    x: r.x - 8.,
                    y: r.y + 4.,
                    w: 1.,
                    h: r.h - 8.,
                },
                EDGE,
                Z_BAR + 0.1,
            );
        }
        if hovered || b.selected {
            rect(
                &mut commands,
                r,
                if b.selected { BUTTON_ON } else { BUTTON_HOVER },
                Z_BAR + 0.1,
            );
        }
        let x = r.x + r.w / 2.;
        let y = r.y + r.h / 2.;
        let ink = if b.selected {
            ICON_INK
        } else if hovered {
            LIT
        } else {
            LABEL
        };
        if let Some(symbol) = b.symbol {
            text(&mut commands, symbol, x, y, 15., ink, Anchor::CENTER);
        } else if let Some((_, image)) = icons
            .as_ref()
            .and_then(|icons| icons.1.iter().find(|(a, _)| *a == b.action))
        {
            let at = to_world(x, y);
            if b.action == WallControl::RemoveDividers && b.selected {
                text(&mut commands, "✓", x, y, 13., ICON_LIT, Anchor::CENTER);
            }
            commands.spawn((
                BarPart,
                Sprite {
                    image: image.clone(),
                    color: ink,
                    custom_size: Some(Vec2::splat(r.w.min(22.))),
                    ..default()
                },
                Transform::from_xyz(at.x, at.y, Z_BAR + 0.2),
            ));
        }
        next = r.x + r.w + 16.0;
    }
    let hint = if table.session.tools.tool() == table_core::tools::ToolKind::Doors {
        if table.session.tools.restore_opening {
            crate::tr!(
                "Выберите проём для восстановления стены",
                "Choose an opening to restore the wall"
            )
        } else {
            crate::tr!(
                "Золотой — проём · серый — стена · зелёный — проход",
                "Gold — opening · grey — wall · green — passage"
            )
        }
    } else if !table.session.building_walls() {
        table.session.tools.mode().hint()
    } else if table.session.tools.mode() == table_core::tools::Mode::WallFreehand {
        crate::tr!(
            "Зажмите ЛКМ и ведите мышью  ·  Esc — отмена",
            "Hold and drag to draw  ·  Esc to cancel"
        )
    } else if table.session.tools.mode() == table_core::tools::Mode::WallCorridor {
        crate::tr!(
            "Щелчок — точка · Esc — закончить",
            "Click for next point · Esc to finish"
        )
    } else if table.session.tools.mode() == table_core::tools::Mode::WallLine {
        crate::tr!(
            "Щелчок — точка  ·  Esc — закончить",
            "Click for next point  ·  Esc to finish"
        )
    } else if table.session.drawing_points() {
        crate::tr!(
            "Замкните на первой точке · ПКМ — назад · Esc — отмена",
            "Close on first vertex · Right-click to undo · Esc to cancel"
        )
    } else if table.session.wall_shape() == table_core::construction::WallShape::Polygon {
        crate::tr!(
            "От центра к вершине · Esc — отмена",
            "Center to vertex · Esc to cancel"
        )
    } else if table.session.wall_shape() == table_core::construction::WallShape::Circle
        && !table.session.drawing_circle()
    {
        crate::tr!(
            "От центра к краю · Esc — отмена",
            "Center to rim · Esc to cancel"
        )
    } else if table.session.drawing_circle() {
        crate::tr!(
            "От центра к краю  ·  Shift — сдвиг  ·  Тяните за + для переноса  ·  Esc — отмена",
            "Drag from center  ·  Shift to reposition  ·  Drag + to move  ·  Esc to cancel"
        )
    } else {
        crate::tr!(
            "От угла к углу  ·  Esc — отмена",
            "Drag between corners  ·  Esc to cancel"
        )
    };
    if next + label_width(hint, 13.0) < window.width() {
        text(
            &mut commands,
            hint,
            next,
            context_y + 16.0,
            13.0,
            KEY,
            Anchor::CENTER_LEFT,
        );
    }
    let menu_strip = Rect {
        x: 0.0,
        y: 0.0,
        w: window.width(),
        h: menus.height() + 2.0 * ROW_GAP,
    };
    rect(&mut commands, menu_strip, MENU_BACK, Z_BAR);
    rect(
        &mut commands,
        Rect {
            x: 0.0,
            y: menu_strip.h,
            w: window.width(),
            h: tools.height() + ROW_GAP + 2.0,
        },
        BAR_BACK,
        Z_BAR,
    );
    rect(
        &mut commands,
        Rect {
            x: 0.0,
            y: menu_strip.h - 1.0,
            w: window.width(),
            h: 1.0,
        },
        EDGE,
        Z_BAR + 0.05,
    );
    let way_back = back_button(&info);
    let back = if bar.hover == Some(Hover::Back) {
        BUTTON_HOVER
    } else {
        BUTTON
    };
    let r = menus.rect(0);
    rect(&mut commands, r, back, Z_BAR + 0.1);
    text(
        &mut commands,
        &way_back.label,
        r.x + r.w / 2.0,
        r.y + r.h / 2.0,
        FONT,
        LABEL,
        Anchor::CENTER,
    );
    let titles = menu_titles();
    for (i, title) in titles.iter().enumerate() {
        let r = menus.rect(i + 1);
        if bar.hover == Some(Hover::Title(i)) {
            rect(&mut commands, r, BUTTON_HOVER, Z_BAR + 0.1);
        }
        text(
            &mut commands,
            title,
            r.x + r.w / 2.0,
            r.y + r.h / 2.0,
            FONT,
            LABEL,
            Anchor::CENTER,
        );
    }
    // The scene and its size at the menu bar's right end, if there is room.
    let last = menus.rect(titles.len());
    if last.x + last.w + label_width(&line, 13.0) + 2.0 * GM_MARGIN < window.width()
        && menus.height() <= last.h + 0.5
    {
        text(
            &mut commands,
            &line,
            window.width() - GM_MARGIN,
            last.y + last.h / 2.0,
            13.0,
            KEY,
            Anchor::CENTER_RIGHT,
        );
    }
    let icon = |commands: &mut Commands, icon: Icon, x: f32, y: f32, side: f32, color: Color| {
        if let Some(image) = icons.as_ref().and_then(|i| i.0.get(&icon)) {
            commands.spawn((
                BarPart,
                Sprite {
                    image: image.clone(),
                    color,
                    custom_size: Some(Vec2::splat(side)),
                    ..default()
                },
                Transform::from_xyz(x, y, Z_BAR + 0.2),
            ));
        }
    };
    for (command, r) in table_core::layout::floor_buttons(window.height()) {
        let color = if command == Command::CycleFloorContours
            && (table.session.show_lower_floor || table.session.show_upper_floor)
        {
            BUTTON_ON
        } else if bar.hover == Some(Hover::Floor(command)) {
            BUTTON_HOVER
        } else {
            BUTTON
        };
        rect(&mut commands, r, color, Z_BAR + 0.1);
        let at = to_world(r.x + r.w / 2.0, r.y + r.h / 2.0);
        let picture = match command {
            Command::CycleFloor => Icon::Stack,
            Command::CycleFloorContours => Icon::Room,
            _ => Icon::Eye,
        };
        icon(&mut commands, picture, at.x, at.y, EYE_ICON_PX, ICON_INK);
    }
    let (_, eye) = table_core::layout::floor_buttons(window.height())[2];
    text(
        &mut commands,
        &floor_line,
        eye.x + eye.w + 10.0,
        eye.y + eye.h / 2.0,
        14.0,
        LABEL,
        Anchor::CENTER_LEFT,
    );
    for (i, button) in buttons.iter().enumerate() {
        let r = tools.rect(i);
        let hovered = bar.hover == Some(Hover::Button(i));
        let at = to_world(r.x + r.w / 2.0, r.y + r.h / 2.0);
        if let Face::Caption(name) = button.face {
            // Written upwards along the group's left edge.
            commands.spawn((
                BarPart,
                Text2d::new(name),
                ui_font(9.0),
                TextColor(KEY),
                Anchor::CENTER,
                Transform::from_xyz(at.x, at.y, Z_BAR + 0.3)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
            ));
            continue;
        }
        let back = if button.active {
            BUTTON_ON
        } else if hovered {
            BUTTON_HOVER
        } else {
            BUTTON
        };
        if button.active {
            let frame = Rect {
                x: r.x - 1.0,
                y: r.y - 1.0,
                w: r.w + 2.0,
                h: r.h + 2.0,
            };
            rect(&mut commands, frame, LIT, Z_BAR + 0.08);
        }
        rect(&mut commands, r, back, Z_BAR + 0.1);
        let ink = if button.active { ICON_LIT } else { ICON_INK };
        match &button.face {
            Face::Caption(_) => {}
            Face::Icon(i) => icon(&mut commands, *i, at.x, at.y, ICON_PX, ink),
            Face::Slider(size) => {
                // A groove with a knob, and the size in cells at the right.
                let groove = Rect {
                    x: r.x + SLIDER_LEFT,
                    y: r.y + r.h / 2.0 - 2.0,
                    w: r.w - SLIDER_LEFT - SLIDER_RIGHT,
                    h: 4.0,
                };
                rect(&mut commands, groove, EDGE, Z_BAR + 0.15);
                let filled = Rect {
                    w: groove.w * slider_part(*size),
                    ..groove
                };
                rect(&mut commands, filled, LIT, Z_BAR + 0.16);
                let knob = Rect {
                    x: groove.x + filled.w - 4.0,
                    y: r.y + r.h / 2.0 - 9.0,
                    w: 8.0,
                    h: 18.0,
                };
                rect(&mut commands, knob, ICON_LIT, Z_BAR + 0.18);
                text(
                    &mut commands,
                    &size.to_string(),
                    r.x + r.w - SLIDER_RIGHT / 2.0,
                    r.y + r.h / 2.0,
                    12.0,
                    LABEL,
                    Anchor::CENTER,
                );
            }
            Face::Text(t) => {
                let color = if button.active && !button.right {
                    MODE_ON_TEXT
                } else if button.right {
                    LIT
                } else {
                    LABEL
                };
                if button.active && !button.right {
                    rect(&mut commands, r, LIT, Z_BAR + 0.12);
                }
                text(
                    &mut commands,
                    t,
                    r.x + r.w / 2.0,
                    r.y + r.h / 2.0,
                    14.0,
                    color,
                    Anchor::CENTER,
                );
            }
        }
        if !button.key.is_empty() {
            let corner = to_world(r.x + r.w - 2.0, r.y + r.h);
            commands.spawn((
                BarPart,
                Text2d::new(button.key),
                ui_font(9.0),
                TextColor(KEY),
                Anchor::BOTTOM_RIGHT,
                Transform::from_xyz(corner.x, corner.y, Z_BAR + 0.3),
            ));
        }
    }
    // The hint of the button under the mouse, just below it.
    let hinted = match bar.hover {
        Some(Hover::Wall(i, action)) => controls
            .get(i)
            .filter(|b| b.action == action)
            .map(|b| (b.label, b.rect)),
        Some(Hover::Button(i)) => buttons
            .get(i)
            .filter(|b| !b.hint.is_empty())
            .map(|b| (b.hint.as_str(), tools.rect(i))),
        Some(Hover::Floor(command)) => table_core::layout::floor_buttons(window.height())
            .into_iter()
            .find(|(c, _)| *c == command)
            .map(|(_, r)| {
                (
                    if command == Command::CycleFloor {
                        crate::tr!(
                            "Выбор этажа · ПКМ: управление",
                            "Floor selection · right click: manage"
                        )
                    } else if command == Command::CycleFloorContours {
                        contour_hint
                    } else {
                        crate::tr!("Показать этаж на столе", "Show floor on table")
                    },
                    r,
                )
            }),
        Some(Hover::Back) => Some((way_back.hint.as_str(), menus.rect(0))),
        _ => None,
    };
    if let Some((hint, r)) = hinted {
        let width = label_width(hint, 13.0);
        let left = r.x.min(window.width() - width - GM_MARGIN).max(0.0);
        let top = if matches!(bar.hover, Some(Hover::Floor(_))) {
            r.y - 28.0
        } else {
            r.y + r.h + 4.0
        };
        rect(
            &mut commands,
            Rect {
                x: left,
                y: top,
                w: width,
                h: 24.0,
            },
            HINT_BACK,
            Z_BAR + 1.0,
        );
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
