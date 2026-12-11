//! Balcony geometry and miniature positions in the shared grid.
use super::{CellPos, GateSide, Scene};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BalconyMark {
    Deck,
    FloorOpening,
    OpenEdge(GateSide),
    Railing(GateSide),
    IronRailing(GateSide),
    StoneRailing(GateSide),
    Opening(GateSide),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BalconyEdge {
    Open,
    Railing,
    IronRailing,
    StoneRailing,
    Opening,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BalconyCell {
    pub deck: bool,
    pub opening: bool,
    pub edges: [Option<BalconyEdge>; 4],
}

impl BalconyCell {
    pub const SIDES: [GateSide; 4] = [
        GateSide::North,
        GateSide::East,
        GateSide::South,
        GateSide::West,
    ];

    /// Only the visible railing edges, without deck or editing annotations.
    pub(crate) fn rails(self) -> Option<Self> {
        let edges = self.edges.map(|edge| {
            edge.filter(|e| {
                matches!(
                    e,
                    BalconyEdge::Railing | BalconyEdge::IronRailing | BalconyEdge::StoneRailing
                )
            })
        });
        edges.iter().any(Option::is_some).then_some(Self {
            edges,
            ..Self::default()
        })
    }

    fn apply(&mut self, mark: BalconyMark, enabled: bool) {
        let (side, edge) = match mark {
            BalconyMark::Deck => {
                self.deck = enabled;
                return;
            }
            BalconyMark::FloorOpening => {
                self.opening = enabled;
                return;
            }
            BalconyMark::OpenEdge(side) => (side, BalconyEdge::Open),
            BalconyMark::IronRailing(side) => (side, BalconyEdge::IronRailing),
            BalconyMark::StoneRailing(side) => (side, BalconyEdge::StoneRailing),
            BalconyMark::Railing(side) => (side, BalconyEdge::Railing),
            BalconyMark::Opening(side) => (side, BalconyEdge::Opening),
        };
        let index = match side {
            GateSide::North => 0,
            GateSide::East => 1,
            GateSide::South => 2,
            GateSide::West => 3,
        };
        if enabled {
            self.edges[index] = Some(edge);
        } else if self.edges[index] == Some(edge) {
            self.edges[index] = None;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FloorPosition {
    pub pos: CellPos,
    pub label: String,
}

impl Scene {
    /// The lower floor visible through openings and unbuilt cells of this balcony.
    pub(crate) fn projected_lower_floor(&self) -> Option<usize> {
        self.balcony()
            .iter()
            .any(|(&pos, mark)| {
                (mark.deck || mark.opening)
                    && self
                        .cell(pos)
                        .is_some_and(|c| c.kind == super::CellKind::Floor)
            })
            .then(|| self.adjacent_floor(false))
            .flatten()
    }

    /// Outside material is drawn on ordinary maps. Balcony cutaways expose the lower floor.
    pub(crate) fn active_surface_at(&self, pos: CellPos, projects_lower: bool) -> bool {
        self.cell(pos).is_some_and(|cell| {
            !projects_lower
                || match cell.kind {
                    super::CellKind::Void => self.floor().elevation_ft == 0,
                    super::CellKind::Floor => {
                        !self.balcony().get(&pos).is_some_and(|mark| mark.opening)
                    }
                    _ => true,
                }
        })
    }

    #[must_use]
    pub fn balcony(&self) -> &std::collections::BTreeMap<CellPos, BalconyCell> {
        &self.balcony
    }

    pub fn set_balcony_mark(&mut self, pos: CellPos, mark: BalconyMark, enabled: bool) -> bool {
        if !self.grid().contains(pos) {
            return false;
        }
        if enabled
            && let BalconyMark::Railing(side)
            | BalconyMark::IronRailing(side)
            | BalconyMark::StoneRailing(side) = mark
            && !self.supports_railing(pos, side)
        {
            return false;
        }
        let current = self.balcony.get(&pos).copied().unwrap_or_default();
        let mut next = current;
        next.apply(mark, enabled);
        if next == current {
            return false;
        }
        if next == BalconyCell::default() {
            self.balcony.remove(&pos);
        } else {
            self.balcony.insert(pos, next);
        }
        if mark == BalconyMark::FloorOpening {
            self.trim_railings(pos);
        }
        true
    }

    #[must_use]
    pub fn supports_railing(&self, pos: CellPos, side: GateSide) -> bool {
        let solid = |p| {
            self.cell(p)
                .is_some_and(|c| c.kind == super::CellKind::Floor)
                && !self.balcony().get(&p).is_some_and(|m| m.opening)
        };
        self.adjacent_floor(false).is_some()
            && solid(pos)
            && side.neighbor(pos).is_none_or(|p| {
                self.cell(p).is_none_or(|c| {
                    c.kind == super::CellKind::Void
                        || self.balcony().get(&p).is_some_and(|m| m.opening)
                })
            })
    }

    pub(crate) fn trim_railings(&mut self, pos: CellPos) {
        for side in BalconyCell::SIDES {
            self.trim_railing(pos, side);
            if let Some(other) = side.neighbor(pos) {
                self.trim_railing(other, side.opposite());
            }
        }
    }

    fn trim_railing(&mut self, pos: CellPos, side: GateSide) {
        let Some(mark) = self.balcony().get(&pos) else {
            return;
        };
        let index = BalconyCell::SIDES
            .iter()
            .position(|&s| s == side)
            .unwrap_or_default();
        let edge = match mark.edges[index] {
            Some(BalconyEdge::Railing) => BalconyMark::Railing(side),
            Some(BalconyEdge::IronRailing) => BalconyMark::IronRailing(side),
            Some(BalconyEdge::StoneRailing) => BalconyMark::StoneRailing(side),
            _ => return,
        };
        if !self.supports_railing(pos, side) {
            self.set_balcony_mark(pos, edge, false);
        }
    }

    #[must_use]
    pub fn floor_positions(&self) -> &[FloorPosition] {
        &self.floor_positions
    }

    /// An empty label removes the marker at this floor and cell.
    pub fn set_floor_position(&mut self, pos: CellPos, label: &str) -> bool {
        if !self.grid().contains(pos) {
            return false;
        }
        let label: String = label.trim().chars().take(48).collect();
        if let Some(index) = self.floor_positions.iter().position(|item| item.pos == pos) {
            if self.floor_positions[index].label == label {
                return false;
            }
            if label.is_empty() {
                self.floor_positions.remove(index);
            } else {
                self.floor_positions[index].label = label;
            }
            return true;
        }
        if label.is_empty() {
            return false;
        }
        self.floor_positions.push(FloorPosition { pos, label });
        true
    }
}
