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
use table_core::game_tools::{GameAction, compact_casts, compact_fog};
use table_core::menu::Command;
use table_core::ribbon::rows::{
    CONTEXT_HEIGHT, FONT, GM_MARGIN, ROW_GAP, action_end, wall_buttons,
};
pub(super) use table_core::ribbon::rows::{bars, bars_bottom};
use table_core::ribbon::{Face, ICON_PACK, Icon, icon_file, ribbon, slider_part, slider_size};
use table_core::toolbar::{Rect, back_button, label_width, menu_bar, menu_titles, scene_line};
use table_core::tools::ToolKind;

use super::gm_menu::{GmMenu, menu_info, with_view};
use super::{GmView, Table, apply, ui_font};
use crate::textures::{Pack, find_dir};

const Z_BAR: f32 = 15.0;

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
const ICON_PX: f32 = 20.0;
const EYE_ICON_PX: f32 = 18.0;
/// Icons are rendered this many pixels across, then shrunk smoothly.
const ICON_RENDER: u32 = 64;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hover {
    Undo,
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
    pub(super) HashMap<Icon, Handle<Image>>,
    pub(super) Vec<(WallControl, Handle<Image>)>,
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
        wall_buttons(&table.session, window.width(), action_end(&buttons, &tools))
            .iter()
            .enumerate()
            .find(|(_, b)| b.rect.contains(cursor.x, cursor.y))
            .map(|(i, b)| Hover::Wall(i, b.action))
    });
    let hover = hover.or_else(|| {
        table_core::layout::floor_command_at(window.width(), window.height(), cursor.x, cursor.y)
            .map(Hover::Floor)
    });
    let hover = hover.or_else(|| {
        table_core::layout::undo_button(window.width(), window.height())
            .contains(cursor.x, cursor.y)
            .then_some(Hover::Undo)
    });
    if hover != bar.hover {
        bar.hover = hover;
    }
    // The open menu or a click it just took owns this press.
    if !mouse.just_pressed(MouseButton::Left) || menu.blocks_mouse() {
        return;
    }
    match hover {
        Some(Hover::Undo) => {
            if table.session.can_undo() {
                apply(&mut table, pack.as_deref(), Command::Undo);
            }
            menu.swallow_click();
        }
        Some(Hover::Wall(_, action)) => {
            apply(&mut table, pack.as_deref(), Command::Construction(action));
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
        Some(Hover::Title(3)) => menu.start_search(
            table_core::search::Scope::Floor,
            &table,
            pack.as_deref(),
            window,
        ),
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
                    let action = table.session.tools.ribbon_action(command);
                    let compact = super::editor_layout(window).side.is_none();
                    let list = compact && matches!(action, Command::Game(GameAction::List(_)));
                    if !list {
                        apply(&mut table, pack.as_deref(), action);
                    }
                    if compact {
                        let popup = match command {
                            Command::SetMode(table_core::tools::Mode::SpellCast)
                            | Command::SetToolKind(ToolKind::Spells) => {
                                Some(table_core::toolbar::spell_picker(&menu_info(
                                    &table,
                                    pack.as_deref(),
                                )))
                            }
                            Command::SetToolKind(ToolKind::Fog) => {
                                Some(compact_fog(&table.session.scene))
                            }
                            _ if list => Some(compact_casts(&table.session)),
                            _ => None,
                        };
                        if let Some(entries) = popup {
                            let r = tools.rect(i);
                            menu.open_at(entries, r.x, r.y + r.h, window);
                        }
                    }
                }
            }
            menu.swallow_click();
        }
        // A press on the bar between buttons must not reach the map below it.
        None if cursor.y < bars_bottom(window.width())
            && !table_core::layout::palette_search(window.width())
                .is_some_and(|r| r.contains(cursor.x, cursor.y)) =>
        {
            menu.swallow_click();
        }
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
    let scene = &table.session.scene;
    let same = scene.active_floor() == table.session.table_floor();
    let right = if table.session.in_campaign {
        super::campaign_panel::layout(window.width(), window.height(), true, false)
            .audio
            .x
    } else {
        window.width()
    };
    let (_, eye) = table_core::layout::floor_buttons(window.width(), window.height())[2];
    let floor_name = |index| scene.floors().nth(index).map_or("", |f| f.name.as_str());
    let gm = floor_name(scene.active_floor());
    let shown = floor_name(table.session.table_floor());
    let full_floors = if same {
        gm.to_owned()
    } else {
        crate::tr_format!("Мастер: {gm}\nСтол: {shown}", "GM: {gm}\nTable: {shown}")
    };
    let title = super::library_draw::fitted_label(gm, 118., 13.);
    let floor_button = crate::tr_format!("Этаж · {title} ▴", "Floor · {title} ▴");
    let available = right - eye.x - eye.w - 16.;
    let can_undo = table.session.can_undo();
    let viewport = table.session.viewport;
    let frame = viewport.shown(scene.grid());
    let angle = u16::from(viewport.turn()) * 90;
    let ambient = match scene.ambient {
        table_core::light::LightLevel::Bright => crate::tr!("День", "Day"),
        table_core::light::LightLevel::Dim => crate::tr!("Сумерки", "Dusk"),
        table_core::light::LightLevel::Dark => crate::tr!("Тьма", "Dark"),
    };
    let stats = if available > if same { 215. } else { 360. } {
        crate::tr_format!(
            "Свет · {ambient}      Кадр {} × {}    {angle}°",
            "Light · {ambient}      Frame {} × {}    {angle}°",
            frame.cols,
            frame.rows
        )
    } else if available > if same { 126. } else { 244. } {
        format!("{ambient}   {}×{}  {angle}°", frame.cols, frame.rows)
    } else {
        String::new()
    };
    let room = available - label_width(&stats, 13.);

    let prefix = if info.curtain {
        crate::tr!("Под шторкой", "Covered")
    } else {
        crate::tr!("На столе", "On table")
    };
    let floor_line = if eye.w < 40. {
        if same {
            super::library_draw::fitted_label(gm, room, 13.)
        } else {
            let half = (room - 42.) / 2.;
            let first = super::library_draw::fitted_label(gm, half, 13.);
            let second = super::library_draw::fitted_label(shown, half, 13.);
            crate::tr_format!("М: {first}  И: {second}", "G: {first}  P: {second}")
        }
    } else if same {
        String::new()
    } else {
        let name = super::library_draw::fitted_label(shown, room - label_width(prefix, 13.), 13.);
        format!("{prefix} · {name}")
    };
    let contour_hint = match (
        table.session.show_lower_floor,
        table.session.show_upper_floor,
    ) {
        (false, false) => crate::tr!("Контуры стен: выключены", "Wall outlines: off"),
        (true, false) => crate::tr!("Контуры стен: этаж ниже", "Wall outlines: floor below"),
        (false, true) => crate::tr!("Контуры стен: этаж выше", "Wall outlines: floor above"),
        (true, true) => crate::tr!("Контуры стен: оба этажа", "Wall outlines: both floors"),
    };
    let hint = if table.session.tools.mode() == table_core::tools::Mode::PropPlace {
        info.prop_name.as_deref().unwrap_or_default()
    } else if table.session.tools.tool() == table_core::tools::ToolKind::Doors {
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
    // Everything drawn goes into the key: the buttons, the swatches' textures, the hover.
    let context_y = bars_bottom(window.width()) - CONTEXT_HEIGHT;
    let (menus, tools) = bars(window.width(), &buttons);
    let start = action_end(&buttons, &tools);
    let controls = wall_buttons(&table.session, window.width(), start);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let key = (
        window.width() as u32,
        window.height() as u32,
        format!(
            "{buttons:?}{controls:?}{:?}{}{:?}{line}{floor_line}{full_floors}{stats}{can_undo}{same}{contour_hint}{hint}",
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
    let mut next = start + 6.;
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
    if next + label_width(hint, 13.0) < window.width()
        && !(info.tools.railing() && super::editor_layout(window).side.is_some())
    {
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
            h: context_y - menu_strip.h,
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
    let mut right_edge = window.width();
    if let Some(search) = table_core::layout::palette_search(window.width()) {
        right_edge = search.x;
        rect(&mut commands, search, BUTTON, Z_BAR + 0.1);
        text(
            &mut commands,
            crate::tr!("Поиск    Ctrl+F", "Search    Ctrl+F"),
            search.x + 12.,
            search.y + search.h / 2.,
            13.,
            LABEL,
            Anchor::CENTER_LEFT,
        );
    }
    if last.x + last.w + label_width(&line, 13.0) + 2.0 * GM_MARGIN < right_edge
        && menus.height() <= last.h + 0.5
    {
        text(
            &mut commands,
            &line,
            right_edge - GM_MARGIN,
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
    for (command, r) in table_core::layout::floor_buttons(window.width(), window.height()) {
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
        let at = to_world(r.x + 15., r.y + r.h / 2.0);
        let label = match command {
            Command::CycleFloor => floor_button.as_str(),
            Command::CycleFloorContours => crate::tr!("Контуры", "Outlines"),
            _ if same => prefix,
            _ if info.curtain => crate::tr!("Выбрать", "Choose"),
            _ => crate::tr!("Показать", "Show floor"),
        };
        if r.w > 40. {
            text(
                &mut commands,
                label,
                r.x + 30.,
                r.y + r.h / 2.,
                13.,
                LABEL,
                Anchor::CENTER_LEFT,
            );
        }
        let picture = match command {
            Command::CycleFloor => Icon::Stack,
            Command::CycleFloorContours => Icon::Room,
            _ => Icon::Eye,
        };
        icon(&mut commands, picture, at.x, at.y, EYE_ICON_PX, ICON_INK);
    }
    if !stats.is_empty() {
        text(
            &mut commands,
            &stats,
            right - 10.,
            eye.y + eye.h / 2.,
            13.,
            LABEL,
            Anchor::CENTER_RIGHT,
        );
    }
    let undo = table_core::layout::undo_button(window.width(), window.height());
    rect(
        &mut commands,
        undo,
        if can_undo && bar.hover == Some(Hover::Undo) {
            BUTTON_HOVER
        } else {
            BUTTON
        },
        Z_BAR + 0.1,
    );
    text(
        &mut commands,
        crate::tr!("Отмена Ctrl+Z", "Undo Ctrl+Z"),
        undo.x + undo.w / 2.,
        undo.y + undo.h / 2.,
        12.,
        if can_undo { LABEL } else { KEY },
        Anchor::CENTER,
    );
    if !floor_line.is_empty() && room > 60. {
        text(
            &mut commands,
            &floor_line,
            eye.x + eye.w + 10.0,
            eye.y + eye.h / 2.0,
            13.0,
            LABEL,
            Anchor::CENTER_LEFT,
        );
    }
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
        let tab = button.row() == table_core::ribbon::RibbonRow::Sections
            || (button.group && button.row() == table_core::ribbon::RibbonRow::Actions);
        let back = if tab && !hovered {
            BAR_BACK
        } else if button.active {
            BUTTON_ON
        } else if hovered {
            BUTTON_HOVER
        } else {
            BUTTON
        };
        if button.active && tab {
            rect(
                &mut commands,
                Rect {
                    y: r.y + r.h,
                    h: 2.,
                    ..r
                },
                LIT,
                Z_BAR + 0.12,
            );
        } else if button.active {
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
            Face::Icon(i) => {
                if let Some(label) = button.label().filter(|_| r.w > 31.) {
                    let show = button.show_icon(r.w);
                    if show {
                        icon(&mut commands, *i, at.x - r.w / 2. + 15., at.y, 18., ink);
                    }
                    text(
                        &mut commands,
                        label,
                        r.x + r.w / 2. + if show { 10. } else { 0. },
                        r.y + r.h / 2.,
                        13.,
                        ink,
                        Anchor::CENTER,
                    );
                } else {
                    icon(&mut commands, *i, at.x, at.y, ICON_PX, ink);
                }
            }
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
                let t = match button.command {
                    Some(Command::ToggleCurtain) if r.w <= 68. => crate::tr!("Шторка", "Curtain"),
                    Some(Command::ToggleTableFrame) if r.w <= 68. => crate::tr!("Рамка", "Frame"),
                    _ => t.as_str(),
                };
                let color = if button.active && !button.right {
                    MODE_ON_TEXT
                } else if button.active {
                    ICON_LIT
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
                    if r.w <= 112. { 12. } else { 14. },
                    color,
                    Anchor::CENTER,
                );
            }
        }
        if !button.key.is_empty() && !tab && r.w >= 60. && button.label().is_none() {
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
        Some(Hover::Floor(command)) => {
            table_core::layout::floor_buttons(window.width(), window.height())
                .into_iter()
                .find(|(c, _)| *c == command)
                .map(|(_, r)| {
                    (
                        if command == Command::CycleFloorContours {
                            contour_hint
                        } else {
                            full_floors.as_str()
                        },
                        r,
                    )
                })
        }
        Some(Hover::Undo) => Some((
            crate::tr!("Отменить изменение · Ctrl+Z", "Undo edit · Ctrl+Z"),
            undo,
        )),
        Some(Hover::Back) => Some((way_back.hint.as_str(), menus.rect(0))),
        _ => None,
    };
    if let Some((hint, r)) = hinted {
        let max_width = window.width() - 2. * GM_MARGIN;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let limit = ((max_width - 20.) / 13.).max(1.) as usize;
        let mut lines = Vec::new();
        for line in hint.lines() {
            if label_width(line, 13.) <= max_width && !matches!(bar.hover, Some(Hover::Floor(_))) {
                lines.push(line.to_owned());
            } else {
                let chars: Vec<_> = line.chars().collect();
                lines.extend(
                    chars
                        .chunks(limit)
                        .map(|chunk| chunk.iter().collect::<String>()),
                );
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let height = 24. + 18. * lines.len().saturating_sub(1) as f32;
        let width = lines
            .iter()
            .map(|l| label_width(l, 13.))
            .fold(0., f32::max)
            .min(max_width);
        let hint = lines.join("\n");
        let left = r.x.min(window.width() - width - GM_MARGIN).max(0.0);
        let top = if matches!(bar.hover, Some(Hover::Floor(_))) {
            r.y - height - 4.
        } else {
            r.y + r.h + 4.0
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
            Z_BAR + 1.0,
        );
        let at = to_world(left + 10.0, top + height / 2.);
        commands.spawn((
            BarPart,
            Text2d::new(hint),
            ui_font(13.0),
            TextColor(LABEL),
            Anchor::CENTER_LEFT,
            Transform::from_xyz(at.x, at.y, Z_BAR + 1.1),
        ));
    }
}
