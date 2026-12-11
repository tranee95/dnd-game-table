//! What part of the scene the table screen shows, and where the grid lines go.
//!
//! All numbers are physical pixels of the table screen, origin at the top-left corner.
//! The table has no zoom: the cell size comes only from [`Calibration`], so a miniature
//! base always matches one cell. The GM moves the view by whole cells.

use crate::calibration::Calibration;
use crate::grid::{CellPos, GridSize};
use crate::toolbar::Rect;

/// Size of the table screen in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenSize {
    pub width_px: u32,
    pub height_px: u32,
}

/// Cells currently on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellRect {
    pub first: CellPos,
    pub cols: u32,
    pub rows: u32,
}

impl CellRect {
    /// Projects the visible cells onto a map with the given cell size and origin.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn projected(self, (cell, left, top): (f32, f32, f32)) -> Rect {
        Rect {
            x: left + self.first.x as f32 * cell,
            y: top + self.first.y as f32 * cell,
            w: self.cols as f32 * cell,
            h: self.rows as f32 * cell,
        }
    }
}

/// A drag of the player's frame in scene coordinates, retaining the original grab point.
#[derive(Debug, Clone, Copy)]
pub struct TableFrameDrag {
    first: CellPos,
    cursor: (f32, f32),
}

impl TableFrameDrag {
    #[must_use]
    pub const fn new(viewport: Viewport, cursor: (f32, f32)) -> Self {
        Self {
            first: viewport.pan(),
            cursor,
        }
    }

    /// Moves in whole cells along the scene axes, regardless of the player screen's turn.
    #[must_use]
    pub fn moved(self, mut viewport: Viewport, grid: GridSize, cursor: (f32, f32)) -> Viewport {
        #[allow(clippy::cast_possible_truncation)]
        let offset = |point: f32, start: f32| (point - start).round() as i32;
        viewport.pan = CellPos::new(
            self.first
                .x
                .saturating_add_signed(offset(cursor.0, self.cursor.0)),
            self.first
                .y
                .saturating_add_signed(offset(cursor.1, self.cursor.1)),
        );
        viewport.clamp_pan(grid);
        viewport
    }
}

/// Pixel columns and rows of the grid lines, plus the drawn area.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridLines {
    /// x of every vertical line, left to right.
    pub xs: Vec<u32>,
    /// y of every horizontal line, top to bottom.
    pub ys: Vec<u32>,
}

/// A rectangle of whole screen pixels, origin at the top-left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl GridLines {
    /// One rectangle per line, ready to draw: vertical lines first, then horizontal.
    #[must_use]
    pub fn rects(&self) -> Vec<PixelRect> {
        let (Some(&left), Some(&right), Some(&top), Some(&bottom)) = (
            self.xs.first(),
            self.xs.last(),
            self.ys.first(),
            self.ys.last(),
        ) else {
            return Vec::new();
        };
        let vertical = self.xs.iter().map(|&x| PixelRect {
            x,
            y: top,
            width: 1,
            height: bottom - top + 1,
        });
        let horizontal = self.ys.iter().map(|&y| PixelRect {
            x: left,
            y,
            width: right - left + 1,
            height: 1,
        });
        vertical.chain(horizontal).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    screen: ScreenSize,
    calibration: Calibration,
    pan: CellPos,
    /// Quarter turns of the map clockwise on the table, 0 to 3.
    turn: u8,
}

impl Viewport {
    /// Starts at the new scene's origin with the table's current calibration and turn.
    #[must_use]
    pub fn for_scene(self, grid: GridSize) -> Self {
        let mut next = Self::new(self.screen(), self.calibration());
        for _ in 0..self.turn() {
            next.turn_clockwise(grid);
        }
        next
    }

    #[must_use]
    pub const fn new(screen: ScreenSize, calibration: Calibration) -> Self {
        Self {
            screen,
            calibration,
            pan: CellPos::new(0, 0),
            turn: 0,
        }
    }

    /// Quarter turns of the map clockwise on the table, 0 to 3.
    #[must_use]
    pub const fn turn(&self) -> u8 {
        self.turn
    }

    /// Turns the map a quarter clockwise on the table.
    pub fn turn_clockwise(&mut self, grid: GridSize) {
        self.turn = (self.turn + 1) % 4;
        self.clamp_pan(grid);
    }

    /// Turns the map a quarter counterclockwise on the table.
    pub fn turn_counterclockwise(&mut self, grid: GridSize) {
        self.turn = (self.turn + 3) % 4;
        self.clamp_pan(grid);
    }

    /// The screen as the map sees it: width and height swap when the map lies on its side.
    /// Origins, grid lines and pixel positions of the viewport are in this turned frame;
    /// the app turns its camera by [`Self::turn`] to show it.
    #[must_use]
    pub const fn view_size(&self) -> ScreenSize {
        if self.turn % 2 == 1 {
            ScreenSize {
                width_px: self.screen.height_px,
                height_px: self.screen.width_px,
            }
        } else {
            self.screen
        }
    }

    /// Moves the view so `cell` is as close to the middle of the table as the scene allows.
    pub fn center_on(&mut self, cell: CellPos, grid: GridSize) {
        self.pan = CellPos::new(
            cell.x.saturating_sub(self.visible_cols() / 2),
            cell.y.saturating_sub(self.visible_rows() / 2),
        );
        self.clamp_pan(grid);
    }

    /// Moves the view by whole cells in screen directions: arrow right always shows what
    /// lies to the right on the table, however the map is turned.
    pub fn pan_on_screen(&mut self, dx: i32, dy: i32, grid: GridSize) {
        let (mut dx, mut dy) = (dx, dy);
        for _ in 0..self.turn {
            (dx, dy) = (dy, -dx);
        }
        self.pan_by(dx, dy, grid);
    }

    #[must_use]
    pub const fn screen(&self) -> ScreenSize {
        self.screen
    }

    #[must_use]
    pub const fn calibration(&self) -> Calibration {
        self.calibration
    }

    /// Top-left cell of the view.
    #[must_use]
    pub const fn pan(&self) -> CellPos {
        self.pan
    }

    /// Whole cells that fit on the screen.
    #[must_use]
    pub fn visible_cols(&self) -> u32 {
        self.view_size().width_px / self.calibration.cell_px()
    }

    #[must_use]
    pub fn visible_rows(&self) -> u32 {
        self.view_size().height_px / self.calibration.cell_px()
    }

    /// Moves the view by whole cells, never past the scene edges.
    pub fn pan_by(&mut self, dx: i32, dy: i32, grid: GridSize) {
        self.pan = CellPos::new(
            self.pan.x.saturating_add_signed(dx),
            self.pan.y.saturating_add_signed(dy),
        );
        self.clamp_pan(grid);
    }

    /// Changes the cell size and keeps the view inside the scene.
    pub fn set_calibration(&mut self, calibration: Calibration, grid: GridSize) {
        self.calibration = calibration;
        self.clamp_pan(grid);
    }

    /// Changes the screen size (the table window moved to another monitor).
    pub fn set_screen(&mut self, screen: ScreenSize, grid: GridSize) {
        self.screen = screen;
        self.clamp_pan(grid);
    }

    fn clamp_pan(&mut self, grid: GridSize) {
        let max_x = grid.cols().saturating_sub(self.visible_cols());
        let max_y = grid.rows().saturating_sub(self.visible_rows());
        self.pan = CellPos::new(self.pan.x.min(max_x), self.pan.y.min(max_y));
    }

    /// Cells of `grid` that are on screen.
    #[must_use]
    pub fn shown(&self, grid: GridSize) -> CellRect {
        CellRect {
            first: self.pan,
            cols: self.visible_cols().min(grid.cols() - self.pan.x),
            rows: self.visible_rows().min(grid.rows() - self.pan.y),
        }
    }

    /// Top-left pixel of the shown cells. Leftover pixels are split evenly on both sides,
    /// and a scene smaller than the screen is centered.
    #[must_use]
    pub fn origin_px(&self, grid: GridSize) -> (u32, u32) {
        let shown = self.shown(grid);
        let cell = self.calibration.cell_px();
        let view = self.view_size();
        (
            (view.width_px - shown.cols * cell) / 2,
            (view.height_px - shown.rows * cell) / 2,
        )
    }

    /// Grid lines of the shown cells, one pixel wide, always on whole pixels.
    #[must_use]
    pub fn grid_lines(&self, grid: GridSize) -> GridLines {
        let shown = self.shown(grid);
        let cell = self.calibration.cell_px();
        let (ox, oy) = self.origin_px(grid);
        let line = |origin: u32, i: u32, limit: u32| (origin + i * cell).min(limit - 1);
        let view = self.view_size();
        GridLines {
            xs: (0..=shown.cols)
                .map(|i| line(ox, i, view.width_px))
                .collect(),
            ys: (0..=shown.rows)
                .map(|i| line(oy, i, view.height_px))
                .collect(),
        }
    }

    /// The scene cell under a pixel of the table screen, if any, however the map is turned.
    #[must_use]
    pub fn cell_at(&self, x_px: u32, y_px: u32, grid: GridSize) -> Option<CellPos> {
        let (w, h) = (self.screen.width_px, self.screen.height_px);
        if x_px >= w || y_px >= h {
            return None;
        }
        let (x_px, y_px) = self.unturn_pixel(x_px, y_px);
        let shown = self.shown(grid);
        let cell = self.calibration.cell_px();
        let (ox, oy) = self.origin_px(grid);
        let col = x_px.checked_sub(ox)? / cell;
        let row = y_px.checked_sub(oy)? / cell;
        (col < shown.cols && row < shown.rows)
            .then(|| CellPos::new(shown.first.x + col, shown.first.y + row))
    }

    /// Converts an in-bounds screen pixel to the map camera's coordinate system.
    pub(crate) const fn unturn_pixel(&self, x: u32, y: u32) -> (u32, u32) {
        let (w, h) = (self.screen.width_px, self.screen.height_px);
        match self.turn {
            1 => (y, w - 1 - x),
            2 => (w - 1 - x, h - 1 - y),
            3 => (h - 1 - y, x),
            _ => (x, y),
        }
    }
}

/// How close the GM looks at the map: 1 shows the whole scene, more shows part of it big.
/// `focus` is the point of the scene at the middle of the view, as a share of its width and
/// height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GmZoom {
    pub zoom: f32,
    pub focus: (f32, f32),
}

/// Closest the GM can look: a cell this many times as big as with the whole scene shown.
pub const MAX_GM_ZOOM: f32 = 64.0;

impl GmZoom {
    /// The whole scene.
    pub const FIT: Self = Self {
        zoom: 1.0,
        focus: (0.5, 0.5),
    };

    /// Looks closer (`factor` above 1) or farther, keeping the scene point under the window
    /// point `(x, y)` where it is.
    #[must_use]
    pub fn zoomed_at(self, view: GmMapView, grid: GridSize, x: f32, y: f32, factor: f32) -> Self {
        let zoom = (self.zoom * factor).clamp(1.0, MAX_GM_ZOOM);
        let before = view.with(self);
        let (cell, left, top) = before.fit(grid);
        if cell <= 0.0 {
            return self;
        }
        #[allow(clippy::cast_precision_loss)]
        let (w, h) = (grid.cols() as f32 * cell, grid.rows() as f32 * cell);
        // The scene point under the mouse, as a share of the scene.
        let (px, py) = ((x - left) / w, (y - top) / h);
        let scale = zoom / self.zoom;
        let (w2, h2) = (w * scale, h * scale);
        // Where the view's middle falls once that point stays under the mouse.
        let (mx, my) = (view.left + view.width / 2.0, view.top + view.height / 2.0);
        let focus = (px + (mx - x) / w2, py + (my - y) / h2);
        Self { zoom, focus }.clamped(view, grid)
    }

    /// Moves the scene by this many window pixels, as a hand drags it.
    #[must_use]
    pub fn dragged(self, view: GmMapView, grid: GridSize, dx: f32, dy: f32) -> Self {
        let (cell, _, _) = view.with(self).fit(grid);
        if cell <= 0.0 {
            return self;
        }
        #[allow(clippy::cast_precision_loss)]
        let (w, h) = (grid.cols() as f32 * cell, grid.rows() as f32 * cell);
        Self {
            zoom: self.zoom,
            focus: (self.focus.0 - dx / w, self.focus.1 - dy / h),
        }
        .clamped(view, grid)
    }

    /// Puts this scene point, as a share of the scene, at the view's middle.
    #[must_use]
    pub fn centered(self, view: GmMapView, grid: GridSize, fx: f32, fy: f32) -> Self {
        Self {
            zoom: self.zoom,
            focus: (fx, fy),
        }
        .clamped(view, grid)
    }

    /// The focus moved so the scene never leaves a gap at a side of the view it overfills.
    #[must_use]
    pub fn clamped(self, view: GmMapView, grid: GridSize) -> Self {
        let (cell, left, top) = view.with(self).fit(grid);
        if cell <= 0.0 {
            return self;
        }
        #[allow(clippy::cast_precision_loss)]
        let (w, h) = (grid.cols() as f32 * cell, grid.rows() as f32 * cell);
        let (mx, my) = (view.left + view.width / 2.0, view.top + view.height / 2.0);
        let focus = ((mx - left) / w, (my - top) / h);
        let ok = |v: f32| if v.is_finite() { v } else { 0.5 };
        Self {
            zoom: self.zoom.clamp(1.0, MAX_GM_ZOOM),
            focus: (ok(focus.0), ok(focus.1)),
        }
    }
}

impl Default for GmZoom {
    fn default() -> Self {
        Self::FIT
    }
}

/// The map in the GM window: the scene fitted into a rectangle of the window, then looked at
/// as close as `zoom` says. Coordinates are logical pixels of the GM window, origin at the
/// top-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GmMapView {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub zoom: GmZoom,
}

impl GmMapView {
    /// The same rectangle looked at as close as `zoom` says.
    #[must_use]
    pub const fn with(self, zoom: GmZoom) -> Self {
        Self { zoom, ..self }
    }

    /// Keeps the old scale and the point under the cursor as close as the new bounds allow.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn zoom_after_growth(
        self,
        old: GridSize,
        new: GridSize,
        growth: crate::scene::Growth,
        (x, y): (f32, f32),
    ) -> GmZoom {
        let (cell, left, top) = self.fit(old);
        let (fit, _, _) = self.with(GmZoom::FIT).fit(new);
        if fit <= 0.0 || cell <= 0.0 {
            return self.zoom;
        }
        let zoom = (cell / fit).clamp(1.0, MAX_GM_ZOOM);
        let new_cell = fit * zoom;
        let focus = (
            ((x - left) / cell
                + growth.shift_x as f32
                + (self.left + self.width / 2.0 - x) / new_cell)
                / new.cols() as f32,
            ((y - top) / cell
                + growth.shift_y as f32
                + (self.top + self.height / 2.0 - y) / new_cell)
                / new.rows() as f32,
        );
        GmZoom { zoom, focus }.clamped(self, new)
    }

    /// Side of a cell and the top-left corner of the scene. A scene smaller than the view is
    /// centered in it; a larger one is moved to the focus but never leaves a gap at a side.
    #[must_use]
    pub fn fit(&self, grid: GridSize) -> (f32, f32, f32) {
        #[allow(clippy::cast_precision_loss)]
        let (cols, rows) = (grid.cols() as f32, grid.rows() as f32);
        let whole = (self.width / cols).min(self.height / rows).max(0.0);
        let zoom = if self.zoom.zoom.is_finite() {
            self.zoom.zoom.clamp(1.0, MAX_GM_ZOOM)
        } else {
            1.0
        };
        let cell = whole * zoom;
        let place = |start: f32, room: f32, size: f32, focus: f32| {
            if size <= room {
                start + (room - size) / 2.0
            } else {
                let focus = if focus.is_finite() { focus } else { 0.5 };
                (start + room / 2.0 - focus * size).clamp(start + room - size, start)
            }
        };
        let left = place(self.left, self.width, cols * cell, self.zoom.focus.0);
        let top = place(self.top, self.height, rows * cell, self.zoom.focus.1);
        (cell, left, top)
    }

    /// The part of the scene in sight: first and past-last column and row, in cells.
    #[must_use]
    pub fn visible(&self, grid: GridSize) -> (f32, f32, f32, f32) {
        let (cell, left, top) = self.fit(grid);
        if cell <= 0.0 {
            return (0.0, 0.0, 0.0, 0.0);
        }
        #[allow(clippy::cast_precision_loss)]
        let (cols, rows) = (grid.cols() as f32, grid.rows() as f32);
        (
            ((self.left - left) / cell).clamp(0.0, cols),
            ((self.top - top) / cell).clamp(0.0, rows),
            ((self.left + self.width - left) / cell).clamp(0.0, cols),
            ((self.top + self.height - top) / cell).clamp(0.0, rows),
        )
    }

    fn holds(&self, x: f32, y: f32) -> bool {
        x >= self.left && y >= self.top && x < self.left + self.width && y < self.top + self.height
    }

    /// Maps a point inside the editor's viewport, including space beyond the scene.
    #[must_use]
    pub fn cell_coordinate(&self, x: f32, y: f32, grid: GridSize) -> Option<(i64, i64)> {
        let (cell, left, top) = self.fit(grid);
        if cell <= 0.0 || !self.holds(x, y) {
            return None;
        }
        #[allow(clippy::cast_possible_truncation)]
        let axis = |point: f32, start: f32| ((point - start) / cell).floor() as i64;
        Some((axis(x, left), axis(y, top)))
    }

    /// The scene cell nearest a point of the GM window: a stroke dragged past the map's edge
    /// ends on its last row or column.
    #[must_use]
    pub fn cell_at_clamped(&self, x: f32, y: f32, grid: GridSize) -> Option<CellPos> {
        let (cell, left, top) = self.fit(grid);
        if cell <= 0.0 {
            return None;
        }
        let clamp = |v: f32, n: u32| {
            #[allow(clippy::cast_precision_loss)]
            let last = (n - 1) as f32;
            // Clamped into 0..=last above, so the cast keeps the value.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let i = v.floor().clamp(0.0, last) as u32;
            i
        };
        Some(CellPos::new(
            clamp((x - left) / cell, grid.cols()),
            clamp((y - top) / cell, grid.rows()),
        ))
    }

    /// A point of the GM window in scene cells, with fractions: (2.5, 3.5) is the center of
    /// cell (2, 3). `None` off the map.
    #[must_use]
    pub fn point_at(&self, x: f32, y: f32, grid: GridSize) -> Option<(f32, f32)> {
        let (cell, left, top) = self.fit(grid);
        if cell <= 0.0 {
            return None;
        }
        let (fx, fy) = ((x - left) / cell, (y - top) / cell);
        #[allow(clippy::cast_precision_loss)]
        let inside =
            (0.0..=grid.cols() as f32).contains(&fx) && (0.0..=grid.rows() as f32).contains(&fy);
        inside.then_some((fx, fy))
    }

    /// The scene cell under a point of the GM window, if any.
    #[must_use]
    pub fn cell_at(&self, x: f32, y: f32, grid: GridSize) -> Option<CellPos> {
        let (cell, left, top) = self.fit(grid);
        // Past the view's edge the map is hidden under the panels round it.
        if cell <= 0.0 || !self.holds(x, y) {
            return None;
        }
        let (fx, fy) = ((x - left) / cell, (y - top) / cell);
        if !(fx >= 0.0 && fy >= 0.0) {
            return None;
        }
        // Checked non-negative above and bounded by the grid below.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let pos = CellPos::new(fx as u32, fy as u32);
        grid.contains(pos).then_some(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn dragging_table_frame_keeps_its_offset_and_clamps_to_the_map() {
        let grid = GridSize::new(30, 20).unwrap();
        let mut viewport = Viewport::new(
            ScreenSize {
                width_px: 640,
                height_px: 320,
            },
            Calibration::default(),
        );
        viewport.turn_clockwise(grid);
        viewport.pan_by(4, 3, grid);
        let start = (8.25, 4.75);
        let drag = TableFrameDrag::new(viewport, start);
        assert_eq!(drag.moved(viewport, grid, start), viewport);
        assert_eq!(
            drag.moved(viewport, grid, (8.49, 4.51)).pan(),
            CellPos::new(4, 3)
        );
        let at_edge = drag.moved(viewport, grid, (100.0, -50.0));
        assert_eq!(at_edge.pan(), CellPos::new(25, 0));
        assert_eq!(
            drag.moved(at_edge, grid, (10.25, 5.75)).pan(),
            CellPos::new(6, 4)
        );
        assert_eq!(at_edge.turn(), viewport.turn());
        assert_eq!(at_edge.calibration(), viewport.calibration());
    }

    #[test]
    fn a_point_past_the_gm_map_edge_takes_the_nearest_cell() {
        let view = GmMapView {
            left: 0.0,
            top: 0.0,
            width: 100.0,
            height: 100.0,
            zoom: GmZoom::FIT,
        };
        let grid = GridSize::new(10, 10).unwrap();
        assert_eq!(
            view.cell_at_clamped(55.0, 25.0, grid),
            Some(CellPos::new(5, 2))
        );
        assert_eq!(
            view.cell_at_clamped(400.0, 25.0, grid),
            Some(CellPos::new(9, 2))
        );
        assert_eq!(
            view.cell_at_clamped(-30.0, -5.0, grid),
            Some(CellPos::new(0, 0))
        );
        assert_eq!(
            view.cell_at_clamped(55.0, 900.0, grid),
            Some(CellPos::new(5, 9))
        );
        let none = GmMapView { width: 0.0, ..view };
        assert_eq!(none.cell_at_clamped(5.0, 5.0, grid), None);
    }

    #[test]
    fn a_point_of_the_gm_map_reads_in_cells_with_fractions() {
        let view = GmMapView {
            left: 0.0,
            top: 0.0,
            width: 100.0,
            height: 100.0,
            zoom: GmZoom::FIT,
        };
        let grid = GridSize::new(10, 10).unwrap();
        assert_eq!(view.point_at(55.0, 25.0, grid), Some((5.5, 2.5)));
        assert_eq!(view.point_at(-1.0, 25.0, grid), None, "off the map");
        assert_eq!(view.point_at(100.5, 25.0, grid), None);
        let none = GmMapView { width: 0.0, ..view };
        assert_eq!(none.point_at(5.0, 5.0, grid), None);
    }

    const QHD: ScreenSize = ScreenSize {
        width_px: 2560,
        height_px: 1440,
    };

    fn cal(cell_px: u32) -> Calibration {
        #[allow(clippy::cast_precision_loss)]
        Calibration::from_measured_px(cell_px as f32).unwrap()
    }

    fn grid(cols: u32, rows: u32) -> GridSize {
        GridSize::new(cols, rows).unwrap()
    }

    #[test]
    fn counts_whole_visible_cells() {
        let v = Viewport::new(QHD, cal(64));
        assert_eq!((v.visible_cols(), v.visible_rows()), (40, 22));
    }

    #[test]
    fn centers_leftover_pixels() {
        let v = Viewport::new(QHD, cal(64));
        // 1440 - 22 * 64 = 32 leftover rows of pixels, 16 on each side.
        assert_eq!(v.origin_px(grid(100, 100)), (0, 16));
    }

    #[test]
    fn centers_small_scene() {
        let v = Viewport::new(QHD, cal(64));
        let g = grid(10, 5);
        assert_eq!(
            v.shown(g),
            CellRect {
                first: CellPos::new(0, 0),
                cols: 10,
                rows: 5
            }
        );
        assert_eq!(v.origin_px(g), ((2560 - 640) / 2, (1440 - 320) / 2));
    }

    #[test]
    fn pan_is_clamped_to_scene() {
        let g = grid(100, 30);
        let mut v = Viewport::new(QHD, cal(64));
        v.pan_by(-5, -5, g);
        assert_eq!(v.pan(), CellPos::new(0, 0));
        v.pan_by(1000, 1000, g);
        assert_eq!(v.pan(), CellPos::new(100 - 40, 30 - 22));
        v.pan_by(-3, -1, g);
        assert_eq!(v.pan(), CellPos::new(57, 7));
    }

    #[test]
    fn small_scene_cannot_pan() {
        let g = grid(10, 5);
        let mut v = Viewport::new(QHD, cal(64));
        v.pan_by(3, 3, g);
        assert_eq!(v.pan(), CellPos::new(0, 0));
    }

    #[test]
    fn bigger_cells_reclamp_pan() {
        let g = grid(100, 30);
        let mut v = Viewport::new(QHD, cal(32));
        v.pan_by(1000, 1000, g);
        v.set_calibration(cal(16), g);
        assert_eq!(v.pan(), CellPos::new(0, 0));
        v.set_calibration(cal(64), g);
        v.pan_by(1000, 1000, g);
        assert_eq!(v.pan(), CellPos::new(100 - 40, 30 - 22));
        // Bigger cells show less, so the same top-left cell is still valid.
        v.set_calibration(cal(128), g);
        assert_eq!(v.pan(), CellPos::new(60, 8));
    }

    #[test]
    fn new_screen_reclamps_pan() {
        let g = grid(100, 30);
        let mut v = Viewport::new(QHD, cal(64));
        v.pan_by(1000, 1000, g);
        v.set_screen(
            ScreenSize {
                width_px: 3840,
                height_px: 2160,
            },
            g,
        );
        assert_eq!(v.pan(), CellPos::new(100 - 60, 30 - 30));
    }

    #[test]
    fn grid_lines_on_cell_borders() {
        let v = Viewport::new(QHD, cal(64));
        let lines = v.grid_lines(grid(3, 2));
        let (ox, oy) = v.origin_px(grid(3, 2));
        assert_eq!(lines.xs, vec![ox, ox + 64, ox + 128, ox + 192]);
        assert_eq!(lines.ys, vec![oy, oy + 64, oy + 128]);
    }

    #[test]
    fn last_line_stays_on_screen_when_cells_fit_exactly() {
        let screen = ScreenSize {
            width_px: 640,
            height_px: 320,
        };
        let v = Viewport::new(screen, cal(64));
        let lines = v.grid_lines(grid(100, 100));
        assert_eq!(lines.xs.first(), Some(&0));
        assert_eq!(lines.xs.last(), Some(&639));
        assert_eq!(lines.ys.last(), Some(&319));
    }

    #[test]
    fn finds_cell_under_pixel() {
        let g = grid(100, 100);
        let mut v = Viewport::new(QHD, cal(64));
        v.pan_by(10, 2, g);
        // origin is (0, 16)
        assert_eq!(v.cell_at(0, 16, g), Some(CellPos::new(10, 2)));
        assert_eq!(v.cell_at(65, 16 + 64, g), Some(CellPos::new(11, 3)));
        assert_eq!(v.cell_at(0, 0, g), None, "inside the top margin");
        assert_eq!(v.cell_at(5000, 20, g), None);
    }

    #[test]
    fn line_rects_cover_the_shown_grid() {
        let lines = GridLines {
            xs: vec![10, 74, 138],
            ys: vec![5, 69],
        };
        assert_eq!(
            lines.rects(),
            vec![
                PixelRect {
                    x: 10,
                    y: 5,
                    width: 1,
                    height: 65
                },
                PixelRect {
                    x: 74,
                    y: 5,
                    width: 1,
                    height: 65
                },
                PixelRect {
                    x: 138,
                    y: 5,
                    width: 1,
                    height: 65
                },
                PixelRect {
                    x: 10,
                    y: 5,
                    width: 129,
                    height: 1
                },
                PixelRect {
                    x: 10,
                    y: 69,
                    width: 129,
                    height: 1
                },
            ]
        );
    }

    #[test]
    fn no_lines_no_rects() {
        let lines = GridLines {
            xs: vec![],
            ys: vec![],
        };
        assert_eq!(lines.rects(), Vec::new());
    }

    #[test]
    fn gm_view_fits_and_centers_the_scene() {
        let view = GmMapView {
            left: 10.0,
            top: 100.0,
            width: 400.0,
            height: 200.0,
            zoom: GmZoom::FIT,
        };
        // 20x5 cells: width limits, 20 px per cell, centered vertically.
        let (cell, x, y) = view.fit(grid(20, 5));
        assert!((cell - 20.0).abs() < 1e-4);
        assert!((x - 10.0).abs() < 1e-4);
        assert!((y - 150.0).abs() < 1e-4);
        // 10x10 cells: height limits.
        let (cell, x, _) = view.fit(grid(10, 10));
        assert!((cell - 20.0).abs() < 1e-4);
        assert!((x - 110.0).abs() < 1e-4);
    }

    fn gm_view() -> GmMapView {
        GmMapView {
            left: 10.0,
            top: 100.0,
            width: 400.0,
            height: 200.0,
            zoom: GmZoom::FIT,
        }
    }

    #[test]
    fn zooming_in_keeps_the_cell_under_the_mouse() {
        let view = gm_view();
        let g = grid(20, 10);
        let (x, y) = (120.0, 170.0);
        let before = view.cell_at(x, y, g).unwrap();
        let zoom = GmZoom::FIT.zoomed_at(view, g, x, y, 2.0);
        assert!((zoom.zoom - 2.0).abs() < 1e-4);
        let close = view.with(zoom);
        assert_eq!(close.cell_at(x, y, g), Some(before));
        let (cell, _, _) = close.fit(g);
        assert!((cell - 40.0).abs() < 1e-3, "twice as big: {cell}");
        let back = zoom.zoomed_at(view, g, x, y, 0.5);
        assert_eq!(back, GmZoom::FIT.clamped(view, g));
        assert!((back.zoom - 1.0).abs() < 1e-4);
    }

    #[test]
    fn zoom_stays_between_the_whole_scene_and_maximum() {
        let view = gm_view();
        let g = grid(20, 10);
        let far = GmZoom::FIT.zoomed_at(view, g, 50.0, 150.0, 0.1);
        assert!((far.zoom - 1.0).abs() < 1e-4);
        let near = GmZoom::FIT.zoomed_at(view, g, 50.0, 150.0, 100.0);
        assert!((near.zoom - MAX_GM_ZOOM).abs() < 1e-4);
    }

    #[test]
    fn growth_keeps_the_old_cell_under_the_cursor() {
        let old = grid(20, 10);
        let new = grid(24, 14);
        let growth = crate::scene::Growth {
            shift_x: 4,
            shift_y: 4,
        };
        let view = gm_view();
        let (size, left, top) = view.fit(old);
        let cursor = (left + size * 0.5, top + size * 0.5);
        let zoom = view.zoom_after_growth(old, new, growth, cursor);
        let grown = view.with(zoom);
        assert_eq!(
            grown.cell_at(cursor.0, cursor.1, new),
            Some(CellPos::new(4, 4))
        );
        assert!((grown.fit(new).0 - size).abs() < 1e-3);
    }

    #[test]
    fn a_close_view_shows_part_of_the_scene_and_never_a_gap() {
        let view = gm_view();
        let g = grid(20, 10);
        let zoom = GmZoom {
            zoom: 4.0,
            focus: (0.0, 0.0),
        };
        let (cell, left, top) = view.with(zoom).fit(g);
        assert!(
            (left - view.left).abs() < 1e-3 && (top - view.top).abs() < 1e-3,
            "no gap"
        );
        let (x0, y0, x1, y1) = view.with(zoom).visible(g);
        assert!(x0.abs() < 1e-3 && y0.abs() < 1e-3);
        assert!((x1 - 400.0 / cell).abs() < 1e-3 && (y1 - 200.0 / cell).abs() < 1e-3);
        assert!(x1 < 20.0 && y1 < 10.0, "only part");
        assert_eq!(view.with(GmZoom::FIT).visible(g), (0.0, 0.0, 20.0, 10.0));
        assert_eq!(
            view.with(zoom).cell_at(view.left - 1.0, 150.0, g),
            None,
            "past the view's edge"
        );
    }

    #[test]
    fn dragging_and_centering_move_a_close_view() {
        let view = gm_view();
        let g = grid(20, 10);
        let zoom = GmZoom {
            zoom: 4.0,
            focus: (0.5, 0.5),
        };
        let (_, left, _) = view.with(zoom).fit(g);
        let moved = zoom.dragged(view, g, 30.0, 0.0);
        let (_, left2, _) = view.with(moved).fit(g);
        assert!(
            (left2 - left - 30.0).abs() < 1e-3,
            "the scene follows the hand"
        );
        let corner = zoom.centered(view, g, 1.0, 1.0);
        let (x0, y0, x1, y1) = view.with(corner).visible(g);
        assert!(
            (x1 - 20.0).abs() < 1e-3 && (y1 - 10.0).abs() < 1e-3,
            "{x0} {y0}"
        );
        let whole = GmZoom::FIT.dragged(view, g, 500.0, 500.0);
        assert_eq!(
            view.with(whole).fit(g),
            view.fit(g),
            "the whole scene does not move"
        );
    }

    #[test]
    fn gm_view_finds_cells() {
        let view = GmMapView {
            left: 10.0,
            top: 100.0,
            width: 400.0,
            height: 200.0,
            zoom: GmZoom::FIT,
        };
        let g = grid(20, 5);
        assert_eq!(view.cell_at(10.5, 150.5, g), Some(CellPos::new(0, 0)));
        assert_eq!(view.cell_at(409.0, 249.0, g), Some(CellPos::new(19, 4)));
        assert_eq!(view.cell_at(5.0, 160.0, g), None);
        assert_eq!(
            view.cell_at(100.0, 120.0, g),
            None,
            "above the centered scene"
        );
        assert_eq!(view.cell_at(f32::NAN, 160.0, g), None);
    }

    fn turned(turns: u8) -> Viewport {
        let mut v = Viewport::new(QHD, cal(64));
        for _ in 0..turns {
            v.turn_clockwise(grid(100, 100));
        }
        v
    }

    #[test]
    fn centering_puts_the_cell_in_the_middle_within_the_scene() {
        let g = grid(100, 100);
        let mut v = Viewport::new(QHD, cal(64));
        // 40 x 22 cells fit: the middle is 20 and 11 cells from the top-left.
        v.center_on(CellPos::new(50, 50), g);
        assert_eq!(v.pan(), CellPos::new(30, 39));
        v.center_on(CellPos::new(2, 99), g);
        assert_eq!(v.pan(), CellPos::new(0, 78));
        let mut v = turned(1);
        v.center_on(CellPos::new(50, 50), g);
        assert_eq!(v.pan(), CellPos::new(39, 30));
    }

    #[test]
    fn turns_go_round_both_ways() {
        let g = grid(100, 100);
        let mut v = Viewport::new(QHD, cal(64));
        v.turn_clockwise(g);
        assert_eq!(v.turn(), 1);
        v.turn_counterclockwise(g);
        v.turn_counterclockwise(g);
        assert_eq!(v.turn(), 3);
        for _ in 0..3 {
            v.turn_clockwise(g);
        }
        assert_eq!(v.turn(), 2);
    }

    #[test]
    fn map_on_its_side_sees_a_tall_screen() {
        assert_eq!(turned(0).view_size(), QHD);
        let side = ScreenSize {
            width_px: 1440,
            height_px: 2560,
        };
        assert_eq!(turned(1).view_size(), side);
        assert_eq!(turned(2).view_size(), QHD);
        assert_eq!(turned(3).view_size(), side);
        let v = turned(1);
        assert_eq!((v.visible_cols(), v.visible_rows()), (22, 40));
        assert_eq!(v.origin_px(grid(100, 100)), (16, 0));
    }

    #[test]
    fn turning_keeps_the_view_inside_the_scene() {
        let g = grid(100, 30);
        let mut v = Viewport::new(QHD, cal(64));
        v.pan_by(1000, 1000, g);
        assert_eq!(v.pan(), CellPos::new(60, 8));
        v.turn_clockwise(g);
        // On its side 22 columns and 40 rows fit: the 30 rows all show.
        assert_eq!(v.pan(), CellPos::new(60, 0));
    }

    #[test]
    fn arrows_follow_the_screen_when_turned() {
        let g = grid(100, 100);
        // Turned clockwise, the map's north points right on the screen.
        let mut v = turned(1);
        v.pan_by(10, 10, g);
        v.pan_on_screen(1, 0, g);
        assert_eq!(v.pan(), CellPos::new(10, 9));
        v.pan_on_screen(0, 1, g);
        assert_eq!(v.pan(), CellPos::new(11, 9));
        let mut v = turned(2);
        v.pan_by(10, 10, g);
        v.pan_on_screen(1, 1, g);
        assert_eq!(v.pan(), CellPos::new(9, 9));
        let mut v = turned(3);
        v.pan_by(10, 10, g);
        v.pan_on_screen(1, 0, g);
        assert_eq!(v.pan(), CellPos::new(10, 11));
        let mut v = turned(0);
        v.pan_by(10, 10, g);
        v.pan_on_screen(1, 0, g);
        assert_eq!(v.pan(), CellPos::new(11, 10));
    }

    #[test]
    fn cell_under_a_screen_pixel_follows_the_turn() {
        let g = grid(10, 5);
        // Not turned: the 10x5 scene is centered, cell (0, 0) at its top-left.
        let v = turned(0);
        let (ox, oy) = v.origin_px(g);
        assert_eq!(v.cell_at(ox, oy, g), Some(CellPos::new(0, 0)));
        // Turned clockwise: cell (0, 0) lies at the top-right of the scene on the screen.
        let v = turned(1);
        let (ox, oy) = v.origin_px(g);
        // In the turned frame the scene is 10 wide and 5 tall; on screen it is 5 wide.
        let right = 2560 - 1 - oy;
        assert_eq!(v.cell_at(right, ox, g), Some(CellPos::new(0, 0)));
        assert_eq!(v.cell_at(right - 64, ox, g), Some(CellPos::new(0, 1)));
        assert_eq!(v.cell_at(right, ox + 64, g), Some(CellPos::new(1, 0)));
        // Upside down: cell (0, 0) is at the bottom-right.
        let v = turned(2);
        let (ox, oy) = v.origin_px(g);
        assert_eq!(
            v.cell_at(2560 - 1 - ox, 1440 - 1 - oy, g),
            Some(CellPos::new(0, 0))
        );
    }

    proptest! {
        #[test]
        fn shown_cells_always_inside_scene_and_screen(
            cols in 1u32..=512, rows in 1u32..=512,
            w in 16u32..=7680, h in 16u32..=4320,
            px in 1.0f32..300.0, dx in -600i32..600, dy in -600i32..600,
        ) {
            let g = grid(cols, rows);
            let mut v = Viewport::new(ScreenSize { width_px: w, height_px: h }, Calibration::from_measured_px(px).unwrap());
            v.pan_by(dx, dy, g);
            let s = v.shown(g);
            prop_assert!(s.first.x + s.cols <= cols);
            prop_assert!(s.first.y + s.rows <= rows);
            let cell = v.calibration().cell_px();
            let (ox, oy) = v.origin_px(g);
            prop_assert!(ox + s.cols * cell <= w);
            prop_assert!(oy + s.rows * cell <= h);
            let lines = v.grid_lines(g);
            prop_assert!(lines.xs.iter().all(|&x| x < w));
            prop_assert!(lines.ys.iter().all(|&y| y < h));
        }
    }
}
