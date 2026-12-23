use super::{
    Dungeon, GenerationError, Options,
    geometry::{Geometry, index, positions},
    terrain::Fields,
};
use crate::{
    grid::CellPos,
    light::LightSource,
    pack::{TexturePack, generation::SceneTheme},
    scene::{Cell, CellKind, Scene},
};

struct Landscape {
    ground: &'static str,
    path: &'static str,
    rooms: &'static [&'static str],
    enclosed: &'static [&'static str],
}

impl Landscape {
    fn for_theme(id: &str) -> Self {
        let (ground, path, rooms, enclosed): (_, _, &[_], &[_]) = match id {
            "tavern_house" => (
                "approach",
                "common_room",
                &["common_room", "kitchen", "bedroom", "storeroom"],
                &["common_room", "kitchen", "bedroom", "storeroom"],
            ),
            "castle" => (
                "courtyard",
                "gate",
                &["keep", "courtyard", "gate"],
                &["keep"],
            ),
            "starter_city" => (
                "backyard",
                "street",
                &["public_square", "tavern", "chapel", "smithy"],
                &["tavern", "chapel", "smithy"],
            ),
            "starter_marsh" => (
                "raised_walkway",
                "raised_walkway",
                &["raised_walkway", "flooded_ruins", "bog_shelter"],
                &["bog_shelter"],
            ),
            "starter_caves" => (
                "natural_passage",
                "natural_passage",
                &["cavern_chamber", "burial_vault", "mine_shelter"],
                &["burial_vault"],
            ),
            "crypt_cave" => (
                "surrounding_rock",
                "cave_passage",
                &["burial_chamber", "cave_passage", "abandoned_cell"],
                &["burial_chamber", "abandoned_cell"],
            ),
            "starter_coast" => (
                "shore",
                "wharf",
                &["shore", "wharf", "coastal_shrine"],
                &["coastal_shrine"],
            ),
            "starter_desert" => (
                "caravan_trail",
                "caravan_trail",
                &["market", "courtyard", "tomb"],
                &["tomb"],
            ),
            "starter_frost" => (
                "snow_approach",
                "fortified_courtyard",
                &["fortified_courtyard", "keep_hall", "winter_lodge", "chapel"],
                &["keep_hall", "winter_lodge", "chapel"],
            ),
            "starter_volcanic" => (
                "caldera",
                "ash_road",
                &["forge", "caldera", "caldera_temple"],
                &["forge", "caldera_temple"],
            ),
            "roads_crossings" => (
                "woodland_edge",
                "road",
                &["riverbank", "checkpoint", "cargo_shed", "roadside_ruins"],
                &["cargo_shed"],
            ),
            _ => (
                "trail",
                "trail",
                &["trail", "ruined_shrine", "trail", "lodge"],
                &["lodge"],
            ),
        };
        Self {
            ground,
            path,
            rooms,
            enclosed,
        }
    }
}

pub(super) struct Paint {
    pub(super) ground: Cell,
    pub(super) wall: Option<Cell>,
    flow: Option<Cell>,
    outside: Option<Cell>,
}

pub(super) fn paint(theme: &SceneTheme, id: &str, pack: &TexturePack) -> Paint {
    let zone = theme.zones.iter().find(|zone| zone.id == id);
    let resolve = |kind, flow| {
        let catalog = pack.catalog(kind);
        zone?.materials.iter().find_map(|id| {
            catalog
                .iter()
                .find(|(_, _, asset)| asset.id == *id && asset.flow == flow)
                .map(|&(theme, look, _)| Cell { kind, theme, look })
        })
    };
    let outside = resolve(CellKind::Void, false);
    Paint {
        ground: resolve(CellKind::Floor, false)
            .or(outside)
            .unwrap_or_default(),
        wall: resolve(CellKind::Wall, false),
        flow: resolve(CellKind::Void, true).or_else(|| resolve(CellKind::Floor, true)),
        outside,
    }
}

fn water(theme: &SceneTheme, pack: &TexturePack) -> Option<Cell> {
    let liquid = match theme.id.as_str() {
        "starter_coast" => "tidal_channel",
        "roads_crossings" => "river_channel",
        "starter_marsh" => "channel",
        "starter_volcanic" => "fissure",
        _ => "",
    };
    paint(theme, liquid, pack).flow
}

pub(super) fn generate(
    options: Options,
    theme: &SceneTheme,
    pack: &TexturePack,
    mut geometry: Geometry,
) -> Result<Dungeon, GenerationError> {
    let layout = Landscape::for_theme(&theme.id);
    let grid = options.grid;
    let fields = Fields::new(options.seed, grid);
    let path = paint(theme, layout.path, pack);
    let ground = paint(theme, layout.ground, pack);
    let liquid = water(theme, pack);
    let mut scene = Scene::new(
        crate::tr!(&theme.name, &theme.name_en),
        grid,
        path.ground.theme,
    );
    let cave = matches!(theme.id.as_str(), "starter_caves" | "crypt_cave");
    let (walls, floors) = room_palettes(&mut geometry, grid, &layout, theme, pack);
    let ridge = paint(theme, "keep_hall", pack).wall;
    let default_threshold = theme
        .zones
        .iter()
        .find_map(|zone| super::material(theme, pack, &zone.id, CellKind::Floor, 0.0))
        .unwrap_or(path.ground);
    for pos in positions(grid) {
        let i = index(grid, pos);
        let field = fields.suitability(pos);
        let boundary =
            pos.x == 0 || pos.y == 0 || pos.x + 1 == grid.cols() || pos.y + 1 == grid.rows();
        let background = ground.outside.unwrap_or(ground.ground);
        let wet = match theme.id.as_str() {
            "starter_coast" => f64::from(pos.x) / f64::from(grid.cols()) > 0.42 + field * 0.34,
            "roads_crossings" => pos.y == 1,
            "starter_marsh" => field < 0.72,
            "starter_volcanic" => (0.42..0.55).contains(&field),
            _ => false,
        };
        let hallway = theme.id == "tavern_house" && geometry.kinds[i] == CellKind::Wall;
        let cell = if theme.id == "roads_crossings" && wet {
            liquid.unwrap_or(background)
        } else if let Some(room) = geometry.room_at[i] {
            floors[room]
        } else if let Some((wall, threshold)) = walls[i]
            .or(if hallway {
                path.wall.map(|w| (w, default_threshold))
            } else {
                None
            })
            .or_else(|| {
                (theme.id == "castle" && boundary)
                    .then_some(path.wall.map(|w| (w, default_threshold)))
                    .flatten()
            })
        {
            opening(
                wall,
                threshold,
                geometry.reserved[i],
                theme.id == "castle" && boundary,
            )
        } else if geometry.reserved[i] {
            path.ground
        } else if wet {
            liquid.unwrap_or(background)
        } else if theme.id == "starter_frost"
            && pos
                .y
                .abs_diff((grid.rows() + pos.x * grid.rows() / grid.cols()) / 3)
                <= grid.rows().div_ceil(28)
        {
            ridge.unwrap_or(background)
        } else if cave && geometry.kinds[i] == CellKind::Wall {
            path.wall.unwrap_or(background)
        } else {
            background
        };
        geometry.kinds[i] = cell.kind;
        let _ = scene.set_cell(pos, cell);
        if cave
            && walls[i].is_none()
            && geometry.room_at[i]
                .is_none_or(|r| !layout.enclosed.contains(&geometry.rooms[r].role))
            && cell.kind != CellKind::Void
        {
            scene.set_cover(pos, crate::scene::RoofMaterial::Rock);
        }
    }
    finish_layout(&mut scene, &mut geometry, theme, pack, path.ground);
    let plan = Dungeon {
        options,
        geometry,
        base: scene,
        outdoor: !cave,
        extra: None,
    };
    if plan.reaches_goals(&plan.base, pack) {
        Ok(plan)
    } else {
        Err(GenerationError::Disconnected)
    }
}

fn opening(wall: Cell, threshold: Cell, reserved: bool, gate: bool) -> Cell {
    if reserved {
        Cell {
            kind: if gate {
                CellKind::Gate { open: false }
            } else {
                CellKind::Door {
                    open: false,
                    secret: false,
                }
            },
            ..threshold
        }
    } else {
        wall
    }
}

type RoomWall = (Cell, Cell);

fn room_palettes(
    geometry: &mut Geometry,
    grid: crate::grid::GridSize,
    layout: &Landscape,
    theme: &SceneTheme,
    pack: &TexturePack,
) -> (Vec<Option<RoomWall>>, Vec<Cell>) {
    let mut walls = vec![None; geometry.kinds.len()];
    let mut floors = Vec::new();
    for (i, room) in geometry.rooms.iter_mut().enumerate() {
        room.role = layout.rooms[i % layout.rooms.len()];
        let palette = paint(theme, room.role, pack);
        if layout.enclosed.contains(&room.role) {
            for pos in room.wall_cells() {
                walls[index(grid, pos)] = palette.wall.map(|wall| (wall, palette.ground));
            }
        }
        floors.push(palette.ground);
    }
    (walls, floors)
}

fn finish_layout(
    scene: &mut Scene,
    geometry: &mut Geometry,
    theme: &SceneTheme,
    pack: &TexturePack,
    path: Cell,
) {
    let grid = scene.grid();
    for room in &geometry.rooms {
        if let Some(pos) = room.wall_cells().find(|&p| {
            scene
                .cell(p)
                .is_some_and(|cell| cell.kind == CellKind::Wall)
        }) {
            let _ = scene.add_light(LightSource::torch(pos));
        }
    }
    let entry = geometry.goals[0];
    if theme.id == "roads_crossings"
        && let Some(zone) = super::zone(theme, "bridge_crossing")
        && let Some(bridge) = zone.props.iter().filter_map(|id| pack.prop(id)).find(|p| {
            p.placement == crate::placement::Placement::Crossing && p.width == 3 && p.height == 1
        })
    {
        let span = bridge.place(entry, crate::scene::Rotation::R90);
        let end = CellPos::new(entry.x, entry.y + bridge.width - 1);
        for pos in [entry, end] {
            let _ = scene.set_cell(pos, path);
            geometry.kinds[index(grid, pos)] = path.kind;
            geometry.reserved[index(grid, pos)] = true;
        }
        if crate::placement::fits(
            scene,
            &pack.props,
            &crate::placement::ghost(&span),
            bridge.placement,
        ) {
            let _ = scene.add_object(span);
        }
    }
    for y in 0..grid.rows().min(3) {
        for x in entry.x.saturating_sub(1)..=(entry.x + 1).min(grid.cols() - 1) {
            scene.fog_mut().set_revealed(grid, CellPos::new(x, y), true);
        }
    }
}

/// Populate the unbuilt land alongside trails. The entire canopy must fit beyond the clearing.
pub(super) fn woodland(
    plan: &Dungeon,
    scene: &mut Scene,
    density: super::Density,
    key: u64,
    pack: &TexturePack,
    theme: &SceneTheme,
) {
    let trees: Vec<_> = super::zone(theme, "trail")
        .into_iter()
        .flat_map(|zone| &zone.props)
        .filter_map(|id| pack.prop(id))
        .filter(|prop| prop.category == "nature")
        .collect();
    if trees.is_empty() {
        return;
    }
    let grid = scene.grid();
    let (minimum_spacing, groups_per_side) = match density {
        super::Density::Sparse => (7, 16),
        super::Density::Normal => (5, 24),
        super::Density::Dense => (4, 32),
    };
    // Bound the object count on a thousand-cell map; placement checks existing footprints.
    let spacing =
        minimum_spacing.max(grid.cols().max(grid.rows()).div_ceil(groups_per_side) as usize);
    let mut planted = vec![false; plan.geometry.kinds.len()];
    for y in (0..grid.rows()).step_by(spacing) {
        for x in (0..grid.cols()).step_by(spacing) {
            let sample = super::terrain::coordinate_hash(key, x, y);
            let pos = CellPos::new(
                x + u32::from(sample & 1 != 0),
                y + u32::from(sample & 2 != 0),
            );
            let prop = trees[usize::try_from((sample >> 2) % trees.len() as u64).unwrap_or(0)];
            if pos.x + prop.width > grid.cols() || pos.y + prop.height > grid.rows() {
                continue;
            }
            let clear = (pos.y..pos.y + prop.height).all(|row| {
                (pos.x..pos.x + prop.width).all(|col| {
                    let i = index(grid, CellPos::new(col, row));
                    !planted[i]
                        && plan.geometry.room_at[i].is_none()
                        && !plan.geometry.reserved[i]
                        && plan.geometry.kinds[i] == CellKind::Void
                })
            });
            let object = prop.place(pos, crate::scene::Rotation::R0);
            if clear
                && crate::placement::fits(
                    scene,
                    &pack.props,
                    &crate::placement::ghost(&object),
                    prop.placement,
                )
                && scene.add_object(object).is_ok()
            {
                for row in pos.y..pos.y + prop.height {
                    for col in pos.x..pos.x + prop.width {
                        planted[index(grid, CellPos::new(col, row))] = true;
                    }
                }
            }
        }
    }
}
