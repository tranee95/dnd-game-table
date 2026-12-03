//! Spell rays and radius-limited waves on the shared grid, in cell units.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use super::{Area, Point, Reach, Shape, cells_of, covered};
use crate::grid::CellPos;
use crate::scene::{BalconyCell, Ceiling, CellKind, GateSide, Landing, MapObject, Scene};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

fn cell(p: Point) -> CellPos {
    CellPos::new(p.x.floor() as u32, p.y.floor() as u32)
}

fn playable(map: &Scene, pos: CellPos) -> bool {
    map.cell(pos).is_some_and(|c| c.kind != CellKind::Void)
        && !map.balcony().get(&pos).is_some_and(|m| m.opening)
}

#[must_use]
pub fn can_cast_from(map: &Scene, pos: CellPos) -> bool {
    playable(map, pos) && !map.blocks_at(pos).areas
}

/// A cast tests many rays against the same floor. Keep decoration out of
/// repeated footprint checks while preserving rotated and overlapping props.
struct SpellFloor<'a> {
    scene: &'a Scene,
    obstacles: Vec<&'a MapObject>,
}

impl std::ops::Deref for SpellFloor<'_> {
    type Target = Scene;

    fn deref(&self) -> &Scene {
        self.scene
    }
}

fn blocked(map: &SpellFloor<'_>, pos: CellPos) -> bool {
    map.cell(pos).is_none_or(|c| {
        if c.kind == CellKind::Void {
            // Empty space above a mapped lower floor can carry a wave.
            map.lower_floor_cell(pos)
                .is_none_or(|lower| lower.kind == CellKind::Void)
        } else {
            c.kind.blocks().areas || map.obstacles.iter().any(|o| o.covers(pos))
        }
    })
}

fn elevation(map: &Scene) -> f64 {
    f64::from(map.floor().elevation_ft) / 5.0
}

fn distance(maps: &[SpellFloor<'_>], a: usize, p: Point, b: usize, q: Point) -> f32 {
    p.distance(q)
        .hypot((elevation(&maps[a]) - elevation(&maps[b])) as f32)
}

fn crosses_edge(pos: CellPos, side: GateSide, start: Point, end: Point) -> bool {
    let (x, y) = (pos.x as f32, pos.y as f32);
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let (gap, direction, along, change, low) = match side {
        GateSide::North => (start.y - y, -dy, start.x, dx, x),
        GateSide::South => (y + 1.0 - start.y, dy, start.x, dx, x),
        GateSide::West => (start.x - x, -dx, start.y, dy, y),
        GateSide::East => (x + 1.0 - start.x, dx, start.y, dy, y),
    };
    if direction <= 0.0 || !(0.0..=direction).contains(&gap) {
        return false;
    }
    (low..=low + 1.0).contains(&(along + change * (gap / direction)))
}

fn aperture(upper: &SpellFloor<'_>, pos: CellPos, start: Point, end: Point) -> bool {
    if blocked(upper, pos) {
        return false;
    }
    let mark = upper.balcony().get(&pos).copied().unwrap_or_default();
    if mark.opening
        || upper
            .stairs()
            .iter()
            .any(|s| s.open && s.ascending(upper)[1] == upper.landing(pos))
    {
        return true;
    }
    for (side, edge) in BalconyCell::SIDES.into_iter().zip(mark.edges) {
        if crosses_edge(pos, side, start, end)
            && edge.is_some()
            && side.neighbor(pos).is_some_and(|n| {
                upper.grid().contains(n)
                    && !blocked(upper, n)
                    && !upper
                        .balcony()
                        .get(&n)
                        .is_some_and(|m| m.deck && !m.opening)
            })
        {
            return true;
        }
    }
    upper.cell(pos).is_some_and(|c| c.kind == CellKind::Void)
        && upper.balcony().values().any(|m| m.deck || m.opening)
}

fn segment(
    maps: &[SpellFloor<'_>],
    source: usize,
    from: Point,
    target: usize,
    to: Point,
) -> Result<(), Landing> {
    let (start_height, end_height) = (elevation(&maps[source]), elevation(&maps[target]));
    let (dx, dy, dz) = (to.x - from.x, to.y - from.y, end_height - start_height);
    let at = |t: f32| Point::new(from.x + dx * t, from.y + dy * t);
    let mut cuts = vec![0.0, 1.0];
    for (start, finish) in [(from.x, to.x), (from.y, to.y)] {
        for line in (start.min(finish).floor() as i32 + 1)..(start.max(finish).ceil() as i32) {
            cuts.push((line as f32 - start) / (finish - start));
        }
    }
    for upper in maps {
        let height_at_floor = elevation(upper);
        if height_at_floor <= start_height.min(end_height)
            || height_at_floor > start_height.max(end_height)
        {
            continue;
        }
        let lower_end = if dz > 0.0 { from } else { to };
        let t = ((height_at_floor - start_height) / dz) as f32;
        // At an intersection approach from inside the ray segment.
        let crossing = |t: f32| cell(at(t.clamp(0.00001, 0.99999)));
        let pos = crossing(t);
        if !aperture(upper, pos, at(t), lower_end) {
            return Err(upper.landing(pos));
        }
        if let Some(lower) = upper.adjacent_floor(false)
            && let Ceiling::Feet(height) = maps[lower].floor().ceiling
        {
            let ceiling = elevation(&maps[lower]) + f64::from(height) / 5.0;
            if ceiling < height_at_floor && ceiling > start_height.min(end_height) {
                let ceiling_t = ((ceiling - start_height) / dz) as f32;
                let cp = crossing(ceiling_t);
                if !aperture(upper, cp, at(ceiling_t), lower_end) {
                    return Err(maps[lower].landing(cp));
                }
            }
        }
        cuts.push(t);
    }
    cuts.sort_by(f32::total_cmp);
    cuts.dedup();
    let mut previous: Option<(usize, CellPos)> = None;
    for pair in cuts.windows(2) {
        let mid = pair[0].midpoint(pair[1]);
        let height_at_floor = start_height + dz * f64::from(mid);
        let map = maps
            .iter()
            .filter(|m| elevation(m) <= height_at_floor)
            .max_by_key(|m| m.floor().elevation_ft)
            .unwrap_or(&maps[source]);
        let pos = cell(at(mid));
        if blocked(map, pos) {
            return Err(map.landing(pos));
        }
        if let Some((floor, last)) = previous
            && floor == map.active_floor()
            && last.x != pos.x
            && last.y != pos.y
            && blocked(map, CellPos::new(last.x, pos.y))
            && blocked(map, CellPos::new(pos.x, last.y))
        {
            return Err(map.landing(pos));
        }
        previous = Some((map.active_floor(), pos));
    }
    Ok(())
}

/// Checks the straight throw, then computes the area independently from its origin.
/// The error identifies the cell that stopped the throw.
/// # Errors
/// Returns the obstructing landing for an invalid caster, target floor or throw.
pub fn preview(
    maps: &[Scene],
    caster: Landing,
    target: usize,
    area: Area,
) -> Result<Vec<Vec<CellPos>>, Landing> {
    let Some(source) = maps.get(caster.floor) else {
        return Err(caster);
    };
    if target >= maps.len() || !can_cast_from(source, caster.cell) {
        return Err(caster);
    }
    let floors: Vec<_> = maps
        .iter()
        .map(|scene| SpellFloor {
            scene,
            obstacles: scene.objects().iter().filter(|o| o.blocks.areas).collect(),
        })
        .collect();
    let maps = floors.as_slice();
    if area.shape.aimed() {
        if caster.floor == target && Point::center(caster.cell) == area.origin {
            return Err(caster);
        }
        return Ok(volume_slices(
            maps,
            caster.floor,
            Point::center(caster.cell),
            target,
            area,
        ));
    }
    segment(
        maps,
        caster.floor,
        Point::center(caster.cell),
        target,
        area.origin,
    )?;
    if !matches!(area.shape, Shape::Sphere { .. }) {
        return Ok(volume_slices(maps, target, area.origin, target, area));
    }
    let mut result = vec![Vec::new(); maps.len()];
    result[target] = covered(&maps[target], &area)
        .into_iter()
        .filter(|&p| playable(&maps[target], p))
        .collect();
    let Shape::Sphere { radius_ft } = area.shape else {
        return Ok(result);
    };
    sphere_slices(maps, target, area, cells_of(radius_ft), &mut result);
    Ok(result)
}

/// Components of a unit direction in the horizontal plane and in elevation.
struct Axis {
    east: f32,
    south: f32,
    horizontal: f32,
    vertical: f32,
}

impl Axis {
    fn new(from: Point, to: Point, dz: f32) -> Option<Self> {
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let run = dx.hypot(dy);
        let length = run.hypot(dz);
        if length == 0.0 {
            return None;
        }
        let (east, south) = if run == 0.0 {
            (1.0, 0.0)
        } else {
            (dx / run, dy / run)
        };
        Some(Self {
            east,
            south,
            horizontal: run / length,
            vertical: dz / length,
        })
    }

    fn contains(&self, shape: Shape, dx: f32, dy: f32, dz: f32) -> bool {
        let forward = dx * self.east + dy * self.south;
        let along = forward * self.horizontal + dz * self.vertical;
        let side = dx * self.south - dy * self.east;
        let thickness = dz * self.horizontal - forward * self.vertical;
        let eps = super::EPS;
        if along <= eps || along > cells_of(shape.size_ft()) + eps {
            return false;
        }
        match shape {
            Shape::Cone { .. } => side.hypot(thickness) <= along / 2.0 + eps,
            Shape::Line { width_ft, .. } => {
                let half = cells_of(width_ft) / 2.0;
                let within = |v| (-half - eps..half - eps).contains(&v);
                within(side) && within(thickness)
            }
            _ => false,
        }
    }
}

fn volume_slices(
    maps: &[SpellFloor<'_>],
    base: usize,
    origin: Point,
    target: usize,
    area: Area,
) -> Vec<Vec<CellPos>> {
    let height = |floor: usize| (elevation(&maps[floor]) - elevation(&maps[base])) as f32;
    let axis = Axis::new(origin, area.origin, height(target));
    let radius = super::extent(area.shape);
    maps.iter()
        .enumerate()
        .map(|(i, map)| {
            let mut slice = Vec::new();
            let dz = height(i);
            for y in (origin.y - radius).max(0.0) as u32
                ..=((origin.y + radius) as u32).min(map.grid().rows() - 1)
            {
                for x in (origin.x - radius).max(0.0) as u32
                    ..=((origin.x + radius) as u32).min(map.grid().cols() - 1)
                {
                    let pos = CellPos::new(x, y);
                    let p = Point::center(pos);
                    let in_volume = match area.shape {
                        Shape::Cylinder { height_ft, .. } => {
                            let end = height_ft as f32 / 5.0;
                            (end.min(0.0)..=end.max(0.0)).contains(&dz) && super::inside(&area, p)
                        }
                        Shape::Cube { side_ft } => {
                            (0.0..=cells_of(side_ft)).contains(&dz) && super::inside(&area, p)
                        }
                        _ => axis.as_ref().is_some_and(|a| {
                            a.contains(area.shape, p.x - origin.x, p.y - origin.y, dz)
                        }),
                    };
                    if !in_volume || !playable(map, pos) {
                        continue;
                    }
                    let from = if matches!(area.shape, Shape::Cylinder { .. }) {
                        p
                    } else {
                        origin
                    };
                    if area.reach == Reach::Through
                        || (!blocked(map, pos) && segment(maps, base, from, i, p).is_ok())
                    {
                        slice.push(pos);
                    }
                }
            }
            slice
        })
        .collect()
}

fn sphere_slices(
    maps: &[SpellFloor<'_>],
    target: usize,
    area: Area,
    radius: f32,
    result: &mut [Vec<CellPos>],
) {
    let starts = super::start_cells(&maps[target], area.origin);
    let allowed_start = |p: Point| {
        let dx = p.x - area.origin.x;
        let dy = p.y - area.origin.y;
        let first = cell(Point::new(
            area.origin.x + dx.signum() * 0.0001,
            area.origin.y + dy.signum() * 0.0001,
        ));
        starts.contains(&(i64::from(first.x), i64::from(first.y)))
            || !playable(&maps[target], first) && !blocked(&maps[target], first)
    };
    let mut best = HashMap::new();
    let mut queue = BinaryHeap::new();
    let cost = |d: f32| (d * 10000.0).round() as u32;
    for (i, map) in maps.iter().enumerate() {
        let grid = map.grid();
        for y in (area.origin.y - radius).max(0.0) as u32
            ..=((area.origin.y + radius) as u32).min(grid.rows() - 1)
        {
            for x in (area.origin.x - radius).max(0.0) as u32
                ..=((area.origin.x + radius) as u32).min(grid.cols() - 1)
            {
                let pos = CellPos::new(x, y);
                let p = Point::center(pos);
                let d = distance(maps, target, area.origin, i, p);
                if d > radius || (area.reach != Reach::Through && blocked(map, pos)) {
                    continue;
                }
                let direct = area.reach == Reach::Through
                    || (allowed_start(p) && segment(maps, target, area.origin, i, p).is_ok());
                if direct {
                    if i != target && playable(map, pos) {
                        result[i].push(pos);
                    }
                    if area.reach == Reach::Spread {
                        let landing = map.landing(pos);
                        best.insert(landing, cost(d));
                        queue.push(Reverse((cost(d), landing)));
                    }
                }
            }
        }
    }
    while let Some(Reverse((spent, node))) = queue.pop() {
        if best[&node] != spent {
            continue;
        }
        let map = &maps[node.floor];
        let from = Point::center(node.cell);
        for floor in [
            Some(node.floor),
            map.adjacent_floor(false),
            map.adjacent_floor(true),
        ]
        .into_iter()
        .flatten()
        {
            let other = &maps[floor];
            for y in node.cell.y.saturating_sub(1)..=(node.cell.y + 1).min(other.grid().rows() - 1)
            {
                for x in
                    node.cell.x.saturating_sub(1)..=(node.cell.x + 1).min(other.grid().cols() - 1)
                {
                    let pos = CellPos::new(x, y);
                    let dest = other.landing(pos);
                    let to = Point::center(pos);
                    let total =
                        spent.saturating_add(cost(distance(maps, node.floor, from, floor, to)));
                    if total > cost(radius)
                        || best.get(&dest).is_some_and(|&old| old <= total)
                        || blocked(other, pos)
                        || segment(maps, node.floor, from, floor, to).is_err()
                    {
                        continue;
                    }
                    if best.insert(dest, total).is_none() && playable(other, pos) {
                        result[floor].push(pos);
                    }
                    queue.push(Reverse((total, dest)));
                }
            }
        }
    }
    for cells in result {
        cells.sort_unstable();
        cells.dedup();
    }
}
