//! Sparse drawing information. Removing a cell never regenerates its neighbours.
use super::{Cell, CellKind, CellPos, FloorMap, GateSide, GridSize, Growth, Scene, SceneError};
use crate::walls::{WallAxis, wall_axis};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WallPath {
    /// Clockwise run with its two neighbours, sufficient to reproduce both junctions.
    Facet {
        vertices: [CellPos; 4],
        rounded: bool,
    },
    Oval {
        min: CellPos,
        max: CellPos,
        roughness: u8,
    },
    Circle {
        center: CellPos,
        radius: u32,
    },
    Line {
        from: CellPos,
        to: CellPos,
    },
}

impl WallPath {
    pub(crate) fn shifted(self, by: Growth) -> Self {
        match self {
            Self::Facet { vertices, rounded } => Self::Facet {
                vertices: vertices.map(|p| by.translate(p)),
                rounded,
            },
            Self::Oval {
                min,
                max,
                roughness,
            } => Self::Oval {
                min: by.translate(min),
                max: by.translate(max),
                roughness,
            },
            Self::Circle { center, radius } => Self::Circle {
                center: by.translate(center),
                radius,
            },
            Self::Line { from, to } => Self::Line {
                from: by.translate(from),
                to: by.translate(to),
            },
        }
    }

    pub(crate) fn valid(self, grid: GridSize, pos: CellPos) -> bool {
        match self {
            Self::Facet { vertices, .. } => {
                vertices.iter().all(|&p| grid.contains(p))
                    && vertices.windows(2).all(|pair| pair[0] != pair[1])
            }
            Self::Oval {
                min,
                max,
                roughness,
            } => {
                min.x < max.x
                    && min.y < max.y
                    && grid.contains(max)
                    && roughness <= 6
                    && (min.x..=max.x).contains(&pos.x)
                    && (min.y..=max.y).contains(&pos.y)
            }
            Self::Circle { center, radius } => {
                if radius == 0
                    || radius >= grid.cols().min(grid.rows())
                    || !grid.contains(center)
                    || center.x < radius
                    || center.y < radius
                    || center.x + radius >= grid.cols()
                    || center.y + radius >= grid.rows()
                {
                    return false;
                }
                let square =
                    4 * (pos.x.abs_diff(center.x).pow(2) + pos.y.abs_diff(center.y).pow(2));
                ((2 * radius - 1).pow(2)..=(2 * radius + 1).pow(2)).contains(&square)
            }
            Self::Line { from, to } => from != to && grid.contains(from) && grid.contains(to),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opening {
    pub axis: WallAxis,
    /// The original wall's texture slot. The theme is still on the cell.
    pub look: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WallDetail {
    pub path: WallPath,
    pub rounded: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening: Option<Opening>,
}

impl FloorMap {
    pub(super) fn shift_geometry(&mut self, shift: Growth) {
        if shift != Growth::default() && !self.rounded_ground.is_empty() {
            self.rounded_ground = Arc::new(
                self.rounded_ground
                    .iter()
                    .map(|&p| shift.translate(p))
                    .collect(),
            );
        }
        if shift != Growth::default() && !self.seats.is_empty() {
            self.seats = Arc::new(
                self.seats
                    .iter()
                    .map(|(&p, s)| (shift.translate(p), s.shifted(shift)))
                    .collect(),
            );
        }
        if shift == Growth::default() || self.wall_geometry.is_empty() {
            return;
        }
        self.wall_geometry = Arc::new(
            self.wall_geometry
                .iter()
                .map(|(&pos, &detail)| {
                    (
                        shift.translate(pos),
                        WallDetail {
                            path: detail.path.shifted(shift),
                            ..detail
                        },
                    )
                })
                .collect(),
        );
    }

    pub(super) fn validate_geometry(&self, grid: GridSize) -> Result<(), SceneError> {
        if self.rounded_ground.iter().any(|&p| !grid.contains(p)) {
            return Err(SceneError::Corrupt("invalid terrain edge".into()));
        }
        if self.seats.iter().any(|(&p, s)| !s.valid(grid, p)) {
            return Err(SceneError::Corrupt("invalid opening footprint".into()));
        }
        for (&pos, detail) in self.wall_geometry.iter() {
            if !grid.contains(pos) || !detail.path.valid(grid, pos) {
                return Err(SceneError::Corrupt("invalid wall path".into()));
            }
            let cell = self.cells[(pos.y * grid.cols() + pos.x) as usize];
            let compatible = match (cell.kind, detail.opening) {
                (CellKind::Wall, None)
                | (CellKind::Door { .. } | CellKind::Gate { .. } | CellKind::Window, Some(_)) => {
                    true
                }
                (CellKind::GateLeaf { toward, open }, Some(saved)) => {
                    saved.axis == gate_axis(toward)
                        && toward.neighbor(pos).is_some_and(|p| {
                            grid.contains(p)
                                && self.cells[(p.y * grid.cols() + p.x) as usize].kind
                                    == CellKind::GateLeaf {
                                        open,
                                        toward: toward.opposite(),
                                    }
                        })
                }
                _ => false,
            };
            if !compatible {
                return Err(SceneError::Corrupt(
                    "wall geometry disagrees with terrain".into(),
                ));
            }
        }
        Ok(())
    }
}

fn gate_axis(side: GateSide) -> WallAxis {
    match side {
        GateSide::East | GateSide::West => WallAxis::Horizontal,
        GateSide::North | GateSide::South => WallAxis::Vertical,
    }
}

impl Scene {
    #[must_use]
    pub fn wall_geometry(&self) -> &BTreeMap<CellPos, WallDetail> {
        &self.wall_geometry
    }

    #[must_use]
    pub fn rounded_ground(&self, p: CellPos) -> bool {
        self.rounded_ground.contains(&p)
    }
    pub(crate) fn rounded_ground_cells(&self) -> &std::collections::BTreeSet<CellPos> {
        &self.rounded_ground
    }
    pub(crate) fn set_ground_corner(&mut self, p: CellPos, round: bool) {
        if round {
            Arc::make_mut(&mut self.rounded_ground).insert(p);
        } else if self.rounded_ground(p) {
            Arc::make_mut(&mut self.rounded_ground).remove(&p);
        }
    }
    pub(crate) fn set_wall_detail(&mut self, pos: CellPos, detail: Option<WallDetail>) {
        if self.wall_geometry.get(&pos) == detail.as_ref() {
            return;
        }
        let entries = Arc::make_mut(&mut self.wall_geometry);
        if let Some(detail) = detail {
            entries.insert(pos, detail);
        } else {
            entries.remove(&pos);
        }
    }

    pub(super) fn update_wall_detail(&mut self, pos: CellPos, old: Cell, kind: CellKind) {
        let Some(mut detail) = self.wall_geometry.get(&pos).copied() else {
            return;
        };
        detail.opening = match kind {
            CellKind::Wall => None,
            CellKind::Door { .. }
            | CellKind::Window
            | CellKind::Gate { .. }
            | CellKind::GateLeaf { .. } => {
                let axis = if let CellKind::GateLeaf { toward, .. } = kind {
                    gate_axis(toward)
                } else {
                    wall_axis(self, pos)
                };
                Some(Opening {
                    axis,
                    look: detail.opening.map_or(old.look, |opening| opening.look),
                })
            }
            CellKind::Void | CellKind::Floor | CellKind::Breach => {
                self.set_wall_detail(pos, None);
                return;
            }
        };
        self.set_wall_detail(pos, Some(detail));
    }

    /// Restore only a recorded opening, never overwrite an unrelated manual edit.
    /// A double gate needs both original wall samples.
    pub fn restore_wall(&mut self, pos: CellPos) -> bool {
        if let Some(result) = self.restore_seat(pos) {
            return result;
        }
        let Some(cell) = self.cell(pos) else {
            return false;
        };
        let mut positions = vec![pos];
        if let CellKind::GateLeaf { toward, .. } = cell.kind {
            let Some(partner) = toward.neighbor(pos) else {
                return false;
            };
            positions.push(partner);
        }
        let mut walls = Vec::new();
        for at in positions {
            let Some(opening) = self.wall_geometry.get(&at).and_then(|wall| wall.opening) else {
                return false;
            };
            let Some(cell) = self.cell(at) else {
                return false;
            };
            walls.push((
                at,
                Cell {
                    kind: CellKind::Wall,
                    look: opening.look,
                    ..cell
                },
            ));
        }
        for (at, cell) in walls {
            let _ = self.set_cell(at, cell);
        }
        true
    }
}
