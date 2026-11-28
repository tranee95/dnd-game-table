//! A thin dark outline around a prop picture, so furniture stands out from the floor.
//!
//! The outline is a separate picture: the prop's silhouette grown by a few pixels and painted
//! dark. The app draws every outline under every prop, so where two props touch or overlap
//! their outlines melt into one shared contour instead of crossing each other.

/// Colour of the outline (alpha comes from the silhouette).
pub const OUTLINE_RGB: [u8; 3] = [12, 9, 6];
/// Strongest alpha of the outline.
pub const OUTLINE_ALPHA: u8 = 235;
/// How far the outline reaches past the picture, in picture pixels (64 px per cell).
pub const OUTLINE_PX: u32 = 4;

/// An RGBA picture, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// The outline of an RGBA picture, `radius` pixels wide. The result is `2 * radius` pixels
/// wider and taller than the picture, with the picture's place in its middle. `None` when
/// the buffer does not match the size.
#[must_use]
pub fn outline(pixels: &[u8], width: u32, height: u32, radius: u32) -> Option<Picture> {
    let (w, h) = (width as usize, height as usize);
    if pixels.len() != w * h * 4 {
        return None;
    }
    let r = radius as usize;
    let ri = r.cast_signed();
    let (out_w, out_h) = (w + 2 * r, h + 2 * r);
    // Offsets within the radius and how strongly each one is drawn: solid up to one pixel
    // short of the radius, then a soft pixel-wide edge.
    let reach = f64::from(radius) + 0.5;
    let mut offsets = Vec::new();
    for dy in -ri..=ri {
        for dx in -ri..=ri {
            #[allow(clippy::cast_precision_loss)]
            let distance = ((dx * dx + dy * dy) as f64).sqrt();
            let weight = (reach - distance).clamp(0.0, 1.0);
            if weight > 0.0 {
                offsets.push((dx, dy, weight));
            }
        }
    }
    let mut strength = vec![0.0_f64; out_w * out_h];
    for y in 0..h {
        for x in 0..w {
            let a = f64::from(pixels[(y * w + x) * 4 + 3]) / 255.0;
            if a == 0.0 {
                continue;
            }
            for &(dx, dy, weight) in &offsets {
                let (ox, oy) = (
                    (x + r).wrapping_add_signed(dx),
                    (y + r).wrapping_add_signed(dy),
                );
                let cell = &mut strength[oy * out_w + ox];
                *cell = cell.max(a * weight);
            }
        }
    }
    let mut out = Vec::with_capacity(out_w * out_h * 4);
    for s in strength {
        out.extend_from_slice(&OUTLINE_RGB);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        out.push((s * f64::from(OUTLINE_ALPHA)).round() as u8);
    }
    Some(Picture {
        width: width + 2 * radius,
        height: height + 2 * radius,
        pixels: out,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A transparent picture with one opaque pixel at (x, y).
    fn dot(width: u32, height: u32, x: u32, y: u32) -> Vec<u8> {
        let mut pixels = vec![0; (width * height * 4) as usize];
        let i = ((y * width + x) * 4) as usize;
        pixels[i..i + 4].copy_from_slice(&[200, 150, 100, 255]);
        pixels
    }

    fn alpha(picture: &Picture, x: u32, y: u32) -> u8 {
        picture.pixels[((y * picture.width + x) * 4 + 3) as usize]
    }

    #[test]
    fn outline_is_larger_by_the_radius_on_every_side() {
        let picture = outline(&dot(10, 6, 0, 0), 10, 6, 3).unwrap();
        assert_eq!((picture.width, picture.height), (16, 12));
        assert_eq!(picture.pixels.len(), 16 * 12 * 4);
    }

    #[test]
    fn wrong_buffer_size_gives_no_outline() {
        assert_eq!(outline(&[0; 10], 2, 2, 3), None);
    }

    #[test]
    fn outline_reaches_the_radius_and_no_further() {
        // The dot lands at (13, 13) in the outline picture.
        let picture = outline(&dot(21, 21, 10, 10), 21, 21, 3).unwrap();
        assert_eq!(alpha(&picture, 13, 13), OUTLINE_ALPHA);
        assert_eq!(alpha(&picture, 15, 13), OUTLINE_ALPHA, "2 px away is solid");
        assert!(alpha(&picture, 16, 13) > 0, "3 px away is still drawn");
        assert_eq!(alpha(&picture, 17, 13), 0, "4 px away is clear");
        assert_eq!(
            alpha(&picture, 16, 16),
            0,
            "the outline is round, not square"
        );
    }

    #[test]
    fn outline_is_dark() {
        let picture = outline(&dot(5, 5, 2, 2), 5, 5, 2).unwrap();
        for px in picture.pixels.as_chunks::<4>().0 {
            assert_eq!(&px[..3], &OUTLINE_RGB);
        }
    }

    #[test]
    fn transparent_picture_has_no_outline() {
        let picture = outline(&vec![0; 8 * 8 * 4], 8, 8, 3).unwrap();
        assert!(
            picture
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .all(|px| px[3] == 0)
        );
    }

    #[test]
    fn half_transparent_edge_gives_a_fainter_outline() {
        let mut pixels = dot(9, 9, 4, 4);
        pixels[(4 * 9 + 4) * 4 + 3] = 128;
        let picture = outline(&pixels, 9, 9, 3).unwrap();
        let a = alpha(&picture, 7, 7);
        assert!(a > 80 && a < 130, "{a}");
    }
}
