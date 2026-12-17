//! Scene and campaign files: RON text with a format version, so old files keep loading
//! after the program changes. A newer file than the program knows is refused, never guessed.

use std::fmt;
use std::io::{self, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::campaign::Campaign;
use crate::handouts::HandoutKind;
use crate::image_board::ImageBoard;
use crate::scene::Scene;

/// Current version of the scene file format. Bump it, in the same change, whenever a field or
/// an enum variant is added or changed, and add a migration: a program that finds a newer
/// format refuses the file, while an old program that finds a new field it does not know
/// would drop it silently on its next save. Format 2 only marks files written after the
/// fields `look`, `secret`, `ambient`, `lights`, `fog`, `effects` and `tags` arrived.
/// Format 3 supports the larger grid and fog mask.
/// Format 4 adds an optional scene image and its markers.
/// Format 5 adds windows, paired gates and wall breaches and upgrades legacy rowboats.
/// Format 6 was used by the separate large-map experiment.
/// Format 7 stores independent floors on a shared grid.
/// Format 8 adds balcony geometry and floor position markers.
/// Format 9 adds linked stair landings. Older scenes default to an empty list.
/// Format 10 stores named positions measured from the lower landing.
/// Format 11 stores manual roof coverage edits per floor.
/// Format 12 uses uniform floor spacing and permits a named position on the final landing.
/// Format 13 adds per-cell roof finishes and material-specific railing edges.
/// Format 14 stores the automatic expansion setting. Older scenes expand by default.
/// Format 15 stores sparse wall geometry. Earlier floors default to plain cells.
/// Format 16 preserves the local footprint of fitted openings.
/// Format 17 stores oval paths and sparse terrain rounding. Earlier floors have no marks.
/// Format 18 adds natural roof finishes. Absent styles retain the old tiled default.
pub const SCENE_FORMAT: u32 = 18;
/// Current version of the campaign file format; the same rule as [`SCENE_FORMAT`].
/// Format 6 stores the session plan and the previous location.
/// Format 7 stores the audio library and scene assignments.
/// Format 8 supports the new floor data in embedded scenes.
/// Format 9 adds campaign handouts and scene links. Older saves default to an empty library.
/// Format 10 supports balcony geometry and floor position markers in embedded scenes.
/// Format 11 stores those stairs in campaign copies.
/// Format 12 stores named stair positions in campaign scenes.
/// Format 13 stores recoverable campaign scene copies. Older campaigns start with empty trash.
/// Format 14 keeps roof edits in embedded scenes.
/// Format 15 applies the floor migration to live and trashed scene copies.
/// Format 16 preserves roof and railing finishes in embedded scenes.
/// Format 17 stores automatic expansion in embedded scenes.
/// Format 19 stores a curtain library and its active selection.
/// Format 20 includes wall geometry in active and trashed scene copies.
/// Format 21 preserves fitted openings on live and archived floors.
/// Format 22 carries shape finishes on both live and archived floors.
/// Format 23 keeps the same finish migration for live and archived maps.
pub const CAMPAIGN_FORMAT: u32 = 23;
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

#[derive(Deserialize)]
struct Header {
    format: u32,
}

#[derive(Serialize)]
struct SceneFileOut<'a> {
    format: u32,
    scene: &'a Scene,
}

#[derive(Deserialize)]
struct SceneFileIn {
    scene: Scene,
}

#[derive(Serialize)]
struct CampaignFileOut<'a> {
    format: u32,
    campaign: &'a Campaign,
}

#[derive(Deserialize)]
struct CampaignFileIn {
    campaign: Campaign,
}

fn serialize_error(error: ron::Error) -> FileError {
    FileError::Parse(error.to_string())
}

/// Check the compact representation used as the fallback on disk. A campaign
/// must fit including all the other scene copies, handouts and trash.
pub(crate) fn check_construction_size(
    scene: &Scene,
    target: Option<(&Campaign, crate::campaign::CampaignSceneId)>,
) -> Result<(), FileError> {
    let bytes = construction_bytes(scene, target)?;
    if bytes > MAX_FILE_BYTES {
        return Err(FileError::TooLarge { bytes });
    }
    Ok(())
}

// Count compact RON without allocating a second file on every mouse-up.
// The normal writer still handles all metadata, including images and geometry.
#[derive(Default)]
struct ByteCount(usize);

impl fmt::Write for ByteCount {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.0 = self.0.saturating_add(s.len());
        Ok(())
    }
}

fn construction_bytes(
    scene: &Scene,
    target: Option<(&Campaign, crate::campaign::CampaignSceneId)>,
) -> Result<usize, FileError> {
    let mut bytes = ByteCount::default();
    if let Some((campaign, id)) = target {
        let mut candidate = campaign.clone();
        let copy = candidate
            .scene_mut(id)
            .ok_or_else(|| FileError::Invalid("missing campaign scene".into()))?;
        copy.clone_from(scene);
        for map in candidate.saved_scenes_mut() {
            count_grids(map, &mut bytes)?;
        }
        ron::ser::to_writer(
            &mut bytes,
            &CampaignFileOut {
                format: CAMPAIGN_FORMAT,
                campaign: &candidate,
            },
        )
    } else {
        let mut candidate = scene.clone();
        count_grids(&mut candidate, &mut bytes)?;
        ron::ser::to_writer(
            &mut bytes,
            &SceneFileOut {
                format: SCENE_FORMAT,
                scene: &candidate,
            },
        )
    }
    .map_err(serialize_error)?;
    Ok(bytes.0)
}

// Only on a disposable copy. Empty vectors still serialize as []. Count their
// contents separately: compact RON inserts one comma between consecutive cells.
fn count_grids(scene: &mut Scene, bytes: &mut ByteCount) -> Result<(), FileError> {
    let mut sizes = std::collections::HashMap::new();
    for cells in scene.take_cell_grids() {
        bytes.0 = bytes.0.saturating_add(cells.len().saturating_sub(1));
        for run in cells.chunk_by(PartialEq::eq) {
            let cell = run[0];
            let len = if let Some(&len) = sizes.get(&cell) {
                len
            } else {
                let mut size = ByteCount::default();
                ron::ser::to_writer(&mut size, &cell).map_err(serialize_error)?;
                // Bound the cache even on a map with a different look at every cell.
                if sizes.len() < 1024 {
                    sizes.insert(cell, size.0);
                }
                size.0
            };
            bytes.0 = bytes.0.saturating_add(run.len().saturating_mul(len));
        }
    }
    Ok(())
}

fn to_ron<T: Serialize>(value: &T) -> Result<String, FileError> {
    let mut text = ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default())
        .map_err(serialize_error)?;
    // Preserve readable RON for smaller scenes and keep large grids within the read limit.
    if text.len() > MAX_FILE_BYTES {
        drop(text);
        text = ron::to_string(value).map_err(serialize_error)?;
    }
    guard_size(text, MAX_FILE_BYTES)
}

/// Refuses text that a read would refuse again: a file written but never opened again is
/// worse than a save that fails at once.
fn guard_size(text: String, max: usize) -> Result<String, FileError> {
    if text.len() > max {
        return Err(FileError::TooLarge { bytes: text.len() });
    }
    Ok(text)
}

fn parse<'a, T: Deserialize<'a>>(text: &'a str) -> Result<T, FileError> {
    ron::from_str(text).map_err(|e| FileError::Parse(e.to_string()))
}

/// Reads the format version, refusing oversized and newer files.
pub(crate) fn read_format(text: &str, supported: u32) -> Result<u32, FileError> {
    if text.len() > MAX_FILE_BYTES {
        return Err(FileError::TooLarge { bytes: text.len() });
    }
    let Header { format } = parse(text)?;
    if format > supported {
        return Err(FileError::Newer {
            found: format,
            supported,
        });
    }
    Ok(format)
}

/// Saves a scene as RON text.
///
/// # Errors
/// Only if serialization fails, which would be a bug.
pub fn scene_to_ron(scene: &Scene) -> Result<String, FileError> {
    to_ron(&SceneFileOut {
        format: SCENE_FORMAT,
        scene,
    })
}

/// Loads a scene, migrating older formats.
///
/// # Errors
/// See [`FileError`].
pub fn scene_from_ron(text: &str) -> Result<Scene, FileError> {
    // The scene's serde defaults migrate fields absent in older formats.
    let format = read_format(text, SCENE_FORMAT)?;
    let mut scene = match format {
        1..=5 | 7..=SCENE_FORMAT => parse::<SceneFileIn>(text)?.scene,
        6 => {
            return Err(FileError::Invalid(
                "scene format 6 belongs to the experimental large-map build".to_owned(),
            ));
        }
        other => return Err(FileError::Invalid(format!("unknown format {other}"))),
    };
    scene
        .validate()
        .map_err(|e| FileError::Invalid(e.to_string()))?;
    if format < 5 {
        scene.upgrade_rowboats();
    }
    if format < 12 {
        scene.normalize_floor_stack();
    } else {
        scene.verify_floor_spacing()?;
    }
    Ok(scene)
}

/// Saves a campaign as RON text.
///
/// # Errors
/// Only if serialization fails, which would be a bug.
pub fn campaign_to_ron(campaign: &Campaign) -> Result<String, FileError> {
    to_ron(&CampaignFileOut {
        format: CAMPAIGN_FORMAT,
        campaign,
    })
}

/// Adds valid cards in picker order while the campaign can still be saved.
/// The caller can write the result in one atomic save.
///
/// # Errors
/// Returns an error if the campaign cannot be serialized.
pub fn add_handouts_within_save_limit(
    campaign: &mut Campaign,
    items: impl IntoIterator<Item = (String, ImageBoard)>,
) -> Result<usize, FileError> {
    add_handouts_within(campaign, items, MAX_FILE_BYTES)
}

fn add_handouts_within(
    campaign: &mut Campaign,
    items: impl IntoIterator<Item = (String, ImageBoard)>,
    max: usize,
) -> Result<usize, FileError> {
    let compact_len = |campaign: &Campaign| {
        ron::to_string(&CampaignFileOut {
            format: CAMPAIGN_FORMAT,
            campaign,
        })
        .map(|text| text.len())
        .map_err(serialize_error)
    };
    let mut accepted = 0;
    let mut current_len = compact_len(campaign)?;
    for (name, image) in items {
        let encoded_len = image.bytes().len().div_ceil(3) * 4;
        if encoded_len >= max.saturating_sub(current_len) {
            continue;
        }
        let mut next = campaign.clone();
        if next
            .handouts_mut()
            .add(name, HandoutKind::Note, image)
            .is_some()
        {
            let next_len = compact_len(&next)?;
            if next_len <= max {
                *campaign = next;
                current_len = next_len;
                accepted += 1;
            }
        }
    }
    Ok(accepted)
}

/// Loads a campaign, migrating older formats.
///
/// # Errors
/// See [`FileError`].
pub fn campaign_from_ron(text: &str) -> Result<Campaign, FileError> {
    let format = read_format(text, CAMPAIGN_FORMAT)?;
    let mut campaign = match format {
        1..=CAMPAIGN_FORMAT => parse::<CampaignFileIn>(text)?.campaign,
        other => return Err(FileError::Invalid(format!("unknown format {other}"))),
    };
    if format < 19 {
        campaign.migrate_curtain();
    }
    campaign.validate().map_err(FileError::Invalid)?;
    if format < 5 {
        let ids: Vec<_> = campaign.scenes().iter().map(|copy| copy.id).collect();
        for id in ids {
            if let Some(scene) = campaign.scene_mut(id) {
                scene.upgrade_rowboats();
            }
        }
    }
    if format < 15 {
        campaign.normalize_floor_stacks();
    } else {
        for copy in campaign.scenes().iter().chain(campaign.trash()) {
            copy.scene.verify_floor_spacing()?;
        }
    }
    Ok(campaign)
}

/// Writes a file so that a crash or power loss leaves either the old or the new content,
/// never half of it: write a temporary file next to it, flush to disk, then rename.
///
/// # Errors
/// Any I/O error; the old file is then untouched.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut tmp_name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no file name"))?
        .to_os_string();
    tmp_name.push(".tmp");
    let tmp = path.with_file_name(tmp_name);
    let result = (|| {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        // Best effort: a leftover temporary file is harmless, the original is intact.
        let _ = std::fs::remove_file(&tmp);
    }
    result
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
                look: 0,
            },
        )
        .unwrap();
        s.set_cell(
            CellPos::new(1, 0),
            Cell {
                kind: CellKind::Door {
                    open: true,
                    secret: false,
                },
                theme: ThemeId(1),
                look: 0,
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
    fn construction_size_matches_compact_ron_including_trash_and_every_floor() {
        let mut scene = sample_scene();
        let mut campaign = Campaign::new("Карта \"№1\"");
        let target = campaign.add_scene_copy(&scene, None);
        let other = campaign.add_scene_copy(&scene, None);
        assert!(campaign.trash_scene(other));
        campaign.add_scene_copy(&scene, None);
        scene.add_floor_above("Верх").unwrap();
        for x in [0, 1, 3, 5] {
            scene
                .set_cell(
                    CellPos::new(x, 0),
                    Cell {
                        kind: CellKind::GateLeaf {
                            open: false,
                            toward: crate::scene::GateSide::West,
                        },
                        theme: ThemeId(u16::MAX),
                        look: u8::MAX,
                    },
                )
                .unwrap();
        }
        let expected = ron::to_string(&SceneFileOut {
            format: SCENE_FORMAT,
            scene: &scene,
        })
        .unwrap();
        assert_eq!(construction_bytes(&scene, None).unwrap(), expected.len());
        let mut replaced = campaign.clone();
        replaced.scene_mut(target).unwrap().clone_from(&scene);
        let expected = ron::to_string(&CampaignFileOut {
            format: CAMPAIGN_FORMAT,
            campaign: &replaced,
        })
        .unwrap();
        assert_eq!(
            construction_bytes(&scene, Some((&campaign, target))).unwrap(),
            expected.len()
        );
        assert_eq!(campaign.scene(target), Some(&sample_scene()));
    }

    #[test]
    fn construction_size_refuses_a_campaign_over_the_limit_before_installing() {
        let mut campaign = Campaign::new("Large");
        let scene = Scene::new("Limit", GridSize::new(1000, 1000).unwrap(), ThemeId(0));
        let id = campaign.add_scene_copy(&scene, None);
        campaign.add_scene_copy(&scene, None);
        assert!(check_construction_size(&scene, Some((&campaign, id))).is_ok());
        let removed = campaign.add_scene_copy(&scene, None);
        assert!(campaign.trash_scene(removed));
        assert!(matches!(
            check_construction_size(&scene, Some((&campaign, id))),
            Err(FileError::TooLarge { bytes }) if bytes > MAX_FILE_BYTES
        ));
    }

    /// Relative performance check for the manual geometry acceptance run.
    /// Keep wall-clock assertions out of concurrent CI jobs.
    #[test]
    #[ignore = "run separately on a quiet machine"]
    fn large_grid_construction_preflight() {
        use std::time::Instant;
        let scene = Scene::new("Limit", GridSize::new(1000, 1000).unwrap(), ThemeId(0));
        let start = Instant::now();
        let reference = ron::to_string(&SceneFileOut {
            format: SCENE_FORMAT,
            scene: &scene,
        })
        .unwrap();
        let full = start.elapsed();
        assert!(reference.len() < MAX_FILE_BYTES);
        let start = Instant::now();
        check_construction_size(&scene, None).unwrap();
        let preflight = start.elapsed();
        assert!(
            preflight < full / 2,
            "preflight {preflight:?}, full {full:?}"
        );
    }

    #[test]
    fn scene_round_trips() {
        let scene = sample_scene();
        let text = scene_to_ron(&scene).unwrap();
        assert!(text.contains("format: 18"), "{text}");
        assert_eq!(scene_from_ron(&text).unwrap(), scene);
    }

    /// Files written by version 1 must load forever. Never edit this fixture; add new ones.
    #[test]
    fn loads_scene_format_1_fixture() {
        let scene = scene_from_ron(include_str!("../tests/fixtures/scene_v1.ron")).unwrap();
        assert_eq!(scene, sample_scene());
    }

    #[test]
    fn loads_format_2_fixtures() {
        let scene = scene_from_ron(include_str!("../tests/fixtures/scene_v2.ron")).unwrap();
        assert_eq!(scene.grid(), GridSize::new(1, 1).unwrap());
        assert!(scene.fog().is_revealed(scene.grid(), CellPos::new(0, 0)));
        assert_eq!(scene.cell(CellPos::new(0, 0)).unwrap().look, 2);
        let campaign =
            campaign_from_ron(include_str!("../tests/fixtures/campaign_v2.ron")).unwrap();
        assert_eq!(campaign.scenes()[0].scene, scene);
    }

    #[test]
    fn largest_scene_round_trips_through_files() {
        let grid = GridSize::new(1000, 1000).unwrap();
        let mut scene = Scene::new("Large map", grid, ThemeId(0));
        scene.fog_mut().set_all(grid, true);
        let text = scene_to_ron(&scene).unwrap();
        assert_eq!(scene_from_ron(&text).unwrap(), scene);
        let mut campaign = Campaign::new("Large campaign");
        campaign.add_scene_copy(&scene, None);
        let text = campaign_to_ron(&campaign).unwrap();
        assert_eq!(campaign_from_ron(&text).unwrap(), campaign);
        assert!(GridSize::new(1001, 1000).is_err());
        assert!(GridSize::new(1000, 1001).is_err());
    }

    #[test]
    fn old_scenes_expand_by_default_and_fixed_bounds_survive_save() {
        let mut scene = scene_from_ron(include_str!("../tests/fixtures/scene_v13.ron")).unwrap();
        let campaign =
            campaign_from_ron(include_str!("../tests/fixtures/campaign_v16.ron")).unwrap();
        assert!(scene.auto_expand);
        assert!(campaign.scenes()[0].scene.auto_expand);
        scene.auto_expand = false;
        assert_eq!(
            scene_from_ron(&scene_to_ron(&scene).unwrap()).unwrap(),
            scene
        );
    }

    #[test]
    fn refuses_newer_format() {
        let text = scene_to_ron(&sample_scene())
            .unwrap()
            .replace("format: 18", "format: 19");
        assert_eq!(
            scene_from_ron(&text),
            Err(FileError::Newer {
                found: 19,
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
    fn batch_keeps_the_cards_that_fit_an_existing_campaign() {
        let mut campaign = Campaign::new("Campaign");
        campaign.add_scene_copy(&sample_scene(), None);
        let small = ImageBoard::new(vec![0; 8], [1, 1]).unwrap();
        let large = ImageBoard::new(vec![0; 1024], [1, 1]).unwrap();
        let mut with_two = campaign.clone();
        assert!(
            with_two
                .handouts_mut()
                .add("A", HandoutKind::Note, small.clone())
                .is_some()
        );
        assert!(
            with_two
                .handouts_mut()
                .add("C", HandoutKind::Note, small.clone())
                .is_some()
        );
        let max = ron::to_string(&CampaignFileOut {
            format: CAMPAIGN_FORMAT,
            campaign: &with_two,
        })
        .unwrap()
        .len();
        let added = add_handouts_within(
            &mut campaign,
            [
                ("A".into(), small.clone()),
                ("B".into(), large),
                ("C".into(), small),
            ],
            max,
        )
        .unwrap();
        assert_eq!(added, 2);
        assert_eq!(campaign, with_two);
    }

    #[test]
    fn campaign_refuses_newer_and_broken() {
        let c = Campaign::new("x");
        let text = campaign_to_ron(&c).unwrap();
        assert!(matches!(
            campaign_from_ron(&text.replace("format: 23", "format: 24")),
            Err(FileError::Newer { found: 24, .. })
        ));
        assert!(campaign_from_ron("(format: 1, campaign: 5)").is_err());
    }

    #[test]
    fn format_12_campaign_starts_with_empty_trash_and_round_trips_archived_copies() {
        let mut campaign =
            campaign_from_ron(include_str!("../tests/fixtures/campaign_v12.ron")).unwrap();
        assert_eq!(campaign.trash(), []);
        let id = campaign.current().unwrap();
        let original = campaign.scene(id).unwrap().clone();
        assert!(campaign.trash_scene(id));
        let mut loaded = campaign_from_ron(&campaign_to_ron(&campaign).unwrap()).unwrap();
        assert!(loaded.restore_scene(id));
        assert_eq!(loaded.scene(id), Some(&original));
    }

    #[test]
    fn archived_scene_retains_its_audio_assignments_after_reload() {
        let mut campaign =
            campaign_from_ron(include_str!("../tests/fixtures/campaign_v7_audio.ron")).unwrap();
        let id = campaign.scenes()[0].id;
        let audio = campaign.audio().clone();
        assert!(campaign.trash_scene(id));
        let mut loaded = campaign_from_ron(&campaign_to_ron(&campaign).unwrap()).unwrap();
        assert!(loaded.restore_scene(id));
        assert_eq!(loaded.audio(), &audio);
    }

    #[test]
    fn campaigns_are_written_as_format_18_and_format_1_still_loads() {
        let c = Campaign::new("x");
        let text = campaign_to_ron(&c).unwrap();
        assert!(text.contains("format: 23"), "{text}");
        assert_eq!(
            campaign_from_ron(&text.replace("format: 23", "format: 1")).unwrap(),
            c
        );
    }

    #[test]
    fn a_file_too_large_to_load_again_is_not_written() {
        assert_eq!(
            guard_size("abcdef".to_owned(), 5),
            Err(FileError::TooLarge { bytes: 6 })
        );
        assert_eq!(guard_size("abcde".to_owned(), 5), Ok("abcde".to_owned()));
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
