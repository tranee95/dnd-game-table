//! Drawing the open scene on the table and in the GM map: the cell pictures, tiles, doors,
//! wall lines, props, note marks and grid lines.

#[path = "floors.rs"]
pub(super) mod floors;

#[path = "portal_motion.rs"]
pub(super) mod portal_motion;

use table_core::render::{RedrawChanges, RedrawState};

// These files were cut from `table.rs` and share its imports and constants.
#[allow(clippy::wildcard_imports)]
use super::*;

#[derive(Resource, Default)]
pub(super) struct MapRedraw(pub RedrawChanges);

pub(super) fn track_map_redraw(
    table: Res<Table>,
    mut state: Local<RedrawState>,
    mut redraw: ResMut<MapRedraw>,
) {
    let next = if table.is_changed() {
        state.update(&table.session)
    } else {
        RedrawChanges::default()
    };
    if redraw.0 != next {
        redraw.0 = next;
    }
}

#[derive(Component)]
pub(super) struct GridLine;

/// One textured cell (or door leaf) on the table, rebuilt when the view changes.
#[derive(Component)]
pub(super) struct TileSprite;

/// A cell of flowing water: its texture drifts from the corner it shows at rest.
#[derive(Component)]
pub(super) struct Flowing {
    pub(super) rest: Vec2,
    pub(super) tile: UVec2,
}

/// Moves the texture of flowing cells. Tiles repeat, so the drift never shows a seam.
pub(super) fn flow_water(time: Res<Time>, mut cells: Query<(&Flowing, &mut Sprite)>) {
    let t = effect_clock(time.elapsed_secs_f64());
    for (flow, mut sprite) in &mut cells {
        let (dx, dy) = flow_offset(t, flow.tile.x, flow.tile.y);
        if let Some(rect) = sprite.rect.as_mut() {
            #[allow(clippy::cast_precision_loss)]
            let corner = flow.rest + Vec2::new(dx as f32, dy as f32);
            let size = rect.size();
            *rect = Rect::from_corners(corner, corner + size);
        }
    }
}

/// A prop drawn in the GM map preview.
#[derive(Component)]
pub(super) struct GmProp;

pub(super) fn cell_image(scene: &Scene) -> Image {
    // One texel per cell, scaled up with nearest sampling: cells stay crisp.
    let mut image = Image::new_fill(
        Extent3d {
            width: scene.grid().cols(),
            height: scene.grid().rows(),
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.label = Some("dnd_map_cells");
    image.sampler = ImageSampler::nearest();
    image
}

pub(super) fn smooth_cell_image(scene: &Scene) -> Image {
    // One texel per cell, stretched with linear sampling: light fades between cells.
    let mut image = cell_image(scene);
    image.texture_descriptor.label = Some("dnd_table_light_shade");
    image.sampler = ImageSampler::linear();
    image
}

/// Size and turn of a prop's sprite: the picture keeps its proportions inside the prop's
/// cells, then turns with the prop.
pub(super) fn prop_sprite(object: &MapObject, tile: &Tile, cell: f32) -> (Vec2, Quat, Vec2) {
    let (size, center) =
        table_core::preview::prop_picture_placement(object, tile.width, tile.height);
    let turn = match object.rotation {
        Rotation::R0 => 0.0,
        Rotation::R90 => -std::f32::consts::FRAC_PI_2,
        Rotation::R180 => std::f32::consts::PI,
        Rotation::R270 => std::f32::consts::FRAC_PI_2,
    };
    (
        Vec2::from_array(size) * cell,
        Quat::from_rotation_z(turn),
        Vec2::from_array(center) * cell,
    )
}

/// A prop placed later lies on top of earlier ones.
pub(super) fn prop_lift(index: usize) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let lift = index.min(10_000) as f32 * 1e-6;
    lift
}

/// Size of a prop's outline sprite: the outline picture at the same scale as the prop's.
pub(super) fn outline_size(prop_size: Vec2, tile: &Tile, outline: &Tile) -> Vec2 {
    #[allow(clippy::cast_precision_loss)]
    let scale = prop_size.x / tile.width.max(1) as f32;
    #[allow(clippy::cast_precision_loss)]
    Vec2::new(outline.width as f32 * scale, outline.height as f32 * scale)
}

/// The GM's notes as small marks in the top-right corner of their cells, on the GM map
/// only: the table never shows them.
pub(super) fn spawn_note_marks(
    commands: &mut Commands,
    scene: &Scene,
    window: &Window,
    (cell, left, top): (f32, f32, f32),
) {
    let side = (cell * 0.36).clamp(6.0, 16.0);
    for note in scene.notes() {
        #[allow(clippy::cast_precision_loss)]
        let (x, y) = (
            left + (note.pos.x as f32 + 1.0) * cell - side * 0.7,
            top + note.pos.y as f32 * cell + side * 0.7,
        );
        let at = Vec2::new(x - window.width() / 2.0, window.height() / 2.0 - y);
        commands.spawn((
            GmProp,
            Sprite::from_color(NOTE_EDGE, Vec2::splat(side + 3.0)),
            Transform::from_xyz(at.x, at.y, -0.3),
        ));
        commands.spawn((
            GmProp,
            Sprite::from_color(NOTE_COLOR, Vec2::splat(side)),
            Transform::from_xyz(at.x, at.y, -0.29),
        ));
    }
}

/// Props in the GM map preview, so the GM sees what stands where.
#[allow(clippy::too_many_arguments)]
pub(super) fn redraw_gm_props(
    gm_view: Res<GmView>,
    mut commands: Commands,
    table: Res<Table>,
    pack: Option<Res<Pack>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    old: Query<Entity, With<GmProp>>,
    redraw: Res<MapRedraw>,
    mut size: Local<Option<(u32, u32)>>,
) {
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let dimensions = (window.width().to_bits(), window.height().to_bits());
    let pack_changed = pack.as_ref().is_some_and(Res::is_changed);
    if !redraw.0.gm_props && !gm_view.is_changed() && !pack_changed && *size == Some(dimensions) {
        return;
    }
    *size = Some(dimensions);
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let (cell, left, top) = gm_map_view(window, &gm_view).fit(table.session.scene.grid());
    spawn_note_marks(
        &mut commands,
        &table.session.scene,
        window,
        (cell, left, top),
    );
    let Some(pack) = pack.filter(|_| gm_view.layers.shows(table_core::layers::Layer::Props)) else {
        return;
    };
    let scene = &table.session.scene;
    let stairs: Vec<_> = scene.projected_stair_pictures().collect();
    for (i, object) in scene.objects().iter().chain(&stairs).enumerate() {
        let Some(tile) = pack.props.get(&object.prop) else {
            continue;
        };
        let (size, turn, center) = prop_sprite(object, tile, cell);
        let portal = pack
            .def
            .prop(&object.prop)
            .is_some_and(|p| p.category == "portal");
        let (x, y) = (
            left + center.x - window.width() / 2.0,
            window.height() / 2.0 - (top + center.y),
        );
        if let Some(shadow) = pack.outlines.get(&object.prop) {
            let mut sprite = commands.spawn((
                GmProp,
                Sprite {
                    image: shadow.image.clone(),
                    custom_size: Some(outline_size(size, tile, shadow)),
                    ..default()
                },
                Transform::from_xyz(x, y, -0.55).with_rotation(turn),
            ));
            portal_motion::mark(&mut sprite, portal, turn);
        }
        let mut sprite = commands.spawn((
            GmProp,
            Sprite {
                image: tile.image.clone(),
                custom_size: Some(size),
                ..default()
            },
            Transform::from_xyz(
                left + center.x - window.width() / 2.0,
                window.height() / 2.0 - (top + center.y),
                -0.5 + prop_lift(i),
            )
            .with_rotation(turn),
        ));
        portal_motion::mark(&mut sprite, portal, turn);
    }
}

pub(super) fn pixels(colors: Vec<[u8; 4]>) -> Vec<u8> {
    colors.into_iter().flatten().collect()
}

/// Refreshes the light cache, pixels and table geometry independently.
pub(super) fn redraw_map(
    table: Res<Table>,
    mut light_cache: ResMut<living::LightCache>,
    pack: Option<Res<Pack>>,
    mut images: ResMut<Assets<Image>>,
    mut sprites: Query<(&mut Sprite, &mut Transform, &mut Visibility)>,
    redraw: Res<MapRedraw>,
) {
    let changes = redraw.0;
    let pack_changed = pack.as_ref().is_some_and(Res::is_changed);
    let scene = &table.session.scene;
    let grid = scene.grid();
    if changes.viewport
        && images
            .get(&table.map_image)
            .is_some_and(|image| image.width() != grid.cols() || image.height() != grid.rows())
    {
        for handle in [&table.map_image, &table.gm_image, &table.fog_image] {
            let _ = images.insert(handle, cell_image(scene));
        }
        let _ = images.insert(&table.shade_image, smooth_cell_image(scene));
    }
    if changes.light {
        light_cache.gm = Some(std::sync::Arc::new(spells::light(&table)));
    }
    let palette = Palette::default();
    let single = scene.floors().len() == 1;
    let table_light_changed = changes.table_light || (single && changes.light);
    if table_light_changed {
        light_cache.table = match table.session.table_scene() {
            std::borrow::Cow::Borrowed(_) => light_cache.gm.clone(),
            std::borrow::Cow::Owned(public) => {
                Some(std::sync::Arc::new(floors::floor_light(&table, &public)))
            }
        };
    }
    let shade_changed = changes.table_floors || table_light_changed || pack_changed;
    let fog_changed = changes.table_floors || (single && changes.fog) || pack_changed;
    if (shade_changed || fog_changed)
        && let Some(light) = light_cache.table.as_deref()
    {
        floors::update_table_pixels(
            &table,
            pack.is_some(),
            &mut images,
            light,
            (shade_changed, fog_changed),
        );
    }
    if changes.pixels
        && let Some(light) = light_cache.gm.as_deref()
        && let Some(mut image) = images.get_mut(&table.gm_image)
    {
        image.data = Some(pixels(cell_colors(scene, light, &palette, View::Gm)));
    }
    let textured = pack.is_some();

    if !changes.viewport && !pack_changed {
        return;
    }
    let (left, top, cell) = map_corner(&table);
    #[allow(clippy::cast_precision_loss)]
    let (w, h) = (grid.cols() as f32 * cell, grid.rows() as f32 * cell);
    for (entity, z, shown) in [
        (table.map, Z_MAP, !textured),
        (table.shade, Z_SHADE, textured),
        (table.fog, Z_FOG, textured),
    ] {
        if let Ok((mut sprite, mut transform, mut visibility)) = sprites.get_mut(entity) {
            sprite.custom_size = Some(Vec2::new(w, h));
            *transform = Transform::from_xyz(left + w / 2.0, -(top + h / 2.0), z);
            *visibility = if shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
    }
}

/// Top-left corner of cell (0, 0) on the table and the cell size, in table pixels.
pub(super) fn map_corner(table: &Table) -> (f32, f32, f32) {
    let v = &table.session.viewport;
    let grid = table.session.scene.grid();
    let cell = v.calibration().cell_px();
    let (ox, oy) = v.origin_px(grid);
    #[allow(clippy::cast_precision_loss)]
    (
        ox as f32 - (v.pan().x * cell) as f32,
        oy as f32 - (v.pan().y * cell) as f32,
        cell as f32,
    )
}

pub(super) fn is_wall(scene: &Scene, x: i64, y: i64) -> bool {
    let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
        return false;
    };
    scene
        .cell(CellPos::new(x, y))
        .is_some_and(|c| c.kind.is_partition())
}

pub(super) const GATE_COLOR: Color = Color::srgb(0.39, 0.41, 0.43);
pub(super) const WINDOW_COLOR: Color = Color::srgba(0.45, 0.81, 0.92, 0.85);
pub(super) fn rubble_sprite(pack: &Pack, size: Vec2) -> Sprite {
    pack.props.get("rocks_stone").map_or_else(
        || Sprite::from_color(Color::srgb(0.47, 0.40, 0.32), size),
        |tile| Sprite {
            image: tile.image.clone(),
            custom_size: Some(size),
            ..default()
        },
    )
}

/// Shared door, gate and window shape for both windows.
pub(super) fn opening_sprite(
    scene: &Scene,
    pos: CellPos,
    kind: CellKind,
    cell: f32,
) -> Option<(Vec2, Vec2, Color)> {
    if let CellKind::GateLeaf { open, toward } = kind {
        use table_core::scene::GateSide::{East, North, South, West};
        let vertical = matches!(toward, North | South);
        let thick = cell * 0.18;
        if !open {
            let size = if vertical {
                Vec2::new(thick, cell)
            } else {
                Vec2::new(cell, thick)
            };
            return Some((size, Vec2::ZERO, GATE_COLOR));
        }
        // The two leaves pivot on opposite outer posts of the opening.
        let hinge = match toward {
            East => Vec2::NEG_X,
            West => Vec2::X,
            North => Vec2::NEG_Y,
            South => Vec2::Y,
        };
        let size = if vertical {
            Vec2::new(cell * 0.82, thick)
        } else {
            Vec2::new(thick, cell * 0.82)
        };
        return Some((size, hinge * (cell - thick) / 2.0, GATE_COLOR));
    }
    let (open, fraction, color) = match kind {
        CellKind::Door { open, .. } => (open, 0.22, DOOR_COLOR),
        CellKind::Gate { open } => (open, 0.34, GATE_COLOR),
        CellKind::Window => (false, 0.11, WINDOW_COLOR),
        _ => return None,
    };
    let (x, y) = (pos.x, pos.y);
    let vertical = scene
        .wall_geometry()
        .get(&pos)
        .and_then(|detail| detail.opening)
        .map_or_else(
            || {
                is_wall(scene, i64::from(x), i64::from(y) - 1)
                    || is_wall(scene, i64::from(x), i64::from(y) + 1)
            },
            |opening| opening.axis == table_core::walls::WallAxis::Vertical,
        );
    let (long, thick) = (cell, cell * fraction);
    let (size, offset) = match (vertical, open) {
        (true, false) => (Vec2::new(thick, long), Vec2::ZERO),
        (false, false) => (Vec2::new(long, thick), Vec2::ZERO),
        // Open: the leaf swings to lie along one side of the doorway.
        (true, true) => (
            Vec2::new(long, thick * 0.6),
            Vec2::new(0.0, (cell - thick * 0.6) / 2.0),
        ),
        (false, true) => (
            Vec2::new(thick * 0.6, long),
            Vec2::new(-(cell - thick * 0.6) / 2.0, 0.0),
        ),
    };
    Some((size, offset, color))
}

/// Frame ends sit against the masonry. Paired leaves have a post only on
/// their outside edge, keeping the centre of an open gate clear.
pub(super) fn opening_frame(
    scene: &Scene,
    pos: CellPos,
    kind: CellKind,
    cell: f32,
    mut draw: impl FnMut(Vec2, Vec2, Color, f32),
) {
    use table_core::scene::GateSide::{East, North, South, West};
    let Some(axis) = scene
        .wall_geometry()
        .get(&pos)
        .and_then(|d| d.opening)
        .map(|o| o.axis)
    else {
        return;
    };
    let orient = |along: f32, across: f32| {
        if axis == table_core::walls::WallAxis::Horizontal {
            Vec2::new(along, across) * cell
        } else {
            Vec2::new(across, -along) * cell
        }
    };
    let ends: &[f32] = match kind {
        CellKind::GateLeaf {
            toward: East | South,
            ..
        } => &[-1.0],
        CellKind::GateLeaf {
            toward: West | North,
            ..
        } => &[1.0],
        _ => &[-1.0, 1.0],
    };
    for &end in ends {
        let at = orient(0.445 * end, 0.0);
        draw(
            at,
            orient(0.11, 0.7).abs(),
            Color::srgb(0.16, 0.105, 0.065),
            0.001,
        );
        draw(
            at,
            orient(0.055, 0.59).abs(),
            Color::srgb(0.73, 0.55, 0.32),
            0.002,
        );
    }
    if kind == CellKind::Window {
        for offset in [-0.2, 0.2] {
            draw(
                orient(offset, 0.0),
                orient(0.04, 0.23).abs(),
                Color::srgb(0.23, 0.18, 0.14),
                0.002,
            );
        }
    }
}

fn spawn_opening(
    commands: &mut Commands,
    scene: &Scene,
    pos: CellPos,
    kind: CellKind,
    at: Vec2,
    cell: f32,
    depth: f32,
) {
    let Some((size, offset, color)) = opening_sprite(scene, pos, kind, cell) else {
        return;
    };
    opening_frame(scene, pos, kind, cell, |delta, size, color, z| {
        commands.spawn((
            TileSprite,
            Sprite::from_color(color, size),
            Transform::from_translation((at + delta).extend(Z_DOORS + depth + z)),
            RenderLayers::layer(TABLE_LAYER),
        ));
    });
    let at = at + offset;
    // The leaf's outline, like the walls' and props' one.
    let [red, green, blue] = OUTLINE_RGB;
    commands.spawn((
        TileSprite,
        Sprite::from_color(
            Color::srgba_u8(red, green, blue, OUTLINE_ALPHA),
            size + Vec2::splat(2.0 * WALL_LINE * cell),
        ),
        Transform::from_translation(at.extend(Z_DOORS - 0.01 + depth)),
        RenderLayers::layer(TABLE_LAYER),
    ));
    commands.spawn((
        TileSprite,
        Sprite::from_color(color, size),
        Transform::from_translation(at.extend(Z_DOORS + depth)),
        RenderLayers::layer(TABLE_LAYER),
    ));
}

/// Dark line along the walls on the table, so they stand out from the floor.
fn spawn_wall_line(
    commands: &mut Commands,
    scene: &Scene,
    left: f32,
    top: f32,
    cell: f32,
    depth: f32,
    visible: impl Fn(CellPos) -> bool,
) {
    let [red, green, blue] = OUTLINE_RGB;
    let line = Color::srgba_u8(red, green, blue, OUTLINE_ALPHA);
    for strip in wall_outline_visible(scene, WALL_LINE, visible) {
        commands.spawn((
            TileSprite,
            Sprite::from_color(line, Vec2::new(strip.width * cell, strip.height * cell)),
            Transform::from_xyz(
                left + (strip.left + strip.width / 2.0) * cell,
                -(top + (strip.top + strip.height / 2.0) * cell),
                Z_WALL_LINE + depth,
            ),
            RenderLayers::layer(TABLE_LAYER),
        ));
    }
}

pub(super) fn redraw_tiles(
    mut commands: Commands,
    table: Res<Table>,
    pack: Option<Res<Pack>>,
    old: Query<Entity, With<TileSprite>>,
    redraw: Res<MapRedraw>,
    mut images: ResMut<Assets<Image>>,
    mut roofs: Local<super::roof::Tiles>,
) {
    let dirty = redraw.0.table_floors
        || redraw.0.viewport
        || (table.session.scene.floors().len() == 1 && redraw.0.tiles)
        || pack.as_ref().is_some_and(Res::is_changed);
    if !dirty {
        return;
    }
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let Some(pack) = pack else {
        return;
    };
    let public = table.session.table_scene();
    let view = table_core::render::TavernView::new(&public, table.session.table_floor());
    #[allow(clippy::cast_precision_loss)]
    for (index, lower) in view.lower_levels().enumerate() {
        let depth = floors::LOWER_DEPTH * (1 + index) as f32;
        let visible = |pos| {
            view.source_floor(pos) == lower.active_floor()
                && !view.roof_at(pos)
                && lower.fog().is_revealed(lower.grid(), pos)
        };
        draw_floor_tiles(
            &mut commands,
            &table,
            &pack,
            lower,
            visible,
            |_| true,
            Some(&visible),
            depth,
        );
        floors::spawn_lower_shade(&mut commands, &mut images, &table, lower, &view, depth);
    }
    spawn_roofs(&mut commands, &mut images, &mut roofs, &table, &view, &pack);
    draw_floor_tiles(
        &mut commands,
        &table,
        &pack,
        view.active(),
        |pos| view.draw_active_tile(pos),
        |object| view.show_active_object(object),
        None,
        0.0,
    );
}

#[allow(clippy::cast_precision_loss)]
fn spawn_roofs(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    roofs: &mut super::roof::Tiles,
    table: &Table,
    view: &table_core::render::TavernView<'_>,
    pack: &Pack,
) {
    let scene = view.active();
    let grid = scene.grid();
    let shown = table.session.viewport.shown(grid);
    let (left, top, cell) = map_corner(table);
    let footprints: std::collections::HashMap<_, _> = view
        .lower_levels()
        .map(|level| {
            (
                level.active_floor(),
                view.roof_footprint(level.active_floor()),
            )
        })
        .collect();
    for y in shown.first.y..(shown.first.y + shown.rows).min(grid.rows()) {
        for x in shown.first.x..(shown.first.x + shown.cols).min(grid.cols()) {
            let pos = CellPos::new(x, y);
            if !view.lower_revealed(pos) {
                continue;
            }
            let Some(source) = view
                .lower_levels()
                .find(|level| level.active_floor() == view.source_floor(pos))
            else {
                continue;
            };
            let floor = source.active_floor();
            let roof = &footprints[&floor];
            let Some((tile, patch)) =
                table_core::render::RoofTile::paint_at(source, roof, pos, |p| {
                    view.source_floor(p) == floor && view.lower_revealed(p)
                })
            else {
                continue;
            };
            let x = left + (x as f32 + 0.5) * cell;
            let y = -(top + (y as f32 + 0.5) * cell);
            let z = Z_FOG + floors::LOWER_DEPTH + 0.001;
            let factor = view.brightness(floor);
            if let Some(ground) =
                super::roof::ground(tile, pack, cell, Color::srgb_u8(factor, factor, factor))
            {
                commands.spawn((
                    TileSprite,
                    ground,
                    Transform::from_xyz(x, y, z - 0.0005),
                    RenderLayers::layer(TABLE_LAYER),
                ));
            }
            commands.spawn((
                TileSprite,
                roofs.sprite(
                    images,
                    pack,
                    source.roof_material(tile.source),
                    tile,
                    patch,
                    cell,
                ),
                Transform::from_xyz(x, y, z),
                RenderLayers::layer(TABLE_LAYER),
            ));
        }
    }
}

#[allow(clippy::too_many_lines, clippy::too_many_arguments)]
fn draw_floor_tiles(
    commands: &mut Commands,
    table: &Table,
    pack: &Pack,
    scene: &Scene,
    draw_cell: impl Fn(CellPos) -> bool,
    draw_object: impl Fn(&MapObject) -> bool,
    clip: Option<&dyn Fn(CellPos) -> bool>,
    depth: f32,
) {
    let grid = scene.grid();
    let (left, top, cell) = map_corner(table);
    let shown = table.session.viewport.shown(grid);
    let src = pack.def.cell_px;
    for y in shown.first.y..(shown.first.y + shown.rows).min(grid.rows()) {
        for x in shown.first.x..(shown.first.x + shown.cols).min(grid.cols()) {
            let pos = CellPos::new(x, y);
            let Some(c) = scene.terrain_cell(pos).filter(|_| draw_cell(pos)) else {
                continue;
            };
            let material = pack.def.material_for(c);
            let Some(tile) = pack.tiles.get(&material.id) else {
                continue;
            };
            let (sample, turned) = table_core::walls::wall_sample(scene, pos, c.kind);
            let (sx, sy) = tile_offset(sample, src, tile.width, tile.height);
            #[allow(clippy::cast_precision_loss)]
            let (cx, cy) = (
                left + (x as f32 + 0.5) * cell,
                -(top + (y as f32 + 0.5) * cell),
            );
            #[allow(clippy::cast_precision_loss)]
            let rect = Rect::new(sx as f32, sy as f32, (sx + src) as f32, (sy + src) as f32);
            let mut tile_sprite = commands.spawn((
                TileSprite,
                Sprite {
                    image: tile.image.clone(),
                    rect: Some(rect),
                    custom_size: Some(Vec2::splat(cell)),
                    ..default()
                },
                Transform::from_xyz(cx, cy, Z_TILES + depth).with_rotation(wall_turn(turned)),
                RenderLayers::layer(TABLE_LAYER),
            ));
            if material.flow {
                tile_sprite.insert(Flowing {
                    rest: rect.min,
                    tile: UVec2::new(tile.width, tile.height),
                });
            }
            if c.kind == CellKind::Breach {
                for piece in table_core::walls::breach_rubble(scene, pos) {
                    commands.spawn((
                        TileSprite,
                        rubble_sprite(pack, Vec2::new(piece.width, piece.height) * cell),
                        Transform::from_xyz(
                            cx + piece.left * cell,
                            cy - piece.top * cell,
                            Z_DOORS + depth,
                        )
                        .with_rotation(Quat::from_rotation_z(0.25)),
                        RenderLayers::layer(TABLE_LAYER),
                    ));
                }
            } else if let Some(actual) = scene.cell(pos) {
                spawn_opening(
                    commands,
                    scene,
                    pos,
                    actual.kind,
                    Vec2::new(cx, cy),
                    cell,
                    depth,
                );
            }
        }
    }
    spawn_wall_line(commands, scene, left, top, cell, depth, draw_cell);
    let stairs: Vec<_> = scene.projected_stair_pictures().collect();
    let stair_visible =
        |pos| scene.fog().is_revealed(grid, pos) && clip.is_none_or(|visible| visible(pos));
    for (i, object) in scene.objects().iter().chain(&stairs).enumerate() {
        let projected = i >= scene.objects().len();
        if !projected && !draw_object(object) {
            continue;
        }
        let Some(tile) = pack.props.get(&object.prop) else {
            continue;
        };
        let (size, turn, center) = prop_sprite(object, tile, cell);
        let portal = pack
            .def
            .prop(&object.prop)
            .is_some_and(|p| p.category == "portal");
        let (x, y) = (left + center.x, -(top + center.y));
        let layers = pack
            .outlines
            .get(&object.prop)
            .map(|shadow| (shadow, outline_size(size, tile, shadow), Z_OUTLINES))
            .into_iter()
            .chain([(tile, size, Z_PROPS + prop_lift(i))]);
        for (image, size, z) in layers {
            let layer = PropLayer {
                gm_tint: None,
                image,
                size,
                turn,
                at: Vec2::new(x, y),
                z: z + depth,
                portal,
            };
            if let Some(visible) = if projected {
                Some(&stair_visible as &dyn Fn(CellPos) -> bool)
            } else {
                clip
            } {
                layer.spawn_clipped(commands, Vec2::new(left, -top), cell, scene.grid(), visible);
            } else {
                let mut entity = layer.spawn(commands, None, size, layer.at);
                portal_motion::mark(&mut entity, portal, turn);
            }
        }
    }
}

pub(super) struct PropLayer<'a> {
    pub(super) image: &'a Tile,
    pub(super) portal: bool,
    pub(super) gm_tint: Option<Color>,
    pub(super) size: Vec2,
    pub(super) turn: Quat,
    pub(super) at: Vec2,
    pub(super) z: f32,
}

impl PropLayer<'_> {
    fn spawn<'w>(
        &self,
        commands: &'w mut Commands,
        rect: Option<Rect>,
        size: Vec2,
        at: Vec2,
    ) -> bevy::ecs::system::EntityCommands<'w> {
        let mut entity = commands.spawn((
            Sprite {
                image: self.image.image.clone(),
                rect,
                color: self.gm_tint.unwrap_or(Color::WHITE),
                custom_size: Some(size),
                ..default()
            },
            Transform::from_translation(at.extend(self.z)).with_rotation(self.turn),
        ));
        if self.gm_tint.is_some() {
            entity.insert(super::map_view::GmTile);
        } else {
            entity.insert((TileSprite, RenderLayers::layer(TABLE_LAYER)));
        }
        entity
    }

    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    pub(super) fn spawn_clipped(
        &self,
        commands: &mut Commands,
        origin: Vec2,
        cell: f32,
        grid: table_core::grid::GridSize,
        visible: &dyn Fn(CellPos) -> bool,
    ) {
        let half = (self.turn * self.size.extend(0.0)).truncate().abs() * 0.5;
        // Keep intact pictures as one sprite. A rotating portal can sweep a larger
        // area than its resting footprint, so check its entire sweep before animating.
        let extent = if self.portal {
            Vec2::splat(self.size.length() * 0.5)
        } else {
            half
        };
        let center = (self.at - origin) * Vec2::new(1.0, -1.0) / cell;
        let min = (center - extent / cell).floor();
        let max = (center + extent / cell).ceil();
        if min.x >= 0.0
            && min.y >= 0.0
            && max.x <= grid.cols() as f32
            && max.y <= grid.rows() as f32
            && (min.y as u32..max.y as u32)
                .all(|y| (min.x as u32..max.x as u32).all(|x| visible(CellPos::new(x, y))))
        {
            let mut entity = self.spawn(commands, None, self.size, self.at);
            portal_motion::mark(&mut entity, self.portal, self.turn);
            return;
        }
        let top_left = self.at - Vec2::new(half.x, -half.y);
        let map_start = (top_left - origin) * Vec2::new(1.0, -1.0) / cell;
        let map_end = map_start + 2.0 * half / cell;
        let scale = Vec2::new(self.image.width as f32, self.image.height as f32) / self.size;
        let to_image = |point: Vec2| {
            let offset = (self.turn.inverse() * (point - self.at).extend(0.0)).truncate();
            (offset * Vec2::new(1.0, -1.0) + self.size * 0.5) * scale
        };
        for y in (map_start.y.floor() as u32)..(map_end.y.ceil() as u32).min(grid.rows()) {
            for x in (map_start.x.floor() as u32)..(map_end.x.ceil() as u32).min(grid.cols()) {
                if !visible(CellPos::new(x, y)) {
                    continue;
                }
                let tile_top = origin + Vec2::new(x as f32, -(y as f32)) * cell;
                let a = Vec2::new(tile_top.x.max(top_left.x), tile_top.y.min(top_left.y));
                let b = Vec2::new(
                    (tile_top.x + cell).min(self.at.x + half.x),
                    (tile_top.y - cell).max(self.at.y - half.y),
                );
                if b.x <= a.x || a.y <= b.y {
                    continue;
                }
                let rect = Rect::from_corners(to_image(a), to_image(b));
                self.spawn(commands, Some(rect), rect.size() / scale, (a + b) * 0.5);
            }
        }
    }
}

pub(super) fn wall_turn(turned: bool) -> Quat {
    if turned {
        Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2)
    } else {
        Quat::IDENTITY
    }
}

pub(super) fn redraw_grid(
    mut commands: Commands,
    table: Res<Table>,
    lines: Query<Entity, With<GridLine>>,
    redraw: Res<MapRedraw>,
) {
    if !redraw.0.grid {
        return;
    }
    for entity in &lines {
        commands.entity(entity).despawn();
    }
    for rect in table
        .session
        .viewport
        .grid_lines(table.session.scene.grid())
        .rects()
    {
        #[allow(clippy::cast_precision_loss)]
        let (x, y, w, h) = (
            rect.x as f32,
            rect.y as f32,
            rect.width as f32,
            rect.height as f32,
        );
        commands.spawn((
            GridLine,
            Sprite::from_color(GRID_COLOR, Vec2::new(w, h)),
            Transform::from_xyz(x + w / 2.0, -(y + h / 2.0), 0.0),
            RenderLayers::layer(TABLE_LAYER),
        ));
    }
}
