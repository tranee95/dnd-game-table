//! Carve between the two populated banks and connect their paths.
use super::{
    Options,
    geometry::{Geometry, index},
    landscape::paint,
};
use crate::{
    grid::CellPos,
    pack::{Prop, TexturePack, generation::SceneTheme},
    scene::{Cell, CellKind, Scene},
};

pub(super) struct River<'a> {
    banks: Vec<std::ops::RangeInclusive<u32>>,
    bridge: Option<&'a Prop>,
    sand: Cell,
    grove: Option<Cell>,
}

impl<'a> River<'a> {
    pub(super) fn new(
        options: Options,
        geometry: &Geometry,
        theme: &SceneTheme,
        pack: &'a TexturePack,
    ) -> Option<Self> {
        if theme.id != "roads_crossings" {
            return None;
        }
        let bridge = bridge(
            theme,
            pack,
            geometry.crossing.is_some() && options.seed & 1 != 0,
        );
        let span = bridge.map_or(3, |p| p.width);
        let banks = (0..options.grid.cols())
            .map(|x| channel(geometry.crossing, x, options.seed, span))
            .collect();
        Some(Self {
            banks,
            bridge,
            sand: paint(theme, "riverbank", pack).ground,
            grove: super::material(theme, pack, "woodland_edge", CellKind::Void, 1.),
        })
    }

    pub(super) fn wet(&self, pos: CellPos) -> bool {
        self.banks[pos.x as usize].contains(&pos.y)
    }

    pub(super) fn ground(&self, pos: CellPos, field: f64, background: Cell) -> Cell {
        let bank = &self.banks[pos.x as usize];
        if pos
            .y
            .abs_diff(*bank.start())
            .min(pos.y.abs_diff(*bank.end()))
            == 1
            && field < 0.59
        {
            self.sand
        } else if field < 0.52 {
            self.grove.unwrap_or(background)
        } else {
            background
        }
    }

    pub(super) fn cross(
        &self,
        scene: &mut Scene,
        geometry: &mut Geometry,
        path: Cell,
        pack: &TexturePack,
    ) {
        let grid = scene.grid();
        let entry = geometry.goals[0];
        if let Some(bridge) = self.bridge {
            let start = geometry.crossing.unwrap_or(entry);
            let span = bridge.place(start, crate::scene::Rotation::R90);
            let end = CellPos::new(start.x, start.y + bridge.width - 1);
            for pos in [start, end] {
                let _ = scene.set_cell(pos, path);
                geometry.kinds[index(grid, pos)] = path.kind;
                geometry.reserved[index(grid, pos)] = true;
            }
            if crate::placement::fits(
                scene,
                &pack.props,
                &crate::placement::ghost(&span),
                bridge.placement,
            ) {
                let _ = scene.add_object(span);
            }
        }
    }
}

// Sample the banks once per column. The first bend on either side of
// the bridge goes in opposite directions. A second, slower wave keeps
// downstream bends from repeating. Always leave the towpaths dry.
fn channel(start: Option<CellPos>, x: u32, seed: u64, span: u32) -> std::ops::RangeInclusive<u32> {
    let Some(b) = start else { return 1..=1 };
    let line = b.y + 1;
    if x == b.x {
        return line..=line + span - 3;
    }
    let key = super::terrain::hash(seed);
    let period = 3.0 + f64::from(super::district::sample(key, 12)) / 5.;
    let bend = if key & 1 == 0 { 1. } else { -1. };
    let sample = |v: u32| {
        let dx = f64::from(v) - f64::from(b.x);
        let phase = dx / period;
        let wave = bend * (phase + 0.55 * (phase * 0.7).sin()).sin();
        if wave < -0.75 {
            line - 2
        } else if wave < -0.25 {
            line - 1
        } else if wave < 0.25 {
            line
        } else if wave < 0.75 {
            line + 1
        } else {
            line + 2
        }
    };
    let near = sample(if x < b.x { x + 1 } else { x - 1 });
    let mut top = sample(x).min(near);
    let mut bottom = sample(x).max(near);
    if x.abs_diff(b.x) > 1 {
        let noise = super::terrain::hash(key ^ u64::from(x / 3));
        if noise & 1 == 0 || top == bottom {
            bottom = (bottom + 1).min(line + 2);
        }
        if noise & 2 == 0 || top == bottom {
            top = (top - 1).max(line - 2);
        }
    }
    top..=bottom
}

fn bridge<'a>(
    theme: &SceneTheme,
    pack: &'a TexturePack,
    stone: bool,
) -> Option<&'a crate::pack::Prop> {
    super::zone(theme, "bridge_crossing")?
        .props
        .iter()
        .filter_map(|id| pack.prop(id))
        .filter(|p| {
            p.placement == crate::placement::Placement::Crossing
                && p.height == 1
                && (p.width == 3 || stone && p.width == 4)
        })
        .max_by_key(|p| p.width)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_meets_the_bridge_and_stays_connected_from_edge_to_edge() {
        for seed in 0..64 {
            let start = CellPos::new(12 + super::super::district::sample(seed, 24), 17);
            for span in [3, 4] {
                let water = |x| channel(Some(start), x, seed, span);
                assert_eq!(water(start.x), 18..=18 + span - 3);
                for x in 1..48 {
                    let here = water(x);
                    assert!(*here.start() >= 16 && *here.end() <= 20);
                    assert!(water(x - 1).any(|y| here.contains(&y)));
                }
            }
        }
    }
}
