//! Shortest routes on the D&D grid. The search tracks the cost of the next diagonal.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use crate::grid::CellPos;
use crate::pack::TexturePack;
use crate::scene::{CellKind, Landing, Scene};

/// Terrain is queried only for visited cells. Index prop footprints once per visited floor.
struct Obstacles<'a> {
    floor: std::borrow::Cow<'a, Scene>,
    has_lower: bool,
    props: HashMap<CellPos, bool>,
}

impl<'a> Obstacles<'a> {
    fn new(scene: &'a Scene, index: usize, pack: Option<&TexturePack>) -> Self {
        let floor = scene.at_floor(index);
        let has_lower = floor.adjacent_floor(false).is_some();
        let mut props = HashMap::new();
        for object in floor.objects() {
            let blocks = object.blocks.movement;
            if !blocks
                && pack
                    .and_then(|p| p.prop(&object.prop))
                    .is_none_or(|prop| prop.placement != crate::placement::Placement::Crossing)
            {
                continue;
            }
            let (w, h) = object.footprint();
            for y in object.pos.y..object.pos.y + h {
                for x in object.pos.x..object.pos.x + w {
                    *props.entry(CellPos::new(x, y)).or_default() |= blocks;
                }
            }
        }
        Self {
            floor,
            has_lower,
            props,
        }
    }

    fn blocked(&self, pos: CellPos, pack: Option<&TexturePack>) -> bool {
        // A basement does not turn outdoor ground into a hole. Empty
        // underground cells and gaps in upper storeys have no walking surface.
        let Some(cell) = self.floor.terrain_cell(pos) else {
            return true;
        };
        if !self.floor.active_surface_at(pos, self.has_lower) {
            return true;
        }
        if let Some(&blocks) = self.props.get(&pos)
            && (blocks || !cell.kind.is_partition())
        {
            return blocks;
        }
        cell.kind != CellKind::Void && cell.kind.blocks().movement
            || pack.is_some_and(|p| p.material_for(cell).flow)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Measure {
    pub floor: usize,
    pub feet: u64,
    pub expensive: bool,
}
pub type RouteLeg = Vec<(CellPos, Measure)>;

pub(crate) fn accessible(scene: &Scene, pack: Option<&TexturePack>, end: Landing) -> bool {
    !Obstacles::new(scene, end.floor, pack).blocked(end.cell, pack)
}

fn walk_bound(a: CellPos, b: CellPos, expensive: bool) -> u64 {
    let x = a.x.abs_diff(b.x);
    let y = a.y.abs_diff(b.y);
    5 * u64::from(x.max(y) + x.min(y).midpoint(u32::from(expensive)))
}

struct Flights {
    // For each entrance, a lower bound from its far end to the destination.
    approaches: HashMap<usize, Vec<(CellPos, u64)>>,
    exits: HashMap<Landing, (Landing, u64)>,
}
impl Flights {
    fn new(scene: &Scene, goal: Landing) -> Self {
        let mut flights = Self {
            approaches: HashMap::new(),
            exits: HashMap::new(),
        };
        // A manual shortcut may cost less than its planar displacement. Scale the
        // Chebyshev bound so that it remains valid even after other flights.
        let span = |a: CellPos, b: CellPos| u64::from(a.x.abs_diff(b.x).max(a.y.abs_diff(b.y)));
        let scale = scene
            .stairs()
            .iter()
            .filter_map(|s| {
                s.feet(scene)
                    .checked_div(span(s.ends[0].cell, s.ends[1].cell))
            })
            .fold(5, u64::min);
        for stair in scene.stairs() {
            let length = stair.feet(scene);
            let [a, b] = stair.ends;
            for (near, far) in [(a, b), (b, a)] {
                flights.exits.insert(near, (far, length));
                flights
                    .approaches
                    .entry(near.floor)
                    .or_default()
                    .push((near.cell, length + scale * span(far.cell, goal.cell)));
            }
        }
        flights
    }
    fn estimate(&self, end: Landing, goal: Landing, parity: bool) -> u64 {
        let direct = (end.floor == goal.floor).then(|| walk_bound(end.cell, goal.cell, parity));
        self.approaches
            .get(&end.floor)
            .into_iter()
            .flatten()
            .map(|(cell, rest)| walk_bound(end.cell, *cell, parity) + rest)
            .chain(direct)
            .min()
            .unwrap_or(0)
    }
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
    let flights = Flights::new(scene, to);
    if from.floor != to.floor
        && (!flights.approaches.contains_key(&from.floor)
            || !flights.approaches.contains_key(&to.floor))
    {
        return None;
    }
    let mut obstacles = HashMap::new();
    let mut blocked = |p: Landing| {
        obstacles
            .entry(p.floor)
            .or_insert_with(|| Obstacles::new(scene, p.floor, pack))
            .blocked(p.cell, pack)
    };
    if blocked(from) || blocked(to) {
        return None;
    }
    let start = (from, initial.expensive);
    let mut costs = HashMap::from([(start, initial.feet)]);
    let mut parents = HashMap::new();
    let remaining = flights.estimate(from, to, initial.expensive);
    let mut open = BinaryHeap::from([Reverse((initial.feet + remaining, remaining, start))]);
    while let Some(Reverse((total, remaining, state @ (here, parity)))) = open.pop() {
        let feet = total - remaining;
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
                let remaining = flights.estimate(next, to, expensive);
                open.push(Reverse((cost + remaining, remaining, next_state)));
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
        if let Some(&(other, distance)) = flights.exits.get(&here)
            && !blocked(other)
        {
            visit(other, parity, distance);
        }
    }
    None
}
