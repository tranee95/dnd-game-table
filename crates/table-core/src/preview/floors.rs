//! GM preview of the selected floor through the same projection as the TV.
use std::collections::BTreeMap;

use crate::grid::CellPos;
use crate::render::{BalconyStroke, Rgba, TavernView, balcony_strokes};
use crate::scene::{Cell, Scene};
use crate::viewport::Viewport;

use super::{FrameView, Picture, PropPicture, frame};

#[must_use]
pub fn floor_frame<'a>(
    scene: &Scene,
    viewport: Viewport,
    mini: impl Fn(CellPos, Cell) -> Option<&'a [Rgba]>,
    prop: impl Fn(&str) -> Option<PropPicture<'a>>,
) -> Picture {
    projected_frame(scene, viewport, false, mini, prop)
}

pub(super) fn projected_frame<'a>(
    scene: &Scene,
    viewport: Viewport,
    private: bool,
    mini: impl Fn(CellPos, Cell) -> Option<&'a [Rgba]>,
    prop: impl Fn(&str) -> Option<PropPicture<'a>>,
) -> Picture {
    let public = (!private).then(|| scene.table_view());
    let scene = public.as_ref().unwrap_or(scene);
    let view = TavernView::new(scene, scene.active_floor());
    let render = |level: &Scene, with_props: bool| {
        let objects = |id: &str| if with_props { prop(id) } else { None };
        if private {
            super::draft_frame(level, false, &mini, objects)
        } else {
            frame(level, viewport, FrameView::LiveFloor, &mini, objects)
        }
    };
    let mut active = render(scene, view.lower().is_none());
    let lower: BTreeMap<_, _> = view
        .lower_levels()
        .map(|level| (level.active_floor(), (level, render(level, true))))
        .collect();
    let mut marks: BTreeMap<CellPos, Vec<BalconyStroke>> = BTreeMap::new();
    let viewer = if private {
        crate::render::View::Gm
    } else {
        crate::render::View::Table
    };
    for (pos, mark, factor) in view.lower_rails(viewer) {
        let mut strokes = balcony_strokes(mark, false, false);
        for stroke in &mut strokes {
            stroke.color = crate::render::dim_lower(stroke.color, factor);
        }
        marks.insert(pos, strokes);
    }
    for (pos, mark) in view.overhead_for(viewer) {
        marks
            .entry(pos)
            .or_default()
            .extend(balcony_strokes(mark, true, false));
    }
    for (pos, mark) in view.balcony_for(viewer) {
        marks
            .entry(pos)
            .or_default()
            .extend(balcony_strokes(mark, false, private));
    }
    if !lower.is_empty() || !marks.is_empty() {
        project_pixels(scene, viewport, &view, &mut active, &lower, &marks, private);
    }
    if view.lower().is_some() {
        let stairs: Vec<_> = scene.projected_stair_pictures().collect();
        let props = scene
            .objects()
            .iter()
            .filter(|object| private || view.show_active_object(object))
            .chain(&stairs)
            .filter_map(|object| Some((object, prop(&object.prop)?)));
        let light = if private {
            crate::light::compute_lightmap(scene, crate::light::LightLevel::Bright, &[])
        } else {
            crate::spells::light_with_casts(scene, &[])
        };
        super::draw_player_props(scene, &light, &mut active, viewport, props, private);
    }
    active
}

#[allow(clippy::cast_precision_loss)]
fn project_pixels(
    scene: &Scene,
    viewport: Viewport,
    view: &TavernView<'_>,
    active: &mut Picture,
    lower: &BTreeMap<usize, (&Scene, Picture)>,
    marks: &BTreeMap<CellPos, Vec<BalconyStroke>>,
    private: bool,
) {
    let grid = scene.grid();
    let screen = viewport.screen();
    let (ox, oy) = viewport.origin_px(grid);
    let cell = viewport.calibration().cell_px();
    let sample = |n, extent, size| {
        u32::try_from((2 * u64::from(n) + 1) * u64::from(extent) / (2 * u64::from(size)))
            .unwrap_or_default()
    };
    let mut previous = None;
    let mut surface = None;
    for y in 0..active.height {
        let py = sample(y, screen.height_px.max(1), active.height);
        for x in 0..active.width {
            let px = sample(x, screen.width_px.max(1), active.width);
            let Some(pos) = viewport.cell_at(px, py, grid) else {
                continue;
            };
            let index = ((y * active.width + x) * 4) as usize;
            let pixel = &mut active.pixels[index..index + 3];
            // Adjacent pixels often sample the same map cell.
            if previous != Some(pos) {
                previous = Some(pos);
                surface = lower.get(&view.source_floor(pos)).map(|(floor, picture)| {
                    let visible = private || floor.fog().is_revealed(grid, pos);
                    let roof = (visible && view.roof_at(pos)).then(|| view.roof_color_at(pos));
                    let factor = if visible {
                        view.brightness(floor.active_floor())
                    } else {
                        255
                    };
                    (picture, roof, u16::from(factor))
                });
            }
            if let Some((picture, roof, factor)) = surface {
                if let Some(color) = roof {
                    pixel.copy_from_slice(&color[..3]);
                    continue;
                }
                for (target, source) in pixel.iter_mut().zip(&picture.pixels[index..index + 3]) {
                    *target = u8::try_from(u16::from(*source) * factor / 255).unwrap_or_default();
                }
            }
            if let Some(strokes) = marks.get(&pos) {
                let (u, v) = viewport.unturn_pixel(px, py);
                let local = [
                    ((u - ox) % cell) as f32 / cell as f32 - 0.5,
                    ((v - oy) % cell) as f32 / cell as f32 - 0.5,
                ];
                for stroke in strokes {
                    if (0..2).all(|i| (local[i] - stroke.center[i]).abs() <= stroke.size[i] / 2.0) {
                        let alpha = u16::from(stroke.color[3]);
                        for (target, &source) in pixel.iter_mut().zip(&stroke.color) {
                            *target = u8::try_from(
                                (u16::from(source) * alpha + u16::from(*target) * (255 - alpha))
                                    / 255,
                            )
                            .unwrap_or_default();
                        }
                    }
                }
            }
        }
    }
}
