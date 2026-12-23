//! Auto-select a second storey and connect it to the entrance level.
use super::{
    Dungeon, GenerationError, Options,
    geometry::{Geometry, index, positions},
    landscape::paint,
};
use crate::{
    light::LightSource,
    pack::{TexturePack, generation::SceneTheme},
    scene::{CellKind, Landing, RoofMaterial, Stair},
};

impl Dungeon {
    pub(super) fn add_storey(
        &mut self,
        options: Options,
        theme: &SceneTheme,
        pack: &TexturePack,
    ) -> Result<(), GenerationError> {
        let grid = options.grid;
        // Avoid adding a second full grid to maps near the save size limit.
        if options.rooms < 4
            || !super::geometry::can_loop(grid)
            || !(768..=400_000).contains(&grid.cell_count())
        {
            return Ok(());
        }
        let Some((above, passage, zones)) = storey_plan(&theme.id) else {
            return Ok(());
        };
        let mut level = Geometry::new(options, &theme.id, true).map_err(GenerationError::Size)?;
        let hall = paint(theme, passage, pack);
        let palettes: Vec<_> = level
            .rooms
            .iter_mut()
            .enumerate()
            .map(|(i, room)| {
                room.role = zones[i % zones.len()];
                paint(theme, room.role, pack)
            })
            .collect();
        let name = if above {
            "2"
        } else {
            crate::tr!("Подземный этаж", "Basement")
        };
        let scene = &mut self.base;
        let floor = scene
            .insert_floor(name, above)
            .ok_or(GenerationError::Disconnected)?;
        scene.fog_mut().set_all(grid, false);
        scene.ambient = scene.at_floor(0).ambient;
        let cave = matches!(theme.id.as_str(), "starter_caves" | "crypt_cave");
        for pos in positions(grid) {
            let i = index(grid, pos);
            let cell = match level.kinds[i] {
                CellKind::Wall => hall.wall.unwrap_or(crate::scene::Cell {
                    kind: CellKind::Wall,
                    ..hall.ground
                }),
                CellKind::Floor => level.room_at[i].map_or(hall.ground, |r| palettes[r].ground),
                CellKind::Door { .. } if cave => hall.ground,
                kind @ CellKind::Door { .. } => crate::scene::Cell {
                    kind,
                    ..hall.ground
                },
                _ => continue,
            };
            let _ = scene.set_cell(pos, cell);
            if cave {
                scene.set_cover(pos, RoofMaterial::Rock);
            }
        }
        for (i, room) in level.rooms.iter().enumerate() {
            if cave && !matches!(room.role, "cavern_chamber" | "cave_passage") {
                for p in room.floor_cells().chain(room.wall_cells()) {
                    scene.set_cover(p, RoofMaterial::Clay);
                    let j = index(grid, p);
                    if let kind @ CellKind::Door { .. } = level.kinds[j] {
                        let _ = scene.set_cell(
                            p,
                            crate::scene::Cell {
                                kind,
                                ..palettes[i].ground
                            },
                        );
                    }
                }
            }
            if let Some(pos) = room
                .wall_cells()
                .find(|&p| level.kinds[index(grid, p)] == CellKind::Wall)
            {
                let _ = scene.add_light(LightSource::torch(pos));
            }
        }
        level.finish_contours(scene);
        // Each centre already has a protected 3x3 landing, including the full flight.
        let landings = if theme.id == "castle" {
            [0, (level.rooms.len() - 1) / 3 * 3]
        } else {
            [1, level.rooms.len() - 2]
        };
        for i in landings {
            let cell = level.rooms[i].center();
            scene.stairs.push(Stair {
                ends: [Landing { floor: 0, cell }, Landing { floor, cell }],
                open: true,
                positions: Vec::new(),
                manual_ft: None,
            });
        }
        scene.select_floor(0);
        self.extra = Some(level);
        if !self.reaches_goals(&self.base, pack) {
            return Err(GenerationError::Disconnected);
        }
        Ok(())
    }
}

fn storey_plan(id: &str) -> Option<(bool, &'static str, &'static [&'static str])> {
    Some(match id {
        "stone_dungeon" => (
            false,
            "corridor",
            &["prison", "storeroom", "guardroom", "hall"],
        ),
        "starter_caves" => (
            false,
            "natural_passage",
            &["cavern_chamber", "burial_vault", "mine_shelter"],
        ),
        "crypt_cave" => (
            false,
            "cave_passage",
            &["abandoned_cell", "cave_passage", "burial_chamber"],
        ),
        "tavern_house" => (
            true,
            "common_room",
            &["bedroom", "storeroom", "bedroom", "common_room"],
        ),
        "castle" => (true, "gate", &["keep", "gate", "keep"]),
        _ => return None,
    })
}
