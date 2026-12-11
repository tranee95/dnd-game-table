//! Texture atlas for clay roof slopes and ridge caps, shared by both map windows.
use std::collections::{BTreeSet, HashMap};

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use table_core::grid::CellPos;

use table_core::scene::RoofMaterial;

const SIDE: i32 = 64;
const FACE: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

#[derive(Default)]
pub(super) struct Tiles(HashMap<(RoofMaterial, [u8; 4]), Handle<Image>>);

impl Tiles {
    pub(super) fn sprite(
        &mut self,
        images: &mut Assets<Image>,
        material: RoofMaterial,
        roof: &BTreeSet<CellPos>,
        pos: CellPos,
        cell: f32,
    ) -> Sprite {
        // Distances to the four eaves decide where neighbouring slopes meet.
        let distances = FACE.map(|(dx, dy)| {
            let mut p = pos;
            let mut run = 0u32;
            while let (Some(x), Some(y)) = (p.x.checked_add_signed(dx), p.y.checked_add_signed(dy))
            {
                p = CellPos::new(x, y);
                if !roof.contains(&p) {
                    break;
                }
                run += 1;
            }
            run
        });
        let nearest = distances.into_iter().min().unwrap_or_default();

        // Only eaves within one cell of the closest can contribute to this tile.
        let key = distances.map(|d| u8::try_from((d - nearest).min(2)).unwrap_or(2));
        Sprite {
            image: self
                .0
                .entry((material, key))
                .or_insert_with(|| images.add(tile_image(material, key)))
                .clone(),
            custom_size: Some(Vec2::splat(cell)),
            ..default()
        }
    }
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
