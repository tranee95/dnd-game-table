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
    clear: u16,
    crossing: Option<WallPath>,
}

fn curved(path: WallPath) -> bool {
    match path {
        WallPath::Line { from, to } => from.x != to.x && from.y != to.y,
        WallPath::Facet { .. } | WallPath::Circle { .. } | WallPath::Oval { .. } => true,
    }
}

impl Masonry {
    // Erasing a rim cell must leave a gap. Use the logical edge before
    // rounding, since the cells chosen at a vertex do not change with style.
    pub(crate) fn on_rim(path: WallPath, pos: CellPos) -> bool {
        match path {
            WallPath::Oval { .. } | WallPath::Facet { .. } => {
                let threshold = if matches!(path, WallPath::Oval { .. }) {
                    1.
                } else {
                    0.85
                };
                let path = match path {
                    WallPath::Facet { vertices, .. } => WallPath::Facet {
                        vertices,
                        rounded: false,
                    },
                    other => other,
                };
                let inside = |p| Self::path_uv(path, p, [0.5; 2])[1] <= threshold + 0.0001;
                inside(pos)
                    && [West, East, North, South]
                        .iter()
                        .any(|side| side.neighbor(pos).is_none_or(|p| !inside(p)))
            }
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
        }
    }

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
            sides
                .iter()
                .filter_map(|side| {
                    let q = side.neighbor(pos)?;
                    if !visible(q) {
                        return None;
                    }
                    let d = geometry.get(&q)?;
                    if d.opening.is_some() || !curved(d.path) {
                        return None;
                    }
                    let gap = Self::on_rim(d.path, pos);
                    (!gap).then_some(q)
                })
                .min_by(|a, b| {
                    let distance = |q: &CellPos| {
                        (Self::path_uv(geometry[q].path, pos, [0.5; 2])[1] - 0.5).abs()
                    };
                    distance(a).total_cmp(&distance(b))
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
                        if !matches!(d.path, WallPath::Facet { .. })
                            || !matches!(other.path, WallPath::Facet { .. })
                        {
                            crossing = Some(other.path);
                        }
                    } else {
                        joins |= 1 << i;
                    }
                }
            }
        }
        // Cache visible miniature bases once per tile. Both tiles at a seam
        // must bend the stone around the same bases.
        let mut clear = 0;
        if matches!(d.path, WallPath::Oval { .. } | WallPath::Facet { .. }) {
            for bit in 0..9 {
                if let (Some(x), Some(y)) = (
                    pos.x.checked_add_signed(bit % 3 - 1),
                    pos.y.checked_add_signed(bit / 3 - 1),
                ) {
                    let p = CellPos::new(x, y);
                    if scene.cell(p).is_some_and(|c| !c.kind.is_partition()) && visible(p) {
                        clear |= 1 << bit;
                    }
                }
            }
        }
        Some(Self {
            pos,
            clear,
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
            WallPath::Facet { vertices, rounded } => Self::facet(vertices, rounded, pos, [x, y]),
            WallPath::Oval {
                min,
                max,
                roughness,
            } => {
                let (x, y) = local(min);
                let a = (max.x - min.x + 1) as f32 * 0.5;
                let b = (max.y - min.y + 1) as f32 * 0.5;
                let (x, y) = ((x + 0.5 - a) / a, (y + 0.5 - b) / b);
                let angle = y.atan2(x);
                let noise = if roughness == 0 {
                    0.
                } else {
                    f32::from(roughness)
                        * 0.021
                        * (1.65
                            - (angle * 5. + 0.77).sin()
                            - 0.5 * (angle * 8.).cos()
                            - 0.15 * (angle * 13.).sin())
                };
                let (sin, cos) = angle.sin_cos();
                let normal = (x.hypot(y) - 1. + noise) / (cos / a).hypot(sin / b);
                [angle * (a + b) * 0.5, normal + 1.]
            }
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

    // Each edge carries both adjacent directions. Convex joins intersect
    // the two inside half-planes, re-entrant corners take their union.
    fn facet(
        [previous, from, to, next]: [CellPos; 4],
        rounded: bool,
        pos: CellPos,
        uv: [f32; 2],
    ) -> [f32; 2] {
        let local = |p: CellPos| {
            (
                p.x as f32 - pos.x as f32 + 0.5 - uv[0],
                p.y as f32 - pos.y as f32 + 0.5 - uv[1],
            )
        };
        let segment = |a: CellPos, b: CellPos| {
            let (ax, ay) = local(a);
            let (bx, by) = local(b);
            let (dx, dy) = (bx - ax, by - ay);
            let length = dx.hypot(dy);
            (
                (dx * ay - dy * ax) / length,
                -(ax * dx + ay * dy) / length,
                dx,
                dy,
            )
        };
        let (mut distance, along, dx, dy) = segment(from, to);
        let join = |a: f32, b: f32, turn: f32| {
            let ease = if rounded {
                (0.7 - (a - b).abs()).max(0.).powi(2) / 2.8
            } else {
                0.
            };
            if turn > 0. {
                a.max(b) + ease
            } else if turn < 0. {
                a.min(b) - ease
            } else {
                a
            }
        };
        let (prev, _, px, py) = segment(previous, from);
        let (after, _, nx, ny) = segment(to, next);
        distance = join(distance, prev, px * dy - py * dx);
        distance = join(distance, after, dx * ny - dy * nx);
        [along, 0.85 + distance]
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
        // On a steep cave bend, the radial normal can put the inner edge
        // beyond a blocked cell's centre. Ease the rock into that centre
        // before carving out the neighbouring miniature bases.
        if self.pos == self.source && matches!(self.path, WallPath::Oval { roughness: 1.., .. }) {
            let core = radius - 0.32;
            let blend = (0.35 - (dist - core).abs()).max(0.);
            dist = dist.min(core) - blend * blend / 1.4;
        }
        let mut bases = self.clear;
        while bases != 0 {
            let bit = bases.trailing_zeros();
            bases &= bases - 1;
            let clearance = 0.5 - (x + 1. - (bit % 3) as f32).hypot(y + 1. - (bit / 3) as f32);
            let blend = (0.48 - (dist - clearance).abs()).max(0.);
            dist = dist.max(clearance) + blend * blend / 1.92;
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
