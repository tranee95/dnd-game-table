//! Where a prop may stand: barrels and benches on the floor and never inside a wall, a mug
//! only on a table, a torch sconce only in a wall. The GM window shows a red ghost where a
//! prop cannot go, and walls are not drawn through props that stand on the floor.

use serde::{Deserialize, Serialize};

use crate::grid::CellPos;
use crate::pack::Prop;
use crate::scene::{MapObject, ObjectId, Scene};

/// Where a prop of the pack belongs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Placement {
    /// On free floor: a barrel, a bench, a tree.
    #[default]
    Floor,
    /// On the floor under furniture: a rug.
    Rug,
    /// On top of a surface prop: a mug or a candle on a table.
    OnTop,
    /// On free floor with a side against a wall: a shelf, a wardrobe.
    AgainstWall,
    /// Inside a wall: a torch sconce, a window.
    InWall,
}

/// Whether each cell under a prop lets it stand there, in the order of its footprint.
#[must_use]
pub fn check(
    _scene: &Scene,
    _props: &[Prop],
    _object: &MapObject,
    _placement: Placement,
) -> Vec<(CellPos, bool)> {
    Vec::new()
}

/// The prop can stand where `object` says, every cell of it.
#[must_use]
pub fn fits(scene: &Scene, props: &[Prop], object: &MapObject, placement: Placement) -> bool {
    check(scene, props, object, placement)
        .iter()
        .all(|&(_, ok)| ok)
}

/// A wall may be drawn in the cell: nothing but in-wall props stands there.
#[must_use]
pub fn wall_allowed(_scene: &Scene, _props: &[Prop], _cell: CellPos) -> bool {
    true
}

/// Props already on the map that stand where they could not be placed now.
#[must_use]
pub fn misplaced(_scene: &Scene, _props: &[Prop]) -> Vec<ObjectId> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::GridSize;
    use crate::scene::{Blocks, Cell, CellKind, NewObject, Rotation, ThemeId};

    /// An 8×6 room: walls round the edge, floor inside, a door in the left wall.
    fn room() -> Scene {
        let mut scene = Scene::new("room", GridSize::new(8, 6).unwrap(), ThemeId(0));
        for y in 0..6 {
            for x in 0..8 {
                let edge = x == 0 || y == 0 || x == 7 || y == 5;
                let kind = if edge {
                    CellKind::Wall
                } else {
                    CellKind::Floor
                };
                let cell = Cell {
                    kind,
                    ..Cell::default()
                };
                scene.set_cell(CellPos::new(x, y), cell).unwrap();
            }
        }
        let door = Cell {
            kind: CellKind::Door {
                open: false,
                secret: false,
            },
            ..Cell::default()
        };
        scene.set_cell(CellPos::new(0, 2), door).unwrap();
        scene
    }

    fn prop(id: &str, width: u32, height: u32, placement: Placement, surface: bool) -> Prop {
        Prop {
            id: id.into(),
            name: id.into(),
            category: "test".into(),
            file: format!("{id}.png"),
            width,
            height,
            blocks: Blocks::default(),
            placement,
            surface,
        }
    }

    fn props() -> Vec<Prop> {
        vec![
            prop("barrel", 1, 1, Placement::Floor, false),
            prop("table", 2, 1, Placement::Floor, true),
            prop("mug", 1, 1, Placement::OnTop, false),
            prop("sconce", 1, 1, Placement::InWall, false),
            prop("shelf", 2, 1, Placement::AgainstWall, false),
            prop("rug", 2, 2, Placement::Rug, false),
        ]
    }

    fn placement_of(id: &str) -> Placement {
        props()
            .into_iter()
            .find(|p| p.id == id)
            .map_or(Placement::Floor, |p| p.placement)
    }

    /// The prop as it would stand, not yet on the map.
    fn ghost(id: &str, x: u32, y: u32) -> MapObject {
        let p = props().into_iter().find(|p| p.id == id).unwrap();
        MapObject {
            id: ObjectId(u32::MAX),
            prop: p.id.clone(),
            pos: CellPos::new(x, y),
            width: p.width,
            height: p.height,
            rotation: Rotation::R0,
            blocks: p.blocks,
        }
    }

    fn put(scene: &mut Scene, id: &str, x: u32, y: u32) -> ObjectId {
        let p = props().into_iter().find(|p| p.id == id).unwrap();
        scene
            .add_object(NewObject {
                prop: p.id.clone(),
                pos: CellPos::new(x, y),
                width: p.width,
                height: p.height,
                rotation: Rotation::R0,
                blocks: p.blocks,
            })
            .unwrap()
    }

    fn can(scene: &Scene, id: &str, x: u32, y: u32) -> bool {
        fits(scene, &props(), &ghost(id, x, y), placement_of(id))
    }

    #[test]
    fn a_barrel_stands_on_floor_but_not_in_a_wall_or_a_door() {
        let scene = room();
        assert!(can(&scene, "barrel", 3, 3));
        assert!(!can(&scene, "barrel", 0, 3), "inside a wall");
        assert!(!can(&scene, "barrel", 0, 2), "in a doorway");
    }

    #[test]
    fn the_check_marks_each_cell_so_the_ghost_is_red_only_where_it_cannot_go() {
        let scene = room();
        let got = check(&scene, &props(), &ghost("table", 6, 2), Placement::Floor);
        assert_eq!(
            got,
            [(CellPos::new(6, 2), true), (CellPos::new(7, 2), false)]
        );
    }

    #[test]
    fn floor_props_do_not_overlap_but_a_rug_lies_under_them() {
        let mut scene = room();
        put(&mut scene, "barrel", 3, 3);
        assert!(!can(&scene, "barrel", 3, 3));
        assert!(
            !can(&scene, "table", 2, 3),
            "the table would cover the barrel"
        );
        assert!(can(&scene, "rug", 3, 2), "a rug lies under the barrel");
        put(&mut scene, "rug", 3, 2);
        assert!(!can(&scene, "rug", 4, 2), "rugs do not overlap");
        assert!(can(&scene, "barrel", 4, 2), "a barrel stands on the rug");
    }

    #[test]
    fn a_mug_needs_a_table_under_it() {
        let mut scene = room();
        assert!(!can(&scene, "mug", 3, 3), "on bare floor");
        put(&mut scene, "barrel", 5, 3);
        assert!(!can(&scene, "mug", 5, 3), "a barrel is no table");
        put(&mut scene, "table", 2, 3);
        assert!(can(&scene, "mug", 2, 3));
        assert!(can(&scene, "mug", 3, 3));
        put(&mut scene, "mug", 2, 3);
        assert!(!can(&scene, "mug", 2, 3), "one mug per cell");
    }

    #[test]
    fn a_sconce_goes_only_into_a_wall() {
        let mut scene = room();
        assert!(can(&scene, "sconce", 3, 0));
        assert!(!can(&scene, "sconce", 3, 3), "on the floor");
        assert!(!can(&scene, "sconce", 0, 2), "in the door");
        put(&mut scene, "sconce", 3, 0);
        assert!(!can(&scene, "sconce", 3, 0), "one per wall cell");
    }

    #[test]
    fn a_shelf_stands_against_a_wall() {
        let scene = room();
        assert!(can(&scene, "shelf", 2, 1), "along the top wall");
        assert!(!can(&scene, "shelf", 3, 3), "in the middle of the room");
        assert!(!can(&scene, "shelf", 3, 0), "inside the wall");
    }

    #[test]
    fn a_prop_being_moved_does_not_stand_in_its_own_way() {
        let mut scene = room();
        let id = put(&mut scene, "table", 2, 3);
        let mut moved = ghost("table", 3, 3);
        moved.id = id;
        assert!(fits(&scene, &props(), &moved, Placement::Floor));
    }

    #[test]
    fn walls_are_not_drawn_through_floor_props_but_go_round_sconces() {
        let mut scene = room();
        put(&mut scene, "barrel", 3, 3);
        put(&mut scene, "rug", 4, 1);
        put(&mut scene, "sconce", 3, 0);
        assert!(!wall_allowed(&scene, &props(), CellPos::new(3, 3)));
        assert!(!wall_allowed(&scene, &props(), CellPos::new(5, 2)), "a rug");
        assert!(wall_allowed(&scene, &props(), CellPos::new(3, 0)));
        assert!(wall_allowed(&scene, &props(), CellPos::new(2, 2)));
    }

    #[test]
    fn props_left_in_a_new_wall_are_called_out() {
        let mut scene = room();
        let barrel = put(&mut scene, "barrel", 3, 3);
        put(&mut scene, "table", 2, 1);
        assert_eq!(misplaced(&scene, &props()), []);
        let wall = Cell {
            kind: CellKind::Wall,
            ..Cell::default()
        };
        scene.set_cell(CellPos::new(3, 3), wall).unwrap();
        assert_eq!(misplaced(&scene, &props()), [barrel]);
    }

    #[test]
    fn unknown_props_count_as_floor_props() {
        let mut scene = room();
        scene
            .add_object(NewObject {
                prop: "lost".into(),
                pos: CellPos::new(3, 3),
                width: 1,
                height: 1,
                rotation: Rotation::R0,
                blocks: Blocks::default(),
            })
            .unwrap();
        assert!(!wall_allowed(&scene, &props(), CellPos::new(3, 3)));
        assert!(!can(&scene, "barrel", 3, 3));
    }
}
