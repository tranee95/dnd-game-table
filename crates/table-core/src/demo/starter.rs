//! Authored scenes for the first run of the default library.

use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::effects::EffectKind;
use crate::grid::{CellPos, GridSize};
use crate::light::{LightLevel, LightSource};
use crate::pack::TexturePack;
use crate::scene::{Cell, CellKind, Rotation, Scene, ThemeId};
use crate::store::scene_path;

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

const MAPS: [&str; 9] = [
    include_str!("starter_maps.ron"),
    include_str!("biomes/city.ron"),
    include_str!("biomes/frost.ron"),
    include_str!("biomes/caves.ron"),
    include_str!("biomes/coast.ron"),
    include_str!("biomes/forest.ron"),
    include_str!("biomes/desert.ron"),
    include_str!("biomes/marsh.ron"),
    include_str!("biomes/volcanic.ron"),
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
    ambient: LightLevel,
    rows: Vec<String>,
    #[serde(default)]
    swatches: Vec<(char, String)>,
    props: Vec<(String, u32, u32)>,
    #[serde(default)]
    details: Vec<(String, u32, u32)>,
    lights: Vec<(u32, u32)>,
    effects: Vec<(EffectKind, u32, u32)>,
    areas: Vec<(String, String, u32, u32, u32, u32)>,
    note: (u32, u32, String, String),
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
            if let Some(&cell) = swatches.get(&char::from(ch)) {
                scene.set_cell(pos, cell).map_err(|e| format!("{e:?}"))?;
                continue;
            }
            let (kind, look) = match ch {
                b'.' => (CellKind::Void, 0),
                b'~' => (CellKind::Void, 1),
                b',' => (CellKind::Void, 2),
                b'#' => (CellKind::Wall, 0),
                b'f' => (CellKind::Floor, 0),
                b'o' => (CellKind::Floor, 1),
                b'+' => (
                    CellKind::Door {
                        open: false,
                        secret: false,
                    },
                    0,
                ),
                _ => return Err(format!("unknown map symbol {}", char::from(ch))),
            };
            scene
                .set_cell(
                    pos,
                    Cell {
                        kind,
                        theme: scene.theme,
                        look,
                    },
                )
                .map_err(|e| format!("{e:?}"))?;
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
    scene.ambient = plan.ambient;
    paint(&plan, &mut scene, pack)?;
    for (id, x, y) in plan.props {
        let prop = pack.prop(&id).ok_or_else(|| format!("unknown prop {id}"))?;
        scene
            .add_object(prop.place(CellPos::new(x, y), Rotation::R0))
            .map_err(|e| format!("{id} at {x}, {y}: {e:?}"))?;
    }
    for (x, y) in plan.lights {
        scene
            .add_light(LightSource::torch(CellPos::new(x, y)))
            .map_err(|e| format!("{e:?}"))?;
    }
    for (kind, x, y) in plan.effects {
        scene
            .add_effect(kind, CellPos::new(x, y))
            .map_err(|e| format!("{e:?}"))?;
    }
    for (ru, en, x0, y0, x1, y1) in plan.areas {
        let cells = (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| CellPos::new(x, y)));
        scene
            .fog_mut()
            .add_area(grid, crate::tr!(&ru, &en), cells)
            .map_err(|e| e.to_string())?;
    }
    let (x, y, ru, en) = plan.note;
    scene
        .add_note(CellPos::new(x, y), crate::tr!(&ru, &en))
        .map_err(|e| format!("{e:?}"))?;
    // New dressing follows every original entity in the scene's shared ID sequence.
    for (id, x, y) in plan.details {
        let prop = pack.prop(&id).ok_or_else(|| format!("unknown prop {id}"))?;
        scene
            .add_object(prop.place(CellPos::new(x, y), Rotation::R0))
            .map_err(|e| format!("{id} at {x}, {y}: {e:?}"))?;
    }
    scene.validate().map_err(|e| format!("{e:?}"))?;
    Ok(scene)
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
                installed |= install_scene(dir, &id, &build_scene(plan, pack)?)?;
            }
        }
    }
    Ok(installed)
}

/// Installs native scene files supplied with the client once per permanent catalog ID.
///
/// # Errors
/// Returns the template path and error if a scene cannot be read or installed.
pub fn install_atlas(dir: &Path, templates: &Path) -> Result<bool, String> {
    let mut installed = false;
    let catalog = templates.join("catalog.ron");
    let source = fs::read_to_string(&catalog).map_err(|e| format!("{}: {e}", catalog.display()))?;
    let entries: Vec<(String, String)> =
        ron::from_str(&source).map_err(|e| format!("{}: {e}", catalog.display()))?;
    let mut ids = std::collections::HashSet::new();
    for (key, filename) in entries {
        if key.is_empty()
            || !key
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
            || !ids.insert(key.clone())
        {
            return Err(format!("invalid or duplicate atlas ID: {key}"));
        }
        let asset = Path::new(&filename);
        if asset.file_name() != Some(asset.as_os_str())
            || asset.extension().is_none_or(|ext| ext != "ron")
        {
            return Err(format!("invalid atlas filename: {filename}"));
        }
        let path = templates.join(asset);
        let id = format!("atlas-{key}");
        if dir
            .join(".starter-scenes")
            .join(&id)
            .try_exists()
            .map_err(|e| e.to_string())?
        {
            continue;
        }
        let source = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let scene = crate::files::scene_from_ron(&source)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        installed |= install_scene(dir, &id, &scene)?;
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
