//! Small construction study. Wall geometry belongs to the scene's active floor.
//! Every game query runs against ordinary cells in the resulting scene.
#![allow(clippy::cast_precision_loss)] // The study grid is 24 by 13.

use crate::{
    edit::{Paint, line_cells, paint, paint_room, place_door},
    grid::{CellPos, GridSize},
    light::{LightLevel, LightSource},
    scene::{Cell, CellKind, Growth, Scene, ThemeId, WallDetail, WallPath},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tower {
    center: CellPos,
    radius: u32,
}

impl Default for Tower {
    fn default() -> Self {
        Self {
            center: CellPos::new(6, 6),
            radius: 5,
        }
    }
}

impl Tower {
    /// Recover the pilot drawing from the surviving rim, including after local edits.
    #[must_use]
    pub fn from_scene(scene: &Scene) -> Option<Self> {
        scene
            .wall_geometry()
            .values()
            .find_map(|detail| match detail.path {
                WallPath::Circle { center, radius } => Self::drag(
                    center,
                    CellPos::new(center.x.checked_add(radius)?, center.y),
                ),
                WallPath::Line { .. } | WallPath::Oval { .. } | WallPath::Facet { .. } => None,
            })
    }

    /// Only accept placements with room for the exterior and the fixed approach.
    #[must_use]
    pub fn drag(center: CellPos, end: CellPos) -> Option<Self> {
        if center.x > 12 || center.y > 12 || end.x >= 24 || end.y >= 13 {
            return None;
        }
        let square = center.x.abs_diff(end.x).pow(2) + center.y.abs_diff(end.y).pow(2);
        let radius = (3..=5).find(|r| {
            (2_u32 * r - 1).pow(2) <= 4 * square && 4 * square < (2_u32 * r + 1).pow(2)
        })?;
        (center.x > radius
            && center.x + radius <= 12
            && center.y > radius
            && center.y + radius < 12)
            .then_some(Self { center, radius })
    }

    #[must_use]
    pub const fn diameter(self) -> u32 {
        2 * self.radius + 1
    }

    #[must_use]
    pub const fn door(self) -> CellPos {
        CellPos::new(self.center.x + self.radius, self.center.y)
    }

    /// The east cardinal point has two free neighbours across the wall. None removes
    /// the opening and exposes the original continuous arc again.
    pub fn set_entrance(self, scene: &mut Scene, secret: Option<bool>) {
        scene.restore_wall(self.door());
        if let Some(secret) = secret {
            place_door(scene, self.door(), secret);
        }
    }

    /// A straight landing on each end keeps the diagonal out of the jambs.
    #[must_use]
    #[allow(clippy::missing_panics_doc, clippy::expect_used)] // All positions are bounded by drag and the fixed layout.
    pub fn build(self) -> Scene {
        let grid = GridSize::new(24, 13).expect("fixed pilot grid");
        let mut scene = Scene::new("8.5.0 · Геометрия", grid, ThemeId(1));
        let all = crate::edit::rect_cells(grid, CellPos::new(0, 0), CellPos::new(23, 12));
        crate::edit::paint_material(&mut scene, &all, Paint::Void, Some(ThemeId(1)), 0);
        let mut wall = Vec::new();
        let r = self.radius;
        let masonry = Cell {
            kind: CellKind::Wall,
            theme: ThemeId(1),
            look: 0,
        };
        let ring = crate::construction::Construction::circle(
            r,
            masonry,
            Cell {
                kind: CellKind::Floor,
                ..masonry
            },
        )
        .expect("valid pilot radius");
        let door = self.door();
        let mut path = line_cells(CellPos::new(door.x + 1, door.y), CellPos::new(13, door.y));
        path.extend(line_cells(CellPos::new(13, door.y), CellPos::new(16, 9)));
        path.push(CellPos::new(17, 9));
        for p in &path {
            for y in p.y - 1..=p.y + 1 {
                for x in p.x - 1..=p.x + 1 {
                    wall.push(CellPos::new(x, y));
                }
            }
        }
        paint(&mut scene, &wall, Paint::Wall);
        let line = WallDetail {
            path: WallPath::Line {
                from: CellPos::new(13, door.y),
                to: CellPos::new(16, 9),
            },
            rounded: false,
            opening: None,
        };
        for p in wall {
            if p.x < 17 {
                scene.set_wall_detail(p, Some(line));
            }
        }
        for change in ring.placed(Growth {
            shift_x: self.center.x - r,
            shift_y: self.center.y - r,
        }) {
            scene
                .set_cell(change.pos, change.cell)
                .expect("tower fits the pilot grid");
            scene.set_wall_detail(change.pos, change.detail);
        }
        paint_room(&mut scene, CellPos::new(17, 6), CellPos::new(22, 11));
        paint(&mut scene, &path, Paint::Floor);
        self.set_entrance(&mut scene, Some(false));
        scene.ambient = LightLevel::Dark;
        scene
            .add_light(LightSource::torch(CellPos::new(door.x - 2, door.y)))
            .expect("inside tower");
        scene
            .add_light(LightSource::torch(CellPos::new(20, 9)))
            .expect("inside reference room");
        scene.fog_mut().set_all(grid, true);
        scene
    }
}

/// Coordinates in texture cells. Depth is positive inside the wall, negative in its shadow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub depth: f32,
    pub uv: [f32; 2],
    pub indoors: bool,
}

impl Surface {
    #[must_use]
    pub fn stone(self) -> bool {
        self.depth > 0.0
    }
}

/// Sample the visual contour in grid coordinates. The pilot room on the right
/// retains the ordinary tile renderer. Use the sanitised scene for player pixels.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn surface(tower: Tower, scene: &Scene, x: f32, y: f32) -> Surface {
    let pos = CellPos::new(x as u32, y as u32);
    let kind = scene.cell(pos).map_or(CellKind::Void, |c| c.kind);
    let dx = x - tower.center.x as f32 - 0.5;
    let dy = y - tower.center.y as f32 - 0.5;
    let r = tower.radius as f32;
    let radial = (dx * dx + dy * dy).sqrt() - r;
    let fx = x.fract() - 0.5;
    let fy = y.fract() - 0.5;
    let local = (fx * fx + fy * fy).sqrt();
    let door = tower.door();
    // With a solid entrance (also a secret door in the public projection),
    // keep the circular course through the junction. The approach meets its outside.
    let arc = dx < r - 0.5
        || (dx < r + 0.5 && dy.abs() > 1.5)
        || (radial <= 0.48
            && scene
                .cell(door)
                .is_some_and(|cell| cell.kind == CellKind::Wall));
    let (mut depth, uv) = if arc {
        let mut depth = 0.48 - radial.abs();
        // A removed stone must leave an actual hole at that grid position.
        if kind == CellKind::Floor
            && pos == CellPos::new(tower.center.x, tower.center.y - tower.radius)
        {
            depth = -1.0;
        }
        (depth, [dy.atan2(dx) * r, radial + 0.5])
    } else {
        // Interpolate the four nearest samples of the straight/diagonal section.
        // Saddle points stay closed, as in the four-neighbour room flood.
        let (sx, sy) = ((x - 0.5).max(0.0), (y - 0.5).max(0.0));
        let (col, top) = (sx as u32, sy as u32);
        let solid = |x, y| {
            f32::from(
                scene
                    .cell(CellPos::new(x, y))
                    .is_some_and(|c| c.kind == CellKind::Wall),
            )
        };
        let row = |y| solid(col, y) * (1.0 - sx.fract()) + solid(col + 1, y) * sx.fract();
        let weight = row(top) * (1.0 - sy.fract()) + row(top + 1) * sy.fract();
        let angle = (9.0 - door.y as f32).atan2(3.0);
        let (sin, cos) = angle.sin_cos();
        let mut depth = weight - 0.47;
        // At 45 degrees the supercover alternates two half-steps. Project
        // onto their common axis, blending back to the cells at both ends.
        if door.y == 6 {
            let along = x + y;
            let blend = (along - 20.0).min(26.0 - along).clamp(0.0, 1.0);
            let across = (y - x + 6.5).abs();
            depth +=
                blend * ((0.71 - (across - 2.0).abs()) * std::f32::consts::FRAC_1_SQRT_2 - depth);
        }
        (depth, [x * cos + y * sin, y * cos - x * sin])
    };
    // A blocked centre always reads as stone. Keep the full inscribed base
    // clear in every other cell, even at a tight bend in the approach.
    if kind == CellKind::Wall {
        depth = depth.max(0.09 - local);
    } else {
        depth = depth.min(local - 0.5);
    }
    if pos == door && kind != CellKind::Wall {
        depth = -1.0;
    }
    let indoors = if arc {
        radial < 0.0
    } else if kind == CellKind::Wall {
        let progress = ((x - 13.0) / 3.0).clamp(0.0, 1.0);
        let path_y = (9.0 - door.y as f32).mul_add(progress, door.y as f32 + 0.5);
        radial < 0.0 || (dx >= r && (y - path_y).abs() < 1.5)
    } else {
        kind != CellKind::Void
    };
    Surface { depth, uv, indoors }
}

use crate::{menu::Command, session::Session};

#[derive(Debug, Clone, Copy)]
pub enum Action {
    Build(Tower),
    Door,
    Secret,
    Remove,
    Toggle,
    Break,
    Fog,
    Light,
    Route,
    Undo,
}

/// Session undo owns the geometry along with the rest of the scene.
#[derive(Default, Debug)]
pub struct Study {
    pub tower: Tower,
}

impl Study {
    /// # Errors
    /// Returns the normal store error if this test profile cannot be written.
    pub fn save(
        &self,
        session: &Session,
        dir: &std::path::Path,
    ) -> Result<(), crate::store::StoreError> {
        crate::store::save_scene(dir, "geometry-pilot", &session.scene)
    }

    /// Read and verify a pilot checkpoint before replacing anything in memory.
    /// # Errors
    /// Leaves the current session intact on invalid or unrelated files.
    pub fn load(
        &mut self,
        session: &mut Session,
        dir: &std::path::Path,
    ) -> Result<(), crate::store::StoreError> {
        let scene = crate::store::read_scene(&crate::store::scene_path(dir, "geometry-pilot"))?;
        let tower = Tower::from_scene(&scene)
            .filter(|_| {
                scene.grid().cols() == 24 && scene.grid().rows() == 13 && scene.floors().len() == 1
            })
            .ok_or_else(|| crate::files::FileError::Invalid("not a pilot scene".into()))?;
        session.open_scene(scene, session.viewport);
        self.tower = tower;
        Ok(())
    }

    pub fn apply(&mut self, session: &mut Session, action: Action) {
        session.apply(None, Command::ClearRoute);
        let old = self.tower;
        let door = old.door();
        if matches!(action, Action::Undo) {
            session.apply(None, Command::Undo);
            self.tower = Tower::from_scene(&session.scene).unwrap_or(old);
            return;
        }
        if matches!(action, Action::Route) {
            session.apply(None, Command::RoutePoint(old.center));
            session.apply(None, Command::RoutePoint(CellPos::new(19, 9)));
            return;
        }
        session.begin_edit();
        let scene = &mut session.scene;
        match action {
            Action::Build(tower) => {
                let mut next = tower.build();
                next.fog_mut().clone_from(scene.fog());
                next.ambient = scene.ambient;
                *scene = next;
                self.tower = tower;
            }
            Action::Toggle => {
                let _ = scene.toggle_door(door);
            }
            Action::Door => old.set_entrance(scene, Some(false)),
            Action::Secret => old.set_entrance(scene, Some(true)),
            Action::Remove => old.set_entrance(scene, None),
            Action::Break => {
                crate::edit::remove_walls(
                    scene,
                    &[CellPos::new(old.center.x, old.center.y - old.radius)],
                );
            }
            Action::Light => {
                scene.ambient = if scene.ambient == LightLevel::Dark {
                    LightLevel::Bright
                } else {
                    LightLevel::Dark
                }
            }
            Action::Fog => {
                let grid = scene.grid();
                let visible = scene.fog().is_revealed(grid, CellPos::new(19, 9));
                scene.fog_mut().set_all(grid, !visible);
                if visible {
                    for pos in crate::edit::room_cells(scene, old.center, true) {
                        scene.fog_mut().set_revealed(grid, pos, true);
                    }
                }
            }
            Action::Undo | Action::Route => return,
        }
        session.finish_edit();
    }
}
