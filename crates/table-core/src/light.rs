//! Light by the 5e rules, computed per cell.
//!
//! Three levels: bright light, dim light, darkness. A source gives bright light within one
//! radius and dim light for an additional distance beyond it, like a torch: 20 ft bright and
//! 20 ft more dim. Distances are measured between cell centers as a real circle, so a radius
//! looks round on the table. Light can reach around barriers within its remaining radius.
//! Walls, closed doors and other blockers receive light but do not pass it on.
//!
//! This is the only place that decides light. The app only paints what it gets here.

pub(crate) mod floors;

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use serde::{Deserialize, Serialize};

use crate::grid::{CellPos, GridSize};
use crate::scene::{CellKind, GateSide, Scene};

/// Feet in one cell.
pub const CELL_FT: u32 = 5;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum LightLevel {
    #[default]
    Dark,
    Dim,
    Bright,
}

/// A light placed on the map: a torch, a lantern, a campfire, a Light spell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightSource {
    pub pos: CellPos,
    /// Radius of bright light, in feet.
    pub bright_ft: u32,
    /// Extra dim light beyond the bright radius, in feet.
    pub dim_ft: u32,
}

impl LightSource {
    /// A torch: bright 20 ft, dim 20 ft more.
    #[must_use]
    pub const fn torch(pos: CellPos) -> Self {
        Self {
            pos,
            bright_ft: 20,
            dim_ft: 20,
        }
    }
}

/// Light level of every cell of a scene.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightMap {
    grid: GridSize,
    levels: Vec<LightLevel>,
}

impl LightMap {
    #[must_use]
    pub const fn grid(&self) -> GridSize {
        self.grid
    }

    /// Light at a cell; outside the scene it is dark.
    #[must_use]
    pub fn get(&self, pos: CellPos) -> LightLevel {
        if !self.grid.contains(pos) {
            return LightLevel::Dark;
        }
        self.levels[pos.y as usize * self.grid.cols() as usize + pos.x as usize]
    }

    /// Puts out the light in a cell, as magical darkness does.
    pub fn darken(&mut self, pos: CellPos) {
        if self.grid.contains(pos) {
            self.levels[pos.y as usize * self.grid.cols() as usize + pos.x as usize] =
                LightLevel::Dark;
        }
    }

    /// Row by row, for drawing.
    #[must_use]
    pub fn levels(&self) -> &[LightLevel] {
        &self.levels
    }
}

/// True when nothing that blocks light stands between the centers of `from` and `to`.
/// The end cells themselves do not count.
#[must_use]
pub fn line_of_sight(scene: &Scene, from: CellPos, to: CellPos) -> bool {
    ray_clear(from, to, |cell| scene.blocks_at(cell).light)
}

fn ray_clear(from: CellPos, to: CellPos, blocks_cell: impl Fn(CellPos) -> bool) -> bool {
    let blocks = |x, y| {
        let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
            return true;
        };
        blocks_cell(CellPos::new(x, y))
    };
    let (fx, fy) = (i64::from(from.x), i64::from(from.y));
    let (tx, ty) = (i64::from(to.x), i64::from(to.y));
    let (dx, dy) = ((tx - fx).abs(), (ty - fy).abs());
    let (sx, sy) = ((tx - fx).signum(), (ty - fy).signum());
    // Walk every cell the segment between the two centers touches. `error` compares how far
    // the segment has gone along x and y; zero means it passes exactly through a corner.
    let (mut x, mut y) = (fx, fy);
    let mut error = dx - dy;
    let mut steps = dx + dy;
    while steps > 0 {
        match error.cmp(&0) {
            std::cmp::Ordering::Greater => {
                x += sx;
                error -= 2 * dy;
                steps -= 1;
            }
            std::cmp::Ordering::Less => {
                y += sy;
                error += 2 * dx;
                steps -= 1;
            }
            std::cmp::Ordering::Equal => {
                // Through a corner: blocked only if both side cells block.
                if blocks(x + sx, y) && blocks(x, y + sy) {
                    return false;
                }
                x += sx;
                y += sy;
                error += 2 * (dx - dy);
                steps -= 2;
            }
        }
        if steps > 0 && blocks(x, y) {
            return false;
        }
    }
    true
}

/// Light of every cell: the scene's ambient light (or the light painted on the cell) raised
/// by every source that reaches it.
#[must_use]
pub fn compute_lightmap(scene: &Scene, ambient: LightLevel, sources: &[LightSource]) -> LightMap {
    let grid = scene.grid();
    illuminate(
        scene,
        vec![ambient; grid.cols() as usize * grid.rows() as usize],
        sources,
    )
}

/// Scene lighting with outdoor ambient and local light on either side of openings.
#[must_use]
pub fn compute_scene_lightmap(
    scene: &Scene,
    ambient: LightLevel,
    sources: &[LightSource],
) -> LightMap {
    compute_scene_lightmap_with_barriers(scene, scene, ambient, sources)
}

pub(crate) fn compute_scene_lightmap_with_barriers(
    layout: &Scene,
    barriers: &Scene,
    ambient: LightLevel,
    sources: &[LightSource],
) -> LightMap {
    if ambient == LightLevel::Dark && !layout.light_zones().iter().any(|z| z.level > ambient) {
        return compute_lightmap(barriers, ambient, sources);
    }
    let grid = layout.grid();
    let index = |cell: CellPos| (cell.y * grid.cols() + cell.x) as usize;
    let neighbors = |cell| {
        [
            GateSide::East,
            GateSide::West,
            GateSide::South,
            GateSide::North,
        ]
        .into_iter()
        .filter_map(move |direction| direction.neighbor(cell))
        .filter(move |&next| grid.contains(next))
    };
    let mut outdoor = vec![false; grid.cols() as usize * grid.rows() as usize];
    let mut pending = Vec::new();
    let pass = |cell| {
        layout
            .cell(cell)
            .is_some_and(|cell| !cell.kind.is_partition() || cell.kind == CellKind::Breach)
    };
    let mut visit = |cell| {
        if pass(cell) && !outdoor[index(cell)] {
            outdoor[index(cell)] = true;
            pending.push(cell);
        }
    };
    for x in 0..grid.cols() {
        visit(CellPos::new(x, 0));
        visit(CellPos::new(x, grid.rows() - 1));
    }
    for y in 0..grid.rows() {
        visit(CellPos::new(0, y));
        visit(CellPos::new(grid.cols() - 1, y));
    }
    while let Some(cell) = pending.pop() {
        for next in neighbors(cell) {
            if pass(next) && !outdoor[index(next)] {
                outdoor[index(next)] = true;
                pending.push(next);
            }
        }
    }
    if ambient == LightLevel::Dark {
        let mut map = compute_lightmap(barriers, ambient, sources);
        window_light(barriers, &outdoor, ambient, &mut map);
        return map;
    }
    let mut all_sources = sources.to_vec();
    let mut levels = vec![LightLevel::Dark; outdoor.len()];
    for y in 0..grid.rows() {
        for x in 0..grid.cols() {
            let pos = CellPos::new(x, y);
            let kind = layout.cell(pos).map_or(CellKind::Void, |cell| cell.kind);
            let faces_outside = x == 0
                || y == 0
                || x + 1 == grid.cols()
                || y + 1 == grid.rows()
                || neighbors(pos).any(|p| outdoor[index(p)]);
            if outdoor[index(pos)] || kind.is_partition() && faces_outside {
                levels[index(pos)] = ambient;
            }
            if kind.is_partition()
                && kind != CellKind::Breach
                && faces_outside
                && !kind.blocks().light
                && neighbors(pos).any(|p| pass(p) && !outdoor[index(p)])
                && !barriers.blocks_at(pos).light
            {
                all_sources.push(LightSource {
                    pos,
                    bright_ft: if ambient == LightLevel::Bright { 5 } else { 0 },
                    dim_ft: if ambient == LightLevel::Bright {
                        15
                    } else {
                        10
                    },
                });
            }
        }
    }
    let mut map = illuminate(barriers, levels, &all_sources);
    if ambient == LightLevel::Dim {
        window_light(barriers, &outdoor, ambient, &mut map);
    }
    map
}

/// Painted room light has no radius of its own. Project it out of a window,
/// using the same reach as daylight and only the exterior side of the wall.
/// Ordinary lamps already travel through glass and keep their own radius.
fn window_light(scene: &Scene, outdoor: &[bool], ambient: LightLevel, map: &mut LightMap) {
    use GateSide::{East, North, South, West};
    let grid = scene.grid();
    let index = |p: CellPos| (p.y * grid.cols() + p.x) as usize;
    for zone in scene.light_zones() {
        if zone.level <= ambient || outdoor[index(zone.pos)] {
            continue;
        }
        for side in [North, South, East, West] {
            let Some(window) = side.neighbor(zone.pos) else {
                continue;
            };
            if scene
                .cell(window)
                .is_none_or(|c| c.kind != CellKind::Window)
            {
                continue;
            }
            let vertical =
                crate::walls::wall_axis(scene, window) == crate::walls::WallAxis::Vertical;
            if vertical != matches!(side, East | West)
                || scene.blocks_at(window).light
                || scene.blocks_at(zone.pos).light
            {
                continue;
            }
            let Some(first) = side.neighbor(window).filter(|&p| grid.contains(p)) else {
                continue;
            };
            if !outdoor[index(first)] || scene.blocks_at(first).light {
                continue;
            }
            map.levels[index(window)] = map.get(window).max(zone.level);
            let reach = if zone.level == LightLevel::Bright {
                4
            } else {
                2
            };
            let mut center = window;
            for depth in 1_i32..=reach {
                let Some(next) = side.neighbor(center).filter(|&p| grid.contains(p)) else {
                    break;
                };
                center = next;
                for offset in -(depth / 2)..=depth / 2 {
                    let (dx, dy) = if vertical { (0, offset) } else { (offset, 0) };
                    let (Some(x), Some(y)) = (
                        center.x.checked_add_signed(dx),
                        center.y.checked_add_signed(dy),
                    ) else {
                        continue;
                    };
                    let p = CellPos::new(x, y);
                    if depth * depth + offset * offset <= reach * reach
                        && grid.contains(p)
                        && outdoor[index(p)]
                        && line_of_sight(scene, window, p)
                    {
                        let level = if depth == 1 {
                            zone.level
                        } else {
                            LightLevel::Dim
                        };
                        map.levels[index(p)] = map.get(p).max(level);
                    }
                }
            }
        }
    }
}

fn blockers(scene: &Scene) -> impl Fn(CellPos) -> bool + use<> {
    let grid = scene.grid();
    let cols = grid.cols() as usize;
    // Index opaque cells once, even when many overlapping props are on the scene.
    let mut blockers: Vec<_> = scene
        .cells()
        .iter()
        .map(|cell| cell.kind.blocks().light)
        .collect();
    for object in scene.objects().iter().filter(|object| object.blocks.light) {
        let (width, height) = object.footprint();
        for y in object.pos.y..object.pos.y + height {
            let start = y as usize * cols + object.pos.x as usize;
            blockers[start..start + width as usize].fill(true);
        }
    }
    move |cell| !grid.contains(cell) || blockers[cell.y as usize * cols + cell.x as usize]
}

fn illuminate(scene: &Scene, mut levels: Vec<LightLevel>, sources: &[LightSource]) -> LightMap {
    let grid = scene.grid();
    let cols = grid.cols() as usize;
    for zone in scene.light_zones() {
        if grid.contains(zone.pos) {
            levels[zone.pos.y as usize * cols + zone.pos.x as usize] = zone.level;
        }
    }
    if sources.is_empty() {
        return LightMap { grid, levels };
    }
    let blocks = blockers(scene);
    for source in sources.iter().filter(|s| grid.contains(s.pos)) {
        let bright = u64::from(source.bright_ft);
        let reach = bright + u64::from(source.dim_ft);
        let reach_cells = u32::try_from(reach / u64::from(CELL_FT)).unwrap_or(u32::MAX);
        let x_range = source.pos.x.saturating_sub(reach_cells)
            ..=source
                .pos
                .x
                .saturating_add(reach_cells)
                .min(grid.cols() - 1);
        let y_range = source.pos.y.saturating_sub(reach_cells)
            ..=source
                .pos
                .y
                .saturating_add(reach_cells)
                .min(grid.rows() - 1);
        let mut shadow = false;
        for y in y_range.clone() {
            for x in x_range.clone() {
                let cell = CellPos::new(x, y);
                let i = y as usize * cols + x as usize;
                // Distance between centers in feet, squared, compared without floats.
                let d2 = (u64::from(x.abs_diff(source.pos.x)).pow(2)
                    + u64::from(y.abs_diff(source.pos.y)).pow(2))
                    * u64::from(CELL_FT * CELL_FT);
                let level = if bright > 0 && d2 <= bright * bright {
                    LightLevel::Bright
                } else if reach > 0 && d2 <= reach.saturating_mul(reach) {
                    LightLevel::Dim
                } else {
                    continue;
                };
                if level > levels[i] {
                    if ray_clear(source.pos, cell, &blocks) {
                        levels[i] = level;
                    } else {
                        shadow = true;
                    }
                }
            }
        }
        if shadow {
            spread_light(cols, &blocks, *source, x_range, y_range, &mut levels);
        }
    }
    LightMap { grid, levels }
}

fn spread_light(
    cols: usize,
    blocks: impl Fn(CellPos) -> bool,
    source: LightSource,
    x_range: std::ops::RangeInclusive<u32>,
    y_range: std::ops::RangeInclusive<u32>,
    levels: &mut [LightLevel],
) {
    let left = *x_range.start();
    let top = *y_range.start();
    let width = (x_range.end() - left + 1) as usize;
    let index = |p: CellPos| (p.y - top) as usize * width + (p.x - left) as usize;
    // Measure the extra travel around a corner in thousandths of a foot. Round diagonals up.
    let bright = u64::from(source.bright_ft) * 1_000;
    let reach = bright + u64::from(source.dim_ft) * 1_000;
    let mut distance = vec![u64::MAX; width * (y_range.end() - top + 1) as usize];
    let mut queue = BinaryHeap::from([Reverse((0, source.pos))]);
    distance[index(source.pos)] = 0;
    while let Some(Reverse((cost, cell))) = queue.pop() {
        if cost != distance[index(cell)] {
            continue;
        }
        let level = if bright > 0 && cost <= bright {
            LightLevel::Bright
        } else {
            LightLevel::Dim
        };
        let level_at = &mut levels[cell.y as usize * cols + cell.x as usize];
        *level_at = (*level_at).max(level);
        if cell != source.pos && blocks(cell) {
            continue;
        }
        for y in cell.y.saturating_sub(1).max(top)..=(cell.y + 1).min(*y_range.end()) {
            for x in cell.x.saturating_sub(1).max(left)..=(cell.x + 1).min(*x_range.end()) {
                let diagonal = x != cell.x && y != cell.y;
                if diagonal && blocks(CellPos::new(x, cell.y)) && blocks(CellPos::new(cell.x, y)) {
                    continue;
                }
                let next = CellPos::new(x, y);
                let next_cost = cost + if diagonal { 7_072 } else { 5_000 };
                let best = &mut distance[index(next)];
                if next_cost <= reach && next_cost < *best {
                    *best = next_cost;
                    queue.push(Reverse((next_cost, next)));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Blocks, Cell, CellKind, NewObject, Rotation, ThemeId};
    use proptest::prelude::*;

    /// Builds a scene from rows: '.' floor, '#' wall, 'D' closed door, 'O' open door.
    fn map(rows: &[&str]) -> Scene {
        let height = u32::try_from(rows.len()).unwrap();
        let width = u32::try_from(rows[0].len()).unwrap();
        let mut s = Scene::new("test", GridSize::new(width, height).unwrap(), ThemeId(0));
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                let kind = match ch {
                    '.' => CellKind::Floor,
                    '#' => CellKind::Wall,
                    'D' => CellKind::Door {
                        open: false,
                        secret: false,
                    },
                    'O' => CellKind::Door {
                        open: true,
                        secret: false,
                    },
                    other => panic!("unknown cell {other}"),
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

    fn open_floor(size: u32) -> Scene {
        let row = ".".repeat(size as usize);
        let rows: Vec<&str> = (0..size).map(|_| row.as_str()).collect();
        map(&rows)
    }

    fn p(x: u32, y: u32) -> CellPos {
        CellPos::new(x, y)
    }

    #[test]
    fn ambient_light_fills_the_scene() {
        let s = open_floor(5);
        for level in [LightLevel::Dark, LightLevel::Dim, LightLevel::Bright] {
            let m = compute_lightmap(&s, level, &[]);
            assert!(m.levels().iter().all(|&l| l == level));
        }
    }

    #[test]
    fn torch_gives_bright_then_dim_then_dark_along_a_row() {
        let s = open_floor(21);
        let m = compute_lightmap(&s, LightLevel::Dark, &[LightSource::torch(p(10, 10))]);
        // 20 ft bright = 4 cells, 20 ft dim more = 8 cells.
        assert_eq!(m.get(p(10, 10)), LightLevel::Bright);
        assert_eq!(m.get(p(14, 10)), LightLevel::Bright);
        assert_eq!(m.get(p(15, 10)), LightLevel::Dim);
        assert_eq!(m.get(p(18, 10)), LightLevel::Dim);
        assert_eq!(m.get(p(19, 10)), LightLevel::Dark);
    }

    #[test]
    fn radius_is_a_circle_not_a_square() {
        let s = open_floor(21);
        let m = compute_lightmap(&s, LightLevel::Dark, &[LightSource::torch(p(10, 10))]);
        // Corner of the 8-cell square is 11.3 cells away: outside the circle.
        assert_eq!(m.get(p(18, 18)), LightLevel::Dark);
        // 5,5 diagonally is 7.07 cells: inside dim light.
        assert_eq!(m.get(p(15, 15)), LightLevel::Dim);
        // The circle is symmetric.
        for (dx, dy) in [(3, 2), (6, 4), (7, 3)] {
            let level = m.get(p(10 + dx, 10 + dy));
            assert_eq!(m.get(p(10 - dx, 10 - dy)), level);
            assert_eq!(m.get(p(10 + dy, 10 - dx)), level);
        }
    }

    #[test]
    fn walls_cast_shadows_but_are_lit_themselves() {
        let s = map(&[
            ".......", //
            "...#...", //
            ".......", //
        ]);
        let m = compute_lightmap(&s, LightLevel::Dark, &[LightSource::torch(p(0, 1))]);
        assert_eq!(m.get(p(3, 1)), LightLevel::Bright, "wall face is lit");
        assert_eq!(
            m.get(p(5, 1)),
            LightLevel::Dim,
            "light bends behind the wall"
        );
        assert_eq!(m.get(p(5, 0)), LightLevel::Dim, "around the wall's edge");
    }

    #[test]
    fn closed_door_stops_light_open_door_lets_it_through() {
        let closed = map(&["...D...."]);
        let m = compute_lightmap(&closed, LightLevel::Dark, &[LightSource::torch(p(0, 0))]);
        assert_eq!(m.get(p(3, 0)), LightLevel::Bright);
        assert_eq!(m.get(p(4, 0)), LightLevel::Dark);

        let open = map(&["...O...."]);
        let m = compute_lightmap(&open, LightLevel::Dark, &[LightSource::torch(p(0, 0))]);
        assert_eq!(m.get(p(4, 0)), LightLevel::Bright);
    }

    #[test]
    fn light_does_not_squeeze_between_diagonal_walls() {
        let two_walls = map(&[
            "....", //
            "..#.", //
            ".#..", //
            "....", //
        ]);
        assert!(!line_of_sight(&two_walls, p(1, 1), p(2, 2)));
        let one_wall = map(&[
            "....", //
            "..#.", //
            "....", //
            "....", //
        ]);
        assert!(
            line_of_sight(&one_wall, p(1, 1), p(2, 2)),
            "touching one corner is fine"
        );
    }

    #[test]
    fn line_of_sight_is_symmetric_and_ignores_end_cells() {
        let s = map(&[
            "#.....", //
            "..#...", //
            "......", //
        ]);
        assert_eq!(
            line_of_sight(&s, p(0, 0), p(5, 2)),
            line_of_sight(&s, p(5, 2), p(0, 0))
        );
        assert!(
            line_of_sight(&s, p(1, 1), p(2, 1)),
            "neighbour wall is visible"
        );
        assert!(!line_of_sight(&s, p(1, 1), p(4, 1)));
    }

    #[test]
    fn objects_that_block_light_cast_shadows() {
        let mut s = open_floor(9);
        s.add_object(NewObject {
            prop: "pillar".into(),
            pos: p(4, 4),
            width: 1,
            height: 1,
            rotation: Rotation::R0,
            blocks: Blocks::ALL,
        })
        .unwrap();
        s.add_object(NewObject {
            prop: "barrel".into(),
            pos: p(4, 2),
            width: 1,
            height: 1,
            rotation: Rotation::R0,
            blocks: Blocks {
                movement: true,
                light: false,
                areas: false,
            },
        })
        .unwrap();
        let m = compute_lightmap(&s, LightLevel::Dark, &[LightSource::torch(p(2, 4))]);
        assert_eq!(
            m.get(p(6, 4)),
            LightLevel::Dim,
            "light bends behind the pillar"
        );
        let m = compute_lightmap(&s, LightLevel::Dark, &[LightSource::torch(p(2, 2))]);
        assert_eq!(
            m.get(p(6, 2)),
            LightLevel::Bright,
            "a barrel does not block light"
        );
    }

    #[test]
    fn brightest_source_wins_and_ambient_is_a_floor() {
        let s = open_floor(21);
        let lantern = LightSource {
            pos: p(0, 10),
            bright_ft: 30,
            dim_ft: 30,
        };
        let m = compute_lightmap(
            &s,
            LightLevel::Dim,
            &[LightSource::torch(p(20, 10)), lantern],
        );
        assert_eq!(m.get(p(6, 10)), LightLevel::Bright);
        assert_eq!(m.get(p(10, 10)), LightLevel::Dim);
        assert_eq!(
            m.get(p(10, 0)),
            LightLevel::Dim,
            "ambient never goes darker"
        );
    }

    #[test]
    fn source_outside_the_scene_is_ignored() {
        let s = open_floor(3);
        let m = compute_lightmap(&s, LightLevel::Dark, &[LightSource::torch(p(50, 50))]);
        assert!(m.levels().iter().all(|&l| l == LightLevel::Dark));
        assert_eq!(m.get(p(9, 9)), LightLevel::Dark);
    }

    proptest! {
        #[test]
        fn lit_cells_are_within_reach_and_sight_is_symmetric(
            walls in proptest::collection::vec((0u32..15, 0u32..15), 0..30),
            sx in 0u32..15, sy in 0u32..15,
            bright in 0u32..30, dim in 0u32..30,
        ) {
            let mut s = open_floor(15);
            for (x, y) in walls {
                if (x, y) != (sx, sy) {
                    s.set_cell(p(x, y), Cell { kind: CellKind::Wall, theme: ThemeId(0), look: 0 }).unwrap();
                }
            }
            let src = LightSource { pos: p(sx, sy), bright_ft: bright, dim_ft: dim };
            let m = compute_lightmap(&s, LightLevel::Dark, &[src]);
            for y in 0..15 {
                for x in 0..15 {
                    let level = m.get(p(x, y));
                    if level > LightLevel::Dark {
                        let d2 = f64::from(x.abs_diff(sx)).powi(2) + f64::from(y.abs_diff(sy)).powi(2);
                        let reach = f64::from(bright + dim) / f64::from(CELL_FT);
                        prop_assert!(d2.sqrt() <= reach + 1e-9);
                    }
                    prop_assert_eq!(
                        line_of_sight(&s, src.pos, p(x, y)),
                        line_of_sight(&s, p(x, y), src.pos)
                    );
                }
            }
        }
    }

    #[test]
    fn a_light_zone_takes_the_place_of_the_maps_light() {
        let mut s = open_floor(9);
        s.set_light_zone(p(1, 1), Some(LightLevel::Bright));
        s.set_light_zone(p(2, 1), Some(LightLevel::Dark));
        let m = compute_lightmap(&s, LightLevel::Dim, &[]);
        assert_eq!(m.get(p(1, 1)), LightLevel::Bright);
        assert_eq!(m.get(p(2, 1)), LightLevel::Dark);
        assert_eq!(m.get(p(5, 5)), LightLevel::Dim);
        let lit = compute_lightmap(&s, LightLevel::Dim, &[LightSource::torch(p(2, 2))]);
        assert_eq!(
            lit.get(p(2, 1)),
            LightLevel::Bright,
            "a torch still lights a dark zone"
        );
    }
}
