//! Drawing the scene with the left mouse button on the GM map: the brush paints while the
//! button is held (walls and doors one cell at a time), a rectangle or a room goes from where
//! the button went down to where it came up, a line joins points clicked one after another,
//! the fill paints the clicked region at once. The pointer shows each stroke before it lands.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use table_core::edit::{
    Paint, Tool, brush_radius, drag_cells, paint_material, paint_room_materials, place_door,
    place_gate, place_window, remove_walls, room_cells, stroke_cells,
};
use table_core::grid::CellPos;
use table_core::menu::Command;
use table_core::tools::ModeAction;

use table_core::placement::refuse_walls;

use super::gm_menu::GmMenu;
use super::{GmView, Table, gm_map_view};
use crate::textures::Pack;

/// Draws with the chosen tool and material while the editor is on.
pub(super) fn draw_scene(
    gm_view: Res<GmView>,
    mouse: Res<ButtonInput<MouseButton>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    menu: Res<GmMenu>,
    pack: Option<Res<Pack>>,
    time: Res<Time>,
    mut table: ResMut<Table>,
) {
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let grid = table.session.scene.grid();
    let view = gm_map_view(window, &gm_view);
    let cursor = window.cursor_position();
    let cell = cursor.and_then(|c| view.cell_at(c.x, c.y, grid));
    let held = mouse.pressed(MouseButton::Left);
    // A brush stroke that leaves the map starts afresh when it comes back, so no stray line
    // joins where it left and where it came in.
    if (!held || cell.is_none()) && table.session.brush_last.is_some() {
        table.bypass_change_detection().session.brush_last = None;
    }
    // A rectangle whose release went to a menu is dropped, not left hanging.
    if !held
        && !mouse.just_released(MouseButton::Left)
        && matches!(table.session.tool, Tool::Rect | Tool::Room)
        && table.session.stroke_start.is_some()
    {
        table.session.stroke_start = None;
    }
    if !table.session.editing || table.session.placing.is_some() || menu.blocks_mouse() {
        return;
    }
    if mouse.just_pressed(MouseButton::Left)
        && let Some(cell) = cell
    {
        info!(mode = ?table.session.tools.mode(), ?cell, "Map stroke started");
    }
    // Walls never go through props that stand on the floor: a stroke is checked against
    // the scene as it was, and the cells it could not take flash red.
    let checks_wall = matches!(
        table.session.tools.mode().spec().action,
        ModeAction::Wall(_) | ModeAction::Door { .. } | ModeAction::Gate | ModeAction::Window
    );
    let before = (checks_wall
        && pack.is_some()
        && (held || mouse.just_released(MouseButton::Left))
        && !table.session.scene.objects().is_empty())
    .then(|| table.session.scene.clone());
    'draw: {
        if draw_by_mode(
            &mut table,
            cell,
            mouse.just_pressed(MouseButton::Left),
            held,
        ) {
            break 'draw;
        }
        draw_with_tool(&mut table, &mouse, cell, cursor, &view);
    }
    if let (Some(before), Some(pack)) = (before, pack.as_deref()) {
        let refused = refuse_walls(
            &before,
            &mut table.bypass_change_detection().session.scene,
            &pack.def.props,
        );
        if !refused.is_empty() {
            let now = time.elapsed_secs_f64();
            let flash = &mut table.session.refused;
            if now - flash.1 > REFUSED_FLASH {
                flash.0.clear();
            }
            flash.0.extend(refused);
            flash.1 = now;
        }
    }
}

/// How long cells that refused a wall stay red, in seconds.
pub(super) const REFUSED_FLASH: f64 = 1.5;

/// The old drawing tools: brush, fill, line, rectangle and room.
fn draw_with_tool(
    table: &mut ResMut<Table>,
    mouse: &ButtonInput<MouseButton>,
    cell: Option<CellPos>,
    cursor: Option<Vec2>,
    view: &table_core::viewport::GmMapView,
) {
    let grid = table.session.scene.grid();
    let held = mouse.pressed(MouseButton::Left);
    let (tool, what, look) = (table.session.tool, table.session.paint, table.session.look);
    let theme = table.session.stroke_theme();
    match tool {
        Tool::Brush => {
            if let (true, Some(cell)) = (held, cell) {
                let radius = brush_radius(what, table.session.brush);
                // A door goes where the mouse is; a dragged line of doors is not a door.
                let from = table.session.brush_last.filter(|_| what != Paint::Door);
                let cells = drag_cells(grid, from, cell, radius);
                // Only mark the table changed when a cell really changed, so light is not
                // recomputed on every frame while the button is held.
                let quiet = table.bypass_change_detection();
                quiet.session.brush_last = Some(cell);
                if paint_material(&mut quiet.session.scene, &cells, what, theme, look) > 0 {
                    table.set_changed();
                }
            }
        }
        Tool::Fill => {
            if let (true, Some(cell)) = (mouse.just_pressed(MouseButton::Left), cell) {
                let cells = room_cells(&table.session.scene, cell, false);
                paint_material(&mut table.session.scene, &cells, what, theme, look);
            }
        }
        Tool::Line => {
            if let (true, Some(cell)) = (mouse.just_pressed(MouseButton::Left), cell) {
                // The first point is painted too, so a single click leaves a mark.
                let start = table.session.stroke_start.unwrap_or(cell);
                let cells = stroke_cells(grid, Tool::Line, what, start, cell);
                paint_material(&mut table.session.scene, &cells, what, theme, look);
                table.session.stroke_start = Some(cell);
            }
        }
        Tool::Rect | Tool::Room => {
            if mouse.just_pressed(MouseButton::Left) {
                table.session.stroke_start = cell;
            }
            if mouse.just_released(MouseButton::Left)
                && let Some(start) = table.session.stroke_start.take()
            {
                // Released past the edge: the stroke ends on the nearest cell of the map.
                let end = cursor
                    .and_then(|c| view.cell_at_clamped(c.x, c.y, grid))
                    .unwrap_or(start);
                if tool == Tool::Room {
                    let floor = if table.session.terrain == Paint::Floor {
                        (table.session.terrain_theme, table.session.terrain_look)
                    } else {
                        (None, 0)
                    };
                    paint_room_materials(
                        &mut table.session.scene,
                        start,
                        end,
                        (theme, look),
                        floor,
                    );
                } else {
                    let cells = stroke_cells(grid, tool, what, start, end);
                    paint_material(&mut table.session.scene, &cells, what, theme, look);
                }
            }
        }
    }
}

/// The modes the old drawing code does not know: doors into walls, taking walls away,
/// painting light, taking a spell off. True when the mode was one of them.
fn draw_by_mode(
    table: &mut ResMut<Table>,
    cell: Option<CellPos>,
    pressed: bool,
    held: bool,
) -> bool {
    let action = table.session.tools.mode().spec().action;
    let grid = table.session.scene.grid();
    match (action, cell) {
        (ModeAction::Door { secret }, Some(cell)) if pressed => {
            // Anything but a wall is left alone: a door only goes into a wall.
            place_door(&mut table.session.scene, cell, secret);
            return true;
        }
        (ModeAction::Gate | ModeAction::Window, Some(cell)) if pressed => {
            let place = if action == ModeAction::Gate {
                place_gate
            } else {
                place_window
            };
            place(&mut table.session.scene, cell);
            return true;
        }
        (ModeAction::RemoveSpell, Some(cell)) if pressed => {
            super::apply(table, None, Command::RemoveSpellAt(cell));
            return true;
        }
        (ModeAction::RemoveWalls | ModeAction::LightZone(_), Some(cell)) if held => {
            let from = table.session.brush_last;
            let cells = drag_cells(grid, from, cell, table.session.brush);
            let quiet = table.bypass_change_detection();
            quiet.session.brush_last = Some(cell);
            let changed = match action {
                ModeAction::LightZone(level) => cells
                    .iter()
                    .filter(|&&c| quiet.session.scene.set_light_zone(c, Some(level)))
                    .count(),
                _ => remove_walls(&mut quiet.session.scene, &cells),
            };
            if changed > 0 {
                table.set_changed();
            }
            return true;
        }
        (
            ModeAction::Door { .. }
            | ModeAction::Gate
            | ModeAction::Window
            | ModeAction::RemoveSpell
            | ModeAction::RemoveWalls
            | ModeAction::LightZone(_),
            _,
        ) => return true,
        _ => {}
    }
    false
}
