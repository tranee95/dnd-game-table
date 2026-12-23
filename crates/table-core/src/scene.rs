//! A scene: the map of one place. Cells (void, floor, wall, door), objects such as barrels
//! and tables, and the GM's notes.
//!
//! One cell is 5 ft. A wall or a door takes a whole cell. What stops movement, light and
//! spell areas is described by [`Blocks`], so lighting and areas never guess from art.

use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

mod balcony;
mod geometry;
pub use geometry::{Opening, WallDetail, WallPath};
mod roofs;
pub use roofs::{RoofEdit, RoofMaterial};
mod stairs;
pub use balcony::{BalconyCell, BalconyEdge, BalconyMark, FloorPosition};
pub use stairs::{Landing, Stair, StairPosition};

use crate::effects::{EffectId, EffectKind, PlacedEffect};
use crate::fog::Fog;
use crate::grid::{CellPos, GridError, GridSize, MAX_SIDE};
use crate::light::{LightLevel, LightSource};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GateSide {
    East,
    West,
    South,
    North,
}

impl GateSide {
    #[must_use]
    pub fn nearest_edge(x: f32, y: f32) -> Self {
        [
            (x, Self::West),
            (1.0 - x, Self::East),
            (y, Self::North),
            (1.0 - y, Self::South),
        ]
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(Self::North, |entry| entry.1)
    }

    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            Self::East => Self::West,
            Self::West => Self::East,
            Self::North => Self::South,
            Self::South => Self::North,
        }
    }

    #[must_use]
    pub fn neighbor(self, pos: CellPos) -> Option<CellPos> {
        let (dx, dy) = match self {
            Self::East => (1, 0),
            Self::West => (-1, 0),
            Self::South => (0, 1),
            Self::North => (0, -1),
        };
        Some(CellPos::new(
            pos.x.checked_add_signed(dx)?,
            pos.y.checked_add_signed(dy)?,
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum CellKind {
    /// The theme's outdoor terrain, or open air in a balcony cutaway.
    #[default]
    Void,
    Floor,
    Wall,
    Door {
        open: bool,
        /// The table shows a closed secret door as wall; the GM sees the door.
        #[serde(default)]
        secret: bool,
    },
    Window,
    Gate {
        open: bool,
    },
    GateLeaf {
        open: bool,
        toward: GateSide,
    },
    Breach,
}

impl CellKind {
    #[must_use]
    pub fn blocks(self) -> Blocks {
        match self {
            Self::Floor
            | Self::Breach
            | Self::Door { open: true, .. }
            | Self::Gate { open: true }
            | Self::GateLeaf { open: true, .. } => Blocks::NONE,
            // Both allow light through. Movement uses a separate terrain rule for outdoors.
            Self::Void => Blocks {
                movement: true,
                ..Blocks::NONE
            },
            Self::Window => Blocks {
                light: false,
                ..Blocks::ALL
            },
            Self::Wall
            | Self::Door { open: false, .. }
            | Self::Gate { open: false }
            | Self::GateLeaf { open: false, .. } => Blocks::ALL,
        }
    }

    #[must_use]
    pub const fn opening(self) -> Option<bool> {
        match self {
            Self::Door { open, .. } | Self::Gate { open } | Self::GateLeaf { open, .. } => {
                Some(open)
            }
            _ => None,
        }
    }

    #[must_use]
    pub const fn is_partition(self) -> bool {
        !matches!(self, Self::Floor | Self::Void)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Cell {
    pub kind: CellKind,
    pub theme: ThemeId,
    /// Which of its theme's textures for this kind of cell it shows; 0 is the default.
    #[serde(default)]
    pub look: u8,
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

impl Rotation {
    /// A quarter turn clockwise on screen.
    #[must_use]
    pub const fn clockwise(self) -> Self {
        match self {
            Self::R0 => Self::R90,
            Self::R90 => Self::R180,
            Self::R180 => Self::R270,
            Self::R270 => Self::R0,
        }
    }

    #[must_use]
    pub const fn counterclockwise(self) -> Self {
        match self {
            Self::R0 => Self::R270,
            Self::R90 => Self::R0,
            Self::R180 => Self::R90,
            Self::R270 => Self::R180,
        }
    }

    /// How many quarter turns clockwise from upright.
    #[must_use]
    pub const fn quarter_turns(self) -> u8 {
        match self {
            Self::R0 => 0,
            Self::R90 => 1,
            Self::R180 => 2,
            Self::R270 => 3,
        }
    }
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
        match self.rotation {
            Rotation::R0 | Rotation::R180 => (self.width, self.height),
            Rotation::R90 | Rotation::R270 => (self.height, self.width),
        }
    }

    #[must_use]
    pub fn covers(&self, cell: CellPos) -> bool {
        let (w, h) = self.footprint();
        (self.pos.x..self.pos.x.saturating_add(w)).contains(&cell.x)
            && (self.pos.y..self.pos.y.saturating_add(h)).contains(&cell.y)
    }

    fn fits(&self, grid: GridSize) -> bool {
        let (w, h) = self.footprint();
        w > 0
            && h > 0
            && self.pos.x.checked_add(w).is_some_and(|r| r <= grid.cols())
            && self.pos.y.checked_add(h).is_some_and(|b| b <= grid.rows())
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LightId(pub u32);

/// A light the GM placed on the map. It is saved with the scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacedLight {
    pub id: LightId,
    pub source: LightSource,
}

/// A cell the GM painted with its own light: a lit hall in a dark dungeon, a dark cellar
/// on a sunny day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightZone {
    pub pos: CellPos,
    pub level: LightLevel,
}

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

impl Growth {
    #[must_use]
    pub const fn translate(self, cell: CellPos) -> CellPos {
        CellPos::new(cell.x + self.shift_x, cell.y + self.shift_y)
    }

    pub(crate) fn untranslate(self, cell: CellPos) -> Option<CellPos> {
        Some(CellPos::new(
            cell.x.checked_sub(self.shift_x)?,
            cell.y.checked_sub(self.shift_y)?,
        ))
    }
}

/// Height above this floor, independent of the next floor's elevation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ceiling {
    Feet(u32),
    OpenSky,
}

impl Default for Ceiling {
    fn default() -> Self {
        Self::Feet(DEFAULT_CEILING_FT)
    }
}

pub const DEFAULT_CEILING_FT: u32 = 10;

impl Ceiling {
    #[must_use]
    pub const fn valid(self) -> bool {
        !matches!(self, Self::Feet(0))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FloorDetails {
    pub name: String,
    pub elevation_ft: i32,
    pub ceiling: Ceiling,
}

impl Default for FloorDetails {
    fn default() -> Self {
        Self {
            name: "1".to_owned(),
            elevation_ft: 0,
            ceiling: Ceiling::default(),
        }
    }
}

/// A floor's terrain, contents and local IDs. All floors share the scene's grid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FloorMap {
    details: FloorDetails,
    /// Row by row, `grid.cols() * grid.rows()` cells.
    cells: Arc<Vec<Cell>>,
    /// Missing in scene formats through 14, including all older campaign copies.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    wall_geometry: Arc<std::collections::BTreeMap<CellPos, WallDetail>>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    rounded_ground: Arc<std::collections::BTreeSet<CellPos>>,
    /// Through scene 15 and campaign 20, openings did not relocate neighbours.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub(crate) seats: Arc<std::collections::BTreeMap<CellPos, crate::construction::Seat>>,
    objects: Vec<MapObject>,
    notes: Vec<Note>,
    next_id: u32,
    /// Light everywhere before torches: daylight, twilight or darkness.
    #[serde(default)]
    pub ambient: LightLevel,
    #[serde(default)]
    lights: Vec<PlacedLight>,
    /// Cells the GM painted lit or dark, instead of the scene's ambient light.
    #[serde(default)]
    light_zones: Vec<LightZone>,
    /// Hidden and revealed cells. Missing in older files: everything starts hidden.
    #[serde(default)]
    fog: Arc<Fog>,
    /// Fires, lamps, smoke, flies, birds and wind. Missing in older files.
    #[serde(default)]
    effects: Vec<PlacedEffect>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    balcony: std::collections::BTreeMap<CellPos, BalconyCell>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    roof_edits: std::collections::BTreeMap<CellPos, bool>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    roof_materials: std::collections::BTreeMap<CellPos, RoofMaterial>,
    #[serde(skip)]
    projection_cache: roofs::ProjectionCache,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    floor_positions: Vec<FloorPosition>,
}

impl FloorMap {
    fn empty(grid: GridSize) -> Self {
        Self {
            details: FloorDetails::default(),
            cells: Arc::new(vec![Cell::default(); cell_count(grid)]),
            wall_geometry: Arc::default(),
            rounded_ground: Arc::default(),
            seats: Arc::default(),
            objects: Vec::new(),
            notes: Vec::new(),
            next_id: 1,
            ambient: LightLevel::Dark,
            lights: Vec::new(),
            light_zones: Vec::new(),
            fog: Arc::default(),
            effects: Vec::new(),
            balcony: std::collections::BTreeMap::new(),
            roof_edits: std::collections::BTreeMap::new(),
            roof_materials: std::collections::BTreeMap::new(),
            projection_cache: roofs::ProjectionCache::default(),
            floor_positions: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SceneIn")]
pub struct Scene {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) stairs: Vec<Stair>,
    pub name: String,
    pub auto_expand: bool,
    pub theme: ThemeId,
    grid: GridSize,
    floors: Vec<Arc<FloorMap>>,
    /// Editor selection is transient. A saved scene opens on its original floor.
    #[serde(skip)]
    active_floor: usize,
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_board: Option<crate::image_board::ImageBoard>,
}

impl Scene {
    /// Compares saved data independently of the editor's selected floor.
    #[must_use]
    pub fn same_content(&self, other: &Self) -> bool {
        self.name == other.name
            && self.auto_expand == other.auto_expand
            && self.theme == other.theme
            && self.grid == other.grid
            && self.stairs == other.stairs
            && self.floors == other.floors
            && self.tags == other.tags
            && self.image_board == other.image_board
    }
}

/// New files store nested floors. Older scenes and embedded copies store one floor inline.
#[derive(Deserialize)]
struct SceneIn {
    #[serde(default)]
    stairs: Vec<Stair>,
    name: String,
    #[serde(default = "default_auto_expand")]
    auto_expand: bool,
    theme: ThemeId,
    grid: GridSize,
    #[serde(default, deserialize_with = "present")]
    floors: Option<Vec<Arc<FloorMap>>>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    image_board: Option<crate::image_board::ImageBoard>,
    #[serde(default, deserialize_with = "present")]
    cells: Option<Vec<Cell>>,
    #[serde(default, deserialize_with = "present")]
    objects: Option<Vec<MapObject>>,
    #[serde(default, deserialize_with = "present")]
    notes: Option<Vec<Note>>,
    #[serde(default, deserialize_with = "present")]
    next_id: Option<u32>,
    #[serde(default)]
    ambient: LightLevel,
    #[serde(default)]
    lights: Vec<PlacedLight>,
    #[serde(default)]
    light_zones: Vec<LightZone>,
    #[serde(default)]
    fog: Fog,
    #[serde(default)]
    effects: Vec<PlacedEffect>,
}

const fn default_auto_expand() -> bool {
    true
}

fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

impl TryFrom<SceneIn> for Scene {
    type Error = &'static str;

    fn try_from(data: SceneIn) -> Result<Self, Self::Error> {
        let floors = match data.floors {
            Some(floors) if floors.is_empty() => return Err("scene has no floors"),
            Some(floors) => floors,
            None => vec![Arc::new(FloorMap {
                details: FloorDetails::default(),
                cells: Arc::new(data.cells.ok_or("missing scene cells")?),
                wall_geometry: Arc::default(),
                rounded_ground: Arc::default(),
                seats: Arc::default(),
                objects: data.objects.ok_or("missing scene objects")?,
                notes: data.notes.ok_or("missing scene notes")?,
                next_id: data.next_id.ok_or("missing scene ID counter")?,
                ambient: data.ambient,
                lights: data.lights,
                light_zones: data.light_zones,
                fog: Arc::new(data.fog),
                effects: data.effects,
                balcony: std::collections::BTreeMap::new(),
                roof_edits: std::collections::BTreeMap::new(),
                roof_materials: std::collections::BTreeMap::new(),
                projection_cache: roofs::ProjectionCache::default(),
                floor_positions: Vec::new(),
            })],
        };
        Ok(Self {
            stairs: data.stairs,
            name: data.name,
            auto_expand: data.auto_expand,
            theme: data.theme,
            grid: data.grid,
            floors,
            active_floor: 0,
            tags: data.tags,
            image_board: data.image_board,
        })
    }
}

impl std::ops::Deref for Scene {
    type Target = FloorMap;

    fn deref(&self) -> &FloorMap {
        &self.floors[self.active_floor]
    }
}

impl std::ops::DerefMut for Scene {
    fn deref_mut(&mut self) -> &mut FloorMap {
        let floor = Arc::make_mut(&mut self.floors[self.active_floor]);
        floor.projection_cache = roofs::ProjectionCache::default();
        floor
    }
}

/// Dense terrain edits keep the old cell buffer. Sparse edits keep only changed cells.
#[derive(Debug)]
pub(crate) struct UndoEdit {
    before: Scene,
    sparse: Option<Vec<(usize, Cell)>>,
    fog: crate::fog::FogUndo,
}

impl UndoEdit {
    pub(crate) fn between(mut before: Scene, after: &Scene) -> Self {
        let mut sparse = None;
        if Arc::ptr_eq(&before.cells, &after.cells) {
            // Use the current terrain on undo even after interleaved terrain edits.
            before.cells = Arc::default();
            sparse = Some(Vec::new());
        } else if before.grid == after.grid {
            let changed = before
                .cells
                .iter()
                .zip(after.cells.iter())
                .filter(|(a, b)| a != b)
                .count();
            if changed * size_of::<(usize, Cell)>() < before.cells.len() * size_of::<Cell>() {
                sparse = Some(
                    std::mem::take(&mut before.cells)
                        .iter()
                        .copied()
                        .zip(after.cells.iter())
                        .enumerate()
                        .filter_map(|(i, (a, b))| (a != *b).then_some((i, a)))
                        .collect(),
                );
            }
        }
        let fog = if before.grid == after.grid && before.active_floor == after.active_floor {
            crate::fog::FogUndo::between(&mut before.fog, &after.fog)
        } else {
            crate::fog::FogUndo::Snapshot
        };
        Self {
            before,
            sparse,
            fog,
        }
    }

    pub(crate) fn restore(mut self, scene: &mut Scene) {
        if let Some(changes) = self.sparse {
            self.before.cells = std::mem::take(&mut scene.cells);
            for (i, cell) in changes {
                Arc::make_mut(&mut self.before.cells)[i] = cell;
            }
        }
        self.fog.restore(&mut self.before.fog, &mut scene.fog);
        *scene = self.before;
    }
}

impl Scene {
    /// An empty scene: every cell is void.
    #[must_use]
    pub fn new(name: impl Into<String>, grid: GridSize, theme: ThemeId) -> Self {
        Self {
            stairs: Vec::new(),
            name: name.into(),
            auto_expand: default_auto_expand(),
            theme,
            grid,
            floors: vec![Arc::new(FloorMap::empty(grid))],
            active_floor: 0,
            tags: Vec::new(),
            image_board: None,
        }
    }

    #[must_use]
    pub const fn active_floor(&self) -> usize {
        self.active_floor
    }

    #[must_use]
    pub fn floor(&self) -> &FloorDetails {
        &self.details
    }

    #[must_use = "use the iterator to inspect the scene's floors"]
    pub fn floors(&self) -> impl ExactSizeIterator<Item = &FloorDetails> {
        self.floors.iter().map(|map| &map.details)
    }

    pub(crate) fn floor_assets(&self) -> impl Iterator<Item = (&[Cell], &[MapObject])> {
        self.floors
            .iter()
            .map(|floor| (floor.cells.as_slice(), floor.objects.as_slice()))
    }

    #[must_use]
    pub fn at_floor(&self, index: usize) -> std::borrow::Cow<'_, Self> {
        if index == self.active_floor || index >= self.floors.len() {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut scene = self.clone();
        scene.active_floor = index;
        std::borrow::Cow::Owned(scene)
    }

    /// Openings can expose the fog of any lower level.
    #[must_use]
    pub fn same_floor_fog(&self, other: &Self) -> bool {
        self.floors.len() == other.floors.len()
            && self
                .floors
                .iter()
                .zip(&other.floors)
                .all(|(a, b)| Arc::ptr_eq(&a.fog, &b.fog) || a.fog == b.fog)
    }

    /// Whether the private navigation minimap can reuse its rasterized image.
    /// The minimap reveals all fog and supplies its own ambient light, but
    /// authored per-cell light zones still affect its terrain and prop colors.
    #[must_use]
    pub fn same_minimap(&self, other: &Self) -> bool {
        self.active_floor == other.active_floor
            && self.grid == other.grid
            && self.floors.len() == other.floors.len()
            && self.floors.iter().zip(&other.floors).all(|(a, b)| {
                Arc::ptr_eq(a, b)
                    || (a.details.elevation_ft == b.details.elevation_ft
                        && a.cells == b.cells
                        && a.wall_geometry == b.wall_geometry
                        && a.rounded_ground == b.rounded_ground
                        && a.objects == b.objects
                        && a.balcony == b.balcony
                        && a.roof_edits == b.roof_edits
                        && a.roof_materials == b.roof_materials
                        && a.light_zones == b.light_zones)
            })
    }

    pub(crate) fn same_floor(&self, other: &Self, index: usize) -> bool {
        match (self.floors.get(index), other.floors.get(index)) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a == b,
            (None, None) => true,
            _ => false,
        }
    }

    /// Selects a different floor by its stable index.
    pub fn select_floor(&mut self, floor: usize) -> bool {
        if floor >= self.floors.len() || floor == self.active_floor {
            return false;
        }
        self.active_floor = floor;
        true
    }

    pub fn rename_floor(&mut self, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        if self.floor().name != name {
            name.clone_into(&mut self.details.name);
        }
        true
    }

    pub(crate) fn verify_floor_spacing(&self) -> Result<(), crate::files::FileError> {
        let mut heights: Vec<_> = self.floors().map(|f| f.elevation_ft).collect();
        heights.sort_unstable();
        if heights
            .windows(2)
            .any(|pair| pair[1].abs_diff(pair[0]) != 30)
        {
            return Err(crate::files::FileError::Invalid(
                "adjacent floors must be 30 feet apart".into(),
            ));
        }
        Ok(())
    }

    pub(crate) fn normalize_floor_stack(&mut self) {
        let mut order: Vec<_> = self
            .floors()
            .enumerate()
            .map(|(i, f)| (f.elevation_ft, i))
            .collect();
        order.sort_unstable();
        let below = order.partition_point(|(height, _)| *height < 0);
        let offset = match order.get(below) {
            Some((0, _)) | None => 0,
            Some(_) if below == 0 => 30,
            Some(_) => 15,
        };
        for (rank, (_, index)) in order.into_iter().enumerate() {
            // The serialized file limit bounds the number of floors below i32::MAX / 30.
            let height = (i32::try_from(rank).unwrap_or_default()
                - i32::try_from(below).unwrap_or_default())
                * 30
                + offset;
            if self.floors[index].details.elevation_ft != height {
                let floor = Arc::make_mut(&mut self.floors[index]);
                floor.projection_cache = roofs::ProjectionCache::default();
                floor.details.elevation_ft = height;
            }
        }
        for i in 0..self.stairs.len() {
            let feet = self.stairs[i].feet(self);
            for position in &mut self.stairs[i].positions {
                position.feet = position.feet.min(feet);
            }
        }
    }

    /// Creates an empty floor with the same grid and selects it.
    pub fn add_floor_above(&mut self, name: &str) -> Option<usize> {
        self.insert_floor(name, true)
    }

    /// Appends storage while inserting immediately next to the selected storey.
    pub fn insert_floor(&mut self, name: &str, above: bool) -> Option<usize> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        let elevation_ft = self
            .floor()
            .elevation_ft
            .checked_add(if above { 1 } else { -1 })?;
        let mut floor = FloorMap::empty(self.grid);
        name.clone_into(&mut floor.details.name);
        floor.details.elevation_ft = elevation_ft;
        floor.ambient = LightLevel::Bright;
        Arc::make_mut(&mut floor.fog).set_all(self.grid, true);
        self.active_floor = self.floors.len();
        self.floors.push(Arc::new(floor));
        self.normalize_floor_stack();
        Some(self.active_floor)
    }

    pub(crate) fn remove_selected_floor(&mut self) -> bool {
        let removed = self.active_floor;
        let Some(next) = self
            .adjacent_floor(false)
            .or_else(|| self.adjacent_floor(true))
        else {
            return false;
        };
        self.stairs
            .retain(|stair| stair.ends.iter().all(|end| end.floor != removed));
        for stair in &mut self.stairs {
            for end in &mut stair.ends {
                if end.floor > removed {
                    end.floor -= 1;
                }
            }
        }
        self.floors.remove(removed);
        self.active_floor = next - usize::from(next > removed);
        self.normalize_floor_stack();
        true
    }

    /// Finds the adjacent floor by elevation. The index remains stable when renamed.
    #[must_use]
    pub fn adjacent_floor(&self, above: bool) -> Option<usize> {
        let elevation = i64::from(self.details.elevation_ft);
        self.floors()
            .enumerate()
            .map(|(index, floor)| {
                let delta = i64::from(floor.elevation_ft) - elevation;
                (index, if above { delta } else { -delta })
            })
            .filter(|(_, distance)| *distance > 0)
            .min_by_key(|(_, distance)| *distance)
            .map(|(index, _)| index)
    }

    pub(crate) fn lower_floor_cells(&self) -> Option<&[Cell]> {
        self.adjacent_floor_cells(false)
    }

    pub(crate) fn adjacent_floor_cells(&self, above: bool) -> Option<&[Cell]> {
        Some(&self.floors[self.adjacent_floor(above)?].cells)
    }

    #[must_use]
    pub fn lower_floor_cell(&self, pos: CellPos) -> Option<Cell> {
        self.lower_floor_cells()?.get(self.index(pos)?).copied()
    }

    fn index(&self, pos: CellPos) -> Option<usize> {
        // Both sides are at most MAX_SIDE, so this fits in usize everywhere.
        self.grid
            .contains(pos)
            .then(|| pos.y as usize * self.grid.cols() as usize + pos.x as usize)
    }

    fn take_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    #[must_use]
    pub const fn grid(&self) -> GridSize {
        self.grid
    }

    #[must_use]
    pub fn cell(&self, pos: CellPos) -> Option<Cell> {
        self.index(pos).map(|i| self.cells[i])
    }

    /// Drain only the scratch copy used to count compact RON for a proposed edit.
    pub(crate) fn take_cell_grids(&mut self) -> impl Iterator<Item = Arc<Vec<Cell>>> {
        self.floors
            .iter_mut()
            .map(|floor| std::mem::take(&mut Arc::make_mut(floor).cells))
    }

    pub(crate) fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// # Errors
    /// [`SceneError::OutOfBounds`] outside the grid.
    pub fn set_cell(&mut self, pos: CellPos, cell: Cell) -> Result<(), SceneError> {
        let i = self.index(pos).ok_or(SceneError::OutOfBounds(pos))?;
        if !self.seats.is_empty() && self.cells[i].kind != cell.kind {
            self.detach_replaced_opening(pos, cell.kind);
        }
        if let CellKind::GateLeaf { toward, .. } = self.cells[i].kind
            && !matches!(cell.kind, CellKind::GateLeaf { toward: next, .. } if next == toward)
            && let Some(partner) = self.gate_partner(pos, toward)
            && let CellKind::GateLeaf { open, .. } = self.cells[partner].kind
        {
            Arc::make_mut(&mut self.cells)[partner].kind = CellKind::Gate { open };
        }
        let changed_kind = self.cells[i].kind != cell.kind;
        if changed_kind && cell.kind == CellKind::Void && self.roof_material(pos).natural() {
            self.roof_materials.remove(&pos);
        }
        if self.cells[i] != cell {
            self.set_ground_corner(pos, false);
        }
        if changed_kind && !self.wall_geometry.is_empty() {
            self.update_wall_detail(pos, self.cells[i], cell.kind);
        }
        Arc::make_mut(&mut self.cells)[i] = cell;
        if changed_kind && !self.balcony().is_empty() {
            self.trim_railings(pos);
        }
        Ok(())
    }

    fn gate_partner(&self, pos: CellPos, toward: GateSide) -> Option<usize> {
        let index = self.index(toward.neighbor(pos)?)?;
        matches!(self.cells[index].kind, CellKind::GateLeaf { toward: back, .. } if back == toward.opposite())
            .then_some(index)
    }

    /// Gives every cell the theme, so the whole scene changes look at once. Returns how many
    /// cells changed.
    pub fn paint_theme(&mut self, theme: ThemeId) -> usize {
        let mut changed = 0;
        for cell in Arc::make_mut(&mut self.cells) {
            if cell.theme != theme {
                cell.theme = theme;
                changed += 1;
            }
        }
        changed
    }

    /// Opens a closed door or closes an open one. Returns whether it is open now.
    ///
    /// # Errors
    /// [`SceneError::OutOfBounds`] or [`SceneError::NotADoor`].
    pub fn toggle_door(&mut self, pos: CellPos) -> Result<bool, SceneError> {
        let i = self.index(pos).ok_or(SceneError::OutOfBounds(pos))?;
        let kind = self.cells[i].kind;
        let open = !kind.opening().ok_or(SceneError::NotADoor(pos))?;
        let new_kind = match kind {
            CellKind::Door { secret, .. } => CellKind::Door { open, secret },
            CellKind::GateLeaf { toward, .. } => {
                if let Some(partner) = self.gate_partner(pos, toward) {
                    Arc::make_mut(&mut self.cells)[partner].kind = CellKind::GateLeaf {
                        open,
                        toward: toward.opposite(),
                    };
                }
                CellKind::GateLeaf { open, toward }
            }
            _ => CellKind::Gate { open },
        };
        Arc::make_mut(&mut self.cells)[i].kind = new_kind;
        Ok(open)
    }

    /// # Errors
    /// [`SceneError::BadObject`] if it has no size or does not fit inside the scene.
    pub fn add_object(&mut self, object: NewObject) -> Result<ObjectId, SceneError> {
        let mut placed = MapObject {
            id: ObjectId(0),
            prop: object.prop,
            pos: object.pos,
            width: object.width,
            height: object.height,
            rotation: object.rotation,
            blocks: object.blocks,
        };
        if !placed.fits(self.grid) {
            return Err(SceneError::BadObject);
        }
        placed.id = ObjectId(self.take_id());
        let id = placed.id;
        self.objects.push(placed);
        Ok(id)
    }

    /// Turns a placed prop a quarter turn, keeping its middle where it was as far as the
    /// scene allows.
    ///
    /// # Errors
    /// [`SceneError::BadObject`] for an unknown prop or one that cannot stand turned in the
    /// scene; it is then left as it was.
    pub fn turn_object(&mut self, id: ObjectId, clockwise: bool) -> Result<(), SceneError> {
        let grid = self.grid;
        let object = self
            .objects
            .iter_mut()
            .find(|o| o.id == id)
            .ok_or(SceneError::BadObject)?;
        let (w, h) = object.footprint();
        let mut turned = object.clone();
        turned.rotation = if clockwise {
            object.rotation.clockwise()
        } else {
            object.rotation.counterclockwise()
        };
        let (new_w, new_h) = turned.footprint();
        // The new corner that keeps the middle, measured in half cells, then kept inside.
        let place = |pos: u32, old: u32, new: u32, side: u32| -> Option<u32> {
            let room = side.checked_sub(new)?;
            // Rounded toward zero: a side that shrinks rounds down and one that grows rounds
            // up, so turning back always lands where the prop started.
            let corner = i64::from(pos) + (i64::from(old) - i64::from(new)) / 2;
            u32::try_from(corner.clamp(0, i64::from(room))).ok()
        };
        let x = place(object.pos.x, w, new_w, grid.cols()).ok_or(SceneError::BadObject)?;
        let y = place(object.pos.y, h, new_h, grid.rows()).ok_or(SceneError::BadObject)?;
        turned.pos = CellPos::new(x, y);
        if !turned.fits(grid) {
            return Err(SceneError::BadObject);
        }
        *object = turned;
        Ok(())
    }

    pub fn remove_object(&mut self, id: ObjectId) -> Option<MapObject> {
        let i = self.objects.iter().position(|o| o.id == id)?;
        Some(self.objects.remove(i))
    }

    /// Moves an object so its top-left cell is `to`, keeping its turn. One that would stick
    /// out of the scene stays where it was.
    ///
    /// # Errors
    /// [`SceneError::BadObject`] when there is no such object or it does not fit at `to`.
    pub fn move_object(&mut self, id: ObjectId, to: CellPos) -> Result<(), SceneError> {
        self.move_object_rotated(id, to, None)
    }

    pub(crate) fn move_object_rotated(
        &mut self,
        id: ObjectId,
        to: CellPos,
        rotation: Option<Rotation>,
    ) -> Result<(), SceneError> {
        let grid = self.grid;
        let object = self
            .objects
            .iter_mut()
            .find(|o| o.id == id)
            .ok_or(SceneError::BadObject)?;
        let mut moved = object.clone();
        moved.pos = to;
        if let Some(rotation) = rotation {
            moved.rotation = rotation;
        }
        if !moved.fits(grid) {
            return Err(SceneError::BadObject);
        }
        *object = moved;
        Ok(())
    }

    /// Terrain to texture. Untouched underground cells have no outdoor ground cover.
    #[must_use]
    pub fn terrain_cell(&self, pos: CellPos) -> Option<Cell> {
        let mut cell = self.cell(pos)?;
        if self.floor().elevation_ft < 0 && cell == Cell::default() {
            return None;
        }
        // The window frame is drawn separately over the original wall texture.
        if cell.kind == CellKind::Window {
            cell.kind = CellKind::Wall;
            if let Some(opening) = self.wall_geometry().get(&pos).and_then(|d| d.opening) {
                cell.look = opening.look;
            }
        }
        Some(cell)
    }

    /// The object drawn on top in this cell: the last one placed that covers it.
    #[must_use]
    pub fn object_at(&self, pos: CellPos) -> Option<&MapObject> {
        self.objects.iter().rev().find(|o| o.covers(pos))
    }

    #[must_use]
    pub fn objects(&self) -> &[MapObject] {
        &self.objects
    }

    pub(crate) fn upgrade_rowboats(&mut self) {
        for i in 0..self.objects.len() {
            let boat = &self.objects[i];
            if boat.prop != "rowboat" || boat.footprint() != (1, 1) {
                continue;
            }
            let free = |pos| {
                self.cell(pos).is_some_and(|cell| !cell.kind.is_partition())
                    && !self
                        .objects
                        .iter()
                        .any(|other| other.id != boat.id && other.covers(pos))
            };
            if (boat.pos.y..=boat.pos.y + 1)
                .all(|y| (boat.pos.x..=boat.pos.x + 1).all(|x| free(CellPos::new(x, y))))
            {
                self.objects[i].width = 2;
                self.objects[i].height = 2;
            }
        }
    }

    /// Everything that stops movement, light or areas in this cell: the cell itself and
    /// every object over it. Outside the scene everything is blocked.
    #[must_use]
    pub fn blocks_at(&self, pos: CellPos) -> Blocks {
        let Some(cell) = self.cell(pos) else {
            return Blocks::ALL;
        };
        self.objects
            .iter()
            .filter(|o| o.covers(pos))
            .fold(cell.kind.blocks(), |acc, o| acc.union(o.blocks))
    }

    /// # Errors
    /// [`SceneError::OutOfBounds`] outside the grid.
    pub fn add_note(
        &mut self,
        pos: CellPos,
        text: impl Into<String>,
    ) -> Result<NoteId, SceneError> {
        if !self.grid.contains(pos) {
            return Err(SceneError::OutOfBounds(pos));
        }
        let id = NoteId(self.take_id());
        self.notes.push(Note {
            id,
            pos,
            text: text.into(),
        });
        Ok(id)
    }

    /// Returns false if there is no such note.
    pub fn edit_note(&mut self, id: NoteId, text: impl Into<String>) -> bool {
        match self.notes.iter_mut().find(|n| n.id == id) {
            Some(note) => {
                note.text = text.into();
                true
            }
            None => false,
        }
    }

    /// Returns false if there is no such note.
    pub fn remove_note(&mut self, id: NoteId) -> bool {
        let before = self.notes.len();
        self.notes.retain(|n| n.id != id);
        self.notes.len() != before
    }

    #[must_use]
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// The GM's note in a cell, if there is one.
    #[must_use]
    pub fn note_at(&self, pos: CellPos) -> Option<&Note> {
        self.notes.iter().find(|n| n.pos == pos)
    }

    /// # Errors
    /// [`SceneError::OutOfBounds`] outside the grid.
    pub fn add_light(&mut self, source: LightSource) -> Result<LightId, SceneError> {
        if !self.grid.contains(source.pos) {
            return Err(SceneError::OutOfBounds(source.pos));
        }
        let id = LightId(self.take_id());
        self.lights.push(PlacedLight { id, source });
        Ok(id)
    }

    #[must_use]
    pub fn light_at(&self, pos: CellPos) -> Option<&PlacedLight> {
        self.lights.iter().rev().find(|l| l.source.pos == pos)
    }

    pub fn move_light(&mut self, id: LightId, to: CellPos) -> bool {
        if !self.grid.contains(to) {
            return false;
        }
        let Some(light) = self.lights.iter_mut().find(|l| l.id == id) else {
            return false;
        };
        light.source.pos = to;
        true
    }

    /// Returns false if there is no such light.
    pub fn remove_light(&mut self, id: LightId) -> bool {
        let before = self.lights.len();
        self.lights.retain(|l| l.id != id);
        self.lights.len() != before
    }

    #[must_use]
    pub fn fog(&self) -> &Fog {
        &self.fog
    }

    /// Fog methods take the grid: `let g = scene.grid(); scene.fog_mut().brush(g, ...)`.
    pub fn fog_mut(&mut self) -> &mut Fog {
        Arc::make_mut(&mut self.fog)
    }

    /// The scene as the table shows it: closed secret doors are walls.
    #[must_use]
    pub fn table_view(&self) -> Self {
        self.table_at_floor(self.active_floor).into_owned()
    }

    pub(crate) fn table_at_floor(&self, index: usize) -> std::borrow::Cow<'_, Self> {
        let mut seen = self.at_floor(index);
        // Masks, roofs and effects can all see through to other storeys.
        // Reuse unchanged floors even when the projection runs every frame.
        for (i, floor) in self.floors.iter().enumerate() {
            if let Some(public) = floor.projection_cache.concealed.get_or_init(|| {
                if !floor.cells.iter().any(|cell| {
                    matches!(
                        cell.kind,
                        CellKind::Door {
                            open: false,
                            secret: true
                        }
                    )
                }) {
                    return None;
                }
                let mut level = self.clone();
                level.active_floor = i;
                level.conceal_floor();
                Some(Arc::clone(&level.floors[i]))
            }) {
                seen.to_mut().floors[i] = Arc::clone(public);
            }
        }
        seen
    }

    fn conceal_floor(&mut self) {
        self.conceal_openings();
        let cols = self.grid.cols();
        let floor = &mut **self;
        for (index, cell) in Arc::make_mut(&mut floor.cells).iter_mut().enumerate() {
            if cell.kind
                == (CellKind::Door {
                    open: false,
                    secret: true,
                })
            {
                cell.kind = CellKind::Wall;
                #[allow(clippy::cast_possible_truncation)]
                let i = index as u32;
                let pos = CellPos::new(i % cols, i / cols);
                cell.look = if floor.wall_geometry.contains_key(&pos) {
                    Arc::make_mut(&mut floor.wall_geometry)
                        .get_mut(&pos)
                        .and_then(|detail| detail.opening.take())
                        .map_or(0, |opening| opening.look)
                } else {
                    0
                };
            }
        }
    }

    /// The light painted on a cell, if any.
    #[must_use]
    pub fn light_zone(&self, pos: CellPos) -> Option<LightLevel> {
        self.light_zones
            .iter()
            .find(|z| z.pos == pos)
            .map(|z| z.level)
    }

    /// Paints light on a cell, or clears it with `None`. Returns whether anything changed.
    pub fn set_light_zone(&mut self, pos: CellPos, level: Option<LightLevel>) -> bool {
        if !self.grid.contains(pos) || self.light_zone(pos) == level {
            return false;
        }
        self.light_zones.retain(|z| z.pos != pos);
        if let Some(level) = level {
            self.light_zones.push(LightZone { pos, level });
        }
        true
    }

    /// Every painted light, for the light map.
    #[must_use]
    pub fn light_zones(&self) -> &[LightZone] {
        &self.light_zones
    }

    #[must_use]
    pub fn lights(&self) -> &[PlacedLight] {
        &self.lights
    }

    /// # Errors
    /// [`SceneError::OutOfBounds`] outside the grid.
    pub fn add_effect(&mut self, kind: EffectKind, pos: CellPos) -> Result<EffectId, SceneError> {
        if !self.grid.contains(pos) {
            return Err(SceneError::OutOfBounds(pos));
        }
        let id = EffectId(self.take_id());
        self.effects.push(PlacedEffect {
            id,
            kind,
            pos,
            rotation: Rotation::R0,
        });
        Ok(id)
    }

    /// Turns a placed effect a quarter turn: a fireplace to another wall, wind to another
    /// direction. Returns whether there was such an effect.
    pub fn turn_effect(&mut self, id: EffectId, clockwise: bool) -> bool {
        let Some(effect) = self.effects.iter_mut().find(|e| e.id == id) else {
            return false;
        };
        effect.rotation = if clockwise {
            effect.rotation.clockwise()
        } else {
            effect.rotation.counterclockwise()
        };
        true
    }

    /// Returns whether there was such an effect.
    pub fn remove_effect(&mut self, id: EffectId) -> bool {
        let before = self.effects.len();
        self.effects.retain(|e| e.id != id);
        self.effects.len() != before
    }

    /// Moves an effect to another cell of the scene, keeping its turn.
    ///
    /// # Errors
    /// [`SceneError::OutOfBounds`] when `to` is outside the scene; nothing moves then.
    pub fn move_effect(&mut self, id: EffectId, to: CellPos) -> Result<(), SceneError> {
        self.move_effect_rotated(id, to, None)
    }

    pub(crate) fn move_effect_rotated(
        &mut self,
        id: EffectId,
        to: CellPos,
        rotation: Option<Rotation>,
    ) -> Result<(), SceneError> {
        if !self.grid.contains(to) {
            return Err(SceneError::OutOfBounds(to));
        }
        if let Some(e) = self.effects.iter_mut().find(|e| e.id == id) {
            e.pos = to;
            if let Some(r) = rotation {
                e.rotation = r;
            }
        }
        Ok(())
    }

    #[must_use]
    pub fn effects(&self) -> &[PlacedEffect] {
        &self.effects
    }

    /// The last effect placed in the cell.
    #[must_use]
    pub fn effect_at(&self, pos: CellPos) -> Option<&PlacedEffect> {
        self.effects.iter().rev().find(|e| e.pos == pos)
    }

    /// The effects players may see: those on cells the fog does not hide.
    pub fn shown_effects(&self) -> impl Iterator<Item = &PlacedEffect> {
        self.effects
            .iter()
            .filter(|e| self.fog.is_revealed(self.grid, e.pos))
    }

    /// Where an effect's light starts: its own cell, or, for a fire set into a wall, the
    /// open cell in front of it, so it lights the room it faces and not the one behind.
    fn light_spot(&self, effect: &PlacedEffect) -> CellPos {
        let pos = effect.pos;
        if !self.blocks_at(pos).light {
            return pos;
        }
        // Unturned, an effect faces down; each clockwise quarter turns that to the left.
        let (dx, dy) = match effect.rotation {
            Rotation::R0 => (0, 1),
            Rotation::R90 => (-1, 0),
            Rotation::R180 => (0, -1),
            Rotation::R270 => (1, 0),
        };
        let front = (i64::from(pos.x) + dx, i64::from(pos.y) + dy);
        match (u32::try_from(front.0), u32::try_from(front.1)) {
            (Ok(x), Ok(y)) if self.grid.contains(CellPos::new(x, y)) => CellPos::new(x, y),
            _ => pos,
        }
    }

    /// The light sources alone, for [`crate::light::compute_lightmap`]: placed lights and
    /// the light of fires and lamps.
    #[must_use]
    pub fn light_sources(&self) -> Vec<LightSource> {
        let placed = self.lights.iter().map(|l| l.source);
        let fires = self
            .effects
            .iter()
            .filter_map(|e| e.kind.light(self.light_spot(e)));
        placed.chain(fires).collect()
    }

    /// Grows the scene so that cell (`x`, `y`) exists. Negative coordinates grow it to the
    /// left or up and move the old content; the returned [`Growth`] says by how much.
    ///
    /// # Errors
    /// [`SceneError::Grid`] if the scene would exceed [`MAX_SIDE`].
    pub fn grow_to_include(&mut self, x: i64, y: i64) -> Result<Growth, SceneError> {
        let (shift_x, cols) = grow_axis(x, self.grid.cols())?;
        let (shift_y, rows) = grow_axis(y, self.grid.rows())?;
        let growth = Growth { shift_x, shift_y };
        let grid = GridSize::new(cols, rows).map_err(SceneError::Grid)?;
        self.expand(grid, growth);
        Ok(growth)
    }

    /// Extends both axes in one pass. The old grid must fit at the given offset.
    pub(crate) fn expand(&mut self, grid: GridSize, growth: Growth) {
        if grid == self.grid {
            return;
        }
        let Growth { shift_x, shift_y } = growth;
        debug_assert!(self.grid.cols() + shift_x <= grid.cols());
        debug_assert!(self.grid.rows() + shift_y <= grid.rows());
        for stair in &mut self.stairs {
            for end in &mut stair.ends {
                end.cell = growth.translate(end.cell);
            }
        }
        let old_grid = self.grid;
        for floor in &mut self.floors {
            Arc::make_mut(floor).expand(old_grid, grid, growth);
        }
        self.grid = grid;
    }

    /// Checks a scene that came from a file.
    ///
    /// # Errors
    /// [`SceneError::Corrupt`] when cells, objects or notes do not fit the grid, or ids repeat.
    pub fn validate(&self) -> Result<(), SceneError> {
        let corrupt = |why: &str| Err(SceneError::Corrupt(why.to_owned()));
        let mut ends = std::collections::HashSet::new();
        let mut names = std::collections::HashSet::new();
        for stair in &self.stairs {
            if stair.ends[0].floor == stair.ends[1].floor
                || stair
                    .manual_ft
                    .is_some_and(|n| n == 0 || n > crate::scene::Stair::MAX_MANUAL_FT || n % 5 != 0)
                || stair.ends.iter().any(|end| {
                    end.floor >= self.floors.len()
                        || !self.grid.contains(end.cell)
                        || !ends.insert(*end)
                })
            {
                return corrupt("invalid stair");
            }
            if stair.positions.iter().any(|p| {
                p.name.trim().is_empty()
                    || !names.insert(&p.name)
                    || p.feet == 0
                    || p.feet > stair.feet(self)
                    || p.feet % 5 != 0
            }) {
                return corrupt("invalid stair position");
            }
        }
        let mut elevations = std::collections::HashSet::new();
        for floor in &self.floors {
            if floor.details.name.trim().is_empty()
                || !floor.details.ceiling.valid()
                || !elevations.insert(floor.details.elevation_ft)
            {
                return corrupt("invalid floor details or repeated elevation");
            }
            floor.validate(self.grid)?;
        }
        if self
            .image_board
            .as_ref()
            .is_some_and(|board| !board.valid())
        {
            return corrupt("invalid scene image or markers");
        }
        Ok(())
    }
}

impl FloorMap {
    fn expand(&mut self, old_grid: GridSize, grid: GridSize, growth: Growth) {
        let Growth { shift_x, shift_y } = growth;
        self.projection_cache = roofs::ProjectionCache::default();
        Arc::make_mut(&mut self.fog).regrow(old_grid, grid, shift_x, shift_y);
        let mut cells = vec![Cell::default(); cell_count(grid)];
        let new_cols = grid.cols() as usize;
        for (row, line) in self.cells.chunks(old_grid.cols() as usize).enumerate() {
            let start = (row + shift_y as usize) * new_cols + shift_x as usize;
            cells[start..start + line.len()].copy_from_slice(line);
        }
        self.cells = Arc::new(cells);
        self.shift_geometry(growth);
        let shift = |p: &mut CellPos| *p = growth.translate(*p);
        self.objects.iter_mut().for_each(|o| shift(&mut o.pos));
        self.notes.iter_mut().for_each(|n| shift(&mut n.pos));
        self.floor_positions
            .iter_mut()
            .for_each(|p| shift(&mut p.pos));
        self.roof_materials = std::mem::take(&mut self.roof_materials)
            .into_iter()
            .map(|(p, material)| (growth.translate(p), material))
            .collect();
        self.roof_edits = std::mem::take(&mut self.roof_edits)
            .into_iter()
            .map(|(p, v)| (growth.translate(p), v))
            .collect();
        self.balcony = std::mem::take(&mut self.balcony)
            .into_iter()
            .map(|(pos, value)| (growth.translate(pos), value))
            .collect();
        self.effects.iter_mut().for_each(|e| shift(&mut e.pos));
        self.lights
            .iter_mut()
            .for_each(|l| shift(&mut l.source.pos));
        self.light_zones.iter_mut().for_each(|z| shift(&mut z.pos));
    }

    fn validate(&self, grid: GridSize) -> Result<(), SceneError> {
        let corrupt = |why: &str| Err(SceneError::Corrupt(why.to_owned()));
        if self.cells.len() != cell_count(grid) {
            return corrupt("cell count does not match the grid");
        }
        self.validate_geometry(grid)?;
        if !self.objects.iter().all(|o| o.fits(grid)) {
            return corrupt("an object lies outside the scene");
        }
        if !self.notes.iter().all(|n| grid.contains(n.pos)) {
            return corrupt("a note lies outside the scene");
        }
        if !self.effects.iter().all(|e| grid.contains(e.pos)) {
            return corrupt("an effect lies outside the scene");
        }
        if !self.lights.iter().all(|l| grid.contains(l.source.pos)) {
            return corrupt("a light lies outside the scene");
        }
        if !self.light_zones.iter().all(|z| grid.contains(z.pos)) {
            return corrupt("a light zone lies outside the scene");
        }
        if self
            .roof_edits
            .keys()
            .chain(self.roof_materials.keys())
            .any(|&pos| !grid.contains(pos))
        {
            return corrupt("roof outside scene");
        }
        if !self.balcony.keys().all(|&pos| grid.contains(pos)) {
            return corrupt("a balcony mark lies outside the scene");
        }
        let mut positions = std::collections::BTreeSet::new();
        if !self.floor_positions.iter().all(|p| {
            grid.contains(p.pos)
                && !p.label.trim().is_empty()
                && p.label.chars().count() <= 48
                && positions.insert(p.pos)
        }) {
            return corrupt("invalid or repeated floor position marker");
        }
        self.fog.validate(grid).map_err(SceneError::Corrupt)?;
        let mut ids: Vec<u32> = self
            .objects
            .iter()
            .map(|o| o.id.0)
            .chain(self.notes.iter().map(|n| n.id.0))
            .chain(self.lights.iter().map(|l| l.id.0))
            .chain(self.effects.iter().map(|e| e.id.0))
            .collect();
        ids.sort_unstable();
        if ids.windows(2).any(|w| w[0] == w[1]) {
            return corrupt("two items share an id");
        }
        if ids.last().is_some_and(|&max| max >= self.next_id) {
            return corrupt("next id is not above the used ids");
        }
        if self.next_id == u32::MAX {
            return corrupt("the id counter is used up");
        }
        Ok(())
    }
}

fn cell_count(grid: GridSize) -> usize {
    grid.cols() as usize * grid.rows() as usize
}

/// New size of one axis and how far old content moves, so that `at` is inside.
/// Shift and size are checked against [`MAX_SIDE`] before any cast.
fn grow_axis(at: i64, size: u32) -> Result<(u32, u32), SceneError> {
    let size = i64::from(size);
    let (shift, new_size) = if at < 0 {
        (at.saturating_neg(), size.saturating_sub(at))
    } else {
        (0, size.max(at.saturating_add(1)))
    };
    let checked = u32::try_from(new_size)
        .ok()
        .filter(|&side| side <= MAX_SIDE)
        .ok_or(SceneError::Grid(GridError::TooLarge {
            side: u32::try_from(new_size).unwrap_or(u32::MAX),
        }))?;
    // shift < new_size <= MAX_SIDE here.
    let shift = u32::try_from(shift).unwrap_or(0);
    Ok((shift, checked))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::compute_lightmap;
    use proptest::prelude::*;

    fn scene(cols: u32, rows: u32) -> Scene {
        Scene::new("Таверна", GridSize::new(cols, rows).unwrap(), ThemeId(1))
    }

    fn cell(kind: CellKind) -> Cell {
        Cell {
            kind,
            theme: ThemeId(1),
            look: 0,
        }
    }

    #[test]
    fn sparse_fog_undo_drops_the_old_mask_and_restores_its_cells() {
        let mut current = scene(128, 128);
        let grid = current.grid();
        current.fog_mut().set_all(grid, true);
        let original = current.clone();
        let changed = CellPos::new(4, 7);
        current.fog_mut().set_revealed(grid, changed, false);
        let first = UndoEdit::between(original.clone(), &current);
        let sparse = current.clone();
        current.fog_mut().set_all(grid, false);
        UndoEdit::between(sparse.clone(), &current).restore(&mut current);
        assert_eq!(current, sparse);
        assert!(!first.before.fog().is_revealed(grid, CellPos::new(0, 0)));
        first.restore(&mut current);
        assert_eq!(current, original);
    }

    #[test]
    fn light_and_fog_edits_share_unchanged_terrain_with_snapshots() {
        let mut current = scene(100, 100);
        let snapshot = current.clone();
        current.ambient = LightLevel::Bright;
        assert!(std::ptr::eq(snapshot.cells(), current.cells()));
        assert!(std::ptr::eq(snapshot.fog(), current.fog()));
        let grid = current.grid();
        current.fog_mut().set_all(grid, true);
        assert!(std::ptr::eq(snapshot.cells(), current.cells()));
        current
            .set_cell(CellPos::new(1, 1), cell(CellKind::Wall))
            .unwrap();
        assert_ne!(snapshot.cells(), current.cells());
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

    fn bench(x: u32, y: u32) -> NewObject {
        NewObject {
            prop: "bench".into(),
            width: 4,
            height: 1,
            ..barrel(x, y)
        }
    }

    fn floor_with_wall_row(row: u32) -> Scene {
        let mut s = scene(10, 10);
        for y in 0..10 {
            for x in 0..10 {
                let kind = if y == row {
                    CellKind::Wall
                } else {
                    CellKind::Floor
                };
                s.set_cell(CellPos::new(x, y), cell(kind)).unwrap();
            }
        }
        s
    }

    #[test]
    fn a_fire_in_a_wall_lights_only_the_side_it_faces() {
        let mut s = floor_with_wall_row(5);
        let id = s
            .add_effect(EffectKind::Fireplace, CellPos::new(5, 5))
            .unwrap();
        // Unturned, a fireplace opens downward.
        assert_eq!(s.light_sources()[0].pos, CellPos::new(5, 6));
        let map = compute_lightmap(&s, LightLevel::Dark, &s.light_sources());
        assert_eq!(map.get(CellPos::new(5, 8)), LightLevel::Bright);
        assert_eq!(
            map.get(CellPos::new(5, 2)),
            LightLevel::Dark,
            "not through the wall"
        );
        s.turn_effect(id, true);
        s.turn_effect(id, true);
        assert_eq!(
            s.light_sources()[0].pos,
            CellPos::new(5, 4),
            "turned to face up"
        );
        // A fire on open floor lights from where it stands.
        let mut open = floor_with_wall_row(9);
        open.add_effect(EffectKind::Campfire, CellPos::new(3, 3))
            .unwrap();
        assert_eq!(open.light_sources()[0].pos, CellPos::new(3, 3));
    }

    #[test]
    fn light_crosses_outside_ground_but_feet_do_not() {
        let b = CellKind::Void.blocks();
        assert!(!b.light, "a campfire in a meadow lights the clearing");
        assert!(b.movement);
        let mut s = scene(15, 15);
        s.add_effect(EffectKind::Campfire, CellPos::new(7, 7))
            .unwrap();
        let map = compute_lightmap(&s, LightLevel::Dark, &s.light_sources());
        assert_eq!(map.get(CellPos::new(7, 10)), LightLevel::Bright);
    }

    #[test]
    fn effects_under_the_fog_are_not_shown() {
        let mut s = scene(6, 6);
        let grid = s.grid();
        let hidden = s
            .add_effect(EffectKind::Campfire, CellPos::new(1, 1))
            .unwrap();
        let seen = s.add_effect(EffectKind::Flies, CellPos::new(4, 4)).unwrap();
        s.fog_mut().set_all(grid, false);
        s.fog_mut().set_revealed(grid, CellPos::new(4, 4), true);
        let shown: Vec<_> = s.shown_effects().map(|e| e.id).collect();
        assert_eq!(shown, vec![seen]);
        assert!(!shown.contains(&hidden));
    }

    #[test]
    fn effects_sharing_an_id_are_corrupt() {
        let mut s = scene(6, 6);
        s.add_effect(EffectKind::Campfire, CellPos::new(1, 1))
            .unwrap();
        s.add_effect(EffectKind::Lamp, CellPos::new(2, 2)).unwrap();
        let twin = s.effects[0].id;
        s.effects[1].id = twin;
        assert!(matches!(s.validate(), Err(SceneError::Corrupt(_))));
    }

    #[test]
    fn rotations_turn_both_ways_and_come_back() {
        assert_eq!(Rotation::R0.clockwise(), Rotation::R90);
        assert_eq!(Rotation::R270.clockwise(), Rotation::R0);
        assert_eq!(Rotation::R0.counterclockwise(), Rotation::R270);
        for r in [Rotation::R0, Rotation::R90, Rotation::R180, Rotation::R270] {
            assert_eq!(r.clockwise().counterclockwise(), r);
            assert_eq!(r.clockwise().clockwise().clockwise().clockwise(), r);
        }
        assert_eq!(Rotation::R270.quarter_turns(), 3);
    }

    #[test]
    fn a_placed_prop_turns_in_place() {
        let mut s = scene(10, 10);
        let id = s.add_object(bench(2, 5)).unwrap();
        s.turn_object(id, true).unwrap();
        let o = s.objects()[0].clone();
        assert_eq!(o.rotation, Rotation::R90);
        assert_eq!(o.footprint(), (1, 4));
        assert!(o.fits(s.grid()));
        // It stays where it was: the old middle is still under it.
        assert!(
            o.covers(CellPos::new(3, 5)) || o.covers(CellPos::new(4, 5)),
            "{o:?}"
        );
        s.turn_object(id, false).unwrap();
        assert_eq!(s.objects()[0].rotation, Rotation::R0);
        assert_eq!(s.objects()[0].footprint(), (4, 1));
        assert_eq!(
            s.turn_object(ObjectId(999), true),
            Err(SceneError::BadObject)
        );
    }

    #[test]
    fn turning_back_and_forth_does_not_walk_a_prop_away() {
        for (w, h) in [(4, 1), (2, 1), (2, 3), (3, 3)] {
            let new = NewObject {
                width: w,
                height: h,
                ..barrel(4, 4)
            };
            let mut s = scene(12, 12);
            let id = s.add_object(new).unwrap();
            s.turn_object(id, true).unwrap();
            s.turn_object(id, false).unwrap();
            assert_eq!(
                s.objects()[0].pos,
                CellPos::new(4, 4),
                "{w}x{h} there and back"
            );
            for _ in 0..4 {
                s.turn_object(id, true).unwrap();
            }
            assert_eq!(s.objects()[0].pos, CellPos::new(4, 4), "{w}x{h} four turns");
            for _ in 0..4 {
                s.turn_object(id, false).unwrap();
            }
            assert_eq!(s.objects()[0].pos, CellPos::new(4, 4), "{w}x{h} four back");
        }
    }

    #[test]
    fn a_prop_at_the_edge_turns_and_stays_inside() {
        let mut s = scene(10, 10);
        let id = s.add_object(bench(6, 9)).unwrap();
        s.turn_object(id, true).unwrap();
        let o = &s.objects()[0];
        assert_eq!(o.footprint(), (1, 4));
        assert!(o.fits(s.grid()), "{o:?}");
        // Too long to stand across a narrow scene: it is left as it was.
        let mut narrow = scene(6, 2);
        let id = narrow.add_object(bench(1, 0)).unwrap();
        assert_eq!(narrow.turn_object(id, true), Err(SceneError::BadObject));
        assert_eq!(narrow.objects()[0].rotation, Rotation::R0);
    }

    #[test]
    fn a_placed_effect_turns_and_old_effects_load_unturned() {
        let mut s = scene(10, 10);
        let id = s
            .add_effect(crate::effects::EffectKind::Fireplace, CellPos::new(3, 3))
            .unwrap();
        assert_eq!(s.effects()[0].rotation, Rotation::R0);
        assert!(s.turn_effect(id, true));
        assert_eq!(s.effects()[0].rotation, Rotation::R90);
        assert!(s.turn_effect(id, false));
        assert!(s.turn_effect(id, false));
        assert_eq!(s.effects()[0].rotation, Rotation::R270);
        assert!(!s.turn_effect(crate::effects::EffectId(999), true));
        let old: crate::effects::PlacedEffect =
            ron::from_str("(id: (1), kind: Lamp, pos: (x: 2, y: 3))").unwrap();
        assert_eq!(old.rotation, Rotation::R0);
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
        assert!(CellKind::Void.blocks().movement);
        assert_eq!(
            CellKind::Door {
                open: false,
                secret: false
            }
            .blocks(),
            Blocks::ALL
        );
        assert_eq!(
            CellKind::Door {
                open: true,
                secret: false
            }
            .blocks(),
            Blocks::NONE
        );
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
        s.set_cell(
            p,
            cell(CellKind::Door {
                open: false,
                secret: false,
            }),
        )
        .unwrap();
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
    fn a_note_is_found_by_its_cell() {
        let mut s = scene(5, 5);
        let id = s.add_note(CellPos::new(2, 3), "Тайник").unwrap();
        assert_eq!(s.note_at(CellPos::new(2, 3)).map(|n| n.id), Some(id));
        assert!(s.note_at(CellPos::new(3, 2)).is_none());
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
    fn lights_are_kept_with_the_scene() {
        let mut s = scene(5, 5);
        assert_eq!(s.ambient, LightLevel::Dark);
        let torch = LightSource::torch(CellPos::new(2, 2));
        let id = s.add_light(torch).unwrap();
        assert_eq!(s.light_sources(), vec![torch]);
        assert_eq!(
            s.add_light(LightSource::torch(CellPos::new(9, 9))),
            Err(SceneError::OutOfBounds(CellPos::new(9, 9)))
        );
        assert!(s.remove_light(id));
        assert!(!s.remove_light(id));
        assert_eq!(s.lights(), &[]);
    }

    #[test]
    fn growth_moves_lights() {
        let mut s = scene(3, 3);
        s.add_light(LightSource::torch(CellPos::new(1, 1))).unwrap();
        s.grow_to_include(-1, -2).unwrap();
        assert_eq!(s.lights()[0].source.pos, CellPos::new(2, 3));
        assert_eq!(s.validate(), Ok(()));
    }

    #[test]
    fn validation_catches_broken_lights() {
        let mut s = scene(4, 4);
        s.add_light(LightSource::torch(CellPos::new(0, 0))).unwrap();
        s.lights[0].source.pos = CellPos::new(4, 4);
        assert!(matches!(s.validate(), Err(SceneError::Corrupt(_))));

        let mut s = scene(4, 4);
        let note = s.add_note(CellPos::new(0, 0), "x").unwrap();
        s.add_light(LightSource::torch(CellPos::new(0, 0))).unwrap();
        s.lights[0].id = LightId(note.0);
        assert!(matches!(s.validate(), Err(SceneError::Corrupt(_))));
    }

    #[test]
    fn growth_keeps_fog_and_hides_new_cells() {
        let mut s = scene(3, 3);
        let g = s.grid();
        s.fog_mut().set_all(g, true);
        let area = s
            .fog_mut()
            .add_area(g, "Зал", [CellPos::new(0, 0)])
            .unwrap();
        s.grow_to_include(-1, 4).unwrap();
        let g = s.grid();
        assert!(
            s.fog().is_revealed(g, CellPos::new(1, 0)),
            "old cell moved right"
        );
        assert!(
            !s.fog().is_revealed(g, CellPos::new(0, 0)),
            "new column is hidden"
        );
        assert!(
            !s.fog().is_revealed(g, CellPos::new(1, 4)),
            "new rows are hidden"
        );
        assert_eq!(s.fog().area_at(CellPos::new(1, 0)), Some(area));
        assert_eq!(s.validate(), Ok(()));
    }

    #[test]
    fn validation_catches_broken_fog() {
        let mut s = scene(3, 3);
        let g = GridSize::new(5, 5).unwrap();
        s.fog_mut().set_all(g, true);
        assert!(matches!(s.validate(), Err(SceneError::Corrupt(_))));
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
        Arc::make_mut(&mut s.cells).pop();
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

        // An id counter at the top would wrap and give two items the same id.
        let mut s = scene(4, 4);
        s.next_id = u32::MAX;
        assert!(matches!(s.validate(), Err(SceneError::Corrupt(_))));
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

    #[test]
    fn paint_theme_changes_every_cell_but_not_kinds() {
        let mut s = scene(3, 2);
        s.set_cell(CellPos::new(1, 1), cell(CellKind::Wall))
            .unwrap();
        assert_eq!(s.paint_theme(ThemeId(2)), 6);
        assert!(
            (0..2).all(|y| (0..3).all(|x| s.cell(CellPos::new(x, y)).unwrap().theme == ThemeId(2)))
        );
        assert_eq!(s.cell(CellPos::new(1, 1)).unwrap().kind, CellKind::Wall);
        assert_eq!(s.paint_theme(ThemeId(2)), 0, "nothing left to change");
    }

    #[test]
    fn object_at_finds_the_topmost_object_covering_a_cell() {
        let mut s = scene(6, 6);
        let table = s
            .add_object(NewObject {
                width: 3,
                height: 2,
                ..barrel(1, 1)
            })
            .unwrap();
        let on_top = s.add_object(barrel(2, 2)).unwrap();
        assert_eq!(s.object_at(CellPos::new(1, 1)).map(|o| o.id), Some(table));
        assert_eq!(s.object_at(CellPos::new(3, 2)).map(|o| o.id), Some(table));
        assert_eq!(s.object_at(CellPos::new(2, 2)).map(|o| o.id), Some(on_top));
        assert_eq!(s.object_at(CellPos::new(4, 1)), None);
        assert_eq!(s.object_at(CellPos::new(0, 0)), None);
    }

    #[test]
    fn objects_and_effects_move_and_stay_inside_the_scene() {
        let mut s = Scene::new("move", GridSize::new(10, 10).unwrap(), ThemeId(0));
        let id = s
            .add_object(NewObject {
                prop: "bench".into(),
                pos: CellPos::new(1, 1),
                width: 3,
                height: 1,
                rotation: Rotation::R0,
                blocks: Blocks::default(),
            })
            .unwrap();
        s.move_object(id, CellPos::new(5, 6)).unwrap();
        assert_eq!(s.objects()[0].pos, CellPos::new(5, 6));
        assert!(s.object_at(CellPos::new(7, 6)).is_some());
        assert_eq!(
            s.move_object(id, CellPos::new(8, 0)),
            Err(SceneError::BadObject)
        );
        assert_eq!(s.objects()[0].pos, CellPos::new(5, 6), "stays put");
        assert_eq!(
            s.move_object(ObjectId(999), CellPos::new(0, 0)),
            Err(SceneError::BadObject)
        );
        let fire = s
            .add_effect(EffectKind::Campfire, CellPos::new(2, 2))
            .unwrap();
        s.move_effect(fire, CellPos::new(9, 9)).unwrap();
        assert!(s.effect_at(CellPos::new(9, 9)).is_some());
        assert!(s.move_effect(fire, CellPos::new(10, 0)).is_err());
        assert!(s.effect_at(CellPos::new(9, 9)).is_some());
    }

    #[test]
    fn a_closed_secret_door_is_a_wall_on_the_table() {
        let mut s = scene(3, 1);
        let door = CellPos::new(1, 0);
        s.set_cell(
            door,
            cell(CellKind::Door {
                open: false,
                secret: true,
            }),
        )
        .unwrap();
        assert_eq!(s.table_view().cell(door).unwrap().kind, CellKind::Wall);
        s.toggle_door(door).unwrap();
        assert_eq!(
            s.table_view().cell(door).unwrap().kind,
            CellKind::Door {
                open: true,
                secret: true
            },
            "once opened the players see it"
        );
    }

    #[test]
    fn plain_doors_load_from_older_files() {
        let c: Cell = ron::from_str("(kind: Door(open: true), theme: (0))").unwrap();
        assert_eq!(
            c.kind,
            CellKind::Door {
                open: true,
                secret: false
            }
        );
    }

    #[test]
    fn light_zones_are_set_cleared_and_move_with_growth() {
        let mut s = scene(4, 4);
        let at = CellPos::new(1, 1);
        assert!(s.set_light_zone(at, Some(LightLevel::Bright)));
        assert!(!s.set_light_zone(at, Some(LightLevel::Bright)), "no change");
        assert_eq!(s.light_zone(at), Some(LightLevel::Bright));
        s.grow_to_include(-1, 0).unwrap();
        assert_eq!(s.light_zone(CellPos::new(2, 1)), Some(LightLevel::Bright));
        assert!(s.set_light_zone(CellPos::new(2, 1), None));
        assert_eq!(s.light_zone(CellPos::new(2, 1)), None);
        assert!(!s.set_light_zone(CellPos::new(9, 9), Some(LightLevel::Dim)));
        s.validate().unwrap();
    }
}
