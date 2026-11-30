//! The square grid of a scene. One cell is 5 feet, as in D&D 5e.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Largest side of a scene, in cells. Keeps memory and lighting work bounded on weak PCs.
pub const MAX_SIDE: u32 = 1000;

/// A cell on the grid, counted from the top-left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CellPos {
    pub x: u32,
    pub y: u32,
}

impl CellPos {
    #[must_use]
    pub const fn new(x: u32, y: u32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridError {
    /// A side was zero.
    Empty,
    /// A side was bigger than [`MAX_SIDE`].
    TooLarge { side: u32 },
}

impl fmt::Display for GridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "grid must have at least one cell"),
            Self::TooLarge { side } => {
                write!(f, "grid side {side} is larger than the limit {MAX_SIDE}")
            }
        }
    }
}

impl std::error::Error for GridError {}

/// Size of a scene grid in cells. Files with a zero or oversized side are rejected on load.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawGridSize")]
pub struct GridSize {
    cols: u32,
    rows: u32,
}

impl GridSize {
    /// Creates a grid of `cols` x `rows` cells.
    ///
    /// # Errors
    /// [`GridError::Empty`] if a side is zero, [`GridError::TooLarge`] if a side exceeds [`MAX_SIDE`].
    pub fn new(cols: u32, rows: u32) -> Result<Self, GridError> {
        if cols == 0 || rows == 0 {
            return Err(GridError::Empty);
        }
        let side = cols.max(rows);
        if side > MAX_SIDE {
            return Err(GridError::TooLarge { side });
        }
        Ok(Self { cols, rows })
    }

    #[must_use]
    pub const fn cols(self) -> u32 {
        self.cols
    }

    #[must_use]
    pub const fn rows(self) -> u32 {
        self.rows
    }

    #[must_use]
    pub fn contains(self, cell: CellPos) -> bool {
        cell.x < self.cols && cell.y < self.rows
    }

    /// The nearest cell inside the grid to a coordinate that may lie beyond it.
    #[must_use]
    pub fn clamp_cell(self, (x, y): (i64, i64)) -> CellPos {
        let axis =
            |pos: i64, side| u32::try_from(pos.clamp(0, i64::from(side) - 1)).unwrap_or_default();
        CellPos::new(axis(x, self.cols), axis(y, self.rows))
    }

    #[must_use]
    pub fn cell_count(self) -> u64 {
        u64::from(self.cols) * u64::from(self.rows)
    }
}

#[derive(Deserialize)]
struct RawGridSize {
    cols: u32,
    rows: u32,
}

impl TryFrom<RawGridSize> for GridSize {
    type Error = GridError;

    fn try_from(raw: RawGridSize) -> Result<Self, GridError> {
        Self::new(raw.cols, raw.rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn creates_grid_with_given_size() {
        let grid = GridSize::new(30, 20).unwrap();
        assert_eq!((grid.cols(), grid.rows()), (30, 20));
        assert_eq!(grid.cell_count(), 600);
    }

    #[test]
    fn rejects_empty_grid() {
        assert_eq!(GridSize::new(0, 10), Err(GridError::Empty));
        assert_eq!(GridSize::new(10, 0), Err(GridError::Empty));
    }

    #[test]
    fn rejects_grid_over_limit() {
        assert_eq!(
            GridSize::new(MAX_SIDE + 1, 10),
            Err(GridError::TooLarge { side: MAX_SIDE + 1 })
        );
        assert!(GridSize::new(MAX_SIDE, MAX_SIDE).is_ok());
    }

    #[test]
    fn contains_only_cells_inside() {
        let grid = GridSize::new(3, 2).unwrap();
        assert!(grid.contains(CellPos::new(0, 0)));
        assert!(grid.contains(CellPos::new(2, 1)));
        assert!(!grid.contains(CellPos::new(3, 0)));
        assert!(!grid.contains(CellPos::new(0, 2)));
    }

    #[test]
    fn grid_round_trips_through_ron() {
        let grid = GridSize::new(12, 7).unwrap();
        let text = ron::to_string(&grid).unwrap();
        assert_eq!(ron::from_str::<GridSize>(&text).unwrap(), grid);
    }

    #[test]
    fn invalid_grid_in_file_is_rejected() {
        assert!(ron::from_str::<GridSize>("(cols: 0, rows: 5)").is_err());
        assert!(ron::from_str::<GridSize>("(cols: 5, rows: 100000)").is_err());
    }

    proptest! {
        #[test]
        fn contains_matches_bounds(cols in 1..=MAX_SIDE, rows in 1..=MAX_SIDE, x: u32, y: u32) {
            let grid = GridSize::new(cols, rows).unwrap();
            prop_assert_eq!(grid.contains(CellPos::new(x, y)), x < cols && y < rows);
        }
    }
}
