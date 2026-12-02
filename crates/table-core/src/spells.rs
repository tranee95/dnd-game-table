//! Spell areas: which cells a sphere, a cube, a cone or a line covers on the map.
//!
//! A cell is in the area when its center is inside the shape, so a sphere looks round on the
//! table. Distances are in cells (5 ft each) from the point of origin. A sphere or a cube
//! starts at a grid intersection (or a cell center for an odd cube), a cone or a line at the
//! center of the caster's cell, pointing anywhere.
//!
//! How walls stop it, chosen by the GM:
//! - [`Reach::Sight`], the usual 5e rule: only cells seen in a straight line from the point
//!   of origin, as light goes;
//! - [`Reach::Spread`], "spreads around corners" like Fireball or a cloud: it also flows
//!   along the passages, as far as its radius when walked. Only spheres spread; any other
//!   shape treats it as [`Reach::Sight`];
//! - [`Reach::Through`]: walls do not matter.
//!
//! Cells that block areas (walls, closed doors, outside the map) are never covered, unless
//! the area goes through walls; outside the map is never covered at all.
//!
//! Spells are not saved with the scene: they dissipate when the GM leaves it.

pub mod floors;

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use crate::grid::CellPos;
use crate::light::{CELL_FT, LightMap, LightSource, compute_scene_lightmap_with_barriers};
use crate::scene::{Blocks, CellKind, NewObject, Rotation, Scene};

/// A point on the map in cells: (0, 0) is the top-left corner of the map, (x + 0.5, y + 0.5)
/// the center of cell (x, y).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// The center of a cell.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn center(cell: CellPos) -> Self {
        Self::new(cell.x as f32 + 0.5, cell.y as f32 + 0.5)
    }

    fn distance(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

/// The form of an area and its size in feet, as the spell says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// A sphere centered on the chosen floor.
    Sphere {
        radius_ft: u32,
    },
    Cylinder {
        radius_ft: u32,
        height_ft: i32,
    },
    /// A cube seen from above: a square of this side.
    Cube {
        side_ft: u32,
    },
    /// A cone as long as this; it is as wide as it is far from its point.
    Cone {
        length_ft: u32,
    },
    /// A line this long and this wide.
    Line {
        length_ft: u32,
        width_ft: u32,
    },
}

impl Shape {
    /// The name the GM sees.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Sphere { .. } => crate::tr!("Сфера", "Sphere"),
            Self::Cylinder { .. } => crate::tr!("Цилиндр", "Cylinder"),
            Self::Cube { .. } => crate::tr!("Куб", "Cube"),
            Self::Cone { .. } => crate::tr!("Конус", "Cone"),
            Self::Line { .. } => crate::tr!("Линия", "Line"),
        }
    }

    /// The size the GM changes: radius, side or length, in feet.
    #[must_use]
    pub const fn size_ft(self) -> u32 {
        match self {
            Self::Sphere { radius_ft } | Self::Cylinder { radius_ft, .. } => radius_ft,
            Self::Cube { side_ft } => side_ft,
            Self::Cone { length_ft } | Self::Line { length_ft, .. } => length_ft,
        }
    }

    /// The same shape with another size, never smaller than one cell.
    #[must_use]
    pub fn with_size(self, ft: u32) -> Self {
        let ft = ft.max(CELL_FT);
        match self {
            Self::Sphere { .. } => Self::Sphere { radius_ft: ft },
            Self::Cylinder { height_ft, .. } => Self::Cylinder {
                radius_ft: ft,
                height_ft,
            },
            Self::Cube { .. } => Self::Cube { side_ft: ft },
            Self::Cone { .. } => Self::Cone { length_ft: ft },
            Self::Line { width_ft, .. } => Self::Line {
                length_ft: ft,
                width_ft,
            },
        }
    }

    /// A cone and a line point somewhere: the GM aims them after placing.
    #[must_use]
    pub const fn aimed(self) -> bool {
        matches!(self, Self::Cone { .. } | Self::Line { .. })
    }

    /// How the size reads: "20 фт" or "100×5 фт".
    #[must_use]
    pub fn size_label(self) -> String {
        match self {
            Self::Line {
                length_ft,
                width_ft,
            } => crate::tr_format!("{length_ft}×{width_ft} фт", "{length_ft}×{width_ft} ft"),
            Self::Cylinder {
                radius_ft,
                height_ft,
            } => crate::tr_format!(
                "радиус {radius_ft} фт, высота {height_ft:+} фт",
                "radius {radius_ft} ft, height {height_ft:+} ft"
            ),
            other => crate::tr_format!("{} фт", "{} ft", other.size_ft()),
        }
    }
}

/// How walls stop an area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Flows around corners along the passages; spheres only.
    Spread,
    /// Only what is in a straight line from the point of origin.
    Sight,
    /// Walls do not matter.
    Through,
}

impl Reach {
    pub const ALL: [Self; 3] = [Self::Spread, Self::Sight, Self::Through];

    /// The name the GM sees.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Spread => crate::tr!("огибает углы", "around corners"),
            Self::Sight => crate::tr!("по прямой от центра", "line of sight"),
            Self::Through => crate::tr!("сквозь стены", "through walls"),
        }
    }

    /// Whether a shape may use it: only a sphere spreads around corners.
    #[must_use]
    pub const fn fits(self, shape: Shape) -> bool {
        !matches!(self, Self::Spread) || matches!(shape, Shape::Sphere { .. })
    }
}

/// The next way walls stop a shape, among those it may use.
#[must_use]
pub fn next_reach(shape: Shape, reach: Reach) -> Reach {
    let at = Reach::ALL.iter().position(|r| *r == reach).unwrap_or(0);
    (1..=Reach::ALL.len())
        .map(|i| Reach::ALL[(at + i) % Reach::ALL.len()])
        .find(|r| r.fits(shape))
        .unwrap_or(Reach::Sight)
}

/// What an area is, for the GM: "сфера 20 фт, огибает углы". A reach the shape cannot use
/// reads as what it really does.
#[must_use]
pub fn describe(shape: Shape, reach: Reach) -> String {
    let reach = if reach.fits(shape) {
        reach
    } else {
        Reach::Sight
    };
    format!(
        "{} {}, {}",
        shape.name().to_lowercase(),
        shape.size_label(),
        reach.name()
    )
}

/// A spell area placed on the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub shape: Shape,
    pub reach: Reach,
    pub origin: Point,
    /// Where a cone or a line points, in radians: 0 is to the right, a quarter turn is down.
    pub angle: f32,
}

const EPS: f32 = 1e-3;

/// Where an area's point of origin goes for the mouse at `at`: a sphere or an even cube on
/// the nearest grid intersection, an odd cube, a cone or a line on the center of the cell.
#[must_use]
pub fn snap_origin(shape: Shape, at: Point) -> Point {
    let on_corner = match shape {
        Shape::Sphere { .. } | Shape::Cylinder { .. } => true,
        Shape::Cube { side_ft } => (side_ft / CELL_FT).is_multiple_of(2),
        Shape::Cone { .. } | Shape::Line { .. } => false,
    };
    if on_corner {
        Point::new(at.x.round(), at.y.round())
    } else {
        Point::new(at.x.floor() + 0.5, at.y.floor() + 0.5)
    }
}

/// Signed rise and direct range to a selected floor, both in feet.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn aim_measurements(
    scene: &Scene,
    caster: crate::scene::Landing,
    target: usize,
    at: Point,
) -> (i64, f32) {
    let elevation = |floor| {
        scene
            .floors()
            .nth(floor)
            .map_or(0, |f| i64::from(f.elevation_ft))
    };
    let rise = elevation(target) - elevation(caster.floor);
    (
        rise,
        (5.0 * Point::center(caster.cell).distance(at)).hypot(rise as f32),
    )
}

/// The direction from one point to another, for aiming.
#[must_use]
pub fn angle_to(from: Point, to: Point) -> f32 {
    (to.y - from.y).atan2(to.x - from.x)
}

#[allow(clippy::cast_precision_loss)]
fn cells_of(ft: u32) -> f32 {
    ft as f32 / CELL_FT as f32
}

/// Whether a cell's center lies inside the shape, walls aside.
fn inside(area: &Area, center: Point) -> bool {
    let (dx, dy) = (center.x - area.origin.x, center.y - area.origin.y);
    let (cos, sin) = (area.angle.cos(), area.angle.sin());
    let along = dx * cos + dy * sin;
    let side = dx * sin - dy * cos;
    let across = side.abs();
    match area.shape {
        Shape::Sphere { radius_ft } | Shape::Cylinder { radius_ft, .. } => {
            dx.hypot(dy) <= cells_of(radius_ft) + EPS
        }
        Shape::Cube { side_ft } => {
            let half = cells_of(side_ft) / 2.0;
            dx.abs() < half && dy.abs() < half
        }
        Shape::Cone { length_ft } => {
            along > EPS && along <= cells_of(length_ft) + EPS && across <= along / 2.0 + EPS
        }
        Shape::Line {
            length_ft,
            width_ft,
        } => {
            // Half open, so that an even width (Gust of Wind: 10 ft) covers two rows and
            // not three, and an odd one (5 ft, 15 ft) stays centered.
            let half = cells_of(width_ft) / 2.0;
            along > EPS
                && along <= cells_of(length_ft) + EPS
                && side >= -half - EPS
                && side < half - EPS
        }
    }
}

/// How far the shape can reach from its point of origin, in cells.
fn extent(shape: Shape) -> f32 {
    match shape {
        Shape::Sphere { radius_ft } | Shape::Cylinder { radius_ft, .. } => cells_of(radius_ft),
        Shape::Cube { side_ft } => cells_of(side_ft),
        Shape::Cone { length_ft } => cells_of(length_ft) * 1.2,
        Shape::Line {
            length_ft,
            width_ft,
        } => cells_of(length_ft) + cells_of(width_ft),
    }
}

fn blocks(scene: &Scene, x: i64, y: i64) -> bool {
    let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
        return true;
    };
    scene.blocks_at(CellPos::new(x, y)).areas
}

/// True when a straight line from `from` to the center of `to` passes no cell that blocks
/// areas, `to` itself aside. The line may not squeeze between two blocking cells that meet
/// at a corner.
#[must_use]
pub fn clear_line(scene: &Scene, from: Point, to: CellPos) -> bool {
    clear_line_from(scene, from, to, None)
}

/// [`clear_line`], and when `starts` is given the line must also begin in one of those
/// cells: a point on the joint of a diagonal wall touches cells on both sides of it, and a
/// spell there belongs to one side only.
fn clear_line_from(scene: &Scene, from: Point, to: CellPos, starts: Option<&[(i64, i64)]>) -> bool {
    let target = Point::center(to);
    let (dx, dy) = (target.x - from.x, target.y - from.y);
    let length = dx.hypot(dy);
    if length < EPS {
        return true;
    }
    let (tx, ty) = (i64::from(to.x), i64::from(to.y));
    // Start a hair along the line, so a point on a corner starts in the cell it heads into.
    #[allow(clippy::cast_possible_truncation)]
    let (mut x, mut y) = (
        (from.x + dx / length * 1e-4).floor() as i64,
        (from.y + dy / length * 1e-4).floor() as i64,
    );
    if starts.is_some_and(|starts| !starts.contains(&(x, y))) {
        return false;
    }
    let (sx, sy) = (i64::from(dx > 0.0) * 2 - 1, i64::from(dy > 0.0) * 2 - 1);
    // How far along the line (0 to 1) the next vertical and horizontal grid lines are.
    #[allow(clippy::cast_precision_loss)]
    let next = |cell: i64, step: i64, start: f32, delta: f32| {
        if delta.abs() < 1e-6 {
            f32::INFINITY
        } else {
            let edge = if step > 0 { cell + 1 } else { cell } as f32;
            (edge - start) / delta
        }
    };
    let mut cross_x = next(x, sx, from.x, dx);
    let mut cross_y = next(y, sy, from.y, dy);
    let step_x = if dx.abs() < 1e-6 {
        f32::INFINITY
    } else {
        1.0 / dx.abs()
    };
    let step_y = if dy.abs() < 1e-6 {
        f32::INFINITY
    } else {
        1.0 / dy.abs()
    };
    // Never more steps than cells between the two points.
    let mut left = (tx - x).abs() + (ty - y).abs() + 2;
    while (x, y) != (tx, ty) && left > 0 {
        if blocks(scene, x, y) {
            return false;
        }
        if (cross_x - cross_y).abs() < 1e-5 {
            if blocks(scene, x + sx, y) && blocks(scene, x, y + sy) {
                return false;
            }
            x += sx;
            y += sy;
            cross_x += step_x;
            cross_y += step_y;
        } else if cross_x < cross_y {
            x += sx;
            cross_x += step_x;
        } else {
            y += sy;
            cross_y += step_y;
        }
        left -= 1;
    }
    (x, y) == (tx, ty)
}

/// One step of the walk around corners: the cell and how far it is along the passages.
#[derive(PartialEq)]
struct Step {
    far: f32,
    x: i64,
    y: i64,
}

impl Eq for Step {}

impl Ord for Step {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .far
            .total_cmp(&self.far)
            .then_with(|| (self.x, self.y).cmp(&(other.x, other.y)))
    }
}

impl PartialOrd for Step {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The open cells a spread starts in: the cells the point of origin touches (one, two on an
/// edge or four on a corner). Where walls meet at the point, the open cells may lie on two
/// sides of them; only the cells that connect with the first one are kept, so a spell never
/// fills both sides of a wall.
fn start_cells(scene: &Scene, origin: Point) -> Vec<(i64, i64)> {
    #[allow(clippy::cast_possible_truncation)]
    let (ox, oy) = (origin.x.floor() as i64, origin.y.floor() as i64);
    let mut starts: Vec<(i64, i64)> = Vec::new();
    for (x, y) in [(ox, oy), (ox - 1, oy), (ox, oy - 1), (ox - 1, oy - 1)] {
        #[allow(clippy::cast_precision_loss)]
        let center = Point::new(x as f32 + 0.5, y as f32 + 0.5);
        let touches =
            (center.x - origin.x).abs() <= 0.5 + EPS && (center.y - origin.y).abs() <= 0.5 + EPS;
        if touches && !blocks(scene, x, y) {
            starts.push((x, y));
        }
    }
    let joined = |a: (i64, i64), b: (i64, i64)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        dx == 0 || dy == 0 || !blocks(scene, a.0 + dx, a.1) || !blocks(scene, a.0, a.1 + dy)
    };
    let Some(&first) = starts.first() else {
        return starts;
    };
    let mut group = vec![first];
    let mut grew = true;
    while grew {
        grew = false;
        for &cell in &starts {
            if !group.contains(&cell) && group.iter().any(|&g| joined(g, cell)) {
                group.push(cell);
                grew = true;
            }
        }
    }
    group
}

/// How far every cell is from the point of origin when walked along the passages, as far
/// as `limit` cells: straight and diagonal steps, never cutting a blocked corner.
fn walk(
    scene: &Scene,
    origin: Point,
    starts: &[(i64, i64)],
    limit: f32,
) -> std::collections::HashMap<(i64, i64), f32> {
    let mut far = std::collections::HashMap::new();
    let mut queue = BinaryHeap::new();
    for &(x, y) in starts {
        #[allow(clippy::cast_precision_loss)]
        let center = Point::new(x as f32 + 0.5, y as f32 + 0.5);
        queue.push(Step {
            far: center.distance(origin),
            x,
            y,
        });
    }
    while let Some(Step { far: d, x, y }) = queue.pop() {
        if d > limit + EPS || far.contains_key(&(x, y)) {
            continue;
        }
        far.insert((x, y), d);
        for (mx, my) in [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ] {
            let (nx, ny) = (x + mx, y + my);
            if far.contains_key(&(nx, ny)) || blocks(scene, nx, ny) {
                continue;
            }
            let diagonal = mx != 0 && my != 0;
            if diagonal && (blocks(scene, x + mx, y) || blocks(scene, x, y + my)) {
                continue;
            }
            let cost = if diagonal {
                std::f32::consts::SQRT_2
            } else {
                1.0
            };
            queue.push(Step {
                far: d + cost,
                x: nx,
                y: ny,
            });
        }
    }
    far
}

/// Every cell the area covers, row by row.
#[must_use]
pub fn covered(scene: &Scene, area: &Area) -> Vec<CellPos> {
    let reach = if area.reach.fits(area.shape) {
        area.reach
    } else {
        Reach::Sight
    };
    let grid = scene.grid();
    let reach_cells = extent(area.shape) + 1.0;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let span = |o: f32, max: u32| {
        let low = (o - reach_cells).floor().max(0.0) as u32;
        let high = ((o + reach_cells).ceil().max(0.0) as u32).min(max);
        low..high
    };
    let starts = start_cells(scene, area.origin);
    let walked = match (reach, area.shape) {
        (Reach::Spread, Shape::Sphere { radius_ft }) => {
            walk(scene, area.origin, &starts, cells_of(radius_ft))
        }
        _ => std::collections::HashMap::new(),
    };
    let mut cells = Vec::new();
    for y in span(area.origin.y, grid.rows()) {
        for x in span(area.origin.x, grid.cols()) {
            let pos = CellPos::new(x, y);
            let Some(cell) = scene.cell(pos) else {
                continue;
            };
            if cell.kind == CellKind::Void {
                continue;
            }
            let shaped = inside(area, Point::center(pos));
            let ok = match reach {
                Reach::Through => shaped,
                Reach::Sight => {
                    shaped && !scene.blocks_at(pos).areas && clear_line(scene, area.origin, pos)
                }
                Reach::Spread => {
                    walked.contains_key(&(i64::from(x), i64::from(y)))
                        || (shaped
                            && !scene.blocks_at(pos).areas
                            && clear_line_from(scene, area.origin, pos, Some(&starts)))
                }
            };
            if ok {
                cells.push(pos);
            }
        }
    }
    cells
}

/// How a spell flashes over its area as it is cast: a front runs out from where it starts and
/// each cell flares as the front reaches it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Burst {
    /// No flash: the spell shows itself while it lasts.
    None,
    /// Flames and sparks.
    Fire,
    /// Ice crystals in a cold mist.
    Frost,
    /// A flickering bolt along the line.
    Lightning,
    /// Rings of a shock wave and dust.
    Thunder,
    /// Streaks and leaves blown the way the spell points.
    Wind,
    /// Golden motes rising.
    Radiant,
    /// A shimmer as the wall appears.
    Force,
}

impl Burst {
    pub const ALL: [Self; 8] = [
        Self::None,
        Self::Fire,
        Self::Frost,
        Self::Lightning,
        Self::Thunder,
        Self::Wind,
        Self::Radiant,
        Self::Force,
    ];
}

/// What a spell leaves on the map while it lasts, by the 5e rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lasting {
    /// Over at once: the area only shows who is hit.
    Instant,
    /// An ongoing area marker without light or blocking rules.
    Area,
    /// Magical darkness: no light in it, not even a torch inside, and nothing seen through.
    Darkness,
    /// A wall of fire: opaque, burns bright, can be walked through.
    Fire,
    /// A wall of force: invisible, nothing passes it, not even a spell.
    Force,
    /// A cloud of fog or gas: nothing is seen through it, it can be walked through.
    Cloud,
}

impl Lasting {
    /// What it stops in the cells it covers.
    #[must_use]
    pub const fn blocks(self) -> Blocks {
        match self {
            Self::Instant | Self::Area => Blocks::NONE,
            Self::Darkness | Self::Fire | Self::Cloud => Blocks {
                light: true,
                ..Blocks::NONE
            },
            Self::Force => Blocks {
                movement: true,
                areas: true,
                light: false,
            },
        }
    }

    /// The light it gives from every cell: a wall of fire 10 ft bright and 10 ft dim.
    #[must_use]
    pub const fn light(self, pos: CellPos) -> Option<LightSource> {
        match self {
            Self::Fire => Some(LightSource {
                pos,
                bright_ft: 10,
                dim_ft: 10,
            }),
            _ => None,
        }
    }
}

/// A spell on the map, as the rules see it: what it leaves and where.
#[derive(Debug, Clone, Copy)]
pub struct Cast<'a> {
    pub lasting: Lasting,
    pub cells: &'a [CellPos],
}

/// The cells of a spell the players may see: those the fog does not hide. The GM sees all.
#[must_use]
pub fn shown_cells(scene: &Scene, cells: &[CellPos]) -> Vec<CellPos> {
    cells
        .iter()
        .copied()
        .filter(|&c| scene.fog().is_revealed(scene.grid(), c))
        .collect()
}

/// The scene with what the spells on it stop: walls of force and fire, clouds. It is a copy
/// for working out light and later spells; the saved scene never holds spells.
#[must_use]
pub fn with_casts(scene: &Scene, casts: &[Cast]) -> Scene {
    let mut scene = scene.clone();
    for cast in casts {
        let blocks = cast.lasting.blocks();
        if blocks == Blocks::NONE {
            continue;
        }
        for &pos in cast.cells {
            // An invisible one-cell object; one outside the scene is simply left out.
            let _ = scene.add_object(NewObject {
                prop: String::new(),
                pos,
                width: 1,
                height: 1,
                rotation: Rotation::R0,
                blocks,
            });
        }
    }
    scene
}

/// Light of every cell with the spells on the map: what they hide, the fire they burn and
/// the darkness they spread.
#[must_use]
pub fn light_with_casts(scene: &Scene, casts: &[Cast]) -> LightMap {
    light_on_floor(scene, |index| {
        if index == scene.active_floor() {
            casts.to_vec()
        } else {
            Vec::new()
        }
    })
}

/// Lighting for the selected floor using spells at their own elevations.
#[must_use]
pub fn light_on_floor<'a>(scene: &Scene, floor_casts: impl Fn(usize) -> Vec<Cast<'a>>) -> LightMap {
    let mut floors = Vec::new();
    let mut sources = Vec::new();
    let target = scene.active_floor();
    let casts = floor_casts(target);
    for index in 0..scene.floors().len() {
        let level = scene.at_floor(index);
        let other;
        let spells = if index == target {
            &casts
        } else {
            other = floor_casts(index);
            &other
        };
        let mut lights = level.light_sources();
        for spell in spells {
            lights.extend(
                spell
                    .cells
                    .iter()
                    .filter_map(|&cell| spell.lasting.light(cell)),
            );
        }
        sources.push(lights);
        floors.push(with_casts(&level, spells));
    }
    let mut light = compute_scene_lightmap_with_barriers(
        scene,
        &floors[target],
        scene.ambient,
        &sources[target],
    );
    if floors.len() > 1 {
        crate::light::floors::illuminate(&mut light, target, &floors, &sources);
    }
    for cast in casts.iter().filter(|c| c.lasting == Lasting::Darkness) {
        for &pos in cast.cells {
            light.darken(pos);
        }
    }
    light
}

/// A spell from the list: its area, how walls stop it, and its color on the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spell {
    pub name: &'static str,
    english_name: &'static str,
    pub shape: Shape,
    pub reach: Reach,
    /// What it leaves on the map while it lasts.
    pub lasting: Lasting,
    /// How it flashes over its area as it is cast.
    pub burst: Burst,
    /// sRGB.
    pub color: [u8; 3],
}

impl Spell {
    #[must_use]
    pub fn display_name(&self) -> &'static str {
        crate::tr!(self.name, self.english_name)
    }
}

/// Spells the GM places most often, with their areas from the 5e rules.
pub const SPELLS: [Spell; 14] = [
    Spell {
        name: "Огненный шар",
        english_name: "Fireball",
        shape: Shape::Sphere { radius_ft: 20 },
        reach: Reach::Spread,
        lasting: Lasting::Instant,
        burst: Burst::Fire,
        color: [235, 110, 30],
    },
    Spell {
        name: "Тьма",
        english_name: "Darkness",
        shape: Shape::Sphere { radius_ft: 15 },
        reach: Reach::Spread,
        lasting: Lasting::Darkness,
        burst: Burst::None,
        color: [20, 10, 35],
    },
    Spell {
        name: "Туманное облако",
        english_name: "Fog Cloud",
        shape: Shape::Sphere { radius_ft: 20 },
        reach: Reach::Spread,
        lasting: Lasting::Cloud,
        burst: Burst::None,
        color: [190, 200, 205],
    },
    Spell {
        name: "Зловонное облако",
        english_name: "Stinking Cloud",
        shape: Shape::Sphere { radius_ft: 20 },
        reach: Reach::Spread,
        lasting: Lasting::Cloud,
        burst: Burst::None,
        color: [140, 170, 50],
    },
    Spell {
        name: "Духовные стражи",
        english_name: "Spirit Guardians",
        shape: Shape::Sphere { radius_ft: 15 },
        reach: Reach::Through,
        lasting: Lasting::Area,
        burst: Burst::Radiant,
        color: [240, 220, 120],
    },
    Spell {
        name: "Ледяная буря",
        english_name: "Ice Storm",
        shape: Shape::Cylinder {
            radius_ft: 20,
            height_ft: 40,
        },
        reach: Reach::Sight,
        lasting: Lasting::Instant,
        burst: Burst::Frost,
        color: [150, 210, 245],
    },
    Spell {
        name: "Огненные ладони",
        english_name: "Burning Hands",
        shape: Shape::Cone { length_ft: 15 },
        reach: Reach::Sight,
        lasting: Lasting::Instant,
        burst: Burst::Fire,
        color: [245, 140, 40],
    },
    Spell {
        name: "Конус холода",
        english_name: "Cone of Cold",
        shape: Shape::Cone { length_ft: 60 },
        reach: Reach::Sight,
        lasting: Lasting::Instant,
        burst: Burst::Frost,
        color: [120, 190, 240],
    },
    Spell {
        name: "Молния",
        english_name: "Lightning Bolt",
        shape: Shape::Line {
            length_ft: 100,
            width_ft: 5,
        },
        reach: Reach::Sight,
        lasting: Lasting::Instant,
        burst: Burst::Lightning,
        color: [250, 240, 120],
    },
    Spell {
        name: "Порыв ветра",
        english_name: "Gust of Wind",
        shape: Shape::Line {
            length_ft: 60,
            width_ft: 10,
        },
        reach: Reach::Sight,
        lasting: Lasting::Area,
        burst: Burst::Wind,
        color: [200, 230, 220],
    },
    Spell {
        name: "Стена огня",
        english_name: "Wall of Fire",
        shape: Shape::Line {
            length_ft: 60,
            width_ft: 5,
        },
        reach: Reach::Sight,
        lasting: Lasting::Fire,
        burst: Burst::Fire,
        color: [255, 95, 20],
    },
    Spell {
        name: "Стена силы",
        english_name: "Wall of Force",
        shape: Shape::Line {
            length_ft: 100,
            width_ft: 5,
        },
        reach: Reach::Sight,
        lasting: Lasting::Force,
        burst: Burst::Force,
        color: [150, 200, 255],
    },
    Spell {
        name: "Волна грома",
        english_name: "Thunderwave",
        shape: Shape::Cube { side_ft: 15 },
        reach: Reach::Sight,
        lasting: Lasting::Instant,
        burst: Burst::Thunder,
        color: [120, 150, 230],
    },
    Spell {
        name: "Паутина",
        english_name: "Web",
        shape: Shape::Cube { side_ft: 20 },
        reach: Reach::Sight,
        lasting: Lasting::Area,
        burst: Burst::None,
        color: [225, 225, 215],
    },
];

/// A spell on the map.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedSpell {
    /// Shared by every floor slice of a single cast.
    pub cast_id: Option<u64>,
    pub spell: usize,
    pub cells: Vec<CellPos>,
    /// Where it started and where it pointed, for its flash.
    pub from: Point,
    pub angle: f32,
    /// When it was cast, in seconds of the app's clock.
    pub cast_at: f64,
}

impl PlacedSpell {
    /// An instantaneous spell stays visible only for its casting flash.
    #[must_use]
    pub fn expired(&self, now: f64) -> bool {
        now >= self.cast_at + f64::from(crate::particles::BURST_SECS)
            && SPELLS
                .get(self.spell)
                .is_some_and(|spell| spell.lasting == Lasting::Instant)
    }
}

/// The spell the left button places, as the GM resized it and chose how walls stop it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Armed {
    pub spell: usize,
    pub shape: Shape,
    pub reach: Reach,
}

impl Armed {
    /// Adjust the custom cylinder's signed height independently of its radius.
    pub fn adjust_height(&mut self, up: bool) {
        if let Shape::Cylinder { height_ft, .. } = &mut self.shape {
            let step = if up { 5 } else { -5 };
            *height_ft = (*height_ft + step).clamp(-300, 300);
            if *height_ft == 0 {
                *height_ft = step;
            }
        }
    }

    #[must_use]
    pub fn new(spell: usize) -> Option<Self> {
        SPELLS.get(spell).map(|s| Self {
            spell,
            shape: s.shape,
            reach: s.reach,
        })
    }

    /// Five feet bigger or smaller.
    pub fn resize(&mut self, bigger: bool) {
        let ft = self.shape.size_ft();
        let ft = if bigger { ft + 5 } else { ft.saturating_sub(5) };
        self.shape = self.shape.with_size(ft.min(300));
    }

    pub fn next_reach(&mut self) {
        self.reach = next_reach(self.shape, self.reach);
    }

    /// What the left button does, for the status line.
    #[must_use]
    pub fn status(&self) -> String {
        let name = SPELLS.get(self.spell).map_or("", Spell::display_name);
        let how = describe(self.shape, self.reach);
        let next = if self.shape.aimed() {
            crate::tr!(
                "щёлкните, откуда, потом куда",
                "click the origin, then the direction"
            )
        } else {
            crate::tr!("щёлкните, где центр", "click the center")
        };
        crate::tr_format!(
            "ставит «{name}»: {how}; {next}. [ ] размер, R огибание, Esc хватит",
            "Cast “{name}”: {how}. {next}. [ ] size, R reach, Esc to cancel"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_tavern;
    use crate::grid::GridSize;
    use crate::light::{LightLevel, LightSource, compute_lightmap};
    use crate::scene::{Cell, ThemeId};

    /// A floor field with walls where the picture has `#` and void where it has a space.
    fn field(rows: &[&str]) -> Scene {
        let cols = u32::try_from(rows[0].len()).unwrap();
        let grid = GridSize::new(cols, u32::try_from(rows.len()).unwrap()).unwrap();
        let mut scene = Scene::new("поле", grid, ThemeId(0));
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                let kind = match c {
                    '#' => CellKind::Wall,
                    ' ' => CellKind::Void,
                    _ => CellKind::Floor,
                };
                let pos = CellPos::new(u32::try_from(x).unwrap(), u32::try_from(y).unwrap());
                scene
                    .set_cell(
                        pos,
                        Cell {
                            kind,
                            theme: ThemeId(0),
                            look: 0,
                        },
                    )
                    .unwrap();
            }
        }
        scene
    }

    fn open(size: usize) -> Scene {
        let row = ".".repeat(size);
        let rows: Vec<&str> = (0..size).map(|_| row.as_str()).collect();
        field(&rows)
    }

    fn sphere(ft: u32, x: f32, y: f32, reach: Reach) -> Area {
        Area {
            shape: Shape::Sphere { radius_ft: ft },
            reach,
            origin: Point::new(x, y),
            angle: 0.0,
        }
    }

    fn has(cells: &[CellPos], x: u32, y: u32) -> bool {
        cells.contains(&CellPos::new(x, y))
    }

    #[test]
    fn the_table_sees_only_the_cells_of_a_spell_the_fog_does_not_hide() {
        let mut scene = field(&["....", "...."]);
        let grid = scene.grid();
        scene.fog_mut().set_all(grid, false);
        scene.fog_mut().set_revealed(grid, CellPos::new(1, 0), true);
        let cells = [CellPos::new(0, 0), CellPos::new(1, 0), CellPos::new(3, 1)];
        assert_eq!(shown_cells(&scene, &cells), [CellPos::new(1, 0)]);
        scene.fog_mut().set_all(grid, true);
        assert_eq!(shown_cells(&scene, &cells), cells);
    }

    #[test]
    fn a_sphere_is_a_round_set_of_cells_around_its_corner() {
        let cells = covered(&open(20), &sphere(20, 10.0, 10.0, Reach::Sight));
        // Cell centers within 4 cells of the corner: 13 in each quarter.
        assert_eq!(cells.len(), 52);
        assert!(has(&cells, 6, 9) && has(&cells, 9, 6));
        assert!(
            !has(&cells, 6, 6),
            "the square's corner is outside the circle"
        );
        for c in &cells {
            assert!(
                has(&cells, 19 - c.x, 19 - c.y),
                "symmetric about the corner"
            );
        }
    }

    #[test]
    fn by_sight_a_wall_casts_a_shadow_and_is_not_covered_itself() {
        let scene = field(&[
            "..........",
            "..........",
            "..........",
            ".....#....",
            ".....#....",
            ".....#....",
            "..........",
            "..........",
        ]);
        let cells = covered(&scene, &sphere(20, 3.0, 4.0, Reach::Sight));
        assert!(has(&cells, 4, 4), "before the wall");
        assert!(!has(&cells, 5, 4), "the wall itself");
        assert!(!has(&cells, 6, 4), "right behind the wall");
        assert!(has(&cells, 5, 6), "around the wall's end, in sight");
    }

    #[test]
    fn spreading_flows_around_a_corner_but_never_through_a_wall() {
        // A corridor turning down at the right; a closed room below the start.
        let scene = field(&[
            "##########",
            "#.......##",
            "#######.##",
            "#.....#.##",
            "#.....#.##",
            "##########",
        ]);
        let origin = (2.0, 2.0); // the corner between (1,1) and (2,1) and the wall under them
        let spread = covered(&scene, &sphere(40, origin.0, origin.1, Reach::Spread));
        let sight = covered(&scene, &sphere(40, origin.0, origin.1, Reach::Sight));
        assert!(has(&spread, 7, 3), "down the corridor around the corner");
        assert!(!has(&sight, 7, 3), "out of a straight line from the start");
        assert!(
            !spread.iter().any(|c| c.y >= 3 && c.x < 6),
            "the room behind the wall"
        );
        // 40 ft walked: (2,1) is 0.7 away, then five steps right and three down reach (7,4)
        // at about 8.7 cells, too far; (7,3) at about 7.7 is in.
        assert!(!has(&spread, 7, 4));
        for c in &spread {
            assert!(!scene.blocks_at(*c).areas, "never on a wall: {c:?}");
        }
    }

    #[test]
    fn through_walls_covers_walls_but_never_outside_the_map() {
        let scene = field(&[
            "        ", " ...... ", " ..#... ", " ..#... ", " ...... ", "        ",
        ]);
        let cells = covered(&scene, &sphere(15, 2.0, 2.0, Reach::Through));
        assert!(has(&cells, 3, 2), "the wall");
        assert!(has(&cells, 4, 2), "behind the wall");
        assert!(!has(&cells, 0, 2), "the void around the map");
        for reach in Reach::ALL {
            let cells = covered(&scene, &sphere(15, 2.0, 2.0, reach));
            assert!(
                cells
                    .iter()
                    .all(|c| scene.cell(*c).unwrap().kind != CellKind::Void)
            );
        }
    }

    #[test]
    fn a_line_cannot_squeeze_between_two_walls_meeting_at_a_corner() {
        let scene = field(&[".....", ".#...", "..#..", ".....", "....."]);
        assert!(!clear_line(
            &scene,
            Point::center(CellPos::new(1, 2)),
            CellPos::new(2, 1)
        ));
        assert!(!clear_line(
            &scene,
            Point::new(1.0, 1.0),
            CellPos::new(3, 3)
        ));
        assert!(clear_line(&scene, Point::new(1.0, 1.0), CellPos::new(0, 3)));
    }

    #[test]
    fn a_cone_widens_as_it_goes() {
        let area = Area {
            shape: Shape::Cone { length_ft: 15 },
            reach: Reach::Sight,
            origin: Point::center(CellPos::new(5, 5)),
            angle: 0.0,
        };
        let mut cells = covered(&open(12), &area);
        cells.sort();
        let want: Vec<CellPos> = [(6, 5), (7, 4), (7, 5), (7, 6), (8, 4), (8, 5), (8, 6)]
            .into_iter()
            .map(|(x, y)| CellPos::new(x, y))
            .collect();
        let mut want = want;
        want.sort();
        assert_eq!(cells, want, "not the caster's own cell");
        let down = Area {
            angle: std::f32::consts::FRAC_PI_2,
            ..area
        };
        let cells = covered(&open(12), &down);
        assert!(has(&cells, 5, 6) && has(&cells, 4, 8) && !has(&cells, 6, 5));
    }

    #[test]
    fn a_line_runs_from_the_caster_as_far_as_its_length() {
        let area = Area {
            shape: Shape::Line {
                length_ft: 30,
                width_ft: 5,
            },
            reach: Reach::Sight,
            origin: Point::center(CellPos::new(2, 5)),
            angle: 0.0,
        };
        let cells = covered(&open(14), &area);
        let want: Vec<CellPos> = (3..=8).map(|x| CellPos::new(x, 5)).collect();
        assert_eq!(cells, want);
        let walled = field(&["..........", "......#...", ".........."]);
        let short = Area {
            origin: Point::center(CellPos::new(0, 1)),
            ..area
        };
        let cells = covered(&walled, &short);
        assert_eq!(cells.last(), Some(&CellPos::new(5, 1)), "stops at the wall");
    }

    #[test]
    fn a_cube_is_a_square_around_its_center() {
        let even = Area {
            shape: Shape::Cube { side_ft: 10 },
            reach: Reach::Sight,
            origin: Point::new(5.0, 5.0),
            angle: 0.0,
        };
        assert_eq!(
            covered(&open(10), &even),
            [(4, 4), (5, 4), (4, 5), (5, 5)].map(|(x, y)| CellPos::new(x, y))
        );
        let odd = Area {
            shape: Shape::Cube { side_ft: 15 },
            origin: Point::center(CellPos::new(5, 5)),
            ..even
        };
        let cells = covered(&open(10), &odd);
        assert_eq!(cells.len(), 9);
        assert!(has(&cells, 4, 4) && has(&cells, 6, 6) && !has(&cells, 7, 5));
    }

    #[test]
    fn only_a_sphere_spreads_around_corners() {
        let scene = field(&["#####", "#...#", "###.#", "#...#", "#####"]);
        let cone = |reach| Area {
            shape: Shape::Cone { length_ft: 30 },
            reach,
            origin: Point::center(CellPos::new(1, 1)),
            angle: 0.0,
        };
        assert_eq!(
            covered(&scene, &cone(Reach::Spread)),
            covered(&scene, &cone(Reach::Sight))
        );
        assert!(Reach::Spread.fits(Shape::Sphere { radius_ft: 20 }));
        assert!(!Reach::Spread.fits(Shape::Cube { side_ft: 20 }));
        assert!(Reach::Sight.fits(Shape::Cone { length_ft: 15 }));
    }

    #[test]
    fn the_point_of_origin_snaps_to_the_grid() {
        let at = Point::new(10.3, 9.8);
        assert_eq!(
            snap_origin(Shape::Sphere { radius_ft: 20 }, at),
            Point::new(10.0, 10.0)
        );
        assert_eq!(
            snap_origin(Shape::Cube { side_ft: 10 }, at),
            Point::new(10.0, 10.0)
        );
        assert_eq!(
            snap_origin(Shape::Cube { side_ft: 15 }, at),
            Point::new(10.5, 9.5)
        );
        assert_eq!(
            snap_origin(Shape::Cone { length_ft: 15 }, at),
            Point::new(10.5, 9.5)
        );
        let right = angle_to(Point::new(0.0, 0.0), Point::new(3.0, 0.0));
        let down = angle_to(Point::new(0.0, 0.0), Point::new(0.0, 3.0));
        assert!(right.abs() < EPS && (down - std::f32::consts::FRAC_PI_2).abs() < EPS);
    }

    #[test]
    fn sizes_change_in_feet_and_read_well() {
        let ball = Shape::Sphere { radius_ft: 20 };
        assert_eq!(ball.with_size(25).size_ft(), 25);
        assert_eq!(ball.with_size(0).size_ft(), CELL_FT, "never below one cell");
        let bolt = Shape::Line {
            length_ft: 100,
            width_ft: 5,
        };
        assert_eq!(bolt.with_size(60).size_label(), "60×5 фт");
        assert_eq!(ball.size_label(), "20 фт");
        assert!(bolt.aimed() && !ball.aimed());
    }

    #[test]
    fn the_gm_steps_through_the_ways_walls_stop_a_shape() {
        let ball = Shape::Sphere { radius_ft: 20 };
        assert_eq!(next_reach(ball, Reach::Spread), Reach::Sight);
        assert_eq!(next_reach(ball, Reach::Sight), Reach::Through);
        assert_eq!(next_reach(ball, Reach::Through), Reach::Spread);
        let cone = Shape::Cone { length_ft: 15 };
        assert_eq!(next_reach(cone, Reach::Sight), Reach::Through);
        assert_eq!(
            next_reach(cone, Reach::Through),
            Reach::Sight,
            "a cone never spreads"
        );
        assert_eq!(describe(ball, Reach::Spread), "сфера 20 фт, огибает углы");
        assert_eq!(
            describe(cone, Reach::Spread),
            "конус 15 фт, по прямой от центра",
            "what it really does"
        );
    }

    #[test]
    fn the_spell_list_follows_the_rules() {
        let fireball = SPELLS.iter().find(|s| s.name == "Огненный шар").unwrap();
        assert_eq!(fireball.shape, Shape::Sphere { radius_ft: 20 });
        assert_eq!(fireball.reach, Reach::Spread);
        for spell in SPELLS {
            assert!(spell.reach.fits(spell.shape), "{}", spell.name);
            assert_eq!(SPELLS.iter().filter(|s| s.name == spell.name).count(), 1);
        }
    }

    #[test]
    fn vertical_cone_has_five_foot_radius_ten_feet_below() {
        let mut scene = open(14);
        let pos = CellPos::new(6, 6);
        let tile = scene.cell(pos).unwrap();
        scene.add_floor_above("Gallery").unwrap();
        scene.set_cell(pos, tile).unwrap();
        let maps = [scene.at_floor(0).into_owned(), scene.clone()];
        let area = Area {
            shape: Shape::Cone { length_ft: 30 },
            reach: Reach::Through,
            origin: Point::center(pos),
            angle: 0.0,
        };
        let cells = floors::preview(&maps, scene.landing(pos), 0, area).unwrap();
        assert!(floors::preview(&maps, scene.landing(pos), 1, area).is_err());
        assert_eq!(cells[0].len(), 5);
        assert!(cells[0].contains(&CellPos::new(6, 7)));
        assert!(!cells[0].contains(&CellPos::new(7, 7)));
    }

    #[test]
    fn slanted_line_uses_template_length_and_square_section() {
        let mut scene = open(18);
        let pos = CellPos::new(6, 6);
        let tile = scene.cell(pos).unwrap();
        scene.add_floor_above("Gallery").unwrap();
        scene.configure_floor("Gallery", 15, crate::scene::Ceiling::Feet(10));
        scene.set_cell(pos, tile).unwrap();
        let caster = scene.landing(pos);
        let point = CellPos::new(10, 6);
        let maps = [scene.at_floor(0).into_owned(), scene.clone()];
        let area = Area {
            shape: Shape::Line {
                length_ft: 25,
                width_ft: 5,
            },
            reach: Reach::Through,
            origin: Point::center(point),
            angle: 0.0,
        };
        let (rise, slant) = aim_measurements(&scene, caster, 0, area.origin);
        assert_eq!(rise, -15);
        assert!((slant - 25.0).abs() < EPS);
        let cells = floors::preview(&maps, caster, 0, area).unwrap();
        assert_eq!(cells[0], vec![point]);
        let longer = Area {
            shape: Shape::Line {
                length_ft: 50,
                width_ft: 10,
            },
            ..area
        };
        let cells = floors::preview(&maps, caster, 0, longer).unwrap();
        assert!(cells[0].contains(&CellPos::new(11, 7)));
        assert!(!cells[0].contains(&CellPos::new(11, 5)));
        assert!(!cells[0].contains(&CellPos::new(12, 6)));
    }

    #[test]
    fn cylinder_columns_and_cube_stop_at_their_own_height() {
        use crate::scene::BalconyMark;
        let mut scene = open(10);
        let deck = CellPos::new(5, 5);
        let opening = CellPos::new(4, 5);
        let tile = scene.cell(deck).unwrap();
        scene.add_floor_above("Gallery").unwrap();
        for y in 3..8 {
            for x in 3..8 {
                scene.set_cell(CellPos::new(x, y), tile).unwrap();
            }
        }
        scene.set_balcony_mark(deck, BalconyMark::Deck, true);
        scene.set_balcony_mark(opening, BalconyMark::FloorOpening, true);
        scene.add_floor_above("Roof").unwrap();
        scene.set_cell(deck, tile).unwrap();
        let maps: Vec<_> = (0..3).map(|i| scene.at_floor(i).into_owned()).collect();
        let shape = |h| Shape::Cylinder {
            radius_ft: 10,
            height_ft: h,
        };
        let area = Area {
            shape: shape(-10),
            reach: Reach::Sight,
            origin: Point::new(5.0, 5.0),
            angle: 0.0,
        };
        let cast = |base: usize, area| {
            floors::preview(&maps, maps[base].landing(deck), base, area).unwrap()
        };
        let down = cast(1, area);
        assert!(down[0].contains(&opening));
        assert!(!down[0].contains(&deck));
        for h in [10, 15] {
            let cells = cast(
                0,
                Area {
                    shape: shape(h),
                    reach: Reach::Through,
                    ..area
                },
            );
            assert!(cells[0].contains(&deck) && cells[1].contains(&deck));
            assert_eq!(cells[2].as_slice(), []);
        }
        let cube = cast(
            0,
            Area {
                shape: Shape::Cube { side_ft: 15 },
                origin: Point::center(deck),
                reach: Reach::Through,
                ..area
            },
        );
        assert_eq!(cube[0].len(), 9);
        assert_eq!(cube[1].len(), 8);
        assert_eq!(cube[2].as_slice(), []);
    }

    #[test]
    fn gallery_fireball_checks_throw_separately_from_spread() {
        use crate::scene::BalconyMark;
        let mut scene = open(14);
        let upper = scene.add_floor_above("Gallery").unwrap();
        let caster = CellPos::new(6, 6);
        let tile = scene.at_floor(0).cell(caster).unwrap();
        for y in 0..14 {
            for x in 0..14 {
                scene.set_cell(CellPos::new(x, y), tile).unwrap();
            }
        }
        let area = sphere(20, 6.0, 6.0, Reach::Spread);
        let floors = || vec![scene.at_floor(0).into_owned(), scene.clone()];
        assert!(floors::preview(&floors(), scene.landing(caster), 0, area).is_err());
        scene.set_balcony_mark(
            caster,
            BalconyMark::OpenEdge(crate::scene::GateSide::West),
            true,
        );
        let target = CellPos::new(8, 6);
        scene.set_balcony_mark(
            target,
            BalconyMark::OpenEdge(crate::scene::GateSide::West),
            true,
        );
        // Both offsets have the same open west-facing edge. Their horizontal
        // distances are ~14.6 and ~17.7 ft on the plane 10 ft above the origin.
        let inside = CellPos::new(8, 7);
        let outside = CellPos::new(9, 6);
        for pos in [inside, outside] {
            scene.set_balcony_mark(
                pos,
                BalconyMark::OpenEdge(crate::scene::GateSide::West),
                true,
            );
        }
        let maps = [scene.at_floor(0).into_owned(), scene.clone()];
        let cells = floors::preview(&maps, scene.landing(caster), 0, area).unwrap();
        assert!(cells[upper].contains(&target));
        assert!(cells[upper].contains(&inside));
        assert!(!cells[upper].contains(&CellPos::new(9, 6)));
        assert!(cells[0].contains(&CellPos::new(9, 6)));
        // Direct rays cannot reach sealed decking, but the wave can turn at the edge.
        let behind = CellPos::new(7, 6);
        let sight = floors::preview(
            &maps,
            scene.landing(caster),
            0,
            Area {
                reach: Reach::Sight,
                ..area
            },
        )
        .unwrap();
        assert!(!sight[upper].contains(&behind));
        assert!(cells[upper].contains(&behind));
        assert!(!cells[upper].contains(&CellPos::new(6, 2)));

        let mut session = crate::session::Session::new(
            scene,
            crate::viewport::Viewport::new(
                crate::viewport::ScreenSize {
                    width_px: 1920,
                    height_px: 1080,
                },
                crate::calibration::Calibration::default(),
            ),
        );
        session.armed_spell = Armed::new(0);
        session.spell_caster = Some(session.scene.landing(caster));
        session.select_floor(0);
        session.spell_target = Some((0, area));
        session.select_floor(upper);
        assert_eq!(session.spell_target, Some((0, area)));
        assert!(session.apply_spell_target(12.0));
        assert!(!session.apply_spell_target(12.1));
        for floor in [0, upper] {
            session.select_floor(floor);
            session.show_selected_floor();
            assert_eq!(session.spells.len(), 1);
            assert!((session.spells[0].cast_at - 12.0).abs() < f64::EPSILON);
        }
        session.begin_edit();
        session.apply(None, crate::menu::Command::RemoveSpellAt(caster));
        assert!(session.spells_on_floor(0).is_empty() && session.spells_on_floor(upper).is_empty());
        session.apply(None, crate::menu::Command::Undo);
        assert_eq!(session.spells_on_floor(0).len(), 1);
        assert_eq!(session.spells_on_floor(upper).len(), 1);
        session.expire_spells(15.0);
        assert!(session.spells_on_floor(0).is_empty() && session.spells_on_floor(upper).is_empty());
    }
    #[test]
    fn low_ceiling_blocks_the_throw_before_it_reaches_an_open_gallery_edge() {
        use crate::scene::{BalconyMark, Ceiling, GateSide};
        let mut scene = open(12);
        let caster = CellPos::new(8, 6);
        let tile = scene.cell(caster).unwrap();
        scene.add_floor_above("Gallery").unwrap();
        scene.set_cell(caster, tile).unwrap();
        scene.set_balcony_mark(caster, BalconyMark::OpenEdge(GateSide::West), true);
        let start = scene.landing(caster);
        let area = sphere(20, 2.0, 6.0, Reach::Spread);
        scene.select_floor(0);
        scene.configure_floor("Hall", 0, Ceiling::Feet(5));
        let maps = [scene.clone(), scene.at_floor(1).into_owned()];
        assert_eq!(floors::preview(&maps, start, 0, area).unwrap_err().floor, 0);
    }

    #[test]
    fn gallery_flash_uses_the_fog_of_the_projected_spell_slice() {
        use crate::render::TavernView;
        use crate::scene::BalconyMark;
        let mut scene = open(5);
        let opening = CellPos::new(2, 2);
        let deck = CellPos::new(3, 2);
        let grid = scene.grid();
        let tile = scene.cell(deck).unwrap();
        scene.fog_mut().set_revealed(grid, opening, true);
        scene.fog_mut().set_revealed(grid, deck, true);
        scene.add_floor_above("Gallery").unwrap();
        for (pos, mark) in [
            (opening, BalconyMark::FloorOpening),
            (deck, BalconyMark::Deck),
        ] {
            scene.set_cell(pos, tile).unwrap();
            scene.set_balcony_mark(pos, mark, true);
            scene.fog_mut().set_revealed(grid, pos, false);
        }
        let view = TavernView::new(&scene, 1);
        assert!(view.shows_spell_cell(0, opening));
        assert!(!view.shows_spell_cell(1, opening));
        assert!(!view.shows_spell_cell(0, deck));
        assert!(!view.shows_spell_cell(1, deck));
    }

    #[test]
    fn a_throw_must_exit_through_the_marked_side() {
        use crate::scene::{BalconyMark, GateSide};
        let mut scene = open(10);
        let pos = CellPos::new(4, 4);
        let tile = scene.cell(pos).unwrap();
        scene.add_floor_above("Edge").unwrap();
        scene.set_cell(pos, tile).unwrap();
        scene.set_balcony_mark(pos, BalconyMark::OpenEdge(GateSide::East), true);
        let maps = [scene.at_floor(0).into_owned(), scene.clone()];
        for (x, y) in [(4.8, 4.5), (5.0, 1.0)] {
            assert!(
                floors::preview(
                    &maps,
                    scene.landing(pos),
                    0,
                    sphere(20, x, y, Reach::Spread)
                )
                .is_err()
            );
        }
    }

    #[test]
    fn an_upstairs_landing_does_not_pierce_the_floor_below() {
        use crate::scene::{Ceiling, Stair};
        let mut scene = open(8);
        let pos = CellPos::new(4, 4);
        let tile = scene.cell(pos).unwrap();
        let low = scene.landing(pos);
        scene.add_floor_above("Middle").unwrap();
        scene.set_cell(pos, tile).unwrap();
        let middle = scene.landing(pos);
        scene.add_floor_above("Top").unwrap();
        scene.set_cell(pos, tile).unwrap();
        let top = scene.landing(pos);
        scene.stairs.push(Stair {
            ends: [middle, top],
            open: true,
            positions: vec![],
            manual_ft: None,
        });
        let maps = || {
            (0..3)
                .map(|i| scene.at_floor(i).into_owned())
                .collect::<Vec<_>>()
        };
        let area = sphere(20, 4.0, 4.0, Reach::Spread);
        assert!(floors::preview(&maps(), low, 1, area).is_err());
        assert!(floors::preview(&maps(), middle, 2, area).is_ok());
        scene.configure_floor("Distant", 3_000_000, Ceiling::OpenSky);
        let maps = (0..3)
            .map(|i| scene.at_floor(i).into_owned())
            .collect::<Vec<_>>();
        assert_eq!(floors::preview(&maps, middle, 1, area).unwrap()[2], []);
    }

    fn cells(list: &[(u32, u32)]) -> Vec<CellPos> {
        list.iter().map(|&(x, y)| CellPos::new(x, y)).collect()
    }

    fn column(x: u32, rows: std::ops::Range<u32>) -> Vec<CellPos> {
        rows.map(|y| CellPos::new(x, y)).collect()
    }

    #[test]
    fn darkness_puts_out_light_inside_it() {
        let mut scene = open(12);
        scene.ambient = LightLevel::Dark;
        let torch = LightSource::torch(CellPos::new(5, 5));
        scene.add_light(torch).unwrap();
        let dark = cells(&[(5, 5), (6, 5), (5, 6), (6, 6)]);
        let light = light_with_casts(
            &scene,
            &[Cast {
                lasting: Lasting::Darkness,
                cells: &dark,
            }],
        );
        for c in &dark {
            assert_eq!(light.get(*c), LightLevel::Dark, "{c:?}");
        }
        assert_eq!(
            light.get(CellPos::new(4, 5)),
            LightLevel::Bright,
            "outside it"
        );
        assert_eq!(
            light.get(CellPos::new(9, 5)),
            LightLevel::Dim,
            "light travels the longer way around the darkness"
        );
    }

    #[test]
    fn a_wall_of_fire_hides_what_is_behind_it_and_burns_bright() {
        let mut scene = open(20);
        scene.ambient = LightLevel::Dark;
        scene
            .add_light(LightSource {
                pos: CellPos::new(2, 10),
                bright_ft: 80,
                dim_ft: 0,
            })
            .unwrap();
        let far = CellPos::new(14, 10);
        let before = light_with_casts(&scene, &[]);
        assert_eq!(before.get(far), LightLevel::Bright);
        let wall = column(6, 0..20);
        let fire = [Cast {
            lasting: Lasting::Fire,
            cells: &wall,
        }];
        let after = light_with_casts(&scene, &fire);
        assert_eq!(
            after.get(far),
            LightLevel::Dark,
            "the torch is hidden behind the fire"
        );
        assert_eq!(
            after.get(CellPos::new(7, 10)),
            LightLevel::Bright,
            "the fire burns"
        );
        assert!(
            with_casts(&scene, &fire)
                .blocks_at(CellPos::new(6, 3))
                .light
        );
        assert!(
            !with_casts(&scene, &fire)
                .blocks_at(CellPos::new(6, 3))
                .movement
        );
    }

    #[test]
    fn a_wall_of_force_stops_creatures_and_spells_but_not_light() {
        let mut scene = open(20);
        scene.ambient = LightLevel::Dark;
        scene
            .add_light(LightSource {
                pos: CellPos::new(2, 10),
                bright_ft: 80,
                dim_ft: 0,
            })
            .unwrap();
        let wall = column(6, 0..20);
        let force = [Cast {
            lasting: Lasting::Force,
            cells: &wall,
        }];
        let walled = with_casts(&scene, &force);
        let blocks = walled.blocks_at(CellPos::new(6, 4));
        assert!(blocks.movement && blocks.areas && !blocks.light);
        let light = light_with_casts(&scene, &force);
        assert_eq!(
            light.get(CellPos::new(14, 10)),
            LightLevel::Bright,
            "it is clear"
        );
        let ball = covered(&walled, &sphere(20, 5.0, 10.0, Reach::Spread));
        assert!(
            has(&ball, 4, 10) && !has(&ball, 7, 10),
            "the fireball stops at it"
        );
    }

    #[test]
    fn a_cloud_hides_what_is_behind_it_but_can_be_walked_through() {
        let scene = open(10);
        let cloud = cells(&[(3, 3), (4, 3)]);
        let clouded = with_casts(
            &scene,
            &[Cast {
                lasting: Lasting::Cloud,
                cells: &cloud,
            }],
        );
        let blocks = clouded.blocks_at(CellPos::new(3, 3));
        assert!(blocks.light && !blocks.movement && !blocks.areas);
    }

    #[test]
    fn an_instant_spell_leaves_the_map_as_it_was() {
        let mut scene = demo_tavern();
        scene.ambient = LightLevel::Dark;
        let burst = cells(&[(5, 5), (6, 5)]);
        let instant = [Cast {
            lasting: Lasting::Instant,
            cells: &burst,
        }];
        assert_eq!(with_casts(&scene, &instant), scene);
        assert_eq!(
            light_with_casts(&scene, &instant),
            compute_lightmap(&scene, scene.ambient, &scene.light_sources())
        );
    }

    #[test]
    fn a_spread_from_the_joint_of_a_diagonal_wall_stays_on_one_side() {
        // A wall runs corner to corner; its cells (1,1) and (2,2) meet at the point (2,2),
        // and the floors (2,1) and (1,2) lie on its two sides. A sphere may not fill both.
        let scene = field(&["#....", ".#...", "..#..", "...#.", "....#"]);
        let cells = covered(&scene, &sphere(15, 2.0, 2.0, Reach::Spread));
        assert!(
            has(&cells, 2, 1) ^ has(&cells, 1, 2),
            "exactly one side starts: {cells:?}"
        );
        assert!(
            !(has(&cells, 3, 0) && has(&cells, 0, 3)),
            "both rooms filled: {cells:?}"
        );
    }

    #[test]
    fn a_line_is_as_wide_as_the_spell_says() {
        // Gust of Wind is 60 ft long and 10 ft wide: two rows, not three.
        let rows = |width_ft: u32| {
            let area = Area {
                shape: Shape::Line {
                    length_ft: 60,
                    width_ft,
                },
                reach: Reach::Spread,
                origin: Point::center(CellPos::new(2, 10)),
                angle: 0.0,
            };
            let mut ys: Vec<u32> = covered(&open(30), &area).iter().map(|c| c.y).collect();
            ys.sort_unstable();
            ys.dedup();
            ys
        };
        assert_eq!(rows(5), [10]);
        assert_eq!(rows(10).len(), 2, "{:?}", rows(10));
        assert_eq!(rows(15), [9, 10, 11]);
    }

    #[test]
    fn wall_of_force_is_a_hundred_feet_long() {
        let wall = SPELLS.iter().find(|s| s.name == "Стена силы").unwrap();
        assert!(matches!(wall.shape, Shape::Line { length_ft: 100, .. }));
    }

    #[test]
    fn only_instantaneous_spells_expire_after_the_cast_flash() {
        let instantaneous = [
            "Огненный шар",
            "Ледяная буря",
            "Огненные ладони",
            "Конус холода",
            "Молния",
            "Волна грома",
        ];
        let cast_at = 100.0;
        let flash_ends = cast_at + f64::from(crate::particles::BURST_SECS);
        for (spell, definition) in SPELLS.iter().enumerate() {
            let placed = PlacedSpell {
                cast_id: None,
                spell,
                cells: vec![CellPos::new(1, 1)],
                from: Point::new(1.0, 1.0),
                angle: 0.0,
                cast_at,
            };
            assert!(!placed.expired(cast_at), "{}", definition.name);
            assert!(!placed.expired(flash_ends - 0.01), "{}", definition.name);
            for now in [flash_ends, flash_ends + 60.0] {
                assert_eq!(
                    placed.expired(now),
                    instantaneous.contains(&definition.name),
                    "{}",
                    definition.name
                );
            }
        }
    }

    #[test]
    fn lasting_spells_are_in_the_list() {
        let lasting = |name: &str| SPELLS.iter().find(|s| s.name == name).unwrap().lasting;
        assert_eq!(lasting("Тьма"), Lasting::Darkness);
        assert_eq!(lasting("Стена огня"), Lasting::Fire);
        assert_eq!(lasting("Стена силы"), Lasting::Force);
        assert_eq!(lasting("Туманное облако"), Lasting::Cloud);
        assert_eq!(lasting("Огненный шар"), Lasting::Instant);
        let wall = SPELLS.iter().find(|s| s.name == "Стена огня").unwrap();
        assert!(matches!(wall.shape, Shape::Line { length_ft: 60, .. }));
        assert_eq!(
            wall.reach,
            Reach::Sight,
            "a wall stands where it is seen, not in stone"
        );
    }

    #[test]
    fn a_big_area_on_a_big_map_is_quick() {
        let scene = open(200);
        let start = std::time::Instant::now();
        let cells = covered(&scene, &sphere(120, 100.0, 100.0, Reach::Spread));
        assert!(cells.len() > 1000);
        assert!(start.elapsed().as_millis() < 500);
    }

    #[test]
    fn every_spell_bursts_as_its_magic_looks() {
        let burst = |name: &str| SPELLS.iter().find(|s| s.name == name).unwrap().burst;
        for name in ["Огненный шар", "Огненные ладони", "Стена огня"]
        {
            assert_eq!(burst(name), Burst::Fire, "{name}");
        }
        for name in ["Ледяная буря", "Конус холода"] {
            assert_eq!(burst(name), Burst::Frost, "{name}");
        }
        assert_eq!(burst("Молния"), Burst::Lightning);
        assert_eq!(burst("Волна грома"), Burst::Thunder);
        assert_eq!(burst("Порыв ветра"), Burst::Wind);
        assert_eq!(burst("Духовные стражи"), Burst::Radiant);
        assert_eq!(burst("Стена силы"), Burst::Force);
        // Darkness, clouds and webs already show themselves while they last.
        for name in ["Тьма", "Туманное облако", "Зловонное облако", "Паутина"]
        {
            assert_eq!(burst(name), Burst::None, "{name}");
        }
    }
}
