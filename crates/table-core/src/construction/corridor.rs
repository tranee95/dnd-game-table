//! An open-ended passage, measured across the dominant grid axis.
//! The positive side gets the extra lane for even widths in both directions.
use super::{
    Cell, CellKind, Change, Construction, ConstructionError, Draft, MAX_SIDE, Scene, WallDetail,
    WallPath,
    rooms::{position, world},
};
use std::collections::{BTreeMap, BTreeSet};

type Point = (i64, i64);

// An unfinished corridor is still reachable from outside. Keep its lanes
// open when the next segment turns across them, including on paved maps.
#[derive(Debug, Default)]
pub(super) struct Passage {
    // The first opening can expose an entire room to the exterior flood.
    // Keep its original enclosure for this gesture. Scene shares floor data.
    original: Option<Box<Scene>>,
    shift: Point,
    lanes: BTreeSet<Point>,
    pub(super) pending: Vec<Point>,
}

impl Passage {
    pub(super) fn advance(mut self, growth: super::Growth) -> Self {
        self.lanes.extend(self.pending.drain(..));
        if growth.shift_x != 0 || growth.shift_y != 0 {
            self.shift.0 += i64::from(growth.shift_x);
            self.shift.1 += i64::from(growth.shift_y);
            self.lanes = self
                .lanes
                .into_iter()
                .map(|(x, y)| (x + i64::from(growth.shift_x), y + i64::from(growth.shift_y)))
                .collect();
        }
        self
    }
}

pub(super) fn segment(
    a: Point,
    b: Point,
    width: u8,
    previous_anchor: Option<Point>,
    rounded: bool,
    wall: Cell,
    floor: Cell,
) -> Option<(Construction, Point)> {
    let horizontal = a.0.abs_diff(b.0) >= a.1.abs_diff(b.1);
    let axes = |(x, y)| if horizontal { (x, y) } else { (y, x) };
    let (first, last) = (axes(a).min(axes(b)), axes(a).max(axes(b)));
    let length = last.0 - first.0;
    if length == 0 {
        return None;
    }
    let low = -i64::from((width - 1) / 2);
    let high = i64::from(width / 2);
    let mut path = BTreeSet::new();
    let mut previous = first.1;
    for step in 0..=length {
        let along = first.0 + step;
        let across = first.1 + ((last.1 - first.1) * step + length / 2).div_euclid(length);
        // Grid movement cannot squeeze between diagonally touching walls.
        if width == 1 && across != previous {
            path.insert((along, previous));
        }
        for lane in low..=high {
            path.insert((along, across + lane));
        }
        previous = across;
    }
    let turn =
        previous_anchor.is_some_and(|p| (a.0 - p.0) * (b.1 - a.1) != (a.1 - p.1) * (b.0 - a.0));
    let joint = axes(a);
    if turn {
        for dx in low..=high {
            for dy in low..=high {
                path.insert((joint.0 + dx, joint.1 + dy));
            }
        }
    }
    let mut cells = BTreeMap::new();
    for &(x, y) in &path {
        cells.insert(axes((x, y)), floor);
        for dx in -1..=1 {
            for dy in -1..=1 {
                let q = (x + dx, y + dy);
                let at_joint = turn
                    && (low - 1..=high + 1).contains(&(q.0 - joint.0))
                    && (low - 1..=high + 1).contains(&(q.1 - joint.1));
                if !path.contains(&q) && (at_joint || (first.0..=last.0).contains(&q.0)) {
                    cells.insert(axes(q), wall);
                }
            }
        }
    }
    // Reuse the ordinary diagonal projection. Turn cells keep their local
    // joins, so a later segment cannot round across a previous corner.
    let rise = last.1 - first.1;
    let line = |p: Point| {
        let (x, y) = axes(p);
        if rise == 0 || x < first.0 || x > last.0 || turn && (x - joint.0).abs() <= high {
            return None;
        }
        let lower = (y - first.1) * length > (x - first.0) * rise;
        let mut offset = if lower { high + 1 } else { low - 1 };
        if (rise.abs() == length || width == 1) && lower == (rise < 0) {
            offset += if lower { 1 } else { -1 };
        }
        Some((
            axes((first.0, first.1 + offset)),
            axes((last.0, last.1 + offset)),
        ))
    };
    footprint(&cells, rounded, line)
}

fn footprint(
    cells: &BTreeMap<Point, Cell>,
    rounded: bool,
    line: impl Fn(Point) -> Option<(Point, Point)>,
) -> Option<(Construction, Point)> {
    let origin = (
        cells.keys().map(|p| p.0).min()?,
        cells.keys().map(|p| p.1).min()?,
    );
    let max = (
        cells.keys().map(|p| p.0).max()?,
        cells.keys().map(|p| p.1).max()?,
    );
    let local = |(x, y): Point| {
        position((
            x.clamp(origin.0, max.0) - origin.0,
            y.clamp(origin.1, max.1) - origin.1,
        ))
    };
    let mut changes = Vec::with_capacity(cells.len());
    let (mut width, mut height) = (0, 0);
    for (&(x, y), &cell) in cells {
        let pos = local((x, y))?;
        width = width.max(pos.x + 1);
        height = height.max(pos.y + 1);
        let detail = if cell.kind == CellKind::Wall {
            line((x, y))
                .and_then(|(a, b)| Some((local(a)?, local(b)?)))
                .filter(|(a, b)| a != b)
                .or_else(|| {
                    [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]
                        .into_iter()
                        .find(|p| cells.get(p).is_some_and(|c| c.kind == CellKind::Wall))
                        .and_then(local)
                        .map(|end| (pos, end))
                })
                .map(|(a, b)| WallDetail {
                    path: WallPath::Line {
                        from: a.min(b),
                        to: a.max(b),
                    },
                    rounded,
                    opening: None,
                })
        } else {
            None
        };
        changes.push(Change { pos, cell, detail });
    }
    changes.sort_unstable_by_key(|c| (c.pos.y, c.pos.x));
    (width <= MAX_SIDE && height <= MAX_SIDE).then_some((
        Construction {
            changes,
            width,
            height,
        },
        origin,
    ))
}

impl Construction {
    pub(super) fn passage(
        mut self,
        scene: &Scene,
        origin: Point,
        path: &mut Passage,
    ) -> Result<Draft, ConstructionError> {
        path.pending.clear();
        for c in &self.changes {
            if c.cell.kind != CellKind::Floor {
                continue;
            }
            let point = world(origin, c.pos);
            path.pending.push(point);
            if let Some(p) = position(point)
                && scene.cell(p).is_some()
                && (scene.object_at(p).is_some()
                    || scene.stair_at(scene.landing(p)).is_some()
                    || scene.balcony().contains_key(&p))
            {
                return Err(ConstructionError::Conflict(p));
            }
        }
        let original = path.original.get_or_insert_with(|| Box::new(scene.clone()));
        self.changes.retain(|c| {
            let point = world(origin, c.pos);
            let Some(old) = position(point).and_then(|p| scene.cell(p)) else {
                return true;
            };
            let initial = position((point.0 - path.shift.0, point.1 - path.shift.1));
            // A painted road is a Floor too. Replace it along the passage,
            // but leave room finishes intact and never box in an interior.
            if c.cell.kind == CellKind::Wall {
                matches!(old.kind, CellKind::Void | CellKind::Floor)
                    && !path.lanes.contains(&point)
                    && !initial.is_some_and(|p| original.enclosed_space(p))
            } else {
                !initial.is_some_and(|p| original.enclosed_floor(p))
            }
        });
        self.draft(scene, origin)
    }
}
