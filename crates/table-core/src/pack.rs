//! Texture packs: which picture covers which cell.
//!
//! A pack is a folder with `pack.ron`, a credits file and seamless PNG tiles. Each tile is a
//! whole number of cells wide and high, so a cell always shows one exact square of it and
//! neighbouring cells continue the picture without seams.

pub mod generation;
mod resources;
pub use resources::SceneResources;

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::grid::CellPos;
use crate::particles::Look;
use crate::scene::{Blocks, Cell, CellKind, NewObject, Rotation, ThemeId};

/// Pictures a pack may give for what fires stand on, in its `effects` folder. A missing one
/// is drawn by the program instead.
pub const EFFECT_ART: [(Look, &str); 3] = [
    (Look::FirePit, "fire_pit.png"),
    (Look::Hearth, "hearth.png"),
    (Look::Lantern, "lantern.png"),
];

/// Largest `pack.ron` we read.
pub const MAX_PACK_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaterialKind {
    /// Floors and the floor under doors.
    Floor,
    Wall,
    /// What lies outside the rooms: void cells.
    Outside,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Material {
    pub id: String,
    /// Shown to the GM in the editor.
    pub name: String,
    #[serde(default)]
    pub name_en: Option<String>,
    pub kind: MaterialKind,
    /// PNG file name inside the pack's `textures` folder.
    pub file: String,
    /// Water and the like: the texture drifts slowly across the cells.
    #[serde(default)]
    pub flow: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Theme {
    pub name: String,
    #[serde(default)]
    pub name_en: Option<String>,
    /// The first material of each list is the default for that kind of cell.
    pub floor: Vec<String>,
    pub wall: Vec<String>,
    pub outside: Vec<String>,
}

/// Largest prop side in cells.
pub const MAX_PROP_CELLS: u32 = 12;

/// A prop the GM can place: a table, a barrel, a tree. Its picture covers `width × height`
/// cells and is drawn over the floor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prop {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub name_en: Option<String>,
    /// Group in the GM's prop list: furniture, container, nature...
    pub category: String,
    /// PNG with transparency inside the pack's `objects` folder.
    pub file: String,
    pub width: u32,
    pub height: u32,
    pub blocks: Blocks,
    /// Where it may stand; floor when the pack does not say.
    #[serde(default)]
    pub placement: crate::placement::Placement,
    /// Small props can stand on it: a table, a counter.
    #[serde(default)]
    pub surface: bool,
}

impl Prop {
    #[must_use]
    pub fn display_name(&self) -> &str {
        display_name(&self.name, self.name_en.as_deref())
    }

    /// What to hand to [`crate::scene::Scene::add_object`] to place this prop.
    #[must_use]
    pub fn place(&self, pos: CellPos, rotation: Rotation) -> NewObject {
        NewObject {
            prop: self.id.clone(),
            pos,
            width: self.width,
            height: self.height,
            rotation,
            blocks: self.blocks,
        }
    }
}

impl Material {
    #[must_use]
    pub fn display_name(&self) -> &str {
        display_name(&self.name, self.name_en.as_deref())
    }
}

impl Theme {
    #[must_use]
    pub fn display_name(&self) -> &str {
        display_name(&self.name, self.name_en.as_deref())
    }
}

fn display_name<'a>(name: &'a str, english: Option<&'a str>) -> &'a str {
    crate::tr!(name, english.unwrap_or(name))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Credits {
    pub author: String,
    pub source: String,
    pub terms: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TexturePack {
    pub name: String,
    pub credits: Credits,
    /// Tile pixels per cell.
    pub cell_px: u32,
    pub materials: Vec<Material>,
    /// Indexed by [`crate::scene::ThemeId`].
    pub themes: Vec<Theme>,
    /// Older packs have no props.
    #[serde(default)]
    pub props: Vec<Prop>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackError {
    TooLarge,
    Parse(String),
    NoThemes,
    BadCellSize,
    DuplicateMaterial(String),
    /// File names must be plain names inside the pack, never paths.
    BadFile(String),
    UnknownMaterial {
        theme: String,
        id: String,
    },
    WrongKind {
        theme: String,
        id: String,
    },
    /// Every theme needs at least one floor, wall and outside material.
    MissingKind {
        theme: String,
        kind: MaterialKind,
    },
    /// A tile is not a whole number of cells.
    TileSize {
        file: String,
        width: u32,
        height: u32,
    },
    DuplicateProp(String),
    /// A prop covers no cells or more than [`MAX_PROP_CELLS`] on a side.
    BadPropSize(String),
}

/// Reads and checks `pack.ron`.
///
/// # Errors
/// Returns [`PackError`] when the text is too large, not a pack, or inconsistent.
pub fn pack_from_ron(text: &str) -> Result<TexturePack, PackError> {
    if text.len() > MAX_PACK_BYTES {
        return Err(PackError::TooLarge);
    }
    let pack: TexturePack = ron::from_str(text).map_err(|e| PackError::Parse(e.to_string()))?;
    pack.validate()?;
    Ok(pack)
}

fn plain_file_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':'])
        && !name.starts_with('.')
}

impl TexturePack {
    /// Checks that themes only name existing materials of the right kind.
    ///
    /// # Errors
    /// Returns the first problem found.
    pub fn validate(&self) -> Result<(), PackError> {
        if self.themes.is_empty() {
            return Err(PackError::NoThemes);
        }
        if self.cell_px == 0 {
            return Err(PackError::BadCellSize);
        }
        let mut seen = HashSet::new();
        for m in &self.materials {
            if !seen.insert(m.id.as_str()) {
                return Err(PackError::DuplicateMaterial(m.id.clone()));
            }
            if !plain_file_name(&m.file) {
                return Err(PackError::BadFile(m.file.clone()));
            }
        }
        let mut seen = HashSet::new();
        for prop in &self.props {
            if !seen.insert(prop.id.as_str()) {
                return Err(PackError::DuplicateProp(prop.id.clone()));
            }
            if !plain_file_name(&prop.file) {
                return Err(PackError::BadFile(prop.file.clone()));
            }
            let side = |n: u32| (1..=MAX_PROP_CELLS).contains(&n);
            if !side(prop.width) || !side(prop.height) {
                return Err(PackError::BadPropSize(prop.id.clone()));
            }
        }
        for theme in &self.themes {
            for (kind, ids) in [
                (MaterialKind::Floor, &theme.floor),
                (MaterialKind::Wall, &theme.wall),
                (MaterialKind::Outside, &theme.outside),
            ] {
                if ids.is_empty() {
                    return Err(PackError::MissingKind {
                        theme: theme.name.clone(),
                        kind,
                    });
                }
                for id in ids {
                    let material = self
                        .material(id)
                        .ok_or_else(|| PackError::UnknownMaterial {
                            theme: theme.name.clone(),
                            id: id.clone(),
                        })?;
                    if material.kind != kind {
                        return Err(PackError::WrongKind {
                            theme: theme.name.clone(),
                            id: id.clone(),
                        });
                    }
                }
            }
        }
        Ok(())
    }

    #[must_use]
    pub fn prop(&self, id: &str) -> Option<&Prop> {
        self.props.iter().find(|p| p.id == id)
    }

    #[must_use]
    pub fn material(&self, id: &str) -> Option<&Material> {
        self.materials.iter().find(|m| m.id == id)
    }

    /// The material drawn under a cell: the one its look picks among its theme's materials
    /// for the cell kind. Unknown themes and looks fall back to the first, so old scenes
    /// still draw.
    ///
    /// # Panics
    /// Never for a pack that passed [`TexturePack::validate`].
    #[must_use]
    pub fn material_for(&self, cell: Cell) -> &Material {
        let ids = self.material_ids(cell.theme, cell.kind);
        ids.get(usize::from(cell.look))
            .and_then(|id| self.material(id))
            .or_else(|| ids.iter().find_map(|id| self.material(id)))
            .unwrap_or(&self.materials[0])
    }

    /// The materials a cell of this kind can show in this theme, the default first.
    #[must_use]
    pub fn choices(&self, theme: ThemeId, kind: CellKind) -> Vec<&Material> {
        self.material_ids(theme, kind)
            .iter()
            .filter_map(|id| self.material(id))
            .collect()
    }

    fn material_ids(&self, theme: ThemeId, kind: CellKind) -> &[String] {
        let theme = self
            .themes
            .get(usize::from(theme.0))
            .unwrap_or(&self.themes[0]);
        match kind {
            CellKind::Void => &theme.outside,
            CellKind::Wall => &theme.wall,
            CellKind::Floor
            | CellKind::Door { .. }
            | CellKind::Gate { .. }
            | CellKind::GateLeaf { .. }
            | CellKind::Window
            | CellKind::Breach => &theme.floor,
        }
    }

    /// Each distinct material of this kind, with its existing saved theme and look slot.
    #[must_use]
    pub fn catalog(&self, kind: CellKind) -> Vec<(ThemeId, u8, &Material)> {
        let mut seen = HashSet::new();
        let mut entries = Vec::new();
        for i in 0..self.themes.len() {
            let Ok(theme) = u16::try_from(i) else {
                break;
            };
            let theme = ThemeId(theme);
            for (i, material) in self.choices(theme, kind).into_iter().enumerate() {
                let Ok(look) = u8::try_from(i) else {
                    break;
                };
                if seen.insert(material.id.as_str()) {
                    entries.push((theme, look, material));
                }
            }
        }
        entries
    }

    /// Checks a decoded tile's size.
    ///
    /// # Errors
    /// [`PackError::TileSize`] when a side is zero or not a whole number of cells.
    pub fn check_tile(&self, file: &str, width: u32, height: u32) -> Result<(), PackError> {
        let whole = |side: u32| side > 0 && side.is_multiple_of(self.cell_px);
        if whole(width) && whole(height) {
            Ok(())
        } else {
            Err(PackError::TileSize {
                file: file.to_owned(),
                width,
                height,
            })
        }
    }
}

/// Top-left pixel of the square a cell shows from a tile of the given size. The tile repeats
/// across the map, so neighbouring cells continue the picture.
#[must_use]
pub fn tile_offset(pos: CellPos, cell_px: u32, tile_width: u32, tile_height: u32) -> (u32, u32) {
    let wrap = |cell: u32, side: u32| {
        let side = side.max(1);
        u32::try_from(u64::from(cell) * u64::from(cell_px) % u64::from(side)).unwrap_or(0)
    };
    (wrap(pos.x, tile_width), wrap(pos.y, tile_height))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mat(id: &str, kind: MaterialKind) -> Material {
        Material {
            id: id.into(),
            name: id.into(),
            name_en: None,
            kind,
            file: format!("{id}.png"),
            flow: false,
        }
    }

    fn theme(name: &str, floor: &[&str], wall: &[&str], outside: &[&str]) -> Theme {
        let v = |s: &[&str]| s.iter().map(|x| (*x).to_owned()).collect();
        Theme {
            name: name.into(),
            name_en: None,
            floor: v(floor),
            wall: v(wall),
            outside: v(outside),
        }
    }

    fn pack() -> TexturePack {
        TexturePack {
            name: "test".into(),
            credits: Credits {
                author: "a".into(),
                source: "s".into(),
                terms: "t".into(),
            },
            cell_px: 64,
            materials: vec![
                mat("wood", MaterialKind::Floor),
                mat("rug", MaterialKind::Floor),
                mat("brick", MaterialKind::Wall),
                mat("grass", MaterialKind::Outside),
                mat("stone", MaterialKind::Floor),
                mat("rock", MaterialKind::Outside),
            ],
            themes: vec![
                theme("bright", &["wood", "rug"], &["brick"], &["grass"]),
                theme("neutral", &["stone"], &["brick"], &["rock"]),
            ],
            props: vec![
                prop("barrel", 1, 1),
                Prop {
                    blocks: Blocks::ALL,
                    ..prop("tree", 3, 3)
                },
                prop("bench", 4, 1),
            ],
        }
    }

    fn prop(id: &str, width: u32, height: u32) -> Prop {
        Prop {
            id: id.into(),
            name: id.into(),
            name_en: None,
            category: "test".into(),
            file: format!("{id}.png"),
            width,
            height,
            blocks: Blocks {
                movement: true,
                light: false,
                areas: false,
            },
            placement: crate::placement::Placement::Floor,
            surface: false,
        }
    }

    fn cell(kind: CellKind, theme: u16) -> Cell {
        Cell {
            kind,
            theme: ThemeId(theme),
            look: 0,
        }
    }

    #[test]
    fn effect_pictures_name_each_fire_base_once() {
        let looks: HashSet<_> = EFFECT_ART.iter().map(|(look, _)| *look).collect();
        assert_eq!(looks.len(), EFFECT_ART.len());
        for base in [Look::FirePit, Look::Hearth, Look::Lantern] {
            assert!(looks.contains(&base), "{base:?}");
        }
        for (_, file) in EFFECT_ART {
            assert!(
                plain_file_name(file)
                    && std::path::Path::new(file)
                        .extension()
                        .is_some_and(|e| e == "png"),
                "{file}"
            );
        }
    }

    #[test]
    fn a_pack_survives_ron() {
        let p = pack();
        let text = ron::to_string(&p).unwrap();
        assert_eq!(pack_from_ron(&text), Ok(p));
    }

    #[test]
    fn garbage_and_huge_files_are_refused() {
        assert!(matches!(
            pack_from_ron("nonsense"),
            Err(PackError::Parse(_))
        ));
        let huge = " ".repeat(MAX_PACK_BYTES + 1);
        assert_eq!(pack_from_ron(&huge), Err(PackError::TooLarge));
    }

    #[test]
    fn cells_take_the_default_material_of_their_theme() {
        let p = pack();
        assert_eq!(p.material_for(cell(CellKind::Floor, 0)).id, "wood");
        assert_eq!(p.material_for(cell(CellKind::Wall, 0)).id, "brick");
        assert_eq!(p.material_for(cell(CellKind::Void, 0)).id, "grass");
        assert_eq!(p.material_for(cell(CellKind::Floor, 1)).id, "stone");
        assert_eq!(p.material_for(cell(CellKind::Void, 1)).id, "rock");
        assert_eq!(
            p.material_for(cell(
                CellKind::Door {
                    open: false,
                    secret: false
                },
                1
            ))
            .id,
            "stone",
            "a door stands on the floor"
        );
    }

    #[test]
    fn a_cell_look_picks_another_material_of_its_theme() {
        let p = pack();
        let rug = Cell {
            look: 1,
            ..cell(CellKind::Floor, 0)
        };
        assert_eq!(p.material_for(rug).id, "rug");
        let missing = Cell {
            look: 7,
            ..cell(CellKind::Floor, 0)
        };
        assert_eq!(
            p.material_for(missing).id,
            "wood",
            "unknown looks fall back"
        );
    }

    #[test]
    fn choices_list_the_materials_a_cell_kind_can_take() {
        let p = pack();
        let ids = |kind, theme| {
            p.choices(ThemeId(theme), kind)
                .iter()
                .map(|m| m.id.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(CellKind::Floor, 0), ["wood", "rug"]);
        assert_eq!(
            ids(
                CellKind::Door {
                    open: true,
                    secret: false
                },
                0
            ),
            ["wood", "rug"]
        );
        assert_eq!(ids(CellKind::Wall, 0), ["brick"]);
        assert_eq!(ids(CellKind::Void, 1), ["rock"]);
        assert_eq!(ids(CellKind::Floor, 9), ["wood", "rug"], "unknown theme");
    }

    #[test]
    fn materials_stand_still_unless_they_flow() {
        let text = r#"(name: "p", credits: (author: "a", source: "s", terms: "t"), cell_px: 64,
            materials: [
                (id: "wood", name: "w", kind: Floor, file: "wood.png"),
                (id: "brick", name: "b", kind: Wall, file: "brick.png"),
                (id: "water", name: "v", kind: Outside, file: "water.png", flow: true),
            ],
            themes: [(name: "t", floor: ["wood"], wall: ["brick"], outside: ["water"])],
            props: [])"#;
        let p = pack_from_ron(text).unwrap();
        assert!(!p.material("wood").unwrap().flow);
        assert!(p.material("water").unwrap().flow);
    }

    #[test]
    fn an_unknown_theme_falls_back_to_the_first() {
        assert_eq!(pack().material_for(cell(CellKind::Floor, 9)).id, "wood");
    }

    #[test]
    fn materials_are_found_by_id() {
        let p = pack();
        assert_eq!(p.material("rug").map(|m| m.kind), Some(MaterialKind::Floor));
        assert_eq!(p.material("nope"), None);
    }

    #[test]
    fn broken_packs_are_refused() {
        let mut p = pack();
        p.themes.clear();
        assert_eq!(p.validate(), Err(PackError::NoThemes));

        let mut p = pack();
        p.cell_px = 0;
        assert_eq!(p.validate(), Err(PackError::BadCellSize));

        let mut p = pack();
        p.materials.push(mat("wood", MaterialKind::Floor));
        assert_eq!(
            p.validate(),
            Err(PackError::DuplicateMaterial("wood".into()))
        );

        let mut p = pack();
        p.themes[1].floor.push("marble".into());
        assert_eq!(
            p.validate(),
            Err(PackError::UnknownMaterial {
                theme: "neutral".into(),
                id: "marble".into()
            })
        );

        let mut p = pack();
        p.themes[0].wall = vec!["wood".into()];
        assert_eq!(
            p.validate(),
            Err(PackError::WrongKind {
                theme: "bright".into(),
                id: "wood".into()
            })
        );

        let mut p = pack();
        p.themes[0].outside.clear();
        assert_eq!(
            p.validate(),
            Err(PackError::MissingKind {
                theme: "bright".into(),
                kind: MaterialKind::Outside
            })
        );
    }

    #[test]
    fn file_names_cannot_leave_the_pack() {
        for bad in ["../x.png", "a/b.png", "a\\b.png", "", "C:x.png", ".."] {
            let mut p = pack();
            p.materials[0].file = bad.into();
            assert_eq!(p.validate(), Err(PackError::BadFile(bad.into())), "{bad}");
        }
    }

    #[test]
    fn the_ron_reader_validates() {
        let mut p = pack();
        p.themes.clear();
        let text = ron::to_string(&p).unwrap();
        assert_eq!(pack_from_ron(&text), Err(PackError::NoThemes));
    }

    #[test]
    fn tiles_must_be_whole_cells() {
        let p = pack();
        assert_eq!(p.check_tile("a.png", 256, 128), Ok(()));
        for (w, h) in [(0, 64), (64, 0), (100, 64), (64, 65)] {
            assert_eq!(
                p.check_tile("a.png", w, h),
                Err(PackError::TileSize {
                    file: "a.png".into(),
                    width: w,
                    height: h
                })
            );
        }
    }

    #[test]
    fn props_are_found_and_placed_with_their_size_and_blocking() {
        let p = pack();
        assert_eq!(p.prop("nope"), None);
        let tree = p.prop("tree").unwrap();
        let placed = tree.place(CellPos::new(2, 5), Rotation::R90);
        assert_eq!(
            placed,
            NewObject {
                prop: "tree".into(),
                pos: CellPos::new(2, 5),
                width: 3,
                height: 3,
                rotation: Rotation::R90,
                blocks: Blocks::ALL,
            }
        );
        let bench = p
            .prop("bench")
            .unwrap()
            .place(CellPos::new(0, 0), Rotation::R0);
        assert_eq!((bench.width, bench.height), (4, 1));
        assert!(bench.blocks.movement && !bench.blocks.light);
    }

    #[test]
    fn broken_props_are_refused() {
        let mut p = pack();
        p.props.push(prop("barrel", 1, 1));
        assert_eq!(p.validate(), Err(PackError::DuplicateProp("barrel".into())));
        for (w, h) in [(0, 1), (1, 0), (MAX_PROP_CELLS + 1, 1)] {
            let mut p = pack();
            p.props.push(prop("odd", w, h));
            assert_eq!(p.validate(), Err(PackError::BadPropSize("odd".into())));
        }
        let mut p = pack();
        p.props[0].file = "../barrel.png".into();
        assert_eq!(
            p.validate(),
            Err(PackError::BadFile("../barrel.png".into()))
        );
    }

    #[test]
    fn packs_without_props_still_load() {
        let mut p = pack();
        p.props.clear();
        let text = ron::to_string(&p).unwrap().replace(",props:[]", "");
        assert!(!text.contains("props"), "{text}");
        assert_eq!(pack_from_ron(&text), Ok(p));
    }

    #[test]
    fn neighbouring_cells_continue_the_tile_and_it_repeats() {
        assert_eq!(tile_offset(CellPos::new(0, 0), 64, 256, 128), (0, 0));
        assert_eq!(tile_offset(CellPos::new(1, 0), 64, 256, 128), (64, 0));
        assert_eq!(tile_offset(CellPos::new(3, 1), 64, 256, 128), (192, 64));
        assert_eq!(tile_offset(CellPos::new(4, 2), 64, 256, 128), (0, 0));
        assert_eq!(tile_offset(CellPos::new(5, 3), 64, 256, 128), (64, 64));
    }
}
