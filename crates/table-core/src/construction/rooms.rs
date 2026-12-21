//! Combine a local footprint with the original storey before checking conflicts.
//! Decisions always see the same input, including when a draft grows the grid.
use super::{Cell, CellKind, CellPos, Construction, ConstructionError, Draft, Scene};
use std::collections::HashSet;

type Point = (i64, i64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoomKind {
    #[default]
    Building,
    Natural,
}

use crate::{edit::Paint, scene::ThemeId, session::Session, tools::Mode};

impl Session {
    #[must_use]
    pub fn room_kind(&self) -> RoomKind {
        match self.tools.mode() {
            Mode::WallRoom => self.wall_gesture.room_kind.unwrap_or(
                if self.wall_shape() == super::WallShape::Cave {
                    RoomKind::Natural
                } else {
                    RoomKind::Building
                },
            ),
            Mode::WallCorridor => self.wall_gesture.corridor_kind,
            _ => RoomKind::Building,
        }
    }

    // Resolve by catalog ID, never by theme index. A missing cave pack
    // falls back to the user's current palette.
    pub fn init_natural_materials(&mut self, pack: &crate::pack::TexturePack) {
        let find = |kind, ids: &[&str]| {
            let catalog = pack.catalog(kind);
            ids.iter().find_map(|id| {
                catalog
                    .iter()
                    .find(|(_, _, m)| m.id == *id)
                    .map(|(theme, look, _)| (*theme, *look))
            })
        };
        if self.wall_gesture.natural_wall.is_none() {
            self.wall_gesture.natural_wall =
                find(CellKind::Wall, &["cave_ochre_wall", "wall_moss"]);
        }
        if self.wall_gesture.natural_floor.is_none() {
            self.wall_gesture.natural_floor = find(CellKind::Floor, &["cave_shale", "cave_floor"]);
        }
        self.sync_tools();
    }

    #[must_use]
    pub fn room_floor_material(&self) -> (Option<ThemeId>, u8) {
        if self.room_kind() == RoomKind::Natural
            && let Some((theme, look)) = self.wall_gesture.natural_floor
        {
            return (Some(theme), look);
        }
        if let Some((theme, look)) = self.wall_gesture.building_floor {
            return (Some(theme), look);
        }
        if self.terrain == Paint::Floor {
            (self.terrain_theme, self.terrain_look)
        } else {
            (None, 0)
        }
    }

    pub(crate) fn room_wall_material(&self) -> (Option<ThemeId>, u8) {
        if self.room_kind() == RoomKind::Natural
            && let Some((theme, look)) = self.wall_gesture.natural_wall
        {
            return (Some(theme), look);
        }
        (self.wall_theme, self.wall_look)
    }
}

impl Draft {
    // Tag only newly occupied cells. Existing rooms keep their finishes,
    // even when the new perimeter cuts across the old one.
    pub(super) fn cover_room(&mut self, kind: RoomKind) {
        use crate::scene::RoofMaterial;
        let natural = kind == RoomKind::Natural;
        for c in &self.changes {
            if c.cell.kind == CellKind::Void {
                continue;
            }
            let old = self.growth.untranslate(c.pos);
            // Cutting through an existing wall changes the passage below,
            // while the original eave stays on its own side of the join.
            if c.cell.kind == CellKind::Floor
                && old
                    .and_then(|p| self.source.cell(p))
                    .is_some_and(|cell| cell.kind == CellKind::Wall)
            {
                continue;
            }
            let previous = old
                .map(|p| self.source.roof_material(p))
                .unwrap_or_default();
            if previous.natural() != natural {
                self.covers.insert(
                    c.pos,
                    if natural {
                        RoofMaterial::Rock
                    } else {
                        RoofMaterial::Clay
                    },
                );
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoomOperation {
    #[default]
    Build,
    Merge,
    Subtract,
}

pub(super) fn position((x, y): Point) -> Option<CellPos> {
    Some(CellPos::new(u32::try_from(x).ok()?, u32::try_from(y).ok()?))
}

pub(super) fn world(origin: Point, pos: CellPos) -> Point {
    (origin.0 + i64::from(pos.x), origin.1 + i64::from(pos.y))
}

struct Overlap<'a> {
    scene: &'a Scene,
    inside: HashSet<Point>,
    edge: HashSet<Point>,
}
impl Overlap<'_> {
    // Require an existing room on one side and proposed interior on the
    // opposite side. Preserve exposed corners and isolated pillars.
    fn divider(&self, (x, y): Point) -> bool {
        let around = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)];
        let kind = |p| {
            position(p)
                .and_then(|q| self.scene.cell(q))
                .unwrap_or_default()
                .kind
        };
        let interior = |p| position(p).is_some_and(|q| self.scene.enclosed_space(q));
        let exposed = around.iter().any(|&p| {
            !self.inside.contains(&p)
                && !self.edge.contains(&p)
                && !kind(p).is_partition()
                && !interior(p)
        });
        if exposed {
            return false;
        }
        // On a tight curve both neighbouring wall cells can be diagonal.
        // Only follow the same authored path, never a nearby isolated pillar.
        let diagonal = [
            (x - 1, y - 1),
            (x + 1, y - 1),
            (x - 1, y + 1),
            (x + 1, y + 1),
        ];
        let path = |p| {
            position(p)
                .and_then(|q| self.scene.wall_geometry().get(&q))
                .map(|d| d.path)
        };
        if !around.iter().any(|&p| kind(p).is_partition())
            && !path((x, y)).is_some_and(|run| diagonal.iter().any(|&p| path(p) == Some(run)))
        {
            return false;
        }
        // The old room can touch its outer corner only diagonally. Once
        // completely engulfed that corner must not survive as a lone pillar.
        if self.inside.contains(&(x, y)) && diagonal.into_iter().any(interior) {
            return true;
        }
        around
            .iter()
            .enumerate()
            .any(|(i, &p)| interior(p) && self.inside.contains(&around[i ^ 1]))
    }
}

impl Construction {
    pub(super) fn room_draft(
        mut self,
        scene: &Scene,
        origin: Point,
        op: RoomOperation,
        floor: Option<Cell>,
    ) -> Result<Draft, ConstructionError> {
        let overlap = (op == RoomOperation::Merge).then(|| {
            let (mut inside, mut edge) = (HashSet::new(), HashSet::new());
            for c in &self.changes {
                let set = if c.cell.kind == CellKind::Floor {
                    &mut inside
                } else {
                    &mut edge
                };
                set.insert(world(origin, c.pos));
            }
            Overlap {
                scene,
                inside,
                edge,
            }
        });
        let mut kept = Vec::new();
        self.changes.retain_mut(|change| {
            let point = world(origin, change.pos);
            let rim = change.cell.kind == CellKind::Wall;
            let Some((p, old)) = position(point).and_then(|p| Some((p, scene.cell(p)?))) else {
                return op != RoomOperation::Subtract && (rim || floor.is_some());
            };
            match (op, old.kind) {
                // Keep an existing wall's path and material. A deliberate
                // change to its corner style on the same path is allowed.
                (RoomOperation::Build | RoomOperation::Merge, CellKind::Wall) => {
                    if overlap.as_ref().is_some_and(|area| area.divider(point)) {
                        change.cell = floor.unwrap_or_default();
                        change.detail = None;
                        return true;
                    }
                    if !rim && op == RoomOperation::Merge {
                        kept.push(p);
                    }
                    rim && change.cell == old
                        && change
                            .detail
                            .zip(scene.wall_geometry().get(&p))
                            .is_some_and(|(local, existing)| {
                                local.rounded != existing.rounded
                                    && same_edge(local.path, existing.path, origin)
                            })
                }
                (RoomOperation::Build, CellKind::Floor) => rim,
                (RoomOperation::Merge, CellKind::Floor | CellKind::Void) => {
                    if rim {
                        !scene.enclosed_space(p)
                    } else {
                        old.kind == CellKind::Void && floor.is_some()
                    }
                }
                (RoomOperation::Subtract, CellKind::Void | CellKind::Wall) => false,
                (RoomOperation::Subtract, CellKind::Floor) => {
                    if !rim {
                        change.cell = Cell::default();
                    }
                    true
                }
                // Leave protected cells in the plan for the common validator.
                _ => true,
            }
        });
        let mut draft = self.draft(scene, origin)?;
        draft.skipped = kept
            .into_iter()
            .map(|p| draft.growth.translate(p))
            .collect();
        Ok(draft)
    }
}

fn same_edge(local: super::WallPath, existing: super::WallPath, origin: Point) -> bool {
    use super::WallPath;
    match (local, existing) {
        (WallPath::Line { from, to }, WallPath::Line { from: a, to: b }) => {
            world(origin, from) == world((0, 0), a) && world(origin, to) == world((0, 0), b)
        }
        (WallPath::Facet { vertices: a, .. }, WallPath::Facet { vertices: b, .. }) => {
            a.map(|p| world(origin, p)) == b.map(|p| world((0, 0), p))
        }
        _ => false,
    }
}
