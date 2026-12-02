//! Draws the floor projection and its GM editing annotations.

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::window::PrimaryWindow;
use table_core::grid::CellPos;
use table_core::light::LightMap;
use table_core::render::balcony_strokes;
use table_core::render::{
    LOWER_FACTOR, Palette, TavernView, View, cell_colors, fog_cover, light_shade,
};
use table_core::scene::{BalconyCell, Scene};
use table_core::spells::light_with_casts;

use super::{MapRedraw, cell_image, pixels, smooth_cell_image};
use crate::table::{
    GmView, TABLE_LAYER, Table, Z_FOG, Z_SHADE, gm_map_view, map_corner, spells, ui_font,
};

pub(super) const LOWER_DEPTH: f32 = -1.0;

pub(in crate::table) fn floor_light(table: &Table, scene: &Scene) -> LightMap {
    light_with_casts(
        scene,
        &spells::floor_casts(table.session.spells_on_floor(scene.active_floor())),
    )
}

pub(super) fn update_table_pixels(
    table: &Table,
    textured: bool,
    images: &mut Assets<Image>,
    palette: &Palette,
) -> LightMap {
    let view = TavernView::new(&table.session.scene, table.session.table_floor());
    let active = view.active();
    let light = floor_light(table, active);
    if textured {
        let mut shade = light_shade(active, &light);
        let mut fog = fog_cover(active, palette);
        if view.lower().is_some() {
            let cols = active.grid().cols() as usize;
            for (index, (shade, fog)) in shade.iter_mut().zip(&mut fog).enumerate() {
                let pos = CellPos::new(
                    u32::try_from(index % cols).unwrap_or_default(),
                    u32::try_from(index / cols).unwrap_or_default(),
                );
                if !view.active_surface(pos) {
                    *shade = [0; 4];
                    *fog = [0; 4];
                }
            }
        }
        for (handle, data) in [(&table.shade_image, shade), (&table.fog_image, fog)] {
            if let Some(mut image) = images.get_mut(handle) {
                image.data = Some(pixels(data));
            }
        }
    } else if let Some(mut image) = images.get_mut(&table.map_image) {
        let mut colors = cell_colors(&active.table_view(), &light, palette, View::Table);
        if let Some(lower) = view.lower() {
            let lower_colors = cell_colors(
                &lower.table_view(),
                &floor_light(table, lower),
                palette,
                View::Table,
            );
            view.compose(&mut colors, &lower_colors);
        }
        image.data = Some(pixels(colors));
    }
    light
}

#[allow(clippy::cast_precision_loss)]
pub(super) fn spawn_lower_shade(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    table: &Table,
    scene: &Scene,
) {
    let palette = Palette::default();
    let light = floor_light(table, scene);
    let mut shade = smooth_cell_image(scene);
    shade.data = Some(pixels(light_shade(scene, &light)));
    let mut fog = cell_image(scene);
    let dim_alpha = 1.0 - (f32::from(LOWER_FACTOR) / 255.0).powf(2.2);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let dim = (dim_alpha * 255.0).round() as u8;
    fog.data = Some(pixels(
        fog_cover(scene, &palette)
            .into_iter()
            .map(|rgba| if rgba[3] == 0 { [0, 0, 0, dim] } else { rgba })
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
            Transform::from_xyz(left + size.x / 2.0, -top - size.y / 2.0, z + LOWER_DEPTH),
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

    fn balcony(&mut self, at: Vec2, mark: BalconyCell, overhead: bool, editing: bool) {
        let z = if editing { -0.29 } else { -0.32 };
        for stroke in balcony_strokes(mark, overhead, editing) {
            let [dx, dy] = stroke.center;
            let [red, green, blue, alpha] = stroke.color;
            self.rect(
                at + Vec2::new(dx, -dy) * self.side,
                Vec2::from_array(stroke.size) * self.side,
                if alpha == 255 { z + 0.01 } else { z },
                Color::srgba_u8(red, green, blue, alpha),
            );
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
) {
    if !table.is_changed() && !gm_view.is_changed() && !redraw.0.viewport {
        return;
    }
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
    for (pos, mark) in view.overhead().filter(|(pos, _)| in_frame(*pos)) {
        paint.balcony(at(pos), mark, true, false);
    }
    for (pos, mark) in view.shown_balcony().filter(|(pos, _)| in_frame(*pos)) {
        paint.balcony(at(pos), mark, false, false);
    }
    for position in view.shown_positions().filter(|m| in_frame(m.pos)) {
        paint.position(at(position.pos), &position.label);
    }

    let Ok(window) = gm_windows.single() else {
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
    for (&pos, &mark) in scene.balcony() {
        paint.balcony(at(pos), mark, false, true);
    }
    for position in scene.floor_positions() {
        paint.position(at(position.pos), &position.label);
    }
}
