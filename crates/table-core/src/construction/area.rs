//! Area tools rasterise cell centres in a bounded, signed scratch rectangle.
//! Rendering and saves reuse the same path as the footprint.
#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
use super::{Cell, CellPos, Change, Construction, MAX_SIDE, WallDetail, WallPath};
use crate::walls::Masonry;
type Point = (i64, i64);

fn edges(points: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    points
        .iter()
        .copied()
        .zip(points.iter().copied().cycle().skip(1))
}
fn cross(a: Point, b: Point, p: Point) -> i64 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}
fn between(a: Point, b: Point, p: Point) -> bool {
    (a.0.min(b.0)..=a.0.max(b.0)).contains(&p.0) && (a.1.min(b.1)..=a.1.max(b.1)).contains(&p.1)
}
fn intersects(a: Point, b: Point, c: Point, d: Point) -> bool {
    let [ac, ad, ca, cb] = [
        cross(a, b, c),
        cross(a, b, d),
        cross(c, d, a),
        cross(c, d, b),
    ];
    (ac == 0 && between(a, b, c))
        || (ad == 0 && between(a, b, d))
        || (ca == 0 && between(c, d, a))
        || (cb == 0 && between(c, d, b))
        || (ac.signum() * ad.signum() < 0 && ca.signum() * cb.signum() < 0)
}
pub(super) fn valid(points: &[Point]) -> bool {
    if points.len() < 3
        || points
            .iter()
            .any(|&(x, y)| x.unsigned_abs().max(y.unsigned_abs()) >= u64::from(MAX_SIDE))
    {
        return false;
    }
    let mut area = 0;
    for (i, (a, b)) in edges(points).enumerate() {
        let c = points[(i + 2) % points.len()];
        if a == b || (cross(a, b, c) == 0 && !between(a, c, b)) {
            return false;
        }
        area += a.0 * b.1 - a.1 * b.0;
        for (j, (u, v)) in edges(points).enumerate().skip(i + 2) {
            if (i != 0 || j + 1 != points.len()) && intersects(a, b, u, v) {
                return false;
            }
        }
    }
    area != 0
}
fn inside(points: &[Point], p: Point) -> bool {
    let mut inside = false;
    for (a, b) in edges(points) {
        let c = cross(a, b, p);
        if c == 0 && between(a, b, p) {
            return true;
        }
        if (a.1 > p.1) != (b.1 > p.1) && (c > 0) == (b.1 > a.1) {
            inside = !inside;
        }
    }
    inside
}
pub(super) fn regular(a: Point, b: Point, sides: u8) -> Vec<Point> {
    let x = (b.0 - a.0) as f64;
    let y = (b.1 - a.1) as f64;
    (0..sides)
        .map(|i| {
            let (sin, cos) = (std::f64::consts::TAU * f64::from(i) / f64::from(sides)).sin_cos();
            (
                a.0 + (x * cos - y * sin).round() as i64,
                a.1 + (x * sin + y * cos).round() as i64,
            )
        })
        .collect()
}

pub(super) fn polygon(
    points: &[Point],
    wall: Cell,
    floor: Cell,
    rounded: bool,
    terrain: bool,
) -> Option<(Construction, Point)> {
    if !valid(points) {
        return None;
    }
    let clockwise = edges(points)
        .map(|(a, b)| a.0 * b.1 - a.1 * b.0)
        .sum::<i64>()
        > 0;
    let oblique = edges(points).any(|(a, b)| a.0 != b.0 && a.1 != b.1);
    let min = (
        points.iter().map(|p| p.0).min()?,
        points.iter().map(|p| p.1).min()?,
    );
    let width = u32::try_from(points.iter().map(|p| p.0).max()? - min.0 + 1).ok()?;
    let height = u32::try_from(points.iter().map(|p| p.1).max()? - min.1 + 1).ok()?;
    let local = |p: Point| {
        CellPos::new(
            u32::try_from(p.0 - min.0).unwrap_or_default(),
            u32::try_from(p.1 - min.1).unwrap_or_default(),
        )
    };
    let world = |p: CellPos| (min.0 + i64::from(p.x), min.1 + i64::from(p.y));
    let path = |p| {
        let point = world(p);
        let (index, (a, b)) = edges(points)
            .enumerate()
            .min_by(|&(_, (a, b)), &(_, (c, d))| {
                let distance = |a: Point, b: Point| {
                    let (x, y) = ((b.0 - a.0) as f64, (b.1 - a.1) as f64);
                    let (px, py) = ((point.0 - a.0) as f64, (point.1 - a.1) as f64);
                    let t = ((x * px + y * py) / (x * x + y * y)).clamp(0., 1.);
                    (px - t * x).hypot(py - t * y)
                };
                distance(a, b).total_cmp(&distance(c, d))
            })
            .unwrap_or_default();
        let path = if oblique {
            let len = points.len();
            let mut vertices = [
                points[(index + len - 1) % len],
                a,
                b,
                points[(index + 2) % len],
            ]
            .map(local);
            if !clockwise {
                vertices.reverse();
            }
            WallPath::Facet { vertices, rounded }
        } else {
            WallPath::Line {
                from: local(a.min(b)),
                to: local(a.max(b)),
            }
        };
        WallDetail {
            path,
            rounded,
            opening: None,
        }
    };
    Some((
        raster(
            [width, height],
            wall,
            floor,
            terrain,
            |p| inside(points, world(p)),
            |p| points.contains(&world(p)),
            path,
        )?,
        min,
    ))
}

pub(super) fn oval(
    dx: u32,
    dy: u32,
    wall: Cell,
    floor: Cell,
    roughness: u8,
    terrain: bool,
) -> Option<Construction> {
    if dx == 0 || dy == 0 {
        return None;
    }
    let path = WallPath::Oval {
        min: CellPos::new(0, 0),
        max: CellPos::new(dx, dy),
        roughness,
    };
    raster(
        [dx + 1, dy + 1],
        wall,
        floor,
        terrain,
        |p| Masonry::path_uv(path, p, [0.5; 2])[1] <= 1.,
        |_| false,
        |_| WallDetail {
            path,
            rounded: true,
            opening: None,
        },
    )
}

fn raster(
    [width, height]: [u32; 2],
    wall: Cell,
    floor: Cell,
    terrain: bool,
    inside: impl Fn(CellPos) -> bool,
    vertex: impl Fn(CellPos) -> bool,
    edge: impl Fn(CellPos) -> WallDetail,
) -> Option<Construction> {
    if width > MAX_SIDE || height > MAX_SIDE {
        return None;
    }
    let stride = width as usize + 2;
    let mut mask = vec![0u8; stride * (height as usize + 2)];
    let cells = || {
        (0..height).flat_map(move |y| {
            (0..width).map(move |x| {
                (
                    CellPos::new(x, y),
                    (y as usize + 1) * stride + x as usize + 1,
                )
            })
        })
    };
    for (p, i) in cells() {
        mask[i] = u8::from(inside(p));
    }
    let around = |i: usize| [i - 1, i + 1, i - stride, i + stride];
    let mut changes = Vec::new();
    let mut seed = None;
    let mut count = 0;
    for (pos, i) in cells() {
        if mask[i] == 0 {
            continue;
        }
        // At a re-entrant vertex all four neighbours can be inside.
        // The vertex itself still belongs to the master's wall.
        let rim = around(i).iter().any(|&j| mask[j] == 0) || vertex(pos);
        if !rim || terrain {
            mask[i] = 2;
            seed = Some(i);
            count += 1;
        }
        changes.push(Change {
            pos,
            cell: if rim { wall } else { floor },
            detail: rim.then(|| edge(pos)),
        });
    }
    // A one-cell neck cannot silently split a room into two inaccessible islands.
    let mut stack = vec![seed?];
    while let Some(i) = stack.pop() {
        if mask[i] != 2 {
            continue;
        }
        mask[i] = 3;
        count -= 1;
        stack.extend(around(i).into_iter().filter(|&j| mask[j] == 2));
    }
    if count != 0 {
        return None;
    }
    Some(Construction {
        changes,
        width,
        height,
    })
}
