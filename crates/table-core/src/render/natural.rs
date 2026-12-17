//! Texture space for a natural covering and its visible neighbours. The
//! gameplay footprint stays discrete. Only the final RGBA pixels are affected.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
use super::{FloorProfile, RoofTile};
use crate::{
    grid::CellPos,
    scene::{CellKind, RoofMaterial, Scene},
    terrain_edges::{ease, grain, noise},
};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Surface {
    Blocked,
    Ground,
    Building(FloorProfile),
    Natural(FloorProfile, RoofMaterial),
}

#[derive(Debug, PartialEq, Eq, Hash)]
pub struct NaturalPatch {
    pos: CellPos,
    material: RoofMaterial,
    surfaces: [Surface; 9],
    backing: bool,
    footprint: Footprint,
}

fn offset(pos: CellPos, i: usize) -> Option<CellPos> {
    Some(CellPos::new(
        pos.x.checked_add_signed([-1, 0, 1][i % 3])?,
        pos.y.checked_add_signed([-1, 0, 1][i / 3])?,
    ))
}

impl RoofTile {
    // Separate from at(): a soft shadow may extend onto bare outdoor ground.
    // It cannot own that cell for picking, visibility or pathfinding.
    pub fn paint_at(
        scene: &Scene,
        roof: &BTreeSet<CellPos>,
        pos: CellPos,
        visible: impl Fn(CellPos) -> bool,
    ) -> Option<(Self, Option<NaturalPatch>)> {
        let original = Self::at(scene, roof, pos, &visible);
        let neighbour = || {
            [1, 3, 5, 7, 0, 2, 6, 8].into_iter().find_map(|i| {
                let q = offset(pos, i)?;
                (roof.contains(&q)
                    && visible(q)
                    && scene.roof_material(q).natural()
                    && !scene.explicit_roof(q))
                .then_some(q)
            })
        };
        let bare = |q| {
            scene
                .terrain_cell(q)
                .is_some_and(|c| c.kind == CellKind::Void)
                && !scene.roof_cells().contains(&q)
                && !scene.cut_roof(q)
                && !scene.balcony().contains_key(&q)
        };
        // Keep the original building's sample, slopes and silhouette. Only
        // the small visible contact strip borrows the neighbour's relief.
        let (tile, owner) = if let Some(tile) = original {
            if scene.explicit_roof(tile.source) {
                return Some((tile, None));
            }
            if scene.roof_material(tile.source).natural() {
                (tile, tile.source)
            } else if tile.source == pos
                && let Some(q) = neighbour()
            {
                (tile, q)
            } else {
                return Some((tile, None));
            }
        } else {
            if roof.is_empty() || !visible(pos) || !bare(pos) {
                return None;
            }
            let owner = neighbour()?;
            if scene.object_at(pos).is_some() {
                return None;
            }
            (
                Self {
                    profile: FloorProfile::Empty,
                    ..Self::full(owner)
                },
                owner,
            )
        };
        let surfaces = std::array::from_fn(|i| {
            let Some(q) = offset(pos, i).filter(|&q| scene.grid().contains(q) && visible(q)) else {
                return Surface::Blocked;
            };
            if let Some(t) = Self::shape(scene, roof, q, &visible) {
                if scene.roof_material(t.source).natural() {
                    Surface::Natural(t.profile, scene.roof_material(t.source))
                } else {
                    Surface::Building(t.profile)
                }
            } else if bare(q) && scene.object_at(q).is_none() {
                Surface::Ground
            } else {
                Surface::Blocked
            }
        });
        let patch = NaturalPatch {
            pos,
            material: scene.roof_material(owner),
            footprint: if scene.roof_material(owner) == RoofMaterial::Grass {
                Footprint::default()
            } else {
                Footprint::new(pos, |q| {
                    roof.contains(&q) && visible(q) && scene.roof_material(q).natural()
                })
            },
            surfaces,
            backing: tile.source != pos || tile.ground.is_some(),
        };
        Some((tile, Some(patch)))
    }
}

// Signed distance at 16 samples per cell. A one-cell apron on every side
// keeps the falloff continuous at diagonal corners and clipped overhangs.
const N: usize = 16;
const W: usize = N * 3;

struct Field {
    values: Vec<f32>,
}

impl Field {
    fn new(seeds: impl Fn(usize) -> bool) -> Self {
        let mut a: Vec<_> = (0..W * W)
            .map(|i| if seeds(i) { 0.0_f32 } else { W as f32 })
            .collect();
        // Two chamfer sweeps. Only the centre cell is ever sampled.
        for _ in 0..2 {
            for i in W + 1..W * W - 1 {
                a[i] = a[i]
                    .min(a[i - 1].min(a[i - W]) + 1.)
                    .min(a[i - W - 1].min(a[i - W + 1]) + std::f32::consts::SQRT_2);
            }
            a.reverse();
        }
        Self { values: a }
    }

    fn at(&self, x: f32, y: f32) -> f32 {
        let (x, y) = ((1. + x) * N as f32 - 0.5, (1. + y) * N as f32 - 0.5);
        let i = (y as usize) * W + x as usize;
        let row = |j: usize| self.values[j] * (1. - x.fract()) + self.values[j + 1] * x.fract();
        (row(i) * (1. - y.fract()) + row(i + W) * y.fract()) / N as f32
    }
}

struct Relief {
    ground: Field,
    cover: Field,
    building: Field,
}

impl Relief {
    fn new(surfaces: &[Surface; 9]) -> Self {
        let samples: Vec<_> = (0..W * W)
            .map(|i| {
                let (x, y) = (i % W, i / W);
                let uv = [x, y].map(|p| ((p % N) as f32 + 0.5) / N as f32);
                match surfaces[y / N * 3 + x / N] {
                    Surface::Ground => 0,
                    Surface::Natural(p, _) => u8::from(p.contains(uv)),
                    Surface::Building(p) if p.contains(uv) => 2,
                    _ => 3,
                }
            })
            .collect();
        Self {
            ground: Field::new(|i| samples[i] == 0),
            cover: Field::new(|i| samples[i] == 1),
            building: Field::new(|i| samples[i] == 2),
        }
    }
    // Darken the original shingles beneath the lip. The penumbra stops
    // within this tile. Only the colour changes, never the roof coverage.
    fn overhang(
        &self,
        pixel: &mut [u8; 4],
        [u, v]: [f32; 2],
        [x, y]: [f32; 2],
        broken: f32,
    ) -> f32 {
        let reach =
            (0.29 + 0.42 * noise(x * 0.94 + 11., y * 0.94) + 1.38 * broken).clamp(0.12, 0.54);
        let bank = reach - self.cover.at(u, v);
        let shade = 1. - 0.54 * ease((bank + 0.31) / 0.29);
        for value in &mut pixel[..3] {
            *value = (f32::from(*value) * shade).round() as u8;
        }
        ease((bank + 0.105) / 0.20)
    }

    fn distance(&self, x: f32, y: f32) -> f32 {
        let cover = self.cover.at(x, y);
        let d = self.ground.at(x, y) - cover;
        let bank = d - d.signum() * d.abs().min(1. / N as f32) * 0.5;
        // Do not feather back into bare earth at a roof contact. Taper
        // around the two ends using distances to both visible silhouettes.
        // Keep the inner half cell at full depth, then ease back into
        // the normal bank. A linear fade creates a second shaded groove.
        let support = ease((0.96 - self.building.at(x, y)) / 0.46);
        let joint = 0.94 * support - 2.1 * cover;
        bank.max(joint)
    }
}

// Eleven rows of visible natural cells. Include a four-cell apron on both
// sides of the spline support. A neighbour reconstructs the same heights
// and derivatives at the shared edge. The mask is part of the sprite key.
#[derive(Debug, Default, PartialEq, Eq, Hash)]
struct Footprint([u16; 11]);

impl Footprint {
    fn new(pos: CellPos, covers: impl Fn(CellPos) -> bool) -> Self {
        let mut rows = [0; 11];
        for y in 0..11_u8 {
            let Some(row) = pos.y.checked_add_signed(i32::from(y) - 5) else {
                continue;
            };
            for x in 0..11_u8 {
                if let Some(col) = pos.x.checked_add_signed(i32::from(x) - 5)
                    && covers(CellPos::new(col, row))
                {
                    rows[usize::from(y)] |= 1 << x;
                }
            }
        }
        Self(rows)
    }

    fn heights(&self) -> Heights {
        let mut knots = [[4.; 4]; 4];
        for (j, row) in knots.iter_mut().enumerate() {
            for (i, height) in row.iter_mut().enumerate() {
                let mut nearest = 16_f32;
                for (y, mask) in self.0.iter().enumerate() {
                    let dy = y as f32 - 3.5 - j as f32;
                    if dy * dy >= nearest {
                        continue;
                    }
                    for x in 0..11 {
                        if mask & (1 << x) == 0 {
                            let dx = x as f32 - 3.5 - i as f32;
                            nearest = nearest.min(dx * dx + dy * dy);
                        }
                    }
                }
                *height = nearest.sqrt() - 0.5;
            }
        }
        Heights(knots)
    }
}

struct Heights([[f32; 4]; 4]);

impl Heights {
    // Cubic B-spline with a continuous normal across cell boundaries.
    fn at(&self, u: f32, v: f32) -> f32 {
        let spline = |t: f32, [a, b, c, d]: [f32; 4]| {
            let s = 1. - t;
            (a * s * s * s
                + b * (4. - 6. * t * t + 3. * t * t * t)
                + c * (4. - 6. * s * s + 3. * s * s * s)
                + d * t * t * t)
                / 6.
        };
        spline(v, self.0.map(|row| spline(u, row)))
    }

    fn elevation(&self, u: f32, v: f32, x: f32, y: f32, rock: bool) -> f32 {
        let height = self.at(u, v);
        let across = x * 0.83 + y * 0.56;
        let along = y * 0.83 - x * 0.56;
        let scale = ease(height / 1.6);
        if rock {
            // Fold successive octaves along a warped ridge. The amplitudes
            // taper at the foot, leaving a continuous bank at the entrance.
            let warp = noise(across * 1.1, along * 1.1);
            let ridge = |a: f32, b: f32| 0.2 - noise(a, b).abs();
            let crags = 1.25 * ridge(across * 0.72 + warp * 0.48, along * 0.54)
                + 0.57 * ridge(x * 1.45, y * 1.27 + warp)
                + 0.24 * ridge(along * 3.5, across * 2.7)
                + 0.10 * ridge(x * 6.3, y * 5.5);
            height + (0.56 + 0.72 * scale) * crags
        } else {
            let wind = 0.54 * noise(across * 0.83, along * 0.46) + 0.24 * noise(x * 1.23, y * 0.84);
            height + (0.75 + scale) * wind
        }
    }

    fn slope(&self, uv: [f32; 2], world: [f32; 2], rock: bool) -> (f32, f32) {
        let [u, v] = uv;
        let [x, y] = world;
        let sample = |a, b| self.elevation(u + a, v + b, x + a, y + b, rock);
        let step = if rock { 0.022 } else { 0.04 };
        let dx = (sample(step, 0.) - sample(-step, 0.)) / (2. * step);
        let dy = (sample(0., step) - sample(0., -step)) / (2. * step);
        let light = (0.56 * dx + 0.66 * dy + 0.51) / (1. + dx * dx + dy * dy).sqrt();
        (self.at(u, v), light)
    }
}

// Scatter trees in map coordinates. Pick the highest overlapping crown,
// with smaller sunlit leaf clusters on the upper-left faces of its branches.
fn canopy(x: f32, y: f32, leaves: f32, detail: f32) -> (f32, [f32; 3]) {
    let u = 0.92 * x + 0.28 * y + 0.2 * leaves + 0.075 * detail;
    let v = 0.92 * y - 0.28 * x + 0.18 * noise(x * 5.2 + 48., y * 5.2) - 0.075 * detail;
    let mut top = -1.;
    let mut light = 0.;
    let mut variety = 0.;
    for j in -1..=1 {
        for i in -1..=1 {
            let col = u.floor() as i32 + i;
            let row = v.floor() as i32 + j;
            let seed = grain(col + 85, row);
            let radius = 0.49 + seed * 0.28;
            let dx = (u - (col as f32 + 0.18 + 0.64 * grain(col, row))) / radius;
            let dy = (v - (row as f32 + 0.18 + 0.64 * grain(col, row + 363))) / radius;
            let height = 1. - dx * dx - dy * dy + 0.26 * leaves + 0.2 * detail + 0.15 * seed;
            if height > top {
                top = height;
                light = -dx * 0.86 - dy * 0.50;
                variety = grain(col + 62, row);
            }
        }
    }
    let lit = ease((top + 0.39 * light + 0.05) * 0.92);
    let highlight = (leaves * 45. + detail * 50.) * (0.3 + lit);
    let palette = [
        39. + 38. * variety + 48. * lit,
        70. + 23. * variety + 45. * lit,
        46. + 9. * lit,
    ];
    (highlight + lit * 32. - 41., palette)
}

struct Grain {
    broken: f32,
    broad: f32,
    clumps: f32,
    grainy: f32,
    fleck: f32,
    noise_tone: f32,
}

impl Grain {
    fn at(x: f32, y: f32) -> Self {
        let broad = noise(x * 1.45, y * 1.45);
        let clumps = noise(x * 5.2, y * 5.2);
        let grainy = noise(x * 19., y * 19.);
        let fleck = grain((x * 64.) as i32, (y * 64.) as i32) - 0.5;
        let broken = 0.17 * broad + 0.12 * clumps + 0.081 * grainy + 0.035 * fleck;

        Self {
            broad,
            clumps,
            grainy,
            fleck,
            broken,
            noise_tone: broad * 26. + clumps * 19. + grainy * 19. + fleck * 17.,
        }
    }
}

impl NaturalPatch {
    fn finish(
        &self,
        heights: &Heights,
        [u, v]: [f32; 2],
        [x, y]: [f32; 2],
        grain: &Grain,
    ) -> (f32, [f32; 3], f32) {
        let Grain {
            broad,
            clumps,
            grainy,
            fleck,
            noise_tone,
            ..
        } = *grain;
        let rock = self.material == RoofMaterial::Rock;
        if self.material == RoofMaterial::Grass {
            let (tone, tint) = canopy(x, y, clumps, grainy);
            (tone + fleck * 20., tint, 0.3)
        } else {
            let (height, light) = heights.slope([u, v], [x, y], rock);
            if rock {
                let sun = (light - 0.39) * 84.;
                (
                    sun + 14. * height + noise_tone * 0.82,
                    [101. + sun * 0.12, 99., 98. - sun * 0.12],
                    0.32,
                )
            } else {
                let ripple = (height * 47. + 5. * broad + 2. * clumps).sin();
                (
                    (light - 0.44) * 70. + height * 11. + ripple * 4. + noise_tone * 0.56,
                    [173., 128., 78.],
                    0.36,
                )
            }
        }
    }

    #[must_use]
    pub const fn position(&self) -> CellPos {
        self.pos
    }

    fn join(&self, u: f32, v: f32) -> f32 {
        let edge = crate::terrain_edges::landscape(self.pos, [u, v], |[dx, dy]| {
            let slot = usize::try_from((dy + 1) * 3 + dx + 1).ok()?;
            let Surface::Natural(_, other) = self.surfaces[slot] else {
                return None;
            };
            (other != self.material).then_some(crate::terrain_edges::Sample {
                rgb: [0; 3],
                flowing: false,
            })
        });
        ease(f32::from(edge[3]) / 118.)
    }

    /// Paint into the original outdoor texture, retaining its grain. No time
    /// or camera dependent inputs, so the two maps agree at any zoom.
    pub fn paint(&self, rgba: &mut [u8], side: usize) {
        if side == 0 || side.checked_mul(side).and_then(|n| n.checked_mul(4)) != Some(rgba.len()) {
            return;
        }
        let interior = self
            .surfaces
            .iter()
            .all(|s| matches!(s, Surface::Natural(FloorProfile::Full, _)));
        let mixed = self
            .surfaces
            .iter()
            .any(|s| matches!(s, Surface::Natural(_, m) if *m != self.material));
        let building = match self.surfaces[4] {
            Surface::Building(profile) => Some(profile),
            _ => None,
        };
        let heights = self.footprint.heights();
        let relief = (!interior).then(|| Relief::new(&self.surfaces));
        let step = 1. / side as f32;
        for (i, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let u = ((i % side) as f32 + 0.5) * step;
            let v = ((i / side) as f32 + 0.5) * step;
            let (x, y) = (self.pos.x as f32 + u, self.pos.y as f32 + v);
            let (distance, shade, wall) = if let Some(field) = &relief {
                let distance = field.distance(u, v);
                let cast = field.distance(u - 0.055, v - 0.092);
                let wall = field.building.at(u, v);
                (distance, cast, wall)
            } else {
                (1., 1., 1.)
            };
            if let Some(profile) = building {
                if profile != FloorProfile::Full {
                    pixel[3] = profile.coverage(i % side, i / side, side);
                }
            } else if distance < -0.46 {
                *pixel = [0; 4];
                continue;
            }
            let grain = Grain::at(x, y);
            let broken = grain.broken;
            let depth = distance + broken;
            let rock = self.material == RoofMaterial::Rock;
            let softness = if rock { 0.26 } else { 0.44 };
            let contact = 1. - ease(wall / 0.36);
            let mut top = 1.;
            if building.is_some()
                && let Some(field) = &relief
            {
                top = field.overhang(pixel, [u, v], [x, y], broken);
                if top == 0. {
                    continue;
                }
            }
            let body = if self.backing && building.is_none() {
                ease((depth + 0.08) / softness)
            } else {
                1.
            };
            let shadow = 0.56 * ease((shade + 0.28 + broken * 0.4) / 0.34);
            let alpha = body + (1. - body) * shadow;
            if alpha < 0.002 {
                *pixel = [0; 4];
                continue;
            }
            let rim = 1. - ease((depth - 0.08) / 0.38);
            let lip = 1. - ease((depth - 0.22).abs() / 0.09);
            let (tone, palette, texture) = self.finish(&heights, [u, v], [x, y], &grain);
            let join = if mixed { self.join(u, v) } else { 0. };
            let soil = if rock { 0.14 } else { 0.72 } * rim;
            let texture = texture * (1. - contact);
            let light = (1. - 0.10 * contact) * (1. - rim * 0.29 + lip * 0.135);
            // Sprites are composited in linear light. A dark translucent
            // penumbra lies under the brighter top edge of the bank.
            let coverage = (body / alpha).sqrt();
            for k in 0..3 {
                let texel = f32::from(pixel[k]) * texture + palette[k] * (1. - texture);
                let rgb = texel * (1. - soil) + [130., 95., 58.][k] * soil + tone;
                let rgb = rgb * (1. - join) + ([124., 101., 70.][k] + grain.noise_tone) * join;
                let lit = (rgb * light).max(0.) * coverage + 12. * (1. - coverage);
                pixel[k] = (f32::from(pixel[k]) * (1. - top) + lit * top).clamp(0., 255.) as u8;
            }
            if building.is_none() {
                pixel[3] = (255. * alpha).round() as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::WallPath;

    #[test]
    fn a_shallow_recess_does_not_leave_a_second_rim_inside_the_slope() {
        let mut surfaces = [Surface::Ground; 9];
        surfaces[3] = Surface::Building(FloorProfile::Full);
        surfaces[4] = Surface::Natural(
            FloorProfile::Band {
                path: WallPath::Circle {
                    center: CellPos::new(5, 3),
                    radius: 3,
                },
                pos: CellPos::new(2, 2),
                fill_negative: true,
                fill_positive: false,
            },
            RoofMaterial::Earth,
        );
        let relief = Relief::new(&surfaces);
        // The exposed-earth falloff spans 0.44 cells. Keep it outside
        // the bridge from the eave to the shaded side of the bank.
        for step in 0..=10_u8 {
            let depth = relief.distance(f32::from(step) * 0.05, 0.5);
            assert!(depth >= 0.44, "{step}: {depth}");
        }
    }
}
