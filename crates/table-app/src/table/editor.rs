//! Drawing the scene with the left mouse button on the GM map: the brush paints while the
//! button is held, a rectangle or a room goes from where the button went down to where it
//! came up, the fill paints the clicked region at once.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use table_core::edit::{Paint, Tool, brush_cells, fill_cells, paint_look, paint_room, rect_cells};

use super::gm_menu::GmMenu;
use super::{Table, gm_map_view};

const STROKE_COLOR: Color = Color::srgba(0.95, 0.75, 0.35, 0.35);

/// The rectangle being drawn, shown over the GM map.
#[derive(Component)]
pub(super) struct StrokePreview;

/// Draws with the chosen tool and material while the editor is on.
pub(super) fn draw_scene(
    mouse: Res<ButtonInput<MouseButton>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    menu: Res<GmMenu>,
    mut table: ResMut<Table>,
) {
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
                // A door is always one cell, whatever the brush size.
                let radius = if what == Paint::Door { 0 } else { table.brush };
                let cells = brush_cells(grid, cell, radius);
                // Only mark the table changed when a cell really changed, so light is not
                // recomputed on every frame while the button is held.
                if paint_look(
                    &mut table.bypass_change_detection().scene,
                    &cells,
                    what,
                    look,
                ) > 0
                {
                    table.set_changed();
                }
            }
        }
        Tool::Line => {}
        Tool::Fill => {
            if let (true, Some(cell)) = (mouse.just_pressed(MouseButton::Left), cell) {
                let cells = fill_cells(&table.scene, cell);
                paint_look(&mut table.scene, &cells, what, look);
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
                    let cells = rect_cells(grid, start, end);
                    paint_look(&mut table.scene, &cells, what, look);
                }
            }
        }
    }
}

/// Shows the rectangle or room being drawn over the GM map.
pub(super) fn redraw_stroke(
    mut commands: Commands,
    table: Res<Table>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    old: Query<Entity, With<StrokePreview>>,
) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let (Some(start), Ok(window)) = (table.stroke_start, gm_windows.single()) else {
        return;
    };
    let grid = table.scene.grid();
    let view = gm_map_view(window);
    let Some(end) = window
        .cursor_position()
        .and_then(|c| view.cell_at(c.x, c.y, grid))
    else {
        return;
    };
    let (cell, left, top) = view.fit(grid);
    #[allow(clippy::cast_precision_loss)]
    let (x0, y0, x1, y1) = (
        start.x.min(end.x) as f32,
        start.y.min(end.y) as f32,
        (start.x.max(end.x) + 1) as f32,
        (start.y.max(end.y) + 1) as f32,
    );
    let size = Vec2::new((x1 - x0) * cell, (y1 - y0) * cell);
    let center = Vec2::new(
        left + f32::midpoint(x0, x1) * cell - window.width() / 2.0,
        window.height() / 2.0 - (top + f32::midpoint(y0, y1) * cell),
    );
    commands.spawn((
        StrokePreview,
        Sprite::from_color(STROKE_COLOR, size),
        Transform::from_xyz(center.x, center.y, 5.0),
    ));
}
