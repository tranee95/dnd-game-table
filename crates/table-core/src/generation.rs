//! Deterministic editable map plans. The preview owns the plan and seeds; files store a Scene.

mod district;
mod geometry;
mod landscape;
mod network;
mod river;
mod storey;
mod terrain;

use crate::grid::{CellPos, GridSize};
use crate::light::LightSource;
use crate::pack::generation::{SceneTheme, SceneZone};
use crate::pack::{Prop, TexturePack};
use crate::placement::{self, Placement};
use crate::scene::{Cell, CellKind, Rotation, Scene};
use geometry::{Geometry, Room, adjacent, index, positions};
use terrain::{Fields, hash, noise_key};

pub use terrain::{NaturalArea, dress_woodland};

pub const DUNGEON_THEME: &str = "stone_dungeon";
pub const MAX_ROOMS: u16 = 64;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Density {
    Sparse,
    #[default]
    Normal,
    Dense,
}

impl Density {
    const fn attempts(self) -> usize {
        match self {
            Self::Sparse => 1,
            Self::Normal => 3,
            Self::Dense => 6,
        }
    }

    const fn woodland_chance(self) -> f64 {
        match self {
            Self::Sparse => 0.15,
            Self::Normal => 0.30,
            Self::Dense => 0.50,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub grid: GridSize,
    pub rooms: u16,
    pub seed: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeError {
    pub suggested: GridSize,
    pub rooms: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenerationError {
    Size(SizeError),
    Disconnected,
}

/// Suggested room count for a quick encounter, based on usable space.
#[must_use]
pub fn default_rooms(grid: GridSize) -> u16 {
    let capacity = geometry::capacity(grid);
    let minimum = if geometry::can_loop(grid) { 4 } else { 1 };
    let target = (grid.cell_count() / 132).clamp(minimum, u64::from(MAX_ROOMS));
    u16::try_from(target.min(u64::from(capacity.max(1)))).unwrap_or(1)
}

#[derive(Debug)]
pub struct Dungeon {
    options: Options,
    geometry: Geometry,
    extra: Option<Geometry>,
    base: Scene,
    outdoor: bool,
}

impl Dungeon {
    /// Fixes geometry, protected cells, material patches and light before any furniture.
    ///
    /// # Errors
    /// Returns a feasible grid and room count when the request exceeds the generator's capacity,
    /// or a layout error if planned targets cannot be connected.
    pub fn new(
        options: Options,
        theme: &SceneTheme,
        pack: &TexturePack,
    ) -> Result<Self, GenerationError> {
        let layout_seed = if theme.id == DUNGEON_THEME {
            options.seed
        } else {
            noise_key(options.seed, theme.id.as_bytes())
        };
        let layout = Options {
            seed: layout_seed,
            ..options
        };
        let geometry = Geometry::new(layout, &theme.id, false).map_err(GenerationError::Size)?;
        let mut plan = if theme.id == DUNGEON_THEME {
            Self::stone_dungeon(options, theme, pack, geometry)?
        } else {
            landscape::generate(options, theme, pack, geometry)?
        };
        plan.geometry.finish_contours(&mut plan.base);
        plan.add_storey(layout, theme, pack)?;
        Self::light_columns(&mut plan.base, &plan.geometry, theme, pack);
        if let Some(level) = &plan.extra {
            plan.base.select_floor(1);
            Self::light_columns(&mut plan.base, level, theme, pack);
            plan.base.select_floor(0);
        }
        Ok(plan)
    }

    fn stone_dungeon(
        options: Options,
        theme: &SceneTheme,
        pack: &TexturePack,
        geometry: Geometry,
    ) -> Result<Self, GenerationError> {
        let grid = options.grid;
        let fields = Fields::new(options.seed, grid);
        let wall = material(theme, pack, "hall", CellKind::Wall, 0.0).unwrap_or(Cell {
            kind: CellKind::Wall,
            ..Cell::default()
        });
        let floor = material(theme, pack, "hall", CellKind::Floor, 0.0).unwrap_or(Cell {
            kind: CellKind::Floor,
            ..wall
        });
        let outside =
            material(theme, pack, "surrounding_rock", CellKind::Void, 0.0).unwrap_or(Cell {
                kind: CellKind::Void,
                ..floor
            });
        let corridor = material(theme, pack, "corridor", CellKind::Floor, 0.0).unwrap_or(floor);
        let entry =
            material(theme, pack, "entrance_ground", CellKind::Void, 0.0).unwrap_or(outside);
        let room_floors: Vec<_> = geometry
            .rooms
            .iter()
            .map(|room| {
                material(
                    theme,
                    pack,
                    room.role,
                    CellKind::Floor,
                    fields.suitability(room.center()),
                )
                .unwrap_or(floor)
            })
            .collect();
        let mut base = Scene::new(
            crate::tr!("Каменное подземелье", "Stone dungeon"),
            grid,
            floor.theme,
        );
        for pos in positions(grid) {
            let i = index(grid, pos);
            let cell = match geometry.kinds[i] {
                CellKind::Wall => wall,
                CellKind::Floor => geometry.room_at[i].map_or(corridor, |room| room_floors[room]),
                kind @ CellKind::Door { .. } => Cell { kind, ..wall },
                _ if geometry.goals[0].x.abs_diff(pos.x) < 2 && pos.y < 2 => entry,
                _ => outside,
            };
            let _ = base.set_cell(pos, cell);
        }
        geometry.light_rooms(&mut base);
        for pos in positions(grid) {
            let i = index(grid, pos);
            if (pos.x + pos.y) % 5 == 0
                && geometry.room_at[i].is_none()
                && geometry.kinds[i] == CellKind::Floor
                && let Some(sconce) = adjacent(grid, pos).find(|&cell| {
                    geometry.kinds[index(grid, cell)] == CellKind::Wall
                        && base.lights().iter().all(|light| light.source.pos != cell)
                })
            {
                let _ = base.add_light(LightSource::torch(sconce));
            }
        }
        // Reveal the approach up to the first door for the GM's eventual opening of the curtain.
        let entrance = geometry.goals[0];
        for y in 0..grid.rows() {
            let pos = CellPos::new(entrance.x, y);
            let kind = geometry.kinds[index(grid, pos)];
            for x in entrance.x.saturating_sub(1)..=(entrance.x + 1).min(grid.cols() - 1) {
                base.fog_mut().set_revealed(grid, CellPos::new(x, y), true);
            }
            if kind.opening().is_some() {
                break;
            }
        }
        let plan = Self {
            options,
            geometry,
            outdoor: false,
            extra: None,
            base,
        };
        if !plan.reaches_goals(&plan.base, pack) {
            return Err(GenerationError::Disconnected);
        }
        Ok(plan)
    }

    /// Ordered entrance, room targets and exit.
    #[must_use]
    pub fn goals(&self) -> &[CellPos] {
        &self.geometry.goals
    }

    #[must_use]
    pub fn reserved(&self, pos: CellPos) -> bool {
        self.options.grid.contains(pos) && self.geometry.reserved[index(self.options.grid, pos)]
    }

    /// Returns a normal editable scene, deriving only props from the furnishing variant.
    #[must_use]
    pub fn furnish(
        &self,
        density: Density,
        variant: u64,
        theme: &SceneTheme,
        pack: &TexturePack,
    ) -> Scene {
        let mut scene = self.base.clone();
        let key = noise_key(self.options.seed, b"objects") ^ hash(variant);
        Self::furnish_rooms(&mut scene, &self.geometry, theme, pack, density, key);
        if matches!(theme.id.as_str(), "starter_forest" | "roads_crossings") {
            landscape::woodland(self, &mut scene, density, key, pack, theme);
        }
        if let Some(level) = &self.extra {
            scene.select_floor(1);
            Self::furnish_rooms(
                &mut scene,
                level,
                theme,
                pack,
                density,
                noise_key(key, b"storey"),
            );
            scene.select_floor(0);
        }
        if self.reaches_goals(&scene, pack) {
            scene
        } else {
            self.base.clone()
        }
    }

    // Allocate permanent fixtures before any variant-dependent objects.
    // Both floors draw object and light IDs from the same sequence.
    fn light_columns(
        scene: &mut Scene,
        geometry: &Geometry,
        theme: &SceneTheme,
        pack: &TexturePack,
    ) {
        let Some(column) = pack
            .prop("column_stone")
            .filter(|p| p.width == 1 && p.height == 1)
        else {
            return;
        };
        for room in &geometry.rooms {
            if matches!(room.role, "hall" | "keep" | "keep_hall" | "burial_chamber")
                && zone(theme, room.role).is_some_and(|z| z.props.contains(&column.id))
                && let Some(points) = room.columns()
                && points.iter().all(|&p| {
                    room.contains(p)
                        && !geometry.reserved[index(scene.grid(), p)]
                        && placement::fits(
                            scene,
                            &pack.props,
                            &placement::ghost(&column.place(p, Rotation::R0)),
                            column.placement,
                        )
                })
            {
                for p in points {
                    let _ = scene.add_object(column.place(p, Rotation::R0));
                    let _ = scene.add_light(LightSource::torch(p));
                }
            }
        }
    }

    fn furnish_rooms(
        scene: &mut Scene,
        geometry: &Geometry,
        theme: &SceneTheme,
        pack: &TexturePack,
        density: Density,
        key: u64,
    ) {
        for (i, room) in geometry.rooms.iter().enumerate() {
            let Some(zone) = zone(theme, room.role) else {
                continue;
            };
            let room_key = hash(key ^ i as u64);
            let mut furniture: Vec<_> = zone.props.iter().filter_map(|id| pack.prop(id)).collect();
            if room.columns().is_some_and(|points| {
                points
                    .iter()
                    .all(|&p| scene.object_at(p).is_some_and(|o| o.prop == "column_stone"))
            }) {
                furniture.retain(|p| p.id != "column_stone");
            }
            furniture.sort_by_key(|prop| {
                (
                    prop.placement == Placement::OnTop,
                    std::cmp::Reverse(prop.width * prop.height),
                    hash(room_key ^ noise_key(0, prop.id.as_bytes())),
                )
            });
            for prop in furniture
                .into_iter()
                .filter(|prop| prop.placement != Placement::Crossing)
                .take(density.attempts())
            {
                Self::place_prop(
                    scene,
                    geometry,
                    room,
                    prop,
                    pack,
                    room_key ^ noise_key(0, prop.id.as_bytes()),
                );
            }
        }
    }

    /// Advances the object seed, skipping repeated placements in constrained rooms.
    #[must_use]
    pub fn next_furnishing(
        &self,
        density: Density,
        mut variant: u64,
        current: &Scene,
        theme: &SceneTheme,
        pack: &TexturePack,
    ) -> Option<(u64, Scene)> {
        let current_layout = furnishing_layout(current);
        // A room with no suitable props may have only one possible furnishing.
        for _ in 0..16 {
            variant = variant.wrapping_add(1);
            let next = self.furnish(density, variant, theme, pack);
            if furnishing_layout(&next) != current_layout {
                return Some((variant, next));
            }
        }
        None
    }

    fn place_prop(
        scene: &mut Scene,
        geometry: &Geometry,
        room: &Room,
        prop: &Prop,
        pack: &TexturePack,
        key: u64,
    ) {
        let mut candidates: Vec<_> = if prop.placement == Placement::InWall {
            room.wall_cells().collect()
        } else {
            room.floor_cells().collect()
        };
        candidates.sort_by_key(|&pos| terrain::coordinate_hash(key, pos.x, pos.y));
        for pos in candidates {
            let turn = (terrain::coordinate_hash(key ^ 1, pos.x, pos.y) % 4) as usize;
            let turns = [Rotation::R0, Rotation::R90, Rotation::R180, Rotation::R270];
            for rotation in turns.into_iter().cycle().skip(turn).take(4) {
                let new = prop.place(pos, rotation);
                let ghost = placement::ghost(&new);
                let (width, height) = ghost.footprint();
                let clear = (pos.y..pos.y + height).all(|y| {
                    (pos.x..pos.x + width).all(|x| {
                        let cell = CellPos::new(x, y);
                        scene.grid().contains(cell)
                            && !geometry.reserved[index(scene.grid(), cell)]
                            && if prop.placement == Placement::InWall {
                                room.wall_cells().any(|wall| wall == cell)
                                    && scene.lights().iter().all(|light| light.source.pos != cell)
                            } else {
                                room.contains(cell)
                            }
                    })
                });
                if clear
                    && placement::fits(scene, &pack.props, &ghost, prop.placement)
                    && let Ok(added) = scene.add_object(new)
                {
                    // Placement checks the new object against existing props. Some rules
                    // are asymmetric, so also validate each overlapping older footprint.
                    let valid = scene.objects().iter().filter(|o| o.id != added).all(|o| {
                        let (w, h) = o.footprint();
                        o.pos.x >= pos.x + width
                            || o.pos.y >= pos.y + height
                            || pos.x >= o.pos.x + w
                            || pos.y >= o.pos.y + h
                            || !placement::breaks_rules(scene, &pack.props, o.id)
                    });
                    if valid {
                        return;
                    }
                    scene.remove_object(added);
                }
            }
        }
    }

    /// Checks all targets on each floor and a connecting flight. Doors are openable.
    #[must_use]
    pub fn reaches_goals(&self, scene: &Scene, pack: &TexturePack) -> bool {
        geometry::reachable(&scene.at_floor(0), pack, &self.geometry.goals, self.outdoor)
            && self.extra.as_ref().is_none_or(|level| {
                scene.floors().len() == 2
                    && scene.stairs().iter().any(|stair| {
                        stair.open && self.base.stairs().iter().any(|s| s.ends == stair.ends)
                    })
                    && geometry::reachable(&scene.at_floor(1), pack, &level.goals, false)
            })
    }
}

type PlacementKey<'a> = (usize, CellPos, &'a str, (u32, u32), u8, [bool; 3]);

fn furnishing_layout(scene: &Scene) -> Vec<PlacementKey<'_>> {
    // The variant controls placement order, which assigns fresh object IDs.
    let mut placements: Vec<_> = scene
        .floor_assets()
        .enumerate()
        .flat_map(|(level, (_, objects))| {
            objects.iter().map(move |object| {
                (
                    level,
                    object.pos,
                    object.prop.as_str(),
                    (object.width, object.height),
                    object.rotation.quarter_turns(),
                    [
                        object.blocks.movement,
                        object.blocks.light,
                        object.blocks.areas,
                    ],
                )
            })
        })
        .collect();
    placements.sort_unstable();
    placements
}

fn zone<'a>(theme: &'a SceneTheme, id: &str) -> Option<&'a SceneZone> {
    theme.zones.iter().find(|zone| zone.id == id)
}

fn material(
    theme: &SceneTheme,
    pack: &TexturePack,
    id: &str,
    kind: CellKind,
    moisture: f64,
) -> Option<Cell> {
    let palette = pack.catalog(kind);
    let mut choices = zone(theme, id)?.materials.iter().filter_map(|id| {
        palette
            .iter()
            .find(|(_, _, item)| item.id == *id && !item.flow)
            .map(|&(theme, look, _)| Cell { kind, theme, look })
    });
    let base = choices.next()?;
    Some(if moisture >= 0.55 {
        choices.next().unwrap_or(base)
    } else {
        base
    })
}
