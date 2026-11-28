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
use table_core::outline::{OUTLINE_PX, outline};
use table_core::pack::{EFFECT_ART, TexturePack, pack_from_ron};
use table_core::particles::Look;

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
    /// Prop pictures by prop id. A prop whose picture fails to load is simply not drawn.
    pub props: HashMap<String, Tile>,
    /// Dark outlines of prop pictures by prop id, `OUTLINE_PX` larger on every side.
    pub outlines: HashMap<String, Tile>,
    /// Pictures under the fires, cut from the maps; a missing one is drawn by the program.
    pub effects: HashMap<Look, Tile>,
}

/// The pack folder: next to the program, or in a parent folder (running from `target/release`
/// in a checkout finds the repository's `assets`).
fn find_pack() -> Option<PathBuf> {
    let mut starts = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        starts.push(dir.to_path_buf());
    }
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    starts
        .iter()
        .flat_map(|start| start.ancestors().take(5))
        .map(|dir| dir.join(PACK))
        .find(|dir| dir.join("pack.ron").is_file())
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
    let mut tiles = HashMap::new();
    for material in &pack.materials {
        match load_tile(&dir, &pack, &material.file) {
            Ok(image) => {
                let (width, height) = (image.width(), image.height());
                tiles.insert(
                    material.id.clone(),
                    Tile {
                        image: images.add(image),
                        width,
                        height,
                    },
                );
            }
            Err(e) => {
                warn!("texture pack is broken, drawing plain colours: {e}");
                return;
            }
        }
    }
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
        props,
        outlines,
        effects,
    });
}
