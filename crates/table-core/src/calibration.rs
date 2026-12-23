//! Cell size on the table screen, in physical pixels.
//!
//! The GM measures how many pixels a miniature base (one 5 ft cell, 1 inch) takes on the TV.
//! Four-pixel steps allow fine tuning while keeping the center on a whole pixel.

use std::fmt;

pub const STEP_PX: u32 = 4;
const MIN_CELL_PX: u32 = 16;
const MAX_CELL_PX: u32 = 256;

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
    cell_px: u32,
}

impl Default for Calibration {
    /// 64 px per cell, a reasonable start for a 2K screen.
    fn default() -> Self {
        Self { cell_px: 64 }
    }
}

impl Calibration {
    /// Snaps a measured size to the nearest supported four-pixel step.
    ///
    /// # Errors
    /// [`CalibrationError::InvalidMeasurement`] when `measured_px` is not a positive finite number.
    pub fn from_measured_px(measured_px: f32) -> Result<Self, CalibrationError> {
        if !measured_px.is_finite() || measured_px <= 0.0 {
            return Err(CalibrationError::InvalidMeasurement(measured_px));
        }
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let steps = (measured_px / STEP_PX as f32).round() as u32;
        Ok(Self {
            cell_px: steps.clamp(MIN_CELL_PX / STEP_PX, MAX_CELL_PX / STEP_PX) * STEP_PX,
        })
    }

    #[must_use]
    pub const fn cell_px(self) -> u32 {
        self.cell_px
    }

    #[must_use]
    pub fn bigger(self) -> Self {
        Self {
            cell_px: (self.cell_px + STEP_PX).min(MAX_CELL_PX),
        }
    }

    #[must_use]
    pub fn smaller(self) -> Self {
        Self {
            cell_px: (self.cell_px - STEP_PX).max(MIN_CELL_PX),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn snaps_to_nearest_step() {
        // 55" 2K TV: a 1 inch base is about 53 px.
        assert_eq!(Calibration::from_measured_px(53.0).unwrap().cell_px(), 52);
        // 55" 4K TV: about 80 px.
        assert_eq!(Calibration::from_measured_px(80.0).unwrap().cell_px(), 80);
        assert_eq!(Calibration::from_measured_px(57.0).unwrap().cell_px(), 56);
    }

    #[test]
    fn clamps_measurements_to_supported_sizes() {
        assert_eq!(
            Calibration::from_measured_px(1.0).unwrap().cell_px(),
            MIN_CELL_PX
        );
        assert_eq!(
            Calibration::from_measured_px(100_000.0).unwrap().cell_px(),
            MAX_CELL_PX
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
        assert_eq!(min.bigger().cell_px(), MIN_CELL_PX + STEP_PX);
        let max = Calibration::from_measured_px(1e9).unwrap();
        assert_eq!(max.bigger(), max);
        assert_eq!(max.smaller().cell_px(), MAX_CELL_PX - STEP_PX);
    }

    #[test]
    fn default_is_64_px() {
        assert_eq!(Calibration::default().cell_px(), 64);
    }

    proptest! {
        #[test]
        fn cell_is_always_on_a_supported_step(px in 0.01f32..10_000.0) {
            let c = Calibration::from_measured_px(px).unwrap();
            prop_assert_eq!(c.cell_px() % STEP_PX, 0);
            prop_assert!((MIN_CELL_PX..=MAX_CELL_PX).contains(&c.cell_px()));
        }
    }
}
