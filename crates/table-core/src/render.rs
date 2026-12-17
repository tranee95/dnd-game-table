//! What colour each cell gets on screen, before textures arrive. Kept in core so it is
//! tested; the app only uploads the pixels.
//!
//! The table and the GM see different things: on the table hidden cells are solid fog and
//! darkness is dark; the GM sees through fog (dimmed) and never loses the map in darkness.

mod natural;
pub use natural::NaturalPatch;
mod profile;
pub use profile::{FloorProfile, RoofTile, floor_outline};
mod tavern;
pub use tavern::{
    BalconyStroke, FloorProjection, LOWER_FACTOR, TavernView, balcony_strokes, dim_lower,
    roof_color,
};

use crate::grid::CellPos;
use crate::layers::{Layer, Layers};
use crate::light::{LightLevel, LightMap};
use crate::scene::{CellKind, Scene};
use crate::session::Session;
use crate::spells::PlacedSpell;
use crate::viewport::Viewport;

pub type Rgba = [u8; 4];

/// Map work needed after input has changed the session.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Layers can be invalidated independently."
)]
pub struct RedrawChanges {
    pub gm_contour: bool,
    pub table_floors: bool,
    pub table_light: bool,
    pub light: bool,
    pub pixels: bool,
    pub fog: bool,
    pub viewport: bool,
    pub tiles: bool,
    pub gm_map: bool,
    pub gm_props: bool,
    pub grid: bool,
}

/// Last inputs used to draw the map. Tool selection and transient UI state are excluded.
#[derive(Debug, Default)]
pub struct RedrawState {
    scene: Option<Scene>,
    spells: Vec<PlacedSpell>,
    viewport: Option<Viewport>,
    contours: [bool; 2],
    table_floor: usize,
    table_spells: Vec<Vec<PlacedSpell>>,
}

impl RedrawState {
    fn update_table_spells(&mut self, session: &Session) -> bool {
        let floors = session.scene.floors().len();
        if floors < 2 {
            self.table_spells.clear();
            return false;
        }
        self.table_spells.resize_with(floors, Vec::new);
        let mut changed = false;
        for (floor, last) in self.table_spells.iter_mut().enumerate() {
            let casts = session.spells_on_floor(floor);
            if last.len() != casts.len()
                || last
                    .iter()
                    .zip(casts)
                    .any(|(a, b)| a.spell != b.spell || a.cells != b.cells)
            {
                last.clear();
                last.extend_from_slice(casts);
                changed = true;
            }
        }
        changed
    }

    fn table_projection_changed(&self, scene: &Scene, table_floor: usize) -> bool {
        self.scene.as_ref().is_none_or(|old| {
            if self.table_floor != table_floor
                || old.floors().len() != scene.floors().len()
                || !scene.same_floor(old, table_floor)
            {
                return true;
            }
            (0..scene.floors().len()).any(|index| !scene.same_floor(old, index))
        })
    }

    fn floor_lighting_changed(&self, scene: &Scene) -> bool {
        self.scene.as_ref().is_none_or(|old| {
            scene.floors().len() != old.floors().len()
                || scene.stairs() != old.stairs()
                || (0..scene.floors().len()).any(|index| {
                    if scene.same_floor(old, index) {
                        return false;
                    }
                    let before = old.at_floor(index);
                    let after = scene.at_floor(index);
                    before.grid() != after.grid()
                        || before.floor().elevation_ft != after.floor().elevation_ft
                        || before.balcony() != after.balcony()
                        || before.ambient != after.ambient
                        || before.lights() != after.lights()
                        || before.light_zones() != after.light_zones()
                        || before.objects() != after.objects()
                        || before.effects() != after.effects()
                        || before
                            .cells()
                            .iter()
                            .zip(after.cells())
                            .any(|(a, b)| a.kind != b.kind)
                })
        })
    }
    fn update_contours(&mut self, session: &Session) -> bool {
        let scene = &session.scene;
        let contours = [session.show_lower_floor, session.show_upper_floor];
        let contour_changed = self.contours != contours
            || contours.iter().enumerate().any(|(i, enabled)| {
                let above = i == 1;
                *enabled
                    && self.scene.as_ref().is_none_or(|old| {
                        match (
                            old.adjacent_floor_cells(above),
                            scene.adjacent_floor_cells(above),
                        ) {
                            (Some(old), Some(new)) => !std::ptr::eq(old, new) && old != new,
                            (None, None) => false,
                            _ => true,
                        }
                    })
            });
        self.contours = contours;
        contour_changed
    }

    /// Compare a changed session with the previous render inputs.
    pub fn update(&mut self, session: &Session) -> RedrawChanges {
        let scene = &session.scene;
        let grid = self
            .scene
            .as_ref()
            .is_none_or(|old| old.grid() != scene.grid());
        let floor_changed = self
            .scene
            .as_ref()
            .is_none_or(|old| old.active_floor() != scene.active_floor());
        let contour_changed = self.update_contours(session);
        let cells = floor_changed
            || self.scene.as_ref().is_none_or(|old| {
                old.cells() != scene.cells()
                    || old.wall_geometry() != scene.wall_geometry()
                    || old.rounded_ground_cells() != scene.rounded_ground_cells()
            });
        let kinds = floor_changed
            || grid
            || cells
                && self.scene.as_ref().is_some_and(|old| {
                    old.cells()
                        .iter()
                        .zip(scene.cells())
                        .any(|(a, b)| a.kind != b.kind)
                });
        let objects = self
            .scene
            .as_ref()
            .is_none_or(|old| old.objects() != scene.objects());
        let notes = self
            .scene
            .as_ref()
            .is_none_or(|old| old.notes() != scene.notes());
        let fog = grid
            || self
                .scene
                .as_ref()
                .is_none_or(|old| old.fog() != scene.fog());
        let sources = self.scene.as_ref().is_none_or(|old| {
            old.ambient != scene.ambient
                || old.lights() != scene.lights()
                || old.light_zones() != scene.light_zones()
                || old.effects() != scene.effects()
        });
        let spells = self.spells.len() != session.spells.len()
            || self
                .spells
                .iter()
                .zip(&session.spells)
                .any(|(a, b)| a.spell != b.spell || a.cells != b.cells);
        let viewport = grid || self.viewport != Some(session.viewport);
        let table_floor = session.table_floor();
        let casts_changed = self.update_table_spells(session);
        let multilevel = scene.floors().len() > 1
            || self
                .scene
                .as_ref()
                .is_some_and(|old| old.floors().len() > 1);
        let links_changed = self
            .scene
            .as_ref()
            .is_some_and(|old| old.stairs() != scene.stairs());
        let shared_light =
            multilevel && (self.floor_lighting_changed(scene) || spells || casts_changed);
        let table_floors =
            multilevel && (shared_light || self.table_projection_changed(scene, table_floor));
        let table_light =
            table_floors && (shared_light || floor_changed || self.table_floor != table_floor);
        self.table_floor = table_floor;
        let light = shared_light || kinds || objects || sources || spells;
        let pixels = light || fog;
        if grid || cells || objects || notes || fog || sources || contour_changed || table_floors {
            self.scene = Some(scene.clone());
        }
        if spells {
            self.spells.clone_from(&session.spells);
        }
        self.viewport = Some(session.viewport);
        RedrawChanges {
            light,
            pixels,
            fog,
            viewport,
            tiles: grid || cells || objects || viewport || table_floors,
            gm_contour: contour_changed,
            table_floors,
            table_light,
            gm_map: cells || pixels || table_floors,
            gm_props: grid
                || objects
                || notes
                || floor_changed
                || table_floors && !scene.stairs().is_empty()
                || links_changed,
            grid: viewport,
        }
    }
}

/// Wall boundaries on the immediately adjacent floor in common grid coordinates.
pub fn adjacent_wall_edges(
    scene: &Scene,
    above: bool,
    cols: std::ops::Range<u32>,
    rows: std::ops::Range<u32>,
) -> impl Iterator<Item = (CellPos, CellPos)> + '_ {
    let grid = scene.grid();
    let neighbor = scene.adjacent_floor_cells(above);
    let kind = move |x, y| {
        let pos = CellPos::new(x, y);
        let cell = neighbor
            .filter(|_| grid.contains(pos))
            .and_then(|cells| cells.get((y * grid.cols() + x) as usize));
        cell.is_some_and(|cell| cell.kind.is_partition() && cell.kind != CellKind::Breach)
    };
    rows.flat_map(move |y| cols.clone().map(move |x| (x, y)))
        .filter(move |_| neighbor.is_some())
        .flat_map(move |(x, y)| {
            let at = kind(x, y);
            let nw = CellPos::new(x, y);
            let ne = CellPos::new(x + 1, y);
            let sw = CellPos::new(x, y + 1);
            let se = CellPos::new(x + 1, y + 1);
            [
                (x == 0 && at).then_some((nw, sw)),
                (y == 0 && at).then_some((nw, ne)),
                (at != kind(x + 1, y)).then_some((ne, se)),
                (at != kind(x, y + 1)).then_some((sw, se)),
            ]
            .into_iter()
            .flatten()
        })
}

/// Base colours of cell kinds in full light.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub void: Rgba,
    pub floor: Rgba,
    pub wall: Rgba,
    pub door: Rgba,
    pub open_door: Rgba,
    /// What players see over hidden cells.
    pub fog: Rgba,
}

/// Who looks at the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Table,
    Gm,
}

/// The GM never sees cells darker than this, out of 256, so dark rooms stay readable.
pub const GM_MIN_FACTOR: u16 = 110;

impl Default for Palette {
    fn default() -> Self {
        Self {
            // Outside ground: dark earth, so an empty scene is not a black hole.
            void: [40, 44, 30, 255],
            floor: [92, 84, 74, 255],
            wall: [150, 128, 100, 255],
            door: [120, 72, 36, 255],
            open_door: [170, 120, 70, 255],
            fog: [0, 0, 0, 255],
        }
    }
}

/// How much of the base colour a light level keeps, out of 256.
#[must_use]
pub const fn light_factor(level: LightLevel) -> u16 {
    match level {
        LightLevel::Bright => 256,
        LightLevel::Dim => 140,
        LightLevel::Dark => 36,
    }
}

/// One colour per cell, row by row. Void is never lit: it is outside the map.
#[must_use]
pub fn cell_colors(scene: &Scene, light: &LightMap, palette: &Palette, view: View) -> Vec<Rgba> {
    let grid = scene.grid();
    let mut out = Vec::with_capacity(grid.cols() as usize * grid.rows() as usize);
    for y in 0..grid.rows() {
        for x in 0..grid.cols() {
            let pos = CellPos::new(x, y);
            let revealed = scene.fog().is_revealed(grid, pos);
            if view == View::Table && !revealed {
                out.push(palette.fog);
                continue;
            }
            let kind = scene.cell(pos).map_or(CellKind::Void, |c| c.kind);
            let base = base_color(palette, kind);
            if kind == CellKind::Void {
                out.push(base);
                continue;
            }
            let mut factor = light_factor(light.get(pos));
            if view == View::Gm {
                factor = factor.max(GM_MIN_FACTOR);
                if !revealed {
                    factor /= 2;
                }
            }
            let scale = |c: u8| u8::try_from(u16::from(c) * factor / 256).unwrap_or(u8::MAX);
            out.push([scale(base[0]), scale(base[1]), scale(base[2]), base[3]]);
        }
    }
    out
}

fn base_color(palette: &Palette, kind: CellKind) -> Rgba {
    match kind {
        CellKind::Void => palette.void,
        CellKind::Floor | CellKind::Breach => palette.floor,
        CellKind::Wall | CellKind::Window => palette.wall,
        CellKind::Door { open: false, .. }
        | CellKind::Gate { open: false }
        | CellKind::GateLeaf { open: false, .. } => palette.door,
        CellKind::Door { open: true, .. }
        | CellKind::Gate { open: true }
        | CellKind::GateLeaf { open: true, .. } => palette.open_door,
    }
}

/// One texel per cell for the GM overview, before the separate light and fog overlays.
#[must_use]
pub fn gm_overview(scene: &Scene, palette: &Palette, layers: Layers) -> Vec<Rgba> {
    scene
        .cells()
        .iter()
        .map(|cell| {
            let layer = match cell.kind {
                CellKind::Wall
                | CellKind::Window
                | CellKind::Door { .. }
                | CellKind::Gate { .. }
                | CellKind::GateLeaf { .. } => Layer::Walls,
                _ => Layer::Floor,
            };
            if layers.shows(layer) {
                base_color(palette, cell.kind)
            } else {
                [0; 4]
            }
        })
        .collect()
}

/// Colour of the shadow laid over textures: a cool dark blue, so lit areas look warm.
pub const SHADE: [u8; 3] = [6, 8, 18];

/// Per-cell shadow over the textured map, row by row: [`SHADE`] with the alpha that leaves
/// the cell looking as bright as its light factor. The app stretches it with smooth sampling, so light fades between
/// cells instead of stepping.
#[must_use]
pub fn light_shade(scene: &Scene, light: &LightMap) -> Vec<Rgba> {
    let grid = scene.grid();
    (0..grid.rows())
        .flat_map(|y| (0..grid.cols()).map(move |x| CellPos::new(x, y)))
        .map(|pos| {
            // The GPU blends in linear light, so the factor (meant for how bright the cell
            // looks) is converted from sRGB to linear first.
            let looks = f64::from(light_factor(light.get(pos))) / 256.0;
            let alpha = (1.0 - looks.powf(2.2)) * 255.0;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let alpha = alpha.round().clamp(0.0, 255.0) as u8;
            [SHADE[0], SHADE[1], SHADE[2], alpha]
        })
        .collect()
}

/// Per-cell fog over the table, row by row: opaque `palette.fog` over hidden cells, fully
/// transparent elsewhere. Drawn with crisp sampling so nothing hidden peeks out at the edges.
#[must_use]
pub fn fog_cover(scene: &Scene, palette: &Palette) -> Vec<Rgba> {
    let grid = scene.grid();
    (0..grid.rows())
        .flat_map(|y| (0..grid.cols()).map(move |x| CellPos::new(x, y)))
        .map(|pos| {
            if scene.fog().is_revealed(grid, pos) {
                [0, 0, 0, 0]
            } else {
                palette.fog
            }
        })
        .collect()
}

/// The GM's fog: hidden cells are tinted, not covered, so the GM still sees what is there.
pub const GM_FOG: Rgba = [14, 18, 34, 150];

/// Per-cell shade over the GM's textured map, row by row: dark cells darkened (never as dark
/// as on the table, so the GM can always read the room) when `light` is on, hidden cells
/// tinted when `fog` is on.
#[must_use]
pub fn gm_shade(scene: &Scene, light_map: &LightMap, light: bool, fog: bool) -> Vec<Rgba> {
    let grid = scene.grid();
    (0..grid.rows())
        .flat_map(|y| (0..grid.cols()).map(move |x| CellPos::new(x, y)))
        .map(|pos| {
            if fog && !scene.fog().is_revealed(grid, pos) {
                return GM_FOG;
            }
            if !light {
                return [0, 0, 0, 0];
            }
            let alpha = match light_map.get(pos) {
                LightLevel::Bright => 0,
                LightLevel::Dim => 70,
                LightLevel::Dark => 130,
            };
            [SHADE[0], SHADE[1], SHADE[2], alpha]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{CellPos, GridSize};
    use crate::light::{LightSource, compute_lightmap};
    use crate::scene::{Cell, ThemeId};

    #[test]
    fn the_gm_shade_darkens_by_light_tints_fog_and_each_can_be_off() {
        let mut s = row_scene();
        let g = s.grid();
        s.fog_mut().brush(g, CellPos::new(0, 0), 0, true);
        let dark = compute_lightmap(&s, LightLevel::Dark, &[]);
        let all = gm_shade(&s, &dark, true, true);
        assert_eq!(all[0][3], 130, "open and dark");
        assert_eq!(all[5], GM_FOG, "hidden");
        let no_fog = gm_shade(&s, &dark, true, false);
        assert_eq!(no_fog[5][3], 130);
        let none = gm_shade(&s, &dark, false, false);
        assert!(none.iter().all(|c| c[3] == 0));
        let day = compute_lightmap(&s, LightLevel::Bright, &[]);
        assert_eq!(gm_shade(&s, &day, true, false)[3][3], 0);
        assert!(all.iter().all(|c| c[3] < 200), "never covers the map");
    }

    fn row_scene() -> Scene {
        let mut s = Scene::new("row", GridSize::new(20, 1).unwrap(), ThemeId(0));
        for x in 0..19 {
            s.set_cell(
                CellPos::new(x, 0),
                Cell {
                    kind: CellKind::Floor,
                    theme: ThemeId(0),
                    look: 0,
                },
            )
            .unwrap();
        }
        s
    }

    #[test]
    fn colours_follow_light_levels() {
        let mut s = row_scene();
        let g = s.grid();
        s.fog_mut().set_all(g, true);
        let light = compute_lightmap(
            &s,
            LightLevel::Dark,
            &[LightSource::torch(CellPos::new(0, 0))],
        );
        let palette = Palette::default();
        let colours = cell_colors(&s, &light, &palette, View::Table);
        assert_eq!(colours.len(), 20);
        let bright = colours[0];
        let dim = colours[6];
        let dark = colours[15];
        assert_eq!(bright, palette.floor);
        assert!(dim[0] < bright[0] && dark[0] < dim[0]);
        assert!(colours.iter().all(|c| c[3] == 255));
        assert_eq!(colours[19], palette.void, "void is never lit");
    }

    #[test]
    fn table_shows_solid_fog_over_hidden_cells() {
        let mut s = row_scene();
        let g = s.grid();
        s.fog_mut().set_revealed(g, CellPos::new(0, 0), true);
        let light = compute_lightmap(&s, LightLevel::Bright, &[]);
        let palette = Palette::default();
        let table = cell_colors(&s, &light, &palette, View::Table);
        assert_eq!(table[0], palette.floor);
        assert!(table[1..].iter().all(|&c| c == palette.fog));
    }

    #[test]
    fn gm_sees_through_fog_and_darkness() {
        let s = row_scene();
        let palette = Palette::default();
        let dark = compute_lightmap(&s, LightLevel::Dark, &[]);
        let gm = cell_colors(&s, &dark, &palette, View::Gm);
        assert_ne!(gm[0], palette.fog, "hidden, but the GM sees the floor");
        assert!(gm[0][0] > 0);
        let mut revealed = s.clone();
        let g = revealed.grid();
        revealed.fog_mut().set_all(g, true);
        let gm_revealed = cell_colors(&revealed, &dark, &palette, View::Gm);
        assert!(
            gm_revealed[0][0] > gm[0][0],
            "hidden cells look dimmer to the GM"
        );
        let table_dark = cell_colors(&revealed, &dark, &palette, View::Table);
        assert!(
            gm_revealed[0][0] > table_dark[0][0],
            "GM is not blinded by darkness"
        );
    }

    #[test]
    fn open_doors_look_different() {
        let mut s = row_scene();
        let g = s.grid();
        s.fog_mut().set_all(g, true);
        let door = CellPos::new(1, 0);
        s.set_cell(
            door,
            Cell {
                kind: CellKind::Door {
                    open: false,
                    secret: false,
                },
                theme: ThemeId(0),
                look: 0,
            },
        )
        .unwrap();
        let light = compute_lightmap(&s, LightLevel::Bright, &[]);
        let palette = Palette::default();
        let closed = cell_colors(&s, &light, &palette, View::Table)[1];
        s.toggle_door(door).unwrap();
        let light = compute_lightmap(&s, LightLevel::Bright, &[]);
        let open = cell_colors(&s, &light, &palette, View::Table)[1];
        assert_eq!(closed, palette.door);
        assert_eq!(open, palette.open_door);
    }

    #[test]
    fn factors_are_ordered() {
        assert!(light_factor(LightLevel::Bright) > light_factor(LightLevel::Dim));
        assert!(light_factor(LightLevel::Dim) > light_factor(LightLevel::Dark));
        assert_eq!(light_factor(LightLevel::Bright), 256);
    }

    #[test]
    fn shade_lets_bright_light_through_and_darkens_the_rest() {
        let mut s = row_scene();
        let g = s.grid();
        s.fog_mut().set_all(g, true);
        let light = compute_lightmap(
            &s,
            LightLevel::Dark,
            &[LightSource::torch(CellPos::new(0, 0))],
        );
        let shade = light_shade(&s, &light);
        assert_eq!(shade.len(), 20);
        assert_eq!(
            shade[0],
            [SHADE[0], SHADE[1], SHADE[2], 0],
            "bright: no shadow"
        );
        assert!(shade[6][3] > 0, "dim is shaded");
        assert!(shade[15][3] > shade[6][3], "dark is shaded more than dim");
        assert!(shade.iter().all(|c| c[..3] == SHADE));
        // Blending happens in linear light: darkness needs nearly opaque shade to look dark.
        assert!(shade[15][3] > 245, "dark looks dark: {}", shade[15][3]);
    }

    #[test]
    fn fog_cover_hides_only_hidden_cells() {
        let mut s = row_scene();
        let g = s.grid();
        s.fog_mut().set_revealed(g, CellPos::new(3, 0), true);
        let palette = Palette::default();
        let cover = fog_cover(&s, &palette);
        assert_eq!(cover.len(), 20);
        assert_eq!(cover[3][3], 0);
        assert_eq!(cover[0], palette.fog);
        assert_eq!(cover[19], palette.fog);
    }
}
