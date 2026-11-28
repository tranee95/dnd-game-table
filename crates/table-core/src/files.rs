//! Scene and campaign files: RON text with a format version, so old files keep loading
//! after the program changes. A newer file than the program knows is refused, never guessed.

use std::fmt;
use std::io::{self, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::campaign::Campaign;
use crate::scene::Scene;

/// Current version of the scene file format. Bump it and add a migration when the format changes.
pub const SCENE_FORMAT: u32 = 1;
/// Current version of the campaign file format.
pub const CAMPAIGN_FORMAT: u32 = 1;
/// Files bigger than this are refused before parsing.
pub const MAX_FILE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileError {
    TooLarge {
        bytes: usize,
    },
    /// Not a file of this program, or damaged.
    Parse(String),
    /// Written by a newer version of the program.
    Newer {
        found: u32,
        supported: u32,
    },
    /// Parsed, but the content does not hold together.
    Invalid(String),
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { bytes } => write!(f, "file is too large: {bytes} bytes"),
            Self::Parse(why) => write!(f, "file cannot be read: {why}"),
            Self::Newer { found, supported } => write!(
                f,
                "file format {found} is newer than this program supports ({supported}); update the program"
            ),
            Self::Invalid(why) => write!(f, "file content is broken: {why}"),
        }
    }
}

impl std::error::Error for FileError {}

/// Saves a scene as RON text.
///
/// # Errors
/// Only if serialization fails, which would be a bug.
pub fn scene_to_ron(scene: &Scene) -> Result<String, FileError> {
    unimplemented!()
}

/// Loads a scene, migrating older formats.
///
/// # Errors
/// See [`FileError`].
pub fn scene_from_ron(text: &str) -> Result<Scene, FileError> {
    unimplemented!()
}

/// Saves a campaign as RON text.
///
/// # Errors
/// Only if serialization fails, which would be a bug.
pub fn campaign_to_ron(campaign: &Campaign) -> Result<String, FileError> {
    unimplemented!()
}

/// Loads a campaign, migrating older formats.
///
/// # Errors
/// See [`FileError`].
pub fn campaign_from_ron(text: &str) -> Result<Campaign, FileError> {
    unimplemented!()
}

/// Writes a file so that a crash or power loss leaves either the old or the new content,
/// never half of it: write a temporary file next to it, flush to disk, then rename.
///
/// # Errors
/// Any I/O error; the old file is then untouched.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    unimplemented!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{CellPos, GridSize};
    use crate::scene::{Blocks, Cell, CellKind, NewObject, Rotation, ThemeId};
    use proptest::prelude::*;

    fn sample_scene() -> Scene {
        let mut s = Scene::new("Таверна «Пони»", GridSize::new(6, 4).unwrap(), ThemeId(1));
        s.set_cell(
            CellPos::new(0, 0),
            Cell {
                kind: CellKind::Wall,
                theme: ThemeId(1),
            },
        )
        .unwrap();
        s.set_cell(
            CellPos::new(1, 0),
            Cell {
                kind: CellKind::Door { open: true },
                theme: ThemeId(1),
            },
        )
        .unwrap();
        s.add_object(NewObject {
            prop: "barrel".into(),
            pos: CellPos::new(2, 2),
            width: 1,
            height: 1,
            rotation: Rotation::R90,
            blocks: Blocks {
                movement: true,
                light: false,
                areas: false,
            },
        })
        .unwrap();
        s.add_note(CellPos::new(3, 1), "Трактирщик знает про склеп")
            .unwrap();
        s
    }

    #[test]
    fn scene_round_trips() {
        let scene = sample_scene();
        let text = scene_to_ron(&scene).unwrap();
        assert!(text.contains("format: 1"), "{text}");
        assert_eq!(scene_from_ron(&text).unwrap(), scene);
    }

    /// Files written by version 1 must load forever. Never edit this fixture; add new ones.
    #[test]
    fn loads_scene_format_1_fixture() {
        let scene = scene_from_ron(include_str!("../tests/fixtures/scene_v1.ron")).unwrap();
        assert_eq!(scene, sample_scene());
    }

    #[test]
    fn refuses_newer_format() {
        let text = scene_to_ron(&sample_scene())
            .unwrap()
            .replace("format: 1", "format: 7");
        assert_eq!(
            scene_from_ron(&text),
            Err(FileError::Newer {
                found: 7,
                supported: SCENE_FORMAT
            })
        );
    }

    #[test]
    fn refuses_garbage_without_panicking() {
        for text in [
            "",
            "hello",
            "(format: 1)",
            "(format: 1, scene: ())",
            "\u{0}\u{1}",
        ] {
            assert!(scene_from_ron(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn refuses_inconsistent_scene() {
        let text = scene_to_ron(&sample_scene())
            .unwrap()
            .replace("cols: 6", "cols: 5");
        assert!(matches!(scene_from_ron(&text), Err(FileError::Invalid(_))));
    }

    #[test]
    fn refuses_huge_input() {
        let text = " ".repeat(MAX_FILE_BYTES + 1);
        assert_eq!(
            scene_from_ron(&text),
            Err(FileError::TooLarge {
                bytes: MAX_FILE_BYTES + 1
            })
        );
    }

    #[test]
    fn campaign_round_trips() {
        let mut c = Campaign::new("Проклятие Страда");
        c.players = vec!["Аня".into(), "Боря".into()];
        let id = c.add_scene_copy(&sample_scene(), Some("tavern".into()));
        c.start_session("2026-11-28");
        c.open_scene(id);
        let text = campaign_to_ron(&c).unwrap();
        assert_eq!(campaign_from_ron(&text).unwrap(), c);
    }

    #[test]
    fn campaign_refuses_newer_and_broken() {
        let c = Campaign::new("x");
        let text = campaign_to_ron(&c).unwrap();
        assert!(matches!(
            campaign_from_ron(&text.replace("format: 1", "format: 2")),
            Err(FileError::Newer { found: 2, .. })
        ));
        assert!(campaign_from_ron("(format: 1, campaign: 5)").is_err());
    }

    #[test]
    fn atomic_write_replaces_whole_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("scene.ron");
        atomic_write(&path, b"first").unwrap();
        atomic_write(&path, b"second").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"second");
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(leftovers, vec![std::ffi::OsString::from("scene.ron")]);
    }

    #[test]
    fn atomic_write_fails_cleanly_without_folder() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing").join("scene.ron");
        assert!(atomic_write(&path, b"x").is_err());
    }

    proptest! {
        #[test]
        fn any_text_never_panics(text in ".{0,200}") {
            let _ = scene_from_ron(&text);
            let _ = campaign_from_ron(&text);
        }
    }
}
