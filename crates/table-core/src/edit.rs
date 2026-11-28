//! The GM's drawing tools: which cells a stroke covers and what it paints there. The same
//! tools work in the editor and during a game.

use crate::grid::{CellPos, GridSize};
use crate::scene::{CellKind, Scene};

/// What a tool paints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Paint {
    #[default]
    Floor,
    Wall,
    /// A closed door.
    Door,
    /// Erases: the cell is outside the map again.
    Void,
}

impl Paint {
    #[must_use]
    pub const fn kind(self) -> CellKind {
        match self {
            Self::Floor => CellKind::Floor,
            Self::Wall => CellKind::Wall,
            Self::Door => CellKind::Door { open: false },
            Self::Void => CellKind::Void,
        }
    }
}

/// How a stroke picks cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    /// A round brush while the button is held.
    #[default]
    Brush,
    /// A filled rectangle from where the button went down to where it came up.
    Rect,
    /// A room: floor inside a rectangle, walls on its edge.
    Room,
    /// Every connected cell of the same kind as the clicked one.
    Fill,
}

/// Cells whose centers lie within `radius` cells of `center`'s center, inside the grid.
#[must_use]
pub fn brush_cells(grid: GridSize, center: CellPos, radius: u32) -> Vec<CellPos> {
    let r2 = u64::from(radius) * u64::from(radius);
    let mut cells = Vec::new();
    for y in center.y.saturating_sub(radius)..=center.y.saturating_add(radius) {
        for x in center.x.saturating_sub(radius)..=center.x.saturating_add(radius) {
            let d2 =
                u64::from(x.abs_diff(center.x)).pow(2) + u64::from(y.abs_diff(center.y)).pow(2);
            let pos = CellPos::new(x, y);
            if d2 <= r2 && grid.contains(pos) {
                cells.push(pos);
            }
        }
    }
    cells
}

/// Cells of the rectangle with corners `a` and `b` (both included), inside the grid.
#[must_use]
pub fn rect_cells(grid: GridSize, a: CellPos, b: CellPos) -> Vec<CellPos> {
    let (x0, x1) = (
        a.x.min(b.x),
        a.x.max(b.x).min(grid.cols().saturating_sub(1)),
    );
    let (y0, y1) = (
        a.y.min(b.y),
        a.y.max(b.y).min(grid.rows().saturating_sub(1)),
    );
    let mut cells = Vec::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            cells.push(CellPos::new(x, y));
        }
    }
    cells.retain(|&c| grid.contains(c));
    cells
}

/// The cells connected to `start` (sideways, not diagonally) that are the same kind of cell.
/// Doors count as one kind whether open or not.
#[must_use]
pub fn fill_cells(scene: &Scene, start: CellPos) -> Vec<CellPos> {
    let grid = scene.grid();
    let same = |kind: CellKind| std::mem::discriminant(&kind);
    let Some(first) = scene.cell(start) else {
        return Vec::new();
    };
    let target = same(first.kind);
    let cols = grid.cols() as usize;
    let mut seen = vec![false; cols * grid.rows() as usize];
    let at = |c: CellPos| c.y as usize * cols + c.x as usize;
    let mut stack = vec![start];
    seen[at(start)] = true;
    let mut cells = Vec::new();
    while let Some(c) = stack.pop() {
        cells.push(c);
        let neighbours = [
            c.x.checked_sub(1).map(|x| CellPos::new(x, c.y)),
            c.y.checked_sub(1).map(|y| CellPos::new(c.x, y)),
            Some(CellPos::new(c.x + 1, c.y)),
            Some(CellPos::new(c.x, c.y + 1)),
        ];
        for n in neighbours.into_iter().flatten() {
            if let Some(cell) = scene.cell(n)
                && !seen[at(n)]
                && same(cell.kind) == target
            {
                seen[at(n)] = true;
                stack.push(n);
            }
        }
    }
    cells
}

/// Paints the cells, keeping each cell's theme. Returns how many cells changed.
pub fn paint(scene: &mut Scene, cells: &[CellPos], what: Paint) -> usize {
    paint_look(scene, cells, what, 0)
}

/// Like [`paint`], also choosing which of the theme's textures the cells show.
pub fn paint_look(scene: &mut Scene, cells: &[CellPos], what: Paint, look: u8) -> usize {
    let kind = what.kind();
    let mut changed = 0;
    for &pos in cells {
        if let Some(mut cell) = scene.cell(pos)
            && (cell.kind != kind || cell.look != look)
        {
            cell.kind = kind;
            cell.look = look;
            // Inside the grid: the cell was just read from it.
            let _ = scene.set_cell(pos, cell);
            changed += 1;
        }
    }
    changed
}

/// Paints a room: walls on the rectangle's edge, floor inside. Returns how many cells changed.
pub fn paint_room(scene: &mut Scene, a: CellPos, b: CellPos) -> usize {
    let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
    let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
    let (walls, floor): (Vec<CellPos>, Vec<CellPos>) = rect_cells(scene.grid(), a, b)
        .into_iter()
        .partition(|c| c.x == x0 || c.x == x1 || c.y == y0 || c.y == y1);
    paint(scene, &walls, Paint::Wall) + paint(scene, &floor, Paint::Floor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Cell, ThemeId};

    fn grid(cols: u32, rows: u32) -> GridSize {
        GridSize::new(cols, rows).unwrap()
    }

    fn p(x: u32, y: u32) -> CellPos {
        CellPos::new(x, y)
    }

    fn kind(scene: &Scene, x: u32, y: u32) -> CellKind {
        scene.cell(p(x, y)).unwrap().kind
    }

    fn sorted(mut cells: Vec<CellPos>) -> Vec<CellPos> {
        cells.sort_unstable_by_key(|c| (c.y, c.x));
        cells
    }

    #[test]
    fn brush_of_radius_zero_is_one_cell() {
        assert_eq!(brush_cells(grid(5, 5), p(2, 2), 0), vec![p(2, 2)]);
    }

    #[test]
    fn brush_is_round_and_clipped() {
        let cells = brush_cells(grid(5, 5), p(2, 2), 1);
        assert_eq!(cells.len(), 5, "a plus sign: {cells:?}");
        assert!(!cells.contains(&p(1, 1)));
        let corner = brush_cells(grid(5, 5), p(0, 0), 2);
        assert!(corner.iter().all(|c| c.x < 5 && c.y < 5));
        assert_eq!(corner.len(), 6);
    }

    #[test]
    fn rect_covers_both_corners_either_way_round() {
        let a = sorted(rect_cells(grid(10, 10), p(1, 2), p(3, 3)));
        let b = sorted(rect_cells(grid(10, 10), p(3, 3), p(1, 2)));
        assert_eq!(a, b);
        assert_eq!(a.len(), 6);
        assert_eq!(a[0], p(1, 2));
        assert_eq!(a[5], p(3, 3));
    }

    #[test]
    fn paint_look_sets_the_material_and_counts_a_new_look_as_a_change() {
        let mut s = Scene::new("t", grid(4, 4), ThemeId(0));
        assert_eq!(paint_look(&mut s, &[p(1, 1), p(2, 1)], Paint::Void, 2), 2);
        let c = s.cell(p(1, 1)).unwrap();
        assert_eq!((c.kind, c.look), (CellKind::Void, 2));
        assert_eq!(paint_look(&mut s, &[p(1, 1)], Paint::Void, 2), 0, "same");
        assert_eq!(
            paint_look(&mut s, &[p(1, 1)], Paint::Void, 1),
            1,
            "new look"
        );
        assert_eq!(paint(&mut s, &[p(1, 1)], Paint::Void), 1, "back to default");
        assert_eq!(s.cell(p(1, 1)).unwrap().look, 0);
    }

    #[test]
    fn cells_saved_before_looks_existed_load_with_the_default_look() {
        let c: Cell = ron::from_str("(kind: Floor, theme: (1))").unwrap();
        assert_eq!(c.look, 0);
    }

    #[test]
    fn rect_is_clipped_to_the_grid() {
        let cells = rect_cells(grid(4, 4), p(2, 2), p(9, 9));
        assert_eq!(cells.len(), 4);
    }

    #[test]
    fn paint_keeps_the_theme_and_counts_changes() {
        let mut s = Scene::new("t", grid(4, 4), ThemeId(0));
        s.set_cell(
            p(1, 1),
            Cell {
                kind: CellKind::Floor,
                theme: ThemeId(2),
                look: 0,
            },
        )
        .unwrap();
        let changed = paint(&mut s, &[p(1, 1), p(2, 1)], Paint::Wall);
        assert_eq!(changed, 2);
        assert_eq!(
            s.cell(p(1, 1)).unwrap(),
            Cell {
                kind: CellKind::Wall,
                theme: ThemeId(2),
                look: 0,
            }
        );
        assert_eq!(paint(&mut s, &[p(1, 1)], Paint::Wall), 0, "already a wall");
        assert_eq!(paint(&mut s, &[p(3, 3)], Paint::Door), 1);
        assert_eq!(kind(&s, 3, 3), CellKind::Door { open: false });
        assert_eq!(paint(&mut s, &[p(1, 1)], Paint::Void), 1);
        assert_eq!(kind(&s, 1, 1), CellKind::Void);
    }

    #[test]
    fn room_has_walls_on_the_edge_and_floor_inside() {
        let mut s = Scene::new("t", grid(8, 8), ThemeId(0));
        let changed = paint_room(&mut s, p(5, 5), p(1, 1));
        assert_eq!(changed, 25);
        for y in 1..=5 {
            for x in 1..=5 {
                let edge = x == 1 || x == 5 || y == 1 || y == 5;
                let want = if edge {
                    CellKind::Wall
                } else {
                    CellKind::Floor
                };
                assert_eq!(kind(&s, x, y), want, "{x},{y}");
            }
        }
        assert_eq!(kind(&s, 0, 0), CellKind::Void);
    }

    #[test]
    fn thin_room_is_all_wall() {
        let mut s = Scene::new("t", grid(8, 8), ThemeId(0));
        paint_room(&mut s, p(1, 1), p(4, 2));
        assert!(
            (1..=4).all(|x| kind(&s, x, 1) == CellKind::Wall && kind(&s, x, 2) == CellKind::Wall)
        );
    }

    #[test]
    fn fill_stops_at_other_kinds() {
        let mut s = Scene::new("t", grid(6, 4), ThemeId(0));
        // A wall column at x = 2 splits the floor in two.
        let left = rect_cells(grid(6, 4), p(0, 0), p(5, 3));
        paint(&mut s, &left, Paint::Floor);
        paint(
            &mut s,
            &rect_cells(grid(6, 4), p(2, 0), p(2, 3)),
            Paint::Wall,
        );
        let region = fill_cells(&s, p(0, 0));
        assert_eq!(region.len(), 8);
        assert!(region.iter().all(|c| c.x < 2));
        assert_eq!(fill_cells(&s, p(2, 1)).len(), 4, "the wall itself");
    }

    #[test]
    fn fill_does_not_leak_diagonally() {
        let mut s = Scene::new("t", grid(3, 3), ThemeId(0));
        paint(&mut s, &[p(0, 0), p(1, 1), p(2, 2)], Paint::Floor);
        assert_eq!(fill_cells(&s, p(0, 0)), vec![p(0, 0)]);
    }

    #[test]
    fn fill_treats_open_and_closed_doors_alike() {
        let mut s = Scene::new("t", grid(3, 1), ThemeId(0));
        paint(&mut s, &[p(0, 0), p(1, 0)], Paint::Door);
        s.toggle_door(p(1, 0)).unwrap();
        assert_eq!(fill_cells(&s, p(0, 0)).len(), 2);
    }

    #[test]
    fn fill_outside_the_grid_is_empty() {
        let s = Scene::new("t", grid(3, 3), ThemeId(0));
        assert_eq!(fill_cells(&s, p(7, 7)), Vec::new());
    }
}
