//! Draws the GM route and the transient pointer on the table.

use super::{GmView, Screen, TABLE_LAYER, Table, Z_FOG, gm_map_view, map_corner};
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use table_core::grid::{CellPos, GridSize};
use table_core::viewport::GmMapView;

#[derive(Component)]
pub(super) struct PointerDot;

#[derive(Component)]
pub(super) struct RouteMark;

#[derive(Default)]
pub(super) struct RouteCache {
    view: Option<(GmMapView, GridSize, Vec2)>,
    points: Vec<(CellPos, table_core::route::Measure)>,
    floor: usize,
    labels: Vec<(CellPos, String)>,
}

#[derive(Default)]
pub(super) struct PointerClock {
    generation: u64,
    start: f32,
}

#[allow(clippy::cast_precision_loss)]
pub(super) fn draw_route(
    mut commands: Commands,
    old: Query<Entity, With<RouteMark>>,
    mut cache: Local<RouteCache>,
    table: Res<Table>,
    gm: Res<GmView>,
    screen: Res<Screen>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    let session = &table.session;
    let grid = session.scene.grid();
    let view = windows
        .single()
        .ok()
        .filter(|_| *screen == Screen::Edit)
        .map(|window| {
            (
                gm_map_view(window, &gm),
                grid,
                Vec2::new(window.width(), window.height()),
            )
        });
    if view == cache.view && !table.is_changed() {
        return;
    }
    let floor = session.scene.active_floor();
    let points: Vec<_> = session.measured_points().collect();
    let mut labels: Vec<_> = session
        .scene
        .stairs()
        .iter()
        .filter_map(|stair| {
            let end = stair.ends.iter().find(|end| end.floor == floor)?;
            let other = stair.other(*end)?;
            let dest = session.scene.floors().nth(other.floor)?;
            let arrow = if dest.elevation_ft > session.scene.floor().elevation_ft {
                "↑"
            } else {
                "↓"
            };
            let ft = stair.feet(&session.scene);
            Some((end.cell, format!("{arrow} {} · {ft}", dest.name)))
        })
        .collect();
    if let Some(start) = session.pending_stair {
        labels.push((
            start.cell,
            if start.floor == floor {
                crate::tr!("Вход в марш", "Flight start").to_owned()
            } else {
                let name = session
                    .scene
                    .floors()
                    .nth(start.floor)
                    .map_or("", |f| &f.name);
                crate::tr_format!("Проекция входа · {name}", "Projected entrance · {name}")
            },
        ));
    }
    for pair in points.windows(2).filter(|p| p[0].1.floor != p[1].1.floor) {
        for (cell, measure) in pair.iter().filter(|(_, m)| m.floor == floor) {
            let ft = measure.feet;
            if let Some((_, label)) = labels.iter_mut().find(|(p, _)| p == cell) {
                label.push_str(&crate::tr_format!(" · путь {ft}", " · route {ft}"));
            }
        }
    }
    if view == cache.view
        && cache.points == points
        && cache.floor == floor
        && cache.labels == labels
    {
        return;
    }
    cache.view = view;
    cache.points = points;
    cache.floor = floor;
    cache.labels = labels;
    for entity in &old {
        commands.entity(entity).despawn();
    }
    if let Some((view, _, size)) = view {
        let (side, left, top) = view.fit(grid);
        let point = |pos: CellPos| {
            let x = left + (pos.x as f32 + 0.5) * side;
            let y = top + (pos.y as f32 + 0.5) * side;
            (x >= view.left
                && x < view.left + view.width
                && y >= view.top
                && y < view.top + view.height)
                .then(|| Vec2::new(x - size.x / 2.0, size.y / 2.0 - y))
        };
        let color = Color::srgb(0.3, 0.9, 1.0);
        for leg in cache
            .points
            .windows(2)
            .filter(|p| p.iter().all(|(_, m)| m.floor == floor))
        {
            let color = if leg[1].1.feet > 30 {
                Color::srgb(1.0, 0.41, 0.18)
            } else {
                color
            };
            if let (Some(from), Some(to)) = (point(leg[0].0), point(leg[1].0)) {
                let delta = to - from;
                commands.spawn((
                    RouteMark,
                    Sprite::from_color(color, Vec2::new(delta.length(), 2.0)),
                    Transform::from_translation(((from + to) / 2.0).extend(4.7))
                        .with_rotation(Quat::from_rotation_z(delta.to_angle())),
                ));
            }
        }
        for (cell, label) in &cache.labels {
            if let Some(center) = point(*cell) {
                commands.spawn((
                    RouteMark,
                    Text2d::new(label.clone()),
                    super::ui_font(13.0),
                    TextColor(Color::WHITE),
                    Transform::from_translation((center + Vec2::Y * 8.0).extend(4.8)),
                ));
            }
        }
        for pos in cache
            .points
            .iter()
            .filter(|(_, m)| m.floor == floor)
            .filter_map(|(cell, _)| point(*cell))
        {
            commands.spawn((
                RouteMark,
                Sprite::from_color(color, Vec2::splat(5.0)),
                Transform::from_translation(pos.extend(4.7)),
            ));
        }
    }
}

#[allow(clippy::cast_precision_loss)]
pub(super) fn draw_pointer(
    mut commands: Commands,
    old: Query<Entity, With<PointerDot>>,
    mut clock: Local<PointerClock>,
    table: Res<Table>,
    screen: Res<Screen>,
    time: Res<Time>,
) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    if *screen != Screen::Edit {
        return;
    }
    let session = &table.session;
    let grid = session.scene.grid();
    let now = time.elapsed_secs();
    if clock.generation != session.pointer_generation {
        clock.generation = session.pointer_generation;
        clock.start = now;
    }
    let progress = (now - clock.start) / 2.0;
    let Some(pos) = session.visible_pointer().filter(|_| progress < 1.0) else {
        return;
    };
    let shown = session.viewport.shown(grid);
    if pos.x < shown.first.x
        || pos.y < shown.first.y
        || pos.x - shown.first.x >= shown.cols
        || pos.y - shown.first.y >= shown.rows
    {
        return;
    }
    let (left, top, side) = map_corner(&table);
    let center = Vec2::new(
        left + (pos.x as f32 + 0.5) * side,
        -(top + (pos.y as f32 + 0.5) * side),
    );
    let radius = side * (0.23 + 0.19 * progress);
    for i in 0_u16..20 {
        let angle = f32::from(i) * std::f32::consts::TAU / 20.0;
        let at = center + radius * Vec2::from_angle(angle);
        commands.spawn((
            PointerDot,
            Sprite::from_color(
                Color::srgba(0.3, 0.9, 1.0, 1.0 - progress),
                Vec2::splat((side * 0.07).max(2.0)),
            ),
            Transform::from_translation(at.extend(Z_FOG - 0.001)),
            RenderLayers::layer(TABLE_LAYER),
        ));
    }
}
