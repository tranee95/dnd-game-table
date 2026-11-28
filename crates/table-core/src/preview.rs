//! The small picture of a scene on its registry tile: each cell drawn with a shrunk copy of
//! its texture, or a plain colour when there is no texture pack.

use crate::grid::{CellPos, GridSize};
use crate::render::Rgba;
use crate::scene::{Cell, Scene};

/// Side in pixels of a texture's shrunk copy, and the most a cell takes in a preview.
pub const MINI: u32 = 8;
/// The longest side of a preview in pixels: a big scene gets smaller cells.
pub const PREVIEW_MAX: u32 = 384;

/// An RGBA picture, rows top to bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Shrinks the `side`×`side` square at (`x0`, `y0`) of an RGBA picture to [`MINI`]×[`MINI`]
/// pixels, each the average of the pixels it covers. Parts outside the picture are skipped.
#[must_use]
pub fn shrink(pixels: &[u8], width: u32, height: u32, x0: u32, y0: u32, side: u32) -> Vec<Rgba> {
    let side = side.max(1);
    let mut out = Vec::with_capacity((MINI * MINI) as usize);
    for my in 0..MINI {
        for mx in 0..MINI {
            // The source pixels this mini pixel covers: at least one.
            let (sx0, sx1) = (
                x0 + mx * side / MINI,
                x0 + ((mx + 1) * side / MINI).max(mx * side / MINI + 1),
            );
            let (sy0, sy1) = (
                y0 + my * side / MINI,
                y0 + ((my + 1) * side / MINI).max(my * side / MINI + 1),
            );
            let mut sum = [0u32; 4];
            let mut n = 0u32;
            for y in sy0..sy1.min(height) {
                for x in sx0..sx1.min(width) {
                    let i = ((y * width + x) * 4) as usize;
                    if let Some(px) = pixels.get(i..i + 4) {
                        for (s, p) in sum.iter_mut().zip(px) {
                            *s += u32::from(*p);
                        }
                        n += 1;
                    }
                }
            }
            if n == 0 {
                // Past the picture's edge: repeat the last pixel found, or stay clear.
                out.push(out.last().copied().unwrap_or([0, 0, 0, 0]));
            } else {
                out.push(sum.map(|s| u8::try_from(s / n).unwrap_or(u8::MAX)));
            }
        }
    }
    out
}

/// Pixels per cell in a scene's preview: [`MINI`], or fewer so the picture fits
/// [`PREVIEW_MAX`]; at least one.
#[must_use]
pub fn preview_cell_px(grid: GridSize) -> u32 {
    (PREVIEW_MAX / grid.cols().max(grid.rows()).max(1)).clamp(1, MINI)
}

/// The preview of a scene. `mini` gives the shrunk texture a cell shows where it lies;
/// `flat` holds one colour per cell, row by row, for cells it does not know.
#[must_use]
pub fn preview<'a>(
    scene: &Scene,
    flat: &[Rgba],
    mini: impl Fn(CellPos, Cell) -> Option<&'a [Rgba]>,
) -> Picture {
    let grid = scene.grid();
    let px = preview_cell_px(grid);
    let (width, height) = (grid.cols() * px, grid.rows() * px);
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    for cy in 0..grid.rows() {
        for cx in 0..grid.cols() {
            let pos = CellPos::new(cx, cy);
            let Some(cell) = scene.cell(pos) else {
                continue;
            };
            let index = (cy * grid.cols() + cx) as usize;
            let plain = flat.get(index).copied().unwrap_or([0, 0, 0, 255]);
            let texture = mini(pos, cell).filter(|m| m.len() >= (MINI * MINI) as usize);
            for y in 0..px {
                for x in 0..px {
                    // A cell smaller than MINI takes every few pixels of the texture.
                    let color = texture.map_or(plain, |m| {
                        m[(y * MINI / px * MINI + x * MINI / px) as usize]
                    });
                    let i = (((cy * px + y) * width + cx * px + x) * 4) as usize;
                    pixels[i..i + 4].copy_from_slice(&color);
                }
            }
        }
    }
    Picture {
        width,
        height,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{CellKind, ThemeId};

    const RED: Rgba = [200, 0, 0, 255];
    const BLUE: Rgba = [0, 0, 200, 255];

    /// A 16×16 picture: the left half red, the right half blue.
    fn halves() -> Vec<u8> {
        (0..16 * 16)
            .flat_map(|i| if i % 16 < 8 { RED } else { BLUE })
            .collect()
    }

    #[test]
    fn shrinking_averages_the_pixels_each_one_covers() {
        let mini = shrink(&halves(), 16, 16, 0, 0, 16);
        assert_eq!(mini.len(), (MINI * MINI) as usize);
        assert_eq!(mini[0], RED);
        assert_eq!(mini[MINI as usize - 1], BLUE);
        // Two pixels per mini pixel across the middle line: still one colour each side.
        let middle = shrink(&halves(), 16, 16, 4, 0, 8);
        assert_eq!(middle[0], RED);
        assert_eq!(middle[MINI as usize - 1], BLUE);
        // A square past the edge keeps what it has.
        let edge = shrink(&halves(), 16, 16, 12, 12, 8);
        assert_eq!(edge[0], BLUE);
    }

    #[test]
    fn big_scenes_get_fewer_pixels_per_cell() {
        assert_eq!(preview_cell_px(GridSize::new(30, 20).unwrap()), MINI);
        let big = GridSize::new(200, 100).unwrap();
        assert!(preview_cell_px(big) * 200 <= PREVIEW_MAX);
        assert_eq!(preview_cell_px(GridSize::new(512, 512).unwrap()), 1);
    }

    #[test]
    fn cells_show_their_texture_or_a_flat_colour() {
        let mut scene = Scene::new("Тест", GridSize::new(2, 1).unwrap(), ThemeId(0));
        scene
            .set_cell(
                CellPos::new(1, 0),
                Cell {
                    kind: CellKind::Wall,
                    theme: ThemeId(0),
                    look: 0,
                },
            )
            .unwrap();
        let floor = vec![RED; (MINI * MINI) as usize];
        let picture = preview(&scene, &[[1, 2, 3, 255], BLUE], |_, cell| {
            (cell.kind != CellKind::Wall).then_some(floor.as_slice())
        });
        assert_eq!((picture.width, picture.height), (2 * MINI, MINI));
        assert_eq!(picture.pixels.len(), (2 * MINI * MINI * 4) as usize);
        let at = |x: u32, y: u32| {
            let i = ((y * picture.width + x) * 4) as usize;
            [
                picture.pixels[i],
                picture.pixels[i + 1],
                picture.pixels[i + 2],
                picture.pixels[i + 3],
            ]
        };
        assert_eq!(at(0, 0), RED, "a cell with its texture");
        assert_eq!(at(MINI + 3, 5), BLUE, "the wall's flat colour");
    }
}
