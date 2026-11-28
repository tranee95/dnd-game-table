//! Pictures of particles, drawn in code: no outside art is needed, and each picture is made
//! to stand out from painted floors (bright cores, dark rims, clear silhouettes).

use crate::outline::Picture;
use crate::particles::Look;

/// The picture for a particle look, RGBA row by row.
#[must_use]
pub fn art(look: Look) -> Picture {
    let _ = look;
    Picture {
        width: 1,
        height: 1,
        pixels: vec![0; 4],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOKS: [Look; 9] = [
        Look::Glow,
        Look::Flame,
        Look::Spark,
        Look::Puff,
        Look::Fly,
        Look::Bird,
        Look::BirdShadow,
        Look::Streak,
        Look::Leaf,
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
            let most = p.pixels.chunks_exact(4).map(|c| c[3]).max().unwrap();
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
        let solid = shadow.pixels.chunks_exact(4).filter(|c| c[3] > 100);
        assert!(solid.clone().count() > 10);
        for c in solid {
            assert!(luma([c[0], c[1], c[2], c[3]]) < 40);
        }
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
