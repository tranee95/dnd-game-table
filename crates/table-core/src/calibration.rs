//! Cell size on the table screen, in physical pixels.
//!
//! The GM measures how many pixels a miniature base (one 5 ft cell, 1 inch) takes on the TV.
//! The size is snapped to a whole multiple of the tile size, so pixel-art tiles are scaled
//! by an integer factor and cells stay crisp.

use std::fmt;

/// Side of one source tile in the pixel-art packs, in texels.
pub const TILE_PX: u32 = 16;

/// Largest supported integer scale of a tile.
pub const MAX_SCALE: u32 = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CalibrationError {
    /// The measured size was zero, negative or not a number.
    InvalidMeasurement(f32),
}

impl fmt::Display for CalibrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMeasurement(v) => write!(f, "measured cell size {v} is not valid"),
        }
    }
}

impl std::error::Error for CalibrationError {}

/// How many physical pixels one cell takes on the table screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Calibration {
    scale: u32,
}

impl Default for Calibration {
    /// 64 px per cell, a reasonable start for a 2K screen.
    fn default() -> Self {
        Self { scale: 4 }
    }
}

impl Calibration {
    /// Snaps a measured cell size (physical pixels) to the nearest whole tile scale,
    /// clamped to `1..=MAX_SCALE`.
    ///
    /// # Errors
    /// [`CalibrationError::InvalidMeasurement`] when `measured_px` is not a positive finite number.
    pub fn from_measured_px(measured_px: f32) -> Result<Self, CalibrationError> {
        if !measured_px.is_finite() || measured_px <= 0.0 {
            return Err(CalibrationError::InvalidMeasurement(measured_px));
        }
        #[allow(clippy::cast_precision_loss)]
        let ratio = (measured_px / TILE_PX as f32).round();
        #[allow(clippy::cast_precision_loss)]
        let clamped = ratio.clamp(1.0, MAX_SCALE as f32);
        // Clamped to 1..=MAX_SCALE, so the cast is exact.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let scale = clamped as u32;
        Ok(Self { scale })
    }

    /// Integer factor by which a tile is scaled.
    #[must_use]
    pub const fn scale(self) -> u32 {
        self.scale
    }

    /// Side of a cell in physical pixels, always a multiple of [`TILE_PX`].
    #[must_use]
    pub const fn cell_px(self) -> u32 {
        self.scale * TILE_PX
    }

    /// One step bigger, up to [`MAX_SCALE`].
    #[must_use]
    pub fn bigger(self) -> Self {
        Self {
            scale: (self.scale + 1).min(MAX_SCALE),
        }
    }

    /// One step smaller, down to scale 1.
    #[must_use]
    pub fn smaller(self) -> Self {
        Self {
            scale: self.scale.saturating_sub(1).max(1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn snaps_to_nearest_tile_multiple() {
        // 55" 2K TV: a 1 inch base is about 53 px.
        assert_eq!(Calibration::from_measured_px(53.0).unwrap().cell_px(), 48);
        // 55" 4K TV: about 80 px.
        assert_eq!(Calibration::from_measured_px(80.0).unwrap().cell_px(), 80);
        assert_eq!(Calibration::from_measured_px(57.0).unwrap().cell_px(), 64);
    }

    #[test]
    fn never_goes_below_one_tile_or_above_max() {
        assert_eq!(Calibration::from_measured_px(1.0).unwrap().scale(), 1);
        assert_eq!(
            Calibration::from_measured_px(100_000.0).unwrap().scale(),
            MAX_SCALE
        );
    }

    #[test]
    fn rejects_invalid_measurement() {
        for bad in [0.0, -5.0, f32::NAN, f32::INFINITY] {
            assert!(Calibration::from_measured_px(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn steps_stay_in_range() {
        let min = Calibration::from_measured_px(1.0).unwrap();
        assert_eq!(min.smaller(), min);
        assert_eq!(min.bigger().cell_px(), 2 * TILE_PX);
        let max = Calibration::from_measured_px(1e9).unwrap();
        assert_eq!(max.bigger(), max);
        assert_eq!(max.smaller().scale(), MAX_SCALE - 1);
    }

    #[test]
    fn default_is_64_px() {
        assert_eq!(Calibration::default().cell_px(), 64);
    }

    proptest! {
        #[test]
        fn cell_is_always_crisp_multiple(px in 0.01f32..10_000.0) {
            let c = Calibration::from_measured_px(px).unwrap();
            prop_assert_eq!(c.cell_px() % TILE_PX, 0);
            prop_assert!((1..=MAX_SCALE).contains(&c.scale()));
        }
    }
}
