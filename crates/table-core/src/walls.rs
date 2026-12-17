//! A thin dark line along the walls, on the floor side, so walls stand out from the floor
//! the same way props do. Walls that touch share one contour: the line runs only where a wall
//! meets something that is not a wall.

mod masonry;
use crate::grid::CellPos;
use crate::scene::GateSide;
use crate::scene::{CellKind, Scene};
pub use masonry::Masonry;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WallAxis {
    Horizontal,
    Vertical,
}

/// Chooses the direction of the adjoining run. Junctions use the stronger axis.
#[must_use]
pub fn wall_axis(scene: &Scene, pos: CellPos) -> WallAxis {
    if let Some(opening) = scene
        .wall_geometry()
        .get(&pos)
        .and_then(|wall| wall.opening)
    {
        return opening.axis;
    }
    let connected = |side: GateSide| {
        side.neighbor(pos)
            .and_then(|next| scene.cell(next))
            .is_some_and(|cell| cell.kind.is_partition())
    };
    let count = |sides: [GateSide; 2]| sides.into_iter().filter(|&side| connected(side)).count();
    if count([GateSide::North, GateSide::South]) > count([GateSide::East, GateSide::West]) {
        WallAxis::Vertical
    } else {
        WallAxis::Horizontal
    }
}

/// Position in the repeated wall tile after turning its grain for a vertical run.
#[must_use]
pub fn wall_sample(scene: &Scene, pos: CellPos, kind: CellKind) -> (CellPos, bool) {
    if kind == CellKind::Wall && wall_axis(scene, pos) == WallAxis::Vertical {
        (
            CellPos::new(pos.y, scene.grid().cols().saturating_sub(pos.x + 1)),
            true,
        )
    } else {
        (pos, false)
    }
}

/// Small masonry fragments at the edges of the walkable breach.
#[must_use]
pub fn breach_rubble(scene: &Scene, pos: CellPos) -> [Strip; 4] {
    let vertical = wall_axis(scene, pos) == WallAxis::Vertical;
    [
        (-0.39, -0.02, 0.21, 0.37),
        (-0.26, 0.21, 0.19, 0.19),
        (0.25, -0.14, 0.23, 0.21),
        (0.38, 0.02, 0.23, 0.34),
    ]
    .map(|(x, y, w, h)| {
        if vertical {
            Strip {
                left: y,
                top: x,
                width: h,
                height: w,
            }
        } else {
            Strip {
                left: x,
                top: y,
                width: w,
                height: h,
            }
        }
    })
}
/// Thickness of the wall line, in cells (4 px of a 64 px cell, like the prop outline).
pub const WALL_LINE: f32 = 4.0 / 64.0;

/// A rectangle of the line, in cells: `left` and `top` count from the scene's top-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strip {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

/// The wall line of a scene, `thickness` cells wide, as few strips as possible.
#[must_use]
pub fn wall_outline(scene: &Scene, thickness: f32) -> Vec<Strip> {
    let grid = scene.grid();
    wall_outline_region(scene, thickness, 0..grid.cols(), 0..grid.rows())
}

/// Outlines only walls accepted by the projection, including at cutaway boundaries.
#[must_use]
pub fn wall_outline_visible(
    scene: &Scene,
    thickness: f32,
    visible: impl Fn(CellPos) -> bool,
) -> Vec<Strip> {
    let grid = scene.grid();
    wall_outline_in(scene, thickness, 0..grid.cols(), 0..grid.rows(), visible)
}

/// Outlines walls in the given cell ranges, consulting neighbours across their edges.
#[must_use]
pub fn wall_outline_region(
    scene: &Scene,
    thickness: f32,
    xs: std::ops::Range<u32>,
    ys: std::ops::Range<u32>,
) -> Vec<Strip> {
    wall_outline_in(scene, thickness, xs, ys, |_| true)
}

fn wall_outline_in(
    scene: &Scene,
    thickness: f32,
    xs: std::ops::Range<u32>,
    ys: std::ops::Range<u32>,
    visible: impl Fn(CellPos) -> bool,
) -> Vec<Strip> {
    let grid = scene.grid();
    let (cols, rows) = (i64::from(grid.cols()), i64::from(grid.rows()));
    let x0 = i64::from(xs.start);
    let x1 = i64::from(xs.end).min(cols);
    let y0 = i64::from(ys.start);
    let y1 = i64::from(ys.end).min(rows);
    let inside = |x: i64, y: i64| x >= 0 && y >= 0 && x < cols && y < rows;
    let wall = |x: i64, y: i64| {
        let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
            return false;
        };
        let pos = CellPos::new(x, y);
        scene.cell(pos).is_some_and(|c| c.kind == CellKind::Wall) && visible(pos)
    };
    // A wall side gets the line when the cell beyond it is inside the scene and not a wall.
    let open = |x: i64, y: i64| inside(x, y) && !wall(x, y);
    let straight = |x: i64, y: i64| {
        wall(x, y)
            && (scene.wall_geometry().is_empty()
                || u32::try_from(x)
                    .ok()
                    .zip(u32::try_from(y).ok())
                    .is_some_and(|(x, y)| {
                        let p = CellPos::new(x, y);
                        crate::construction::WallTrim::at(scene, p, &visible).is_none()
                            && Masonry::at(scene, p, &visible).is_none()
                    }))
    };
    let t = thickness;
    let mut strips = Vec::new();
    // Above and below walls: runs along each row. A run's end reaches past the wall's
    // corner when the corner is outside (nothing beside the wall on either side there), so
    // the line turns the corner without a gap.
    for dy in [-1_i64, 1] {
        for y in y0..y1 {
            let mut x = x0;
            while x < x1 {
                if !(straight(x, y) && open(x, y + dy)) {
                    x += 1;
                    continue;
                }
                let start = x;
                while x < x1 && straight(x, y) && open(x, y + dy) {
                    x += 1;
                }
                let reach = |side: i64| open(side, y) && open(side, y + dy);
                let before = if reach(start - 1) { t } else { 0.0 };
                let after = if reach(x) { t } else { 0.0 };
                #[allow(clippy::cast_precision_loss)]
                strips.push(Strip {
                    left: start as f32 - before,
                    top: if dy < 0 { y as f32 - t } else { (y + 1) as f32 },
                    width: (x - start) as f32 + before + after,
                    height: t,
                });
            }
        }
    }
    // Left and right of walls: runs along each column, ending at the wall's ends.
    for dx in [-1_i64, 1] {
        for x in x0..x1 {
            let mut y = y0;
            while y < y1 {
                if !(straight(x, y) && open(x + dx, y)) {
                    y += 1;
                    continue;
                }
                let start = y;
                while y < y1 && straight(x, y) && open(x + dx, y) {
                    y += 1;
                }
                #[allow(clippy::cast_precision_loss)]
                strips.push(Strip {
                    left: if dx < 0 { x as f32 - t } else { (x + 1) as f32 },
                    top: start as f32,
                    width: t,
                    height: (y - start) as f32,
                });
            }
        }
    }
    strips
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::GridSize;
    use crate::scene::{Cell, ThemeId};

    const T: f32 = 0.1;

    /// A floor scene with walls where the picture has `#`.
    fn scene(rows: &[&str]) -> Scene {
        let cols = u32::try_from(rows[0].len()).unwrap();
        let grid = GridSize::new(cols, u32::try_from(rows.len()).unwrap()).unwrap();
        let mut s = Scene::new("test", grid, ThemeId(0));
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                let kind = if ch == '#' {
                    CellKind::Wall
                } else {
                    CellKind::Floor
                };
                let pos = CellPos::new(u32::try_from(x).unwrap(), u32::try_from(y).unwrap());
                s.set_cell(
                    pos,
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

    fn strip(left: f32, top: f32, width: f32, height: f32) -> Strip {
        Strip {
            left,
            top,
            width,
            height,
        }
    }

    fn close(a: &Strip, b: &Strip) -> bool {
        [
            a.left - b.left,
            a.top - b.top,
            a.width - b.width,
            a.height - b.height,
        ]
        .iter()
        .all(|d| d.abs() < 1e-5)
    }

    fn assert_strips(mut got: Vec<Strip>, want: &[Strip]) {
        assert_eq!(got.len(), want.len(), "{got:?}");
        for w in want {
            let i = got.iter().position(|g| close(g, w));
            assert!(i.is_some(), "missing {w:?} in {got:?}");
            got.remove(i.unwrap());
        }
    }

    /// Area a strip covers inside cell (x, y).
    fn overlap(strip: &Strip, x: f32, y: f32) -> f32 {
        let across = (strip.left + strip.width).min(x + 1.0) - strip.left.max(x);
        let down = (strip.top + strip.height).min(y + 1.0) - strip.top.max(y);
        across.max(0.0) * down.max(0.0)
    }

    #[test]
    fn no_walls_no_line() {
        assert_eq!(wall_outline(&scene(&["...", "..."]), T), Vec::new());
    }

    #[test]
    fn single_wall_is_framed_on_the_floor_side() {
        let got = wall_outline(&scene(&["...", ".#.", "..."]), T);
        assert_strips(
            got,
            &[
                strip(1.0 - T, 1.0 - T, 1.0 + 2.0 * T, T),
                strip(1.0 - T, 2.0, 1.0 + 2.0 * T, T),
                strip(1.0 - T, 1.0, T, 1.0),
                strip(2.0, 1.0, T, 1.0),
            ],
        );
    }

    #[test]
    fn touching_walls_share_one_contour() {
        let got = wall_outline(&scene(&[".....", ".###.", "....."]), T);
        assert_strips(
            got,
            &[
                strip(1.0 - T, 1.0 - T, 3.0 + 2.0 * T, T),
                strip(1.0 - T, 2.0, 3.0 + 2.0 * T, T),
                strip(1.0 - T, 1.0, T, 1.0),
                strip(4.0, 1.0, T, 1.0),
            ],
        );
    }

    #[test]
    fn edge_of_the_scene_has_no_line() {
        let got = wall_outline(&scene(&["##", ".."]), T);
        assert_strips(got, &[strip(0.0, 1.0, 2.0, T)]);
    }

    #[test]
    fn line_never_covers_a_wall() {
        let rows = ["......", ".####.", ".#....", ".#.##.", "......", "..#..#"];
        let s = scene(&rows);
        let strips = wall_outline(&s, T);
        assert_ne!(strips, Vec::new());
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                if ch != '#' {
                    continue;
                }
                #[allow(clippy::cast_precision_loss)]
                let (fx, fy) = (x as f32, y as f32);
                for st in &strips {
                    assert!(overlap(st, fx, fy) < 1e-6, "{st:?} covers wall {x},{y}");
                }
            }
        }
    }

    #[test]
    fn line_runs_along_every_wall_side_that_meets_floor() {
        let rows = ["......", ".####.", ".#....", "......"];
        let s = scene(&rows);
        let strips = wall_outline(&s, T);
        // The floor cell right under the middle of the long wall is touched by the line.
        let touched = |x: f32, y: f32| strips.iter().any(|st| overlap(st, x, y) > 0.0);
        assert!(touched(3.0, 2.0));
        assert!(touched(2.0, 2.0), "inner corner");
        assert!(touched(0.0, 1.0));
        assert!(!touched(4.0, 3.0), "far floor stays clean");
    }
}
