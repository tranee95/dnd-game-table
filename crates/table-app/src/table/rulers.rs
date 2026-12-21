//! The rulers along the top and left of the GM map, with column letters and row numbers, the
//! column and row under the mouse lit, and the strip of the status bar at the bottom.

use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::window::PrimaryWindow;
use table_core::grid::CellPos;
use table_core::layout::{column_name, row_name, ruler_marks};
use table_core::toolbar::Rect;

use super::gm_menu::GmMenu;
use super::{GmView, Table, editor_layout, gm_map_view, ui_font};

pub(super) const Z_RULERS: f32 = 14.0;
const STRIP: Color = Color::srgb(0.07, 0.065, 0.06);
const EDGE: Color = Color::srgb(0.23, 0.2, 0.17);
const LABEL: Color = Color::srgb(0.62, 0.57, 0.49);
const LIT: Color = Color::srgb(0.83, 0.65, 0.29);
const LIT_BACK: Color = Color::srgb(0.17, 0.13, 0.08);
const FONT: f32 = 11.0;

#[derive(Resource, Default)]
pub(super) struct GmRulers {
    /// Window size, grid size and the cell under the mouse the drawing shows.
    drawn_for: Option<(u32, u32, u32, u32, Option<CellPos>, String)>,
}

#[derive(Component)]
pub(super) struct RulerPart;

/// Draws the rulers and the status strip again when the window, the scene's size or the
/// cell under the mouse changed.
#[allow(clippy::too_many_lines)]
pub(super) fn redraw_rulers(
    gm_view: Res<GmView>,
    mut commands: Commands,
    table: Res<Table>,
    (menu, panel, library): (
        Res<GmMenu>,
        Res<super::panel::GmPanel>,
        Option<Res<super::library::Library>>,
    ),
    mut rulers: ResMut<GmRulers>,
    old: Query<Entity, With<RulerPart>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
) {
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let layout = editor_layout(window);
    let button = (panel.mini.collapsed
        && layout.side.is_some()
        && !super::panel::private_preview(library.as_deref()))
    .then(|| {
        let dock = library.as_deref().is_some_and(super::dock_open);
        super::panel::mini_layout(window, dock).fold_button(true)
    });
    let grid = table.session.scene.grid();
    let view = gm_map_view(window, &gm_view);
    let cell = window
        .cursor_position()
        .filter(|_| !menu.blocks_mouse())
        .and_then(|c| view.cell_at(c.x, c.y, grid));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let key = (
        window.width() as u32,
        window.height() as u32,
        grid.cols(),
        grid.rows(),
        cell,
        format!("{:?} {button:?}", gm_view.zoom),
    );
    if rulers.drawn_for.as_ref() == Some(&key) {
        return;
    }
    rulers.drawn_for = Some(key);
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let to_world = |x: f32, y: f32| Vec2::new(x - window.width() / 2.0, window.height() / 2.0 - y);
    let rect = |commands: &mut Commands, r: Rect, color: Color, z: f32| {
        if r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let at = to_world(r.x + r.w / 2.0, r.y + r.h / 2.0);
        commands.spawn((
            RulerPart,
            Sprite::from_color(color, Vec2::new(r.w, r.h)),
            Transform::from_xyz(at.x, at.y, z),
        ));
    };
    // The corner where the rulers meet, the rulers and the status strip.
    let top = layout.ruler_top;
    let left = layout.ruler_left;
    rect(
        &mut commands,
        Rect {
            x: left.x,
            y: top.y,
            w: left.w,
            h: top.h,
        },
        STRIP,
        Z_RULERS,
    );
    for r in [top, left, layout.status] {
        rect(&mut commands, r, STRIP, Z_RULERS);
    }
    let line = |x: f32, y: f32, w: f32, h: f32| Rect { x, y, w, h };
    rect(
        &mut commands,
        line(top.x, top.y + top.h - 1.0, top.w, 1.0),
        EDGE,
        Z_RULERS + 0.05,
    );
    rect(
        &mut commands,
        line(left.x + left.w - 1.0, left.y, 1.0, left.h),
        EDGE,
        Z_RULERS + 0.05,
    );
    rect(
        &mut commands,
        line(0.0, layout.status.y, layout.status.w, 1.0),
        EDGE,
        Z_RULERS + 0.05,
    );
    let (side, map_left, map_top) = view.fit(grid);
    let label = |commands: &mut Commands, text: String, x: f32, y: f32, lit: bool| {
        // Keep both highlighted and ordinary column labels clear of the expand button.
        if let Some(r) = button {
            let gap = table_core::layout::RULER_GAP / 2.;
            if y < top.y + top.h && x + gap > r.x && x - gap < r.x + r.w {
                return;
            }
        }
        let at = to_world(x, y);
        commands.spawn((
            RulerPart,
            Text2d::new(text),
            ui_font(FONT),
            TextColor(if lit { LIT } else { LABEL }),
            Anchor::CENTER,
            Transform::from_xyz(at.x, at.y, Z_RULERS + 0.2),
        ));
    };
    // The lit column and row under the mouse, whether or not their label is shown.
    if let Some(c) = cell {
        #[allow(clippy::cast_precision_loss)]
        let (cx, cy) = (map_left + c.x as f32 * side, map_top + c.y as f32 * side);
        rect(
            &mut commands,
            line(cx, top.y, side, top.h - 1.0),
            LIT_BACK,
            Z_RULERS + 0.1,
        );
        rect(
            &mut commands,
            line(left.x, cy, left.w - 1.0, side),
            LIT_BACK,
            Z_RULERS + 0.1,
        );
        label(
            &mut commands,
            column_name(c.x),
            cx + side / 2.0,
            top.y + top.h / 2.0,
            true,
        );
        label(
            &mut commands,
            row_name(c.y),
            left.x + left.w / 2.0,
            cy + side / 2.0,
            true,
        );
    }
    for (i, x) in ruler_marks(grid.cols(), side, map_left) {
        if cell.is_none_or(|c| c.x != i) && x > top.x && x < top.x + top.w {
            label(&mut commands, column_name(i), x, top.y + top.h / 2.0, false);
        }
    }
    for (i, y) in ruler_marks(grid.rows(), side, map_top) {
        if cell.is_none_or(|c| c.y != i) && y > left.y && y < left.y + left.h {
            label(&mut commands, row_name(i), left.x + left.w / 2.0, y, false);
        }
    }
}
