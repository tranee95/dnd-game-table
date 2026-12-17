//! Two landings share one persistent flight. Its straight length follows the floor elevations.
use super::{CellPos, GridSize, Growth, Scene};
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
    /// Art supplied by the linked landing, or a standard flight for a bare link.
    /// A local stair prop is already drawn by the ordinary object renderer.
    #[must_use]
    pub fn projected_picture(&self, scene: &Scene, end: Landing) -> Option<super::MapObject> {
        self.projected_picture_on(scene, end, scene.grid(), Growth::default())
    }

    pub(crate) fn projected_picture_on(
        &self,
        scene: &Scene,
        end: Landing,
        grid: GridSize,
        growth: Growth,
    ) -> Option<super::MapObject> {
        use super::{Blocks, MapObject, ObjectId, Rotation};
        let other = self.other(end)?;
        let art = |landing: Landing| {
            scene.floors[landing.floor]
                .objects
                .iter()
                .rev()
                .find(|object| {
                    object.covers(landing.cell)
                        && matches!(
                            object.prop.as_str(),
                            "timber_stairs" | "grand_steps" | "ladder_shaft" | "loading_ramp"
                        )
                })
        };
        if art(end).is_some() {
            return None;
        }
        // Find art in the original scene, but clamp the picture on the proposed grid.
        let cell = growth.translate(end.cell);
        if let Some(source) = art(other) {
            let mut picture = source.clone();
            let (w, h) = picture.footprint();
            picture.pos = CellPos::new(
                cell.x
                    .saturating_sub(other.cell.x - source.pos.x)
                    .min(grid.cols() - w),
                cell.y
                    .saturating_sub(other.cell.y - source.pos.y)
                    .min(grid.rows() - h),
            );
            return Some(picture);
        }
        let height = grid.rows().min(3);
        Some(MapObject {
            id: ObjectId(0),
            prop: "timber_stairs".into(),
            pos: CellPos::new(
                cell.x,
                cell.y.saturating_sub(height / 2).min(grid.rows() - height),
            ),
            width: 1,
            height,
            rotation: Rotation::R0,
            blocks: Blocks::NONE,
        })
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
    pub fn projected_stair_pictures(&self) -> impl Iterator<Item = super::MapObject> + '_ {
        self.stairs().iter().filter_map(|stair| {
            let end = stair
                .ends
                .iter()
                .find(|end| end.floor == self.active_floor())?;
            stair.projected_picture(self, *end)
        })
    }

    #[must_use]
    pub fn stair_at(&self, end: Landing) -> Option<&Stair> {
        self.stairs.iter().find(|s| s.ends.contains(&end))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        grid::GridSize,
        scene::{Blocks, NewObject, Rotation, ThemeId},
    };

    #[test]
    fn linked_flight_shows_the_whole_rotated_stair_at_the_other_landing() {
        let mut scene = Scene::new("Hall", GridSize::new(9, 9).unwrap(), ThemeId(0));
        scene
            .add_object(NewObject {
                prop: "timber_stairs".into(),
                pos: CellPos::new(1, 2),
                width: 1,
                height: 3,
                rotation: Rotation::R90,
                blocks: Blocks::NONE,
            })
            .unwrap();
        let bottom = scene.landing(CellPos::new(2, 2));
        scene.add_floor_above("Attic").unwrap();
        let top = scene.landing(CellPos::new(5, 6));
        let stair = Stair {
            ends: [bottom, top],
            open: true,
            positions: Vec::new(),
            manual_ft: None,
        };
        let picture = stair.projected_picture(&scene, top).unwrap();
        assert_eq!(picture.pos, CellPos::new(4, 6));
        assert_eq!(picture.rotation, Rotation::R90);
        assert_eq!(picture.footprint(), (3, 1));
        assert!(stair.projected_picture(&scene, bottom).is_none());
        assert_eq!(scene.objects(), []);
    }
}
