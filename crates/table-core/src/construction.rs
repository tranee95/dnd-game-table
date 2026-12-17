//! Construction is prepared in signed map coordinates. Until commit the grid,
//! all floor buffers and the player viewport still belong to the original scene.
mod area;
mod corridor;
mod rooms;
pub use rooms::{RoomKind, RoomOperation};
mod controls;
mod gesture;
mod openings;
pub use openings::OpeningPlan;
pub(crate) use openings::Seat;
mod reposition;
pub(crate) use reposition::PlacedCircle;
mod trim;
use crate::{
    campaign::{Campaign, CampaignSceneId},
    files::{self, FileError},
    grid::{CellPos, GridSize, MAX_SIDE},
    scene::{BalconyCell, BalconyEdge, Cell, CellKind, Growth, Scene, WallDetail, WallPath},
    session::Session,
};
pub use controls::{WallButton, WallControl};
pub(crate) use gesture::WallGesture;
pub use gesture::{WallEvent, WallShape};
pub use trim::WallTrim;

#[derive(Debug)]
pub enum ConstructionError {
    InvalidShape,
    Bounds,
    FixedGrid,
    Conflict(CellPos),
    Stale,
    Save(FileError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Change {
    /// Local coordinates in a construction and final coordinates in a draft.
    pub pos: CellPos,
    pub cell: Cell,
    pub detail: Option<WallDetail>,
}

impl Change {
    // A straight run meeting an arc preserves its centre and radius.
    fn keep_arc(&mut self, cell: Cell, existing: Option<WallDetail>) {
        if cell.kind == CellKind::Wall
            && existing
                .is_some_and(|d| matches!(d.path, WallPath::Circle { .. } | WallPath::Oval { .. }))
            && self
                .detail
                .is_some_and(|d| matches!(d.path, WallPath::Line { .. }))
        {
            self.detail = existing;
        }
    }
}

/// Shape coordinates start at the upper left of the bounding box.
#[derive(Debug)]
pub struct Construction {
    changes: Vec<Change>,
    width: u32,
    height: u32,
}

impl Construction {
    /// Radius measures centre to wall centre, matching the pilot.
    #[must_use]
    pub fn circle(radius: u32, wall: Cell, floor: Cell) -> Option<Self> {
        if radius == 0
            || radius >= MAX_SIDE / 2
            || wall.kind != CellKind::Wall
            || floor.kind != CellKind::Floor
        {
            return None;
        }
        let diameter = 2 * radius + 1;
        let center = CellPos::new(radius, radius);
        let path = WallPath::Circle { center, radius };
        let mut changes = Vec::new();
        for y in 0..diameter {
            for x in 0..diameter {
                let pos = CellPos::new(x, y);
                let d = 4 * (x.abs_diff(radius).pow(2) + y.abs_diff(radius).pow(2));
                if d > diameter.pow(2) {
                    continue;
                }
                let rim = d >= (2 * radius - 1).pow(2);
                changes.push(Change {
                    pos,
                    cell: if rim { wall } else { floor },
                    detail: rim.then_some(WallDetail {
                        path,
                        rounded: false,
                        opening: None,
                    }),
                });
            }
        }
        Some(Self {
            width: diameter,
            height: diameter,
            changes,
        })
    }

    #[must_use]
    pub fn line(from: CellPos, to: CellPos, wall: Cell, rounded: bool) -> Option<Self> {
        if wall.kind != CellKind::Wall
            || from == to
            || from.x.min(to.x) != 0
            || from.y.min(to.y) != 0
            || from.x.max(to.x) >= MAX_SIDE
            || from.y.max(to.y) >= MAX_SIDE
        {
            return None;
        }
        let (from, to) = if from < to { (from, to) } else { (to, from) };
        let detail = Some(WallDetail {
            path: WallPath::Line { from, to },
            rounded,
            opening: None,
        });
        let changes = crate::edit::line_cells(from, to)
            .into_iter()
            .map(|pos| Change {
                pos,
                cell: wall,
                detail,
            })
            .collect();
        Some(Self {
            width: from.x.max(to.x) + 1,
            height: from.y.max(to.y) + 1,
            changes,
        })
    }

    pub(crate) fn placed(&self, offset: Growth) -> impl Iterator<Item = Change> + '_ {
        self.changes.iter().map(move |&change| Change {
            pos: offset.translate(change.pos),
            detail: change.detail.map(|d| WallDetail {
                path: d.path.shifted(offset),
                ..d
            }),
            ..change
        })
    }

    fn draft(&self, scene: &Scene, origin: (i64, i64)) -> Result<Draft, ConstructionError> {
        self.filtered_draft(scene, origin, None)
    }

    fn filtered_draft(
        &self,
        scene: &Scene,
        (x, y): (i64, i64),
        terrain: Option<bool>,
    ) -> Result<Draft, ConstructionError> {
        let old = scene.grid();
        let (cols, shift_x, left) = axis(old.cols(), x, self.width)?;
        let (rows, shift_y, top) = axis(old.rows(), y, self.height)?;
        let grid = GridSize::new(cols, rows).map_err(|_| ConstructionError::Bounds)?;
        if grid != old && !scene.auto_expand {
            return Err(ConstructionError::FixedGrid);
        }
        let growth = Growth { shift_x, shift_y };
        let offset = Growth {
            shift_x: left,
            shift_y: top,
        };
        let mut changes = Vec::new();
        let stairs: Vec<_> = scene
            .stairs()
            .iter()
            .filter_map(|stair| {
                let &end = stair
                    .ends
                    .iter()
                    .find(|end| end.floor == scene.active_floor())?;
                Some((
                    end.cell,
                    stair.projected_picture_on(scene, end, grid, growth)?,
                ))
            })
            .collect();
        let (mut skipped, mut corners) = (Vec::new(), std::collections::BTreeSet::new());
        let mut removed = std::collections::BTreeSet::new();
        for mut change in self.placed(offset) {
            if let Some(round) = terrain {
                let old = growth.untranslate(change.pos);
                let protected = old.is_some_and(|p| occupied_ground(scene, p))
                    || adjacent_railing(scene, change.pos, growth).is_some()
                    || stairs.iter().any(|(_, pic)| pic.covers(change.pos));
                if protected {
                    skipped.push(change.pos);
                    continue;
                }
                let corner = round && change.detail.is_some();
                change.detail = None;
                if old.is_some_and(|p| {
                    scene.cell(p) == Some(change.cell) && scene.rounded_ground(p) == corner
                }) {
                    continue;
                }
                if corner {
                    corners.insert(change.pos);
                }
                changes.push(change);
                continue;
            }
            if let Some(anchor) = adjacent_railing(scene, change.pos, growth) {
                return Err(ConstructionError::Conflict(anchor));
            }
            if let Some(pos) = growth.untranslate(change.pos)
                && let Some(cell) = scene.cell(pos)
            {
                let existing = scene.wall_geometry().get(&pos).map(|&d| WallDetail {
                    path: d.path.shifted(growth),
                    ..d
                });
                change.keep_arc(cell, existing);
                if (cell.kind == CellKind::Wall
                    && matches!(change.cell.kind, CellKind::Floor | CellKind::Void))
                    || (cell.kind == CellKind::Floor && change.cell.kind == CellKind::Void)
                {
                    removed.insert(change.pos);
                }
                if cell == change.cell && existing == change.detail {
                    continue;
                }
                if !matches!(cell.kind, CellKind::Void | CellKind::Floor | CellKind::Wall)
                    || scene.object_at(pos).is_some()
                    || scene.stair_at(scene.landing(pos)).is_some()
                    || scene.balcony().contains_key(&pos)
                {
                    return Err(ConstructionError::Conflict(pos));
                }
            }
            if let Some((anchor, _)) = stairs
                .iter()
                .find(|(_, picture)| picture.covers(change.pos))
            {
                return Err(ConstructionError::Conflict(*anchor));
            }
            changes.push(change);
        }
        Ok(Draft {
            source: scene.clone(),
            skipped,
            removed,
            covers: std::collections::BTreeMap::new(),
            corners,
            grid,
            growth,
            changes,
        })
    }
}

fn occupied_ground(scene: &Scene, p: CellPos) -> bool {
    scene.cell(p).is_some_and(|c| c.kind.is_partition())
        || scene.object_at(p).is_some()
        || scene.stair_at(scene.landing(p)).is_some()
        || scene.balcony().contains_key(&p)
}

fn adjacent_railing(scene: &Scene, pos: CellPos, growth: Growth) -> Option<CellPos> {
    if scene.balcony().is_empty() {
        return None;
    }
    BalconyCell::SIDES.into_iter().find_map(|side| {
        // A new cell beyond the old grid can face a railing on its boundary.
        let anchor = growth.untranslate(side.neighbor(pos)?)?;
        let mark = scene.balcony().get(&anchor)?;
        BalconyCell::SIDES
            .iter()
            .zip(mark.edges)
            .any(|(&edge, item)| {
                edge == side.opposite()
                    && matches!(
                        item,
                        Some(
                            BalconyEdge::Railing
                                | BalconyEdge::IronRailing
                                | BalconyEdge::StoneRailing
                        )
                    )
            })
            .then_some(anchor)
    })
}

/// Return the new extent, shift of old cells and offset of the local shape.
fn axis(size: u32, start: i64, length: u32) -> Result<(u32, u32, u32), ConstructionError> {
    if !(-i64::from(MAX_SIDE)..i64::from(MAX_SIDE)).contains(&start) {
        return Err(ConstructionError::Bounds);
    }
    let shift = u32::try_from((-start).max(0)).map_err(|_| ConstructionError::Bounds)?;
    let offset = u32::try_from(start.max(0)).map_err(|_| ConstructionError::Bounds)?;
    Ok(((size + shift).max(offset + length), shift, offset))
}

#[derive(Debug)]
pub struct Draft {
    source: Scene,
    pub grid: GridSize,
    pub growth: Growth,
    pub changes: Vec<Change>,
    pub skipped: Vec<CellPos>,
    pub removed: std::collections::BTreeSet<CellPos>,
    corners: std::collections::BTreeSet<CellPos>,
    covers: std::collections::BTreeMap<CellPos, crate::scene::RoofMaterial>,
}

impl Draft {
    /// Bounded scratch scene for detailed GM texture and turn sampling.
    /// Very large edits use the changed spans directly. A growing map keeps
    /// all its floor buffers untouched until release.
    #[must_use]
    pub fn texture_scene(&self) -> Option<Scene> {
        if self.grid != self.source.grid()
            || self.grid.cell_count() > 65536
            || self.changes.len() > 8192
        {
            return None;
        }
        let mut scene = self.source.clone();
        self.apply_to(&mut scene).ok()?;
        Some(scene)
    }

    fn apply_to(&self, scene: &mut Scene) -> Result<(), ConstructionError> {
        for &Change { pos, cell, detail } in &self.changes {
            scene
                .set_cell(pos, cell)
                .map_err(|_| ConstructionError::Bounds)?;
            scene.set_wall_detail(pos, detail);
            scene.set_ground_corner(pos, self.corners.contains(&pos));
        }
        for (&p, &finish) in &self.covers {
            scene.set_cover(p, finish);
        }
        Ok(())
    }
}

impl Session {
    /// Replaces the previous draft even when a drag reaches an invalid position.
    /// # Errors
    /// Rejects protected cells and out-of-bounds footprints without clipping.
    pub fn preview_construction(
        &mut self,
        plan: &Construction,
        origin: (i64, i64),
    ) -> Result<&Draft, ConstructionError> {
        self.construction = None;
        let draft = plan.draft(&self.scene, origin)?;
        Ok(self.construction.insert(draft))
    }

    #[must_use]
    pub const fn construction_preview(&self) -> Option<&Draft> {
        self.construction.as_ref()
    }

    /// Commit the exact preview once. No draft or an unchanged footprint is a no-op.
    /// # Errors
    /// Refuses stale edits and candidates that cannot be saved.
    pub fn commit_construction(
        &mut self,
        target: Option<(&Campaign, CampaignSceneId)>,
    ) -> Result<bool, ConstructionError> {
        let Some(draft) = self.construction.take() else {
            return Ok(false);
        };
        if self.installing_edit() || self.scene != draft.source {
            return Err(ConstructionError::Stale);
        }
        if draft.changes.is_empty() {
            return Ok(false);
        }
        let mut candidate = draft.source.clone();
        candidate.expand(draft.grid, draft.growth);
        draft.apply_to(&mut candidate)?;
        candidate
            .validate()
            .map_err(|e| ConstructionError::Save(FileError::Invalid(e.to_string())))?;
        files::check_construction_size(&candidate, target).map_err(ConstructionError::Save)?;
        let circle = self.record_circle(&candidate, &draft);
        let installed = self.install_construction(candidate, draft.growth);
        if installed && let Some(circle) = circle {
            self.attach_circle(circle);
        }
        Ok(installed)
    }
}
