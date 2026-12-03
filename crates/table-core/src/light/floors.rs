//! Shortest paths between authored openings. Costs use thousandths of a foot.
use super::{CELL_FT, LightLevel, LightMap, LightSource, ray_clear};
use crate::grid::CellPos;
use crate::scene::{BalconyCell, Ceiling, Landing, Scene};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

type Passages = HashMap<Landing, Vec<(Landing, u64)>>;
const STEP: u64 = CELL_FT as u64 * 1000;

fn passages(floors: &[Scene]) -> Passages {
    let mut links = Passages::new();
    let mut link = |a: Landing, b: Landing, cost| {
        if [a, b]
            .iter()
            .all(|p| !floors[p.floor].blocks_at(p.cell).light)
        {
            links.entry(a).or_default().push((b, cost));
            links.entry(b).or_default().push((a, cost));
        }
    };
    for upper in floors {
        let Some(index) = upper.adjacent_floor(false) else {
            continue;
        };
        let lower = &floors[index];
        let rise_ft = lower
            .floor()
            .elevation_ft
            .abs_diff(upper.floor().elevation_ft);
        if matches!(lower.floor().ceiling, Ceiling::Feet(height) if height < rise_ft) {
            continue;
        }
        let rise = u64::from(rise_ft) * 1000;
        for (&pos, mark) in upper.balcony() {
            if mark.opening {
                link(upper.landing(pos), lower.landing(pos), rise);
            }
            for (side, edge) in BalconyCell::SIDES.into_iter().zip(mark.edges) {
                if edge.is_some()
                    && let Some(outside) = side.neighbor(pos)
                    && upper.grid().contains(outside)
                    && !upper.blocks_at(outside).light
                    && !upper
                        .balcony()
                        .get(&outside)
                        .is_some_and(|m| m.deck && !m.opening)
                {
                    link(upper.landing(pos), lower.landing(outside), rise + STEP);
                }
            }
        }
    }
    for stair in floors[0].stairs().iter().filter(|s| s.open) {
        let [a, b] = stair.ends;
        let rise = floors[a.floor]
            .floor()
            .elevation_ft
            .abs_diff(floors[b.floor].floor().elevation_ft);
        let dx = u64::from(a.cell.x.abs_diff(b.cell.x)) * STEP;
        let dy = u64::from(a.cell.y.abs_diff(b.cell.y)) * STEP;
        link(
            a,
            b,
            ceil_root(
                u128::from(dx).pow(2) + u128::from(dy).pow(2) + (u128::from(rise) * 1000).pow(2),
            ),
        );
    }
    links
}

fn ceil_root(square: u128) -> u64 {
    let root = square.isqrt();
    u64::try_from(root + u128::from(root * root != square)).unwrap_or(u64::MAX)
}

struct Wave {
    best: HashMap<Landing, u64>,
    queue: BinaryHeap<Reverse<(u64, Landing)>>,
    limit: u64,
}

impl Wave {
    fn visit(&mut self, point: Landing, cost: u64) {
        if cost <= self.limit && self.best.get(&point).is_none_or(|&old| cost < old) {
            self.best.insert(point, cost);
            self.queue.push(Reverse((cost, point)));
        }
    }

    // Visible cells use the established circular radius. A wave that turns around
    // an obstruction can continue by orthogonal and diagonal grid steps.
    fn fan(
        &mut self,
        floor: &Scene,
        origin: CellPos,
        spent: u64,
        blocks: &impl Fn(CellPos) -> bool,
    ) {
        let radius = u32::try_from((self.limit - spent) / STEP).unwrap_or(u32::MAX);
        for y in origin.y.saturating_sub(radius)
            ..=origin.y.saturating_add(radius).min(floor.grid().rows() - 1)
        {
            for x in origin.x.saturating_sub(radius)
                ..=origin.x.saturating_add(radius).min(floor.grid().cols() - 1)
            {
                let pos = CellPos::new(x, y);
                let dx = u64::from(origin.x.abs_diff(x)) * STEP;
                let dy = u64::from(origin.y.abs_diff(y)) * STEP;
                let cost = spent + ceil_root(u128::from(dx * dx + dy * dy));
                if cost <= self.limit && ray_clear(origin, pos, blocks) {
                    self.visit(floor.landing(pos), cost);
                }
            }
        }
    }

    fn neighbors(
        &mut self,
        floor: &Scene,
        pos: CellPos,
        spent: u64,
        blocks: &impl Fn(CellPos) -> bool,
    ) {
        for y in pos.y.saturating_sub(1)..=(pos.y + 1).min(floor.grid().rows() - 1) {
            for x in pos.x.saturating_sub(1)..=(pos.x + 1).min(floor.grid().cols() - 1) {
                let diagonal = x != pos.x && y != pos.y;
                if diagonal && blocks(CellPos::new(pos.x, y)) && blocks(CellPos::new(x, pos.y)) {
                    continue;
                }
                self.visit(
                    floor.landing(CellPos::new(x, y)),
                    spent + if diagonal { 7072 } else { STEP },
                );
            }
        }
    }
}

pub(crate) fn illuminate(
    map: &mut LightMap,
    target: usize,
    floors: &[Scene],
    sources: &[Vec<LightSource>],
) {
    let links = passages(floors);
    if links.is_empty() {
        return;
    }
    let blockers: Vec<_> = floors.iter().map(super::blockers).collect();
    for (index, lights) in sources.iter().enumerate() {
        for source in lights {
            let bright = u64::from(source.bright_ft) * 1000;
            let limit = bright + u64::from(source.dim_ft) * 1000;
            if limit == 0 || !floors[index].grid().contains(source.pos) {
                continue;
            }
            let start = floors[index].landing(source.pos);
            let mut wave = Wave {
                best: HashMap::new(),
                queue: BinaryHeap::new(),
                limit,
            };
            wave.visit(start, 0);
            while let Some(Reverse((spent, point))) = wave.queue.pop() {
                if wave.best[&point] != spent {
                    continue;
                }
                let floor = &floors[point.floor];
                if point.floor == target {
                    let i = (point.cell.y * map.grid.cols() + point.cell.x) as usize;
                    let level = if bright > 0 && spent <= bright {
                        LightLevel::Bright
                    } else {
                        LightLevel::Dim
                    };
                    map.levels[i] = level.max(map.levels[i]);
                }
                if point != start && blockers[point.floor](point.cell) {
                    continue;
                }
                if point == start || links.contains_key(&point) {
                    wave.fan(floor, point.cell, spent, &blockers[point.floor]);
                }
                if let Some(exits) = links.get(&point) {
                    for &(exit, cost) in exits {
                        wave.visit(exit, spent + cost);
                    }
                }
                wave.neighbors(floor, point.cell, spent, &blockers[point.floor]);
            }
        }
    }
}
