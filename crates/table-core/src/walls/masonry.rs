//! Map an unbroken strip of material onto a curved or diagonal run.
//! Only visible neighbours may add a joint or extend into a free corner.
#![allow(clippy::cast_precision_loss)]
use crate::{
    grid::CellPos,
    scene::{
        CellKind,
        GateSide::{East, North, South, West},
        Scene, WallPath,
    },
};

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct Masonry {
    pos: CellPos,
    path: WallPath,
    pub source: CellPos,
    joins: u8,
    crossing: Option<WallPath>,
}

fn curved(path: WallPath) -> bool {
    match path {
        WallPath::Line { from, to } => from.x != to.x && from.y != to.y,
        WallPath::Circle { .. } => true,
    }
}

impl Masonry {
    pub fn at(scene: &Scene, pos: CellPos, visible: impl Fn(CellPos) -> bool) -> Option<Self> {
        let geometry = scene.wall_geometry();
        if geometry.is_empty() || !visible(pos) {
            return None;
        }
        let solid = match scene.cell(pos)?.kind {
            CellKind::Wall => true,
            CellKind::Void | CellKind::Floor => false,
            _ => return None,
        };
        let sides = [West, East, North, South];
        let source = if solid {
            pos
        } else {
            sides.iter().find_map(|side| {
                let q = side.neighbor(pos)?;
                if !visible(q) {
                    return None;
                }
                let d = geometry.get(&q)?;
                if d.opening.is_some() || !curved(d.path) {
                    return None;
                }
                // A deleted cell remains a gap even with surviving stones on either side.
                let gap = match d.path {
                    WallPath::Circle { center, radius } => {
                        let square =
                            4 * (pos.x.abs_diff(center.x).pow(2) + pos.y.abs_diff(center.y).pow(2));
                        ((2 * radius - 1).pow(2)..=(2 * radius + 1).pow(2)).contains(&square)
                    }
                    WallPath::Line { from, to } => {
                        let dx = i64::from(to.x) - i64::from(from.x);
                        let dy = i64::from(to.y) - i64::from(from.y);
                        let x = i64::from(pos.x) - i64::from(from.x);
                        let y = i64::from(pos.y) - i64::from(from.y);
                        let cross = dx * y - dy * x;
                        cross.abs() * 2 < dx.abs() + dy.abs()
                            || (cross * 2 == dx.abs() + dy.abs() && dy > 0)
                            || (cross * 2 == -dx.abs() - dy.abs() && dy < 0)
                    }
                };
                (!gap).then_some(q)
            })?
        };
        let d = geometry.get(&source)?;
        if !curved(d.path) || d.opening.is_some() {
            return None;
        }
        let mut joins = 0;
        let mut crossing = None;
        if solid {
            for (i, side) in sides.into_iter().enumerate() {
                let Some(q) = side.neighbor(pos).filter(|&p| visible(p)) else {
                    continue;
                };
                if let Some(cell) = scene.cell(q)
                    && cell.kind.is_partition()
                    && cell.kind != CellKind::Breach
                    && geometry
                        .get(&q)
                        .is_none_or(|other| other.path != d.path || other.opening.is_some())
                {
                    if let Some(other) = geometry.get(&q)
                        && other.opening.is_none()
                        && curved(other.path)
                    {
                        crossing = Some(other.path);
                    } else {
                        joins |= 1 << i;
                    }
                }
            }
        }
        Some(Self {
            pos,
            path: d.path,
            source,
            joins,
            crossing,
        })
    }

    /// Coordinates in cells, tangent and signed normal. At a wrap the ring
    /// repeats at a whole number of material periods.
    #[must_use]
    pub fn uv(self, [x, y]: [f32; 2]) -> [f32; 2] {
        Self::path_uv(self.path, self.pos, [x, y])
    }

    pub(crate) fn path_uv(path: WallPath, pos: CellPos, [x, y]: [f32; 2]) -> [f32; 2] {
        let local = |p: CellPos| {
            (
                pos.x as f32 - p.x as f32 + x - 0.5,
                pos.y as f32 - p.y as f32 + y - 0.5,
            )
        };
        match path {
            WallPath::Circle { center, radius } => {
                let (x, y) = local(center);
                let r = radius as f32;
                [y.atan2(x) * r, x.hypot(y) - r + 0.5]
            }
            WallPath::Line { from, to } => {
                let (x, y) = local(from);
                let dx = to.x as f32 - from.x as f32;
                let dy = to.y as f32 - from.y as f32;
                let len = dx.hypot(dy);
                // Equal crossings take the y step first in line_cells.
                let bias = if from.x.abs_diff(to.x) == from.y.abs_diff(to.y) {
                    0.5 * dy.signum() / 2.0_f32.sqrt()
                } else {
                    0.0
                };
                [
                    (x * dx + y * dy) / len,
                    (dx * y - dy * x) / len - bias + 0.5,
                ]
            }
        }
    }

    #[must_use]
    pub fn grain(self, point: [f32; 2], period: f32) -> [f32; 2] {
        let [u, v] = self.uv(point);
        if let WallPath::Circle { radius, .. } = self.path {
            let turns = std::f32::consts::TAU * radius as f32 / period;
            return [u * turns.round().max(1.0) / turns, v];
        }
        [u, v]
    }

    /// Negative values are inside the masonry. The circular base in a
    /// traversable cell remains clear, even on the inside of tight bends.
    #[must_use]
    pub fn distance(self, point: [f32; 2]) -> f32 {
        let [u, v] = self.uv(point);
        let [x, y] = point.map(|v| v - 0.5);
        let radius = x.hypot(y);
        let mut dist = (v - 0.5).abs() - 0.5;
        if let WallPath::Line { from, to } = self.path {
            let len = (from.x.abs_diff(to.x) as f32).hypot(from.y.abs_diff(to.y) as f32);
            dist = dist.max(-u - 0.48).max(u - len - 0.48);
        }
        if let WallPath::Circle {
            center,
            radius: outer,
        } = self.path
        {
            dist = self.clear_bases(center, outer, point, dist);
        }
        if self.pos != self.source {
            return dist.max(0.5 - radius);
        }
        if let Some(path) = self.crossing {
            let other = Self {
                path,
                crossing: None,
                joins: 0,
                ..self
            };
            let across = other.uv(point)[1];
            dist = dist.min((across - 0.5).abs() - 0.5);
        }
        for (i, (a, b)) in [(-x, y), (x, y), (-y, x), (y, x)].into_iter().enumerate() {
            if self.joins & (1 << i) != 0 {
                dist = dist.min((b.abs() - 0.5).max(-a));
            }
        }
        dist.min(radius - 0.1)
    }

    #[must_use]
    pub fn stone(self, point: [f32; 2]) -> bool {
        self.distance(point) <= 0.0
    }

    /// Ease the arc away from miniature bases before it reaches them. The
    /// exclusion disks are derived from the mathematical circle alone so
    /// neither a hidden prop nor hidden changes can affect the edge.
    fn clear_bases(self, center: CellPos, radius: u32, [x, y]: [f32; 2], mut distance: f32) -> f32 {
        let cx = i64::from(self.pos.x) - i64::from(center.x);
        let cy = i64::from(self.pos.y) - i64::from(center.y);
        let r = 2 * u64::from(radius);
        for dy in -1..=1 {
            for dx in -1..=1 {
                let square =
                    4 * ((cx + dx).unsigned_abs().pow(2) + (cy + dy).unsigned_abs().pow(2));
                if ((r - 1).pow(2)..=(r + 1).pow(2)).contains(&square) {
                    continue;
                }
                let clearance = 0.5 - (x - 0.5 - dx as f32).hypot(y - 0.5 - dy as f32);
                let blend = (0.34 - (distance - clearance).abs()).max(0.0);
                distance = distance.max(clearance) + blend * blend / 1.36;
            }
        }
        distance
    }
}
