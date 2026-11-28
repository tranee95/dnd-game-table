//! A scene: the map of one place. Cells (void, floor, wall, door), objects such as barrels
//! and tables, and the GM's notes.
//!
//! One cell is 5 ft. A wall or a door takes a whole cell. What stops movement, light and
//! spell areas is described by [`Blocks`], so lighting and areas never guess from art.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::grid::{CellPos, GridError, GridSize, MAX_SIDE};

/// What a cell or object stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Blocks {
    /// Creatures cannot pass.
    pub movement: bool,
    /// Light and sight cannot pass.
    pub light: bool,
    /// Spell areas (fireball, fog) cannot pass.
    pub areas: bool,
}

impl Blocks {
    pub const NONE: Self = Self {
        movement: false,
        light: false,
        areas: false,
    };
    pub const ALL: Self = Self {
        movement: true,
        light: true,
        areas: true,
    };

    /// Blocks what either one blocks.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self {
            movement: self.movement || other.movement,
            light: self.light || other.light,
            areas: self.areas || other.areas,
        }
    }
}

/// Texture theme of a cell, for example a tavern, a dungeon or a crypt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct ThemeId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CellKind {
    /// Nothing drawn yet: outside the map.
    #[default]
    Void,
    Floor,
    Wall,
    Door {
        open: bool,
    },
}

impl CellKind {
    #[must_use]
    pub fn blocks(self) -> Blocks {
        unimplemented!()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Cell {
    pub kind: CellKind,
    pub theme: ThemeId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ObjectId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Rotation {
    #[default]
    R0,
    R90,
    R180,
    R270,
}

/// A prop on the map: a barrel, a table, a statue. `prop` names the art in a texture pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapObject {
    pub id: ObjectId,
    pub prop: String,
    /// Top-left cell it covers.
    pub pos: CellPos,
    /// Size in cells before rotation.
    pub width: u32,
    pub height: u32,
    pub rotation: Rotation,
    pub blocks: Blocks,
}

impl MapObject {
    /// Width and height in cells after rotation.
    #[must_use]
    pub fn footprint(&self) -> (u32, u32) {
        unimplemented!()
    }

    #[must_use]
    pub fn covers(&self, cell: CellPos) -> bool {
        unimplemented!()
    }
}

/// What the caller asks to place; the scene gives it an id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewObject {
    pub prop: String,
    pub pos: CellPos,
    pub width: u32,
    pub height: u32,
    pub rotation: Rotation,
    pub blocks: Blocks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NoteId(pub u32);

/// A GM note: a dot on the map with text. Never shown on the table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub id: NoteId,
    pub pos: CellPos,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneError {
    OutOfBounds(CellPos),
    NotADoor(CellPos),
    /// An object must cover at least one cell and fit inside the scene.
    BadObject,
    Grid(GridError),
    /// A loaded file is inconsistent, for example the cell count does not match the grid.
    Corrupt(String),
}

impl fmt::Display for SceneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfBounds(p) => write!(f, "cell {}, {} is outside the scene", p.x, p.y),
            Self::NotADoor(p) => write!(f, "cell {}, {} is not a door", p.x, p.y),
            Self::BadObject => write!(f, "object does not fit in the scene"),
            Self::Grid(e) => write!(f, "{e}"),
            Self::Corrupt(why) => write!(f, "scene data is corrupt: {why}"),
        }
    }
}

impl std::error::Error for SceneError {}

/// How far the old content moved when the scene grew to the left or up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Growth {
    pub shift_x: u32,
    pub shift_y: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scene {
    pub name: String,
    pub theme: ThemeId,
    grid: GridSize,
    /// Row by row, `grid.cols() * grid.rows()` cells.
    cells: Vec<Cell>,
    objects: Vec<MapObject>,
    notes: Vec<Note>,
    next_id: u32,
}

impl Scene {
    /// An empty scene: every cell is void.
    #[must_use]
    pub fn new(name: impl Into<String>, grid: GridSize, theme: ThemeId) -> Self {
        unimplemented!()
    }

    #[must_use]
    pub const fn grid(&self) -> GridSize {
        self.grid
    }

    #[must_use]
    pub fn cell(&self, pos: CellPos) -> Option<Cell> {
        unimplemented!()
    }

    /// # Errors
    /// [`SceneError::OutOfBounds`] outside the grid.
    pub fn set_cell(&mut self, pos: CellPos, cell: Cell) -> Result<(), SceneError> {
        unimplemented!()
    }

    /// Opens a closed door or closes an open one. Returns whether it is open now.
    ///
    /// # Errors
    /// [`SceneError::OutOfBounds`] or [`SceneError::NotADoor`].
    pub fn toggle_door(&mut self, pos: CellPos) -> Result<bool, SceneError> {
        unimplemented!()
    }

    /// # Errors
    /// [`SceneError::BadObject`] if it has no size or does not fit inside the scene.
    pub fn add_object(&mut self, object: NewObject) -> Result<ObjectId, SceneError> {
        unimplemented!()
    }

    pub fn remove_object(&mut self, id: ObjectId) -> Option<MapObject> {
        unimplemented!()
    }

    #[must_use]
    pub fn objects(&self) -> &[MapObject] {
        &self.objects
    }

    /// Everything that stops movement, light or areas in this cell: the cell itself and
    /// every object over it. Outside the scene everything is blocked.
    #[must_use]
    pub fn blocks_at(&self, pos: CellPos) -> Blocks {
        unimplemented!()
    }

    /// # Errors
    /// [`SceneError::OutOfBounds`] outside the grid.
    pub fn add_note(
        &mut self,
        pos: CellPos,
        text: impl Into<String>,
    ) -> Result<NoteId, SceneError> {
        unimplemented!()
    }

    /// Returns false if there is no such note.
    pub fn edit_note(&mut self, id: NoteId, text: impl Into<String>) -> bool {
        unimplemented!()
    }

    /// Returns false if there is no such note.
    pub fn remove_note(&mut self, id: NoteId) -> bool {
        unimplemented!()
    }

    #[must_use]
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// Grows the scene so that cell (`x`, `y`) exists. Negative coordinates grow it to the
    /// left or up and move the old content; the returned [`Growth`] says by how much.
    ///
    /// # Errors
    /// [`SceneError::Grid`] if the scene would exceed [`MAX_SIDE`].
    pub fn grow_to_include(&mut self, x: i64, y: i64) -> Result<Growth, SceneError> {
        unimplemented!()
    }

    /// Checks a scene that came from a file.
    ///
    /// # Errors
    /// [`SceneError::Corrupt`] when cells, objects or notes do not fit the grid, or ids repeat.
    pub fn validate(&self) -> Result<(), SceneError> {
        unimplemented!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn scene(cols: u32, rows: u32) -> Scene {
        Scene::new("Таверна", GridSize::new(cols, rows).unwrap(), ThemeId(1))
    }

    fn cell(kind: CellKind) -> Cell {
        Cell {
            kind,
            theme: ThemeId(1),
        }
    }

    fn barrel(x: u32, y: u32) -> NewObject {
        NewObject {
            prop: "barrel".into(),
            pos: CellPos::new(x, y),
            width: 1,
            height: 1,
            rotation: Rotation::R0,
            blocks: Blocks {
                movement: true,
                light: false,
                areas: false,
            },
        }
    }

    #[test]
    fn new_scene_is_all_void() {
        let s = scene(4, 3);
        assert_eq!(s.grid(), GridSize::new(4, 3).unwrap());
        assert_eq!(s.cell(CellPos::new(3, 2)), Some(Cell::default()));
        assert_eq!(s.cell(CellPos::new(4, 0)), None);
    }

    #[test]
    fn cell_kinds_block_by_rules() {
        assert_eq!(CellKind::Floor.blocks(), Blocks::NONE);
        assert_eq!(CellKind::Wall.blocks(), Blocks::ALL);
        assert_eq!(CellKind::Void.blocks(), Blocks::ALL);
        assert_eq!(CellKind::Door { open: false }.blocks(), Blocks::ALL);
        assert_eq!(CellKind::Door { open: true }.blocks(), Blocks::NONE);
    }

    #[test]
    fn set_and_read_cells() {
        let mut s = scene(4, 3);
        s.set_cell(CellPos::new(1, 2), cell(CellKind::Wall))
            .unwrap();
        assert_eq!(s.cell(CellPos::new(1, 2)), Some(cell(CellKind::Wall)));
        assert_eq!(
            s.set_cell(CellPos::new(9, 9), cell(CellKind::Floor)),
            Err(SceneError::OutOfBounds(CellPos::new(9, 9)))
        );
    }

    #[test]
    fn doors_toggle() {
        let mut s = scene(3, 3);
        let p = CellPos::new(1, 1);
        s.set_cell(p, cell(CellKind::Door { open: false })).unwrap();
        assert_eq!(s.toggle_door(p), Ok(true));
        assert_eq!(s.blocks_at(p), Blocks::NONE);
        assert_eq!(s.toggle_door(p), Ok(false));
        assert_eq!(s.blocks_at(p), Blocks::ALL);
        assert_eq!(
            s.toggle_door(CellPos::new(0, 0)),
            Err(SceneError::NotADoor(CellPos::new(0, 0)))
        );
        assert_eq!(
            s.toggle_door(CellPos::new(5, 0)),
            Err(SceneError::OutOfBounds(CellPos::new(5, 0)))
        );
    }

    #[test]
    fn objects_add_their_blocks_to_cells() {
        let mut s = scene(5, 5);
        let p = CellPos::new(2, 2);
        s.set_cell(p, cell(CellKind::Floor)).unwrap();
        let id = s.add_object(barrel(2, 2)).unwrap();
        assert_eq!(
            s.blocks_at(p),
            Blocks {
                movement: true,
                light: false,
                areas: false
            }
        );
        assert!(s.remove_object(id).is_some());
        assert_eq!(s.blocks_at(p), Blocks::NONE);
        assert_eq!(s.remove_object(id), None);
    }

    #[test]
    fn outside_is_blocked() {
        let s = scene(2, 2);
        assert_eq!(s.blocks_at(CellPos::new(2, 0)), Blocks::ALL);
    }

    #[test]
    fn rotated_object_covers_swapped_footprint() {
        let mut s = scene(10, 10);
        let id = s
            .add_object(NewObject {
                prop: "table".into(),
                pos: CellPos::new(1, 1),
                width: 3,
                height: 1,
                rotation: Rotation::R90,
                blocks: Blocks::NONE,
            })
            .unwrap();
        let table = s.objects().iter().find(|o| o.id == id).unwrap();
        assert_eq!(table.footprint(), (1, 3));
        assert!(table.covers(CellPos::new(1, 3)));
        assert!(!table.covers(CellPos::new(2, 1)));
    }

    #[test]
    fn object_must_fit() {
        let mut s = scene(3, 3);
        let mut big = barrel(2, 2);
        big.width = 2;
        assert_eq!(s.add_object(big), Err(SceneError::BadObject));
        let mut empty = barrel(0, 0);
        empty.height = 0;
        assert_eq!(s.add_object(empty), Err(SceneError::BadObject));
    }

    #[test]
    fn ids_are_unique() {
        let mut s = scene(5, 5);
        let a = s.add_object(barrel(0, 0)).unwrap();
        let b = s.add_object(barrel(1, 0)).unwrap();
        assert_ne!(a, b);
        s.remove_object(b);
        let c = s.add_object(barrel(1, 0)).unwrap();
        assert_ne!(b, c, "ids are never reused");
    }

    #[test]
    fn notes_add_edit_remove() {
        let mut s = scene(5, 5);
        let id = s.add_note(CellPos::new(1, 1), "Ловушка").unwrap();
        assert!(s.edit_note(id, "Ловушка, СЛ 15"));
        assert_eq!(s.notes()[0].text, "Ловушка, СЛ 15");
        assert!(s.remove_note(id));
        assert!(!s.remove_note(id));
        assert!(!s.edit_note(id, "x"));
        assert_eq!(
            s.add_note(CellPos::new(7, 7), "x"),
            Err(SceneError::OutOfBounds(CellPos::new(7, 7)))
        );
    }

    #[test]
    fn growing_right_and_down_keeps_content() {
        let mut s = scene(3, 3);
        s.set_cell(CellPos::new(2, 2), cell(CellKind::Wall))
            .unwrap();
        assert_eq!(s.grow_to_include(5, 4), Ok(Growth::default()));
        assert_eq!(s.grid(), GridSize::new(6, 5).unwrap());
        assert_eq!(s.cell(CellPos::new(2, 2)), Some(cell(CellKind::Wall)));
        assert_eq!(s.cell(CellPos::new(5, 4)), Some(Cell::default()));
    }

    #[test]
    fn growing_left_and_up_shifts_everything() {
        let mut s = scene(3, 3);
        s.set_cell(CellPos::new(0, 0), cell(CellKind::Wall))
            .unwrap();
        s.add_object(barrel(1, 1)).unwrap();
        s.add_note(CellPos::new(2, 2), "сундук").unwrap();
        assert_eq!(
            s.grow_to_include(-2, -1),
            Ok(Growth {
                shift_x: 2,
                shift_y: 1
            })
        );
        assert_eq!(s.grid(), GridSize::new(5, 4).unwrap());
        assert_eq!(s.cell(CellPos::new(2, 1)), Some(cell(CellKind::Wall)));
        assert_eq!(s.objects()[0].pos, CellPos::new(3, 2));
        assert_eq!(s.notes()[0].pos, CellPos::new(4, 3));
    }

    #[test]
    fn inside_point_does_not_grow() {
        let mut s = scene(3, 3);
        assert_eq!(s.grow_to_include(1, 1), Ok(Growth::default()));
        assert_eq!(s.grid(), GridSize::new(3, 3).unwrap());
    }

    #[test]
    fn growth_is_limited() {
        let mut s = scene(3, 3);
        assert!(matches!(
            s.grow_to_include(i64::from(MAX_SIDE), 0),
            Err(SceneError::Grid(GridError::TooLarge { .. }))
        ));
        assert!(matches!(
            s.grow_to_include(-i64::from(MAX_SIDE), 0),
            Err(SceneError::Grid(GridError::TooLarge { .. }))
        ));
        assert_eq!(s.grid(), GridSize::new(3, 3).unwrap(), "unchanged on error");
    }

    #[test]
    fn valid_scene_passes_validation() {
        let mut s = scene(4, 4);
        s.add_object(barrel(3, 3)).unwrap();
        s.add_note(CellPos::new(0, 0), "x").unwrap();
        assert_eq!(s.validate(), Ok(()));
    }

    #[test]
    fn validation_catches_broken_data() {
        let mut s = scene(4, 4);
        s.cells.pop();
        assert!(matches!(s.validate(), Err(SceneError::Corrupt(_))));

        let mut s = scene(4, 4);
        s.add_object(barrel(0, 0)).unwrap();
        s.objects[0].pos = CellPos::new(4, 0);
        assert!(matches!(s.validate(), Err(SceneError::Corrupt(_))));

        let mut s = scene(4, 4);
        s.add_note(CellPos::new(0, 0), "x").unwrap();
        s.notes[0].pos = CellPos::new(0, 9);
        assert!(matches!(s.validate(), Err(SceneError::Corrupt(_))));

        let mut s = scene(4, 4);
        s.add_object(barrel(0, 0)).unwrap();
        s.add_object(barrel(1, 0)).unwrap();
        s.objects[1].id = s.objects[0].id;
        assert!(matches!(s.validate(), Err(SceneError::Corrupt(_))));

        let mut s = scene(4, 4);
        s.add_object(barrel(0, 0)).unwrap();
        s.next_id = 0;
        assert!(
            matches!(s.validate(), Err(SceneError::Corrupt(_))),
            "next id must be above every used id"
        );
    }

    proptest! {
        #[test]
        fn growth_keeps_every_cell(
            cols in 1u32..20, rows in 1u32..20,
            x in -30i64..50, y in -30i64..50,
            wx in 0u32..20, wy in 0u32..20,
        ) {
            let mut s = scene(cols, rows);
            let wall = CellPos::new(wx % cols, wy % rows);
            s.set_cell(wall, cell(CellKind::Wall)).unwrap();
            let g = s.grow_to_include(x, y).unwrap();
            let moved = CellPos::new(wall.x + g.shift_x, wall.y + g.shift_y);
            prop_assert_eq!(s.cell(moved), Some(cell(CellKind::Wall)));
            let target = CellPos::new(
                u32::try_from(x + i64::from(g.shift_x)).unwrap(),
                u32::try_from(y + i64::from(g.shift_y)).unwrap(),
            );
            prop_assert!(s.grid().contains(target));
            prop_assert_eq!(s.validate(), Ok(()));
        }
    }
}
