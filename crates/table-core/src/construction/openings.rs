//! Fit a short axial opening without changing the grid. Only the small patch
//! that was actually changed is needed for restoration and secret projections.
use super::{
    Campaign, CampaignSceneId, Cell, CellKind, CellPos, Change, ConstructionError, FileError,
    GridSize, Growth, Scene, Session, WallDetail, WallPath, adjacent_railing, files,
};
use crate::{
    scene::{GateSide, Opening},
    tools::Mode,
    walls::WallAxis,
};
use GateSide::{East, North, South, West};
use WallAxis::{Horizontal, Vertical};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Seat {
    original: Vec<Change>,
    placed: Vec<Change>,
}

fn read(scene: &Scene, pos: CellPos) -> Option<Change> {
    Some(Change {
        pos,
        cell: scene.cell(pos)?,
        detail: scene.wall_geometry().get(&pos).copied(),
    })
}
fn write(scene: &mut Scene, change: Change) {
    let _ = scene.set_cell(change.pos, change.cell);
    scene.set_wall_detail(change.pos, change.detail);
}

fn is_leaf(kind: CellKind) -> bool {
    matches!(
        kind,
        CellKind::Door { .. }
            | CellKind::Window
            | CellKind::GateLeaf { .. }
            | CellKind::Gate { .. }
    )
}
fn matches_change(scene: &Scene, expected: Change) -> bool {
    let Some(mut current) = read(scene, expected.pos) else {
        return false;
    };
    match (current.cell.kind, expected.cell.kind) {
        (CellKind::Door { .. }, CellKind::Door { .. }) => current.cell.kind = expected.cell.kind,
        (CellKind::GateLeaf { toward: a, .. }, CellKind::GateLeaf { toward: b, .. }) if a == b => {
            current.cell.kind = expected.cell.kind;
        }
        _ => {}
    }
    current == expected
}

impl Seat {
    pub(crate) fn shifted(&self, by: Growth) -> Self {
        let shift = |c: &Change| Change {
            pos: by.translate(c.pos),
            detail: c.detail.map(|d| WallDetail {
                path: d.path.shifted(by),
                ..d
            }),
            ..*c
        };
        Self {
            original: self.original.iter().map(shift).collect(),
            placed: self.placed.iter().map(shift).collect(),
        }
    }
    pub(crate) fn valid(&self, grid: GridSize, anchor: CellPos) -> bool {
        let mut seen = std::collections::HashSet::new();
        let valid = |c: &Change| {
            c.detail.is_none_or(|d| {
                d.path.valid(grid, c.pos) && (d.opening.is_some() == is_leaf(c.cell.kind))
            })
        };
        self.original.len() == self.placed.len()
            && self.original.len() <= 12
            && self
                .placed
                .first()
                .is_some_and(|c| c.pos == anchor && is_leaf(c.cell.kind))
            && self.original.iter().zip(&self.placed).all(|(a, b)| {
                a.pos == b.pos
                    && grid.contains(a.pos)
                    && seen.insert(a.pos)
                    && a.pos.x.abs_diff(anchor.x) <= 3
                    && a.pos.y.abs_diff(anchor.y) <= 3
                    && matches!(
                        a.cell.kind,
                        CellKind::Wall | CellKind::Floor | CellKind::Void
                    )
                    && (a.detail.is_none() || a.cell.kind == CellKind::Wall)
                    && valid(a)
                    && valid(b)
            })
    }
    fn intact(&self, scene: &Scene) -> bool {
        self.placed
            .iter()
            .all(|&c| matches_change(scene, c) && !protected(scene, c.pos))
    }
}
impl Scene {
    pub(crate) fn set_texture_look(&mut self, pos: CellPos, look: u8) {
        let Some(cell) = self.cell(pos) else { return };
        if cell.kind == CellKind::Window
            && let Some(mut detail) = self.wall_geometry().get(&pos).copied()
            && let Some(opening) = &mut detail.opening
        {
            if opening.look == look {
                return;
            }
            opening.look = look;
            self.set_wall_detail(pos, Some(detail));
            // A fitted window is the anchor. Keep the restoration patch in sync
            // without accepting unrelated changes to its posts or approaches.
            if self.seats.contains_key(&pos)
                && let Some(seat) = Arc::make_mut(&mut self.seats).get_mut(&pos)
            {
                seat.original[0].cell.look = look;
                seat.placed[0].detail = Some(detail);
            }
        } else {
            let _ = self.set_cell(pos, Cell { look, ..cell });
        }
    }

    pub(crate) fn detach_replaced_opening(&mut self, pos: CellPos, kind: CellKind) {
        let Some((key, _)) = self.seat_at(pos) else {
            return;
        };
        let old = self.cell(pos).map(|c| c.kind);
        if matches!(
            (old, kind),
            (Some(CellKind::Door { .. }), CellKind::Door { .. })
        ) || matches!((old,kind),(Some(CellKind::GateLeaf{toward:a,..}),CellKind::GateLeaf{toward:b,..}) if a==b)
        {
            return;
        }
        Arc::make_mut(&mut self.seats).remove(&key);
    }
    fn seat_at(&self, pos: CellPos) -> Option<(CellPos, &Seat)> {
        if let Some(s) = self.seats.get(&pos) {
            return Some((pos, s));
        }
        let CellKind::GateLeaf { toward, .. } = self.cell(pos)?.kind else {
            return None;
        };
        let anchor = toward.neighbor(pos)?;
        let seat = self.seats.get(&anchor)?;
        seat.placed
            .iter()
            .any(|c| c.pos == pos && is_leaf(c.cell.kind))
            .then_some((anchor, seat))
    }
    pub(crate) fn restore_seat(&mut self, pos: CellPos) -> Option<bool> {
        let (key, seat) = self.seat_at(pos)?;
        if !seat.intact(self) {
            return Some(false);
        }
        let old = Arc::make_mut(&mut self.seats).remove(&key)?;
        for c in old.original {
            write(self, c);
        }
        Some(true)
    }
    pub(crate) fn conceal_openings(&mut self) {
        if self.seats.is_empty() {
            return;
        }
        let seats = Arc::clone(&self.seats);
        for (&key, seat) in seats.iter() {
            if !matches!(
                self.cell(key).map(|c| c.kind),
                Some(CellKind::Door {
                    open: false,
                    secret: true
                })
            ) {
                continue;
            }
            for (&old, &placed) in seat.original.iter().zip(&seat.placed) {
                if matches_change(self, placed) {
                    write(self, old);
                }
            }
            Arc::make_mut(&mut self.seats).remove(&key);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpeningPlan {
    pub axis: WallAxis,
    pub leaves: Vec<CellPos>,
    pub adjustments: Vec<Change>,
    pub restore: bool,
    floor: usize,
    before: Vec<Change>,
    after: Vec<Change>,
}

fn protected(scene: &Scene, p: CellPos) -> bool {
    scene.object_at(p).is_some()
        || scene.balcony().contains_key(&p)
        || scene.stair_at(scene.landing(p)).is_some()
        || scene
            .projected_stair_pictures()
            .any(|object| object.covers(p))
        || adjacent_railing(scene, p, Growth::default()).is_some()
}

impl Session {
    /// # Errors
    /// An invalid placement always has a short, localised cursor explanation.
    pub fn opening_plan(&self, pos: CellPos) -> Result<OpeningPlan, &'static str> {
        self.opening_plan_with_pack(pos, None)
    }

    /// # Errors
    /// Reject a blocked footprint, including flowing tiles at either approach.
    pub fn opening_plan_with_pack(
        &self,
        pos: CellPos,
        pack: Option<&crate::pack::TexturePack>,
    ) -> Result<OpeningPlan, &'static str> {
        let s = &self.scene;
        if self.tools.restore_opening {
            return restore_plan(s, pos).ok_or(crate::tr!(
                "Проём изменён или нет исходной стены",
                "Opening changed or no original wall"
            ));
        }
        let mode = self.tools.mode();
        let wall = read(s, pos)
            .filter(|c| c.cell.kind == CellKind::Wall)
            .ok_or(crate::tr!("Выберите стену", "Choose a wall"))?;
        let (horizontal, vertical) = match wall.detail.map(|d| d.path) {
            Some(WallPath::Circle { center, .. }) => {
                (center.y.abs_diff(pos.y), center.x.abs_diff(pos.x))
            }
            Some(
                WallPath::Facet {
                    vertices: [_, from, to, _],
                    ..
                }
                | WallPath::Line { from, to },
            ) => (from.x.abs_diff(to.x), from.y.abs_diff(to.y)),
            Some(WallPath::Oval { min, max, .. }) => {
                let x = (min.x + max.x).abs_diff(2 * pos.x);
                let y = (min.y + max.y).abs_diff(2 * pos.y);
                (
                    y * (max.x - min.x + 1).pow(2),
                    x * (max.y - min.y + 1).pow(2),
                )
            }
            None => (0, 0),
        };
        let preferred = if vertical > horizontal {
            Vertical
        } else {
            Horizontal
        };
        let mut options = Vec::new();
        for axis in [Horizontal, Vertical] {
            if self.tools.opening_axis.is_some_and(|a| a != axis) {
                continue;
            }
            let sides = if axis == Horizontal {
                [East, West]
            } else {
                [South, North]
            };
            for side in sides {
                if let Some(plan) = fit(s, wall, mode, axis, side, pack) {
                    options.push(plan);
                }
                if mode != Mode::Gate {
                    break;
                }
            }
        }
        options
            .into_iter()
            .min_by_key(|p| (p.adjustments.len(), p.axis != preferred))
            .ok_or(crate::tr!(
                "Нет места для проёма и подходов",
                "No room for opening and approaches"
            ))
    }

    /// # Errors
    /// Reject a stale pointer preview or an oversized scene before touching history.
    pub fn commit_opening(
        &mut self,
        plan: &OpeningPlan,
        target: Option<(&Campaign, CampaignSceneId)>,
    ) -> Result<(), ConstructionError> {
        self.commit_opening_with_pack(plan, target, None)
    }

    /// # Errors
    /// Repeat the same approach checks as the pointer before saving the edit.
    pub fn commit_opening_with_pack(
        &mut self,
        plan: &OpeningPlan,
        target: Option<(&Campaign, CampaignSceneId)>,
        pack: Option<&crate::pack::TexturePack>,
    ) -> Result<(), ConstructionError> {
        let pos = *plan.leaves.first().ok_or(ConstructionError::Stale)?;
        if self.installing_edit() || self.opening_plan_with_pack(pos, pack).as_ref() != Ok(plan) {
            return Err(ConstructionError::Stale);
        }
        let mut next = self.scene.clone();
        if plan.restore {
            if !next.restore_wall(pos) {
                return Err(ConstructionError::Conflict(pos));
            }
        } else {
            let finish = self.scene.roof_material(pos);
            for (before, &c) in plan.before.iter().zip(&plan.after) {
                write(&mut next, c);
                // Posts extending a curved cave onto bare ground belong to
                // the same cover. Restoring Void removes this temporary finish.
                if finish.natural()
                    && before.cell.kind == CellKind::Void
                    && c.cell.kind == CellKind::Wall
                    && !next.explicit_roof(c.pos)
                    && !next.cut_roof(c.pos)
                {
                    next.set_cover(c.pos, finish);
                }
            }
            Arc::make_mut(&mut next.seats).insert(
                pos,
                Seat {
                    original: plan.before.clone(),
                    placed: plan.after.clone(),
                },
            );
        }
        next.validate()
            .map_err(|e| ConstructionError::Save(FileError::Invalid(e.to_string())))?;
        files::check_construction_size(&next, target).map_err(ConstructionError::Save)?;
        self.install_construction(next, Growth::default());
        Ok(())
    }
}
fn restore_plan(s: &Scene, pos: CellPos) -> Option<OpeningPlan> {
    let c = read(s, pos)?;
    let axis = c.detail?.opening?.axis;
    let mut leaves = vec![pos];
    if let CellKind::GateLeaf { toward, .. } = c.cell.kind {
        leaves.push(toward.neighbor(pos)?);
    }
    let before = leaves
        .iter()
        .map(|&p| read(s, p))
        .collect::<Option<Vec<_>>>()?;
    let after = if let Some((_, seat)) = s.seat_at(pos) {
        if !seat.intact(s) {
            return None;
        }
        seat.original.clone()
    } else {
        let mut restored = s.clone();
        if !restored.restore_wall(pos) {
            return None;
        }
        leaves
            .iter()
            .map(|&p| read(&restored, p))
            .collect::<Option<Vec<_>>>()?
    };
    let adjustments = after
        .iter()
        .filter(|c| !leaves.contains(&c.pos))
        .copied()
        .collect();
    Some(OpeningPlan {
        axis,
        leaves,
        adjustments,
        restore: true,
        floor: s.active_floor(),
        before,
        after,
    })
}

fn positive_slope(path: WallPath, c: Change) -> Option<bool> {
    let positive = match path {
        WallPath::Facet {
            vertices: [_, from, to, _],
            ..
        }
        | WallPath::Line { from, to }
            if from.x != to.x && from.y != to.y =>
        {
            (from.x < to.x) == (from.y < to.y)
        }
        WallPath::Circle { center, .. } if center.x != c.pos.x && center.y != c.pos.y => {
            (center.x < c.pos.x) != (center.y < c.pos.y)
        }
        WallPath::Oval { min, max, .. } => {
            ((min.x + max.x) < 2 * c.pos.x) != ((min.y + max.y) < 2 * c.pos.y)
        }
        _ => return None,
    };
    Some(positive)
}

fn reconnect(
    s: &Scene,
    c: Change,
    neighbor: Change,
    leaves: &[CellPos],
    along: GateSide,
    cross: GateSide,
    adjustments: &mut Vec<Change>,
) -> Option<Cell> {
    let p = neighbor.pos;
    let path = c.detail?.path;
    if neighbor.detail?.path != path {
        return None;
    }
    let positive = positive_slope(path, c)?;
    let forward = matches!(along, East | South);
    let end = if (matches!(cross, South | East) == positive) == forward {
        along
    } else {
        along.opposite()
    };
    let outer = if end == along {
        *leaves.last()?
    } else {
        *leaves.first()?
    };
    let post = end.neighbor(outer)?;
    let flank = cross.neighbor(post)?;
    // Reconnect the run on the far side of the new straight frame.
    let mut reaches = false;
    for at in [post, flank, cross.neighbor(flank)?] {
        let old = read(s, at)?;
        if old.cell.kind == CellKind::Wall {
            if old.detail?.path != path {
                return None;
            }
            if at != post {
                reaches = true;
                break;
            }
            continue;
        }
        // A temporary post cannot restore a terrain corner from a wall seat.
        if !matches!(old.cell.kind, CellKind::Floor | CellKind::Void)
            || s.rounded_ground(at)
            || protected(s, at)
        {
            return None;
        }
        if !adjustments.iter().any(|a: &Change| a.pos == at) {
            adjustments.push(Change {
                pos: at,
                cell: neighbor.cell,
                detail: Some(WallDetail {
                    path: WallPath::Line {
                        from: outer,
                        to: post,
                    },
                    rounded: true,
                    opening: None,
                }),
            });
        }
        if at == flank
            && end
                .neighbor(at)
                .and_then(|q| s.wall_geometry().get(&q))
                .is_some_and(|d| d.path == path)
        {
            reaches = true;
            break;
        }
        if at != post
            && cross
                .neighbor(p)
                .and_then(|q| s.wall_geometry().get(&q))
                .is_some_and(|d| d.path == path)
            && at == cross.neighbor(flank)?
        {
            reaches = true;
        }
    }
    if !reaches {
        return None;
    }

    let floor = cross
        .neighbor(p)
        .and_then(|q| s.cell(q))
        .filter(|a| a.kind == CellKind::Floor)
        .unwrap_or(Cell {
            kind: CellKind::Floor,
            theme: neighbor.cell.theme,
            look: 0,
        });
    adjustments.push(Change {
        pos: p,
        cell: floor,
        detail: None,
    });
    Some(floor)
}

fn leaf(c: Change, mode: Mode, axis: WallAxis, toward: GateSide) -> Option<Change> {
    let kind = match mode {
        Mode::Door | Mode::SecretDoor => CellKind::Door {
            open: false,
            secret: mode == Mode::SecretDoor,
        },
        Mode::Gate => CellKind::GateLeaf {
            open: false,
            toward,
        },
        Mode::Window => CellKind::Window,
        _ => return None,
    };
    let mut d = c.detail.unwrap_or(WallDetail {
        path: WallPath::Line {
            from: c.pos,
            to: toward.neighbor(c.pos)?,
        },
        rounded: false,
        opening: None,
    });
    d.opening = Some(Opening {
        axis,
        look: c.cell.look,
    });
    Some(Change {
        pos: c.pos,
        cell: Cell {
            kind,
            look: 0,
            ..c.cell
        },
        detail: Some(d),
    })
}

fn fit(
    s: &Scene,
    wall: Change,
    mode: Mode,
    axis: WallAxis,
    along: GateSide,
    pack: Option<&crate::pack::TexturePack>,
) -> Option<OpeningPlan> {
    let across = if axis == Horizontal { South } else { East };
    let mut before = vec![wall];
    if mode == Mode::Gate {
        let second = read(s, along.neighbor(wall.pos)?)?;
        if second.cell.kind != CellKind::Wall {
            return None;
        }
        before.push(second);
    }
    let leaves: Vec<_> = before.iter().map(|c| c.pos).collect();
    let mut after = Vec::new();
    let mut adjustments = Vec::new();
    for (index, c) in before.iter().enumerate() {
        if protected(s, c.pos)
            || [East, West, North, South]
                .iter()
                .filter(|side| {
                    side.neighbor(c.pos)
                        .and_then(|q| s.cell(q))
                        .is_some_and(|c| c.kind.is_partition())
                })
                .count()
                > 2
        {
            return None;
        }
        let toward = if index == 0 { along } else { along.opposite() };
        after.push(leaf(*c, mode, axis, toward)?);
        for cross in [across, across.opposite()] {
            let p = cross.neighbor(c.pos)?;
            let neighbor = read(s, p)?;
            if protected(s, p) {
                return None;
            }
            let approach = match neighbor.cell.kind {
                CellKind::Wall => {
                    reconnect(s, *c, neighbor, &leaves, along, cross, &mut adjustments)?
                }
                CellKind::Floor | CellKind::Void | CellKind::Breach => {
                    if neighbor.cell.kind == CellKind::Void
                        && (s.terrain_cell(p).is_none()
                            || !s.active_surface_at(p, s.adjacent_floor(false).is_some()))
                    {
                        return None;
                    }
                    neighbor.cell
                }
                _ => return None,
            };
            if mode != Mode::Window && pack.is_some_and(|def| def.material_for(approach).flow) {
                return None;
            }
        }
    }
    for (at, side) in [(wall.pos, along.opposite()), (*leaves.last()?, along)] {
        let p = side.neighbor(at)?;
        if !adjustments
            .iter()
            .any(|c| c.pos == p && c.cell.kind == CellKind::Wall)
            && !s.cell(p)?.kind.is_partition()
        {
            return None;
        }
    }
    for &c in &adjustments {
        before.push(read(s, c.pos)?);
        after.push(c);
    }
    Some(OpeningPlan {
        axis,
        leaves,
        adjustments,
        restore: false,
        floor: s.active_floor(),
        before,
        after,
    })
}
