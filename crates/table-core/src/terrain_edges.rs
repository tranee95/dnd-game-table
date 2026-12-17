//! Blends adjacent terrain samples and shapes the bank where land meets flowing ground.

use crate::grid::CellPos;
use crate::render::Rgba;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    pub rgb: [u8; 3],
    pub flowing: bool,
}

// World-space value noise keeps a broken edge stable across tile and camera boundaries.
#[allow(clippy::cast_precision_loss, clippy::cast_sign_loss)]
pub(crate) fn grain(x: i32, y: i32) -> f32 {
    let mut v = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    v = (v ^ (v >> 16)).wrapping_mul(0x7feb_352d);
    v = (v ^ (v >> 15)).wrapping_mul(0x846c_a68b);
    (v ^ (v >> 16)) as f32 / u32::MAX as f32
}

pub(crate) fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[allow(clippy::cast_possible_truncation)]
pub(crate) fn noise(x: f32, y: f32) -> f32 {
    let (col, row) = (x.floor() as i32, y.floor() as i32);
    let (u, v) = (ease(x - x.floor()), ease(y - y.floor()));
    let line = |j| grain(col, j) * (1. - u) + grain(col + 1, j) * u;
    line(row) * (1. - v) + line(row + 1) * v - 0.5
}

fn shoulder(d: f32, along: f32, boundary: f32) -> f32 {
    let slow = noise(along * 2.4, boundary * 5.3);
    let fine = noise(along * 12., boundary * 9.7);
    let width = (0.414 + 0.26 * slow + 0.12 * fine).clamp(0.26, 0.5);
    let mix = 0.5 * ease(1. - d.abs() / width);
    if d < 0. { 1. - mix } else { mix }
}

/// Offset the blend weights in map space, never the texture samples. The
/// two sides use opposite distances to the very same irregular boundary.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn landscape(
    cell: CellPos,
    [u, v]: [f32; 2],
    sample: impl Fn([i8; 2]) -> Option<Sample>,
) -> Rgba {
    let x = cell.x as f32 + u;
    let y = cell.y as f32 + v;
    let shift = |a: f32, b: f32| {
        noise(a * 1.52, b * 1.52) * 0.28
            + noise(a * 5.7, b * 5.7) * 0.14
            + noise(a * 21., b * 21.) * 0.086
    };
    let bend = |t: f32, drift: f32| t + drift * ease((t - 0.5).abs() * 3.);
    overlay(
        cell,
        [bend(u, shift(x, y)), bend(v, shift(y + 47., x))],
        false,
        sample,
    )
}

fn edge(coordinate: f32, along: f32, boundary: u32, width: f32) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let phase = boundary as f32 * 0.73;
    let irregular = (along * 7.3 + phase).sin() * 0.042 + (along * 17.1 - phase).sin() * 0.016;
    let strength = (1.0 - coordinate / (width + irregular)).clamp(0.0, 1.0);
    0.5 * strength * strength * (3.0 - 2.0 * strength)
}

/// A transparent layer over the center material. The sampler reads the adjoining
/// materials at this same world pixel so tiles continue naturally across the seam.
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
pub fn overlay(
    cell: CellPos,
    [x, y]: [f32; 2],
    flowing: bool,
    sample: impl Fn([i8; 2]) -> Option<Sample>,
) -> Rgba {
    let weight = |d, along, boundary| {
        if flowing {
            edge(d, along, boundary, 0.34)
        } else {
            shoulder(d, along, boundary as f32)
        }
    };
    let right = x >= 0.5;
    let bottom = y >= 0.5;
    let dx = if right { 1 } else { -1 };
    let dy = if bottom { 1 } else { -1 };
    let u = weight(x.min(1.0 - x), cell.y as f32 + y, cell.x + u32::from(right));
    let v = weight(
        y.min(1.0 - y),
        cell.x as f32 + x,
        cell.y + u32::from(bottom),
    );
    let mut color = [0.0; 3];
    let mut total = 0.0;
    let mut land = [0.0; 3];
    let mut bank = 0.0;
    for (delta, weight) in [
        ([dx, 0], u * (1.0 - v)),
        ([0, dy], (1.0 - u) * v),
        ([dx, dy], u * v),
    ] {
        if weight == 0.0 {
            continue;
        }
        let Some(neighbor) = sample(delta) else {
            continue;
        };
        let (rgb, sum) = if neighbor.flowing == flowing {
            (&mut color, &mut total)
        } else if flowing {
            (&mut land, &mut bank)
        } else {
            continue;
        };
        for (out, channel) in rgb.iter_mut().zip(neighbor.rgb) {
            *out += f32::from(channel) * weight;
        }
        *sum += weight;
    }
    if bank > 0.0 {
        let bank_alpha = (bank * 2.0).clamp(0.0, 1.0);
        let foam = (1.0 - (bank_alpha - 0.20).abs() / 0.13).max(0.0) * 0.34;
        let wet = 0.83 + bank_alpha * 0.17;
        let behind = 1.0 - bank_alpha;
        let sand_band = (1.0 - (bank_alpha - 0.58).abs() / 0.23).max(0.0) * 0.51;
        for (((channel, ground), sand), crest) in color
            .iter_mut()
            .zip(land)
            .zip([196.0, 164.0, 112.0])
            .zip([184.0, 222.0, 221.0])
        {
            let bank_color = (ground / bank).mul_add(1.0 - sand_band, sand * sand_band);
            *channel =
                (*channel * behind + bank_color * bank_alpha * wet) * (1.0 - foam) + crest * foam;
        }
        total = (total * behind + bank_alpha) * (1.0 - foam) + foam;
    }
    if total == 0.0 {
        return [0; 4];
    }
    let [red, green, blue] = color.map(|channel| (channel / total).clamp(0.0, 255.0).round() as u8);
    [
        red,
        green,
        blue,
        (total.clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}
