//! Texture packs: which picture covers which cell.
//!
//! A pack is a folder with `pack.ron`, a credits file and seamless PNG tiles. Each tile is a
//! whole number of cells wide and high, so a cell always shows one exact square of it and
//! neighbouring cells continue the picture without seams.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::grid::CellPos;
use crate::scene::{Cell, CellKind};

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
    pub kind: MaterialKind,
    /// PNG file name inside the pack's `textures` folder.
    pub file: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Theme {
    pub name: String,
    /// The first material of each list is the default for that kind of cell.
    pub floor: Vec<String>,
    pub wall: Vec<String>,
    pub outside: Vec<String>,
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
    pub fn material(&self, id: &str) -> Option<&Material> {
        self.materials.iter().find(|m| m.id == id)
    }

    /// The material drawn under a cell: its theme's default for the cell kind. Unknown themes
    /// fall back to the first one, so old scenes still draw.
    #[must_use]
    ///
    /// # Panics
    /// Never for a pack that passed [`TexturePack::validate`].
    pub fn material_for(&self, cell: Cell) -> &Material {
        let theme = self
            .themes
            .get(usize::from(cell.theme.0))
            .unwrap_or(&self.themes[0]);
        let ids = match cell.kind {
            CellKind::Void => &theme.outside,
            CellKind::Wall => &theme.wall,
            CellKind::Floor | CellKind::Door { .. } => &theme.floor,
        };
        #[allow(clippy::expect_used)]
        self.material(&ids[0])
            .expect("validated packs only name existing materials")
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
    use crate::scene::ThemeId;

    fn mat(id: &str, kind: MaterialKind) -> Material {
        Material {
            id: id.into(),
            name: id.into(),
            kind,
            file: format!("{id}.png"),
        }
    }

    fn theme(name: &str, floor: &[&str], wall: &[&str], outside: &[&str]) -> Theme {
        let v = |s: &[&str]| s.iter().map(|x| (*x).to_owned()).collect();
        Theme {
            name: name.into(),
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
        }
    }

    fn cell(kind: CellKind, theme: u16) -> Cell {
        Cell {
            kind,
            theme: ThemeId(theme),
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
            p.material_for(cell(CellKind::Door { open: false }, 1)).id,
            "stone",
            "a door stands on the floor"
        );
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
    fn neighbouring_cells_continue_the_tile_and_it_repeats() {
        assert_eq!(tile_offset(CellPos::new(0, 0), 64, 256, 128), (0, 0));
        assert_eq!(tile_offset(CellPos::new(1, 0), 64, 256, 128), (64, 0));
        assert_eq!(tile_offset(CellPos::new(3, 1), 64, 256, 128), (192, 64));
        assert_eq!(tile_offset(CellPos::new(4, 2), 64, 256, 128), (0, 0));
        assert_eq!(tile_offset(CellPos::new(5, 3), 64, 256, 128), (64, 64));
    }
}
