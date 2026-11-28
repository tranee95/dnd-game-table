//! Loads the texture pack from `assets/packs` into GPU images.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use bevy::asset::RenderAssetUsages;
use bevy::image::{
    CompressedImageFormats, ImageAddressMode, ImageSampler, ImageSamplerDescriptor, ImageType,
};
use bevy::prelude::*;
use table_core::pack::{TexturePack, pack_from_ron};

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
    for prop in &pack.props {
        match decode(
            &dir.join("objects").join(&prop.file),
            ImageSampler::linear(),
        ) {
            Ok(image) => {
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
    });
}
