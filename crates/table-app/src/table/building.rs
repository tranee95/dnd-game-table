//! Wall gestures use the original view until release. All draft sprites are GM only.
use super::{
    GmView, Table, gm_map_view,
    gm_menu::GmMenu,
    library::{Library, Opened},
};
use crate::textures::Pack;
use bevy::{prelude::*, window::PrimaryWindow};
use table_core::{construction::WallEvent, pack::tile_offset, scene::CellKind, viewport::GmZoom};

fn campaign_target(
    library: Option<&Library>,
) -> Option<(
    &table_core::campaign::Campaign,
    table_core::campaign::CampaignSceneId,
)> {
    let lib = library?;
    let Opened::Campaign { file, id } = lib.open.as_ref()? else {
        return None;
    };
    let (_, campaign) = lib.campaigns.iter().find(|(name, _)| name == file)?;
    Some((campaign, *id))
}

pub(super) fn opening_input(
    table: &mut ResMut<Table>,
    mouse: &ButtonInput<MouseButton>,
    pending: &mut Option<table_core::construction::OpeningPlan>,
    cell: Option<table_core::grid::CellPos>,
    library: Option<&Library>,
    pack: Option<&Pack>,
) {
    let materials = pack.map(|p| &p.def);
    let left = MouseButton::Left;
    let session = &mut table.bypass_change_detection().session;
    if session.stroke_start.is_none() {
        *pending = None;
    }
    let Some(pos) = cell.filter(|_| session.editing && session.placing.is_none()) else {
        session.stroke_start = None;
        *pending = None;
        return;
    };
    if mouse.just_pressed(left)
        || (mouse.pressed(left) && session.stroke_start.is_some_and(|p| p != pos))
    {
        session.stroke_start = Some(pos);
        *pending = session.opening_plan_with_pack(pos, materials).ok();
    }
    if mouse.just_released(left) {
        if session.stroke_start.take() == Some(pos)
            && let Some(plan) = pending.take()
            && session
                .commit_opening_with_pack(&plan, campaign_target(library), materials)
                .is_ok()
        {
            table.set_changed();
        }
    } else if !mouse.pressed(left) {
        session.stroke_start = None;
        *pending = None;
    }
}

pub(super) fn input(
    window: &Window,
    mouse: &ButtonInput<MouseButton>,
    translate: bool,
    menu: &GmMenu,
    table: &mut ResMut<Table>,
    gm: &mut ResMut<GmView>,
    library: Option<&Library>,
) {
    let grid = table.session.scene.grid();
    let view = gm_map_view(window, gm);
    let point = window
        .cursor_position()
        .and_then(|c| Some((c, view.cell_coordinate(c.x, c.y, grid)?)));
    let left = MouseButton::Left;
    let pressed = mouse.just_pressed(left);
    let released = mouse.just_released(left);
    // A point or corridor awaiting the next vertex survives minimap navigation.
    if window.focused && menu.minimap_pointer() && !menu.is_open() && !table.session.wall_held() {
        return;
    }
    let Some((cursor, p)) = point.filter(|_| window.focused && !menu.blocks_mouse()) else {
        if table.session.wall_active()
            && (!window.focused
                || released
                || menu.is_open()
                || pressed
                || table.session.tools.mode() == table_core::tools::Mode::WallFreehand)
        {
            table.session.cancel_wall_gesture();
        }
        return;
    };
    if pressed && (view.cell_at(cursor.x, cursor.y, grid).is_some() || table.session.wall_active())
    {
        table.session.wall_event(WallEvent::Press(p), None);
    }
    if !table.session.wall_active() {
        return;
    }
    if translate && table.session.drawing_circle() && table.session.wall_endpoint() != Some(p) {
        table.session.wall_event(WallEvent::Translate(p), None);
    }
    if released {
        let target = campaign_target(library);
        if let Some(by) = table.session.wall_event(WallEvent::Release(p), target) {
            let new = table.session.scene.grid();
            if grid != new && gm.zoom.zoom > GmZoom::FIT.zoom {
                gm.zoom = view.zoom_after_growth(grid, new, by, (cursor.x, cursor.y));
            }
        }
    } else if table.session.wall_held() && !mouse.pressed(left) {
        table.session.cancel_wall_gesture();
    } else if table.session.wall_endpoint() != Some(p) {
        table.session.wall_event(WallEvent::Move(p), None);
    }
}

#[derive(Component)]
pub(super) struct Ghost;

#[allow(
    clippy::cast_precision_loss,
    clippy::too_many_arguments,
    clippy::too_many_lines
)]
pub(super) fn draw(
    mut images: ResMut<Assets<Image>>,
    mut textures: Local<super::terrain::TerrainTransitions>,
    mut commands: Commands,
    windows: Query<&Window, With<PrimaryWindow>>,
    table: Res<Table>,
    gm: Res<GmView>,
    pack: Option<Res<Pack>>,
    old: Query<Entity, With<Ghost>>,
    mut last: Local<Option<Vec2>>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let size = window.size();
    if !table.is_changed() && !gm.is_changed() && *last == Some(size) {
        return;
    }
    *last = Some(size);
    for e in &old {
        commands.entity(e).despawn();
    }
    let s = &table.session;
    let v = gm_map_view(window, &gm);
    let (pitch, x, y) = v.fit(s.scene.grid());
    let center = |col: f32, row: f32| {
        Vec2::new(
            x + (col + 0.5) * pitch - size.x / 2.0,
            size.y / 2.0 - y - (row + 0.5) * pitch,
        )
    };
    if s.drawing_circle() {
        let mut handle = |col: f32, row: f32| {
            let at = center(col, row);
            let radius = (pitch * 0.31).clamp(3.0, 12.0);
            let (cx, cy) = (at.x + size.x / 2.0, size.y / 2.0 - at.y);
            if cx - radius < v.left
                || cy - radius < v.top
                || cx + radius > v.left + v.width
                || cy + radius > v.top + v.height
            {
                return;
            }
            for (color, depth, width) in [
                (Color::srgb(0.11, 0.07, 0.025), 4.21, 5.0),
                (Color::srgb(1.0, 0.8, 0.34), 4.22, 2.0),
            ] {
                for extent in [
                    Vec2::new(radius * 2.0, width),
                    Vec2::new(width, radius * 2.0),
                ] {
                    commands.spawn((
                        Ghost,
                        Sprite::from_color(color, extent),
                        Transform::from_xyz(at.x, at.y, depth),
                    ));
                }
            }
        };
        if let Some((x, y)) = s.wall_center() {
            handle(x as f32, y as f32);
        } else {
            for pos in s.circle_handles() {
                handle(pos.x as f32, pos.y as f32);
            }
        }
    }
    if s.drawing_points() {
        let points = s.wall_points();
        let error = s.wall_conflict().is_some();
        let mark = |p: (i64, i64)| center(p.0 as f32, p.1 as f32);
        let color = if error {
            Color::srgb(1., 0.25, 0.16)
        } else {
            Color::srgb(1., 0.8, 0.33)
        };
        let next = points.iter().copied().skip(1).chain(s.wall_endpoint());
        for (index, (&start, end)) in points.iter().zip(next).enumerate() {
            let start_px = mark(start);
            let end_px = mark(end);
            let mid = (start_px + end_px) * 0.5;
            let delta = end_px - start_px;
            if delta.length() > 0. {
                commands.spawn((
                    Ghost,
                    Sprite::from_color(color, Vec2::new(delta.length(), 2.)),
                    Transform::from_xyz(mid.x, mid.y, 4.13)
                        .with_rotation(Quat::from_rotation_z(delta.to_angle())),
                ));
            }
            let (tint, extent) = if index == 0 {
                (Color::srgb(0.3, 1., 0.72), 11.)
            } else {
                (color, 7.)
            };
            commands.spawn((
                Ghost,
                Sprite::from_color(tint, Vec2::splat(extent)),
                Transform::from_xyz(start_px.x, start_px.y, 4.14),
            ));
        }
    }
    if let Some((col, row)) = s.corridor_anchor() {
        let at = center(col as f32, row as f32);
        if at.x + size.x / 2. >= v.left
            && at.x + size.x / 2. < v.left + v.width
            && size.y / 2. - at.y >= v.top
            && size.y / 2. - at.y < v.top + v.height
        {
            commands.spawn((
                Ghost,
                Sprite::from_color(
                    Color::srgb(0.25, 1., 0.76),
                    Vec2::splat(pitch.clamp(5., 12.)),
                ),
                Transform::from_xyz(at.x, at.y, 4.14),
            ));
        }
    }
    if let Some(p) = s.wall_conflict() {
        let at = center(p.x as f32, p.y as f32);
        commands.spawn((
            Ghost,
            Sprite::from_color(Color::srgba(1.0, 0.1, 0.06, 0.68), Vec2::splat(pitch)),
            Transform::from_xyz(at.x, at.y, 4.1),
        ));
        for angle in [-1., 1.] {
            commands.spawn((
                Ghost,
                Sprite::from_color(Color::WHITE, Vec2::new(pitch * 0.8, 2.)),
                Transform::from_xyz(at.x, at.y, 4.13)
                    .with_rotation(Quat::from_rotation_z(angle * std::f32::consts::FRAC_PI_4)),
            ));
        }
    }
    let Some(draft) = s.construction_preview() else {
        return;
    };
    let shift = draft.growth;
    // Guide the GM through unchanged room floors without modifying the scene.
    for &(col, row) in s.corridor_preview_lanes() {
        let left = (x + col as f32 * pitch).max(v.left);
        let top = (y + row as f32 * pitch).max(v.top);
        let right = (x + (col + 1) as f32 * pitch).min(v.left + v.width);
        let bottom = (y + (row + 1) as f32 * pitch).min(v.top + v.height);
        if right > left && bottom > top {
            commands.spawn((
                Ghost,
                Sprite::from_color(
                    Color::srgba(0.19, 0.96, 0.76, 0.24),
                    Vec2::new(right - left, bottom - top),
                ),
                Transform::from_xyz(
                    (left + right - size.x) / 2.,
                    (size.y - top - bottom) / 2.,
                    4.05,
                ),
            ));
        }
    }
    for p in draft.skipped.iter().chain(&draft.removed) {
        let at = center(
            p.x as f32 - shift.shift_x as f32,
            p.y as f32 - shift.shift_y as f32,
        );
        let (cx, cy) = (at.x + size.x / 2., size.y / 2. - at.y);
        if cx >= v.left && cy >= v.top && cx < v.left + v.width && cy < v.top + v.height {
            if draft.removed.contains(p) {
                for (thickness, depth, color) in [
                    (0.19, 4.11, Color::srgb(0.31, 0.05, 0.02)),
                    (0.10, 4.12, Color::srgb(1., 0.46, 0.26)),
                ] {
                    commands.spawn((
                        Ghost,
                        Sprite::from_color(
                            color,
                            Vec2::new(pitch * 0.85, (pitch * thickness).max(1.)),
                        ),
                        Transform::from_xyz(at.x, at.y, depth)
                            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
                    ));
                }
            } else {
                let ink = if s.tools.mode() == table_core::tools::Mode::WallRoom {
                    Color::srgba(0.15, 0.65, 1., 0.65)
                } else {
                    Color::srgba(0.94, 0.28, 0.16, 0.6)
                };
                commands.spawn((
                    Ghost,
                    Sprite::from_color(ink, Vec2::splat(pitch * 0.8)),
                    Transform::from_xyz(at.x, at.y, 4.12),
                ));
            }
        }
    }
    let detailed = draft.changes.len() <= 8192;
    let preview = if pitch >= 6.0 {
        draft.texture_scene()
    } else {
        None
    };
    textures.begin_redraw(false);
    let mut cells = draft.changes.iter().peekable();
    while let Some(c) = cells.next() {
        let wall = c.cell.kind == CellKind::Wall;
        let mut count = 1;
        if !detailed {
            while cells
                .next_if(|n| n.cell == c.cell && n.pos.y == c.pos.y && n.pos.x == c.pos.x + count)
                .is_some()
            {
                count += 1;
            }
        }
        let col = c.pos.x as f32 - shift.shift_x as f32;
        let row = c.pos.y as f32 - shift.shift_y as f32;
        let left = (x + col * pitch).max(v.left);
        let top = (y + row * pitch).max(v.top);
        let right = (x + (col + count as f32) * pitch).min(v.left + v.width);
        let bottom = (y + (row + 1.0) * pitch).min(v.top + v.height);
        if left >= right || top >= bottom {
            continue;
        }
        let extent = Vec2::new(right - left, bottom - top);
        let mut at = Transform::from_xyz(
            (left + right - size.x) / 2.0,
            (size.y - top - bottom) / 2.0,
            4.0,
        );
        let ink = if wall {
            Color::srgba(1.0, 0.72, 0.22, 0.72)
        } else {
            Color::srgba(0.24, 0.84, 0.75, 0.48)
        };
        let mut sprite = Sprite::from_color(ink, extent);
        if detailed
            && pitch >= 6.0
            && let Some(pack) = pack.as_deref()
            && let Some(tile) = pack.tiles.get(&pack.def.material_for(c.cell).id)
        {
            let src = pack.def.cell_px;
            let (sample, turned) = preview.as_ref().map_or((c.pos, false), |scene| {
                table_core::walls::wall_sample(scene, c.pos, c.cell.kind)
            });
            let (sx, sy) = tile_offset(sample, src, tile.width, tile.height);
            if turned && (extent.x - extent.y).abs() < 0.01 {
                at.rotation = super::draw::wall_turn(true);
            }
            sprite.image = tile.image.clone();
            sprite.rect = Some(Rect::new(
                sx as f32,
                sy as f32,
                (sx + src) as f32,
                (sy + src) as f32,
            ));
            sprite.color = if wall {
                Color::srgba(1.0, 0.85, 0.48, 0.96)
            } else {
                Color::srgba(0.68, 1.0, 0.89, 0.85)
            };
            sprite.custom_size = Some((extent - Vec2::splat(1.0)).max(Vec2::splat(0.1)));
            if let Some(scene) = preview.as_ref()
                && let Some(region) = textures.texture(&mut images, pack, scene, c.pos, false)
            {
                commands.spawn((
                    Ghost,
                    Sprite {
                        image: region.image,
                        rect: Some(region.rect),
                        custom_size: sprite.custom_size,
                        color: sprite.color,
                        ..default()
                    },
                    Transform::from_xyz(at.translation.x, at.translation.y, 4.01),
                ));
            }
        }
        commands.spawn((Ghost, sprite, at));
    }
}
