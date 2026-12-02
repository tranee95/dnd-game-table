use crate::grid::{CellPos, GridSize};
use crate::pack::{TexturePack, generation::SceneTheme};
use crate::placement;
use crate::scene::{CellKind, Rotation, Scene};

use super::{
    Density,
    geometry::{index, positions},
    material, zone,
};

pub(super) fn hash(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

pub(super) fn noise_key(seed: u64, label: &[u8]) -> u64 {
    hash(
        label
            .iter()
            .fold(seed ^ 0xcbf2_9ce4_8422_2325, |key, &byte| {
                (key ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
            }),
    )
}

pub(super) fn coordinate_hash(key: u64, x: u32, y: u32) -> u64 {
    hash(key ^ (u64::from(x) << 32 | u64::from(y)))
}

fn unit(value: u64) -> f64 {
    f64::from((value >> 32) as u32) / f64::from(u32::MAX)
}

fn noise(key: u64, position: CellPos, scale: u32, frequency: u32) -> f64 {
    let blend = |coord| {
        let t = f64::from(coord % scale) / f64::from(scale);
        t * t * (3.0 - 2.0 * t)
    };
    let (sx, sy) = (position.x * frequency, position.y * frequency);
    let (x, y) = (sx / scale, sy / scale);
    let sample = |x, y| unit(coordinate_hash(key, x, y));
    let lerp = |a: f64, b, t| a + (b - a) * t;
    let top = lerp(sample(x, y), sample(x + 1, y), blend(sx));
    let bottom = lerp(sample(x, y + 1), sample(x + 1, y + 1), blend(sx));
    lerp(top, bottom, blend(sy))
}

pub(super) struct Fields {
    scale: u32,
    height: u64,
    moisture: u64,
    detail: u64,
}

impl Fields {
    pub(super) fn new(seed: u64, grid: GridSize) -> Self {
        let key = noise_key(seed, b"cover");
        Self {
            scale: ((grid.cols().min(grid.rows()) + 2) / 5).max(3),
            height: noise_key(key, b"height"),
            moisture: noise_key(key, b"moisture"),
            detail: noise_key(key, b"detail"),
        }
    }

    pub(super) fn suitability(&self, pos: CellPos) -> f64 {
        let height = noise(self.height, pos, self.scale, 1);
        let moisture = 0.75 * noise(self.moisture, pos, self.scale, 1)
            + 0.25 * noise(self.detail, pos, self.scale, 2);
        0.65 * moisture + 0.35 * (1.0 - height)
    }
}

/// Explicit author masks for a woodland plan. Only outdoors cells opted into a mask
/// may change. Protected positions override both masks.
#[derive(Debug, Clone, Copy)]
pub struct NaturalArea<'a> {
    pub cover: &'a [CellPos],
    pub props: &'a [CellPos],
    pub protected: &'a [CellPos],
}

/// Adds woodland cover and low plants to the given author masks.
#[must_use]
pub fn dress_woodland(
    source: &Scene,
    masks: NaturalArea<'_>,
    seed: u64,
    density: Density,
    variant: u64,
    theme: &SceneTheme,
    pack: &TexturePack,
) -> Scene {
    let grid = source.grid();
    let fields = Fields::new(seed, grid);
    let key = noise_key(seed, b"objects") ^ hash(variant);
    let mut scene = source.clone();
    let mut protected = vec![false; (grid.cols() * grid.rows()) as usize];
    for &pos in masks
        .protected
        .iter()
        .chain(source.notes().iter().map(|note| &note.pos))
        .chain(source.lights().iter().map(|light| &light.source.pos))
        .chain(source.effects().iter().map(|effect| &effect.pos))
    {
        if grid.contains(pos) {
            protected[index(grid, pos)] = true;
        }
    }
    for object in source.objects() {
        let (width, height) = object.footprint();
        let crossing = pack
            .prop(&object.prop)
            .is_some_and(|p| p.placement == placement::Placement::Crossing);
        let approach = u32::from(crossing);
        for y in object.pos.y.saturating_sub(approach)
            ..(object.pos.y + height + approach).min(grid.rows())
        {
            for x in object.pos.x.saturating_sub(approach)
                ..(object.pos.x + width + approach).min(grid.cols())
            {
                protected[index(grid, CellPos::new(x, y))] = true;
            }
        }
    }
    let eligible = |pos| {
        grid.contains(pos)
            && !protected[index(grid, pos)]
            && source
                .cell(pos)
                .is_some_and(|cell| cell.kind == CellKind::Void && !pack.material_for(cell).flow)
    };
    if let Some(wet) = material(theme, pack, "trail", CellKind::Void, 0.55) {
        for &pos in masks.cover.iter().filter(|&&pos| eligible(pos)) {
            if fields.suitability(pos) >= 0.55 {
                let _ = scene.set_cell(pos, wet);
            }
        }
    }
    let plants: Vec<_> = zone(theme, "trail")
        .into_iter()
        .flat_map(|zone| &zone.props)
        .filter_map(|id| pack.prop(id))
        .filter(|prop| {
            prop.category == "nature"
                && !prop.blocks.movement
                && prop.width == 1
                && prop.height == 1
        })
        .collect();
    if plants.is_empty() {
        return scene;
    }
    let mut candidates = vec![false; protected.len()];
    for &pos in masks.props.iter().filter(|&&pos| eligible(pos)) {
        candidates[index(grid, pos)] = true;
    }
    for pos in positions(grid).filter(|&pos| candidates[index(grid, pos)]) {
        let suitability = fields.suitability(pos);
        if unit(coordinate_hash(key, pos.x, pos.y))
            < density.woodland_chance() * suitability.powi(2)
        {
            let i = usize::try_from(coordinate_hash(key ^ 1, pos.x, pos.y) % plants.len() as u64)
                .unwrap_or(0);
            let prop = plants[i];
            let object = prop.place(pos, Rotation::R0);
            if placement::fits(
                &scene,
                &pack.props,
                &placement::ghost(&object),
                prop.placement,
            ) {
                let _ = scene.add_object(object);
            }
        }
    }
    scene
}
