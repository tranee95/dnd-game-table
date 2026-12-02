//! Two landings share one persistent flight. Its straight length follows the floor elevations.
use super::{CellPos, Scene};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Landing {
    pub floor: usize,
    pub cell: CellPos,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StairPosition {
    pub name: String,
    pub feet: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stair {
    pub ends: [Landing; 2],
    pub open: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub positions: Vec<StairPosition>,
    pub manual_ft: Option<u64>,
}

impl Stair {
    #[must_use]
    pub fn ascending(&self, scene: &Scene) -> [Landing; 2] {
        let mut ends = self.ends;
        ends.sort_by_key(|end| scene.floors[end.floor].details.elevation_ft);
        ends
    }
    pub const MAX_MANUAL_FT: u64 = 5 * u32::MAX as u64;
    #[must_use]
    pub fn other(&self, end: Landing) -> Option<Landing> {
        match self.ends {
            [a, b] if a == end => Some(b),
            [a, b] if b == end => Some(a),
            _ => None,
        }
    }
    #[must_use]
    pub fn feet(&self, scene: &Scene) -> u64 {
        self.manual_ft.unwrap_or_else(|| {
            let [a, b] = self.ends;
            let dz = u128::from(
                scene.floors[a.floor]
                    .details
                    .elevation_ft
                    .abs_diff(scene.floors[b.floor].details.elevation_ft),
            );
            let dx = u128::from(a.cell.x.abs_diff(b.cell.x)) * 5;
            let dy = u128::from(a.cell.y.abs_diff(b.cell.y)) * 5;
            let squared = dx * dx + dy * dy + dz * dz;
            let root = squared.isqrt();
            u64::try_from(root + u128::from(root * root != squared))
                .unwrap_or(u64::MAX)
                .div_ceil(5)
                * 5
        })
    }
}
impl Scene {
    #[must_use]
    pub fn landing(&self, cell: CellPos) -> Landing {
        Landing {
            floor: self.active_floor(),
            cell,
        }
    }
    #[must_use]
    pub fn stairs(&self) -> &[Stair] {
        &self.stairs
    }
    #[must_use]
    pub fn stair_at(&self, end: Landing) -> Option<&Stair> {
        self.stairs.iter().find(|s| s.ends.contains(&end))
    }
}
