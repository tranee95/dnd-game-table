use std::collections::VecDeque;

use crate::grid::{CellPos, GridSize};
use crate::pack::TexturePack;
use crate::scene::{CellKind, Scene, WallPath};
use crate::walls::Masonry;

use super::{
    MAX_ROOMS, Options, SizeError,
    district::{MIN, Plan, Site, sample},
    terrain::{coordinate_hash, noise_key},
};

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
    (grid.cols() / MIN) * (grid.rows() / MIN)
}

pub(super) fn can_loop(grid: GridSize) -> bool {
    grid.rows().min(grid.cols()) >= 2 * MIN
}

fn suggest(grid: GridSize, rooms: u16) -> SizeError {
    let rooms = rooms.clamp(1, MAX_ROOMS);
    let suggested = (1..=u32::from(rooms))
        .filter_map(|cols| {
            let width = grid.cols().max(cols * MIN);
            let height = grid.rows().max(u32::from(rooms).div_ceil(cols) * MIN);
            GridSize::new(width, height).ok()
        })
        .min_by_key(|grid| (grid.cell_count(), grid.cols().abs_diff(grid.rows())))
        .unwrap_or(grid);
    SizeError { suggested, rooms }
}

#[derive(Debug, Clone, Copy)]
enum Shape {
    Rectangle,
    Oval(u8),
    Alcove,
    Chamfer,
    Cross,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Room {
    min: CellPos,
    max: CellPos,
    shape: Shape,
    pub(super) role: &'static str,
}

impl Room {
    fn fit(site: Site, i: usize, plan: &Plan, theme: &str, key: u64, route_key: u64) -> Self {
        let focal = i == plan.focal;
        let span_bounds = |begin: u32, span: u32, variation: u64| {
            let limit = (span - 4).min(if focal { 25 } else { 16 });
            let shrink = if focal {
                0
            } else {
                sample(variation, (limit - 4).min(limit / 3) + 1)
            };
            let len = limit - shrink;
            let slack = span - len - 4;
            let offset = if plan.formal {
                slack / 2
            } else {
                sample(variation >> 32, slack + 1)
            };
            let low = begin + 2 + offset;
            (low, low + len - 1)
        };
        let (x, right) = span_bounds(site.x, site.w, coordinate_hash(key, site.x, site.y));
        let (y, bottom) = span_bounds(site.y, site.h, coordinate_hash(!key, site.x, site.y));
        let role = match i {
            0 => "hall",
            _ if focal || i + 1 == plan.sites.len() => "hall",
            1 => "guardroom",
            2 => "storeroom",
            _ => ["guardroom", "storeroom", "prison"][i % 3],
        };
        let variation = coordinate_hash(route_key, site.x, site.y);
        let shape = match theme {
            "roads_crossings" if i % 4 != 2 => Shape::Oval(3),
            "starter_caves" if i % 3 != 1 => Shape::Oval(4),
            "crypt_cave" if i % 3 == 1 => Shape::Oval(3),
            "starter_forest" if i.is_multiple_of(2) => Shape::Oval(3),
            "starter_coast" | "starter_marsh" if i.is_multiple_of(3) => Shape::Oval(3),
            _ if right - x < 4 || bottom - y < 4 => Shape::Rectangle,
            _ if focal && plan.formal => Shape::Chamfer,
            _ => match variation % 7 {
                0 => Shape::Oval(0),
                1 => Shape::Alcove,
                2 | 3 => Shape::Cross,
                4 => Shape::Chamfer,
                _ => Shape::Rectangle,
            },
        };
        Self {
            min: CellPos::new(x, y),
            max: CellPos::new(right, bottom),
            role,
            shape,
        }
    }

    pub(super) fn columns(self) -> Option<[CellPos; 4]> {
        let center = self.center();
        let (w, h) = (self.max.x - self.min.x + 1, self.max.y - self.min.y + 1);
        if w < 9 || h < 9 {
            return None;
        }
        let (x, y) = (w / 4, h / 4);
        Some([
            CellPos::new(center.x - x, center.y - y),
            CellPos::new(center.x + x, center.y - y),
            CellPos::new(center.x - x, center.y + y),
            CellPos::new(center.x + x, center.y + y),
        ])
    }

    // Slide the doorway towards the next room along a flat wall. Keep
    // the entire path from the threshold to the central aisle inside.
    fn portal(self, across: bool, positive: bool, peer: CellPos) -> CellPos {
        let c = self.center();
        let (lo, hi, mid, target) = if across {
            (self.min.y, self.max.y, c.y, peer.y)
        } else {
            (self.min.x, self.max.x, c.x, peer.x)
        };
        let step = |v| {
            if across {
                CellPos::new(if positive { self.max.x } else { self.min.x }, v)
            } else {
                CellPos::new(v, if positive { self.max.y } else { self.min.y })
            }
        };
        let v = (lo + 1..hi)
            .filter(|&v| {
                let p = step(v);
                if across {
                    (p.x.min(c.x)..=p.x.max(c.x)).all(|x| self.contains(CellPos::new(x, v)))
                } else {
                    (p.y.min(c.y)..=p.y.max(c.y)).all(|y| self.contains(CellPos::new(v, y)))
                }
            })
            .min_by_key(|&v| (v.abs_diff(target), v.abs_diff(mid)))
            .unwrap_or(mid);
        let mut p = step(v);
        let along = if across { &mut p.x } else { &mut p.y };
        *along = if positive { *along + 1 } else { *along - 1 };
        p
    }

    pub(super) fn center(self) -> CellPos {
        CellPos::new(
            self.min.x.midpoint(self.max.x),
            self.min.y.midpoint(self.max.y),
        )
    }

    fn oval(self) -> Option<WallPath> {
        let Shape::Oval(roughness) = self.shape else {
            return None;
        };
        Some(WallPath::Oval {
            min: CellPos::new(self.min.x - 1, self.min.y - 1),
            max: CellPos::new(self.max.x + 1, self.max.y + 1),
            roughness,
        })
    }

    pub(super) fn contains(self, p: CellPos) -> bool {
        if !(self.min.x..=self.max.x).contains(&p.x) || !(self.min.y..=self.max.y).contains(&p.y) {
            return false;
        }
        if self.protect(p) {
            return true;
        }
        let dx = (p.x - self.min.x).min(self.max.x - p.x);
        let dy = (p.y - self.min.y).min(self.max.y - p.y);
        let w = self.max.x - self.min.x + 1;
        let h = self.max.y - self.min.y + 1;
        match self.shape {
            Shape::Cross => dx >= w / 4 || dy >= h / 4,
            Shape::Chamfer => dx + dy >= w.min(h) / 4,
            Shape::Rectangle => true,
            Shape::Alcove => p.x <= self.center().x || p.y >= self.center().y,
            // Use the same outer curve for the floor and the editor's wall rim.
            // Shrinking its axes independently leaves gaps in elongated ovals.
            Shape::Oval(_) => self.oval().is_some_and(|path| {
                Masonry::path_uv(path, p, [0.5; 2])[1] <= 1. && !Masonry::on_rim(path, p)
            }),
        }
    }

    pub(super) fn floor_cells(self) -> impl Iterator<Item = CellPos> {
        (self.min.y..=self.max.y)
            .flat_map(move |y| (self.min.x..=self.max.x).map(move |x| CellPos::new(x, y)))
            .filter(move |&p| self.contains(p))
    }

    pub(super) fn wall_cells(self) -> impl Iterator<Item = CellPos> {
        (self.min.y - 1..=self.max.y + 1)
            .flat_map(move |y| (self.min.x - 1..=self.max.x + 1).map(move |x| CellPos::new(x, y)))
            .filter(move |&p| {
                !self.contains(p)
                    && (self.oval().is_some_and(|path| Masonry::on_rim(path, p))
                        || [
                            CellPos::new(p.x - 1, p.y),
                            CellPos::new(p.x + 1, p.y),
                            CellPos::new(p.x, p.y - 1),
                            CellPos::new(p.x, p.y + 1),
                        ]
                        .into_iter()
                        .any(|near| self.contains(near)))
            })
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
    pub(super) crossing: Option<CellPos>,
    pub(super) goals: Vec<CellPos>,
}

impl Geometry {
    pub(super) fn new(options: Options, theme: &str, secondary: bool) -> Result<Self, SizeError> {
        let Options { grid, rooms, seed } = options;
        let count = u32::from(rooms);
        if !(1..=MAX_ROOMS).contains(&rooms) || count > capacity(grid) {
            return Err(suggest(grid, rooms));
        }
        let plan = Plan::new(grid, count, seed, theme);
        let key = noise_key(seed, b"layout");
        let route_key = if secondary {
            noise_key(seed, b"storey")
        } else {
            seed
        };
        let rooms = plan
            .sites
            .iter()
            .enumerate()
            .map(|(i, &site)| Room::fit(site, i, &plan, theme, key, route_key))
            .collect();
        let len = (grid.cols() * grid.rows()) as usize;
        let mut geometry = Self {
            grid,
            kinds: vec![CellKind::Void; len],
            room_at: vec![None; len],
            reserved: vec![false; len],
            rooms,
            goals: Vec::new(),
            crossing: None,
        };
        geometry.carve(
            &plan,
            route_key,
            secondary,
            matches!(
                theme,
                "starter_caves"
                    | "crypt_cave"
                    | "starter_forest"
                    | "starter_marsh"
                    | "starter_coast"
                    | "starter_volcanic"
            ),
        );
        Ok(geometry)
    }

    pub(super) fn light_rooms(&self, scene: &mut Scene) {
        for room in &self.rooms {
            let c = room.center();
            let wall = |p: &CellPos| {
                scene
                    .cell(*p)
                    .is_some_and(|cell| cell.kind == CellKind::Wall)
            };
            let near = room
                .wall_cells()
                .filter(wall)
                .min_by_key(|p| (p.y.abs_diff(c.y), p.x));
            let far = room.columns().and_then(|_| {
                room.wall_cells()
                    .filter(wall)
                    .min_by_key(|p| (p.y.abs_diff(c.y), std::cmp::Reverse(p.x)))
            });
            for p in [near, far].into_iter().flatten() {
                if scene.lights().iter().all(|l| l.source.pos != p) {
                    let _ = scene.add_light(crate::light::LightSource::torch(p));
                }
            }
        }
    }

    pub(super) fn finish_contours(&self, scene: &mut Scene) {
        use crate::scene::WallDetail;
        for &room in &self.rooms {
            let Some(path) = room.oval() else { continue };
            for p in room.wall_cells() {
                if scene
                    .cell(p)
                    .is_some_and(|cell| cell.kind == CellKind::Wall)
                {
                    scene.set_wall_detail(
                        p,
                        Some(WallDetail {
                            path,
                            rounded: true,
                            opening: None,
                        }),
                    );
                }
            }
            for p in room.floor_cells() {
                if adjacent(self.grid, p).any(|q| !room.contains(q)) {
                    scene.set_ground_corner(p, true);
                }
            }
        }
    }

    fn connect(&mut self, plan: &Plan, i: usize, j: usize, key: u64, doors: &mut Vec<CellPos>) {
        let (a, b) = (plan.sites[i], plan.sites[j]);
        let across = a.x + a.w == b.x || b.x + b.w == a.x;
        let positive = if across { a.x < b.x } else { a.y < b.y };
        let (src, dst) = (self.rooms[i], self.rooms[j]);
        let from = src.portal(across, positive, dst.center());
        let to = dst.portal(across, !positive, src.center());
        let bend = |p: CellPos| {
            if across {
                CellPos::new(a.x.max(b.x), p.y)
            } else {
                CellPos::new(p.x, a.y.max(b.y))
            }
        };
        let align = |p: CellPos, c: CellPos| {
            if across {
                CellPos::new(c.x, p.y)
            } else {
                CellPos::new(p.x, c.y)
            }
        };
        let (first_bend, second_bend) = (bend(from), bend(to));
        if plan.formal || coordinate_hash(key, from.x, from.y) & 1 == 0 {
            self.widen(from, first_bend);
            self.widen(first_bend, second_bend);
            self.widen(second_bend, to);
        }
        self.aisle(align(from, src.center()), from);
        self.aisle(from, first_bend);
        self.aisle(first_bend, second_bend);
        self.aisle(second_bend, to);
        self.aisle(to, align(to, dst.center()));
        doors.extend([from, to]);
    }

    fn approach_bridge(&mut self, plan: &Plan, line: u32, key: u64, doors: &mut Vec<CellPos>) {
        let x = self.grid.cols() / 4 + sample(key, self.grid.cols() / 2);
        self.crossing = Some(CellPos::new(x, line - 1));
        self.aisle(CellPos::new(x, line - 3), CellPos::new(x, line + 3));
        for north in [true, false] {
            let y = if north { line - 3 } else { line + 3 };
            let Some((i, _)) = plan
                .sites
                .iter()
                .enumerate()
                .filter(|(_, s)| if north { s.y + s.h == y } else { s.y == y })
                .min_by_key(|(_, s)| s.center().x.abs_diff(x))
            else {
                continue;
            };
            let r = self.rooms[i];
            let door = CellPos::new(r.center().x, if north { r.max.y + 1 } else { r.min.y - 1 });
            let bend = CellPos::new(door.x, y);
            self.aisle(door, bend);
            self.aisle(bend, CellPos::new(x, y));
            doors.push(door);
        }
    }

    // Work from the original trail so one rough edge cannot spread
    // across the entire rock face or carve through a built room.
    fn erode(&mut self, key: u64) {
        let grid = self.grid;
        let trail: Vec<_> = positions(grid)
            .filter(|&p| {
                let i = index(grid, p);
                self.room_at[i].is_none() && self.kinds[i] == CellKind::Floor
            })
            .collect();
        for p in trail {
            for q in adjacent(grid, p) {
                if q.x > 0
                    && q.y > 0
                    && q.x + 1 < grid.cols()
                    && q.y + 1 < grid.rows()
                    && self.kinds[index(grid, q)] == CellKind::Void
                    && coordinate_hash(key, q.x, q.y) % 5 < 3
                {
                    self.aisle(q, q);
                }
            }
        }
    }

    fn carve(&mut self, plan: &Plan, key: u64, secondary: bool, natural: bool) {
        let grid = self.grid;
        let first = self.rooms[0];
        let last = self.rooms[self.rooms.len() - 1];
        let entry = CellPos::new(first.center().x, 0);
        let exit = CellPos::new(last.center().x, grid.rows() - 1);
        if !secondary {
            self.goals.push(entry);
        }
        for (i, &room) in self.rooms.iter().enumerate() {
            self.goals.push(room.center());
            for p in room.wall_cells() {
                self.kinds[index(grid, p)] = CellKind::Wall;
            }
            for pos in room.floor_cells() {
                let j = index(grid, pos);
                self.kinds[j] = CellKind::Floor;
                self.room_at[j] = Some(i);
                self.reserved[j] = room.protect(pos);
            }
        }
        let mut doors = Vec::new();
        if !secondary {
            self.goals.push(exit);
            let entrance_door = CellPos::new(entry.x, first.min.y - 1);
            let exit_door = CellPos::new(exit.x, last.max.y + 1);
            self.aisle(entry, entrance_door);
            self.aisle(exit_door, exit);
            doors.extend([entrance_door, exit_door]);
        }
        for (i, j) in super::network::links(&plan.sites, plan.focal, key) {
            self.connect(plan, i, j, key, &mut doors);
        }
        if let Some(line) = plan.river {
            self.approach_bridge(plan, line, key, &mut doors);
        }
        if natural {
            self.erode(key);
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

    // Keep the threshold one cell wide. A wider lane must leave a wall
    // between its full length and every room, including around bends.
    fn widen(&mut self, a: CellPos, b: CellPos) {
        if a == b {
            return;
        }
        let dx = u32::from(a.x == b.x);
        let dy = u32::from(a.y == b.y);
        for y in a.y.min(b.y)..=a.y.max(b.y) {
            for x in a.x.min(b.x)..=a.x.max(b.x) {
                let p = CellPos::new(x + dx, y + dy);
                if p.x + 1 < self.grid.cols()
                    && p.y + 1 < self.grid.rows()
                    && self.kinds[index(self.grid, p)] == CellKind::Void
                    && adjacent(self.grid, p).all(|q| self.room_at[index(self.grid, q)].is_none())
                {
                    self.aisle(p, p);
                }
            }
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
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_oval_rims_match_the_editors_wall_cells() {
        for width in 5..=13 {
            for height in 5..=13 {
                let room = Room {
                    min: CellPos::new(2, 2),
                    max: CellPos::new(width + 1, height + 1),
                    shape: Shape::Oval(0),
                    role: "hall",
                };
                let path = crate::scene::WallPath::Oval {
                    min: CellPos::new(1, 1),
                    max: CellPos::new(width + 2, height + 2),
                    roughness: 0,
                };
                let Ok(grid) = GridSize::new(width + 4, height + 4) else {
                    panic!()
                };
                let inside = |p| crate::walls::Masonry::path_uv(path, p, [0.5; 2])[1] <= 1.;
                let rim: Vec<_> = positions(grid)
                    .filter(|&p| inside(p) && adjacent(grid, p).any(|q| !inside(q)))
                    .collect();
                assert_eq!(
                    room.wall_cells().collect::<Vec<_>>(),
                    rim,
                    "{width}x{height}"
                );
            }
        }
    }
}
