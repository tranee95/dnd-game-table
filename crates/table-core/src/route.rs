//! Shortest routes on the D&D grid. The search tracks the cost of the next diagonal.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::grid::CellPos;
use crate::pack::TexturePack;
use crate::scene::{CellKind, Scene};

pub(crate) fn diagonal_count(path: &[CellPos]) -> usize {
    path.windows(2)
        .filter(|pair| pair[0].x != pair[1].x && pair[0].y != pair[1].y)
        .count()
}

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
    blocked
}

/// Finds a shortest leg, excluding the starting cell.
pub(crate) fn find(
    scene: &Scene,
    pack: Option<&TexturePack>,
    from: CellPos,
    to: CellPos,
    next_diagonal_expensive: bool,
) -> Option<Vec<CellPos>> {
    let grid = scene.grid();
    if !grid.contains(from) || !grid.contains(to) {
        return None;
    }
    let cols = grid.cols();
    let index = |cell: CellPos| (cell.y * cols + cell.x) as usize;
    let cell_at = |index: usize| {
        let index = u32::try_from(index).unwrap_or_default();
        CellPos::new(index % cols, index / cols)
    };
    let blocked = blocked_cells(scene, pack);
    if blocked[index(to)] {
        return None;
    }
    if from == to {
        return Some(Vec::new());
    }

    let estimate = |cell: CellPos, parity: u32| {
        let dx = to.x.abs_diff(cell.x);
        let dy = to.y.abs_diff(cell.y);
        dx.max(dy) + dx.min(dy).midpoint(parity)
    };
    let start = index(from) * 2 + usize::from(next_diagonal_expensive);
    let mut costs = vec![u32::MAX; blocked.len() * 2];
    let mut parents = vec![0; costs.len()];
    let mut open = BinaryHeap::new();
    let remaining = estimate(from, u32::from(next_diagonal_expensive));
    costs[start] = 0;
    open.push(Reverse((remaining, remaining, start)));

    while let Some(Reverse((total, remaining, state))) = open.pop() {
        if total - remaining != costs[state] {
            continue;
        }
        let here = cell_at(state / 2);
        if here == to {
            let mut path = Vec::new();
            let mut step = state;
            while step != start {
                path.push(cell_at(step / 2));
                step = parents[step];
            }
            path.reverse();
            return Some(path);
        }

        for y in here.y.saturating_sub(1)..=(here.y + 1).min(grid.rows() - 1) {
            for x in here.x.saturating_sub(1)..=(here.x + 1).min(grid.cols() - 1) {
                let next = CellPos::new(x, y);
                let cell = index(next);
                if next == here || blocked[cell] {
                    continue;
                }
                let diagonal = x != here.x && y != here.y;
                if diagonal
                    && (blocked[index(CellPos::new(x, here.y))]
                        || blocked[index(CellPos::new(here.x, y))])
                {
                    continue;
                }
                let parity = state % 2 == 1;
                let cost = costs[state] + 1 + u32::from(diagonal && parity);
                let next_parity = parity ^ diagonal;
                let next_state = cell * 2 + usize::from(next_parity);
                if cost < costs[next_state] {
                    costs[next_state] = cost;
                    parents[next_state] = state;
                    let remaining = estimate(next, u32::from(next_parity));
                    open.push(Reverse((cost + remaining, remaining, next_state)));
                }
            }
        }
    }
    None
}
