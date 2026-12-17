//! Roof slopes, ridge caps and clipped eaves shared by both map windows.
use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use table_core::pack::tile_offset;
use table_core::render::{FloorProfile, NaturalPatch, RoofTile};
use table_core::scene::RoofMaterial;

use crate::textures::Pack;

const SIDE: i32 = 64;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Sample {
    Built(RoofMaterial, [u8; 4]),
    Terrain(AssetId<Image>, u32, u32),
}

#[derive(Default)]
pub(super) struct Tiles {
    solid: HashMap<Sample, Handle<Image>>,
    natural: HashMap<(Sample, NaturalPatch), Handle<Image>>,
    edges: HashMap<(Sample, FloorProfile), Handle<Image>>,
}

/// Fill the transparent part of a cut wall with the neighbouring outdoor
/// material, sampled at the original map coordinates.
#[allow(clippy::cast_precision_loss)]
pub(super) fn ground(tile: RoofTile, pack: &Pack, cell: f32, tint: Color) -> Option<Sprite> {
    let material = pack.def.material_for(tile.ground?);
    let texture = pack.tiles.get(&material.id)?;
    let side = pack.def.cell_px;
    let (x, y) = tile_offset(tile.source, side, texture.width, texture.height);
    Some(Sprite {
        image: texture.image.clone(),
        rect: Some(Rect::new(
            x as f32,
            y as f32,
            (x + side) as f32,
            (y + side) as f32,
        )),
        color: tint,
        custom_size: Some(Vec2::splat(cell)),
        ..default()
    })
}

impl Tiles {
    pub(super) fn sprite(
        &mut self,
        images: &mut Assets<Image>,
        pack: &Pack,
        material: RoofMaterial,
        tile: RoofTile,
        patch: Option<NaturalPatch>,
        cell: f32,
    ) -> Sprite {
        let sample = material.terrain().and_then(|id| pack.tiles.get(id)).map_or(
            Sample::Built(material, tile.slopes),
            |texture| {
                let (x, y) = tile_offset(
                    patch
                        .as_ref()
                        .map_or_else(|| tile.terrain_sample(), NaturalPatch::position),
                    pack.def.cell_px,
                    texture.width,
                    texture.height,
                );
                Sample::Terrain(texture.image.id(), x, y)
            },
        );
        let base = self
            .solid
            .entry(sample)
            .or_insert_with(|| {
                let terrain = match sample {
                    Sample::Terrain(id, x, y) => images
                        .get(id)
                        .and_then(|img| terrain_image(img, x, y, pack.def.cell_px)),
                    Sample::Built(..) => None,
                };
                images.add(terrain.unwrap_or_else(|| tile_image(material, tile.slopes)))
            })
            .clone();
        let image = if let Some(patch) = patch {
            if self.natural.len() >= 2048 {
                self.natural.clear();
            }
            self.natural
                .entry((sample, patch))
                .or_insert_with_key(|(_, patch)| {
                    let Some(mut image) = images.get(&base).cloned() else {
                        return base;
                    };
                    if let Some(data) = image.data.as_mut() {
                        patch.paint(data, SIDE as usize);
                    }
                    images.add(image)
                })
                .clone()
        } else if tile.profile == FloorProfile::Full {
            base
        } else {
            // Moving or resizing a tower creates new paths. Don't retain all
            // historical masks after the corresponding sprites are retired.
            if self.edges.len() >= 1024 {
                self.edges.clear();
            }
            self.edges
                .entry((sample, tile.profile))
                .or_insert_with(|| {
                    let Some(mut image) = images.get(&base).cloned() else {
                        return base;
                    };
                    if let Some(data) = image.data.as_mut() {
                        for (i, pixel) in data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                            pixel[3] = tile.profile.coverage(
                                i % SIDE as usize,
                                i / SIDE as usize,
                                SIDE as usize,
                            );
                        }
                    }
                    images.add(image)
                })
                .clone()
        };
        Sprite {
            image,
            custom_size: Some(Vec2::splat(cell)),
            ..default()
        }
    }
}

fn terrain_image(image: &Image, x: u32, y: u32, side: u32) -> Option<Image> {
    let data = image.data.as_ref()?;
    let mut pixels = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for row in 0..SIDE as u32 {
        let py = y + row * side / SIDE as u32;
        for col in 0..SIDE as u32 {
            let px = x + col * side / SIDE as u32;
            let start = (py * image.width() + px) as usize * 4;
            pixels.extend_from_slice(data.get(start..start + 4)?);
        }
    }
    Some(texture(pixels))
}

fn tile_image(material: RoofMaterial, slopes: [u8; 4]) -> Image {
    let mut pixels = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let local = [y, SIDE - 1 - x, SIDE - 1 - y, x];
            let mut edges = [0, 1, 2, 3].map(|i| (i32::from(slopes[i]) * SIDE + local[i], i));
            edges.sort_unstable();
            let (nearest, face) = edges[0];
            let (across, down) = match face {
                0 => (x, SIDE - 1 - y),
                1 => (y, x),
                2 => (x, y),
                _ => (y, SIDE - 1 - x),
            };
            let row = down / 16;
            let u = (across + (row % 2) * 4) % 8;
            let v = down % 16;
            let curve = [0, 24, 44, 54, 42, 24, 6, -16][usize::try_from(u).unwrap_or_default()];
            let lip = match v {
                0 => -38,
                1 => -18,
                14 => 12,
                15 => 4,
                _ => 0,
            };
            let tile = ((across + (row % 2) * 4) / 8) % 8;
            let grain = (tile * 19 + row * 13 + (x ^ y) % 3) % 15;
            let distance = edges[1].0 - nearest;
            let tone = if distance < 7 {
                let seam = if (across + down) % 12 < 2 { 25 } else { 0 };
                55 - distance * 8 - seam
            } else {
                curve + lip + grain + [8, -8, -3, 4][face]
            };
            let channel = |value: i32| u8::try_from(value.clamp(0, 255)).unwrap_or_default();
            let rgba = match material {
                RoofMaterial::Slate | RoofMaterial::Shingle => {
                    let slate = material == RoofMaterial::Slate;
                    let width = if slate { 20 } else { 12 };
                    let joint = (across + row * 7) % width;
                    let surface = if v == 0 || joint == 0 {
                        -32
                    } else if slate {
                        (grain - 5) / 2
                    } else {
                        (across * 11 + down / 7) % 12
                    };
                    let relief = if distance < 4 { 22 } else { surface } + [9, -11, -5, 5][face];
                    let base = if slate {
                        [87, 100, 112]
                    } else {
                        [141, 105, 66]
                    };
                    [
                        channel(base[0] + relief),
                        channel(base[1] + relief),
                        channel(base[2] + relief),
                        255,
                    ]
                }
                RoofMaterial::Rock => [78, 78, 76, 255],
                RoofMaterial::Earth => [134, 100, 67, 255],
                RoofMaterial::Grass => [88, 119, 53, 255],
                RoofMaterial::Clay => [
                    channel(151 + tone),
                    channel(65 + tone * 3 / 4),
                    channel(32 + tone / 3),
                    255,
                ],
            };
            pixels.extend_from_slice(&rgba);
        }
    }
    texture(pixels)
}

fn texture(pixels: Vec<u8>) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: SIDE as u32,
            height: SIDE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::linear();
    image
}
