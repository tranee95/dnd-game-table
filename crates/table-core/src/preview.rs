//! The small picture of a scene on its registry tile: each cell drawn with a shrunk copy of
//! its texture, or a plain colour when there is no texture pack.

mod floors;
pub use floors::floor_frame;

use crate::grid::{CellPos, GridSize};
use crate::render::{Palette, Rgba, View, cell_colors, light_factor};
use crate::scene::{Cell, CellKind, MapObject, Rotation, Scene};
use crate::spells::light_with_casts;
use crate::viewport::Viewport;
use crate::walls::wall_sample;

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

#[derive(Debug)]
pub struct PropPicture<'a> {
    pub width: u32,
    pub height: u32,
    pub rgba: &'a [u8],
}

/// Prop geometry in cells, shared by the player preview and the sprite renderer.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn prop_picture_placement(object: &MapObject, width: u32, height: u32) -> ([f32; 2], [f32; 2]) {
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    let scale = (object.width as f32 / w).min(object.height as f32 / h);
    let (cols, rows) = object.footprint();
    (
        [w * scale, h * scale],
        [
            object.pos.x as f32 + cols as f32 / 2.0,
            object.pos.y as f32 + rows as f32 / 2.0,
        ],
    )
}

/// A reduced image of the calibrated player frame after opening this scene.
#[must_use]
pub fn player_frame<'a>(
    scene: &Scene,
    viewport: Viewport,
    mini: impl Fn(CellPos, Cell) -> Option<&'a [Rgba]>,
    prop_picture: impl Fn(&str) -> Option<PropPicture<'a>>,
) -> Picture {
    floor_frame(scene, viewport.for_scene(scene.grid()), mini, prop_picture)
}

/// A full map for the GM draft, with actual textures, props and optionally scene lighting.
#[must_use]
pub fn draft_frame<'a>(
    scene: &Scene,
    lit: bool,
    mini: impl Fn(CellPos, Cell) -> Option<&'a [Rgba]>,
    prop_picture: impl Fn(&str) -> Option<PropPicture<'a>>,
) -> Picture {
    let grid = scene.grid();
    let viewport = full_map_viewport(grid);
    let mut draft = scene.clone();
    draft.fog_mut().set_all(grid, true);
    frame(
        &draft,
        viewport,
        FrameView::Draft { lit },
        mini,
        prop_picture,
    )
}

/// A private full-map image for navigation.
#[must_use]
pub fn minimap_frame<'a>(
    scene: &Scene,
    mini: impl Fn(CellPos, Cell) -> Option<&'a [Rgba]>,
    prop: impl Fn(&str) -> Option<PropPicture<'a>>,
) -> Picture {
    floors::projected_frame(scene, full_map_viewport(scene.grid()), true, mini, prop)
}

fn full_map_viewport(grid: GridSize) -> Viewport {
    use crate::calibration::Calibration;
    use crate::viewport::ScreenSize;

    let calibration = Calibration::default();
    Viewport::new(
        ScreenSize {
            width_px: grid.cols() * calibration.cell_px(),
            height_px: grid.rows() * calibration.cell_px(),
        },
        calibration,
    )
}

enum FrameView {
    LiveFloor,
    Draft { lit: bool },
}

fn frame<'a>(
    scene: &Scene,
    viewport: Viewport,
    view: FrameView,
    mini: impl Fn(CellPos, Cell) -> Option<&'a [Rgba]>,
    prop_picture: impl Fn(&str) -> Option<PropPicture<'a>>,
) -> Picture {
    let grid = scene.grid();
    let viewport = if matches!(view, FrameView::LiveFloor) {
        viewport
    } else {
        viewport.for_scene(grid)
    };
    let screen = viewport.screen();
    let (screen_width, screen_height) = (screen.width_px.max(1), screen.height_px.max(1));
    let longest = screen_width.max(screen_height).max(PREVIEW_MAX);
    let scaled = |v| (u64::from(v) * u64::from(PREVIEW_MAX) / u64::from(longest)).max(1);
    let width = u32::try_from(scaled(screen_width)).unwrap_or(1);
    let height = u32::try_from(scaled(screen_height)).unwrap_or(1);
    let light = if matches!(view, FrameView::Draft { lit: false }) {
        crate::light::compute_lightmap(scene, crate::light::LightLevel::Bright, &[])
    } else {
        light_with_casts(scene, &[])
    };
    let player_scene;
    let whole_map = matches!(view, FrameView::Draft { .. });
    let seen = if whole_map {
        scene
    } else {
        player_scene = scene.table_view();
        &player_scene
    };
    let palette = Palette::default();
    let flat = cell_colors(seen, &light, &palette, View::Table);
    let (ox, oy) = viewport.origin_px(grid);
    let cell_px = viewport.calibration().cell_px();
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for py in 0..height {
        for px in 0..width {
            let sample = |p, extent, size| {
                u32::try_from((2 * u64::from(p) + 1) * u64::from(extent) / (2 * u64::from(size)))
                    .unwrap_or_default()
            };
            let (x, y) = (
                sample(px, screen_width, width),
                sample(py, screen_height, height),
            );
            let Some(pos) = viewport.cell_at(x, y, grid) else {
                pixels.extend([0, 0, 0, 255]);
                continue;
            };
            let mut color = flat[(pos.y * grid.cols() + pos.x) as usize];
            if scene.fog().is_revealed(grid, pos)
                && let Some(cell) = seen.terrain_cell(pos)
                && ((whole_map || matches!(view, FrameView::LiveFloor))
                    && cell.kind == CellKind::Void
                    || matches!(
                        cell.kind,
                        CellKind::Floor | CellKind::Wall | CellKind::Breach
                    ))
            {
                let (sample, turned) = wall_sample(seen, pos, cell.kind);
                let (u, v) = viewport.unturn_pixel(x, y);
                let col = (u - ox) % cell_px * MINI / cell_px;
                let row = (v - oy) % cell_px * MINI / cell_px;
                let (col, row) = if turned {
                    (row, MINI - 1 - col)
                } else {
                    (col, row)
                };
                if let Some(texel) =
                    mini(sample, cell).and_then(|pixels| pixels.get((row * MINI + col) as usize))
                {
                    let factor = light_factor(light.get(pos));
                    color = texel.map(|c| u8::try_from(u16::from(c) * factor / 256).unwrap_or(c));
                    color[3] = 255;
                }
            }
            pixels.extend(color);
        }
    }
    let mut picture = Picture {
        width,
        height,
        pixels,
    };
    let stairs: Vec<_> = scene.projected_stair_pictures().collect();
    let props = scene
        .objects()
        .iter()
        .chain(&stairs)
        .filter_map(|object| Some((object, prop_picture(&object.prop)?)));
    draw_player_props(scene, &light, &mut picture, viewport, props, false);
    picture
}

/// Rasterizes only projected prop bounds. The same per-cell fog masks the prop image and terrain.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn draw_player_props<'a>(
    scene: &Scene,
    light: &crate::light::LightMap,
    frame: &mut Picture,
    viewport: Viewport,
    props: impl Iterator<Item = (&'a MapObject, PropPicture<'a>)>,
    private: bool,
) {
    let grid = scene.grid();
    let visible = viewport.shown(grid);
    let (origin_x, origin_y) = viewport.origin_px(grid);
    let cell = viewport.calibration().cell_px() as f32;
    let screen = viewport.screen();
    let (screen_width, screen_height) = (
        screen.width_px.max(1) as f32,
        screen.height_px.max(1) as f32,
    );
    let (sx, sy) = (
        frame.width as f32 / screen_width,
        frame.height as f32 / screen_height,
    );
    let project = |x: f32, y: f32| {
        let x = (x - visible.first.x as f32) * cell + origin_x as f32;
        let y = (y - visible.first.y as f32) * cell + origin_y as f32;
        let (x, y) = match viewport.turn() {
            1 => (screen_width - y, x),
            2 => (screen_width - x, screen_height - y),
            3 => (y, screen_height - x),
            _ => (x, y),
        };
        (x * sx, y * sy)
    };
    for (object, art) in props {
        let ([pw, ph], [cx, cy]) = prop_picture_placement(object, art.width, art.height);
        let (rw, rh) = if matches!(object.rotation, Rotation::R90 | Rotation::R270) {
            (ph / 2.0, pw / 2.0)
        } else {
            (pw / 2.0, ph / 2.0)
        };
        let (ax, ay) = project(cx - rw, cy - rh);
        let (bx, by) = project(cx + rw, cy + rh);
        let xs = ax.min(bx).floor() as u32..(ax.max(bx).ceil() as u32).min(frame.width);
        let ys = ay.min(by).floor() as u32..(ay.max(by).ceil() as u32).min(frame.height);
        for py in ys {
            for px in xs.clone() {
                let x = ((px as f32 + 0.5) / sx) as u32;
                let y = ((py as f32 + 0.5) / sy) as u32;
                let Some(pos) = viewport.cell_at(x, y, grid) else {
                    continue;
                };
                if !private && !scene.fog().is_revealed(grid, pos) {
                    continue;
                }
                let (u, v) = viewport.unturn_pixel(x, y);
                let dx = (u as f32 + 0.5 - origin_x as f32) / cell + visible.first.x as f32 - cx;
                let dy = (v as f32 + 0.5 - origin_y as f32) / cell + visible.first.y as f32 - cy;
                let (dx, dy) = match object.rotation {
                    Rotation::R0 => (dx, dy),
                    Rotation::R90 => (dy, -dx),
                    Rotation::R180 => (-dx, -dy),
                    Rotation::R270 => (-dy, dx),
                };
                let (u, v) = (dx / pw + 0.5, dy / ph + 0.5);
                if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                    continue;
                }
                let index = ((v * art.height as f32) as usize * art.width as usize
                    + (u * art.width as f32) as usize)
                    * 4;
                let Some(src) = art.rgba.get(index..index + 4) else {
                    continue;
                };
                let dest = ((py * frame.width + px) * 4) as usize;
                let alpha = u32::from(src[3]);
                let factor = u32::from(light_factor(light.get(pos)));
                for (source, target) in src[..3].iter().zip(&mut frame.pixels[dest..dest + 3]) {
                    let shaded = u32::from(*source) * factor / 256;
                    *target = ((shaded * alpha + u32::from(*target) * (255 - alpha)) / 255) as u8;
                }
            }
        }
    }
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
            let terrain = scene.terrain_cell(pos);
            let index = (cy * grid.cols() + cx) as usize;
            let plain = flat.get(index).copied().unwrap_or([0, 0, 0, 255]);
            let texture = terrain
                .and_then(|cell| mini(pos, cell))
                .filter(|m| m.len() >= (MINI * MINI) as usize);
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
    use crate::scene::ThemeId;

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
