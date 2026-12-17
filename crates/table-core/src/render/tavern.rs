//! The table's projection of the active floor and its adjacent floors.

use std::borrow::Cow;

use super::{Rgba, View};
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
    lower: Vec<Cow<'a, Scene>>,
    brightness: Vec<u8>,
    upper: Option<Cow<'a, Scene>>,
}

impl<'a> TavernView<'a> {
    #[must_use]
    pub fn new(scene: &'a Scene, floor: usize) -> Self {
        let active = scene.at_floor(floor);
        let mut lower = Vec::new();
        let mut brightness = vec![255; scene.floors().len()];
        let mut factor = 255_u32;
        let mut next = active.adjacent_floor(false);
        while let Some(index) = next {
            let map = scene.at_floor(index);
            next = map.adjacent_floor(false);
            factor = (factor * u32::from(LOWER_FACTOR) + 127) / 255;
            brightness[index] = u8::try_from(factor).unwrap_or_default();
            lower.push(map);
        }
        let upper = active
            .adjacent_floor(true)
            .map(|index| scene.at_floor(index));
        Self {
            active,
            lower,
            brightness,
            upper,
        }
    }

    #[must_use]
    pub fn active(&self) -> &Scene {
        &self.active
    }

    #[must_use]
    pub fn lower(&self) -> Option<&Scene> {
        self.lower.first().map(AsRef::as_ref)
    }

    pub fn lower_levels(&self) -> impl Iterator<Item = &Scene> {
        self.lower.iter().map(AsRef::as_ref)
    }

    #[must_use]
    pub fn source_floor(&self, pos: CellPos) -> usize {
        if self.active_surface(pos) {
            return self.active.active_floor();
        }
        for (i, level) in self.lower.iter().enumerate() {
            if level.active_surface_at(pos, i + 1 < self.lower.len()) || self.roof_on(i, pos) {
                return level.active_floor();
            }
        }
        self.active.active_floor()
    }

    #[must_use]
    pub fn brightness(&self, floor: usize) -> u8 {
        self.brightness.get(floor).copied().unwrap_or(255)
    }

    /// Roof footprint used for slope distances after intentional cutouts in the floor above.
    #[must_use]
    pub fn roof_footprint(&self, floor: usize) -> Cow<'_, std::collections::BTreeSet<CellPos>> {
        let Some(i) = self
            .lower
            .iter()
            .position(|level| level.active_floor() == floor)
        else {
            return Cow::Owned(std::collections::BTreeSet::new());
        };
        let level = &self.lower[i];
        let above = if i == 0 {
            &self.active
        } else {
            &self.lower[i - 1]
        };
        let mut footprint = Cow::Borrowed(level.roof_cells());
        for (&pos, mark) in above.balcony() {
            if mark.opening && footprint.contains(&pos) && !level.explicit_roof(pos) {
                footprint.to_mut().remove(&pos);
            }
        }
        footprint
    }

    fn roof_on(&self, i: usize, pos: CellPos) -> bool {
        let level = &self.lower[i];
        let above = if i == 0 {
            &self.active
        } else {
            &self.lower[i - 1]
        };
        if above.balcony().get(&pos).is_some_and(|mark| mark.opening) {
            return level.explicit_roof(pos);
        }
        level.roof_cells().contains(&pos)
    }

    #[must_use]
    pub fn roof_at(&self, pos: CellPos) -> bool {
        if self.active_surface(pos) {
            return false;
        }
        let source = self.source_floor(pos);
        self.lower
            .iter()
            .position(|level| level.active_floor() == source)
            .is_some_and(|i| self.roof_on(i, pos))
    }
    #[must_use]
    pub fn roof_color_at(&self, pos: CellPos) -> Rgba {
        let floor = self.source_floor(pos);
        match self
            .lower_levels()
            .find(|level| level.active_floor() == floor)
            .map(|level| level.roof_material(pos))
        {
            Some(crate::scene::RoofMaterial::Rock) => [114, 92, 73, 255],
            Some(crate::scene::RoofMaterial::Earth) => [134, 100, 67, 255],
            Some(crate::scene::RoofMaterial::Grass) => [88, 119, 53, 255],
            Some(crate::scene::RoofMaterial::Slate) => [90, 103, 115, 255],
            Some(crate::scene::RoofMaterial::Shingle) => [144, 108, 69, 255],
            _ => roof_color(pos),
        }
    }

    #[must_use]
    pub fn active_surface(&self, pos: CellPos) -> bool {
        self.active.active_surface_at(pos, !self.lower.is_empty())
    }

    /// Spell tints and bursts use the fog of the projected surface.
    #[must_use]
    pub fn shows_spell_cell(&self, floor: usize, pos: CellPos) -> bool {
        if self.active_surface(pos) {
            floor == self.active.active_floor() && self.is_active_revealed(pos)
        } else {
            !self.roof_at(pos) && self.source_floor(pos) == floor && self.lower_revealed(pos)
        }
    }

    /// Hidden tiles and their outlines must stay out of the transparent cutaway.
    #[must_use]
    pub fn draw_active_tile(&self, pos: CellPos) -> bool {
        self.lower.is_empty() || (self.active_surface(pos) && self.is_active_revealed(pos))
    }

    fn visible_overhead(
        &self,
        upper: &Scene,
        pos: CellPos,
        mark: BalconyCell,
        viewer: View,
    ) -> bool {
        mark.deck
            && floor_surface(upper, pos)
            && self.active_surface(pos)
            && (viewer == View::Gm
                || (self.is_active_revealed(pos) && upper.fog().is_revealed(upper.grid(), pos)))
    }

    #[must_use]
    pub fn overhead_at(&self, pos: CellPos) -> Option<BalconyCell> {
        let upper = self.upper.as_ref()?;
        let mark = *upper.balcony().get(&pos)?;
        self.visible_overhead(upper, pos, mark, View::Table)
            .then_some(mark)
    }

    pub fn shown_positions(&self) -> impl Iterator<Item = &FloorPosition> {
        self.active
            .floor_positions()
            .iter()
            .filter(|position| self.is_active_revealed(position.pos))
    }

    /// Exposed railings on the visible lower surface, including their depth tint.
    pub fn lower_rails(
        &self,
        viewer: View,
    ) -> impl Iterator<Item = (CellPos, BalconyCell, u8)> + '_ {
        self.lower_levels().flat_map(move |floor| {
            floor.balcony().iter().filter_map(move |(&pos, mark)| {
                let rail = mark.rails()?;
                (self.source_floor(pos) == floor.active_floor()
                    && !self.roof_at(pos)
                    && (viewer == View::Gm || floor.fog().is_revealed(floor.grid(), pos)))
                .then(|| (pos, rail, self.brightness(floor.active_floor())))
            })
        })
    }

    pub fn shown_balcony(&self) -> impl Iterator<Item = (CellPos, BalconyCell)> {
        self.balcony_for(View::Table)
    }

    pub(crate) fn balcony_for(&self, viewer: View) -> impl Iterator<Item = (CellPos, BalconyCell)> {
        self.active
            .balcony()
            .iter()
            .filter_map(move |(&pos, &mark)| {
                (viewer == View::Gm || self.is_active_revealed(pos)).then_some((pos, mark))
            })
    }

    /// The normal fog overlay clips an object on solid active terrain. Reject
    /// footprints that would otherwise extend into hidden cells over a cutaway.
    #[must_use]
    pub fn show_active_object(&self, object: &MapObject) -> bool {
        if self.lower.is_empty() {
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
        self.lower_levels()
            .find(|level| level.active_floor() == self.source_floor(pos))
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
        self.overhead_for(View::Table)
    }

    pub(crate) fn overhead_for(
        &self,
        viewer: View,
    ) -> impl Iterator<Item = (CellPos, BalconyCell)> + '_ {
        self.upper.iter().flat_map(move |upper| {
            upper.balcony().iter().filter_map(move |(&pos, &mark)| {
                self.visible_overhead(upper, pos, mark, viewer)
                    .then_some((pos, mark))
            })
        })
    }
    /// Adds one visible lower level to the flat player map using its own fog.
    pub fn compose_lower(&self, level: &Scene, active: &mut [Rgba], lower: &[Rgba], fog: Rgba) {
        let cols = self.active.grid().cols();
        for (idx, (target, &source)) in active.iter_mut().zip(lower).enumerate() {
            let Ok(idx) = u32::try_from(idx) else {
                continue;
            };
            let pos = CellPos::new(idx % cols, idx / cols);
            if self.source_floor(pos) == level.active_floor() {
                *target = if !level.fog().is_revealed(level.grid(), pos) {
                    fog
                } else if self.roof_at(pos) {
                    self.roof_color_at(pos)
                } else {
                    dim_lower(source, self.brightness(level.active_floor()))
                };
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
        if self.lower_revealed(pos) {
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
    if mark.opening && editing {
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
            BalconyEdge::Railing | BalconyEdge::IronRailing | BalconyEdge::StoneRailing => {
                let (base, cap, width) = match edge {
                    BalconyEdge::IronRailing => ([52, 59, 64, 255], [147, 154, 151, 255], 0.045),
                    BalconyEdge::StoneRailing => ([106, 101, 96, 255], [205, 196, 174, 255], 0.12),
                    _ => ([118, 73, 44, 255], rail, 0.085),
                };
                stroke(0.0, 1.0, width, base);
                for offset in [-0.44, 0.0, 0.44] {
                    stroke(offset, width * 1.35, width * 1.65, cap);
                }
            }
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

#[must_use]
pub fn roof_color(pos: CellPos) -> Rgba {
    if (pos.x + pos.y).is_multiple_of(2) {
        [179, 90, 48, 255]
    } else {
        [172, 84, 44, 255]
    }
}

#[must_use]
pub fn dim_lower(mut color: Rgba, factor: u8) -> Rgba {
    for channel in &mut color[..3] {
        *channel = u8::try_from(u16::from(*channel) * u16::from(factor) / 255).unwrap_or_default();
    }
    color
}
