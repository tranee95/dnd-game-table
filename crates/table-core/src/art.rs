//! Pictures of particles, drawn in code: no outside art is needed, and each picture is made
//! to stand out from painted floors (bright cores, dark rims, clear silhouettes).

// Drawing code reads like the formulas it follows: u, v, d, r, s.
#![allow(clippy::many_single_char_names)]

use crate::outline::Picture;
use crate::particles::Look;

/// The picture for a particle look, RGBA row by row.
#[must_use]
pub fn art(look: Look) -> Picture {
    match look {
        Look::Glow => draw(64, 64, |u, v| {
            let a = (1.0 - (u * u + v * v).sqrt()).max(0.0).powf(1.4);
            [1.0, 0.75, 0.4, a]
        }),
        Look::Flame => draw(32, 48, flame),
        Look::Spark => draw(8, 8, |u, v| {
            let d = (u * u + v * v).sqrt();
            if d < 0.5 {
                [1.0, 0.95, 0.65, 1.0]
            } else {
                [1.0, 0.6, 0.2, (1.0 - d).max(0.0) * 2.0]
            }
        }),
        Look::Puff => draw(64, 64, |u, v| {
            let d = (u * u + v * v).sqrt();
            if d >= 1.0 {
                return [0.0; 4];
            }
            let rim = smoothstep(0.5, 0.92, d);
            let light = [0.88, 0.86, 0.83];
            let dark = [0.2, 0.19, 0.18];
            let c = |i: usize| light[i] + (dark[i] - light[i]) * rim;
            [c(0), c(1), c(2), (1.0 - d * d) * 0.85]
        }),
        Look::Fly => draw(16, 16, |u, v| {
            if (u / 0.25).powi(2) + (v / 0.45).powi(2) < 1.0 {
                return [0.06, 0.06, 0.06, 1.0];
            }
            let wing = |cx: f32| ((u - cx) / 0.35).powi(2) + ((v + 0.2) / 0.3).powi(2) < 1.0;
            if wing(0.5) || wing(-0.5) {
                [0.9, 0.92, 0.95, 0.55]
            } else {
                [0.0; 4]
            }
        }),
        Look::Bird => with_rim(&bird_mask(), [0.17, 0.17, 0.21], [0.85, 0.85, 0.8]),
        Look::BirdShadow => with_rim(&bird_mask(), [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
        Look::Streak => draw(64, 8, |u, v| {
            let along = (std::f32::consts::PI * (u + 1.0) / 2.0).sin();
            [
                0.94,
                0.96,
                0.98,
                along * along * (1.0 - v * v).max(0.0) * 0.9,
            ]
        }),
        Look::Leaf => draw(16, 16, |u, v| {
            let (a, b) = (
                (u + v) * std::f32::consts::FRAC_1_SQRT_2,
                (v - u) * std::f32::consts::FRAC_1_SQRT_2,
            );
            let e = (a / 0.85).powi(2) + (b / 0.4).powi(2);
            if e >= 1.0 {
                [0.0; 4]
            } else if e > 0.6 || b.abs() < 0.05 {
                [0.16, 0.2, 0.04, 1.0]
            } else {
                [0.47, 0.55, 0.16, 1.0]
            }
        }),
    }
}

/// A teardrop flame: white-yellow core, orange body, red edge and a thin dark rim.
fn flame(u: f32, v: f32) -> [f32; 4] {
    let h = f32::midpoint(v, 1.0); // 0 at the tip, 1 at the base
    let r = 0.92 * (std::f32::consts::PI * h).sin().max(0.0).powf(0.8) * h.powf(0.35);
    if r <= 0.0 {
        return [0.0; 4];
    }
    let s = u.abs() / r;
    if s >= 1.0 {
        return [0.0; 4];
    }
    let heat = (1.0 - s) * (0.4 + 0.6 * h);
    let colour = if s > 0.88 {
        [0.35, 0.08, 0.02]
    } else if heat > 0.5 {
        [1.0, 0.98, 0.78]
    } else if heat > 0.25 {
        [1.0, 0.68, 0.16]
    } else {
        [0.88, 0.25, 0.05]
    };
    [colour[0], colour[1], colour[2], 1.0]
}

/// A gull seen from above: two wings bent up from a small body.
fn bird_mask() -> (u32, u32, Vec<bool>) {
    let (w, h) = (64, 32);
    let mut mask = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = unit(x, y, w, h);
            let centre =
                0.3 - 0.75 * (std::f32::consts::PI * u.abs()).sin() * (1.0 - u.abs()).sqrt();
            let thick = 0.26 * (1.0 - u.abs()).max(0.0).powf(0.6) + 0.05;
            let wing = (v - centre).abs() < thick && u.abs() < 0.94;
            let body = (u / 0.14).powi(2) + ((v - 0.3) / 0.45).powi(2) < 1.0;
            mask.push(wing || body);
        }
    }
    (w, h, mask)
}

/// Fills a mask with `fill`, giving its outermost pixels the `rim` colour.
fn with_rim((w, h, mask): &(u32, u32, Vec<bool>), fill: [f32; 3], rim: [f32; 3]) -> Picture {
    let (w, h) = (*w, *h);
    let at = |x: i64, y: i64| {
        x >= 0
            && y >= 0
            && x < i64::from(w)
            && y < i64::from(h)
            && usize::try_from(y * i64::from(w) + x).is_ok_and(|i| mask[i])
    };
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..i64::from(h) {
        for x in 0..i64::from(w) {
            if !at(x, y) {
                pixels.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let edge = !(at(x - 1, y) && at(x + 1, y) && at(x, y - 1) && at(x, y + 1));
            let c = if edge { rim } else { fill };
            pixels.extend_from_slice(&[byte(c[0]), byte(c[1]), byte(c[2]), 255]);
        }
    }
    Picture {
        width: w,
        height: h,
        pixels,
    }
}

/// Pixel centre in -1..1 across and down.
fn unit(x: u32, y: u32, w: u32, h: u32) -> (f32, f32) {
    #[allow(clippy::cast_precision_loss)]
    let (u, v) = (
        (x as f32 + 0.5) / w as f32 * 2.0 - 1.0,
        (y as f32 + 0.5) / h as f32 * 2.0 - 1.0,
    );
    (u, v)
}

fn byte(v: f32) -> u8 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let b = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    b
}

fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A picture `w` by `h` whose every pixel is `f(u, v)`, colour and alpha from 0 to 1.
fn draw(w: u32, h: u32, f: impl Fn(f32, f32) -> [f32; 4]) -> Picture {
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = unit(x, y, w, h);
            let c = f(u, v);
            let a = c[3].clamp(0.0, 1.0);
            pixels.extend_from_slice(&[byte(c[0]), byte(c[1]), byte(c[2]), byte(a)]);
        }
    }
    Picture {
        width: w,
        height: h,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOKS: [Look; 12] = [
        Look::Glow,
        Look::Flame,
        Look::Spark,
        Look::Puff,
        Look::Fly,
        Look::Bird,
        Look::BirdShadow,
        Look::Streak,
        Look::Leaf,
        Look::FirePit,
        Look::Hearth,
        Look::Lantern,
    ];

    fn px(p: &Picture, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * p.width + x) * 4) as usize;
        [
            p.pixels[i],
            p.pixels[i + 1],
            p.pixels[i + 2],
            p.pixels[i + 3],
        ]
    }

    fn luma(c: [u8; 4]) -> u32 {
        (u32::from(c[0]) * 3 + u32::from(c[1]) * 6 + u32::from(c[2])) / 10
    }

    #[test]
    fn every_picture_is_whole_with_clear_corners_and_a_visible_middle() {
        for look in LOOKS {
            let p = art(look);
            assert!(p.width >= 8 && p.height >= 8, "{look:?}");
            assert_eq!(
                p.pixels.len(),
                (p.width * p.height * 4) as usize,
                "{look:?}"
            );
            for (x, y) in [
                (0, 0),
                (p.width - 1, 0),
                (0, p.height - 1),
                (p.width - 1, p.height - 1),
            ] {
                assert_eq!(px(&p, x, y)[3], 0, "{look:?} corner {x},{y}");
            }
            let most = p
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| c[3])
                .max()
                .unwrap();
            assert!(most > 150, "{look:?} is too faint: {most}");
        }
    }

    #[test]
    fn fire_is_bright_and_warm() {
        for look in [Look::Flame, Look::Spark, Look::Glow] {
            let p = art(look);
            let c = px(&p, p.width / 2, p.height * 2 / 3);
            assert!(c[0] > 200 && c[0] >= c[2], "{look:?} {c:?}");
        }
    }

    #[test]
    fn flies_and_bird_shadows_are_dark() {
        let fly = art(Look::Fly);
        assert!(luma(px(&fly, fly.width / 2, fly.height / 2)) < 60);
        let shadow = art(Look::BirdShadow);
        let solid = shadow
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|c| c[3] > 100);
        assert!(solid.clone().count() > 10);
        for c in solid {
            assert!(luma(*c) < 40);
        }
    }

    fn count(p: &Picture, f: impl Fn([u8; 4]) -> bool) -> usize {
        p.pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|c| f(**c))
            .count()
    }

    fn grey(c: [u8; 4]) -> bool {
        let (r, g, b) = (i32::from(c[0]), i32::from(c[1]), i32::from(c[2]));
        c[3] > 200 && (r - b).abs() < 30 && (r - g).abs() < 30 && luma(c) > 70
    }

    fn wood(c: [u8; 4]) -> bool {
        c[3] > 200 && c[0] > c[1] && c[1] > c[2] && c[0] > 60 && c[0] < 190 && c[2] < 80
    }

    #[test]
    fn a_fire_pit_is_a_ring_of_stones_round_crossed_logs_on_ash() {
        let p = art(Look::FirePit);
        assert!(count(&p, grey) > 300, "stones");
        assert!(count(&p, wood) > 80, "logs");
        // Ash in the middle, between the logs: dark.
        let ash = px(&p, p.width / 2, p.height / 2 + p.height / 5);
        assert!(luma(ash) < 70, "{ash:?}");
        // The ring: grey stones at the edge, left and right of the middle.
        let left = (0..p.width / 4).map(|x| px(&p, x, p.height / 2));
        assert!(left.clone().any(grey), "no stone on the left");
    }

    #[test]
    fn a_hearth_is_a_stone_surround_open_to_the_room_with_logs() {
        let p = art(Look::Hearth);
        assert!(p.width > p.height, "wider than deep");
        assert!(count(&p, grey) > 600, "stone");
        assert!(count(&p, wood) > 40, "logs");
        // Back wall stone at the top middle, the dark firebox below it, open at the bottom.
        assert!(grey(px(&p, p.width / 2, 3)));
        assert!(luma(px(&p, p.width / 2, p.height / 2)) < 90);
        assert!(!grey(px(&p, p.width / 2, p.height - 2)), "open front");
        assert!(grey(px(&p, 4, p.height / 2)), "side wall");
    }

    #[test]
    fn a_lantern_is_a_dark_frame_round_bright_glass() {
        let p = art(Look::Lantern);
        let core = px(&p, p.width / 2, p.height / 2);
        assert!(luma(core) > 200, "bright flame {core:?}");
        let frame = count(&p, |c| c[3] > 200 && luma(c) < 50);
        assert!(frame > 40, "iron frame: {frame}");
        let glass = count(&p, |c| c[3] > 200 && c[0] > 180 && c[1] > 110 && c[2] < 140);
        assert!(glass > 60, "amber glass: {glass}");
    }

    #[test]
    fn smoke_has_a_light_middle_and_a_darker_rim() {
        let p = art(Look::Puff);
        let middle = px(&p, p.width / 2, p.height / 2);
        // Halfway from the middle to the edge, where the rim lies.
        let rim = (0..p.width / 2)
            .map(|x| px(&p, x, p.height / 2))
            .filter(|c| c[3] > 40)
            .map(luma)
            .min()
            .unwrap();
        assert!(luma(middle) > rim + 30, "middle {middle:?}, rim {rim}");
    }
}
