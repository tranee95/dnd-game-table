//! The table's projection of the active floor and its adjacent floors.

use std::borrow::Cow;

use super::Rgba;
use crate::grid::CellPos;
use crate::scene::{BalconyCell, BalconyEdge, CellKind, FloorPosition, MapObject, Scene};

/// Keep the lower hall legible under the much brighter active floor.
pub const LOWER_FACTOR: u8 = 168;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloorProjection {
    Active,
    Overhead,
    Below,
    Hidden,
}

/// Lower terrain can show through the void on a floor with a balcony. From
/// below, the upper floor contributes only the annotations on revealed deck.
#[derive(Debug)]
pub struct TavernView<'a> {
    active: Cow<'a, Scene>,
    lower: Option<Cow<'a, Scene>>,
    upper: Option<Cow<'a, Scene>>,
}

impl<'a> TavernView<'a> {
    #[must_use]
    pub fn new(scene: &'a Scene, floor: usize) -> Self {
        let active = scene.at_floor(floor);
        let lower = active
            .balcony()
            .iter()
            .any(|(&pos, mark)| (mark.deck || mark.opening) && floor_surface(&active, pos))
            .then(|| active.adjacent_floor(false))
            .flatten()
            .map(|index| scene.at_floor(index));
        let upper = active
            .adjacent_floor(true)
            .map(|index| scene.at_floor(index));
        Self {
            active,
            lower,
            upper,
        }
    }

    #[must_use]
    pub fn active(&self) -> &Scene {
        &self.active
    }

    #[must_use]
    pub fn lower(&self) -> Option<&Scene> {
        self.lower.as_deref()
    }

    #[must_use]
    pub fn active_surface(&self, pos: CellPos) -> bool {
        if self.lower.is_none() {
            return true;
        }
        let cell = self.active.cell(pos);
        let opening = cell.is_some_and(|cell| cell.kind == CellKind::Floor)
            && self
                .active
                .balcony()
                .get(&pos)
                .is_some_and(|mark| mark.opening);
        cell.is_some_and(|cell| cell.kind != CellKind::Void) && !opening
    }

    /// Spell tints and bursts use the fog of the projected surface.
    #[must_use]
    pub fn shows_spell_cell(&self, floor: usize, pos: CellPos) -> bool {
        if self.active_surface(pos) {
            floor == self.active.active_floor() && self.is_active_revealed(pos)
        } else {
            self.lower()
                .is_some_and(|scene| scene.active_floor() == floor)
                && self.lower_revealed(pos)
        }
    }

    /// Hidden tiles and their outlines must stay out of the transparent cutaway.
    #[must_use]
    pub fn draw_active_tile(&self, pos: CellPos) -> bool {
        self.lower.is_none() || (self.active_surface(pos) && self.is_active_revealed(pos))
    }

    fn visible_overhead(&self, upper: &Scene, pos: CellPos, mark: BalconyCell) -> bool {
        mark.deck
            && floor_surface(upper, pos)
            && self.active_surface(pos)
            && self.active.fog().is_revealed(self.active.grid(), pos)
            && upper.fog().is_revealed(upper.grid(), pos)
    }

    #[must_use]
    pub fn overhead_at(&self, pos: CellPos) -> Option<BalconyCell> {
        let upper = self.upper.as_ref()?;
        let mark = *upper.balcony().get(&pos)?;
        self.visible_overhead(upper, pos, mark).then_some(mark)
    }

    pub fn shown_positions(&self) -> impl Iterator<Item = &FloorPosition> {
        self.active
            .floor_positions()
            .iter()
            .filter(|position| self.is_active_revealed(position.pos))
    }

    pub fn shown_balcony(&self) -> impl Iterator<Item = (CellPos, BalconyCell)> {
        self.active
            .balcony()
            .iter()
            .filter_map(|(&pos, &mark)| self.is_active_revealed(pos).then_some((pos, mark)))
    }

    /// The normal fog overlay clips an object on solid active terrain. Reject
    /// footprints that would otherwise extend into hidden cells over a cutaway.
    #[must_use]
    pub fn show_active_object(&self, object: &MapObject) -> bool {
        if self.lower.is_none() {
            return true;
        }
        Self::object_cells(object).any(|pos| self.is_active_revealed(pos))
            && Self::object_cells(object)
                .all(|pos| self.active_surface(pos) || self.is_active_revealed(pos))
    }

    /// Lower objects with wholly concealed footprints must not leave a visible outline.
    #[must_use]
    pub fn show_lower_object(&self, object: &MapObject) -> bool {
        Self::object_cells(object).any(|pos| self.lower_revealed(pos))
    }

    #[must_use]
    pub fn lower_revealed(&self, pos: CellPos) -> bool {
        self.lower()
            .is_some_and(|scene| scene.fog().is_revealed(scene.grid(), pos))
    }

    fn object_cells(object: &MapObject) -> impl Iterator<Item = CellPos> + '_ {
        let (width, height) = object.footprint();
        (0..height).flat_map(move |dy| {
            (0..width).map(move |dx| CellPos::new(object.pos.x + dx, object.pos.y + dy))
        })
    }

    fn is_active_revealed(&self, pos: CellPos) -> bool {
        self.active.fog().is_revealed(self.active.grid(), pos)
    }

    pub fn overhead(&self) -> impl Iterator<Item = (CellPos, BalconyCell)> + '_ {
        self.upper.iter().flat_map(|upper| {
            upper.balcony().iter().filter_map(|(&pos, &mark)| {
                self.visible_overhead(upper, pos, mark)
                    .then_some((pos, mark))
            })
        })
    }

    /// Composes flat map pixels for the no-pack renderer.
    pub fn compose(&self, active: &mut [Rgba], lower: &[Rgba]) {
        let cols = self.active.grid().cols();
        for (y, row) in active.chunks_mut(cols as usize).enumerate() {
            for (x, color) in row.iter_mut().enumerate() {
                let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
                    continue;
                };
                if !self.active_surface(CellPos::new(x, y)) {
                    *color = lower[(y * cols + x) as usize];
                    for channel in &mut color[..3] {
                        *channel = ((u16::from(*channel) * u16::from(LOWER_FACTOR)) / 255)
                            .try_into()
                            .unwrap_or_default();
                    }
                }
            }
        }
    }

    #[must_use]
    pub fn cell(&self, pos: CellPos) -> FloorProjection {
        if !self.active.grid().contains(pos) {
            return FloorProjection::Hidden;
        }
        if self.active_surface(pos) {
            if !self.active.fog().is_revealed(self.active.grid(), pos) {
                return FloorProjection::Hidden;
            }
            if self.overhead_at(pos).is_some() {
                return FloorProjection::Overhead;
            }
            return FloorProjection::Active;
        }
        if self
            .lower()
            .is_some_and(|lower| lower.fog().is_revealed(lower.grid(), pos))
        {
            FloorProjection::Below
        } else {
            FloorProjection::Hidden
        }
    }
}

/// A balcony mark in cell units, relative to the center with positive y down.
#[derive(Debug, Clone, Copy)]
pub struct BalconyStroke {
    pub center: [f32; 2],
    pub size: [f32; 2],
    pub color: Rgba,
}

#[must_use]
pub fn balcony_strokes(mark: BalconyCell, overhead: bool, editing: bool) -> Vec<BalconyStroke> {
    let mut strokes = Vec::new();
    if mark.deck && !mark.opening && (overhead || editing) {
        strokes.push(BalconyStroke {
            center: [0.0; 2],
            size: [0.9; 2],
            color: [196, 135, 71, if overhead { 61 } else { 102 }],
        });
    }
    if mark.opening {
        for y in [-0.28, 0.28] {
            strokes.push(BalconyStroke {
                center: [0.0, y],
                size: [0.6, 0.045],
                color: [145, 217, 230, 255],
            });
        }
        for x in [-0.28, 0.28] {
            strokes.push(BalconyStroke {
                center: [x, 0.0],
                size: [0.045, 0.6],
                color: [145, 217, 230, 255],
            });
        }
    }
    let rail = [232, 171, 94, 255];
    for (edge, [nx, ny]) in
        mark.edges
            .into_iter()
            .zip([[0.0_f32, -1.0], [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]])
    {
        let Some(edge) = edge else { continue };
        let mut stroke = |offset: f32, length, thickness, color| {
            strokes.push(BalconyStroke {
                center: [nx * 0.45 - ny * offset, ny * 0.45 + nx * offset],
                size: [
                    ny.abs() * length + nx.abs() * thickness,
                    nx.abs() * length + ny.abs() * thickness,
                ],
                color,
            });
        };
        match edge {
            BalconyEdge::Railing => stroke(0.0, 0.9, 0.08, rail),
            BalconyEdge::Open => {
                for offset in [-0.3, 0.0, 0.3] {
                    stroke(offset, 0.16, 0.035, rail);
                }
            }
            BalconyEdge::Opening => {
                for offset in [-0.38, 0.38] {
                    stroke(offset, 0.12, 0.1, [145, 217, 230, 255]);
                }
            }
        }
    }
    strokes
}

fn floor_surface(scene: &Scene, pos: CellPos) -> bool {
    scene
        .cell(pos)
        .is_some_and(|cell| cell.kind == CellKind::Floor)
}
