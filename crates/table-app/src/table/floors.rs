//! Draws the floor projection and its GM editing annotations.

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::window::PrimaryWindow;
use table_core::grid::CellPos;
use table_core::light::LightMap;
use table_core::render::balcony_strokes;
use table_core::render::{Palette, TavernView, View, cell_colors, fog_cover, light_shade};
use table_core::scene::{BalconyCell, Scene};
use table_core::spells::light_on_floor;

use super::{MapRedraw, cell_image, pixels, smooth_cell_image};
use crate::table::{
    GmView, TABLE_LAYER, Table, Z_FOG, Z_SHADE, gm_map_view, map_corner, spells, ui_font,
};

pub(in crate::table) const LOWER_DEPTH: f32 = -1.0;

pub(in crate::table) fn floor_light(table: &Table, scene: &Scene) -> LightMap {
    light_on_floor(scene, |index| {
        spells::floor_casts(table.session.spells_on_floor(index))
    })
}

pub(super) fn update_table_pixels(
    table: &Table,
    textured: bool,
    images: &mut Assets<Image>,
    light: &LightMap,
    (shade_changed, fog_changed): (bool, bool),
) {
    let view = TavernView::new(&table.session.scene, table.session.table_floor());
    let active = view.active();
    let palette = Palette::default();
    if textured {
        let dirty = [
            (
                &table.shade_image,
                shade_changed.then(|| light_shade(active, light)),
            ),
            (
                &table.fog_image,
                fog_changed.then(|| fog_cover(active, &palette)),
            ),
        ];
        for (handle, data) in dirty {
            let (Some(mut image), Some(mut data)) = (images.get_mut(handle), data) else {
                continue;
            };
            if view.lower().is_some() {
                let cols = active.grid().cols() as usize;
                for (idx, color) in data.iter_mut().enumerate() {
                    let pos = CellPos::new(
                        u32::try_from(idx % cols).unwrap_or_default(),
                        u32::try_from(idx / cols).unwrap_or_default(),
                    );
                    if !view.active_surface(pos) {
                        *color = [0; 4];
                    }
                }
            }
            image.data = Some(pixels(data));
        }
    } else if let Some(mut image) = images.get_mut(&table.map_image) {
        let mut colors = cell_colors(&active.table_view(), light, &palette, View::Table);
        for lower in view.lower_levels() {
            let lower_colors = cell_colors(
                &lower.table_view(),
                &floor_light(table, lower),
                &palette,
                View::Table,
            );
            view.compose_lower(lower, &mut colors, &lower_colors, palette.fog);
        }
        image.data = Some(pixels(colors));
    }
}

fn image_cell(index: usize, scene: &Scene) -> CellPos {
    let cols = scene.grid().cols() as usize;
    CellPos::new(
        u32::try_from(index % cols).unwrap_or_default(),
        u32::try_from(index / cols).unwrap_or_default(),
    )
}

#[allow(clippy::cast_precision_loss)]
pub(super) fn spawn_lower_shade(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    table: &Table,
    scene: &Scene,
    view: &TavernView<'_>,
    depth: f32,
) {
    let palette = Palette::default();
    let light = floor_light(table, scene);
    let mut shade = smooth_cell_image(scene);
    let visible = |pos| view.source_floor(pos) == scene.active_floor();
    shade.data = Some(pixels(
        light_shade(scene, &light)
            .into_iter()
            .enumerate()
            .map(|(idx, rgba)| {
                if visible(image_cell(idx, scene)) {
                    rgba
                } else {
                    [0; 4]
                }
            })
            .collect(),
    ));
    let mut fog = cell_image(scene);
    let dim_alpha = 1.0 - (f32::from(view.brightness(scene.active_floor())) / 255.0).powf(2.2);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let dim = (dim_alpha * 255.0).round() as u8;
    fog.data = Some(pixels(
        fog_cover(scene, &palette)
            .into_iter()
            .enumerate()
            .map(|(idx, rgba)| {
                let pos = image_cell(idx, scene);
                if !visible(pos) {
                    [0; 4]
                } else if rgba[3] != 0 {
                    rgba
                } else if view.roof_at(pos) {
                    view.roof_color_at(pos)
                } else {
                    [0, 0, 0, dim]
                }
            })
            .collect(),
    ));
    let (left, top, cell) = map_corner(table);
    let size = Vec2::new(scene.grid().cols() as f32, scene.grid().rows() as f32) * cell;
    for (image, z) in [(shade, Z_SHADE), (fog, Z_FOG)] {
        commands.spawn((
            super::TileSprite,
            Sprite {
                image: images.add(image),
                custom_size: Some(size),
                ..default()
            },
            Transform::from_xyz(left + size.x / 2.0, -top - size.y / 2.0, z + depth),
            RenderLayers::layer(TABLE_LAYER),
        ));
    }
}

#[derive(Component)]
pub(in crate::table) struct FloorAnnotation;

struct Marks<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    layer: usize,
    side: f32,
}

impl Marks<'_, '_, '_> {
    fn rect(&mut self, center: Vec2, size: Vec2, z: f32, color: Color) {
        self.commands.spawn((
            FloorAnnotation,
            Sprite::from_color(color, size),
            Transform::from_translation(center.extend(z)),
            RenderLayers::layer(self.layer),
        ));
    }

    fn balcony(&mut self, at: Vec2, mark: BalconyCell, overhead: bool, editing: bool, factor: u8) {
        let z = if editing { -0.29 } else { -0.32 };
        for stroke in balcony_strokes(mark, overhead, editing) {
            let [dx, dy] = stroke.center;
            let [red, green, blue, alpha] = table_core::render::dim_lower(stroke.color, factor);
            self.rect(
                at + Vec2::new(dx, -dy) * self.side,
                Vec2::from_array(stroke.size) * self.side,
                if alpha == 255 { z + 0.01 } else { z },
                Color::srgba_u8(red, green, blue, alpha),
            );
        }
    }

    fn stairs(
        &mut self,
        scene: &Scene,
        at: impl Fn(CellPos) -> Vec2,
        visible: impl Fn(CellPos) -> bool,
    ) {
        for stair in scene.stairs() {
            let [bottom, top] = stair.ascending(scene);
            let up = bottom.floor == scene.active_floor();
            let end = if up { bottom } else { top };
            if end.floor != scene.active_floor() || !visible(end.cell) {
                continue;
            }
            self.commands.spawn((
                FloorAnnotation,
                Text2d::new(if up { "↑" } else { "↓" }),
                ui_font((self.side * 0.28).clamp(8.0, 20.0)),
                TextColor(Color::WHITE),
                Transform::from_translation(
                    (at(end.cell) + Vec2::new(0.32, -0.30) * self.side).extend(-0.24),
                ),
                RenderLayers::layer(self.layer),
            ));
        }
    }

    fn position(&mut self, at: Vec2, label: &str) {
        let side = self.side;
        self.rect(
            at,
            Vec2::splat(side * 0.36),
            0.11,
            Color::srgb(0.08, 0.4, 0.57),
        );
        self.commands.spawn((
            FloorAnnotation,
            Text2d::new(label),
            ui_font((side * 0.3).clamp(10.0, 24.0)),
            TextColor(Color::WHITE),
            Anchor::CENTER,
            Transform::from_translation((at + Vec2::Y * side * 0.28).extend(0.12)),
            RenderLayers::layer(self.layer),
        ));
    }
}

#[allow(clippy::cast_precision_loss)]
pub(in crate::table) fn redraw_annotations(
    mut commands: Commands,
    table: Res<Table>,
    gm_view: Res<GmView>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    old: Query<Entity, With<FloorAnnotation>>,
    redraw: Res<MapRedraw>,
    mut gm_size: Local<Option<(u32, u32)>>,
) {
    let gm_window = gm_windows.single().ok();
    let dimensions = gm_window.map(|window| (window.width().to_bits(), window.height().to_bits()));
    if !table.is_changed() && !gm_view.is_changed() && !redraw.0.viewport && *gm_size == dimensions
    {
        return;
    }
    *gm_size = dimensions;
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let view = TavernView::new(&table.session.scene, table.session.table_floor());
    let active = view.active();
    let (left, top, side) = map_corner(&table);
    let shown = table.session.viewport.shown(active.grid());
    let in_frame = |pos: CellPos| {
        pos.x >= shown.first.x
            && pos.y >= shown.first.y
            && pos.x < shown.first.x + shown.cols
            && pos.y < shown.first.y + shown.rows
    };
    let cell_center = |pos: CellPos| Vec2::new(pos.x as f32 + 0.5, -(pos.y as f32) - 0.5);
    let at = |pos| Vec2::new(left, -top) + cell_center(pos) * side;
    let mut paint = Marks {
        commands: &mut commands,
        layer: TABLE_LAYER,
        side,
    };
    for (pos, mark, factor) in view
        .lower_rails(View::Table)
        .filter(|(pos, _, _)| in_frame(*pos))
    {
        paint.balcony(at(pos), mark, false, false, factor);
    }
    for (pos, mark) in view.overhead().filter(|(pos, _)| in_frame(*pos)) {
        paint.balcony(at(pos), mark, true, false, 255);
    }
    for (pos, mark) in view.shown_balcony().filter(|(pos, _)| in_frame(*pos)) {
        paint.balcony(at(pos), mark, false, false, 255);
    }
    paint.stairs(active, at, |pos| {
        in_frame(pos) && active.fog().is_revealed(active.grid(), pos)
    });
    for (cell, label) in table.session.table_stair_positions() {
        if in_frame(cell) {
            paint.position(at(cell) + Vec2::Y * side * 0.45, &label);
        }
    }
    for position in view.shown_positions().filter(|m| in_frame(m.pos)) {
        paint.position(at(position.pos), &position.label);
    }

    let Some(window) = gm_window else {
        return;
    };
    let scene = &table.session.scene;
    let (side, left, top) = gm_map_view(window, &gm_view).fit(scene.grid());
    let origin = Vec2::new(left - window.width() / 2.0, window.height() / 2.0 - top);
    let at = |pos| origin + cell_center(pos) * side;
    let mut paint = Marks {
        commands: &mut commands,
        layer: 0,
        side,
    };
    let gm_projection = TavernView::new(scene, scene.active_floor());
    for (pos, mark, factor) in gm_projection.lower_rails(View::Gm) {
        paint.balcony(at(pos), mark, false, false, factor);
    }
    paint.stairs(scene, at, |_| true);
    for (&pos, &mark) in scene.balcony() {
        paint.balcony(at(pos), mark, false, true, 255);
    }
    for position in scene.floor_positions() {
        paint.position(at(position.pos), &position.label);
    }
}
