//! Loads the texture pack from `assets/packs` into GPU images.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use bevy::asset::RenderAssetUsages;
use bevy::image::{
    CompressedImageFormats, ImageAddressMode, ImageSampler, ImageSamplerDescriptor, ImageType,
};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use table_core::demo::starter::{PACKS, append_pack};
use table_core::grid::CellPos;
use table_core::outline::{OUTLINE_PX, outline};
use table_core::pack::{EFFECT_ART, TexturePack, pack_from_ron, tile_offset};
use table_core::particles::Look;
use table_core::preview::{Picture, shrink};
use table_core::render::Rgba;

pub(crate) const EDGE_PIXELS: u32 = 32;

const PACK: &str = "assets/packs/dndavid";

/// A loaded tile: the GPU image and its size in pixels.
#[derive(Debug, Clone)]
pub struct Tile {
    pub image: Handle<Image>,
    pub width: u32,
    pub height: u32,
}

#[derive(Resource, Debug)]
pub struct Pack {
    pub def: TexturePack,
    pub scene_themes: Vec<table_core::pack::generation::SceneTheme>,
    pub tiles: HashMap<String, Tile>,
    /// RGB columns sampled by edge overlays; retain every row for rotated walls.
    pub terrain_pixels: HashMap<String, Vec<u8>>,
    /// Prop pictures by prop id. A prop whose picture fails to load is simply not drawn.
    pub props: HashMap<String, Tile>,
    /// Small CPU copies for the GM's fogged player preview.
    pub prop_previews: HashMap<String, Picture>,
    /// Dark outlines of prop pictures by prop id, `OUTLINE_PX` larger on every side.
    pub outlines: HashMap<String, Tile>,
    /// Pictures under the fires, cut from the maps; a missing one is drawn by the program.
    pub effects: HashMap<Look, Tile>,
    /// Each material's texture cut into cells and shrunk, for the scene previews.
    pub minis: HashMap<String, Minis>,
}

/// A texture's cells shrunk to [`table_core::preview::MINI`] pixels, row by row.
#[derive(Debug, Clone, Default)]
pub struct Minis {
    pub width: u32,
    pub height: u32,
    pub cells: Vec<Vec<Rgba>>,
}

impl Minis {
    fn of(pixels: &[u8], width: u32, height: u32, cell_px: u32) -> Self {
        let side = cell_px.max(1);
        let mut cells = Vec::new();
        for y in (0..height).step_by(side as usize) {
            for x in (0..width).step_by(side as usize) {
                cells.push(shrink(pixels, width, height, x, y, side));
            }
        }
        Self {
            width,
            height,
            cells,
        }
    }

    /// The shrunk square a cell at `pos` shows, like the table does.
    pub fn at(&self, pos: CellPos, cell_px: u32) -> Option<&[Rgba]> {
        let (x, y) = tile_offset(pos, cell_px, self.width, self.height);
        let side = cell_px.max(1);
        let cols = self.width.div_ceil(side);
        self.cells
            .get((y / side * cols + x / side) as usize)
            .map(Vec::as_slice)
    }
}

/// The pack folder: next to the program, or in a parent folder (running from `target/release`
/// in a checkout finds the repository's `assets`).
fn find_pack() -> Option<PathBuf> {
    find_dir(PACK, "pack.ron")
}

/// The folder `rel` holding the file `marker`: next to the program, or in a parent folder.
pub fn find_dir(rel: &str, marker: &str) -> Option<PathBuf> {
    let mut starts = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let packaged = dir
            .join("resources")
            .join(env!("DND_RELEASE_TAG"))
            .join(rel);
        if packaged.join(marker).is_file() {
            return Some(packaged);
        }
        starts.push(dir.to_path_buf());
    }
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    starts
        .iter()
        .flat_map(|start| start.ancestors().take(5))
        .map(|dir| dir.join(rel))
        .find(|dir| dir.join(marker).is_file())
}

fn decode(path: &Path, sampler: ImageSampler) -> Result<Image, String> {
    let name = path.display();
    let bytes = fs::read(path).map_err(|e| format!("{name}: {e}"))?;
    Image::from_buffer(
        &bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        sampler,
        RenderAssetUsages::RENDER_WORLD,
    )
    .map_err(|e| format!("{name}: {e}"))
}

fn load_tile(dir: &Path, pack: &TexturePack, file: &str) -> Result<Image, String> {
    let sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    let image = decode(&dir.join("textures").join(file), sampler)?;
    pack.check_tile(file, image.width(), image.height())
        .map_err(|e| format!("{e:?}"))?;
    Ok(image)
}

/// The dark outline of a decoded prop picture.
fn prop_outline(image: &Image) -> Option<Image> {
    let pixels = image.data.as_ref()?;
    let picture = outline(pixels, image.width(), image.height(), OUTLINE_PX)?;
    let mut out = Image::new(
        Extent3d {
            width: picture.width,
            height: picture.height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        picture.pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    out.sampler = ImageSampler::linear();
    Some(out)
}

type Tiles = (
    HashMap<String, Tile>,
    HashMap<String, Minis>,
    HashMap<String, Vec<u8>>,
);

/// Both orientations sample the same source columns. Rotated walls may use
/// different rows, so retain the full height of each source tile.
pub(crate) fn edge_pixels(rgba: &[u8], cell_px: u32) -> Vec<u8> {
    let side = EDGE_PIXELS.min(cell_px);
    let pitch = cell_px as usize * 4;
    let mut rgb = Vec::with_capacity(rgba.len() / pitch * side as usize * 3);
    for cell_row in rgba.chunks_exact(pitch) {
        for x in 0..side {
            let offset = (x * cell_px / side) as usize * 4;
            rgb.extend_from_slice(&cell_row[offset..offset + 3]);
        }
    }
    rgb
}

/// Every material's tile; one that fails breaks the pack.
fn load_tiles(
    dir: &Path,
    pack: &TexturePack,
    images: &mut Assets<Image>,
    errors: &mut Vec<String>,
) -> Tiles {
    let mut tiles = HashMap::new();
    let mut minis = HashMap::new();
    let mut terrain_pixels = HashMap::new();
    for material in &pack.materials {
        let mut image = match load_tile(dir, pack, &material.file) {
            Ok(image) => image,
            Err(error) => {
                errors.push(error);
                continue;
            }
        };
        // Keep terrain samples for clipping the edges of natural coverings.
        use table_core::scene::RoofMaterial::{Earth, Grass, Rock};
        if [Rock, Earth, Grass]
            .iter()
            .any(|m| m.terrain() == Some(material.id.as_str()))
        {
            image.asset_usage = RenderAssetUsages::default();
        }
        let (width, height) = (image.width(), image.height());
        if let Some(data) = image.data.as_ref() {
            let side = pack.cell_px;
            minis.insert(material.id.clone(), Minis::of(data, width, height, side));
            terrain_pixels.insert(material.id.clone(), edge_pixels(data, side));
        }
        tiles.insert(
            material.id.clone(),
            Tile {
                image: images.add(image),
                width,
                height,
            },
        );
    }
    (tiles, minis, terrain_pixels)
}

fn read_pack(dir: &Path) -> Result<TexturePack, String> {
    fs::read_to_string(dir.join("pack.ron"))
        .map_err(|e| e.to_string())
        .and_then(|text| pack_from_ron(&text).map_err(|e| format!("{e:?}")))
}

type Props = (
    HashMap<String, Tile>,
    HashMap<String, Tile>,
    HashMap<String, Picture>,
);

fn load_props(
    dir: &Path,
    pack: &TexturePack,
    images: &mut Assets<Image>,
    errors: &mut Vec<String>,
) -> Props {
    let mut props = HashMap::new();
    let mut outlines = HashMap::new();
    let mut previews = HashMap::new();
    for prop in &pack.props {
        match decode(
            &dir.join("objects").join(&prop.file),
            ImageSampler::linear(),
        ) {
            Ok(image) => {
                if let Some(shadow) = prop_outline(&image) {
                    let (width, height) = (shadow.width(), shadow.height());
                    outlines.insert(
                        prop.id.clone(),
                        Tile {
                            image: images.add(shadow),
                            width,
                            height,
                        },
                    );
                }
                let (width, height) = (image.width(), image.height());
                if let Some(rgba) = image.data.clone()
                    && let Some(source) = image::RgbaImage::from_raw(width, height, rgba)
                {
                    let preview = image::DynamicImage::ImageRgba8(source)
                        .thumbnail(96, 96)
                        .into_rgba8();
                    previews.insert(
                        prop.id.clone(),
                        Picture {
                            width: preview.width(),
                            height: preview.height(),
                            pixels: preview.into_raw(),
                        },
                    );
                }
                props.insert(
                    prop.id.clone(),
                    Tile {
                        image: images.add(image),
                        width,
                        height,
                    },
                );
            }
            Err(e) => errors.push(e),
        }
    }
    (props, outlines, previews)
}

// Keep palette slots stable even if a shipped manifest is missing on disk.
macro_rules! manifest {
    ($pack:literal) => {
        include_str!(concat!("../../../assets/packs/", $pack, "/pack.ron"))
    };
}
const MANIFESTS: [&str; 9] = [
    manifest!("dndavid"),
    manifest!("starter-city"),
    manifest!("starter-frost"),
    manifest!("starter-caves"),
    manifest!("starter-coast"),
    manifest!("starter-forest"),
    manifest!("starter-desert"),
    manifest!("starter-marsh"),
    manifest!("starter-volcanic"),
];

fn add_railing_samples(pack: &mut Pack, images: &mut Assets<Image>) {
    // Edge materials are procedural and shared by every generation theme.
    for (id, edge) in [
        ("rail-wood", table_core::scene::BalconyEdge::Railing),
        ("rail-iron", table_core::scene::BalconyEdge::IronRailing),
        ("rail-stone", table_core::scene::BalconyEdge::StoneRailing),
    ] {
        let side = pack.def.cell_px;
        let mut mark = table_core::scene::BalconyCell::default();
        mark.edges[0] = Some(edge);
        let strokes = table_core::render::balcony_strokes(mark, false, false);
        let mut data = Vec::new();
        #[allow(clippy::cast_precision_loss)]
        for y in 0..side {
            for x in 0..side {
                let u = (x as f32 + 0.5) / side as f32 - 0.5;
                let v = ((y as f32 + 0.5) / side as f32 - 0.5) * 0.35 - 0.45;
                let rgba = strokes
                    .iter()
                    .rev()
                    .find(|s| {
                        (u - s.center[0]).abs() <= s.size[0] * 0.5
                            && (v - s.center[1]).abs() <= s.size[1] * 0.5
                    })
                    .map_or([0; 4], |s| s.color);
                data.extend_from_slice(&rgba);
            }
        }
        let image = Image::new(
            Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        pack.tiles.insert(
            id.to_owned(),
            Tile {
                width: side,
                height: side,
                image: images.add(image),
            },
        );
    }
}

fn load_catalog(base: &Path, images: &mut Assets<Image>) -> (Option<Pack>, Vec<String>) {
    let mut errors = Vec::new();
    let mut result: Option<Pack> = None;
    let mut manifests = Vec::new();
    for (folder, builtin) in std::iter::once("dndavid").chain(PACKS).zip(MANIFESTS) {
        let dir = base.with_file_name(folder);
        let disk = read_pack(&dir);
        let available = disk.is_ok();
        let def = match disk {
            Ok(def) => def,
            Err(e) => {
                errors.push(format!("{}: {e}", dir.join("pack.ron").display()));
                let Ok(def) = pack_from_ron(builtin) else {
                    return (None, errors);
                };
                def
            }
        };
        let (tiles, minis, terrain_pixels) = if available {
            load_tiles(&dir, &def, images, &mut errors)
        } else {
            Tiles::default()
        };
        let (props, outlines, prop_previews) = if available {
            load_props(&dir, &def, images, &mut errors)
        } else {
            Default::default()
        };
        manifests.push((dir.clone(), def.clone()));
        if let Some(pack) = &mut result {
            if let Err(e) = append_pack(&mut pack.def, def) {
                errors.push(format!("{}: {e}", dir.join("pack.ron").display()));
                return (None, errors);
            }
            pack.tiles.extend(tiles);
            pack.minis.extend(minis);
            pack.terrain_pixels.extend(terrain_pixels);
            pack.props.extend(props);
            pack.outlines.extend(outlines);
            pack.prop_previews.extend(prop_previews);
        } else {
            let mut effects = HashMap::new();
            for (look, file) in EFFECT_ART {
                match decode(&dir.join("effects").join(file), ImageSampler::linear()) {
                    Ok(image) => {
                        effects.insert(
                            look,
                            Tile {
                                width: image.width(),
                                height: image.height(),
                                image: images.add(image),
                            },
                        );
                    }
                    Err(e) => errors.push(e),
                }
            }
            result = Some(Pack {
                def,
                scene_themes: Vec::new(),
                tiles,
                terrain_pixels,
                props,
                prop_previews,
                outlines,
                effects,
                minis,
            });
        }
    }
    if let Some(pack) = &mut result {
        add_railing_samples(pack, images);
        for (dir, def) in manifests {
            let path = dir.join("scene_themes.ron");
            let checked = fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|text| {
                    table_core::pack::generation::scene_themes_from_catalog(&text, &def, &pack.def)
                        .map_err(|e| format!("{e:?}"))
                });
            match checked {
                Ok(themes) => pack.scene_themes.extend(themes),
                Err(e) => errors.push(format!("{}: {e}", path.display())),
            }
        }
    }
    (result, errors)
}

/// Decode runtime assets once and publish the catalog only after every pack was visited.
pub fn load_pack(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let base = find_pack().unwrap_or_else(|| PathBuf::from(PACK));
    let (pack, errors) = load_catalog(&base, &mut images);
    for issue in &errors {
        error!("{issue}");
    }
    if let Some(pack) = pack {
        info!(
            materials = pack.tiles.len(),
            props = pack.props.len(),
            "Loaded texture catalogs"
        );
        commands.insert_resource(pack);
    }
    commands.insert_resource(CatalogDiagnostics(errors));
}

#[derive(Resource)]
pub struct CatalogDiagnostics(pub Vec<String>);
#[cfg(test)]
mod tests {
    use super::*;
    use table_core::demo::starter::starter_scenes;

    #[test]
    #[allow(clippy::unwrap_used)]
    fn incomplete_install_reports_files_across_packs_before_editor_start() {
        let install = tempfile::tempdir().unwrap();
        let base = install.path().join("dndavid");
        fs::create_dir(&base).unwrap();
        fs::copy(find_pack().unwrap().join("pack.ron"), base.join("pack.ron")).unwrap();
        let errors = load_catalog(&base, &mut Assets::default()).1.join("\n");
        for missing in [
            "textures",
            "objects",
            "effects",
            "starter-city",
            "starter-volcanic",
        ] {
            assert!(errors.contains(missing), "{missing}");
        }
    }

    #[test]
    fn terrain_transitions_store_only_sampled_rgb_columns() {
        let mut app = App::new();
        app.init_resource::<Assets<Image>>()
            .add_systems(Startup, load_pack);
        app.update();
        let pack = app.world().resource::<Pack>();
        let cell = pack.def.cell_px as usize;
        for (id, bytes) in &pack.terrain_pixels {
            let tile = &pack.tiles[id];
            assert_eq!(
                bytes.len(),
                tile.width as usize / cell * cell.min(32) * tile.height as usize * 3,
                "{id}"
            );
        }
    }

    #[test]
    fn startup_decodes_the_shipped_catalogs_for_all_starter_scenes() {
        let mut app = App::new();
        app.init_resource::<Assets<Image>>()
            .add_systems(Startup, load_pack);
        app.update();
        let pack = app.world().resource::<Pack>();
        assert_eq!(pack.tiles.len(), pack.def.materials.len() + 3);
        assert_eq!(pack.props.len(), pack.def.props.len());
        assert_eq!(starter_scenes(&pack.def).unwrap().len(), 40);
    }
}
