//! Spell rays and radius-limited waves on the shared grid, in cell units.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use super::{Area, Point, Reach, Shape, cells_of, covered};
use crate::grid::CellPos;
use crate::scene::{BalconyCell, Ceiling, CellKind, GateSide, Landing, Scene};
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
    playable(map, pos) && !blocked(map, pos)
}

fn blocked(map: &Scene, pos: CellPos) -> bool {
    map.cell(pos).is_none_or(|c| {
        if c.kind == CellKind::Void {
            // Empty space above a mapped lower floor can carry a wave.
            map.lower_floor_cell(pos)
                .is_none_or(|lower| lower.kind == CellKind::Void)
        } else {
            map.blocks_at(pos).areas
        }
    })
}

fn elevation(map: &Scene) -> f32 {
    map.floor().elevation_ft as f32 / 5.0
}

fn distance(maps: &[Scene], a: usize, p: Point, b: usize, q: Point) -> f32 {
    p.distance(q)
        .hypot(elevation(&maps[a]) - elevation(&maps[b]))
}

fn aperture(upper: &Scene, pos: CellPos, toward: Point) -> bool {
    if blocked(upper, pos) {
        return false;
    }
    let mark = upper.balcony().get(&pos).copied().unwrap_or_default();
    if mark.opening
        || upper
            .stairs()
            .iter()
            .any(|s| s.open && s.ends.contains(&upper.landing(pos)))
    {
        return true;
    }
    for (side, edge) in BalconyCell::SIDES.into_iter().zip(mark.edges) {
        let outward = match side {
            GateSide::North => -toward.y,
            GateSide::South => toward.y,
            GateSide::East => toward.x,
            GateSide::West => -toward.x,
        };
        if outward > 0.0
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
    maps: &[Scene],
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
        let outside = if dz > 0.0 { -1.0 } else { 1.0 };
        let direction = Point::new(dx * outside, dy * outside);
        let t = (height_at_floor - start_height) / dz;
        // At an intersection approach from inside the ray segment.
        let crossing = |t: f32| cell(at(t.clamp(0.00001, 0.99999)));
        let pos = crossing(t);
        if !aperture(upper, pos, direction) {
            return Err(upper.landing(pos));
        }
        if let Some(lower) = upper.adjacent_floor(false)
            && let Ceiling::Feet(height) = maps[lower].floor().ceiling
        {
            let ceiling = elevation(&maps[lower]) + cells_of(height);
            if ceiling < height_at_floor && ceiling > start_height.min(end_height) {
                let cp = crossing((ceiling - start_height) / dz);
                if !aperture(upper, cp, direction) {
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
        let height_at_floor = start_height + dz * mid;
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
    segment(
        maps,
        caster.floor,
        Point::center(caster.cell),
        target,
        area.origin,
    )?;
    let mut result = vec![Vec::new(); maps.len()];
    result[target] = covered(&maps[target], &area)
        .into_iter()
        .filter(|&p| playable(&maps[target], p))
        .collect();
    let Shape::Sphere { radius_ft } = area.shape else {
        return Ok(result);
    };
    let radius = cells_of(radius_ft);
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
                    let total = spent + cost(distance(maps, node.floor, from, floor, to));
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
    for cells in &mut result {
        cells.sort_unstable();
        cells.dedup();
    }
    Ok(result)
}
