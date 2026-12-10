//! Fog of war. The GM hides the map and reveals it by hand: with a round brush, or by
//! areas prepared in advance (a room, a corridor) that open with one action. Players never
//! see hidden cells on the table; the GM sees them dimmed.
//!
//! Cells added while the scene grows during play start hidden, so new rooms the GM draws
//! stay secret until revealed.

use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::grid::{CellPos, GridSize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FogAreaId(pub u32);

/// A named set of cells revealed or hidden together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FogArea {
    pub id: FogAreaId,
    pub name: String,
    /// Sorted, without repeats.
    pub cells: Vec<CellPos>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FogError {
    EmptyArea,
    OutOfBounds(CellPos),
}

impl fmt::Display for FogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyArea => write!(f, "a fog area needs at least one cell"),
            Self::OutOfBounds(p) => write!(f, "cell {}, {} is outside the scene", p.x, p.y),
        }
    }
}

impl std::error::Error for FogError {}

/// Which cells are revealed. Saved as runs of revealed cells, so a big scene stays small on disk.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "MaskFile", into = "MaskFile")]
struct RevealMask {
    /// Row by row; empty means every cell is hidden.
    bits: Vec<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct MaskFile {
    len: u32,
    /// (first index, count) of each run of revealed cells.
    runs: Vec<(u32, u32)>,
}

impl From<RevealMask> for MaskFile {
    fn from(mask: RevealMask) -> Self {
        let mut runs = Vec::new();
        let mut start = None;
        for (i, &bit) in mask.bits.iter().chain([&false]).enumerate() {
            // Masks hold at most MAX_SIDE^2 cells, far below u32::MAX.
            let i = u32::try_from(i).unwrap_or(u32::MAX);
            match (bit, start) {
                (true, None) => start = Some(i),
                (false, Some(s)) => {
                    runs.push((s, i - s));
                    start = None;
                }
                _ => {}
            }
        }
        Self {
            len: u32::try_from(mask.bits.len()).unwrap_or(u32::MAX),
            runs,
        }
    }
}

impl TryFrom<MaskFile> for RevealMask {
    type Error = String;

    fn try_from(file: MaskFile) -> Result<Self, String> {
        let max = crate::grid::MAX_SIDE * crate::grid::MAX_SIDE;
        if file.len > max {
            return Err(format!("fog has {} cells, more than {max}", file.len));
        }
        let mut bits = vec![false; file.len as usize];
        let mut next_free = 0u32;
        for (start, count) in file.runs {
            let end = start
                .checked_add(count)
                .filter(|&end| end <= file.len && count > 0 && start >= next_free)
                .ok_or("fog runs overlap or go past the end")?;
            bits[start as usize..end as usize].fill(true);
            next_free = end;
        }
        Ok(Self { bits })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Fog {
    revealed: RevealMask,
    areas: Vec<FogArea>,
    next_area: u32,
}

/// Undo reuses unchanged fog, records flipped indices for sparse edits, and
/// keeps the old snapshot when it is smaller than the index list.
#[derive(Debug)]
pub(crate) enum FogUndo {
    Snapshot,
    Unchanged,
    Flipped(Vec<usize>),
}

impl FogUndo {
    pub(crate) fn between(before: &mut Arc<Fog>, after: &Arc<Fog>) -> Self {
        if Arc::ptr_eq(before, after) {
            *before = Default::default();
            return Self::Unchanged;
        }
        let old = &before.revealed.bits;
        let new = &after.revealed.bits;
        if old.len() != new.len() || old.is_empty() {
            return Self::Snapshot;
        }
        let count = old.iter().zip(new).filter(|(a, b)| a != b).count();
        if count * size_of::<usize>() >= old.len() {
            return Self::Snapshot;
        }
        let mut flipped = Vec::with_capacity(count);
        flipped.extend(
            old.iter()
                .zip(new)
                .enumerate()
                .filter_map(|(i, (a, b))| (a != b).then_some(i)),
        );
        *before = Arc::new(Fog {
            areas: before.areas.clone(),
            next_area: before.next_area,
            revealed: RevealMask::default(),
        });
        Self::Flipped(flipped)
    }

    pub(crate) fn restore(self, before: &mut Arc<Fog>, current: &mut Arc<Fog>) {
        match self {
            Self::Snapshot => {}
            Self::Unchanged => *before = std::mem::take(current),
            Self::Flipped(indices) => {
                let mut mask = std::mem::take(&mut Arc::make_mut(current).revealed);
                for i in indices {
                    mask.bits[i] = !mask.bits[i];
                }
                Arc::make_mut(before).revealed = mask;
            }
        }
    }
}

impl Fog {
    #[must_use]
    pub fn is_revealed(&self, grid: GridSize, pos: CellPos) -> bool {
        index(grid, pos)
            .and_then(|i| self.revealed.bits.get(i).copied())
            .unwrap_or(false)
    }

    /// The mask sized for `grid`, allocated on first use.
    fn bits_mut(&mut self, grid: GridSize) -> &mut Vec<bool> {
        let len = cell_count(grid);
        if self.revealed.bits.len() != len {
            self.revealed.bits.resize(len, false);
        }
        &mut self.revealed.bits
    }

    /// Reveals or hides one cell. Cells outside the grid are ignored.
    pub fn set_revealed(&mut self, grid: GridSize, pos: CellPos, reveal: bool) {
        if let Some(i) = index(grid, pos) {
            self.bits_mut(grid)[i] = reveal;
        }
    }

    /// Reveals or hides every cell whose center is within `radius` cells of `center`'s center.
    /// Returns how many cells changed.
    pub fn brush(&mut self, grid: GridSize, center: CellPos, radius: u32, reveal: bool) -> usize {
        let r2 = u64::from(radius) * u64::from(radius);
        let bits = self.bits_mut(grid);
        let mut changed = 0;
        let ys =
            center.y.saturating_sub(radius)..=center.y.saturating_add(radius).min(grid.rows() - 1);
        for y in ys {
            let xs = center.x.saturating_sub(radius)
                ..=center.x.saturating_add(radius).min(grid.cols() - 1);
            for x in xs {
                let d2 =
                    u64::from(x.abs_diff(center.x)).pow(2) + u64::from(y.abs_diff(center.y)).pow(2);
                if d2 > r2 {
                    continue;
                }
                if let Some(i) = index(grid, CellPos::new(x, y))
                    && bits[i] != reveal
                {
                    bits[i] = reveal;
                    changed += 1;
                }
            }
        }
        changed
    }

    pub fn set_all(&mut self, grid: GridSize, reveal: bool) {
        self.bits_mut(grid).fill(reveal);
    }

    /// # Errors
    /// [`FogError::EmptyArea`] or [`FogError::OutOfBounds`].
    pub fn add_area(
        &mut self,
        grid: GridSize,
        name: impl Into<String>,
        cells: impl IntoIterator<Item = CellPos>,
    ) -> Result<FogAreaId, FogError> {
        let mut cells: Vec<CellPos> = cells.into_iter().collect();
        if let Some(&outside) = cells.iter().find(|&&c| !grid.contains(c)) {
            return Err(FogError::OutOfBounds(outside));
        }
        cells.sort_unstable_by_key(|c| (c.y, c.x));
        cells.dedup();
        if cells.is_empty() {
            return Err(FogError::EmptyArea);
        }
        let id = FogAreaId(self.next_area);
        self.next_area += 1;
        self.areas.push(FogArea {
            id,
            name: name.into(),
            cells,
        });
        Ok(id)
    }

    pub fn remove_area(&mut self, id: FogAreaId) -> bool {
        let before = self.areas.len();
        self.areas.retain(|a| a.id != id);
        self.areas.len() != before
    }

    /// Reveals or hides a whole area. Returns false if there is no such area.
    pub fn set_area(&mut self, grid: GridSize, id: FogAreaId, reveal: bool) -> bool {
        let Some(cells) = self
            .areas
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.cells.clone())
        else {
            return false;
        };
        for cell in cells {
            self.set_revealed(grid, cell, reveal);
        }
        true
    }

    /// Whether every cell of the area is revealed; `None` if there is no such area.
    #[must_use]
    pub fn area_revealed(&self, grid: GridSize, id: FogAreaId) -> Option<bool> {
        let area = self.areas.iter().find(|a| a.id == id)?;
        Some(area.cells.iter().all(|&c| self.is_revealed(grid, c)))
    }

    /// The first area containing the cell, for a click on the map.
    #[must_use]
    pub fn area_at(&self, pos: CellPos) -> Option<FogAreaId> {
        self.areas
            .iter()
            .find(|a| {
                a.cells
                    .binary_search_by_key(&(pos.y, pos.x), |c| (c.y, c.x))
                    .is_ok()
            })
            .map(|a| a.id)
    }

    #[must_use]
    pub fn areas(&self) -> &[FogArea] {
        &self.areas
    }

    /// Moves the fog to a bigger grid. Old cells keep their state, new cells are hidden.
    pub(crate) fn regrow(&mut self, old: GridSize, new: GridSize, shift_x: u32, shift_y: u32) {
        if !self.revealed.bits.is_empty() {
            let mut bits = vec![false; cell_count(new)];
            let new_cols = new.cols() as usize;
            for (row, line) in self.revealed.bits.chunks(old.cols() as usize).enumerate() {
                let start = (row + shift_y as usize) * new_cols + shift_x as usize;
                bits[start..start + line.len()].copy_from_slice(line);
            }
            self.revealed.bits = bits;
        }
        for area in &mut self.areas {
            for c in &mut area.cells {
                *c = CellPos::new(c.x + shift_x, c.y + shift_y);
            }
        }
    }

    /// Checks fog that came from a file.
    pub(crate) fn validate(&self, grid: GridSize) -> Result<(), String> {
        let len = self.revealed.bits.len();
        if len != 0 && len != cell_count(grid) {
            return Err("fog size does not match the grid".into());
        }
        for area in &self.areas {
            if area.cells.is_empty() || !area.cells.iter().all(|&c| grid.contains(c)) {
                return Err(format!(
                    "fog area «{}» is empty or outside the scene",
                    area.name
                ));
            }
            if area.id.0 >= self.next_area {
                return Err("next fog area id is not above the used ids".into());
            }
            if !area
                .cells
                .windows(2)
                .all(|w| (w[0].y, w[0].x) < (w[1].y, w[1].x))
            {
                return Err(format!("fog area «{}» cells are not sorted", area.name));
            }
        }
        let mut ids: Vec<u32> = self.areas.iter().map(|a| a.id.0).collect();
        ids.sort_unstable();
        if ids.windows(2).any(|w| w[0] == w[1]) {
            return Err("two fog areas share an id".into());
        }
        Ok(())
    }
}

fn cell_count(grid: GridSize) -> usize {
    grid.cols() as usize * grid.rows() as usize
}

fn index(grid: GridSize, pos: CellPos) -> Option<usize> {
    grid.contains(pos)
        .then(|| pos.y as usize * grid.cols() as usize + pos.x as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn g(cols: u32, rows: u32) -> GridSize {
        GridSize::new(cols, rows).unwrap()
    }

    fn p(x: u32, y: u32) -> CellPos {
        CellPos::new(x, y)
    }

    fn revealed_count(fog: &Fog, grid: GridSize) -> usize {
        (0..grid.rows())
            .flat_map(|y| (0..grid.cols()).map(move |x| p(x, y)))
            .filter(|&c| fog.is_revealed(grid, c))
            .count()
    }

    #[test]
    fn everything_starts_hidden() {
        let grid = g(5, 5);
        let fog = Fog::default();
        assert_eq!(revealed_count(&fog, grid), 0);
        assert!(!fog.is_revealed(grid, p(9, 9)));
    }

    #[test]
    fn single_cells_and_everything() {
        let grid = g(4, 3);
        let mut fog = Fog::default();
        fog.set_revealed(grid, p(1, 2), true);
        assert!(fog.is_revealed(grid, p(1, 2)));
        assert_eq!(revealed_count(&fog, grid), 1);
        fog.set_revealed(grid, p(7, 7), true);
        fog.set_all(grid, true);
        assert_eq!(revealed_count(&fog, grid), 12);
        fog.set_all(grid, false);
        assert_eq!(revealed_count(&fog, grid), 0);
    }

    #[test]
    fn brush_is_round() {
        let grid = g(11, 11);
        let mut fog = Fog::default();
        let changed = fog.brush(grid, p(5, 5), 2, true);
        // Radius 2: the 5x5 square without its 4 corners and with the 4 tips: 13 cells.
        assert_eq!(changed, 13);
        assert!(fog.is_revealed(grid, p(5, 3)));
        assert!(fog.is_revealed(grid, p(6, 6)));
        assert!(!fog.is_revealed(grid, p(7, 7)));
        assert_eq!(fog.brush(grid, p(5, 5), 2, true), 0, "nothing new");
        assert_eq!(fog.brush(grid, p(5, 5), 0, false), 1);
        assert!(!fog.is_revealed(grid, p(5, 5)));
    }

    #[test]
    fn brush_at_the_edge_stays_inside() {
        let grid = g(3, 3);
        let mut fog = Fog::default();
        assert_eq!(fog.brush(grid, p(0, 0), 1, true), 3);
    }

    #[test]
    fn areas_open_with_one_action() {
        let grid = g(6, 6);
        let mut fog = Fog::default();
        let hall = fog
            .add_area(grid, "Зал", [p(0, 0), p(1, 0), p(1, 0), p(0, 1)])
            .unwrap();
        assert_eq!(fog.areas()[0].cells, vec![p(0, 0), p(1, 0), p(0, 1)]);
        assert_eq!(fog.area_revealed(grid, hall), Some(false));
        assert!(fog.set_area(grid, hall, true));
        assert_eq!(fog.area_revealed(grid, hall), Some(true));
        assert_eq!(revealed_count(&fog, grid), 3);
        assert_eq!(fog.area_at(p(1, 0)), Some(hall));
        assert_eq!(fog.area_at(p(5, 5)), None);
        assert!(fog.set_area(grid, hall, false));
        assert_eq!(revealed_count(&fog, grid), 0);
        assert!(fog.remove_area(hall));
        assert!(!fog.remove_area(hall));
        assert!(!fog.set_area(grid, hall, true));
        assert_eq!(fog.area_revealed(grid, hall), None);
    }

    #[test]
    fn bad_areas_are_refused() {
        let grid = g(3, 3);
        let mut fog = Fog::default();
        assert_eq!(fog.add_area(grid, "x", []), Err(FogError::EmptyArea));
        assert_eq!(
            fog.add_area(grid, "x", [p(0, 0), p(3, 0)]),
            Err(FogError::OutOfBounds(p(3, 0)))
        );
        assert_eq!(fog.areas(), &[]);
    }

    #[test]
    fn growth_keeps_state_and_hides_new_cells() {
        let old = g(3, 2);
        let mut fog = Fog::default();
        fog.set_all(old, true);
        let area = fog.add_area(old, "x", [p(2, 1)]).unwrap();
        let new = g(5, 4);
        fog.regrow(old, new, 2, 1);
        assert_eq!(revealed_count(&fog, new), 6);
        assert!(fog.is_revealed(new, p(2, 1)));
        assert!(fog.is_revealed(new, p(4, 2)));
        assert!(!fog.is_revealed(new, p(0, 0)));
        assert_eq!(fog.areas()[0].cells, vec![p(4, 2)]);
        assert_eq!(fog.area_at(p(4, 2)), Some(area));
        assert_eq!(fog.validate(new), Ok(()));
    }

    #[test]
    fn saved_as_runs_and_loaded_back() {
        let grid = g(10, 10);
        let mut fog = Fog::default();
        fog.brush(grid, p(4, 4), 2, true);
        fog.add_area(grid, "Коридор", [p(9, 9)]).unwrap();
        let text = ron::to_string(&fog).unwrap();
        assert!(text.len() < 300, "{text}");
        let back: Fog = ron::from_str(&text).unwrap();
        assert_eq!(back, fog);
        assert_eq!(back.validate(grid), Ok(()));
    }

    #[test]
    fn broken_fog_is_refused() {
        assert!(
            ron::from_str::<Fog>("(revealed: (len: 4, runs: [(3, 5)]), areas: [], next_area: 0)")
                .is_err(),
            "run past the end"
        );
        assert!(
            ron::from_str::<Fog>(
                "(revealed: (len: 4, runs: [(0, 2), (1, 2)]), areas: [], next_area: 0)"
            )
            .is_err(),
            "overlapping runs"
        );
        let wrong_size: Fog =
            ron::from_str("(revealed: (len: 5, runs: []), areas: [], next_area: 0)").unwrap();
        assert!(wrong_size.validate(g(2, 2)).is_err());

        let grid = g(3, 3);
        let mut fog = Fog::default();
        fog.add_area(grid, "x", [p(2, 2)]).unwrap();
        assert!(fog.validate(g(2, 2)).is_err(), "area cell outside");
        fog.next_area = 0;
        assert!(
            fog.validate(grid).is_err(),
            "next id must be above used ids"
        );
    }

    proptest! {
        #[test]
        fn mask_round_trips(bits in proptest::collection::vec(any::<bool>(), 0..300)) {
            let mask = RevealMask { bits };
            let back = RevealMask::try_from(MaskFile::from(mask.clone())).unwrap();
            let all_hidden = mask.bits.iter().all(|b| !b);
            if all_hidden {
                prop_assert!(back.bits.iter().all(|b| !b));
            } else {
                prop_assert_eq!(back, mask);
            }
        }
    }
}
