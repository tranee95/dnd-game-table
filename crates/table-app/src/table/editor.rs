//! Drawing the scene with the left mouse button on the GM map: the brush paints while the
//! button is held (walls and doors one cell at a time), a rectangle or a room goes from where
//! the button went down to where it came up, a line joins points clicked one after another,
//! the fill paints the clicked region at once. The pointer shows each stroke before it lands.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use table_core::edit::{
    Tool, brush_radius, drag_cells, fill_cells, paint_look, paint_room, stroke_cells,
};

use super::gm_menu::GmMenu;
use super::{Table, gm_map_view};

/// Draws with the chosen tool and material while the editor is on.
pub(super) fn draw_scene(
    mouse: Res<ButtonInput<MouseButton>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    menu: Res<GmMenu>,
    mut table: ResMut<Table>,
) {
    if !mouse.pressed(MouseButton::Left) && table.brush_last.is_some() {
        table.bypass_change_detection().brush_last = None;
    }
    if !table.editing || table.placing.is_some() || menu.blocks_mouse() {
        return;
    }
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let grid = table.scene.grid();
    let cell = window
        .cursor_position()
        .and_then(|c| gm_map_view(window).cell_at(c.x, c.y, grid));
    let (tool, what, look) = (table.tool, table.paint, table.look);
    match tool {
        Tool::Brush => {
            if let (true, Some(cell)) = (mouse.pressed(MouseButton::Left), cell) {
                let radius = brush_radius(what, table.brush);
                let cells = drag_cells(grid, table.brush_last, cell, radius);
                // Only mark the table changed when a cell really changed, so light is not
                // recomputed on every frame while the button is held.
                let quiet = table.bypass_change_detection();
                quiet.brush_last = Some(cell);
                if paint_look(&mut quiet.scene, &cells, what, look) > 0 {
                    table.set_changed();
                }
            }
        }
        Tool::Fill => {
            if let (true, Some(cell)) = (mouse.just_pressed(MouseButton::Left), cell) {
                let cells = fill_cells(&table.scene, cell);
                paint_look(&mut table.scene, &cells, what, look);
            }
        }
        Tool::Line => {
            if let (true, Some(cell)) = (mouse.just_pressed(MouseButton::Left), cell) {
                if let Some(start) = table.stroke_start {
                    let cells = stroke_cells(grid, Tool::Line, what, start, cell);
                    paint_look(&mut table.scene, &cells, what, look);
                }
                table.stroke_start = Some(cell);
            }
        }
        Tool::Rect | Tool::Room => {
            if mouse.just_pressed(MouseButton::Left) {
                table.stroke_start = cell;
            }
            if mouse.just_released(MouseButton::Left)
                && let Some(start) = table.stroke_start.take()
            {
                let end = cell.unwrap_or(start);
                if tool == Tool::Room {
                    paint_room(&mut table.scene, start, end);
                } else {
                    let cells = stroke_cells(grid, tool, what, start, end);
                    paint_look(&mut table.scene, &cells, what, look);
                }
            }
        }
    }
}
