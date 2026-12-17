//! A placement handle lives exactly as long as its undo step. No guessed
//! replacement terrain, no new file fields, and no moving other objects.
use super::{
    Cell, CellKind, CellPos, Change, Construction, ConstructionError, Draft, Growth, Scene,
    Session, WallPath,
};
use crate::scene::RoofMaterial;

#[derive(Debug)]
pub(crate) struct PlacedCircle {
    center: CellPos,
    radius: u32,
    room: bool,
    // Local row order of Construction::circle. Keep only the covered cells.
    cells: Vec<CircleCell>,
}

#[derive(Debug)]
struct CircleCell {
    before: Cell,
    after: Cell,
    rounded: bool,
    underlying: RoofMaterial,
    finish: RoofMaterial,
}

#[derive(Debug)]
pub(super) struct MovingCircle {
    pub(super) plan: Construction,
    original: Scene,
    cleared: Scene,
    restore: Vec<Change>,
    finishes: Vec<RoofMaterial>,
}

fn footprint(radius: u32, room: bool) -> Option<Construction> {
    let mut plan = Construction::circle(
        radius,
        Cell {
            kind: CellKind::Wall,
            ..Cell::default()
        },
        Cell {
            kind: CellKind::Floor,
            ..Cell::default()
        },
    )?;
    if !room {
        plan.changes.retain(|c| c.cell.kind == CellKind::Wall);
    }
    Some(plan)
}

fn origin(center: CellPos, r: u32) -> Growth {
    Growth {
        shift_x: center.x - r,
        shift_y: center.y - r,
    }
}

impl Session {
    pub(super) fn record_circle(&self, scene: &Scene, draft: &Draft) -> Option<PlacedCircle> {
        if self.room_operation() == super::RoomOperation::Subtract {
            return None;
        }
        let (cx, cy) = self.wall_center()?;
        let center = CellPos::new(
            u32::try_from(cx + i64::from(draft.growth.shift_x)).ok()?,
            u32::try_from(cy + i64::from(draft.growth.shift_y)).ok()?,
        );
        let radius = draft.changes.iter().find_map(|c| match c.detail?.path {
            WallPath::Circle { center: p, radius } if p == center => Some(radius),
            _ => None,
        })?;
        let room = self.creating_room_floor();
        let base = self
            .wall_gesture
            .moving
            .as_ref()
            .map_or(&draft.source, |m| &m.cleared);
        let plan = footprint(radius, room)?;
        let mut cells = Vec::with_capacity(plan.changes.len());
        for c in plan.placed(origin(center, radius)) {
            let old = draft.growth.untranslate(c.pos);
            let before = old.and_then(|p| base.cell(p)).unwrap_or_default();
            if !matches!(before.kind, CellKind::Floor | CellKind::Void) {
                return None;
            }
            let after = scene.cell(c.pos)?;
            if after.kind != c.cell.kind {
                return None;
            }
            cells.push(CircleCell {
                before,
                after,
                rounded: old.is_some_and(|p| base.rounded_ground(p)),
                underlying: old.map(|p| base.roof_material(p)).unwrap_or_default(),
                finish: scene.roof_material(c.pos),
            });
        }
        Some(PlacedCircle {
            center,
            radius,
            room,
            cells,
        })
    }

    fn placement(&self, center: CellPos) -> Option<&PlacedCircle> {
        if !self.drawing_circle() || self.room_operation() == super::RoomOperation::Subtract {
            return None;
        }
        let room = self.creating_room_floor();
        self.recent_circles().find_map(|(c, shift)| {
            (c.room == room && shift.translate(c.center) == center).then_some(c)
        })
    }

    /// The handle is unavailable after a local edit, a new obstacle or a floor switch.
    #[must_use]
    pub fn circle_handle(&self, center: CellPos) -> bool {
        self.placement(center)
            .is_some_and(|c| c.intact(&self.scene, center))
    }

    pub fn circle_handles(&self) -> impl Iterator<Item = CellPos> + '_ {
        let mut seen = std::collections::HashSet::new();
        self.recent_circles().filter_map(move |(placement, shift)| {
            let pos = shift.translate(placement.center);
            (placement.room == self.creating_room_floor()
                && seen.insert(pos)
                && self.circle_handle(pos))
            .then_some(pos)
        })
    }

    pub(super) fn lift_circle(&self, p: (i64, i64)) -> Option<MovingCircle> {
        let center = CellPos::new(u32::try_from(p.0).ok()?, u32::try_from(p.1).ok()?);
        let placed = self.placement(center)?;
        if !placed.intact(&self.scene, center) {
            return None;
        }
        let by = origin(center, placed.radius);
        let mut plan = footprint(placed.radius, placed.room)?;
        let mut removal = footprint(placed.radius, placed.room)?;
        for ((c, r), original) in plan
            .changes
            .iter_mut()
            .zip(&mut removal.changes)
            .zip(&placed.cells)
        {
            c.cell = original.after;
            r.cell = original.before;
            r.detail = None;
        }
        let mut undo = removal
            .draft(&self.scene, (i64::from(by.shift_x), i64::from(by.shift_y)))
            .ok()?;
        for (c, original) in removal.placed(by).zip(&placed.cells) {
            undo.covers.insert(c.pos, original.underlying);
            if original.rounded {
                undo.corners.insert(c.pos);
            }
        }
        let mut cleared = self.scene.clone();
        undo.apply_to(&mut cleared).ok()?;
        Some(MovingCircle {
            plan,
            original: self.scene.clone(),
            cleared,
            restore: undo.changes,
            finishes: placed.cells.iter().map(|c| c.finish).collect(),
        })
    }
}

impl PlacedCircle {
    fn intact(&self, scene: &Scene, center: CellPos) -> bool {
        let rim = CellPos::new(center.x, center.y - self.radius);
        if scene.wall_geometry().get(&rim).is_none_or(|d| {
            d.path
                != WallPath::Circle {
                    center,
                    radius: self.radius,
                }
        }) {
            return false;
        }
        let Some(plan) = footprint(self.radius, self.room) else {
            return false;
        };
        let stairs: Vec<_> = scene.projected_stair_pictures().collect();
        plan.placed(origin(center, self.radius))
            .zip(&self.cells)
            .all(|(c, original)| {
                scene.cell(c.pos) == Some(original.after)
                    && scene.roof_material(c.pos) == original.finish
                    && scene.wall_geometry().get(&c.pos) == c.detail.as_ref()
                    && scene.object_at(c.pos).is_none()
                    && scene.stair_at(scene.landing(c.pos)).is_none()
                    && !stairs.iter().any(|p| p.covers(c.pos))
                    && !scene.balcony().contains_key(&c.pos)
            })
    }
}

impl MovingCircle {
    pub(super) fn preview(
        &self,
        scene: &Scene,
        (x, y): (i64, i64),
    ) -> Result<Draft, ConstructionError> {
        if scene != &self.original {
            return Err(ConstructionError::Stale);
        }
        let radius = i64::from(self.plan.width / 2);
        let mut draft = self.plan.draft(
            &self.cleared,
            (x.saturating_sub(radius), y.saturating_sub(radius)),
        )?;
        let by = draft.growth;
        let offset = Growth {
            shift_x: u32::try_from(x - radius + i64::from(by.shift_x))
                .map_err(|_| ConstructionError::Bounds)?,
            shift_y: u32::try_from(y - radius + i64::from(by.shift_y))
                .map_err(|_| ConstructionError::Bounds)?,
        };
        let mut changed = std::collections::HashSet::with_capacity(draft.changes.len());
        for c in &draft.changes {
            if let Some(p) = by.untranslate(c.pos)
                && self
                    .cleared
                    .cell(p)
                    .is_some_and(|old| old.kind == CellKind::Wall)
            {
                return Err(ConstructionError::Conflict(p));
            }
            changed.insert(c.pos);
        }
        draft.changes.extend(self.restore.iter().filter_map(|c| {
            let pos = by.translate(c.pos);
            if changed.contains(&pos) {
                return None;
            }
            draft.covers.insert(pos, self.cleared.roof_material(c.pos));
            if self.cleared.rounded_ground(c.pos) {
                draft.corners.insert(pos);
            }
            Some(Change { pos, ..*c })
        }));
        for (c, &finish) in self.plan.placed(offset).zip(&self.finishes) {
            if changed.contains(&c.pos) {
                draft.covers.insert(c.pos, finish);
            }
        }
        draft.source = scene.clone();
        Ok(draft)
    }
}
