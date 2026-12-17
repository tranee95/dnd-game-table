//! Sub-cell silhouettes used only when looking at a different storey.
//! The logical roof, fog, picking and pathfinding still use whole cells.
#![allow(clippy::cast_precision_loss)]
use std::collections::BTreeSet;

use crate::{
    construction::WallTrim,
    grid::CellPos,
    scene::{Cell, CellKind, Scene, WallPath},
    walls::Masonry,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FloorProfile {
    Empty,
    Full,
    Corner(WallTrim),
    TowerJoin {
        pos: CellPos,
        center: CellPos,
        radius: u32,
        from: CellPos,
        to: CellPos,
    },
    Band {
        path: WallPath,
        pos: CellPos,
        fill_negative: bool,
        fill_positive: bool,
    },
}

fn neighbours(pos: CellPos) -> impl Iterator<Item = CellPos> {
    [
        (-1, 0),
        (1, 0),
        (0, -1),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ]
    .into_iter()
    .filter_map(move |(dx, dy)| {
        Some(CellPos::new(
            pos.x.checked_add_signed(dx)?,
            pos.y.checked_add_signed(dy)?,
        ))
    })
}

fn normal(path: WallPath, pos: CellPos, uv: [f32; 2]) -> f32 {
    match path {
        WallPath::Circle { center, radius } => {
            let x = pos.x as f32 - center.x as f32 + uv[0] - 0.5;
            let y = pos.y as f32 - center.y as f32 + uv[1] - 0.5;
            x.hypot(y) - radius as f32
        }
        WallPath::Facet { .. } | WallPath::Line { .. } | WallPath::Oval { .. } => {
            Masonry::path_uv(path, pos, uv)[1] - 0.5
        }
    }
}

fn partition(scene: &Scene, pos: CellPos) -> bool {
    scene
        .cell(pos)
        .is_some_and(|c| c.kind.is_partition() && c.kind != CellKind::Breach)
}

impl FloorProfile {
    /// Four sub-pixel samples keep the silhouette smooth at native scale.
    #[must_use]
    pub fn coverage(self, x: usize, y: usize, side: usize) -> u8 {
        let scale = (side as f32).recip();
        let mut count = 0;
        for dx in [0.25, 0.75] {
            for dy in [0.25, 0.75] {
                count +=
                    usize::from(self.contains([(x as f32 + dx) * scale, (y as f32 + dy) * scale]));
            }
        }
        [0, 64, 128, 191, 255][count]
    }

    #[must_use]
    pub fn contains(self, uv: [f32; 2]) -> bool {
        match self {
            Self::Empty => false,
            Self::Full => true,
            Self::Corner(trim) => !trim.cut(uv),
            Self::TowerJoin {
                pos,
                center,
                radius,
                from,
                to,
            } => {
                normal(WallPath::Circle { center, radius }, pos, uv) <= 0.5
                    || normal(WallPath::Line { from, to }, pos, uv).abs() <= 0.5
            }
            Self::Band {
                path,
                pos,
                fill_negative,
                fill_positive,
            } => {
                let d = normal(path, pos, uv);
                (fill_negative || d >= -0.5) && (fill_positive || d <= 0.5)
            }
        }
    }

    #[must_use]
    pub fn wall(scene: &Scene, pos: CellPos) -> Self {
        Self::shape(scene, pos, |_| true, |_| true).0
    }

    // A curve can pass through a corner of a neighbouring ground tile.
    // Never continue through a deleted wall cell or beyond a segment's end.
    fn shape(
        scene: &Scene,
        pos: CellPos,
        visible: impl Fn(CellPos) -> bool,
        eligible: impl Fn(CellPos) -> bool,
    ) -> (Self, CellPos) {
        let solid = partition(scene, pos);
        let square = if solid { Self::Full } else { Self::Empty };
        let geometry = scene.wall_geometry();
        if geometry.is_empty() {
            return (square, pos);
        }
        let source = if solid {
            pos
        } else {
            let Some(source) = neighbours(pos)
                .filter(|&q| {
                    let Some(d) = geometry.get(&q) else {
                        return false;
                    };
                    if !visible(q) || !eligible(q) {
                        return false;
                    }
                    if let WallPath::Line { from, to } = d.path {
                        if from.x == to.x || from.y == to.y {
                            return false;
                        }
                        let u = Masonry::path_uv(d.path, pos, [0.5; 2])[0];
                        if u < 0.0
                            || u > (from.x.abs_diff(to.x) as f32)
                                .hypot(from.y.abs_diff(to.y) as f32)
                        {
                            return false;
                        }
                    }
                    let distance = normal(d.path, pos, [0.5; 2]).abs();
                    distance < 1.21
                        && (distance > 0.5
                            || matches!(d.path, WallPath::Oval { .. } | WallPath::Facet { .. }))
                })
                .min_by(|a, b| {
                    let distance = |q: &CellPos| normal(geometry[q].path, pos, [0.5; 2]).abs();
                    distance(a).total_cmp(&distance(b))
                })
            else {
                return (square, pos);
            };
            source
        };
        let Some(d) = geometry.get(&source) else {
            return (square, pos);
        };
        if let WallPath::Line { from, to } = d.path
            && (from.x == to.x || from.y == to.y)
        {
            // The last straight stroke can own the common endpoint. Clip
            // its exposed corner against the diagonal meeting it there.
            if (pos == from || pos == to)
                && let Some(tip) = Self::tip(
                    scene,
                    pos,
                    if pos == from { to } else { from },
                    &visible,
                    &eligible,
                )
            {
                return (tip, pos);
            }
            return (
                WallTrim::at(scene, pos, visible).map_or(square, Self::Corner),
                pos,
            );
        }
        (
            Self::Band {
                path: d.path,
                pos,
                fill_negative: false,
                fill_positive: false,
            },
            source,
        )
    }

    fn tip(
        scene: &Scene,
        pos: CellPos,
        end: CellPos,
        visible: &impl Fn(CellPos) -> bool,
        eligible: &impl Fn(CellPos) -> bool,
    ) -> Option<Self> {
        neighbours(pos).find_map(|q| {
            let path = scene.wall_geometry().get(&q)?.path;
            let WallPath::Line { from, to } = path else {
                return None;
            };
            if from.x == to.x
                || from.y == to.y
                || !visible(q)
                || !eligible(q)
                || (pos != from && pos != to)
            {
                return None;
            }
            let other = if pos == from { to } else { from };
            if (pos.x == end.x && other.y.cmp(&pos.y) != end.y.cmp(&pos.y))
                || (pos.y == end.y && other.x.cmp(&pos.x) != end.x.cmp(&pos.x))
            {
                return None;
            }
            let negative = normal(path, end, [0.5; 2]) < 0.;
            Some(Self::Band {
                path,
                pos,
                fill_negative: negative,
                fill_positive: !negative,
            })
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RoofTile {
    /// Relative distances to the north, east, south and west eaves.
    pub slopes: [u8; 4],
    pub profile: FloorProfile,
    /// A small overhang inherits its finish and slopes from its owner.
    pub source: CellPos,
    /// Ground texture under the clipped part of a structural cell.
    pub ground: Option<Cell>,
}

impl RoofTile {
    /// The source supplies the finish. Projected edges must still sample
    /// their own map cell to continue the terrain across cell boundaries.
    #[must_use]
    pub const fn terrain_sample(&self) -> CellPos {
        match self.profile {
            FloorProfile::Band { pos, .. } => pos,
            _ => self.source,
        }
    }

    #[must_use]
    pub const fn full(source: CellPos) -> Self {
        Self {
            slopes: [0; 4],
            profile: FloorProfile::Full,
            source,
            ground: None,
        }
    }

    pub fn at(
        scene: &Scene,
        roof: &BTreeSet<CellPos>,
        pos: CellPos,
        visible: impl Fn(CellPos) -> bool,
    ) -> Option<Self> {
        let mut tile = Self::shape(scene, roof, pos, &visible)?;
        if scene.roof_material(tile.source).natural() {
            // Back an exposed wall with visible ground so the feathered rim
            // never reveals the underlying room, even at a straight edge.
            if tile.source == pos && tile.ground.is_none() && !scene.explicit_roof(pos) {
                tile.ground = neighbours(pos).find_map(|p| {
                    let cell = scene.terrain_cell(p)?;
                    (cell.kind == CellKind::Void
                        && !roof.contains(&p)
                        && visible(p)
                        && !scene.cut_roof(p)
                        && !scene.balcony().contains_key(&p))
                    .then_some(cell)
                });
            }
        } else {
            tile.slopes = roof_slopes(scene, roof, tile.source, &visible);
        }
        Some(tile)
    }

    pub(super) fn shape(
        scene: &Scene,
        roof: &BTreeSet<CellPos>,
        pos: CellPos,
        visible: impl Fn(CellPos) -> bool,
    ) -> Option<Self> {
        if !visible(pos) {
            return None;
        }
        let covered = roof.contains(&pos);
        let full = Self::full(pos);
        if covered && (scene.explicit_roof(pos) || !partition(scene, pos)) {
            return Some(full);
        }
        if !covered
            && (scene.wall_geometry().is_empty()
                || partition(scene, pos)
                || scene.cut_roof(pos)
                || scene.roof_cells().contains(&pos)
                || scene.balcony().contains_key(&pos))
        {
            return None;
        }
        let (mut profile, source) =
            FloorProfile::shape(scene, pos, &visible, |q| roof.contains(&q));
        if !covered {
            return (profile != FloorProfile::Empty).then_some(Self {
                profile,
                source,
                ..full
            });
        }
        // Where an entrance cuts an arc, its outside face can now point
        // into a covered passage. Clip only genuinely exposed eaves.
        if profile == FloorProfile::Full || joined_interior(scene, roof, pos, profile, &visible) {
            return Some(full);
        }
        // Only trim the sides facing out. The interior of the roof continues
        // across the inside edge of the wall, including at diagonal steps.
        let mut ground = None;
        let mut negative = false;
        let mut positive = false;
        for q in neighbours(pos) {
            let Some(cell) = scene.terrain_cell(q) else {
                continue;
            };
            if roof.contains(&q) || !visible(q) || cell.kind.is_partition() {
                continue;
            }
            ground.get_or_insert(cell);
            if let FloorProfile::Band { path, .. } = profile {
                let d = normal(path, q, [0.5; 2]);
                let threshold = if matches!(path, WallPath::Oval { .. } | WallPath::Facet { .. }) {
                    0.0
                } else {
                    0.5
                };
                negative |= d < -threshold;
                positive |= d > threshold;
            }
        }
        // A neighbouring building can occupy all three cells just outside
        // the arc. Keep the original eave and sample nearby exposed ground.
        if ground.is_none()
            && let FloorProfile::Band {
                path: path @ WallPath::Circle { .. },
                ..
            } = profile
        {
            positive = neighbours(pos).any(|q| {
                visible(q)
                    && normal(path, q, [0.5; 2]) > 0.5
                    && roof.contains(&q)
                    && partition(scene, q)
            });
            if positive {
                ground = Some(
                    neighbours(pos)
                        .flat_map(neighbours)
                        .find_map(|q| {
                            let cell = scene.terrain_cell(q)?;
                            (visible(q) && !roof.contains(&q) && !cell.kind.is_partition())
                                .then_some(cell)
                        })
                        .unwrap_or_default(),
                );
            }
        }
        if ground.is_none() {
            return Some(full);
        }
        if let FloorProfile::Band {
            ref mut fill_negative,
            ref mut fill_positive,
            ..
        } = profile
        {
            *fill_negative |= !negative;
            *fill_positive |= !positive;
        }
        Some(Self {
            profile: tower_join(scene, roof, profile, &visible).unwrap_or(profile),
            source,
            ground,
            ..full
        })
    }
}

// A corridor can replace part of a tower wall. Continue its eave into the
// arc cell only where the actual diagonal runs through the visible joint.
fn tower_join(
    scene: &Scene,
    roof: &BTreeSet<CellPos>,
    profile: FloorProfile,
    visible: &impl Fn(CellPos) -> bool,
) -> Option<FloorProfile> {
    let FloorProfile::Band {
        path: WallPath::Circle { center, radius },
        pos,
        fill_negative: true,
        fill_positive: false,
    } = profile
    else {
        return None;
    };
    crate::scene::BalconyCell::SIDES
        .into_iter()
        .find_map(|side| {
            let q = side.neighbor(pos)?;
            if !roof.contains(&q)
                || !visible(q)
                || scene.explicit_roof(q)
                || scene.roof_material(q) != scene.roof_material(pos)
            {
                return None;
            }
            let path = scene.wall_geometry().get(&q)?.path;
            let WallPath::Line { from, to } = path else {
                return None;
            };
            if from.x == to.x || from.y == to.y {
                return None;
            }
            let [along, across] = Masonry::path_uv(path, pos, [0.5; 2]);
            let length = (from.x.abs_diff(to.x) as f32).hypot(from.y.abs_diff(to.y) as f32);
            (along >= 0. && along <= length && (across - 0.5).abs() <= 1.21).then_some(
                FloorProfile::TowerJoin {
                    pos,
                    center,
                    radius,
                    from,
                    to,
                },
            )
        })
}

fn joined_interior(
    scene: &Scene,
    roof: &BTreeSet<CellPos>,
    pos: CellPos,
    profile: FloorProfile,
    visible: &impl Fn(CellPos) -> bool,
) -> bool {
    let mut opening = false;
    for side in crate::scene::BalconyCell::SIDES {
        let Some(q) = side.neighbor(pos) else {
            return false;
        };
        if !visible(q) || !roof.contains(&q) {
            return false;
        }
        if !partition(scene, q) {
            opening |= match profile {
                FloorProfile::Band { path, .. } => normal(path, q, [0.5; 2]) > 0.5,
                FloorProfile::Corner(_) => true,
                _ => false,
            };
        }
    }
    opening
}

// A round tower has a single apex. Measure its four hips from the centre,
// rather than generating a separate ridge for every step of the cell mask.
fn roof_slopes(
    scene: &Scene,
    roof: &BTreeSet<CellPos>,
    pos: CellPos,
    visible: &impl Fn(CellPos) -> bool,
) -> [u8; 4] {
    let mut distances = [0; 4];
    let mut diagonal = [None; 4];
    for (i, (dx, dy)) in [(0, -1), (1, 0), (0, 1), (-1, 0)].into_iter().enumerate() {
        let mut p = pos;
        while let (Some(x), Some(y)) = (p.x.checked_add_signed(dx), p.y.checked_add_signed(dy)) {
            let next = CellPos::new(x, y);
            if !roof.contains(&next) || !visible(next) || scene.roof_material(next).natural() {
                break;
            }
            distances[i] += 1;
            p = next;
        }
        let Some(detail) = scene.wall_geometry().get(&p) else {
            continue;
        };
        match detail.path {
            WallPath::Circle { center, radius } if normal(detail.path, pos, [0.5; 2]) <= 0.5 => {
                distances = [
                    pos.y + radius - center.y,
                    center.x + radius - pos.x,
                    center.y + radius - pos.y,
                    pos.x + radius - center.x,
                ];
                break;
            }
            WallPath::Line { from, to } if from.x != to.x && from.y != to.y => {
                diagonal[i] = Some(detail.path);
            }
            _ => {}
        }
    }
    // Two rays hitting the same diagonal meet one slope, not two hips.
    for (i, line) in diagonal.iter().enumerate() {
        if let Some(WallPath::Line { from, to }) = line
            && diagonal.iter().filter(|p| *p == line).count() > 1
            && (i % 2 == 0) != (from.x.abs_diff(to.x) >= from.y.abs_diff(to.y))
        {
            distances[i] = u32::MAX;
        }
    }
    let nearest = distances.into_iter().min().unwrap_or_default();
    distances.map(|d| u8::try_from((d - nearest).min(2)).unwrap_or(2))
}

/// Supersample the boundary of the union, so adjacent tiles never leave seams.
/// Cache only the visible row of profiles and the two preceding sample rows.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn floor_outline(
    scene: &Scene,
    above: bool,
    [x0, y0, x1, y1]: [f32; 4],
    [width, height]: [u32; 2],
) -> Vec<u8> {
    let mut pixels = vec![0; width as usize * height as usize * 4];
    let Some(index) = scene.adjacent_floor(above) else {
        return pixels;
    };
    let level = scene.at_floor(index);
    let dx = (x1 - x0) / width as f32;
    let dy = (y1 - y0) / height as f32;
    let pitch = width as usize * 2;
    let mut previous = vec![false; pitch * 2];
    let first = (x0 - dx).max(0.) as u32;
    let mut profiles = Vec::new();
    let mut row = None;
    let mut counts = vec![0_usize; width as usize];
    for sy in 0..height as usize * 2 + 2 {
        let y = y0 + (sy as f32 * 0.5 - 0.75) * dy;
        let cell_y = y.floor() as i32;
        if row != Some(cell_y) {
            profiles.clear();
            profiles.extend((first..=x1.ceil() as u32).map(|x| {
                let Ok(y) = u32::try_from(cell_y) else {
                    return FloorProfile::Empty;
                };
                if !level.grid().contains(CellPos::new(x, y)) {
                    return FloorProfile::Empty;
                }
                FloorProfile::wall(&level, CellPos::new(x, y))
            }));
            row = Some(cell_y);
        }
        let mut left = [false; 2];
        let buffer = &mut previous[sy % 2 * pitch..][..pitch];
        for sx in 0..pitch + 2 {
            let x = x0 + (sx as f32 * 0.5 - 0.75) * dx;
            let shape = profiles[x as usize - first as usize];
            let uv = [x.fract(), y.fract()];
            let inside = x >= 0. && shape.contains(uv);
            let west = std::mem::replace(&mut left[sx % 2], inside);
            if sx < 2 {
                continue;
            }
            let north = std::mem::replace(&mut buffer[sx - 2], inside);
            if sy < 2 || (west == inside && north == inside) {
                continue;
            }
            if above {
                let along = match shape {
                    FloorProfile::Band { path, pos, .. } => Masonry::path_uv(path, pos, uv)[0] / dx,
                    _ if west != inside => y / dy,
                    _ => x / dx,
                };
                if along.rem_euclid(8.) >= 4. {
                    continue;
                }
            }
            counts[(sx - 2) / 2] += 1;
        }
        if sy >= 2 && sy % 2 == 1 {
            let offset = (sy / 2 - 1) * width as usize;
            for (i, count) in counts.iter_mut().enumerate() {
                if *count > 0 {
                    let mut color = if above {
                        [255, 177, 80, 224]
                    } else {
                        [158, 212, 255, 200]
                    };
                    color[3] = color[3] / 4 * u8::try_from(*count).unwrap_or(4);
                    pixels[(offset + i) * 4..][..4].copy_from_slice(&color);
                    *count = 0;
                }
            }
        }
    }
    pixels
}
