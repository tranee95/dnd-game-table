//! Drawing the open scene on the table and in the GM map: the cell pictures, tiles, doors,
//! wall lines, props, note marks and grid lines.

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
    image.sampler = ImageSampler::nearest();
    image
}

pub(super) fn smooth_cell_image(scene: &Scene) -> Image {
    // One texel per cell, stretched with linear sampling: light fades between cells.
    let mut image = cell_image(scene);
    image.sampler = ImageSampler::linear();
    image
}

/// Size and turn of a prop's sprite: the picture keeps its proportions inside the prop's
/// cells, then turns with the prop.
pub(super) fn prop_sprite(object: &MapObject, tile: &Tile, cell: f32) -> (Vec2, Quat, Vec2) {
    #[allow(clippy::cast_precision_loss)]
    let (cells_w, cells_h) = (object.width as f32 * cell, object.height as f32 * cell);
    #[allow(clippy::cast_precision_loss)]
    let (img_w, img_h) = (tile.width.max(1) as f32, tile.height.max(1) as f32);
    let scale = (cells_w / img_w).min(cells_h / img_h);
    let size = Vec2::new(img_w * scale, img_h * scale);
    let turn = match object.rotation {
        Rotation::R0 => 0.0,
        Rotation::R90 => -std::f32::consts::FRAC_PI_2,
        Rotation::R180 => std::f32::consts::PI,
        Rotation::R270 => std::f32::consts::FRAC_PI_2,
    };
    let (w, h) = object.footprint();
    #[allow(clippy::cast_precision_loss)]
    let center = Vec2::new(
        (object.pos.x as f32 + w as f32 / 2.0) * cell,
        (object.pos.y as f32 + h as f32 / 2.0) * cell,
    );
    (size, Quat::from_rotation_z(turn), center)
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
    for (i, object) in table.session.scene.objects().iter().enumerate() {
        let Some(tile) = pack.props.get(&object.prop) else {
            continue;
        };
        let (size, turn, center) = prop_sprite(object, tile, cell);
        let (x, y) = (
            left + center.x - window.width() / 2.0,
            window.height() / 2.0 - (top + center.y),
        );
        if let Some(shadow) = pack.outlines.get(&object.prop) {
            commands.spawn((
                GmProp,
                Sprite {
                    image: shadow.image.clone(),
                    custom_size: Some(outline_size(size, tile, shadow)),
                    ..default()
                },
                Transform::from_xyz(x, y, -0.55).with_rotation(turn),
            ));
        }
        commands.spawn((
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
        light_cache.0 = Some(spells::light(&table));
    }
    let palette = Palette::default();
    if changes.pixels
        && let Some(light) = light_cache.0.as_ref()
    {
        if let Some(mut image) = images.get_mut(&table.map_image) {
            // The players see closed secret doors as wall.
            let seen = scene.table_view();
            image.data = Some(pixels(cell_colors(&seen, light, &palette, View::Table)));
        }
        if let Some(mut image) = images.get_mut(&table.gm_image) {
            image.data = Some(pixels(cell_colors(scene, light, &palette, View::Gm)));
        }
    }
    let textured = pack.is_some();
    if textured {
        if (changes.light || pack_changed)
            && let Some(light) = light_cache.0.as_ref()
            && let Some(mut image) = images.get_mut(&table.shade_image)
        {
            image.data = Some(pixels(light_shade(scene, light)));
        }
        if (changes.fog || pack_changed)
            && let Some(mut image) = images.get_mut(&table.fog_image)
        {
            image.data = Some(pixels(fog_cover(scene, &palette)));
        }
    }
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
        .is_some_and(|c| c.kind == CellKind::Wall)
}

/// Spawns one textured sprite per visible cell, plus door leaves. Only visible cells get a
/// sprite, so even a 1000×1000 scene costs about a screenful of sprites.
/// A door leaf with its dark outline: across the doorway when shut, along one side when open.
pub(super) fn spawn_door(
    commands: &mut Commands,
    scene: &Scene,
    pos: CellPos,
    open: bool,
    at: Vec2,
    cell: f32,
) {
    let (x, y, cx, cy) = (pos.x, pos.y, at.x, at.y);
    // A door in a wall running up and down is a vertical leaf, otherwise horizontal.
    let vertical = is_wall(scene, i64::from(x), i64::from(y) - 1)
        || is_wall(scene, i64::from(x), i64::from(y) + 1);
    let (long, thick) = (cell, cell * 0.22);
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
    // The leaf's outline, like the walls' and props' one.
    let [red, green, blue] = OUTLINE_RGB;
    commands.spawn((
        TileSprite,
        Sprite::from_color(
            Color::srgba_u8(red, green, blue, OUTLINE_ALPHA),
            size + Vec2::splat(2.0 * WALL_LINE * cell),
        ),
        Transform::from_xyz(cx + offset.x, cy + offset.y, Z_DOORS - 0.01),
        RenderLayers::layer(TABLE_LAYER),
    ));
    commands.spawn((
        TileSprite,
        Sprite::from_color(DOOR_COLOR, size),
        Transform::from_xyz(cx + offset.x, cy + offset.y, Z_DOORS),
        RenderLayers::layer(TABLE_LAYER),
    ));
}

/// Dark line along the walls on the table, so they stand out from the floor.
pub(super) fn spawn_wall_line(
    commands: &mut Commands,
    scene: &Scene,
    left: f32,
    top: f32,
    cell: f32,
) {
    let [red, green, blue] = OUTLINE_RGB;
    let line = Color::srgba_u8(red, green, blue, OUTLINE_ALPHA);
    for strip in wall_outline(scene, WALL_LINE) {
        commands.spawn((
            TileSprite,
            Sprite::from_color(line, Vec2::new(strip.width * cell, strip.height * cell)),
            Transform::from_xyz(
                left + (strip.left + strip.width / 2.0) * cell,
                -(top + (strip.top + strip.height / 2.0) * cell),
                Z_WALL_LINE,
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
) {
    if !redraw.0.tiles && !pack.as_ref().is_some_and(Res::is_changed) {
        return;
    }
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let Some(pack) = pack else {
        return;
    };
    // The players see closed secret doors as wall.
    let seen = table.session.scene.table_view();
    let scene = &seen;
    let grid = scene.grid();
    let (left, top, cell) = map_corner(&table);
    let shown = table.session.viewport.shown(grid);
    let src = pack.def.cell_px;
    for y in shown.first.y..(shown.first.y + shown.rows).min(grid.rows()) {
        for x in shown.first.x..(shown.first.x + shown.cols).min(grid.cols()) {
            let pos = CellPos::new(x, y);
            let Some(c) = scene.cell(pos) else { continue };
            let material = pack.def.material_for(c);
            let Some(tile) = pack.tiles.get(&material.id) else {
                continue;
            };
            let (sx, sy) = tile_offset(pos, src, tile.width, tile.height);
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
                Transform::from_xyz(cx, cy, Z_TILES),
                RenderLayers::layer(TABLE_LAYER),
            ));
            if material.flow {
                tile_sprite.insert(Flowing {
                    rest: rect.min,
                    tile: UVec2::new(tile.width, tile.height),
                });
            }
            if let CellKind::Door { open, .. } = c.kind {
                spawn_door(&mut commands, scene, pos, open, Vec2::new(cx, cy), cell);
            }
        }
    }
    spawn_wall_line(&mut commands, scene, left, top, cell);
    for (i, object) in scene.objects().iter().enumerate() {
        let Some(tile) = pack.props.get(&object.prop) else {
            continue;
        };
        let (size, turn, center) = prop_sprite(object, tile, cell);
        let (x, y) = (left + center.x, -(top + center.y));
        if let Some(shadow) = pack.outlines.get(&object.prop) {
            commands.spawn((
                TileSprite,
                Sprite {
                    image: shadow.image.clone(),
                    custom_size: Some(outline_size(size, tile, shadow)),
                    ..default()
                },
                Transform::from_xyz(x, y, Z_OUTLINES).with_rotation(turn),
                RenderLayers::layer(TABLE_LAYER),
            ));
        }
        commands.spawn((
            TileSprite,
            Sprite {
                image: tile.image.clone(),
                custom_size: Some(size),
                ..default()
            },
            Transform::from_xyz(x, y, Z_PROPS + prop_lift(i)).with_rotation(turn),
            RenderLayers::layer(TABLE_LAYER),
        ));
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
