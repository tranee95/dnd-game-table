//! Only trim the exposed outside of a bend. A join or a hidden neighbour
//! must never reveal where a secret opening or another wall continues.
use super::{CellKind, CellPos, Scene, WallPath};
use crate::scene::GateSide::{East, North, South, West};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WallTrim {
    Corner {
        right: bool,
        bottom: bool,
    },
    Ring {
        dx: i64,
        dy: i64,
        radius: u32,
        stone: bool,
    },
}
impl WallTrim {
    pub fn at(scene: &Scene, pos: CellPos, visible: impl Fn(CellPos) -> bool) -> Option<Self> {
        if scene.rounded_ground(pos) && visible(pos) {
            let center = scene.cell(pos)?;
            let mut same = [false; 4];
            for (i, side) in [West, East, North, South].into_iter().enumerate() {
                let q = side.neighbor(pos)?;
                let c = scene.cell(q)?;
                if !visible(q) || c.kind.is_partition() {
                    return None;
                }
                same[i] = center == c;
            }
            let [left, right, up, down] = same;
            return (left != right && up != down).then_some(Self::Corner {
                right: left,
                bottom: up,
            });
        }
        if scene.wall_geometry().is_empty() {
            return None;
        }
        let Some(detail) = scene.wall_geometry().get(&pos) else {
            if !visible(pos) || !matches!(scene.cell(pos)?.kind, CellKind::Floor | CellKind::Void) {
                return None;
            }
            return [West, East, North, South].into_iter().find_map(|side| {
                let p = side.neighbor(pos)?;
                let entry = scene.wall_geometry().get(&p)?;
                let WallPath::Circle { center, radius } = entry.path else {
                    return None;
                };
                if entry.opening.is_some() || !visible(p) {
                    return None;
                }
                let d = 4 * (center.x.abs_diff(pos.x).pow(2) + center.y.abs_diff(pos.y).pow(2));
                // A missing cell on the original rim is a deliberate gap.
                if ((2 * radius - 1).pow(2)..=(2 * radius + 1).pow(2)).contains(&d) {
                    return None;
                }
                Some(Self::Ring {
                    dx: i64::from(pos.x) - i64::from(center.x),
                    dy: i64::from(pos.y) - i64::from(center.y),
                    radius,
                    stone: false,
                })
            });
        };
        if !visible(pos) || detail.opening.is_some() {
            return None;
        }
        if let WallPath::Circle { center, radius } = detail.path {
            return Some(Self::Ring {
                stone: true,
                dx: i64::from(pos.x) - i64::from(center.x),
                dy: i64::from(pos.y) - i64::from(center.y),
                radius,
            });
        }
        if !detail.rounded {
            return None;
        }
        let mut neighbors = [false; 4];
        for (index, side) in [West, East, North, South].into_iter().enumerate() {
            let Some(p) = side.neighbor(pos) else {
                continue;
            };
            let Some(c) = scene.cell(p) else {
                continue;
            };
            if !visible(p) {
                return None;
            }
            neighbors[index] = match c.kind {
                CellKind::Wall => true,
                CellKind::Void | CellKind::Floor => false,
                _ => return None,
            };
        }
        let [left, right, up, down] = neighbors;
        (left != right && up != down).then_some(Self::Corner {
            right: left,
            bottom: up,
        })
    }

    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn cut(self, [x, y]: [f32; 2]) -> bool {
        match self {
            Self::Corner { right, bottom } => {
                let x = if right { 1.0 - x } else { x };
                let y = if bottom { 1.0 - y } else { y };
                let r = 0.48;
                x < r && y < r && (x - r).powi(2) + (y - r).powi(2) > r * r
            }
            Self::Ring {
                dx,
                dy,
                radius,
                stone,
            } => {
                let dist = (dx as f32 + x - 0.5).hypot(dy as f32 + y - 0.5);
                let band = (dist - radius as f32).abs() <= 0.5;
                if stone {
                    !band
                } else {
                    band && (x - 0.5).powi(2) + (y - 0.5).powi(2) >= 0.25
                }
            }
        }
    }
}
