//! The GM's drawing tools: which cells a stroke covers and what it paints there. The same
//! tools work in the editor and during a game.

use crate::grid::{CellPos, GridSize};
use crate::scene::{Cell, CellKind, GateSide, Scene};

/// Cells already touched while the cut brush is held.
#[derive(Debug, Default)]
pub struct CutStroke {
    visited: std::collections::HashSet<CellPos>,
}

impl CutStroke {
    pub fn reset(&mut self) {
        self.visited.clear();
    }

    /// Cut the first visible surface once per cell in this stroke.
    pub fn apply(&mut self, scene: &mut Scene, cells: &[CellPos]) -> bool {
        use crate::render::TavernView;
        use crate::scene::{BalconyMark, RoofEdit};
        let mut fresh = cells
            .iter()
            .copied()
            .filter(|pos| self.visited.insert(*pos))
            .peekable();
        if fresh.peek().is_none() || scene.adjacent_floor(false).is_none() {
            return false;
        }
        let view = TavernView::new(scene, scene.active_floor());
        let mut edits = Vec::new();
        for pos in fresh {
            if view.roof_at(pos) {
                edits.push((pos, Some(view.source_floor(pos))));
            } else if scene
                .cell(pos)
                .is_some_and(|cell| cell.kind == CellKind::Floor)
                && !scene.balcony().get(&pos).is_some_and(|mark| mark.opening)
            {
                edits.push((pos, None));
            }
        }
        let changed = !edits.is_empty();
        for (pos, roof) in edits {
            if let Some(owner) = roof {
                scene.edit_roof(owner, pos, RoofEdit::RemoveCell);
            } else {
                scene.set_balcony_mark(pos, BalconyMark::FloorOpening, true);
            }
        }
        changed
    }
}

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
            Self::Door => CellKind::Door {
                open: false,
                secret: false,
            },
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
    /// A line through points clicked one after another: each click joins the last point.
    Line,
}

/// The brush radius a material is drawn with: walls and doors always go one cell at a time.
#[must_use]
pub const fn brush_radius(what: Paint, brush: u32) -> u32 {
    match what {
        Paint::Wall | Paint::Door => 0,
        Paint::Floor | Paint::Void => brush,
    }
}

/// Cells from `a` to `b` in order, each one beside the last (never only corner to corner),
/// so a wall drawn this way has no gaps light could slip through.
#[must_use]
pub fn line_cells(a: CellPos, b: CellPos) -> Vec<CellPos> {
    let (dx, dy) = (u64::from(a.x.abs_diff(b.x)), u64::from(a.y.abs_diff(b.y)));
    let step = |from: u32, to: u32| if to > from { from + 1 } else { from - 1 };
    let mut cells = vec![a];
    let (mut c, mut steps_x, mut steps_y) = (a, 0, 0);
    while c != b {
        // Step along whichever axis keeps the cell centers nearest the true line.
        if steps_y == dy || (steps_x < dx && (1 + 2 * steps_x) * dy < (1 + 2 * steps_y) * dx) {
            c = CellPos::new(step(c.x, b.x), c.y);
            steps_x += 1;
        } else {
            c = CellPos::new(c.x, step(c.y, b.y));
            steps_y += 1;
        }
        cells.push(c);
    }
    cells
}

/// The edge of the rectangle with corners `a` and `b`, inside the grid: empty inside.
#[must_use]
pub fn rect_edge(grid: GridSize, a: CellPos, b: CellPos) -> Vec<CellPos> {
    // The edge of the part inside the grid, so a corner past it still gets that side.
    let (x0, x1) = (a.x.min(b.x), a.x.max(b.x).min(grid.cols() - 1));
    let (y0, y1) = (a.y.min(b.y), a.y.max(b.y).min(grid.rows() - 1));
    rect_cells(grid, a, b)
        .into_iter()
        .filter(|c| c.x == x0 || c.x == x1 || c.y == y0 || c.y == y1)
        .collect()
}

/// Cells a two-point stroke from `a` to `b` paints with `tool`: a rectangle of walls is
/// empty inside, a line joins the points, a room is the whole rectangle.
#[must_use]
pub fn stroke_cells(
    grid: GridSize,
    tool: Tool,
    what: Paint,
    a: CellPos,
    b: CellPos,
) -> Vec<CellPos> {
    match tool {
        // A door is one door, however far the stroke went.
        Tool::Rect | Tool::Line if what == Paint::Door => {
            [b].into_iter().filter(|&c| grid.contains(c)).collect()
        }
        Tool::Rect if what == Paint::Wall => rect_edge(grid, a, b),
        Tool::Rect | Tool::Room => rect_cells(grid, a, b),
        Tool::Line => line_cells(a, b)
            .into_iter()
            .filter(|&c| grid.contains(c))
            .collect(),
        Tool::Brush | Tool::Fill => [b].into_iter().filter(|&c| grid.contains(c)).collect(),
    }
}

/// Cells the brush covers when dragged from `from` (the last frame's cell) to `to`: the brush
/// at every cell between them, so a fast mouse leaves no gaps.
#[must_use]
pub fn drag_cells(grid: GridSize, from: Option<CellPos>, to: CellPos, radius: u32) -> Vec<CellPos> {
    let Some(from) = from else {
        return brush_cells(grid, to, radius);
    };
    let mut seen = std::collections::HashSet::new();
    line_cells(from, to)
        .into_iter()
        .flat_map(|c| brush_cells(grid, c, radius))
        .filter(|&c| seen.insert(c))
        .collect()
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

/// Like [`fill_cells`], but gives up past `max` cells: a preview need not flood a huge map.
#[must_use]
pub fn fill_cells_up_to(scene: &Scene, start: CellPos, max: usize) -> Option<Vec<CellPos>> {
    let grid = scene.grid();
    let same = |kind: CellKind| std::mem::discriminant(&kind);
    let Some(first) = scene.cell(start) else {
        return Some(Vec::new());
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
        if cells.len() > max {
            return None;
        }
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
    Some(cells)
}

/// The cells connected to `start` (sideways, not diagonally) that are the same kind of cell.
/// Doors count as one kind whether open or not.
#[must_use]
pub fn fill_cells(scene: &Scene, start: CellPos) -> Vec<CellPos> {
    fill_cells_up_to(scene, start, usize::MAX).unwrap_or_default()
}

/// Paints the cells, keeping each cell's theme. Returns how many cells changed.
pub fn paint(scene: &mut Scene, cells: &[CellPos], what: Paint) -> usize {
    paint_look(scene, cells, what, 0)
}

/// Like [`paint`], also choosing which of the theme's textures the cells show.
pub fn paint_look(scene: &mut Scene, cells: &[CellPos], what: Paint, look: u8) -> usize {
    paint_material(scene, cells, what, None, look)
}

/// Paints a material by its pack slot, or keeps the old theme if no slot was selected.
pub fn paint_material(
    scene: &mut Scene,
    cells: &[CellPos],
    what: Paint,
    theme: Option<crate::scene::ThemeId>,
    look: u8,
) -> usize {
    let mut changed = 0;
    for &pos in cells {
        if let Some(old) = scene.cell(pos) {
            let cell = Cell {
                kind: what.kind(),
                theme: theme.unwrap_or(old.theme),
                look,
            };
            let sealed = what == Paint::Floor
                && scene.set_balcony_mark(pos, crate::scene::BalconyMark::FloorOpening, false);
            if old != cell || sealed {
                let _ = scene.set_cell(pos, cell);
                changed += 1;
            }
        }
    }
    changed
}

/// Paints a room: walls on the rectangle's edge, floor inside. Returns how many cells changed.
pub fn paint_room(scene: &mut Scene, a: CellPos, b: CellPos) -> usize {
    paint_room_materials(scene, a, b, (None, 0), (None, 0))
}

/// Paints the walls and the floor of a room using their independently selected materials.
pub fn paint_room_materials(
    scene: &mut Scene,
    a: CellPos,
    b: CellPos,
    wall: (Option<crate::scene::ThemeId>, u8),
    ground: (Option<crate::scene::ThemeId>, u8),
) -> usize {
    let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
    let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
    let (walls, floor): (Vec<CellPos>, Vec<CellPos>) = rect_cells(scene.grid(), a, b)
        .into_iter()
        .partition(|c| c.x == x0 || c.x == x1 || c.y == y0 || c.y == y1);
    paint_material(scene, &walls, Paint::Wall, wall.0, wall.1)
        + paint_material(scene, &floor, Paint::Floor, ground.0, ground.1)
}

/// The room `start` lies in: connected floor and ground up to walls and doors. With
/// `with_walls` the walls and doors round it come too, so revealing a room shows its walls.
/// A click on a wall or a door is no room.
#[must_use]
pub fn room_cells(scene: &Scene, start: CellPos, with_walls: bool) -> Vec<CellPos> {
    let grid = scene.grid();
    let open = |c: CellPos| {
        scene
            .cell(c)
            .is_some_and(|cell| matches!(cell.kind, CellKind::Floor | CellKind::Void))
    };
    if !open(start) {
        return Vec::new();
    }
    let cols = grid.cols() as usize;
    let at = |c: CellPos| c.y as usize * cols + c.x as usize;
    let mut seen = vec![false; cols * grid.rows() as usize];
    seen[at(start)] = true;
    let mut stack = vec![start];
    let mut cells = Vec::new();
    let mut edge = Vec::new();
    while let Some(c) = stack.pop() {
        cells.push(c);
        for dy in -1_i64..=1 {
            for dx in -1_i64..=1 {
                let (Ok(x), Ok(y)) = (
                    u32::try_from(i64::from(c.x) + dx),
                    u32::try_from(i64::from(c.y) + dy),
                ) else {
                    continue;
                };
                let n = CellPos::new(x, y);
                if (dx == 0 && dy == 0) || !grid.contains(n) || seen[at(n)] {
                    continue;
                }
                let side = dx == 0 || dy == 0;
                if open(n) {
                    // The room spreads sideways only, never through a gap between corners.
                    if side {
                        seen[at(n)] = true;
                        stack.push(n);
                    }
                } else {
                    seen[at(n)] = true;
                    edge.push(n);
                }
            }
        }
    }
    if with_walls {
        cells.extend(edge);
    }
    cells
}

/// Puts a closed door into a wall (or turns a door plain or secret). Anything but a wall or
/// a door is left alone. Returns whether the cell is now that door.
pub fn place_door(scene: &mut Scene, pos: CellPos, secret: bool) -> bool {
    let Some(mut cell) = scene.cell(pos) else {
        return false;
    };
    let open = match cell.kind {
        CellKind::Wall => false,
        CellKind::Door { open, .. } => open,
        _ => return false,
    };
    if !matches!(cell.kind, CellKind::Door { .. }) {
        cell.look = 0;
    }
    cell.kind = CellKind::Door { open, secret };
    // Inside the grid: the cell was just read from it.
    scene.set_cell(pos, cell).is_ok()
}

/// Replaces a wall cell with a window that passes light and blocks movement.
pub fn place_window(scene: &mut Scene, pos: CellPos) -> bool {
    place_opening(scene, pos, CellKind::Window)
}

/// Replaces a wall cell with a closed gate that can be opened like a door.
pub fn place_gate(scene: &mut Scene, pos: CellPos) -> bool {
    if !scene
        .cell(pos)
        .is_some_and(|cell| cell.kind == CellKind::Wall)
    {
        return false;
    }
    let order = match crate::walls::wall_axis(scene, pos) {
        crate::walls::WallAxis::Horizontal => [
            GateSide::East,
            GateSide::West,
            GateSide::South,
            GateSide::North,
        ],
        crate::walls::WallAxis::Vertical => [
            GateSide::South,
            GateSide::North,
            GateSide::East,
            GateSide::West,
        ],
    };
    let Some((toward, partner)) = order.into_iter().find_map(|side| {
        let next = side.neighbor(pos)?;
        scene
            .cell(next)
            .is_some_and(|cell| cell.kind == CellKind::Wall)
            .then_some((side, next))
    }) else {
        return false;
    };
    place_opening(
        scene,
        pos,
        CellKind::GateLeaf {
            open: false,
            toward,
        },
    ) && place_opening(
        scene,
        partner,
        CellKind::GateLeaf {
            open: false,
            toward: toward.opposite(),
        },
    )
}

/// Opens a jagged gap in a solid wall.
pub fn breach_wall(scene: &mut Scene, pos: CellPos) -> bool {
    place_opening(scene, pos, CellKind::Breach)
}

fn place_opening(scene: &mut Scene, pos: CellPos, kind: CellKind) -> bool {
    let Some(cell) = scene.cell(pos).filter(|cell| cell.kind == CellKind::Wall) else {
        return false;
    };
    scene
        .set_cell(
            pos,
            Cell {
                kind,
                look: if kind == CellKind::Window {
                    cell.look
                } else {
                    0
                },
                ..cell
            },
        )
        .is_ok()
}

/// Walls and their openings among `cells` become floor. Returns how many changed.
pub fn remove_walls(scene: &mut Scene, cells: &[CellPos]) -> usize {
    let walls: Vec<CellPos> = cells
        .iter()
        .copied()
        .filter(|&c| scene.cell(c).is_some_and(|cell| cell.kind.is_partition()))
        .collect();
    paint(scene, &walls, Paint::Floor)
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
        assert_eq!(
            kind(&s, 3, 3),
            CellKind::Door {
                open: false,
                secret: false
            }
        );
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

    #[test]
    fn walls_and_doors_are_drawn_one_cell_at_a_time() {
        assert_eq!(brush_radius(Paint::Wall, 3), 0);
        assert_eq!(brush_radius(Paint::Door, 2), 0);
        assert_eq!(brush_radius(Paint::Floor, 2), 2);
        assert_eq!(brush_radius(Paint::Void, 1), 1);
    }

    fn side_by_side(cells: &[CellPos]) -> bool {
        cells
            .windows(2)
            .all(|w| w[0].x.abs_diff(w[1].x) + w[0].y.abs_diff(w[1].y) == 1)
    }

    #[test]
    fn a_line_goes_cell_by_cell_from_end_to_end() {
        let line = line_cells(p(1, 1), p(6, 3));
        assert_eq!(line.first(), Some(&p(1, 1)));
        assert_eq!(line.last(), Some(&p(6, 3)));
        assert!(side_by_side(&line), "{line:?}");
        // As short as a gapless line can be.
        assert_eq!(line.len(), 5 + 2 + 1);
        let back = line_cells(p(6, 3), p(1, 1));
        assert_eq!(sorted(back), sorted(line));
        assert_eq!(line_cells(p(2, 2), p(2, 2)), vec![p(2, 2)]);
        let straight = line_cells(p(0, 4), p(0, 0));
        assert_eq!(straight, vec![p(0, 4), p(0, 3), p(0, 2), p(0, 1), p(0, 0)]);
    }

    #[test]
    fn a_diagonal_line_stays_close_to_the_diagonal() {
        let line = line_cells(p(0, 0), p(4, 4));
        assert!(side_by_side(&line));
        assert!(line.iter().all(|c| c.x.abs_diff(c.y) <= 1), "{line:?}");
    }

    #[test]
    fn a_rectangle_edge_is_empty_inside() {
        let edge = sorted(rect_edge(grid(10, 10), p(5, 4), p(1, 1)));
        assert_eq!(edge.len(), 2 * 5 + 2 * 2);
        assert!(!edge.contains(&p(2, 2)));
        assert!(edge.contains(&p(1, 1)) && edge.contains(&p(5, 4)));
        assert_eq!(rect_edge(grid(10, 10), p(3, 3), p(3, 3)), vec![p(3, 3)]);
        let thin = sorted(rect_edge(grid(10, 10), p(1, 1), p(1, 4)));
        assert_eq!(thin, vec![p(1, 1), p(1, 2), p(1, 3), p(1, 4)], "no doubles");
        let clipped = rect_edge(grid(4, 4), p(1, 1), p(8, 8));
        assert!(clipped.iter().all(|c| c.x < 4 && c.y < 4));
    }

    #[test]
    fn strokes_of_walls_are_hollow_and_lines_join_the_points() {
        let g = grid(10, 10);
        assert_eq!(
            sorted(stroke_cells(g, Tool::Rect, Paint::Wall, p(1, 1), p(4, 4))),
            sorted(rect_edge(g, p(1, 1), p(4, 4)))
        );
        assert_eq!(
            sorted(stroke_cells(g, Tool::Rect, Paint::Floor, p(1, 1), p(4, 4))),
            sorted(rect_cells(g, p(1, 1), p(4, 4)))
        );
        assert_eq!(
            sorted(stroke_cells(g, Tool::Room, Paint::Floor, p(1, 1), p(4, 4))),
            sorted(rect_cells(g, p(1, 1), p(4, 4)))
        );
        assert_eq!(
            stroke_cells(g, Tool::Line, Paint::Wall, p(1, 1), p(4, 2)),
            line_cells(p(1, 1), p(4, 2))
        );
    }

    #[test]
    fn a_door_stroke_is_one_door() {
        let g = grid(10, 10);
        for tool in [Tool::Rect, Tool::Line, Tool::Room] {
            if tool == Tool::Room {
                continue;
            }
            assert_eq!(
                stroke_cells(g, tool, Paint::Door, p(1, 1), p(5, 3)),
                vec![p(5, 3)],
                "{tool:?}"
            );
        }
    }

    #[test]
    fn a_fill_preview_gives_up_on_huge_regions() {
        let s = Scene::new("t", grid(20, 20), ThemeId(0));
        let all = fill_cells(&s, p(3, 3));
        assert_eq!(fill_cells_up_to(&s, p(3, 3), 1000), Some(all));
        assert_eq!(fill_cells_up_to(&s, p(3, 3), 399), None);
        assert_eq!(
            fill_cells_up_to(&s, p(3, 3), 400).map(|c| c.len()),
            Some(400)
        );
    }

    #[test]
    fn a_fast_drag_leaves_no_gaps() {
        let g = grid(10, 10);
        let cells = drag_cells(g, Some(p(1, 1)), p(7, 1), 0);
        assert_eq!(sorted(cells), (1..=7).map(|x| p(x, 1)).collect::<Vec<_>>());
        assert_eq!(drag_cells(g, None, p(3, 3), 0), vec![p(3, 3)]);
        let wide = drag_cells(g, Some(p(2, 5)), p(4, 5), 1);
        for x in 2..=4 {
            assert!(
                wide.contains(&p(x, 4)) && wide.contains(&p(x, 6)),
                "{wide:?}"
            );
        }
        let mut unique = wide.clone();
        unique.sort_unstable_by_key(|c| (c.y, c.x));
        unique.dedup();
        assert_eq!(unique.len(), wide.len(), "each cell once");
    }

    fn room_map(rows: &[&str]) -> Scene {
        let h = u32::try_from(rows.len()).unwrap();
        let w = u32::try_from(rows[0].len()).unwrap();
        let mut s = Scene::new("t", grid(w, h), ThemeId(0));
        for (y, row) in (0..).zip(rows) {
            for (x, ch) in (0..).zip(row.chars()) {
                let kind = match ch {
                    '#' => CellKind::Wall,
                    'D' => CellKind::Door {
                        open: false,
                        secret: false,
                    },
                    ' ' => CellKind::Void,
                    _ => CellKind::Floor,
                };
                s.set_cell(
                    p(x, y),
                    Cell {
                        kind,
                        theme: ThemeId(0),
                        look: 0,
                    },
                )
                .unwrap();
            }
        }
        s
    }

    #[test]
    fn a_room_ends_at_its_walls_and_doors() {
        let s = room_map(&["#######", "#..#..#", "#..D..#", "#..#..#", "#######"]);
        let inside = sorted(room_cells(&s, p(1, 1), false));
        assert_eq!(inside.len(), 6, "{inside:?}");
        assert!(inside.iter().all(|c| c.x < 3));
        let with_walls = room_cells(&s, p(1, 1), true);
        assert!(
            with_walls.contains(&p(0, 0)),
            "corner wall shows with the room"
        );
        assert!(with_walls.contains(&p(3, 2)), "the door shows too");
        assert!(!with_walls.contains(&p(4, 2)), "the next room stays hidden");
    }

    #[test]
    fn a_click_on_a_wall_is_no_room() {
        let s = room_map(&["###", "#.#", "###"]);
        assert_eq!(room_cells(&s, p(0, 0), true), []);
    }

    #[test]
    fn a_door_goes_only_into_a_wall() {
        let mut s = room_map(&["#####", "#...#", "#####"]);
        assert!(!place_door(&mut s, p(2, 1), false), "not into the floor");
        assert_eq!(kind(&s, 2, 1), CellKind::Floor);
        assert!(place_door(&mut s, p(2, 0), true));
        assert_eq!(
            kind(&s, 2, 0),
            CellKind::Door {
                open: false,
                secret: true
            }
        );
        assert!(
            place_door(&mut s, p(2, 0), false),
            "a secret door can become plain"
        );
        assert_eq!(
            kind(&s, 2, 0),
            CellKind::Door {
                open: false,
                secret: false
            }
        );
    }

    #[test]
    fn removing_walls_leaves_floor_and_spares_everything_else() {
        let mut s = room_map(&["#D#", "#. ", "###"]);
        let all: Vec<CellPos> = rect_cells(grid(3, 3), p(0, 0), p(2, 2));
        assert_eq!(remove_walls(&mut s, &all), 7);
        assert_eq!(kind(&s, 1, 0), CellKind::Floor, "the door went too");
        assert_eq!(kind(&s, 2, 1), CellKind::Void, "ground outside stays");
        assert_eq!(remove_walls(&mut s, &all), 0);
    }
}
