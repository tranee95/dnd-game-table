//! How effects move: every flame, spark, puff of smoke, fly, bird and gust is a particle whose
//! place, size and brightness are a pure function of the time. Nothing is stored between
//! frames, so the app just asks again every frame and a weak PC pays only for drawing.
//!
//! Coordinates are in cells, from the scene's top-left corner; y grows downwards.

use crate::effects::{EffectKind, PlacedEffect};
use crate::grid::CellPos;
use crate::scene::Rotation;
use crate::spells::{Burst, Lasting, Point};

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
    /// A ring of stones round crossed logs on ash: what a campfire burns on.
    FirePit,
    /// A fireplace seen from above: a stone surround open to the room, logs inside.
    Hearth,
    /// A lantern seen from above: an iron frame round amber glass.
    Lantern,
    /// A six-armed ice crystal.
    Frost,
    /// A jagged white-blue streak of lightning, lying along its length.
    Bolt,
    /// A pale ring: a shock wave or a shimmer of force.
    Ring,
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

impl Particle {
    /// Fit a rotated spell sprite inside the union of its revealed affected cells.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn fit_spell_cells(
        &mut self,
        aspect: f32,
        cells: &std::collections::HashSet<CellPos>,
    ) -> bool {
        self.fit_visible_cells(aspect, |pos| cells.contains(&pos))
    }

    /// Shrinks the sprite at fog, roof and surface boundaries.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn fit_visible_cells(&mut self, aspect: f32, visible: impl Fn(CellPos) -> bool) -> bool {
        let (sin, cos) = self.angle.sin_cos();
        let half_width = cos.abs().midpoint(aspect * sin.abs());
        let half_height = sin.abs().midpoint(aspect * cos.abs());
        let width = self.size * half_width;
        let height = self.size * half_height;
        for y in (self.y - height).floor() as i32..=(self.y + height).floor() as i32 {
            for x in (self.x - width).floor() as i32..=(self.x + width).floor() as i32 {
                if let (Ok(col), Ok(row)) = (u32::try_from(x), u32::try_from(y))
                    && visible(CellPos::new(col, row))
                {
                    continue;
                }
                let dx = (x as f32 - self.x).max(self.x - (x + 1) as f32).max(0.0);
                let dy = (y as f32 - self.y).max(self.y - (y + 1) as f32).max(0.0);
                self.size = self.size.min((dx / half_width).max(dy / half_height));
            }
        }
        self.size > 0.0
    }
}

/// Most particles one effect ever has, so a scene full of effects stays cheap.
pub const MAX_PARTICLES: usize = 40;

/// The particles of an effect at `t` seconds.
#[must_use]
pub fn particles(effect: &PlacedEffect, t: f32) -> Vec<Particle> {
    #[allow(clippy::cast_precision_loss)]
    let (cx, cy) = (effect.pos.x as f32 + 0.5, effect.pos.y as f32 + 0.5);
    let mut out = Vec::with_capacity(MAX_PARTICLES);
    let mut fx = Fx {
        out: &mut out,
        seed: effect.id.0,
        cx,
        cy,
        t,
    };
    match effect.kind {
        EffectKind::Campfire => {
            fx.base(Look::FirePit, 1.6);
            fx.glow(3.6, 0.8);
            fx.flames(6, 0.45, 0.35, 0.15, 0.7);
            fx.sparks(6);
            fx.smoke(5, 2.6, 0.7);
        }
        EffectKind::Fireplace => {
            fx.base(Look::Hearth, 1.9);
            fx.glow(3.0, 0.75);
            // The firebox is a narrow strip at the back of the hearth.
            fx.flames(6, 0.42, 0.3, -0.2, 0.2);
            fx.sparks(3);
        }
        EffectKind::Lamp => {
            fx.base(Look::Lantern, 0.55);
            fx.glow(2.4, 0.7);
            fx.wick(0.16);
        }
        EffectKind::Smoke => fx.smoke(10, 3.0, 0.9),
        EffectKind::Flies => fx.flies(8),
        EffectKind::Birds => fx.birds(3),
        EffectKind::Wind => fx.wind(12, 4),
    }
    turn(&mut out, effect.rotation, cx, cy);
    out.truncate(MAX_PARTICLES);
    out
}

/// Most particles one lasting spell ever has, however long the wall or big the cloud.
pub const MAX_SPELL_PARTICLES: usize = 240;

/// The particles of a lasting spell at `t` seconds: flames all along a wall of fire, slow
/// puffs over a cloud or darkness. `seed` keeps two spells from moving in step. A big area
/// shows puffs over a share of its cells, spread evenly, so it stays cheap.
#[must_use]
pub fn spell_particles(lasting: Lasting, cells: &[CellPos], seed: u32, t: f32) -> Vec<Particle> {
    let per_cell = match lasting {
        Lasting::Fire => 4,
        Lasting::Cloud | Lasting::Darkness => 2,
        Lasting::Instant | Lasting::Area | Lasting::Force => return Vec::new(),
    };
    let step = (cells.len() * per_cell)
        .div_ceil(MAX_SPELL_PARTICLES)
        .max(1);
    let mut out = Vec::with_capacity(MAX_SPELL_PARTICLES);
    for (k, cell) in cells.iter().enumerate().step_by(step) {
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        let mut fx = Fx {
            out: &mut out,
            seed: seed.wrapping_mul(7919).wrapping_add(k as u32),
            cx: cell.x as f32 + 0.5,
            cy: cell.y as f32 + 0.5,
            t,
        };
        match lasting {
            Lasting::Fire => {
                fx.glow(1.4, 0.45);
                fx.flames(3, 0.55, 0.4, 0.25, 0.8);
            }
            // Darkness churns in place, so its puffs stay as dark as it is.
            Lasting::Darkness => fx.smoke(2, 0.0, 0.55),
            _ => fx.smoke(2, 0.5, 0.55),
        }
    }
    out.truncate(MAX_SPELL_PARTICLES);
    out
}

/// How long a spell's flash lasts, in seconds from the cast.
pub const BURST_SECS: f32 = 1.6;

/// Most particles one flash ever has, however big the area.
pub const MAX_BURST_PARTICLES: usize = 300;

/// The flash of a spell `age` seconds after it was cast over `cells`: a front runs out from
/// `from` and each cell flares as it is reached. `angle` is where the spell points, as
/// [`crate::spells::angle_to`] gives it. Empty before the cast and after [`BURST_SECS`].
#[must_use]
pub fn burst_particles(
    burst: Burst,
    cells: &[CellPos],
    from: Point,
    angle: f32,
    seed: u32,
    age: f32,
) -> Vec<Particle> {
    // Front speed in cells a second, how long a cell flares, particles per cell.
    let (front, life, per_cell) = match burst {
        Burst::None => return Vec::new(),
        Burst::Fire => (14.0, 0.8, 4),
        Burst::Frost => (9.0, 1.0, 2),
        Burst::Lightning => (80.0, 0.9, 2),
        Burst::Thunder => (16.0, 0.6, 2),
        Burst::Wind => (10.0, 0.9, 2),
        Burst::Radiant => (8.0, 1.0, 3),
        Burst::Force => (12.0, 0.8, 1),
    };
    if !(0.0..=BURST_SECS).contains(&age) {
        return Vec::new();
    }
    let step = (cells.len() * per_cell)
        .div_ceil(MAX_BURST_PARTICLES)
        .max(1);
    let mut out = Vec::with_capacity(MAX_BURST_PARTICLES);
    for (k, cell) in cells.iter().enumerate().step_by(step) {
        #[allow(clippy::cast_precision_loss)]
        let (cx, cy) = (cell.x as f32 + 0.5, cell.y as f32 + 0.5);
        // Far cells of a huge area all flare together at the end rather than never.
        let delay = ((cx - from.x).hypot(cy - from.y) / front).min(BURST_SECS - life);
        let a = (age - delay) / life;
        if !(0.0..1.0).contains(&a) {
            continue;
        }
        #[allow(clippy::cast_possible_truncation)]
        let mut fx = Fx {
            out: &mut out,
            seed: seed.wrapping_mul(7919).wrapping_add(k as u32),
            cx,
            cy,
            t: age,
        };
        fx.flare(burst, a, angle);
    }
    out.truncate(MAX_BURST_PARTICLES);
    out
}

/// Turns particles about the effect's middle by its rotation, clockwise on screen.
fn turn(out: &mut [Particle], rotation: Rotation, cx: f32, cy: f32) {
    let turns = rotation.quarter_turns();
    if turns == 0 {
        return;
    }
    for p in out {
        let (mut dx, mut dy) = (p.x - cx, p.y - cy);
        for _ in 0..turns {
            // y grows downwards, so (dx, dy) -> (-dy, dx) is clockwise on screen.
            (dx, dy) = (-dy, dx);
        }
        p.x = cx + dx;
        p.y = cy + dy;
        p.angle -= std::f32::consts::FRAC_PI_2 * f32::from(turns);
    }
}

/// A number from 0 to 1 that depends only on the seed and the index.
fn noise(seed: u32, i: u32) -> f32 {
    let mut x = u64::from(seed).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ u64::from(i);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    #[allow(clippy::cast_precision_loss)]
    let unit = (x >> 40) as f32 / (1u64 << 24) as f32;
    unit
}

/// The particle maker for one effect at one moment.
struct Fx<'a> {
    out: &'a mut Vec<Particle>,
    seed: u32,
    cx: f32,
    cy: f32,
    t: f32,
}

impl Fx<'_> {
    fn rnd(&self, i: u32, salt: u32) -> f32 {
        noise(self.seed, i.wrapping_mul(16).wrapping_add(salt))
    }

    /// Age from 0 to 1 within a repeating life of `life` seconds, offset per particle.
    fn age(&self, i: u32, life: f32) -> f32 {
        (self.t / life + self.rnd(i, 0)).fract()
    }

    #[allow(clippy::too_many_arguments)]
    fn push(&mut self, look: Look, x: f32, y: f32, size: f32, alpha: f32, angle: f32, phase: f32) {
        self.out.push(Particle {
            look,
            x,
            y,
            size,
            alpha: alpha.clamp(0.0, 1.0),
            angle,
            phase: phase.clamp(0.0, 1.0),
        });
    }

    /// Light that breathes: a few sines of different speeds never repeat in step.
    fn flicker(&self) -> f32 {
        let s = self.rnd(99, 1) * 10.0;
        let t = self.t + s;
        0.5 + 0.22 * (t * 7.3).sin() + 0.16 * (t * 13.1).sin() + 0.12 * (t * 2.9).sin()
    }

    fn glow(&mut self, size: f32, alpha: f32) {
        let f = self.flicker();
        let (cx, cy) = (self.cx, self.cy);
        self.push(
            Look::Glow,
            cx,
            cy,
            size * (0.92 + 0.12 * f),
            alpha * (0.75 + 0.4 * f),
            0.0,
            f,
        );
    }

    /// What a fire stands on, drawn first so it lies under the flames.
    fn base(&mut self, look: Look, size: f32) {
        let (cx, cy) = (self.cx, self.cy);
        self.push(look, cx, cy, size, 1.0, 0.0, 0.0);
    }

    /// A small flame that stays in place and only flickers, as behind a lantern's glass.
    fn wick(&mut self, size: f32) {
        let f = self.flicker();
        let sway = (self.t * 11.0).sin() * 0.008;
        let (cx, cy) = (self.cx, self.cy);
        self.push(
            Look::Flame,
            cx + sway,
            cy,
            size * (0.8 + 0.25 * f),
            1.0,
            sway,
            f,
        );
    }

    /// Flames born `from` cells below the fire's middle that climb `rise` cells as they
    /// shrink and fade.
    fn flames(&mut self, count: u32, size: f32, spread: f32, from: f32, rise: f32) {
        for i in 0..count {
            let life = 0.55 + 0.35 * self.rnd(i, 2);
            let a = self.age(i, life);
            let offset = (self.rnd(i, 3) - 0.5) * spread;
            let sway = (self.t * 9.0 + self.rnd(i, 4) * 6.0).sin() * 0.04;
            let x = self.cx + offset * (1.0 - a * 0.5) + sway;
            let y = self.cy + from - a * rise;
            let grow = (a * 6.0).min(1.0);
            self.push(
                Look::Flame,
                x,
                y,
                size * (1.0 - a * 0.65) * grow,
                1.0 - a * a,
                sway * 3.0,
                a,
            );
        }
    }

    fn sparks(&mut self, count: u32) {
        for i in 0..count {
            let life = 1.1 + 0.9 * self.rnd(i + 50, 2);
            let a = self.age(i + 50, life);
            let drift = (self.rnd(i + 50, 3) - 0.5) * 1.2;
            let wobble = (self.t * 5.0 + self.rnd(i + 50, 4) * 6.0).sin() * 0.12 * a;
            let x = self.cx + drift * a + wobble;
            let y = self.cy - 0.2 - a * 1.6;
            self.push(Look::Spark, x, y, 0.07, (1.0 - a) * 1.2, 0.0, a);
        }
    }

    fn smoke(&mut self, count: u32, rise: f32, alpha: f32) {
        for i in 0..count {
            let life = 4.0 + 2.0 * self.rnd(i + 100, 2);
            let a = self.age(i + 100, life);
            let drift = 0.9 * a * a + (self.rnd(i + 100, 3) - 0.5) * 0.5 * a;
            let curl = (self.t * 0.9 + self.rnd(i + 100, 4) * 6.0).sin() * 0.15 * a;
            let x = self.cx + drift + curl;
            let y = self.cy - 0.3 - a * rise;
            let fade_in = (a * 6.0).min(1.0);
            let size = 0.45 + 1.1 * a;
            let spin = self.rnd(i + 100, 5) * 6.0 + a * 1.5;
            self.push(Look::Puff, x, y, size, alpha * fade_in * (1.0 - a), spin, a);
        }
    }

    /// One cell of a spell's flash, `a` from 0 (just reached) to 1 (over).
    fn flare(&mut self, burst: Burst, a: f32, angle: f32) {
        let fade = 1.0 - a;
        let pop = 0.2 + 0.8 * (a * 8.0).min(1.0);
        let swell = (std::f32::consts::PI * a).sin();
        let (cx, cy) = (self.cx, self.cy);
        let jitter = |fx: &Self, i: u32| ((fx.rnd(i, 6) - 0.5) * 0.5, (fx.rnd(i, 7) - 0.5) * 0.5);
        match burst {
            Burst::None => {}
            Burst::Fire => {
                let glow = 2.6 * (0.5 + 0.7 * a);
                self.push(Look::Glow, cx, cy, glow, fade * pop, 0.0, a);
                for i in 0..3 {
                    let (dx, dy) = jitter(self, i);
                    let size = 0.95 * (1.0 - a * 0.5) * pop;
                    let y = cy + dy - a * 0.8;
                    self.push(Look::Flame, cx + dx * 1.4, y, size, fade, dx, a);
                }
                let (dx, _) = jitter(self, 3);
                let y = cy - 0.2 - a * 1.6;
                self.push(Look::Spark, cx + dx * 2.0, y, 0.1, fade, 0.0, a);
            }
            Burst::Frost => {
                let (dx, dy) = jitter(self, 0);
                let spin = self.rnd(0, 8) * 6.0 + a * 1.5;
                self.push(Look::Frost, cx + dx, cy + dy, 0.8 * pop, fade, spin, a);
                let size = 0.8 + 0.6 * a;
                self.push(Look::Puff, cx, cy, size, 0.35 * fade * pop, spin, a);
            }
            Burst::Lightning => {
                // All bolts flicker together, as one stroke does.
                let on = if (self.t * 12.0).fract() < 0.6 {
                    1.0
                } else {
                    0.25
                };
                let turn = -angle + (self.rnd(0, 6) - 0.5) * 0.3;
                self.push(Look::Bolt, cx, cy, 1.6, fade.sqrt() * on, turn, a);
                let (dx, dy) = jitter(self, 1);
                self.push(Look::Spark, cx + dx, cy + dy, 0.1, fade * on, 0.0, a);
            }
            Burst::Thunder => {
                self.push(Look::Ring, cx, cy, 0.3 + 1.6 * a, fade, 0.0, a);
                let (dx, dy) = jitter(self, 0);
                self.push(
                    Look::Puff,
                    cx + dx,
                    cy + dy,
                    0.6 + 0.8 * a,
                    0.3 * fade,
                    a,
                    a,
                );
            }
            Burst::Force => self.push(Look::Ring, cx, cy, 0.9, 0.6 * swell, 0.0, a),
            Burst::Wind => {
                let (ux, uy) = (angle.cos(), angle.sin());
                let along = (a - 0.5) * 1.6;
                let (dx, dy) = jitter(self, 0);
                self.push(
                    Look::Streak,
                    cx + ux * along - uy * dy,
                    cy + uy * along + ux * dy,
                    0.9,
                    0.7 * swell,
                    -angle,
                    a,
                );
                let along = (a - 0.3) * 1.4;
                let hop = (a * 9.0 + self.rnd(1, 4) * 6.0).sin() * 0.25;
                self.push(
                    Look::Leaf,
                    cx + ux * along - uy * (dx + hop),
                    cy + uy * along + ux * (dx + hop),
                    0.4,
                    swell,
                    a * 8.0 + self.rnd(1, 5) * 6.0,
                    a,
                );
            }
            Burst::Radiant => {
                self.push(Look::Glow, cx, cy, 1.2, 0.5 * fade * pop, 0.0, a);
                for i in 0..2 {
                    let (dx, dy) = jitter(self, i);
                    let y = cy + dy - a * 0.9;
                    self.push(Look::Spark, cx + dx * 1.5, y, 0.09, fade * pop, 0.0, a);
                }
            }
        }
    }

    fn flies(&mut self, count: u32) {
        for i in 0..count {
            let (w1, w2) = (
                2.0 + 3.0 * self.rnd(i + 200, 1),
                2.5 + 3.5 * self.rnd(i + 200, 2),
            );
            let (p1, p2) = (self.rnd(i + 200, 3) * 6.3, self.rnd(i + 200, 4) * 6.3);
            let r = 0.25 + 0.55 * self.rnd(i + 200, 5);
            let jitter = (self.t * 23.0 + p1).sin() * 0.04;
            let dx = r * (w1 * self.t + p1).sin() + jitter;
            let dy = r * 0.8 * (w2 * self.t + p2).sin();
            let (vx, vy) = (
                r * w1 * (w1 * self.t + p1).cos(),
                r * 0.8 * w2 * (w2 * self.t + p2).cos(),
            );
            let wing = 0.5 + 0.5 * (self.t * 60.0 + p2).sin();
            let (x, y) = (self.cx + dx, self.cy + dy);
            self.push(Look::Fly, x, y, 0.2, 1.0, vy.atan2(vx), wing);
        }
    }

    #[allow(clippy::cast_precision_loss)]
    fn birds(&mut self, count: u32) {
        const SPAN: f32 = 28.0;
        const SPEED: f32 = 2.6;
        let heading = self.rnd(300, 1) * std::f32::consts::TAU;
        let (dx, dy) = (heading.cos(), heading.sin());
        let a = (self.t * SPEED / SPAN + self.rnd(300, 2)).fract();
        let fade = ((a * 8.0).min(1.0)).min((1.0 - a) * 8.0);
        for i in 0..count {
            // A loose V: the leader in front, the others behind on either side.
            let rank = (i as f32 / 2.0).ceil();
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let back = rank * 1.1;
            let wide = side * rank * 0.9;
            let along = (a - 0.5) * SPAN - back;
            let bob = (self.t * 1.3 + i as f32).sin() * 0.15;
            let x = self.cx + dx * along - dy * (wide + bob);
            let y = self.cy + dy * along + dx * (wide + bob);
            let flap = 0.5 + 0.5 * (self.t * 7.0 + i as f32 * 1.7).sin();
            let angle = -heading;
            self.push(
                Look::BirdShadow,
                x + 0.9,
                y + 1.4,
                1.0,
                0.4 * fade,
                angle,
                flap,
            );
            self.push(Look::Bird, x, y, 1.1, fade, angle, flap);
        }
    }

    fn wind(&mut self, streaks: u32, leaves: u32) {
        const HALF_W: f32 = 4.5;
        const HALF_H: f32 = 2.5;
        for i in 0..streaks {
            let speed = 3.0 + 2.0 * self.rnd(i + 400, 1);
            let a = (self.t * speed / (2.0 * HALF_W) + self.rnd(i + 400, 2)).fract();
            let lane = (self.rnd(i + 400, 3) - 0.5) * 2.0 * HALF_H;
            let wave = (self.t * 2.0 + a * 6.0).sin() * 0.12;
            let fade = (a * 5.0).min(1.0).min((1.0 - a) * 5.0);
            let x = self.cx - HALF_W + a * 2.0 * HALF_W;
            self.push(
                Look::Streak,
                x,
                self.cy + lane + wave,
                1.1,
                0.55 * fade,
                0.0,
                a,
            );
        }
        for i in 0..leaves {
            let speed = 2.0 + 1.5 * self.rnd(i + 500, 1);
            let a = (self.t * speed / (2.0 * HALF_W) + self.rnd(i + 500, 2)).fract();
            let lane = (self.rnd(i + 500, 3) - 0.5) * 2.0 * (HALF_H - 0.5);
            let hop = (self.t * 3.0 + self.rnd(i + 500, 4) * 6.0).sin() * 0.35;
            let fade = (a * 6.0).min(1.0).min((1.0 - a) * 6.0);
            let x = self.cx - HALF_W + a * 2.0 * HALF_W;
            let spin = self.t * (3.0 + 3.0 * self.rnd(i + 500, 5));
            self.push(Look::Leaf, x, self.cy + lane + hop, 0.5, fade, spin, a);
        }
    }
}

/// The clock effects run on: seconds since start, wrapped every hour so `f32` stays
/// precise in a long evening's game.
#[must_use]
pub fn effect_clock(secs: f64) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let t = secs.rem_euclid(3600.0) as f32;
    t
}

/// How far a flowing texture has moved at `t` seconds, in pixels of a tile `width` × `height`,
/// always less than one tile.
#[must_use]
pub fn flow_offset(t: f32, width: u32, height: u32) -> (u32, u32) {
    let (width, height) = (width.max(1), height.max(1));
    // Slow drift with a gentle sideways sway: about 10 px a second along, a few across.
    let along = f64::from(t) * 10.0;
    let across = f64::from(t) * 3.0 + (f64::from(t) * 0.7).sin() * 6.0;
    let wrap = |v: f64, side: u32| {
        let v = v.rem_euclid(f64::from(side));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let px = v as u32;
        px.min(side - 1)
    };
    (wrap(along, width), wrap(across, height))
}

#[cfg(test)]
#[allow(clippy::cast_precision_loss)]
mod tests {
    use super::*;
    use crate::effects::EffectId;
    use crate::spells::{Burst, Point};

    fn effect(kind: EffectKind) -> PlacedEffect {
        PlacedEffect {
            id: EffectId(7),
            kind,
            pos: CellPos::new(10, 10),
            rotation: Rotation::R0,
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
    fn each_fire_stands_on_its_own_base() {
        for (kind, base) in [
            (EffectKind::Campfire, Look::FirePit),
            (EffectKind::Fireplace, Look::Hearth),
            (EffectKind::Lamp, Look::Lantern),
        ] {
            for t in times() {
                let bases = of(kind, base, t);
                assert_eq!(bases.len(), 1, "{kind:?}");
                let b = bases[0];
                assert!((b.x - CX).abs() < 0.01 && (b.y - CY).abs() < 0.01, "{b:?}");
                assert!((b.alpha - 1.0).abs() < f32::EPSILON, "{kind:?}");
                // The base comes first, so the app draws it under the fire.
                assert_eq!(particles(&effect(kind), t)[0].look, base, "{kind:?}");
            }
        }
        let pit = of(EffectKind::Campfire, Look::FirePit, 0.0)[0].size;
        let hearth = of(EffectKind::Fireplace, Look::Hearth, 0.0)[0].size;
        let lantern = of(EffectKind::Lamp, Look::Lantern, 0.0)[0].size;
        assert!(lantern < 0.7, "a lamp is small: {lantern}");
        assert!(
            pit > lantern && hearth > pit,
            "{lantern} < {pit} < {hearth}"
        );
        for base in [Look::FirePit, Look::Hearth, Look::Lantern] {
            for kind in [
                EffectKind::Smoke,
                EffectKind::Flies,
                EffectKind::Birds,
                EffectKind::Wind,
            ] {
                assert!(of(kind, base, 1.0).is_empty(), "{kind:?} {base:?}");
            }
        }
    }

    #[test]
    fn a_lamp_flame_stays_inside_the_lantern() {
        for t in times() {
            let lantern = of(EffectKind::Lamp, Look::Lantern, t)[0];
            for f in of(EffectKind::Lamp, Look::Flame, t) {
                let off = ((f.x - CX).powi(2) + (f.y - CY).powi(2)).sqrt();
                assert!(off + f.size / 2.0 <= lantern.size / 2.0, "{f:?}");
            }
        }
    }

    #[test]
    fn a_fireplace_burns_inside_its_hearth() {
        for t in times() {
            let hearth = of(EffectKind::Fireplace, Look::Hearth, t)[0];
            for f in of(EffectKind::Fireplace, Look::Flame, t) {
                assert!((f.x - CX).abs() < hearth.size * 0.35, "{f:?}");
                assert!((f.y - CY).abs() < hearth.size * 0.3, "{f:?}");
                // In the firebox at the back of the hearth, not on the stones in front.
                assert!(f.y < CY, "{f:?}");
            }
        }
    }

    #[test]
    fn a_turned_fireplace_burns_against_its_new_wall() {
        let mut turned = effect(EffectKind::Fireplace);
        turned.rotation = Rotation::R90;
        for t in times() {
            let ps = particles(&turned, t);
            let hearth = ps.iter().find(|p| p.look == Look::Hearth).unwrap();
            // Clockwise on screen is a negative counterclockwise angle.
            assert!((hearth.angle + std::f32::consts::FRAC_PI_2).abs() < 1e-4);
            for f in ps.iter().filter(|p| p.look == Look::Flame) {
                assert!(f.x > CX, "the back wall is now on the right: {f:?}");
                assert!((f.y - CY).abs() < 0.6, "{f:?}");
            }
        }
        // Unturned effects are exactly as before.
        let mut same = effect(EffectKind::Campfire);
        same.rotation = Rotation::R0;
        assert_eq!(
            particles(&same, 1.0),
            particles(&effect(EffectKind::Campfire), 1.0)
        );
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
    fn a_wall_of_fire_burns_along_its_whole_length() {
        let wall: Vec<CellPos> = (2..14).map(|x| CellPos::new(x, 5)).collect();
        for t in times() {
            let ps = spell_particles(Lasting::Fire, &wall, 3, t);
            assert!(ps.len() <= MAX_SPELL_PARTICLES);
            for cell in &wall {
                #[allow(clippy::cast_precision_loss)]
                let (cx, cy) = (cell.x as f32 + 0.5, cell.y as f32 + 0.5);
                assert!(
                    ps.iter().any(|p| p.look == Look::Flame
                        && (p.x - cx).abs() <= 0.6
                        && (p.y - cy).abs() <= 1.0),
                    "{cell:?} at {t}"
                );
            }
        }
        assert_eq!(
            spell_particles(Lasting::Fire, &wall, 3, 1.5),
            spell_particles(Lasting::Fire, &wall, 3, 1.5),
            "the same at the same moment"
        );
    }

    #[test]
    fn clouds_and_darkness_billow_and_the_rest_stay_still() {
        let big: Vec<CellPos> = (0..40)
            .flat_map(|y| (0..40).map(move |x| CellPos::new(x, y)))
            .collect();
        for lasting in [Lasting::Cloud, Lasting::Darkness] {
            let ps = spell_particles(lasting, &big, 1, 2.0);
            assert!(
                !ps.is_empty() && ps.len() <= MAX_SPELL_PARTICLES,
                "{lasting:?}"
            );
            assert!(ps.iter().all(|p| p.look == Look::Puff));
        }
        for lasting in [Lasting::Instant, Lasting::Force] {
            assert_eq!(spell_particles(lasting, &big, 1, 2.0), Vec::new());
        }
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
                assert!(f.size < 0.3, "flies are small");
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
    fn the_effect_clock_stays_small_and_precise() {
        assert!((effect_clock(10.5) - 10.5).abs() < 1e-6);
        let late = effect_clock(10.0 * 3600.0 + 1.25);
        assert!((late - 1.25).abs() < 1e-3, "{late}");
        for h in [0.0, 1.0, 5.0, 40.0] {
            let t = effect_clock(h * 3600.0 + 3599.9);
            assert!((0.0..3600.0).contains(&t));
        }
    }

    #[test]
    fn flow_wraps_each_side_of_a_long_tile_on_its_own() {
        let mut beyond = false;
        for i in 0..400 {
            let (x, y) = flow_offset(i as f32 * 0.5, 512, 256);
            assert!(x < 512 && y < 256);
            beyond |= x >= 256;
        }
        assert!(beyond, "the long side uses all of its length");
    }

    #[test]
    fn flow_wraps_inside_the_tile() {
        for t in times() {
            let (x, y) = flow_offset(t * 10.0, 256, 256);
            assert!(x < 256 && y < 256);
        }
        assert_ne!(
            flow_offset(0.0, 256, 256),
            flow_offset(2.0, 256, 256),
            "water flows"
        );
    }

    // Bursts: the flash of a spell as it is cast.

    const FROM: Point = Point::new(20.5, 20.5);

    fn square(r: u32) -> Vec<CellPos> {
        (20 - r..=20 + r)
            .flat_map(|y| (20 - r..=20 + r).map(move |x| CellPos::new(x, y)))
            .collect()
    }

    fn burst(kind: Burst, age: f32) -> Vec<Particle> {
        burst_particles(kind, &square(6), FROM, 0.0, 3, age)
    }

    fn ages() -> impl Iterator<Item = f32> {
        (0..40).map(|i| i as f32 * BURST_SECS / 40.0)
    }

    #[test]
    fn a_burst_is_bounded_and_sane() {
        for kind in Burst::ALL {
            for age in ages() {
                let ps = burst(kind, age);
                assert!(ps.len() <= MAX_BURST_PARTICLES, "{kind:?}: {}", ps.len());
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
    fn every_burst_but_none_shows_and_then_is_over() {
        for kind in Burst::ALL {
            let shown = ages().any(|age| !burst(kind, age).is_empty());
            assert_eq!(shown, kind != Burst::None, "{kind:?}");
            assert!(
                burst(kind, BURST_SECS + 0.01).is_empty(),
                "{kind:?} lingers"
            );
            assert!(burst(kind, -0.1).is_empty(), "{kind:?} before the cast");
        }
    }

    #[test]
    fn a_huge_area_stays_cheap_but_flashes_all_over() {
        let cells: Vec<CellPos> = (0..60)
            .flat_map(|y| (0..60).map(move |x| CellPos::new(x, y)))
            .collect();
        let ps = burst_particles(Burst::Fire, &cells, Point::new(30.0, 30.0), 0.0, 1, 1.2);
        assert!(ps.len() <= MAX_BURST_PARTICLES);
        assert!(ps.iter().any(|p| p.x < 15.0) && ps.iter().any(|p| p.x > 45.0));
    }

    #[test]
    fn the_front_spreads_from_where_the_spell_starts() {
        let far = |ps: &[Particle]| {
            ps.iter()
                .map(|p| ((p.x - FROM.x).powi(2) + (p.y - FROM.y).powi(2)).sqrt())
                .fold(0.0_f32, f32::max)
        };
        let early = burst(Burst::Fire, 0.05);
        assert_ne!(early.len(), 0);
        assert!(far(&early) < 2.5, "early front at {}", far(&early));
        assert!(far(&burst(Burst::Fire, 0.6)) > 4.0);
    }

    #[test]
    fn every_burst_looks_like_its_magic() {
        let has =
            |kind: Burst, look: Look| ages().any(|a| burst(kind, a).iter().any(|p| p.look == look));
        assert!(has(Burst::Fire, Look::Flame) && has(Burst::Fire, Look::Glow));
        assert!(has(Burst::Frost, Look::Frost));
        assert!(has(Burst::Lightning, Look::Bolt));
        assert!(has(Burst::Thunder, Look::Ring));
        assert!(has(Burst::Force, Look::Ring));
        assert!(has(Burst::Wind, Look::Streak) && has(Burst::Wind, Look::Leaf));
        assert!(has(Burst::Radiant, Look::Spark));
    }

    #[test]
    fn lightning_lies_along_the_line_and_flickers() {
        let line: Vec<CellPos> = (20..40).map(|x| CellPos::new(x, 20)).collect();
        let bolts = |age: f32| {
            burst_particles(Burst::Lightning, &line, FROM, 0.4, 1, age)
                .into_iter()
                .filter(|p| p.look == Look::Bolt)
                .collect::<Vec<_>>()
        };
        let all: Vec<Particle> = ages().flat_map(bolts).collect();
        assert_ne!(all.len(), 0);
        // The aim is clockwise on screen (y goes down), a particle turns counterclockwise.
        for p in &all {
            assert!((p.angle + 0.4).abs() < 0.35, "bolt turned {}", p.angle);
        }
        let brightness: Vec<f32> = ages()
            .map(|a| bolts(a).iter().map(|p| p.alpha).sum::<f32>())
            .collect();
        let dips = brightness.windows(2).filter(|w| w[1] < w[0]).count();
        let rises = brightness.windows(2).filter(|w| w[1] > w[0]).count();
        assert!(dips >= 2 && rises >= 2, "a bolt flickers: {brightness:?}");
    }

    #[test]
    fn wind_blows_where_the_spell_points() {
        let mean_x = |age: f32| {
            let ps: Vec<Particle> = burst_particles(Burst::Wind, &square(3), FROM, 0.0, 2, age)
                .into_iter()
                .filter(|p| p.look == Look::Streak)
                .collect();
            ps.iter().map(|p| p.x).sum::<f32>() / ps.len().max(1) as f32
        };
        // Pointing right: the streaks go right as the gust passes.
        assert!(mean_x(0.7) > mean_x(0.3));
    }

    #[test]
    fn smoke_crossing_a_roof_edge_stays_on_the_visible_side() {
        let mut smoke = Particle {
            look: Look::Puff,
            x: 3.75,
            y: 4.5,
            size: 2.0,
            alpha: 1.0,
            angle: std::f32::consts::FRAC_PI_4,
            phase: 0.0,
        };
        let open = |cell: CellPos| cell.x < 4;
        assert!(smoke.fit_visible_cells(1.0, open));
        let half_width = smoke.size / std::f32::consts::SQRT_2;
        assert!(smoke.x + half_width <= 4.0);
        smoke.x = 4.1;
        assert!(!smoke.fit_visible_cells(1.0, open));
    }

    #[test]
    fn same_burst_same_picture() {
        assert_eq!(burst(Burst::Frost, 0.5), burst(Burst::Frost, 0.5));
        assert_ne!(burst(Burst::Frost, 0.5), burst(Burst::Frost, 0.6));
    }
}
