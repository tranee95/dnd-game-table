//! How effects move: every flame, spark, puff of smoke, fly, bird and gust is a particle whose
//! place, size and brightness are a pure function of the time. Nothing is stored between
//! frames, so the app just asks again every frame and a weak PC pays only for drawing.
//!
//! Coordinates are in cells, from the scene's top-left corner; y grows downwards.

use crate::effects::{EffectKind, PlacedEffect};

/// What a particle looks like; the app has one small picture for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Look {
    /// Soft warm light around a fire, flickering.
    Glow,
    Flame,
    Spark,
    Puff,
    Fly,
    Bird,
    /// A bird's shadow on the ground, offset from the bird.
    BirdShadow,
    /// A gust of wind: a pale streak.
    Streak,
    Leaf,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Particle {
    pub look: Look,
    pub x: f32,
    pub y: f32,
    /// Side of the picture, in cells.
    pub size: f32,
    /// 0 is invisible, 1 is fully drawn.
    pub alpha: f32,
    /// Turn in radians, counterclockwise on screen.
    pub angle: f32,
    /// 0 to 1: for wings, how far they are spread.
    pub phase: f32,
}

/// Most particles one effect ever has, so a scene full of effects stays cheap.
pub const MAX_PARTICLES: usize = 40;

/// The particles of an effect at `t` seconds.
#[must_use]
pub fn particles(effect: &PlacedEffect, t: f32) -> Vec<Particle> {
    let _ = (effect, t);
    Vec::new()
}

/// How far a flowing texture has moved at `t` seconds, in pixels of a tile `tile_px` wide,
/// always less than one tile.
#[must_use]
pub fn flow_offset(t: f32, tile_px: u32) -> (u32, u32) {
    let _ = (t, tile_px);
    (0, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::EffectId;
    use crate::grid::CellPos;

    fn effect(kind: EffectKind) -> PlacedEffect {
        PlacedEffect {
            id: EffectId(7),
            kind,
            pos: CellPos::new(10, 10),
        }
    }

    const CX: f32 = 10.5;
    const CY: f32 = 10.5;

    fn times() -> impl Iterator<Item = f32> {
        (0..200).map(|i| i as f32 * 0.137)
    }

    fn of(kind: EffectKind, look: Look, t: f32) -> Vec<Particle> {
        particles(&effect(kind), t)
            .into_iter()
            .filter(|p| p.look == look)
            .collect()
    }

    #[test]
    fn every_effect_has_a_bounded_number_of_sane_particles() {
        for kind in EffectKind::ALL {
            for t in times() {
                let ps = particles(&effect(kind), t);
                assert!(!ps.is_empty(), "{kind:?} at {t}");
                assert!(ps.len() <= MAX_PARTICLES, "{kind:?}: {}", ps.len());
                for p in ps {
                    assert!((0.0..=1.0).contains(&p.alpha), "{kind:?} {p:?}");
                    assert!((0.0..=1.0).contains(&p.phase), "{kind:?} {p:?}");
                    assert!(p.size > 0.0 && p.size < 6.0, "{kind:?} {p:?}");
                    assert!(p.x.is_finite() && p.y.is_finite() && p.angle.is_finite());
                }
            }
        }
    }

    #[test]
    fn same_time_same_picture() {
        for kind in EffectKind::ALL {
            assert_eq!(particles(&effect(kind), 3.3), particles(&effect(kind), 3.3));
        }
    }

    #[test]
    fn everything_moves() {
        for kind in EffectKind::ALL {
            assert_ne!(
                particles(&effect(kind), 1.0),
                particles(&effect(kind), 1.3),
                "{kind:?} stands still"
            );
        }
    }

    #[test]
    fn two_fires_do_not_burn_in_step() {
        let a = particles(&effect(EffectKind::Campfire), 2.0);
        let mut other = effect(EffectKind::Campfire);
        other.id = EffectId(8);
        let b = particles(&other, 2.0);
        let shape = |ps: &[Particle]| ps.iter().map(|p| (p.x - CX, p.y - CY)).collect::<Vec<_>>();
        assert_ne!(shape(&a), shape(&b));
    }

    #[test]
    fn fires_burn_in_their_cell_and_glow() {
        for kind in [
            EffectKind::Campfire,
            EffectKind::Fireplace,
            EffectKind::Lamp,
        ] {
            for t in times() {
                let flames = of(kind, Look::Flame, t);
                assert!(!flames.is_empty(), "{kind:?}");
                for f in flames {
                    assert!((f.x - CX).abs() <= 0.6, "{kind:?} {f:?}");
                    assert!(f.y >= CY - 0.9 && f.y <= CY + 0.5, "{kind:?} {f:?}");
                }
                assert_eq!(of(kind, Look::Glow, t).len(), 1, "{kind:?}");
            }
        }
    }

    #[test]
    fn glow_flickers_within_bounds() {
        let sizes: Vec<f32> = times()
            .map(|t| of(EffectKind::Campfire, Look::Glow, t)[0].size)
            .collect();
        let (lo, hi) = sizes
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), &s| (lo.min(s), hi.max(s)));
        assert!(hi - lo > 0.1, "glow does not flicker: {lo}..{hi}");
        assert!(hi / lo < 1.5, "glow jumps: {lo}..{hi}");
    }

    #[test]
    fn smoke_rises_and_fades() {
        for kind in [EffectKind::Smoke, EffectKind::Campfire] {
            let puffs: Vec<Particle> = times().flat_map(|t| of(kind, Look::Puff, t)).collect();
            assert!(!puffs.is_empty(), "{kind:?}");
            let mean_y = puffs.iter().map(|p| p.y).sum::<f32>() / puffs.len() as f32;
            assert!(mean_y < CY - 0.5, "{kind:?} smoke does not rise: {mean_y}");
            // Puffs high above the source are fainter than low ones.
            let high = puffs.iter().filter(|p| p.y < CY - 2.0);
            let low = puffs.iter().filter(|p| p.y > CY - 1.0);
            let mean = |it: &mut dyn Iterator<Item = &Particle>| {
                let v: Vec<f32> = it.map(|p| p.alpha).collect();
                v.iter().sum::<f32>() / v.len().max(1) as f32
            };
            assert!(
                mean(&mut high.into_iter()) < mean(&mut low.into_iter()),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn flies_buzz_around_their_cell() {
        for t in times() {
            let flies = of(EffectKind::Flies, Look::Fly, t);
            assert!(flies.len() >= 4);
            for f in flies {
                assert!(
                    ((f.x - CX).powi(2) + (f.y - CY).powi(2)).sqrt() <= 1.0,
                    "{f:?}"
                );
                assert!(f.size < 0.2, "flies are small");
            }
        }
    }

    #[test]
    fn birds_fly_with_shadows_and_fade_at_the_ends() {
        let birds = of(EffectKind::Birds, Look::Bird, 1.0);
        let shadows = of(EffectKind::Birds, Look::BirdShadow, 1.0);
        assert!(birds.len() >= 2);
        assert_eq!(birds.len(), shadows.len());
        let later = of(EffectKind::Birds, Look::Bird, 2.0);
        let moved = ((later[0].x - birds[0].x).powi(2) + (later[0].y - birds[0].y).powi(2)).sqrt();
        assert!(
            moved > 1.0 && moved < 6.0,
            "birds fly at a sane speed: {moved}"
        );
        // Somewhere along the loop a bird is invisible, so it never pops in or out.
        assert!(times().any(|t| of(EffectKind::Birds, Look::Bird, t)[0].alpha < 0.05));
        assert!(times().any(|t| of(EffectKind::Birds, Look::Bird, t)[0].alpha > 0.9));
        let flaps: Vec<f32> = times()
            .map(|t| of(EffectKind::Birds, Look::Bird, t)[0].phase)
            .collect();
        assert!(
            flaps.iter().any(|&p| p < 0.3) && flaps.iter().any(|&p| p > 0.7),
            "wings flap"
        );
    }

    #[test]
    fn wind_blows_streaks_and_leaves_through_its_area() {
        for t in times() {
            let ps = particles(&effect(EffectKind::Wind), t);
            assert!(ps.iter().any(|p| p.look == Look::Streak));
            assert!(ps.iter().any(|p| p.look == Look::Leaf));
            for p in ps {
                assert!((p.x - CX).abs() <= 5.0 && (p.y - CY).abs() <= 3.0, "{p:?}");
            }
        }
        // Streaks move with the wind, to the right.
        let a = of(EffectKind::Wind, Look::Streak, 1.0);
        let b = of(EffectKind::Wind, Look::Streak, 1.05);
        assert!(a.iter().zip(&b).filter(|(a, b)| b.x > a.x).count() > a.len() / 2);
    }

    #[test]
    fn flow_wraps_inside_the_tile() {
        for t in times() {
            let (x, y) = flow_offset(t * 10.0, 256);
            assert!(x < 256 && y < 256);
        }
        assert_ne!(flow_offset(0.0, 256), flow_offset(2.0, 256), "water flows");
    }
}
