//! The map in the GM window: drawn with the pack's textures as on the table, with the light
//! and fog laid over it, the grid, the table's frame and a ghost of what the left button
//! puts down. The wheel zooms about the mouse and Alt + wheel resizes the brush. Alt with
//! the left button or the middle button drags the map. The GM's view is kept in [`GmView`].

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::Anchor;
use bevy::window::PrimaryWindow;
use table_core::grid::{CellPos, GridSize};
use table_core::keys::brush_wheel_command;
use table_core::layers::{Layer, Layers};
use table_core::menu::{Command, Placing};
use table_core::outline::{OUTLINE_ALPHA, OUTLINE_RGB};
use table_core::pack::tile_offset;
use table_core::palette::effect_look;
use table_core::placement;
use table_core::render::{Palette, TavernView, View, cell_colors, gm_overview, gm_shade};
use table_core::scene::{CellKind, Scene};
use table_core::toolbar::Rect as UiRect;
use table_core::tools::Mode;
use table_core::viewport::{GmMapView, GmZoom, TableFrameDrag, Viewport};

use super::draw::{MapRedraw, opening_sprite, rubble_sprite, wall_turn};
use super::gm_menu::GmMenu;
use super::living::{Art, LightCache};
use super::panel::{TABLE_FRAME, dashed};
use super::{Flowing, GmView, Table, apply, cell_image, gm_map_view, pixels, ui_font};
use crate::textures::Pack;

const SECRET_DOOR_COLOR: Color = Color::srgb(0.55, 0.3, 0.65);
const Z_TILES: f32 = -0.95;
const Z_WALL_CONTOUR: f32 = -0.93;
const Z_DOORS: f32 = -0.9;
const Z_SHADE: f32 = -0.35;
const Z_GRID: f32 = -0.33;
const Z_FRAME: f32 = -0.25;
/// Over the tinted cells under the pointer, under the bars.
const Z_GHOST: f32 = 4.5;
const GRID_LINE: Color = Color::srgba(0.0, 0.0, 0.0, 0.35);
/// Cells smaller than this get no grid lines: they would hide the map.
const GRID_MIN_CELL: f32 = 5.0;
/// At distant zoom levels use one texture for the overview instead of thousands of tiles.
const TEXTURE_MIN_CELL: f32 = 8.0;
const GHOST_ALPHA: f32 = 0.6;
/// How much one notch of the wheel zooms.
const ZOOM_STEP: f32 = 1.15;
/// Pixels of a touchpad's scroll that make one notch.
const PIXELS_PER_NOTCH: f32 = 60.0;
/// How much the menu's zoom commands zoom.
const MENU_ZOOM: f32 = 1.25;

#[derive(Resource, Default)]
pub(super) struct GmMapState {
    /// What the map drawing shows.
    drawn_for: Option<String>,
    shade: Option<(Entity, Handle<Image>)>,
    roof: super::roof::Tiles,
    overview_layers: Option<Layers>,
    /// Where the mouse was last frame while dragging the map.
    drag_from: Option<Vec2>,
    table_drag: Option<TableFrameDrag>,
    brush_wheel_rest: f32,
    ghost_for: Option<String>,
    refusals_for: Option<String>,
}

impl GmMapState {
    pub(super) fn dragging_table(&self) -> bool {
        self.table_drag.is_some()
    }
}

fn table_handle(frame: UiRect) -> UiRect {
    UiRect {
        x: frame.x + 6.0,
        y: frame.y + 4.0,
        w: 46.0,
        h: 16.0,
    }
}

pub(super) fn over_table_handle(
    view: GmMapView,
    grid: GridSize,
    viewport: Viewport,
    cursor: Vec2,
) -> bool {
    let bounds = UiRect {
        x: view.left,
        y: view.top,
        w: view.width,
        h: view.height,
    };
    bounds.contains(cursor.x, cursor.y)
        && table_handle(viewport.shown(grid).projected(view.fit(grid))).contains(cursor.x, cursor.y)
}

/// A red mark on the GM map: a cell that refused a wall, or the frame of a misplaced prop.
#[derive(Component)]
pub(super) struct GmRefusal;

const REFUSED: Color = Color::srgba(0.95, 0.15, 0.1, 0.55);
const MISPLACED: Color = Color::srgba(0.95, 0.15, 0.1, 0.9);

#[derive(Component)]
pub(super) struct GmTile;

#[derive(Component)]
pub(super) struct GmGhost;

/// The menu's and the keys' view commands: layers, grid, the table's frame and zoom.
pub(super) fn apply_view_wants(
    mut table: ResMut<Table>,
    mut gm_view: ResMut<GmView>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
) {
    if table.session.view_wants.is_empty() {
        return;
    }
    let wants = std::mem::take(&mut table.session.view_wants);
    let grid = table.session.scene.grid();
    let view = gm_windows.single().ok().map(|w| gm_map_view(w, &gm_view));
    for command in wants {
        let zoom_by = |factor: f32, zoom: GmZoom| {
            view.map_or(zoom, |v: GmMapView| {
                zoom.zoomed_at(
                    v,
                    grid,
                    v.left + v.width / 2.0,
                    v.top + v.height / 2.0,
                    factor,
                )
            })
        };
        match command {
            Command::ToggleLayer(layer) => gm_view.layers.toggle(layer),
            Command::ToggleGrid => gm_view.grid = !gm_view.grid,
            Command::ToggleTableFrame => gm_view.table_frame = !gm_view.table_frame,
            Command::ZoomIn => gm_view.zoom = zoom_by(MENU_ZOOM, gm_view.zoom),
            Command::ZoomOut => gm_view.zoom = zoom_by(1.0 / MENU_ZOOM, gm_view.zoom),
            Command::ZoomFit => gm_view.zoom = GmZoom::FIT,
            #[allow(clippy::cast_precision_loss)]
            Command::CenterGmOn(cell) => {
                if let Some(view) = view {
                    let zoom = GmZoom {
                        zoom: gm_view.zoom.zoom.max(2.0),
                        ..gm_view.zoom
                    };
                    gm_view.zoom = zoom.centered(
                        view,
                        grid,
                        (cell.x as f32 + 0.5) / grid.cols() as f32,
                        (cell.y as f32 + 0.5) / grid.rows() as f32,
                    );
                }
            }
            _ => {}
        }
    }
}

/// Captures the table label before clicks reach the map tools.
pub(super) fn drag_table_frame(
    mouse: Res<ButtonInput<MouseButton>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    mut table: ResMut<Table>,
    gm_view: Res<GmView>,
    mut menu: ResMut<GmMenu>,
    mut state: ResMut<GmMapState>,
) {
    let held = mouse.pressed(MouseButton::Left);
    let pressed = mouse.just_pressed(MouseButton::Left);
    let released = mouse.just_released(MouseButton::Left);
    let Ok(window) = gm_windows.single() else {
        state.table_drag = None;
        return;
    };
    if !window.focused || !gm_view.table_frame || menu.is_open() || (!held && !pressed && !released)
    {
        state.table_drag = None;
        return;
    }
    if pressed {
        state.table_drag = None;
    }
    let Some(cursor) = window.cursor_position() else {
        if !held {
            state.table_drag = None;
        }
        return;
    };
    let grid = table.session.scene.grid();
    let view = gm_map_view(window, &gm_view);
    let (cell, left, top) = view.fit(grid);
    let point = ((cursor.x - left) / cell, (cursor.y - top) / cell);
    let viewport = table.session.viewport;
    if pressed && !menu.blocks_mouse() && over_table_handle(view, grid, viewport, cursor) {
        state.table_drag = Some(TableFrameDrag::new(viewport, point));
        state.drag_from = None;
    }
    if let Some(drag) = state.table_drag {
        let after = drag.moved(viewport, grid, point);
        if after != viewport {
            table.session.viewport = after;
        }
        menu.swallow_click();
        if !held {
            state.table_drag = None;
        }
    }
}

/// The wheel over the map zooms or turns a prop. With Alt it resizes the active brush.
/// Alt with the left button, or the middle button, drags the map.
#[allow(clippy::too_many_arguments)]
pub(super) fn zoom_and_drag(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut wheel: MessageReader<MouseWheel>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    pack: Option<Res<Pack>>,
    mut table: ResMut<Table>,
    mut gm_view: ResMut<GmView>,
    mut menu: ResMut<GmMenu>,
    mut state: ResMut<GmMapState>,
) {
    if state.dragging_table() {
        wheel.clear();
        return;
    }
    let notches: f32 = wheel
        .read()
        .map(|m| match m.unit {
            MouseScrollUnit::Line => m.y,
            MouseScrollUnit::Pixel => m.y / PIXELS_PER_NOTCH,
        })
        .sum();
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        state.drag_from = None;
        state.brush_wheel_rest = 0.0;
        return;
    };
    let grid = table.session.scene.grid();
    let view = gm_map_view(window, &gm_view);
    let over_map = cursor.x >= view.left
        && cursor.y >= view.top
        && cursor.x < view.left + view.width
        && cursor.y < view.top + view.height;
    // Dragging the map.
    // Space closes the table's curtain, so Alt goes with the left button.
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    let mode = table.session.tools.mode();
    if !alt || !over_map || menu.is_open() || !mode.uses_brush() {
        state.brush_wheel_rest = 0.0;
    }
    let pan_with_left = alt || mode == Mode::Hand;
    let holding =
        mouse.pressed(MouseButton::Middle) || pan_with_left && mouse.pressed(MouseButton::Left);
    if let Some(from) = state.drag_from {
        if holding {
            let d = cursor - from;
            if d != Vec2::ZERO {
                gm_view.zoom = gm_view.zoom.dragged(view, grid, d.x, d.y);
            }
            state.drag_from = Some(cursor);
            menu.swallow_click();
        } else {
            state.drag_from = None;
        }
    } else if over_map
        && !menu.blocks_mouse()
        && (mouse.just_pressed(MouseButton::Middle)
            || pan_with_left && mouse.just_pressed(MouseButton::Left))
    {
        state.drag_from = Some(cursor);
        menu.swallow_click();
    }
    if notches == 0.0 || !over_map || menu.is_open() {
        return;
    }
    if alt {
        if mode.uses_brush() {
            let total = state.brush_wheel_rest + notches;
            state.brush_wheel_rest = total.fract();
            // Seven steps span the full range of supported brush sizes.
            #[allow(clippy::cast_possible_truncation)]
            let steps = total.clamp(-7.0, 7.0) as i32;
            if let Some(command) = brush_wheel_command(mode, steps) {
                for _ in 0..steps.unsigned_abs() {
                    apply(&mut table, pack.as_deref(), command);
                }
            }
        }
        return;
    }
    if table.session.placing == Some(Placing::Prop) {
        apply(&mut table, pack.as_deref(), Command::TurnProp);
        return;
    }
    if table.session.carried_object().is_some() && table.session.turn_carried(notches > 0.0) {
        return;
    }
    let zoom = gm_view
        .zoom
        .zoomed_at(view, grid, cursor.x, cursor.y, ZOOM_STEP.powf(notches));
    if zoom != gm_view.zoom {
        gm_view.zoom = zoom;
    }
}

/// Draws the GM map again when the scene, the GM's view or the window changed: a textured
/// sprite for each cell in sight, door leaves, the light and fog over them, the grid and
/// the table's frame. Without a pack the flat one-texel-per-cell picture is shown instead.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(super) fn redraw_gm_map(
    mut commands: Commands,
    table: Res<Table>,
    gm_view: Res<GmView>,
    pack: Option<Res<Pack>>,
    light: Res<LightCache>,
    mut images: ResMut<Assets<Image>>,
    mut transitions: ResMut<super::terrain::TerrainTransitions>,
    mut state: ResMut<GmMapState>,
    mut sprites: Query<(&mut Sprite, &mut Transform, &mut Visibility), Without<GmTile>>,
    old: Query<Entity, With<GmTile>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    redraw: Res<MapRedraw>,
) {
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let key = format!(
        "{}x{} {:?} {:?} {} {} {}",
        window.width(),
        window.height(),
        gm_view.zoom,
        gm_view.layers,
        gm_view.grid,
        gm_view.table_frame,
        pack.is_some()
    );
    let frame_changed = redraw.0.viewport && gm_view.table_frame;
    let pack_changed = pack.as_ref().is_some_and(Res::is_changed);
    let layout_changed = state.drawn_for.as_ref() != Some(&key);
    if !(redraw.0.gm_map || redraw.0.gm_contour || frame_changed || pack_changed || layout_changed)
    {
        return;
    }
    let rebuild_geometry =
        redraw.0.tiles || redraw.0.gm_contour || frame_changed || pack_changed || layout_changed;
    let started = std::time::Instant::now();
    state.drawn_for = Some(key);
    if rebuild_geometry {
        transitions.begin_redraw(false);
        for entity in &old {
            commands.entity(entity).despawn();
        }
    }
    let scene = &table.session.scene;
    let grid = scene.grid();
    let view = gm_map_view(window, &gm_view);
    let (cell, left, top) = view.fit(grid);
    #[allow(clippy::cast_precision_loss)]
    let (w, h) = (grid.cols() as f32 * cell, grid.rows() as f32 * cell);
    // GM camera: world origin at the window center, y up.
    let to_world = |x: f32, y: f32| Vec2::new(x - window.width() / 2.0, window.height() / 2.0 - y);
    let middle = to_world(left + w / 2.0, top + h / 2.0);
    let projection = TavernView::new(scene, scene.active_floor());
    let textured = pack.is_some() && cell >= TEXTURE_MIN_CELL;
    let overview = !textured && (pack.is_some() || projection.lower().is_some());
    if overview {
        if (redraw.0.gm_map || state.overview_layers != Some(gm_view.layers))
            && let Some(mut image) = images.get_mut(&table.gm_image)
        {
            let palette = Palette::default();
            let map_colors = |level: &Scene| {
                if pack.is_some() {
                    gm_overview(level, &palette, gm_view.layers)
                } else {
                    let map = super::draw::floors::floor_light(&table, level);
                    cell_colors(level, &map, &palette, View::Gm)
                }
            };
            let mut colors = map_colors(scene);
            for level in projection.lower_levels() {
                project_gm_pixels(
                    &projection,
                    level,
                    &mut colors,
                    &map_colors(level),
                    |pos, mut rgba| {
                        if projection.roof_at(pos) {
                            return projection.roof_color_at(pos);
                        }
                        for channel in &mut rgba[..3] {
                            *channel = u8::try_from(
                                u16::from(*channel)
                                    * u16::from(projection.brightness(level.active_floor()))
                                    / 255,
                            )
                            .unwrap_or_default();
                        }
                        rgba
                    },
                );
            }
            image.data = Some(pixels(colors));
        }
        state.overview_layers = Some(gm_view.layers);
    } else if state.overview_layers.take().is_some()
        && pack.is_none()
        && let Some(light) = light.gm.as_deref()
        && let Some(mut image) = images.get_mut(&table.gm_image)
    {
        image.data = Some(pixels(cell_colors(
            scene,
            light,
            &Palette::default(),
            View::Gm,
        )));
    }
    if let Ok((mut sprite, mut transform, mut visibility)) = sprites.get_mut(table.gm_map) {
        sprite.custom_size = Some(Vec2::new(w, h));
        *transform = Transform::from_xyz(middle.x, middle.y, -1.0);
        *visibility = if textured {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    let (x0, y0, x1, y1) = view.visible(grid);
    // In sight, so small and non-negative.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (cx0, cy0, cx1, cy1) = (
        x0.floor() as u32,
        y0.floor() as u32,
        (x1.ceil() as u32).min(grid.cols()),
        (y1.ceil() as u32).min(grid.rows()),
    );
    if rebuild_geometry {
        for (above, enabled) in [
            (false, table.session.show_lower_floor),
            (true, table.session.show_upper_floor),
        ] {
            if enabled {
                draw_floor_outline(&mut commands, &mut images, scene, &view, window, above);
            }
        }
    }
    if rebuild_geometry
        && gm_view.layers.shows(Layer::Props)
        && let Some(pack) = pack.as_deref()
    {
        for level in projection.lower_levels() {
            let factor = projection.brightness(level.active_floor());
            let visible = |pos: CellPos| {
                pos.x >= cx0
                    && pos.x < cx1
                    && pos.y >= cy0
                    && pos.y < cy1
                    && projection.source_floor(pos) == level.active_floor()
                    && !projection.roof_at(pos)
            };
            let stairs: Vec<_> = level.projected_stair_pictures().collect();
            for (index, object) in level.objects().iter().chain(&stairs).enumerate() {
                if let Some(tile) = pack.props.get(&object.prop) {
                    let (size, turn, center) = super::draw::prop_sprite(object, tile, cell);
                    let at = to_world(left + center.x, top + center.y);
                    let layer = super::draw::PropLayer {
                        image: tile,
                        size,
                        turn,
                        at,
                        z: Z_DOORS + 0.01 + super::draw::prop_lift(index),
                        portal: pack
                            .def
                            .prop(&object.prop)
                            .is_some_and(|p| p.category == "portal"),
                        gm_tint: Some(Color::srgb_u8(factor, factor, factor)),
                    };
                    layer.spawn_clipped(&mut commands, to_world(left, top), cell, grid, &visible);
                }
            }
        }
    }
    if textured && let Some(pack) = pack.as_deref() {
        let floor = gm_view.layers.shows(Layer::Floor);
        let walls = gm_view.layers.shows(Layer::Walls);
        if rebuild_geometry && walls {
            let [red, green, blue] = OUTLINE_RGB;
            let color = Color::srgba_u8(red, green, blue, OUTLINE_ALPHA);
            // Two pixels at native scale, one at ordinary zoom-out.
            let thickness = (2.0_f32 / 64.0).max(cell.recip()).min(0.125);
            for edge in table_core::walls::wall_outline_region(
                scene,
                thickness,
                cx0.saturating_sub(1)..cx1.saturating_add(1),
                cy0.saturating_sub(1)..cy1.saturating_add(1),
            ) {
                let x = edge.left.max(x0);
                let y = edge.top.max(y0);
                let width = (edge.left + edge.width).min(x1) - x;
                let height = (edge.top + edge.height).min(y1) - y;
                if width > 0.0 && height > 0.0 {
                    let at = to_world(
                        left + (x + width / 2.0) * cell,
                        top + (y + height / 2.0) * cell,
                    );
                    commands.spawn((
                        GmTile,
                        Sprite::from_color(color, Vec2::new(width, height) * cell),
                        Transform::from_xyz(at.x, at.y, Z_WALL_CONTOUR),
                    ));
                }
            }
        }
        let src = pack.def.cell_px;
        for (depth, scene) in std::iter::once(scene)
            .chain(projection.lower_levels())
            .enumerate()
        {
            #[allow(clippy::cast_precision_loss)]
            let z = -(depth as f32);
            let tint = if depth == 0 {
                Color::WHITE
            } else {
                {
                    let factor = projection.brightness(scene.active_floor());
                    Color::srgb_u8(factor, factor, factor)
                }
            };
            let roof = (depth > 0 && rebuild_geometry)
                .then(|| projection.roof_footprint(scene.active_floor()));
            for y in (cy0..cy1).filter(|_| rebuild_geometry) {
                for x in cx0..cx1 {
                    let pos = CellPos::new(x, y);
                    if projection.source_floor(pos) != scene.active_floor() {
                        continue;
                    }
                    let Some(c) = scene.cell(pos) else { continue };
                    let wall = c.kind == CellKind::Wall;
                    #[allow(clippy::cast_precision_loss)]
                    let at = to_world(
                        left + (x as f32 + 0.5) * cell,
                        top + (y as f32 + 0.5) * cell,
                    );
                    if let Some(roof) = roof.as_ref()
                        && projection.roof_at(pos)
                    {
                        commands.spawn((
                            GmTile,
                            state.roof.sprite(
                                &mut images,
                                scene.roof_material(pos),
                                roof,
                                pos,
                                cell,
                            ),
                            Transform::from_xyz(at.x, at.y, Z_DOORS + z + 0.08),
                        ));
                        continue;
                    }
                    if scene.terrain_cell(pos).is_some() && ((wall && walls) || (!wall && floor)) {
                        let material = pack.def.material_for(c);
                        if let Some(tile) = pack.tiles.get(&material.id) {
                            let (sample, turned) =
                                table_core::walls::wall_sample(scene, pos, c.kind);
                            let (sx, sy) = tile_offset(sample, src, tile.width, tile.height);
                            #[allow(clippy::cast_precision_loss)]
                            let rect = Rect::new(
                                sx as f32,
                                sy as f32,
                                (sx + src) as f32,
                                (sy + src) as f32,
                            );
                            let mut sprite = commands.spawn((
                                GmTile,
                                Sprite {
                                    image: tile.image.clone(),
                                    rect: Some(rect),
                                    color: tint,
                                    // A hair bigger, so no seams show between cells.
                                    custom_size: Some(Vec2::splat(cell + 0.5)),
                                    ..default()
                                },
                                Transform::from_xyz(at.x, at.y, Z_TILES + z)
                                    .with_rotation(wall_turn(turned)),
                            ));
                            if material.flow {
                                sprite.insert(Flowing {
                                    rest: rect.min,
                                    tile: UVec2::new(tile.width, tile.height),
                                });
                            }
                        }
                        if cell >= GRID_MIN_CELL
                            && let Some(region) =
                                transitions.texture(&mut images, pack, scene, pos, false)
                        {
                            commands.spawn((
                                GmTile,
                                Sprite {
                                    image: region.image,
                                    rect: Some(region.rect),
                                    color: tint,
                                    custom_size: Some(Vec2::splat(cell)),
                                    ..default()
                                },
                                Transform::from_xyz(at.x, at.y, Z_TILES + z + 0.005),
                            ));
                        }
                    }
                    if walls && c.kind == CellKind::Breach {
                        for piece in table_core::walls::breach_rubble(scene, pos) {
                            commands.spawn((
                                GmTile,
                                rubble_sprite(pack, Vec2::new(piece.width, piece.height) * cell),
                                Transform::from_xyz(
                                    at.x + piece.left * cell,
                                    at.y - piece.top * cell,
                                    Z_DOORS + z,
                                )
                                .with_rotation(Quat::from_rotation_z(0.25)),
                            ));
                        }
                    }
                    if walls
                        && let Some((size, offset, color)) =
                            opening_sprite(scene, pos, c.kind, cell)
                    {
                        commands.spawn((
                            GmTile,
                            Sprite::from_color(Color::srgba(0.0, 0.0, 0.0, 0.6), size + 2.0),
                            Transform::from_xyz(
                                at.x + offset.x,
                                at.y + offset.y,
                                Z_DOORS + z - 0.01,
                            ),
                        ));
                        // The GM sees a secret door in its own colour.
                        super::draw::opening_frame(
                            scene,
                            pos,
                            c.kind,
                            cell,
                            |delta, size, color, dz| {
                                commands.spawn((
                                    GmTile,
                                    Sprite::from_color(color, size),
                                    Transform::from_xyz(
                                        at.x + delta.x,
                                        at.y + delta.y,
                                        Z_DOORS + z + dz,
                                    ),
                                ));
                            },
                        );
                        let color = if matches!(c.kind, CellKind::Door { secret: true, .. }) {
                            SECRET_DOOR_COLOR
                        } else {
                            color
                        };
                        commands.spawn((
                            GmTile,
                            Sprite::from_color(color, size),
                            Transform::from_xyz(at.x + offset.x, at.y + offset.y, Z_DOORS + z),
                        ));
                    }
                }
            }
        }
    }
    if pack.is_some() {
        // Light and fog over either the tiles or the overview, one texel per cell.
        let lit = gm_view.layers.shows(Layer::Light);
        let fog = gm_view.layers.shows(Layer::Fog);
        if let Some(map) = light.gm.as_deref() {
            let handle = match &state.shade {
                Some((_, handle)) => handle.clone(),
                None => images.add(cell_image(scene)),
            };
            let fits = images
                .get(&handle)
                .is_some_and(|i| i.width() == grid.cols() && i.height() == grid.rows());
            if !fits {
                let _ = images.insert(&handle, cell_image(scene));
            }
            if let Some(mut image) = images.get_mut(&handle) {
                let mut shade = gm_shade(scene, map, lit, fog);
                for level in projection.lower_levels() {
                    let light = super::draw::floors::floor_light(&table, level);
                    let source = gm_shade(level, &light, lit, fog);
                    project_gm_pixels(&projection, level, &mut shade, &source, |pos, rgba| {
                        if projection.roof_at(pos) {
                            [0; 4]
                        } else {
                            rgba
                        }
                    });
                }
                image.data = Some(pixels(shade));
            }
            let shade = Sprite {
                image: handle.clone(),
                custom_size: Some(Vec2::new(w, h)),
                ..default()
            };
            let place = Transform::from_xyz(middle.x, middle.y, Z_SHADE);
            if let Some((entity, _)) = state.shade {
                commands
                    .entity(entity)
                    .insert((shade, place, Visibility::Inherited));
            } else {
                let entity = commands.spawn((shade, place)).id();
                state.shade = Some((entity, handle));
            }
        }
    } else if let Some((entity, _)) = state.shade {
        commands.entity(entity).insert(Visibility::Hidden);
    }
    if !rebuild_geometry {
        return;
    }
    // The grid.
    if gm_view.grid && cell >= GRID_MIN_CELL {
        let (vy0, vy1) = (top.max(view.top), (top + h).min(view.top + view.height));
        let (vx0, vx1) = (left.max(view.left), (left + w).min(view.left + view.width));
        for x in cx0..=cx1 {
            #[allow(clippy::cast_precision_loss)]
            let px = left + x as f32 * cell;
            let at = to_world(px, f32::midpoint(vy0, vy1));
            commands.spawn((
                GmTile,
                Sprite::from_color(GRID_LINE, Vec2::new(1.0, (vy1 - vy0).max(0.0))),
                Transform::from_xyz(at.x, at.y, Z_GRID),
            ));
        }
        for y in cy0..=cy1 {
            #[allow(clippy::cast_precision_loss)]
            let py = top + y as f32 * cell;
            let at = to_world(f32::midpoint(vx0, vx1), py);
            commands.spawn((
                GmTile,
                Sprite::from_color(GRID_LINE, Vec2::new((vx1 - vx0).max(0.0), 1.0)),
                Transform::from_xyz(at.x, at.y, Z_GRID),
            ));
        }
    }
    // What the table shows: a gold dashed frame, named in its corner.
    if gm_view.table_frame {
        let frame = table
            .session
            .viewport
            .shown(grid)
            .projected((cell, left, top));
        for r in dashed(frame, 2.0, 10.0, 6.0) {
            let at = to_world(r.x + r.w / 2.0, r.y + r.h / 2.0);
            commands.spawn((
                GmTile,
                Sprite::from_color(TABLE_FRAME, Vec2::new(r.w, r.h)),
                Transform::from_xyz(at.x, at.y, Z_FRAME),
            ));
        }
        let handle = table_handle(frame);
        let at = to_world(handle.x, handle.y);
        commands.spawn((
            GmTile,
            Sprite::from_color(
                Color::srgba(0.05, 0.045, 0.04, 0.85),
                Vec2::new(handle.w, handle.h),
            ),
            Anchor::TOP_LEFT,
            Transform::from_xyz(at.x, at.y, Z_FRAME + 0.01),
        ));
        let at = to_world(handle.x + 5.0, handle.y + handle.h / 2.0);
        commands.spawn((
            GmTile,
            Text2d::new(crate::tr!("▣ стол", "▣ table")),
            ui_font(11.0),
            TextColor(TABLE_FRAME),
            Anchor::CENTER_LEFT,
            Transform::from_xyz(at.x, at.y, Z_FRAME + 0.02),
        ));
    }
    let elapsed = started.elapsed();
    if elapsed > std::time::Duration::from_millis(75) {
        info!(
            ?elapsed,
            columns = cx1 - cx0,
            rows = cy1 - cy0,
            "Slow GM map rebuild"
        );
    }
}

fn project_gm_pixels(
    projection: &TavernView<'_>,
    level: &Scene,
    target: &mut [[u8; 4]],
    source: &[[u8; 4]],
    pixel: impl Fn(CellPos, [u8; 4]) -> [u8; 4],
) {
    let cols = level.grid().cols() as usize;
    for (index, (target, &rgba)) in target.iter_mut().zip(source).enumerate() {
        let pos = CellPos::new(
            u32::try_from(index % cols).unwrap_or_default(),
            u32::try_from(index / cols).unwrap_or_default(),
        );
        if projection.source_floor(pos) == level.active_floor() {
            *target = pixel(pos, rgba);
        }
    }
}

/// Draws one GM-only texture regardless of the number of lower-floor edges.
fn draw_floor_outline(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    scene: &Scene,
    view: &GmMapView,
    window: &Window,
    above: bool,
) {
    if scene.adjacent_floor(above).is_none() {
        return;
    }
    let grid = scene.grid();
    let (cell, left, top) = view.fit(grid);
    let (x0, y0, x1, y1) = view.visible(grid);
    let size = Vec2::new((x1 - x0) * cell, (y1 - y0) * cell);
    if size.x <= 0.0 || size.y <= 0.0 {
        return;
    }
    // Rasterize at window scale with a bounded texture even for a dense overview.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let texture_extent = |pixels: f32| pixels.ceil().clamp(1.0, 4096.0) as u32;
    let (width, height) = (texture_extent(size.x), texture_extent(size.y));
    let pitch = width as usize;
    let mut pixels = vec![0; pitch * height as usize * 4];
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let axis = |start: f32, end: f32, pixels: u32, value: f32| {
        let t = ((value - start) / (end - start)).clamp(0.0, 1.0);
        #[allow(clippy::cast_precision_loss)]
        let index = (t * pixels as f32) as u32;
        index.min(pixels - 1) as usize
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let edges = table_core::render::adjacent_wall_edges(
        scene,
        above,
        (x0 as u32).saturating_sub(1)..x1.ceil() as u32,
        (y0 as u32).saturating_sub(1)..y1.ceil() as u32,
    );
    for (start, end) in edges {
        #[allow(clippy::cast_precision_loss)]
        let (x, y, right, bottom) = (start.x as f32, start.y as f32, end.x as f32, end.y as f32);
        if right < x0 || bottom < y0 || x > x1 || y > y1 {
            continue;
        }
        let first = axis(y0, y1, height, y) * pitch + axis(x0, x1, width, x);
        let last = axis(y0, y1, height, bottom) * pitch + axis(x0, x1, width, right);
        let stride = if start.x == end.x { pitch } else { 1 };
        for (offset, index) in (first..=last).step_by(stride).enumerate() {
            if above && offset % 8 >= 4 {
                continue;
            }
            let color = if above {
                [255, 177, 80, 225]
            } else {
                [158, 212, 255, 200]
            };
            pixels[index * 4..index * 4 + 4].copy_from_slice(&color);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::nearest();
    let mut sprite = Sprite::from_image(images.add(image));
    sprite.custom_size = Some(size);
    let x = left + x0 * cell + (size.x - window.width()) / 2.0;
    let y = (window.height() - size.y) / 2.0 - top - y0 * cell;
    commands.spawn((
        GmTile,
        sprite,
        Transform::from_xyz(x, y, Z_GRID + if above { 0.02 } else { 0.01 }),
    ));
}

/// A see-through picture of the prop or effect the left button puts down, on the cell under
/// the mouse, turned as it will stand.
#[allow(clippy::too_many_arguments)]
pub(super) fn show_ghost(
    mut commands: Commands,
    table: Res<Table>,
    gm_view: Res<GmView>,
    pack: Option<Res<Pack>>,
    art: Option<Res<Art>>,
    menu: Res<GmMenu>,
    mut state: ResMut<GmMapState>,
    old: Query<Entity, With<GmGhost>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
) {
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let grid = table.session.scene.grid();
    let view = gm_map_view(window, &gm_view);
    let cell = window
        .cursor_position()
        .filter(|_| !menu.blocks_mouse())
        .and_then(|c| gm_view.edit_cell.or_else(|| view.cell_at(c.x, c.y, grid)));
    let carried = cell.and_then(|pos| table.session.carried_object_at(pos));
    let scatter = table.session.tools.mode() == Mode::PropScatter;
    let brush = scatter.then_some(table.session.brush);
    let key = format!(
        "{cell:?} {grid:?} {:?} {} {:?} {carried:?} {brush:?} {:?} {}x{}",
        table.session.placing,
        table.session.prop,
        table.session.rotation,
        gm_view.zoom,
        window.width(),
        window.height()
    );
    if state.ghost_for.as_ref() == Some(&key) && !(scatter && table.is_changed()) {
        return;
    }
    state.ghost_for = Some(key);
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let Some(pos) = cell else {
        return;
    };
    let (side, left, top) = view.fit(grid);
    let to_world = |x: f32, y: f32| Vec2::new(x - window.width() / 2.0, window.height() / 2.0 - y);
    let faint = Color::srgba(1.0, 1.0, 1.0, GHOST_ALPHA);
    if let Some(pack) = pack.as_deref() {
        let objects = if scatter {
            let cells = table_core::edit::brush_cells(grid, pos, table.session.brush);
            table_core::placement::undergrowth_at_density(
                &table.session.scene,
                &pack.def,
                &cells,
                table.session.tools.vegetation_density,
            )
        } else if table.session.placing == Some(Placing::Prop) {
            pack.def
                .props
                .get(table.session.prop)
                .map(|prop| prop.place(pos, table.session.rotation))
                .into_iter()
                .collect()
        } else {
            Vec::new()
        };
        for object in objects
            .iter()
            .map(table_core::placement::ghost)
            .chain(carried)
        {
            let Some(tile) = pack.props.get(&object.prop) else {
                continue;
            };
            let (dimensions, rotation, center) = super::draw::prop_sprite(&object, tile, side);
            let at = to_world(left + center.x, top + center.y);
            commands.spawn((
                GmGhost,
                Sprite {
                    image: tile.image.clone(),
                    custom_size: Some(dimensions),
                    color: faint,
                    ..default()
                },
                Transform::from_xyz(at.x, at.y, Z_GHOST).with_rotation(rotation),
            ));
        }
    }
    if let Some(Placing::Effect(kind)) = table.session.placing {
        let Some((image, aspect)) = art.as_deref().and_then(|a| a.0.get(&effect_look(kind))) else {
            return;
        };
        #[allow(clippy::cast_precision_loss)]
        let at = to_world(
            left + (pos.x as f32 + 0.5) * side,
            top + (pos.y as f32 + 0.5) * side,
        );
        // The aspect is height over width.
        let scale = side.min(side / aspect.max(0.01));
        let fit = Vec2::new(scale, aspect * scale);
        commands.spawn((
            GmGhost,
            Sprite {
                image: image.clone(),
                custom_size: Some(fit),
                color: faint,
                ..default()
            },
            Transform::from_xyz(at.x, at.y, Z_GHOST),
        ));
    }
}

/// Red over the cells where the last stroke could not put a wall, for a moment, and a red
/// frame round every prop that stands where its kind cannot.
#[allow(clippy::too_many_arguments)]
pub(super) fn show_refusals(
    mut commands: Commands,
    table: Res<Table>,
    gm_view: Res<GmView>,
    pack: Option<Res<Pack>>,
    time: Res<Time>,
    mut state: ResMut<GmMapState>,
    old: Query<Entity, With<GmRefusal>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
) {
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let flashing = time.elapsed_secs_f64() - table.session.refused.1 < super::editor::REFUSED_FLASH;
    let refused: &[CellPos] = if flashing {
        &table.session.refused.0
    } else {
        &[]
    };
    // Props that stand against the rules are framed in red in every editing tool.
    let misplaced = pack.as_deref().map_or_else(Vec::new, |p| {
        placement::misplaced(&table.session.scene, &p.def.props)
    });
    let key = format!(
        "{refused:?} {misplaced:?} {:?} {} {}x{}",
        gm_view.zoom,
        table.session.scene.objects().len(),
        window.width(),
        window.height()
    );
    if state.refusals_for.as_ref() == Some(&key) && !gm_view.is_changed() {
        return;
    }
    state.refusals_for = Some(key);
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let grid = table.session.scene.grid();
    let (side, left, top) = gm_map_view(window, &gm_view).fit(grid);
    let to_world = |x: f32, y: f32| Vec2::new(x - window.width() / 2.0, window.height() / 2.0 - y);
    #[allow(clippy::cast_precision_loss)]
    for c in refused {
        let at = to_world(
            left + (c.x as f32 + 0.5) * side,
            top + (c.y as f32 + 0.5) * side,
        );
        commands.spawn((
            GmRefusal,
            Sprite::from_color(REFUSED, Vec2::splat(side)),
            Transform::from_xyz(at.x, at.y, Z_GHOST + 0.1),
        ));
    }
    let line = (side / 12.0).max(2.0);
    for object in table
        .session
        .scene
        .objects()
        .iter()
        .filter(|o| misplaced.contains(&o.id))
    {
        let (w, h) = object.footprint();
        #[allow(clippy::cast_precision_loss)]
        let (x0, y0, x1, y1) = (
            left + object.pos.x as f32 * side,
            top + object.pos.y as f32 * side,
            left + (object.pos.x + w) as f32 * side,
            top + (object.pos.y + h) as f32 * side,
        );
        for (cx, cy, sw, sh) in [
            (f32::midpoint(x0, x1), y0, x1 - x0, line),
            (f32::midpoint(x0, x1), y1, x1 - x0, line),
            (x0, f32::midpoint(y0, y1), line, y1 - y0),
            (x1, f32::midpoint(y0, y1), line, y1 - y0),
        ] {
            let at = to_world(cx, cy);
            commands.spawn((
                GmRefusal,
                Sprite::from_color(MISPLACED, Vec2::new(sw, sh)),
                Transform::from_xyz(at.x, at.y, Z_GHOST + 0.1),
            ));
        }
    }
}
