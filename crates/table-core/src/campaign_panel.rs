//! Geometry shared by hit testing and drawing of the campaign scene panel.

use crate::grid::GridSize;
use crate::registry::TileRect;
use crate::toolbar::Rect;
use crate::viewport::Viewport;

/// Centered in the GM workspace between the toolbar and the right-hand list.
#[derive(Debug, Clone, Copy)]
pub struct PrivatePreviewLayout {
    pub frame: TileRect,
    pub close: TileRect,
    pub show: TileRect,
}

impl PrivatePreviewLayout {
    #[must_use]
    pub fn in_workspace(map: Rect, list_left: f32) -> Self {
        let right = (map.x + map.w).min(list_left);
        let w = (right - map.x - 12.0).clamp(1.0, 680.0);
        let h = (map.h - 78.0).clamp(1.0, 440.0);
        let x = (right + map.x - w) * 0.5;
        let y = map.y + (map.h - h) * 0.5;
        let frame = TileRect { x, y, w, h };
        let close = TileRect {
            x: x + w - 30.0,
            y: y - 32.0,
            w: 30.0,
            h: 30.0,
        };
        let show = TileRect {
            x,
            y: y + h + 3.0,
            w,
            h: 32.0,
        };
        Self { frame, close, show }
    }
}

/// Fits the complete map in square cells, then projects the same entry viewport used by `open_scene`.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn map_and_player_frame(
    bounds: TileRect,
    grid: GridSize,
    viewport: Viewport,
) -> (TileRect, TileRect) {
    let cols = grid.cols() as f32;
    let rows = grid.rows() as f32;
    let cell = (bounds.w / cols).min(bounds.h / rows);
    let w = cols * cell;
    let h = rows * cell;
    let map = TileRect {
        x: bounds.x + (bounds.w - w) * 0.5,
        y: bounds.y + (bounds.h - h) * 0.5,
        w,
        h,
    };
    let shown = viewport.for_scene(grid).shown(grid);
    let players = TileRect {
        x: map.x + shown.first.x as f32 * cell,
        y: map.y + shown.first.y as f32 * cell,
        w: shown.cols as f32 * cell,
        h: shown.rows as f32 * cell,
    };
    (map, players)
}

#[derive(Debug)]
pub struct PanelLayout {
    pub tab: TileRect,
    pub audio: TileRect,
    pub bounds: TileRect,
    pub close: TileRect,
    pub search: TileRect,
    pub clear: TileRect,
    pub previous: TileRect,
    pub rows: usize,
    x: f32,
    list_top: f32,
    width: f32,
}

impl PanelLayout {
    #[must_use]
    pub fn new(w: f32, h: f32) -> Self {
        let width = (w * 0.55).min(432.0);
        let left = w - width;
        let x = left + 14.0;
        let inner = width - 28.0;
        let list_top = 142.0;
        let list_end = h - 36.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let rows = ((list_end - list_top) / 31.0).max(0.0) as usize;
        let rect = |x, y, w, h| TileRect { x, y, w, h };
        let audio_width = (w - 128.0).clamp(1.0, 360.0);
        Self {
            tab: rect(w - 110.0, h - 34.0, 102.0, 28.0),
            audio: rect(w - 118.0 - audio_width, h - 34.0, audio_width, 28.0),
            bounds: rect(left, 0.0, width, h),
            close: rect(w - 44.0, 10.0, 30.0, 28.0),
            search: rect(x, 68.0, inner - 36.0, 30.0),
            clear: rect(w - 48.0, 68.0, 34.0, 30.0),
            previous: rect(x, 104.0, inner, 28.0),
            rows,
            x,
            list_top,
            width: inner,
        }
    }

    /// Space for the scene name and optional plan marker between the row buttons.
    #[must_use]
    pub fn scene_labels(
        &self,
        index: usize,
        today: bool,
        reorder: bool,
    ) -> (TileRect, Option<TileRect>) {
        let (row, drag, action) = self.row(index);
        let badge = (today && !reorder).then_some(TileRect {
            x: action.x - 84.0,
            w: 84.0,
            ..row
        });
        let x = if reorder { drag.x + drag.w } else { row.x };
        let right = badge.map_or(action.x, |rect| rect.x);
        (
            TileRect {
                x,
                w: (right - x).max(0.0),
                ..row
            },
            badge,
        )
    }

    #[must_use]
    pub fn row(&self, index: usize) -> (TileRect, TileRect, TileRect) {
        #[allow(clippy::cast_precision_loss)]
        let y = self.list_top + index as f32 * 31.0;
        let rect = |x, w| TileRect { x, y, w, h: 28.0 };
        (
            rect(self.x, self.width),
            rect(self.x, 32.0),
            rect(self.x + self.width - 36.0, 36.0),
        )
    }
}
