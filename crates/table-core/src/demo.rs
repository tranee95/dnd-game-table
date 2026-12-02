//! A small built-in scene to try the table before the editor exists.

pub mod starter;

use crate::grid::{CellPos, GridSize};
use crate::light::{LightLevel, LightSource};
use crate::scene::{Blocks, Cell, CellKind, NewObject, Rotation, Scene, ThemeId};

/// Door between the two rooms of [`demo_tavern`].
pub const DEMO_DOOR: CellPos = CellPos::new(14, 6);

/// Two rooms divided by a wall with a door, a torch in each room, darkness outside.
#[must_use]
pub fn demo_tavern() -> Scene {
    const COLS: u32 = 24;
    const ROWS: u32 = 14;
    let grid = GridSize::new(COLS, ROWS).unwrap_or_else(|_| unreachable!("constant size"));
    let mut scene = Scene::new("Таверна (демо)", grid, ThemeId(0));
    let cell = |kind| Cell {
        kind,
        theme: ThemeId(0),
        look: 0,
    };
    for y in 0..ROWS {
        for x in 0..COLS {
            let pos = CellPos::new(x, y);
            let border = x == 0 || y == 0 || x == COLS - 1 || y == ROWS - 1;
            let kind = if pos == DEMO_DOOR {
                CellKind::Door {
                    open: false,
                    secret: false,
                }
            } else if border || x == DEMO_DOOR.x {
                CellKind::Wall
            } else {
                CellKind::Floor
            };
            // Every position is inside the grid built above.
            let _ = scene.set_cell(pos, cell(kind));
        }
    }
    for torch in [CellPos::new(11, 6), CellPos::new(20, 10)] {
        let _ = scene.add_light(LightSource::torch(torch));
    }
    scene.ambient = LightLevel::Dark;
    // Props named after the shipped texture pack. Nothing here blocks light.
    let furniture = [
        ("bar_counter", 3, 1, 8, 1),
        ("table_round_chairs", 3, 4, 2, 2),
        ("table_round_chairs", 8, 8, 2, 2),
        ("table_round_four", 4, 9, 2, 2),
        ("barrels_row", 1, 12, 3, 1),
        ("bench", 9, 12, 4, 1),
        ("bed", 20, 1, 2, 1),
        ("bed", 20, 3, 2, 1),
        ("table_long", 17, 6, 1, 4),
        ("crate", 15, 12, 1, 1),
        ("barrel", 16, 12, 1, 1),
    ];
    for (prop, x, y, width, height) in furniture {
        let _ = scene.add_object(NewObject {
            prop: prop.into(),
            pos: CellPos::new(x, y),
            width,
            height,
            rotation: Rotation::R0,
            blocks: Blocks {
                movement: true,
                light: false,
                areas: false,
            },
        });
    }
    let rect =
        |x0: u32, x1: u32| (0..ROWS).flat_map(move |y| (x0..=x1).map(move |x| CellPos::new(x, y)));
    // The door belongs to the first room, which players enter first.
    let _ = scene
        .fog_mut()
        .add_area(grid, "Общий зал", rect(0, DEMO_DOOR.x));
    let _ = scene
        .fog_mut()
        .add_area(grid, "Задняя комната", rect(DEMO_DOOR.x + 1, COLS - 1));
    scene
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::compute_lightmap;

    #[test]
    fn demo_is_a_valid_scene_with_a_closed_door_and_two_torches() {
        let s = demo_tavern();
        assert_eq!(s.validate(), Ok(()));
        assert_eq!(
            s.cell(DEMO_DOOR).unwrap().kind,
            CellKind::Door {
                open: false,
                secret: false
            }
        );
        assert_eq!(s.lights().len(), 2);
        assert_eq!(s.ambient, LightLevel::Dark);
    }

    #[test]
    fn demo_starts_hidden_with_two_room_areas() {
        let s = demo_tavern();
        let g = s.grid();
        let areas = s.fog().areas();
        assert_eq!(areas.len(), 2);
        assert!(!s.fog().is_revealed(g, CellPos::new(5, 5)));
        assert_eq!(s.fog().area_at(CellPos::new(5, 5)), Some(areas[0].id));
        assert_eq!(s.fog().area_at(CellPos::new(18, 5)), Some(areas[1].id));
        assert_eq!(
            s.fog().area_at(DEMO_DOOR),
            Some(areas[0].id),
            "door opens with the first room"
        );
    }

    #[test]
    fn demo_furniture_stands_on_the_floor() {
        let s = demo_tavern();
        assert!(s.objects().len() >= 6);
        for o in s.objects() {
            let (w, h) = o.footprint();
            for y in o.pos.y..o.pos.y + h {
                for x in o.pos.x..o.pos.x + w {
                    let kind = s.cell(CellPos::new(x, y)).unwrap().kind;
                    assert_eq!(kind, CellKind::Floor, "{} at {x}, {y}", o.prop);
                }
            }
        }
    }

    #[test]
    fn opening_the_door_lets_light_into_the_corridor() {
        let mut s = demo_tavern();
        let behind = CellPos::new(DEMO_DOOR.x + 1, DEMO_DOOR.y);
        let closed = compute_lightmap(&s, s.ambient, &s.light_sources());
        s.toggle_door(DEMO_DOOR).unwrap();
        let open = compute_lightmap(&s, s.ambient, &s.light_sources());
        assert!(open.get(behind) >= closed.get(behind));
        assert_ne!(open, closed);
    }
}
