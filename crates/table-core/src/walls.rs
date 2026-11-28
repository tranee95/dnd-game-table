//! A thin dark line along the walls, on the floor side, so walls stand out from the floor
//! the same way props do. Walls that touch share one contour: the line runs only where a wall
//! meets something that is not a wall.

use crate::scene::Scene;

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
    let _ = (scene, thickness);
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{CellPos, GridSize};
    use crate::scene::{Cell, CellKind, ThemeId};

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
    fn overlap(s: &Strip, x: f32, y: f32) -> f32 {
        let w = (s.left + s.width).min(x + 1.0) - s.left.max(x);
        let h = (s.top + s.height).min(y + 1.0) - s.top.max(y);
        w.max(0.0) * h.max(0.0)
    }

    #[test]
    fn no_walls_no_line() {
        assert!(wall_outline(&scene(&["...", "..."]), T).is_empty());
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
        assert!(!strips.is_empty());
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
