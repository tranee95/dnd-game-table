//! What colour each cell gets on screen, before textures arrive. Kept in core so it is
//! tested; the app only uploads the pixels.

use crate::light::{LightLevel, LightMap};
use crate::scene::{CellKind, Scene};

pub type Rgba = [u8; 4];

/// Base colours of cell kinds in full light.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub void: Rgba,
    pub floor: Rgba,
    pub wall: Rgba,
    pub door: Rgba,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            void: [8, 7, 10, 255],
            floor: [92, 84, 74, 255],
            wall: [150, 128, 100, 255],
            door: [120, 72, 36, 255],
        }
    }
}

/// How much of the base colour a light level keeps, out of 256.
#[must_use]
pub const fn light_factor(level: LightLevel) -> u16 {
    match level {
        LightLevel::Bright => 256,
        LightLevel::Dim => 140,
        LightLevel::Dark => 36,
    }
}

/// One colour per cell, row by row. Void is never lit: it is outside the map.
#[must_use]
pub fn cell_colors(scene: &Scene, light: &LightMap, palette: &Palette) -> Vec<Rgba> {
    let grid = scene.grid();
    let mut out = Vec::with_capacity(grid.cols() as usize * grid.rows() as usize);
    for y in 0..grid.rows() {
        for x in 0..grid.cols() {
            let pos = crate::grid::CellPos::new(x, y);
            let kind = scene.cell(pos).map_or(CellKind::Void, |c| c.kind);
            let base = match kind {
                CellKind::Void => {
                    out.push(palette.void);
                    continue;
                }
                CellKind::Floor => palette.floor,
                CellKind::Wall => palette.wall,
                CellKind::Door { .. } => palette.door,
            };
            let factor = light_factor(light.get(pos));
            let scale = |c: u8| u8::try_from(u16::from(c) * factor / 256).unwrap_or(u8::MAX);
            out.push([scale(base[0]), scale(base[1]), scale(base[2]), base[3]]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{CellPos, GridSize};
    use crate::light::{LightSource, compute_lightmap};
    use crate::scene::{Cell, ThemeId};

    fn row_scene() -> Scene {
        let mut s = Scene::new("row", GridSize::new(20, 1).unwrap(), ThemeId(0));
        for x in 0..19 {
            s.set_cell(
                CellPos::new(x, 0),
                Cell {
                    kind: CellKind::Floor,
                    theme: ThemeId(0),
                },
            )
            .unwrap();
        }
        s
    }

    #[test]
    fn colours_follow_light_levels() {
        let s = row_scene();
        let light = compute_lightmap(
            &s,
            LightLevel::Dark,
            &[LightSource::torch(CellPos::new(0, 0))],
        );
        let palette = Palette::default();
        let colours = cell_colors(&s, &light, &palette);
        assert_eq!(colours.len(), 20);
        let bright = colours[0];
        let dim = colours[6];
        let dark = colours[15];
        assert_eq!(bright, palette.floor);
        assert!(dim[0] < bright[0] && dark[0] < dim[0]);
        assert!(colours.iter().all(|c| c[3] == 255));
        assert_eq!(colours[19], palette.void, "void is never lit");
    }

    #[test]
    fn factors_are_ordered() {
        assert!(light_factor(LightLevel::Bright) > light_factor(LightLevel::Dim));
        assert!(light_factor(LightLevel::Dim) > light_factor(LightLevel::Dark));
        assert_eq!(light_factor(LightLevel::Bright), 256);
    }
}
