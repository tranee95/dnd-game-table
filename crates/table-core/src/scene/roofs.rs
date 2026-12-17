//! Inferred roofs and sparse corrections on their owning floor.
use super::{CellKind, CellPos, Scene, WallPath};
use std::collections::{BTreeMap, BTreeSet};

/// The roof pattern chosen by the map author.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum RoofMaterial {
    #[default]
    Clay,
    Slate,
    Shingle,
    Rock,
    Earth,
    Grass,
}

impl RoofMaterial {
    #[must_use]
    pub const fn terrain(self) -> Option<&'static str> {
        match self {
            Self::Rock => Some("rock_grey"),
            Self::Grass => Some("grass"),
            Self::Earth => Some("dirt"),
            _ => None,
        }
    }

    #[must_use]
    pub const fn natural(self) -> bool {
        self.terrain().is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoofEdit {
    Finish(RoofMaterial),
    AddCell,
    RemoveCell,
    RemoveRoof,
}

fn neighbors(p: CellPos) -> impl Iterator<Item = CellPos> {
    [(0, 1), (0, -1), (1, 0), (-1, 0)]
        .into_iter()
        .filter_map(move |(x, y)| {
            Some(CellPos::new(
                p.x.checked_add_signed(x)?,
                p.y.checked_add_signed(y)?,
            ))
        })
}

// Derived data is shared by read-only floor snapshots and excluded from scene equality.
#[derive(Debug, Default, Clone)]
pub(super) struct ProjectionCache {
    exterior: std::sync::OnceLock<std::sync::Arc<Vec<bool>>>,
    roofs: std::sync::OnceLock<std::sync::Arc<BTreeSet<CellPos>>>,
    pub(super) concealed: std::sync::OnceLock<Option<std::sync::Arc<super::FloorMap>>>,
}

impl PartialEq for ProjectionCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl Eq for ProjectionCache {}

impl Scene {
    /// Enclosed floor cells carry roofing. Courtyards and marked openings stay open.
    #[must_use]
    pub fn roof_cells(&self) -> &BTreeSet<CellPos> {
        self.projection_cache
            .roofs
            .get_or_init(|| std::sync::Arc::new(self.infer_roofs()))
    }

    pub(crate) fn explicit_roof(&self, pos: CellPos) -> bool {
        self.roof_edits.get(&pos) == Some(&true)
    }

    pub(crate) fn cut_roof(&self, pos: CellPos) -> bool {
        self.roof_edits.get(&pos) == Some(&false)
    }

    // Painting outdoor terrain also creates Floor cells. Determine enclosure
    // before applying any cosmetic roof additions or cutouts.
    fn exterior(&self) -> &[bool] {
        self.projection_cache
            .exterior
            .get_or_init(|| std::sync::Arc::new(self.flood_exterior()))
    }

    pub(crate) fn enclosed_floor(&self, pos: CellPos) -> bool {
        self.cell(pos).is_some_and(|c| c.kind == CellKind::Floor) && self.enclosed_space(pos)
    }

    pub(crate) fn enclosed_space(&self, pos: CellPos) -> bool {
        self.index(pos).is_some_and(|i| {
            matches!(self.cells()[i].kind, CellKind::Floor | CellKind::Void) && !self.exterior()[i]
        })
    }

    fn flood_exterior(&self) -> Vec<bool> {
        let grid = self.grid();
        let mut outside = vec![false; self.cells().len()];
        let mut stack = Vec::new();
        let mut visit = |p: CellPos, stack: &mut Vec<CellPos>| {
            let Some(index) = self.index(p) else { return };
            if !outside[index]
                && matches!(
                    self.cells()[index].kind,
                    CellKind::Floor | CellKind::Void | CellKind::Breach
                )
            {
                outside[index] = true;
                stack.push(p);
            }
        };
        for x in 0..grid.cols() {
            visit(CellPos::new(x, 0), &mut stack);
            visit(CellPos::new(x, grid.rows() - 1), &mut stack);
        }
        for y in 0..grid.rows() {
            visit(CellPos::new(0, y), &mut stack);
            visit(CellPos::new(grid.cols() - 1, y), &mut stack);
        }
        while let Some(p) = stack.pop() {
            for n in neighbors(p) {
                visit(n, &mut stack);
            }
        }
        outside
    }

    fn infer_roofs(&self) -> BTreeSet<CellPos> {
        let grid = self.grid();
        let outside = self.exterior();
        let mut roofs = BTreeSet::new();
        for (i, cell) in self.cells().iter().enumerate() {
            if outside[i] || cell.kind != CellKind::Floor {
                continue;
            }
            let Ok(index) = u32::try_from(i) else {
                continue;
            };
            let p = CellPos::new(index % grid.cols(), index / grid.cols());
            if !self
                .balcony()
                .get(&p)
                .is_some_and(|mark| mark.opening || mark.deck || mark.rails().is_some())
            {
                roofs.insert(p);
            }
        }
        // Extend the enclosed footprint only onto structural boundary cells.
        // A corner meets the interior diagonally between two structural sides.
        let wall = |pos| {
            self.cell(pos).is_some_and(|cell| {
                matches!(
                    cell.kind,
                    CellKind::Wall
                        | CellKind::Door { .. }
                        | CellKind::Window
                        | CellKind::Gate { .. }
                        | CellKind::GateLeaf { .. }
                )
            })
        };
        let mut eaves = BTreeSet::new();
        for &inside in &roofs {
            eaves.extend(neighbors(inside).filter(|&pos| wall(pos)));
            for dx in [-1, 1] {
                for dy in [-1, 1] {
                    let (Some(x), Some(y)) = (
                        inside.x.checked_add_signed(dx),
                        inside.y.checked_add_signed(dy),
                    ) else {
                        continue;
                    };
                    let corner = CellPos::new(x, y);
                    if wall(corner)
                        && wall(CellPos::new(x, inside.y))
                        && wall(CellPos::new(inside.x, y))
                    {
                        eaves.insert(corner);
                    }
                }
            }
        }
        self.close_tips(&mut eaves, wall);
        roofs.extend(eaves);
        for (&p, &v) in &self.roof_edits {
            if v {
                roofs.insert(p);
            } else {
                roofs.remove(&p);
            }
        }
        roofs
    }

    // At an acute corner two walls can touch for several cells before the
    // first walkable cell fits between them. Both runs must already belong
    // to the eaves and meet at an authored endpoint. Never span a breach.
    fn close_tips(&self, eaves: &mut BTreeSet<CellPos>, wall: impl Fn(CellPos) -> bool) {
        if self.wall_geometry().is_empty() {
            return;
        }
        let mut ends = BTreeMap::<_, BTreeSet<_>>::new();
        for p in &*eaves {
            if let Some(WallPath::Line { from, to }) = self.wall_geometry().get(p).map(|d| d.path) {
                for (tip, end) in [(from, to), (to, from)] {
                    if !eaves.contains(&tip) && wall(tip) {
                        ends.entry(tip).or_default().insert(end);
                    }
                }
            }
        }
        for (tip, runs) in ends {
            if runs.len() != 2 {
                continue;
            }
            let mut sides = runs.into_iter().map(|end| {
                let mut run = crate::edit::line_cells(tip.min(end), tip.max(end));
                if tip > end {
                    run.reverse();
                }
                let stop = run.iter().position(|p| eaves.contains(p))?;
                run.truncate(stop);
                run.iter().all(|&p| wall(p)).then_some(run)
            });
            let (Some(Some(a)), Some(Some(b))) = (sides.next(), sides.next()) else {
                continue;
            };
            let touches = |a: &[CellPos], b: &[CellPos]| {
                let other: BTreeSet<_> = b.iter().copied().collect();
                a.iter().all(|p| {
                    other.contains(p)
                        || neighbors(*p).any(|q| other.contains(&q) || eaves.contains(&q))
                })
            };
            if touches(&a, &b) && touches(&b, &a) {
                eaves.extend(a);
                eaves.extend(b);
            }
        }
    }

    #[must_use]
    pub fn roof_material(&self, pos: CellPos) -> RoofMaterial {
        self.roof_materials.get(&pos).copied().unwrap_or_default()
    }

    pub(crate) fn set_cover(&mut self, p: CellPos, style: RoofMaterial) {
        if style == RoofMaterial::Clay {
            self.roof_materials.remove(&p);
        } else {
            self.roof_materials.insert(p, style);
        }
    }

    pub fn edit_roof(&mut self, floor: usize, p: CellPos, edit: RoofEdit) {
        if floor >= self.floors.len() || !self.grid().contains(p) {
            return;
        }
        let original = self.active_floor();
        self.select_floor(floor);
        if matches!(edit, RoofEdit::RemoveRoof | RoofEdit::Finish(_)) {
            // A passage can connect two interiors without connecting their finishes.
            let natural = self.roof_material(p).natural();
            let mut cells = self.roof_cells().clone();
            let mut stack = vec![p];
            while let Some(q) = stack.pop() {
                if cells.remove(&q) && self.roof_material(q).natural() == natural {
                    if let RoofEdit::Finish(style) = edit {
                        self.set_cover(q, style);
                    } else {
                        self.roof_edits.insert(q, false);
                        if !natural {
                            self.roof_materials.remove(&q);
                        }
                    }
                    stack.extend(neighbors(q));
                }
            }
        } else {
            self.roof_edits.insert(p, edit == RoofEdit::AddCell);
            if edit == RoofEdit::RemoveCell && !self.roof_material(p).natural() {
                self.roof_materials.remove(&p);
            }
        }
        self.select_floor(original);
    }
}
