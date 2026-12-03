use std::collections::VecDeque;

use crate::grid::{CellPos, GridSize};
use crate::pack::TexturePack;
use crate::scene::{CellKind, Scene};

use super::{
    MAX_ROOMS, Options, SizeError,
    terrain::{coordinate_hash, noise_key},
};

const SLOT: u32 = 8;
const DOOR: CellKind = CellKind::Door {
    open: false,
    secret: false,
};

pub(super) fn positions(grid: GridSize) -> impl Iterator<Item = CellPos> {
    (0..grid.rows()).flat_map(move |y| (0..grid.cols()).map(move |x| CellPos::new(x, y)))
}

pub(super) fn index(grid: GridSize, pos: CellPos) -> usize {
    pos.y as usize * grid.cols() as usize + pos.x as usize
}

pub(super) fn capacity(grid: GridSize) -> u32 {
    (grid.cols() / SLOT) * (grid.rows() / SLOT)
}

fn slot_layout(grid: GridSize, rooms: u32) -> Option<(u32, u32)> {
    (1..=(grid.cols() / SLOT).min(rooms))
        .filter_map(|cols| {
            let rows = rooms.div_ceil(cols);
            (rows <= grid.rows() / SLOT).then_some((cols, rows))
        })
        .min_by_key(|&(cols, rows)| {
            (
                cols * rows - rooms,
                (grid.cols() * rows).abs_diff(grid.rows() * cols),
            )
        })
}

fn suggest(grid: GridSize, rooms: u16) -> SizeError {
    let rooms = rooms.clamp(1, MAX_ROOMS);
    let suggested = (1..=u32::from(rooms))
        .filter_map(|cols| {
            let width = grid.cols().max(cols * SLOT);
            let height = grid.rows().max(u32::from(rooms).div_ceil(cols) * SLOT);
            GridSize::new(width, height).ok()
        })
        .min_by_key(|grid| (grid.cell_count(), grid.cols().abs_diff(grid.rows())))
        .unwrap_or(grid);
    SizeError { suggested, rooms }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Room {
    min: CellPos,
    max: CellPos,
    pub(super) role: &'static str,
}

impl Room {
    pub(super) fn center(self) -> CellPos {
        CellPos::new(
            self.min.x.midpoint(self.max.x),
            self.min.y.midpoint(self.max.y),
        )
    }

    pub(super) fn contains(self, p: CellPos) -> bool {
        (self.min.x..=self.max.x).contains(&p.x) && (self.min.y..=self.max.y).contains(&p.y)
    }

    pub(super) fn floor_cells(self) -> impl Iterator<Item = CellPos> {
        (self.min.y..=self.max.y)
            .flat_map(move |y| (self.min.x..=self.max.x).map(move |x| CellPos::new(x, y)))
    }

    pub(super) fn wall_cells(self) -> impl Iterator<Item = CellPos> {
        (self.min.x..=self.max.x)
            .flat_map(move |x| {
                [
                    CellPos::new(x, self.min.y - 1),
                    CellPos::new(x, self.max.y + 1),
                ]
            })
            .chain((self.min.y..=self.max.y).flat_map(move |y| {
                [
                    CellPos::new(self.min.x - 1, y),
                    CellPos::new(self.max.x + 1, y),
                ]
            }))
    }

    /// Elliptical cavern edges, with one to two cells of coherent variation.
    pub(super) fn ragged_edge(self, pos: CellPos, relief: f64) -> bool {
        let axis = |coord: u32, lo: u32, hi: u32| {
            f64::from((2 * coord).abs_diff(lo + hi)) / f64::from(hi - lo + 1)
        };
        let dx = axis(pos.x, self.min.x, self.max.x);
        let dy = axis(pos.y, self.min.y, self.max.y);
        dx * dx + dy * dy > 0.7 + relief * 0.4
    }

    fn protect(self, p: CellPos) -> bool {
        let c = self.center();
        let (dx, dy) = (p.x.abs_diff(c.x), p.y.abs_diff(c.y));
        dx == 0 || dy == 0 || dx <= 1 && dy <= 1
    }
}

#[derive(Debug)]
pub(super) struct Geometry {
    grid: GridSize,
    pub(super) kinds: Vec<CellKind>,
    pub(super) room_at: Vec<Option<usize>>,
    pub(super) reserved: Vec<bool>,
    pub(super) rooms: Vec<Room>,
    pub(super) goals: Vec<CellPos>,
}

impl Geometry {
    pub(super) fn new(options: Options) -> Result<Self, SizeError> {
        let Options { grid, rooms, seed } = options;
        let count = u32::from(rooms);
        let (cols, rows) = slot_layout(grid, count)
            .filter(|_| (1..=MAX_ROOMS).contains(&rooms))
            .ok_or_else(|| suggest(grid, rooms))?;
        let key = noise_key(seed, b"layout");
        let sizes = |side: u32, slots: u32, at: u32, sample: u64| {
            let begin = at * side / slots;
            let span = (at + 1) * side / slots - begin;
            // Leave a separate wall between room floors and the slot divider carrying corridors.
            let room = 4 + u32::try_from(sample % u64::from((span - 7).min(10))).unwrap_or(0);
            let offset =
                2 + u32::try_from((sample >> 32) % u64::from(span - room - 3)).unwrap_or(0);
            (begin + offset, begin + offset + room - 1)
        };
        let reverse = key & 1 == 0;
        let slots: Vec<_> = (0..count)
            .map(|i| {
                let (y, x) = (i / cols, i % cols);
                CellPos::new(
                    if (y % 2 == 1) ^ reverse {
                        cols - 1 - x
                    } else {
                        x
                    },
                    y,
                )
            })
            .collect();
        let rooms: Vec<_> = slots
            .iter()
            .enumerate()
            .map(|(i, &slot)| {
                let (left, right) = sizes(
                    grid.cols(),
                    cols,
                    slot.x,
                    coordinate_hash(key, slot.x, slot.y),
                );
                let (top, bottom) = sizes(
                    grid.rows(),
                    rows,
                    slot.y,
                    coordinate_hash(key ^ 1, slot.x, slot.y),
                );
                let role = match i {
                    0 => "hall",
                    1 => "guardroom",
                    2 => "storeroom",
                    _ if i + 1 == count as usize => "hall",
                    _ => ["guardroom", "storeroom", "prison"][i % 3],
                };
                Room {
                    min: CellPos::new(left, top),
                    max: CellPos::new(right, bottom),
                    role,
                }
            })
            .collect();
        let len = (grid.cols() * grid.rows()) as usize;
        let mut geometry = Self {
            grid,
            kinds: vec![CellKind::Void; len],
            room_at: vec![None; len],
            reserved: vec![false; len],
            rooms,
            goals: Vec::new(),
        };
        geometry.carve(&slots, cols, rows);
        Ok(geometry)
    }

    fn carve(&mut self, slots: &[CellPos], cols: u32, rows: u32) {
        let grid = self.grid;
        let first = self.rooms[0];
        let last = self.rooms[self.rooms.len() - 1];
        let entry = CellPos::new(first.center().x, 0);
        let exit = CellPos::new(last.center().x, grid.rows() - 1);
        self.goals.push(entry);
        for (i, &room) in self.rooms.iter().enumerate() {
            self.goals.push(room.center());
            for pos in room.floor_cells() {
                let j = index(grid, pos);
                self.kinds[j] = CellKind::Floor;
                self.room_at[j] = Some(i);
                self.reserved[j] = room.protect(pos);
            }
        }
        self.goals.push(exit);
        let entrance_door = CellPos::new(entry.x, first.min.y - 1);
        let exit_door = CellPos::new(exit.x, last.max.y + 1);
        self.aisle(entry, entrance_door);
        self.aisle(exit_door, exit);
        let mut doors = vec![entrance_door, exit_door];
        for (i, pair) in slots.windows(2).enumerate() {
            let (a, b) = (self.rooms[i], self.rooms[i + 1]);
            let (from, to, bend1, bend2) = if pair[0].y == pair[1].y {
                let toward_right = pair[0].x < pair[1].x;
                let x = pair[0].x.max(pair[1].x) * grid.cols() / cols;
                let from = if toward_right {
                    a.max.x + 1
                } else {
                    a.min.x - 1
                };
                let to = if toward_right {
                    b.min.x - 1
                } else {
                    b.max.x + 1
                };
                (
                    CellPos::new(from, a.center().y),
                    CellPos::new(to, b.center().y),
                    CellPos::new(x, a.center().y),
                    CellPos::new(x, b.center().y),
                )
            } else {
                let y = pair[1].y * grid.rows() / rows;
                (
                    CellPos::new(a.center().x, a.max.y + 1),
                    CellPos::new(b.center().x, b.min.y - 1),
                    CellPos::new(a.center().x, y),
                    CellPos::new(b.center().x, y),
                )
            };
            self.aisle(from, bend1);
            self.aisle(bend1, bend2);
            self.aisle(bend2, to);
            doors.extend([from, to]);
        }
        // Build walls from the full footprint after carving. Then replace portal cells with doors.
        for pos in positions(grid) {
            if self.kinds[index(grid, pos)] != CellKind::Floor {
                continue;
            }
            for near in adjacent(grid, pos) {
                let kind = &mut self.kinds[index(grid, near)];
                if *kind == CellKind::Void {
                    *kind = CellKind::Wall;
                }
            }
        }
        for door in doors {
            self.kinds[index(grid, door)] = DOOR;
        }
    }

    fn aisle(&mut self, a: CellPos, b: CellPos) {
        for y in a.y.min(b.y)..=a.y.max(b.y) {
            for x in a.x.min(b.x)..=a.x.max(b.x) {
                let i = index(self.grid, CellPos::new(x, y));
                self.kinds[i] = CellKind::Floor;
                self.reserved[i] = true;
            }
        }
    }
}

pub(super) fn adjacent(grid: GridSize, pos: CellPos) -> impl Iterator<Item = CellPos> {
    [
        pos.x.checked_sub(1).map(|x| CellPos::new(x, pos.y)),
        pos.y.checked_sub(1).map(|y| CellPos::new(pos.x, y)),
        Some(CellPos::new(pos.x + 1, pos.y)),
        Some(CellPos::new(pos.x, pos.y + 1)),
    ]
    .into_iter()
    .flatten()
    .filter(move |&p| grid.contains(p))
}

pub(super) fn reachable(
    scene: &Scene,
    pack: &TexturePack,
    goals: &[CellPos],
    outdoor: bool,
) -> bool {
    let grid = scene.grid();
    if !goals.iter().all(|&pos| grid.contains(pos)) {
        return false;
    }
    let Some(&entry) = goals.first() else {
        return true;
    };
    let mut blocked: Vec<_> = positions(grid)
        .map(|pos| {
            scene.cell(pos).is_none_or(|cell| {
                (cell.kind.blocks().movement
                    && !(outdoor && cell.kind == CellKind::Void)
                    && cell.kind.opening().is_none())
                    || pack.material_for(cell).flow
            })
        })
        .collect();

    // Crossings make flowing terrain traversable. Blocking props still win below.
    for object in scene.objects().iter().filter(|object| {
        pack.prop(&object.prop)
            .is_some_and(|prop| prop.placement == crate::placement::Placement::Crossing)
    }) {
        let (w, h) = object.footprint();
        for y in object.pos.y..object.pos.y + h {
            for x in object.pos.x..object.pos.x + w {
                let pos = CellPos::new(x, y);
                if scene
                    .cell(pos)
                    .is_some_and(|cell| !cell.kind.is_partition())
                {
                    blocked[index(grid, pos)] = false;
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
                blocked[index(grid, CellPos::new(x, y))] = true;
            }
        }
    }
    let mut seen = vec![false; blocked.len()];
    let mut pending = VecDeque::new();
    if !blocked[index(grid, entry)] {
        seen[index(grid, entry)] = true;
        pending.push_back(entry);
    }
    while let Some(pos) = pending.pop_front() {
        for near in adjacent(grid, pos) {
            let i = index(grid, near);
            if !std::mem::replace(&mut seen[i], true) && !blocked[i] {
                pending.push_back(near);
            }
        }
    }
    goals
        .iter()
        .all(|&pos| seen[index(grid, pos)] && !blocked[index(grid, pos)])
}
