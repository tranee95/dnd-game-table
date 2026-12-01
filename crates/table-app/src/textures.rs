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
use table_core::grid::CellPos;
use table_core::outline::{OUTLINE_PX, outline};
use table_core::pack::{EFFECT_ART, TexturePack, pack_from_ron, tile_offset};
use table_core::particles::Look;
use table_core::preview::shrink;
use table_core::render::Rgba;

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
    pub tiles: HashMap<String, Tile>,
    /// Full-size RGBA tiles used by the shared terrain transitions.
    pub terrain_pixels: HashMap<String, Vec<u8>>,
    /// Prop pictures by prop id. A prop whose picture fails to load is simply not drawn.
    pub props: HashMap<String, Tile>,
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

/// Every material's tile; one that fails breaks the pack.
fn load_tiles(dir: &Path, pack: &TexturePack, images: &mut Assets<Image>) -> Result<Tiles, String> {
    let mut tiles = HashMap::new();
    let mut minis = HashMap::new();
    let mut terrain_pixels = HashMap::new();
    for material in &pack.materials {
        let image = load_tile(dir, pack, &material.file)?;
        let (width, height) = (image.width(), image.height());
        if let Some(data) = image.data.as_ref() {
            let side = pack.cell_px;
            minis.insert(material.id.clone(), Minis::of(data, width, height, side));
            terrain_pixels.insert(material.id.clone(), data.clone());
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
    Ok((tiles, minis, terrain_pixels))
}

/// Reads the pack once at start. Without it the table falls back to plain colours.
pub fn load_pack(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let Some(dir) = find_pack() else {
        warn!("texture pack {PACK} not found, drawing plain colours");
        return;
    };
    let pack = match fs::read_to_string(dir.join("pack.ron"))
        .map_err(|e| e.to_string())
        .and_then(|text| pack_from_ron(&text).map_err(|e| format!("{e:?}")))
    {
        Ok(pack) => pack,
        Err(e) => {
            warn!("texture pack is broken, drawing plain colours: {e}");
            return;
        }
    };
    let (tiles, minis, terrain_pixels) = match load_tiles(&dir, &pack, &mut images) {
        Ok(loaded) => loaded,
        Err(e) => {
            warn!("texture pack is broken, drawing plain colours: {e}");
            return;
        }
    };
    let mut props = HashMap::new();
    let mut outlines = HashMap::new();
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
                props.insert(
                    prop.id.clone(),
                    Tile {
                        image: images.add(image),
                        width,
                        height,
                    },
                );
            }
            Err(e) => warn!("prop picture skipped: {e}"),
        }
    }
    let mut effects = HashMap::new();
    for (look, file) in EFFECT_ART {
        match decode(&dir.join("effects").join(file), ImageSampler::linear()) {
            Ok(image) => {
                let (width, height) = (image.width(), image.height());
                effects.insert(
                    look,
                    Tile {
                        image: images.add(image),
                        width,
                        height,
                    },
                );
            }
            Err(e) => warn!("effect picture skipped, drawing it instead: {e}"),
        }
    }
    info!(
        "texture pack {} loaded from {}: {} tiles, {} props",
        pack.name,
        dir.display(),
        tiles.len(),
        props.len()
    );
    commands.insert_resource(Pack {
        def: pack,
        tiles,
        terrain_pixels,
        props,
        outlines,
        effects,
        minis,
    });
}
