//! Authored scenes for the first run of the default library.

use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::calibration::Calibration;
use crate::construction::{WallControl, WallEvent, WallShape};
use crate::effects::EffectKind;
use crate::grid::{CellPos, GridSize};
use crate::light::{LightLevel, LightSource};
use crate::menu::Command;
use crate::pack::TexturePack;
use crate::scene::{Cell, CellKind, Rotation, Scene, ThemeId};
use crate::session::Session;
use crate::store::scene_path;
use crate::tools::Mode;
use crate::viewport::{ScreenSize, Viewport};

/// This order determines palette indices saved by the editor. Append new packs at the end.
pub const PACKS: [&str; 8] = [
    "starter-city",
    "starter-frost",
    "starter-caves",
    "starter-coast",
    "starter-forest",
    "starter-desert",
    "starter-marsh",
    "starter-volcanic",
];

const WATCHWELL: &str = include_str!("keeps/watchwell.ron");
const MAPS: &[&str] = &[
    include_str!("biomes/city.ron"),
    include_str!("biomes/frost.ron"),
    include_str!("biomes/caves.ron"),
    include_str!("biomes/coast.ron"),
    include_str!("biomes/forest.ron"),
    include_str!("biomes/desert.ron"),
    include_str!("biomes/marsh.ron"),
    include_str!("biomes/volcanic.ron"),
    WATCHWELL,
    include_str!("keeps/oaks.ron"),
    include_str!("keeps/tide.ron"),
    include_str!("keeps/frostgate.ron"),
    include_str!("keeps/lantern.ron"),
];

/// Adds a pack after the existing palettes, preserving their theme and material slots.
///
/// # Errors
/// Incompatible cell size or IDs already used by the existing pack.
pub fn append_pack(pack: &mut TexturePack, extra: TexturePack) -> Result<(), String> {
    if pack.cell_px != extra.cell_px {
        return Err(format!("cell size differs in {}", extra.name));
    }
    if let Some(material) = extra
        .materials
        .iter()
        .find(|m| pack.material(&m.id).is_some())
    {
        return Err(format!("duplicate material {}", material.id));
    }
    if let Some(prop) = extra.props.iter().find(|p| pack.prop(&p.id).is_some()) {
        return Err(format!("duplicate prop {}", prop.id));
    }
    pack.materials.extend(extra.materials);
    pack.props.extend(extra.props);
    pack.themes.extend(extra.themes);
    Ok(())
}

#[derive(Deserialize)]
struct Plan {
    id: String,
    name: String,
    name_en: String,
    floor: String,
    #[serde(default)]
    collection: Option<Label>,
    rows: Vec<String>,
    swatches: Vec<(char, String)>,
    levels: Vec<Level>,
}

type Point = (i64, i64);
type Label = (String, String);
#[derive(Deserialize)]
struct Level {
    name: Label,
    #[serde(default)]
    stair: Option<(bool, u32, u32)>,
    ambient: LightLevel,
    #[serde(default)]
    revealed: bool,
    #[serde(default)]
    custom_lights: Vec<(u32, u32, u32, u32)>,
    #[serde(default)]
    extra_notes: Vec<(u32, u32, String, String)>,
    build: Vec<Build>,
    props: Vec<(String, u32, u32)>,
    lights: Vec<(u32, u32)>,
    effects: Vec<(EffectKind, u32, u32)>,
    areas: Vec<(String, String, u32, u32, u32, u32)>,
    note: (u32, u32, String, String),
}

#[derive(Deserialize)]
enum Shape {
    Hall,
    Tower,
    Vault,
    Cave,
    Polygon,
}
#[derive(Deserialize)]
enum Opening {
    Door,
    Gate,
    Window,
    Secret,
}
#[derive(Deserialize)]
enum Build {
    Room(Shape, Point, Point, String, String),
    Passage(Vec<Point>, u8, String, String),
    Open(Opening, u32, u32),
    Courtyard(u32, u32, u32, u32),
    Pave(u32, u32, u32, u32, String),
    Cover(u32, u32, crate::scene::RoofMaterial),
    Balcony(u32, u32),
}

fn materials(gm: &mut Session, pack: &TexturePack, wall: &str, floor: &str) -> Result<(), String> {
    let find = |kind, id: &str| {
        pack.catalog(kind)
            .into_iter()
            .find(|(_, _, m)| m.id == id)
            .map(|(theme, look, _)| (theme, look))
            .ok_or_else(|| format!("unknown material {id}"))
    };
    let (theme, look) = find(CellKind::Wall, wall)?;
    gm.wall_theme = Some(theme);
    gm.wall_look = look;
    let (theme, look) = find(CellKind::Floor, floor)?;
    gm.set_room_floor(theme, look);
    Ok(())
}

fn stroke(gm: &mut Session, a: Point, b: Point) -> Result<(), String> {
    gm.wall_event(WallEvent::Press(a), None);
    gm.wall_event(WallEvent::Release(b), None)
        .ok_or_else(|| format!("cannot build {a:?} to {b:?} {}", gm.wall_label()))?;
    Ok(())
}

// Use editor gestures to get the same curves, fitting, ownership and gameplay cells.
fn build(gm: &mut Session, pack: &TexturePack, op: Build) -> Result<(), String> {
    use crate::scene::{BalconyMark, GateSide, RoofEdit};
    match op {
        Build::Room(shape, a, b, wall, floor) => {
            gm.wall_control(WallControl::Mode(Mode::WallRoom));
            gm.set_wall_shape(match shape {
                Shape::Hall => WallShape::Rectangle,
                Shape::Tower => WallShape::Circle,
                Shape::Vault => WallShape::Ellipse,
                Shape::Polygon => WallShape::Polygon,
                Shape::Cave => WallShape::Cave,
            });
            materials(gm, pack, &wall, &floor)?;
            stroke(gm, a, b)?;
            gm.cancel_wall_gesture();
        }
        Build::Passage(path, width, wall, floor) => {
            gm.wall_control(WallControl::Mode(Mode::WallCorridor));
            gm.wall_control(WallControl::Width(width));
            materials(gm, pack, &wall, &floor)?;
            let (&first, rest) = path.split_first().ok_or("empty passage")?;
            gm.wall_event(WallEvent::Press(first), None);
            gm.wall_event(WallEvent::Release(first), None);
            for &next in rest {
                stroke(gm, next, next)?;
            }
            gm.cancel_wall_gesture();
        }
        Build::Open(kind, x, y) => {
            gm.apply(
                None,
                Command::SetMode(match kind {
                    Opening::Door => Mode::Door,
                    Opening::Gate => Mode::Gate,
                    Opening::Window => Mode::Window,
                    Opening::Secret => Mode::SecretDoor,
                }),
            );
            let plan = gm
                .opening_plan_with_pack(CellPos::new(x, y), Some(pack))
                .map_err(|why| format!("opening at {x},{y}: {why}"))?;
            gm.commit_opening_with_pack(&plan, None, Some(pack))
                .map_err(|e| format!("{e:?}"))?;
        }
        Build::Pave(x, y, u, v, id) => {
            let (theme, look, _) = pack
                .catalog(CellKind::Floor)
                .into_iter()
                .find(|(_, _, m)| m.id == id)
                .ok_or_else(|| format!("unknown paving {id}"))?;
            for row in y..=v {
                for col in x..=u {
                    gm.scene
                        .set_cell(
                            CellPos::new(col, row),
                            Cell {
                                kind: CellKind::Floor,
                                theme,
                                look,
                            },
                        )
                        .map_err(|e| format!("{e:?}"))?;
                }
            }
        }
        Build::Courtyard(x, y, u, v) => {
            let index = gm.scene.active_floor();
            for row in y..=v {
                for col in x..=u {
                    gm.scene
                        .edit_roof(index, CellPos::new(col, row), RoofEdit::RemoveCell);
                }
            }
        }
        Build::Cover(x, y, material) => {
            let index = gm.scene.active_floor();
            gm.scene
                .edit_roof(index, CellPos::new(x, y), RoofEdit::Finish(material));
        }
        Build::Balcony(x, y) => {
            gm.scene
                .set_balcony_mark(CellPos::new(x, y), BalconyMark::FloorOpening, true);
            gm.scene.set_balcony_mark(
                CellPos::new(x, y + 1),
                BalconyMark::IronRailing(GateSide::North),
                true,
            );
        }
    }
    Ok(())
}

fn paint(plan: &Plan, scene: &mut Scene, pack: &TexturePack) -> Result<(), String> {
    let grid = scene.grid();
    let mut swatches = std::collections::BTreeMap::new();
    for (symbol, id) in &plan.swatches {
        let cell = [CellKind::Floor, CellKind::Void, CellKind::Wall]
            .into_iter()
            .find_map(|kind| {
                pack.catalog(kind)
                    .into_iter()
                    .find(|(_, _, m)| &m.id == id)
                    .map(|(theme, look, _)| Cell { kind, theme, look })
            })
            .ok_or_else(|| format!("{}: unknown swatch {id}", plan.id))?;
        if !symbol.is_ascii() || swatches.insert(*symbol, cell).is_some() {
            return Err(format!("{}: invalid swatch symbol {symbol}", plan.id));
        }
    }
    for (y, row) in plan.rows.iter().enumerate() {
        if row.len() != grid.cols() as usize || !row.is_ascii() {
            return Err(format!("row {} does not match the map width", y + 1));
        }
        for (index, ch) in row.bytes().enumerate() {
            let x = u32::try_from(index).map_err(|e| e.to_string())?;
            let y = u32::try_from(y).map_err(|e| e.to_string())?;
            let pos = CellPos::new(x, y);
            let cell = *swatches
                .get(&char::from(ch))
                .ok_or_else(|| format!("invalid terrain symbol {ch}"))?;
            scene.set_cell(pos, cell).map_err(|e| format!("{e:?}"))?;
        }
    }
    Ok(())
}

fn build_scene(plan: Plan, pack: &TexturePack) -> Result<Scene, String> {
    let theme = pack
        .themes
        .iter()
        .position(|palette| palette.floor.first() == Some(&plan.floor))
        .and_then(|index| u16::try_from(index).ok())
        .map(ThemeId)
        .ok_or_else(|| format!("missing palette for {}", plan.floor))?;
    let width =
        u32::try_from(plan.rows.first().map_or(0, String::len)).map_err(|e| e.to_string())?;
    let height = u32::try_from(plan.rows.len()).map_err(|e| e.to_string())?;
    let grid = GridSize::new(width, height).map_err(|e| format!("{e:?}"))?;
    let name = crate::tr!(&plan.name, &plan.name_en);
    let mut scene = Scene::new(name, grid, theme);
    paint(&plan, &mut scene, pack)?;
    let tag = match &plan.collection {
        Some((ru, en)) => crate::tr!(ru.as_str(), en.as_str()),
        None => pack.themes[usize::from(theme.0)].display_name(),
    };
    scene.tags.push(tag.to_owned());
    let mut gm = Session::new(
        scene,
        Viewport::new(
            ScreenSize {
                width_px: 1920,
                height_px: 1080,
            },
            Calibration::default(),
        ),
    );
    gm.init_natural_materials(pack);
    // Authored plans place doors in their shared walls after drawing rooms.
    gm.wall_control(WallControl::Operation(
        crate::construction::RoomOperation::Build,
    ));
    for (i, level) in plan.levels.into_iter().enumerate() {
        let (ru, en) = &level.name;
        let name = crate::tr!(ru, en);
        if let Some((up, _, _)) = level.stair {
            gm.scene.insert_floor(name, up).ok_or("invalid floor")?;
        } else if i == 0 {
            gm.scene.rename_floor(name);
        } else {
            return Err("missing stair".into());
        }
        gm.scene.ambient = level.ambient;
        gm.scene.fog_mut().set_all(grid, level.revealed);
        for op in level.build {
            build(&mut gm, pack, op)?;
        }
        let scene = &mut gm.scene;
        for (id, x, y) in level.props {
            let prop = pack.prop(&id).ok_or_else(|| format!("unknown prop {id}"))?;
            scene
                .add_object(prop.place(CellPos::new(x, y), Rotation::R0))
                .map_err(|e| format!("{id} at {x}, {y}: {e:?}"))?;
        }
        for (x, y) in level.lights {
            scene
                .add_light(LightSource::torch(CellPos::new(x, y)))
                .map_err(|e| format!("{e:?}"))?;
        }
        for (x, y, bright_ft, dim_ft) in level.custom_lights {
            scene
                .add_light(LightSource {
                    pos: CellPos::new(x, y),
                    bright_ft,
                    dim_ft,
                })
                .map_err(|e| format!("{e:?}"))?;
        }
        for (kind, x, y) in level.effects {
            scene
                .add_effect(kind, CellPos::new(x, y))
                .map_err(|e| format!("{e:?}"))?;
        }
        for (ru, en, x0, y0, x1, y1) in level.areas {
            let cells = (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| CellPos::new(x, y)));
            scene
                .fog_mut()
                .add_area(grid, crate::tr!(&ru, &en), cells)
                .map_err(|e| e.to_string())?;
        }
        for (x, y, ru, en) in std::iter::once(level.note).chain(level.extra_notes) {
            scene
                .add_note(CellPos::new(x, y), crate::tr!(&ru, &en))
                .map_err(|e| format!("{e:?}"))?;
        }
        gm.select_floor(0);
        if let Some((up, x, y)) = level.stair {
            gm.apply(None, Command::LinkStair(CellPos::new(x, y), up));
            if gm.scene.stairs().len() != i {
                return Err(format!("invalid stair at {x},{y}"));
            }
        }
    }
    if gm.scene.grid() != grid {
        return Err("construction outside plan".into());
    }
    gm.scene.validate().map_err(|e| format!("{e:?}"))?;
    Ok(gm.scene)
}

/// Build the same keep for geometry checks and the starting collection.
///
/// # Errors
/// The plan or a required asset is invalid.
pub fn watchwell(pack: &TexturePack) -> Result<Scene, String> {
    let plans: Vec<Plan> = ron::from_str(WATCHWELL).map_err(|e| e.to_string())?;
    let plan = plans.into_iter().next().ok_or("missing watchwell plan")?;
    build_scene(plan, pack)
}

/// Builds independent, editable copies of the authored maps.
///
/// # Errors
/// The asset set is incomplete or a plan cannot be built.
pub fn starter_scenes(pack: &TexturePack) -> Result<Vec<Scene>, String> {
    let mut scenes = Vec::new();
    for text in MAPS {
        let plans: Vec<Plan> = ron::from_str(text).map_err(|e| e.to_string())?;
        for plan in plans {
            let name = plan.name_en.clone();
            scenes.push(build_scene(plan, pack).map_err(|e| format!("{name}: {e}"))?);
        }
    }
    scenes.sort_by_key(|scene| scene.theme.0);
    Ok(scenes)
}

/// Installs this edition of the starter library once, preserving personal scenes.
///
/// # Errors
/// An incomplete pack, malformed map or failure to publish a scene.
pub fn seed_library(dir: &Path, pack: &TexturePack) -> Result<bool, String> {
    let mut installed = false;
    let mut ids = std::collections::HashSet::new();
    for text in MAPS {
        let plans: Vec<Plan> = ron::from_str(text).map_err(|e| e.to_string())?;
        for plan in plans {
            let id = plan.id.clone();
            if id.is_empty()
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
                || !ids.insert(id.clone())
            {
                return Err(format!("invalid or duplicate starter ID: {id}"));
            }
            if !dir
                .join(".starter-scenes")
                .join(&id)
                .try_exists()
                .map_err(|e| e.to_string())?
            {
                let scene = build_scene(plan, pack).map_err(|e| format!("{id}: {e}"))?;
                installed |= install_scene(dir, &id, &scene)?;
            }
        }
    }
    Ok(installed)
}

fn install_scene(dir: &Path, id: &str, scene: &Scene) -> Result<bool, String> {
    let history = dir.join(".starter-scenes");
    fs::create_dir_all(&history).map_err(|e| e.to_string())?;
    let receipt = history.join(id);
    if receipt.try_exists().map_err(|e| e.to_string())? {
        return Ok(false);
    }
    let text = crate::files::scene_to_ron(scene).map_err(|e| format!("{e:?}"))?;
    publish_scene(dir, &scene.name, text.as_bytes()).map_err(|e| e.to_string())?;
    fs::write(receipt, []).map_err(|e| e.to_string())?;
    Ok(true)
}
/// A partial install can resume. Concurrent installers and personal files are safe.
fn publish_scene(dir: &Path, name: &str, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::{ErrorKind, Write};
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    let mut taken = Vec::new();
    loop {
        let file = crate::registry::file_name_for(name, &taken);
        let path = scene_path(dir, &file);
        match temp.persist_noclobber(&path) {
            Ok(_) => return Ok(()),
            Err(error) if error.error.kind() == ErrorKind::AlreadyExists => {
                if fs::metadata(&path)?.len() == bytes.len() as u64 && fs::read(path)? == bytes {
                    return Ok(());
                }
                taken.push(file);
                temp = error.file;
            }
            Err(error) => return Err(error.error),
        }
    }
}

#[cfg(test)]
mod upgrade_tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn updates_preserve_edits_trash_and_foreign_files_and_only_add_new_ids() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let first = crate::demo::demo_tavern();
        let original = crate::files::scene_to_ron(&first).unwrap();
        let file = crate::registry::file_name_for(&first.name, &[]);
        let path = scene_path(dir, &file);
        assert!(install_scene(dir, "original", &first).unwrap());
        let mut edited = first.clone();
        edited.name = "Personal annotation".into();
        crate::store::save_scene(dir, &file, &edited).unwrap();
        let edited_bytes = fs::read(&path).unwrap();
        let mut removed = first.clone();
        removed.name = "Move to trash".into();
        assert!(install_scene(dir, "removed", &removed).unwrap());
        crate::store::trash_scene(dir, &removed.name).unwrap();
        let trashed = scene_path(&dir.join(crate::store::TRASH), &removed.name);
        let trash_bytes = fs::read(&trashed).unwrap();
        fs::write(dir.join("unknown.ron"), b"from a newer program").unwrap();

        assert!(!install_scene(dir, "original", &first).unwrap());
        assert!(!install_scene(dir, "removed", &removed).unwrap());
        assert!(install_scene(dir, "addition", &first).unwrap());
        assert!(!install_scene(dir, "addition", &first).unwrap());
        assert_eq!(fs::read(&path).unwrap(), edited_bytes);
        assert_eq!(fs::read(&trashed).unwrap(), trash_bytes);
        assert!(!scene_path(dir, &removed.name).exists());
        assert_eq!(
            fs::read(dir.join("unknown.ron")).unwrap(),
            b"from a newer program"
        );
        assert_eq!(
            fs::read_to_string(scene_path(dir, &format!("{file} (2)"))).unwrap(),
            original
        );
    }
}
