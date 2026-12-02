//! Shortest routes on the D&D grid. The search tracks the cost of the next diagonal.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use crate::grid::CellPos;
use crate::pack::TexturePack;
use crate::scene::{CellKind, Landing, Scene};

fn blocked_cells(scene: &Scene, pack: Option<&TexturePack>) -> Vec<bool> {
    let grid = scene.grid();
    let cols = grid.cols();
    let index = |cell: CellPos| (cell.y * cols + cell.x) as usize;
    let mut blocked: Vec<bool> = (0..cols * grid.rows())
        .map(|i| {
            scene
                .cell(CellPos::new(i % cols, i / cols))
                .is_some_and(|cell| {
                    (cell.kind != CellKind::Void && cell.kind.blocks().movement)
                        || pack.is_some_and(|pack| pack.material_for(cell).flow)
                })
        })
        .collect();
    if let Some(pack) = pack {
        for object in scene.objects().iter().filter(|object| {
            pack.prop(&object.prop)
                .is_some_and(|prop| prop.placement == crate::placement::Placement::Crossing)
        }) {
            let (width, height) = object.footprint();
            for y in object.pos.y..object.pos.y + height {
                for x in object.pos.x..object.pos.x + width {
                    let cell = CellPos::new(x, y);
                    if scene.cell(cell).is_some_and(|c| !c.kind.is_partition()) {
                        blocked[index(cell)] = false;
                    }
                }
            }
        }
    }
    for object in scene
        .objects()
        .iter()
        .filter(|object| object.blocks.movement)
    {
        let (width, height) = object.footprint();
        for y in object.pos.y..object.pos.y + height {
            for x in object.pos.x..object.pos.x + width {
                blocked[index(CellPos::new(x, y))] = true;
            }
        }
    }
    let above_ground = scene.adjacent_floor(false).is_some();
    if above_ground {
        for (i, b) in blocked.iter_mut().enumerate() {
            let i = u32::try_from(i).unwrap_or_default();
            let cell = CellPos::new(i % cols, i / cols);
            *b |= scene.cell(cell).is_none_or(|c| c.kind == CellKind::Void)
                || scene.balcony().get(&cell).is_some_and(|m| m.opening);
        }
    }
    blocked
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Measure {
    pub floor: usize,
    pub feet: u64,
    pub expensive: bool,
}
pub type RouteLeg = Vec<(CellPos, Measure)>;

pub(crate) fn accessible(scene: &Scene, pack: Option<&TexturePack>, end: Landing) -> bool {
    let floor = scene.at_floor(end.floor);
    floor.grid().contains(end.cell) && !blocked_cells(&floor, pack)[index(scene, end.cell)]
}
fn index(scene: &Scene, cell: CellPos) -> usize {
    (cell.y * scene.grid().cols() + cell.x) as usize
}

/// Searches the grid and bidirectional flights in one graph, with parity in every state.
pub(crate) fn find(
    scene: &Scene,
    pack: Option<&TexturePack>,
    from: Landing,
    to: Landing,
    initial: Measure,
) -> Option<RouteLeg> {
    let grid = scene.grid();
    if !grid.contains(from.cell) || !grid.contains(to.cell) {
        return None;
    }
    let multilevel = !scene.stairs().is_empty();
    if !multilevel && from.floor != to.floor {
        return None;
    }
    let mut masks = HashMap::new();
    let mut blocked = |p: Landing| {
        let mask = masks.entry(p.floor).or_insert_with(|| {
            let floor = scene.at_floor(p.floor);
            blocked_cells(&floor, pack)
        });
        mask[index(scene, p.cell)]
    };
    if blocked(from) || blocked(to) {
        return None;
    }
    let estimate = |end: Landing| {
        if multilevel {
            0
        } else {
            5 * u64::from(
                to.cell
                    .x
                    .abs_diff(end.cell.x)
                    .max(to.cell.y.abs_diff(end.cell.y)),
            )
        }
    };
    let start = (from, initial.expensive);
    let mut costs = HashMap::from([(start, initial.feet)]);
    let mut parents = HashMap::new();
    let mut open = BinaryHeap::from([Reverse((
        initial.feet + estimate(from),
        initial.feet,
        start,
    ))]);
    while let Some(Reverse((_, feet, state @ (here, parity)))) = open.pop() {
        if costs[&state] != feet {
            continue;
        }
        if here == to {
            let mut path = Vec::new();
            let mut cursor = state;
            while cursor != start {
                path.push((
                    cursor.0.cell,
                    Measure {
                        floor: cursor.0.floor,
                        feet: costs[&cursor],
                        expensive: cursor.1,
                    },
                ));
                cursor = parents[&cursor];
            }
            path.reverse();
            return Some(path);
        }
        let mut visit = |next: Landing, expensive: bool, distance: u64| {
            let next_state = (next, expensive);
            let Some(cost) = feet.checked_add(distance) else {
                return;
            };
            if costs.get(&next_state).is_none_or(|old| cost < *old) {
                costs.insert(next_state, cost);
                parents.insert(next_state, state);
                open.push(Reverse((
                    cost.saturating_add(estimate(next)),
                    cost,
                    next_state,
                )));
            }
        };
        let cell = here.cell;
        let on_floor = |x, y| Landing {
            cell: CellPos::new(x, y),
            ..here
        };
        for y in cell.y.saturating_sub(1)..=(cell.y + 1).min(grid.rows() - 1) {
            for x in cell.x.saturating_sub(1)..=(cell.x + 1).min(grid.cols() - 1) {
                let next = on_floor(x, y);
                let diagonal = x != cell.x && y != cell.y;
                if next == here
                    || blocked(next)
                    || diagonal && (blocked(on_floor(x, cell.y)) || blocked(on_floor(cell.x, y)))
                {
                    continue;
                }
                visit(
                    next,
                    parity ^ diagonal,
                    if parity && diagonal { 10 } else { 5 },
                );
            }
        }
        if let Some(stair) = scene.stair_at(here)
            && let Some(other) = stair.other(here)
            && !blocked(other)
        {
            visit(other, parity, stair.feet(scene));
        }
    }
    None
}
