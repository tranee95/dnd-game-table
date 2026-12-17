//! Composites and caches edge textures for the GM and the calibrated table.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use table_core::grid::CellPos;
use table_core::pack::tile_offset;
use table_core::scene::{Cell, CellKind, Scene};
use table_core::terrain_edges::{Sample, overlay};

use super::draw::MapRedraw;
use super::{TABLE_LAYER, Table, Z_TILES, map_corner};
use crate::textures::{EDGE_PIXELS, Pack};

const SLOT_SIDE: u32 = EDGE_PIXELS + 2;
const SLOTS_PER_ROW: u32 = 16;
const PAGE_SIDE: u32 = SLOT_SIDE * SLOTS_PER_ROW;
const SLOTS_PER_PAGE: usize = (SLOTS_PER_ROW * SLOTS_PER_ROW) as usize;
const MAX_PAGES: usize = 16;
const ATLAS_CAPACITY: usize = MAX_PAGES * SLOTS_PER_PAGE;
const NEIGHBORS: [[i8; 2]; 8] = [
    [-1, -1],
    [0, -1],
    [1, -1],
    [-1, 0],
    [1, 0],
    [-1, 1],
    [0, 1],
    [1, 1],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct EdgeKey {
    masonry: Option<table_core::walls::Masonry>,
    trim: Option<table_core::construction::WallTrim>,
    pos: CellPos,
    center: Cell,
    neighbors: [Option<Cell>; 8],
    sample: (CellPos, bool),
}

#[derive(Resource, Default)]
pub(super) struct TerrainTransitions {
    gm: EdgeAtlas,
    table: EdgeAtlas,
}

pub(super) struct EdgeRegion {
    pub(super) image: Handle<Image>,
    pub(super) rect: Rect,
}

#[derive(Default)]
struct EdgeAtlas {
    pages: Vec<Handle<Image>>,
    cache: HashMap<EdgeKey, usize>,
    slots: Vec<(EdgeKey, u64)>,
    generation: u64,
    pinned: usize,
    cursor: usize,
}

impl EdgeAtlas {
    fn begin_redraw(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.pinned = 0;
    }

    fn get(&mut self, key: &EdgeKey, side: u32) -> Option<EdgeRegion> {
        let slot = *self.cache.get(key)?;
        let age = &mut self.slots[slot].1;
        if *age != self.generation {
            *age = self.generation;
            self.pinned += 1;
        }
        Some(self.region(slot, side))
    }

    fn insert(
        &mut self,
        images: &mut Assets<Image>,
        key: EdgeKey,
        side: u32,
        pixels: &[u8],
    ) -> Option<EdgeRegion> {
        if self.pinned == ATLAS_CAPACITY {
            return None;
        }
        let slot = if self.slots.len() < ATLAS_CAPACITY {
            let slot = self.slots.len();
            if slot.is_multiple_of(SLOTS_PER_PAGE) {
                let mut image = Image::new_fill(
                    Extent3d {
                        width: PAGE_SIDE,
                        height: PAGE_SIDE,
                        depth_or_array_layers: 1,
                    },
                    TextureDimension::D2,
                    &[0; 4],
                    TextureFormat::Rgba8UnormSrgb,
                    RenderAssetUsages::default(),
                );
                image.texture_descriptor.label = Some("terrain_edge_atlas");
                image.sampler = ImageSampler::linear();
                self.pages.push(images.add(image));
            }
            self.slots.push((key, self.generation));
            slot
        } else {
            while self.slots[self.cursor].1 == self.generation {
                self.cursor = (self.cursor + 1) % ATLAS_CAPACITY;
            }
            let slot = self.cursor;
            self.cache.remove(&self.slots[slot].0);
            self.slots[slot] = (key, self.generation);
            self.cursor = (slot + 1) % ATLAS_CAPACITY;
            slot
        };
        let region = self.region(slot, side);
        let (left, top) = slot_origin(slot);
        let mut image = images.get_mut(&region.image)?;
        let data = image.data.as_mut()?;
        // Copy a one-pixel border to keep linear sampling inside this slot.
        for y in 0..side + 2 {
            let sy = y.saturating_sub(1).min(side - 1);
            for x in 0..side + 2 {
                let sx = x.saturating_sub(1).min(side - 1);
                let from = ((sy * side + sx) * 4) as usize;
                let to = (((top + y) * PAGE_SIDE + left + x) * 4) as usize;
                data[to..to + 4].copy_from_slice(&pixels[from..from + 4]);
            }
        }
        self.cache.insert(key, slot);
        self.pinned += 1;
        Some(region)
    }

    #[allow(clippy::cast_precision_loss)]
    fn region(&self, slot: usize, side: u32) -> EdgeRegion {
        let (x, y) = slot_origin(slot);
        EdgeRegion {
            image: self.pages[slot / SLOTS_PER_PAGE].clone(),
            rect: Rect::new(
                (x + 1) as f32,
                (y + 1) as f32,
                (x + 1 + side) as f32,
                (y + 1 + side) as f32,
            ),
        }
    }
}

fn slot_origin(slot: usize) -> (u32, u32) {
    let index = u32::try_from(slot % SLOTS_PER_PAGE).unwrap_or_default();
    (
        (index % SLOTS_PER_ROW) * SLOT_SIDE,
        (index / SLOTS_PER_ROW) * SLOT_SIDE,
    )
}

#[derive(Component)]
pub(super) struct TableTransition;

struct TerrainPixels<'a> {
    pixels: &'a [u8],
    width: u32,
    x: u32,
    y: u32,
    flowing: bool,
}

impl TerrainPixels<'_> {
    fn at(&self, x: u32, y: u32, src: u32, side: u32, turned: bool) -> Option<Sample> {
        let (x, y) = if turned {
            (y, src - 1 - x * src / side)
        } else {
            (x, y * src / side)
        };
        let start = ((self.y + y) * self.width + self.x + x) as usize * 3;
        Some(Sample {
            rgb: self.pixels.get(start..start + 3)?.try_into().ok()?,
            flowing: self.flowing,
        })
    }
}

impl TerrainTransitions {
    fn atlas(&mut self, table: bool) -> &mut EdgeAtlas {
        if table { &mut self.table } else { &mut self.gm }
    }

    pub(super) fn begin_redraw(&mut self, table: bool) {
        self.atlas(table).begin_redraw();
    }

    #[allow(clippy::cast_precision_loss)]
    pub(super) fn texture(
        &mut self,
        images: &mut Assets<Image>,
        pack: &Pack,
        scene: &Scene,
        pos: CellPos,
        revealed_only: bool,
    ) -> Option<EdgeRegion> {
        self.visible_texture(images, pack, scene, pos, revealed_only, |_| true)
    }

    #[allow(
        clippy::cast_precision_loss,
        clippy::too_many_arguments,
        clippy::too_many_lines
    )]
    fn visible_texture(
        &mut self,
        images: &mut Assets<Image>,
        pack: &Pack,
        scene: &Scene,
        pos: CellPos,
        revealed_only: bool,
        surface: impl Fn(CellPos) -> bool,
    ) -> Option<EdgeRegion> {
        let grid = scene.grid();
        let revealed =
            |cell| surface(cell) && (!revealed_only || scene.fog().is_revealed(grid, cell));
        if !revealed(pos) {
            return None;
        }
        let center = scene.terrain_cell(pos)?;
        let (sample, turned) = table_core::walls::wall_sample(scene, pos, center.kind);
        let trim = table_core::construction::WallTrim::at(scene, pos, revealed);
        let masonry = table_core::walls::Masonry::at(scene, pos, revealed);
        let key = EdgeKey {
            masonry,
            trim,
            pos,
            center,
            sample: (sample, turned),
            neighbors: NEIGHBORS.map(|[dx, dy]| {
                let cell = CellPos::new(
                    pos.x.checked_add_signed(i32::from(dx))?,
                    pos.y.checked_add_signed(i32::from(dy))?,
                );
                let neighbor = scene.terrain_cell(cell)?;
                (revealed(cell)
                    && (trim.is_some()
                        || masonry.is_some()
                        || (center.kind == CellKind::Wall) == (neighbor.kind == CellKind::Wall)))
                    .then_some(neighbor)
            }),
        };
        let src = pack.def.cell_px;
        let side = EDGE_PIXELS.min(src);
        let atlas = self.atlas(revealed_only);
        if let Some(region) = atlas.get(&key, side) {
            return Some(region);
        }
        if atlas.pinned == ATLAS_CAPACITY {
            return None;
        }
        let base = pack.def.material_for(center);
        let grain = masonry.and_then(|m| {
            let material = pack.def.material_for(scene.cell(m.source)?);
            let tile = pack.tiles.get(&material.id)?;
            Some(Grain {
                pixels: pack.terrain_pixels.get(&material.id)?,
                width: tile.width / src * side,
                height: tile.height,
            })
        });
        let neighbors = key.neighbors.map(|neighbor| {
            let material = pack.def.material_for(neighbor?);
            if material.id == base.id || !base.flow && material.flow {
                return None;
            }
            let tile = pack.tiles.get(&material.id)?;
            let (x, y) = tile_offset(
                if masonry.is_some() { pos } else { sample },
                src,
                tile.width,
                tile.height,
            );
            Some(TerrainPixels {
                pixels: pack.terrain_pixels.get(&material.id)?,
                width: tile.width / src * side,
                x: x / src * side,
                y,
                flowing: material.flow,
            })
        });
        if masonry.is_none() && key.trim.is_none() && neighbors.iter().all(Option::is_none) {
            return None;
        }
        let sides = masonry.map(|m| {
            NEIGHBORS.map(|[dx, dy]| m.uv([0.5 + f32::from(dx), 0.5 + f32::from(dy)])[1] >= 0.5)
        });
        let mut pixels = Vec::with_capacity((side * side * 4) as usize);
        for y in 0..side {
            for x in 0..side {
                let uv = [
                    (x as f32 + 0.5) / side as f32,
                    (y as f32 + 0.5) / side as f32,
                ];
                let other = |i: usize| {
                    key.neighbors[i].is_some_and(|n| {
                        (n.kind == CellKind::Wall) != (center.kind == CellKind::Wall)
                    })
                };
                if let (Some(m), Some(texture)) = (masonry, grain.as_ref()) {
                    let distance = m.distance(uv);
                    if distance <= 0.0 {
                        let mut rgb = texture.at(m, uv, src, side)?;
                        if distance > -0.044 {
                            rgb = rgb.map(|c| c / 2);
                        }
                        pixels.extend_from_slice(&rgb);
                        pixels.push(255);
                        continue;
                    }
                }
                let outside = masonry.is_some_and(|m| m.uv(uv)[1] >= 0.5);
                if masonry.map_or_else(
                    || key.trim.is_some_and(|trim| trim.cut(uv)),
                    |_| center.kind == CellKind::Wall,
                ) && let Some(sample) = NEIGHBORS
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| {
                        (other(*i)
                            || matches!(
                                trim,
                                Some(table_core::construction::WallTrim::Corner { .. })
                            ) && center.kind != CellKind::Wall)
                            && neighbors[*i].is_some()
                    })
                    .min_by_key(|(index, offset)| {
                        let dx = i64::from(offset[0]) * i64::from(side) + i64::from(side / 2)
                            - i64::from(x);
                        let dy = i64::from(offset[1]) * i64::from(side) + i64::from(side / 2)
                            - i64::from(y);
                        (
                            sides.is_some_and(|v| v[*index] != outside),
                            dx * dx + dy * dy,
                        )
                    })
                    .and_then(|(i, _)| neighbors[i].as_ref()?.at(x, y, src, side, false))
                {
                    pixels.extend_from_slice(&sample.rgb);
                    pixels.push(255);
                    continue;
                }
                if center.kind == CellKind::Wall {
                    pixels.extend_from_slice(&contact(
                        &key,
                        &neighbors,
                        uv,
                        [x, y],
                        src,
                        side,
                        pack,
                    ));
                    continue;
                }
                let pixel = |delta| {
                    let index = NEIGHBORS.iter().position(|&offset| offset == delta)?;
                    if other(index) {
                        return None;
                    }
                    neighbors[index].as_ref()?.at(x, y, src, side, turned)
                };
                let blend = if center.kind == CellKind::Void && !base.flow {
                    table_core::terrain_edges::landscape(pos, uv, pixel)
                } else {
                    overlay(pos, uv, base.flow, pixel)
                };
                pixels.extend_from_slice(&blend);
            }
        }
        atlas.insert(images, key, side, &pixels)
    }
}

#[allow(clippy::cast_precision_loss)]
pub(super) fn redraw_table(
    mut commands: Commands,
    table: Res<Table>,
    pack: Option<Res<Pack>>,
    old: Query<Entity, With<TableTransition>>,
    redraw: Res<MapRedraw>,
    mut textures: ResMut<TerrainTransitions>,
    mut images: ResMut<Assets<Image>>,
) {
    let dirty = redraw.0.table_floors
        || redraw.0.viewport
        || (table.session.scene.floors().len() == 1 && (redraw.0.tiles || redraw.0.fog))
        || pack.as_ref().is_some_and(Res::is_changed);
    if !dirty {
        return;
    }
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let Some(pack) = pack else { return };
    textures.begin_redraw(true);
    let view =
        table_core::render::TavernView::new(&table.session.scene, table.session.table_floor());
    let active = view.active();
    let grid = active.grid();
    let (left, top, side) = map_corner(&table);
    let shown = table.session.viewport.shown(grid);
    for (index, floor) in std::iter::once(active)
        .chain(view.lower_levels())
        .enumerate()
    {
        let scene = floor.table_view();
        let source = floor.active_floor();
        let visible = |pos| view.source_floor(pos) == source && !view.roof_at(pos);
        let depth = index as f32 * super::draw::floors::LOWER_DEPTH;
        for y in shown.first.y..(shown.first.y + shown.rows).min(grid.rows()) {
            for x in shown.first.x..(shown.first.x + shown.cols).min(grid.cols()) {
                let pos = CellPos::new(x, y);
                let Some(region) =
                    textures.visible_texture(&mut images, &pack, &scene, pos, true, visible)
                else {
                    continue;
                };
                commands.spawn((
                    TableTransition,
                    Sprite {
                        image: region.image,
                        rect: Some(region.rect),
                        custom_size: Some(Vec2::splat(side)),
                        ..default()
                    },
                    Transform::from_xyz(
                        left + (x as f32 + 0.5) * side,
                        -(top + (y as f32 + 0.5) * side),
                        depth + Z_TILES + 0.005,
                    ),
                    RenderLayers::layer(TABLE_LAYER),
                ));
            }
        }
    }
}

struct Grain<'a> {
    pixels: &'a [u8],
    width: u32,
    height: u32,
}

impl Grain<'_> {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    fn at(
        &self,
        masonry: table_core::walls::Masonry,
        uv: [f32; 2],
        src: u32,
        side: u32,
    ) -> Option<[u8; 3]> {
        let [u, v] = masonry.grain(uv, (self.width / side) as f32);
        let x = (u * side as f32).rem_euclid(self.width as f32) as u32 % self.width;
        let y = (v * src as f32).rem_euclid(self.height as f32) as u32 % self.height;
        let offset = ((y * self.width + x) * 3) as usize;
        self.pixels.get(offset..offset + 3)?.try_into().ok()
    }
}

// A timber end is straight, a rock face has a broken edge. Draw the contact
// once, from the higher material id, without darkening the whole junction.
fn contact(
    key: &EdgeKey,
    neighbors: &[Option<TerrainPixels<'_>>; 8],
    uv: [f32; 2],
    [x, y]: [u32; 2],
    src: u32,
    side: u32,
    pack: &Pack,
) -> [u8; 4] {
    let [u, v] = uv;
    let id = &pack.def.material_for(key.center).id;
    for (i, distance, tangent) in [(1, v, u), (3, u, v), (4, 1.0 - u, v), (6, 1.0 - v, u)] {
        if distance > 0.14 || neighbors[i].is_none() {
            continue;
        }
        let Some(cell) = key.neighbors[i].filter(|c| c.kind == CellKind::Wall) else {
            continue;
        };
        let next = &pack.def.material_for(cell).id;
        if next >= id {
            continue;
        }
        let rock = |s: &str| {
            s.contains("cave")
                || s.contains("volcanic")
                || s.contains("marsh")
                || s.contains("rock")
        };
        let edge = if rock(id) || rock(next) {
            0.065 + 0.025 * (tangent * 21.0).sin() + 0.025 * (tangent * 49.0).sin()
        } else {
            0.0
        };
        if distance < edge
            && let Some(sample) = neighbors[i]
                .as_ref()
                .and_then(|n| n.at(x, y, src, side, key.sample.1))
        {
            return [sample.rgb[0], sample.rgb[1], sample.rgb[2], 255];
        }
        if distance < edge + 0.033 {
            return [28, 18, 10, 135];
        }
    }
    [0; 4]
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn compact_samples_match_source_pixels_in_both_orientations() {
        for src in [16u32, 32, 64, 65] {
            let width = 2 * src;
            let rgba: Vec<_> = (0..width * width)
                .flat_map(|i| {
                    let r = u8::try_from(i % width).unwrap();
                    let g = u8::try_from(i / width).unwrap();
                    [r, g, r ^ g, 255]
                })
                .collect();
            let pixels = crate::textures::edge_pixels(&rgba, src);
            let side = src.min(EDGE_PIXELS);
            let tile = TerrainPixels {
                pixels: &pixels,
                width: 2 * side,
                x: side,
                y: src,
                flowing: true,
            };
            for turned in [false, true] {
                for y in 0..side {
                    for x in 0..side {
                        let (u, v) = (x * src / side, y * src / side);
                        let (u, v) = if turned { (v, src - 1 - u) } else { (u, v) };
                        let offset = (((src + v) * width + src + u) * 4) as usize;
                        let sample = tile.at(x, y, src, side, turned).unwrap();
                        assert_eq!(sample.rgb, rgba[offset..offset + 3]);
                        assert!(sample.flowing);
                    }
                }
            }
        }
    }

    #[test]
    fn atlas_keeps_the_same_gpu_images_across_repeated_refreshes() {
        let mut images = Assets::<Image>::default();
        let mut atlas = EdgeAtlas::default();
        let pixels = vec![255; (EDGE_PIXELS * EDGE_PIXELS * 4) as usize];
        let key = |n| EdgeKey {
            masonry: None,
            trim: None,
            pos: CellPos::new(n, 0),
            center: Cell::default(),
            neighbors: [None; 8],
            sample: (CellPos::new(n, 0), false),
        };
        let mut initial = Vec::new();
        for frame in 0..3 {
            atlas.begin_redraw();
            let mut used = Vec::new();
            for slot in 0..ATLAS_CAPACITY {
                let edge = key(u32::try_from(frame * ATLAS_CAPACITY + slot).unwrap());
                let region = atlas
                    .insert(&mut images, edge, EDGE_PIXELS, &pixels)
                    .unwrap();
                if !used.contains(&region.image.id()) {
                    used.push(region.image.id());
                }
            }
            assert!(
                atlas
                    .insert(&mut images, key(u32::MAX), EDGE_PIXELS, &pixels)
                    .is_none()
            );
            if frame == 0 {
                initial = used;
            } else {
                assert_eq!(initial, used);
            }
            assert_eq!(images.len(), MAX_PAGES);
        }
    }
}
