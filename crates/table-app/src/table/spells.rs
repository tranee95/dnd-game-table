//! Spells on the map. The GM picks one from the «Заклинания» menu; the area follows the mouse
//! on the GM map, a click puts it on the map and the table. A cone or a line takes two
//! clicks: where it starts, then where it points. Which cells it covers comes from
//! `table-core`; this only aims, draws and lets the areas glow.
//!
//! Spells are not part of the scene: they are never saved and dissipate when the GM leaves.

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use table_core::grid::CellPos;
use table_core::light::LightMap;
use table_core::menu::Placing;
use table_core::spells::{
    Area, Burst, Cast, Lasting, PlacedSpell, Point, SPELLS, angle_to, covered, snap_origin,
    with_casts,
};

use super::gm_menu::GmMenu;
use super::{GmView, TABLE_LAYER, Table, gm_map_view, map_corner};

/// Above the light, under the fog: players see a spell only where the fog is open.
const Z_TABLE: f32 = -0.45;
/// Over the GM map and its props, under the note marks.
const Z_GM: f32 = -0.35;
const ALPHA: f32 = 0.45;

/// How strongly a spell tints its cells: darkness nearly hides the floor, a wall of force
/// only shimmers, fire leaves most of the work to its flames.
const fn alpha(lasting: Lasting) -> f32 {
    match lasting {
        Lasting::Instant | Lasting::Area => ALPHA,
        Lasting::Darkness => 0.82,
        Lasting::Fire => 0.35,
        Lasting::Force => 0.22,
        Lasting::Cloud => 0.6,
    }
}

/// How fast and how far the tint breathes.
const fn breath(lasting: Lasting) -> (f32, f32) {
    match lasting {
        Lasting::Instant | Lasting::Area => (2.2, 0.2),
        Lasting::Darkness => (0.7, 0.08),
        Lasting::Fire => (9.0, 0.3),
        Lasting::Force => (3.5, 0.45),
        Lasting::Cloud => (0.9, 0.12),
    }
}

/// How a placed spell flashes as it is cast.
pub(super) fn burst(spell: usize) -> Burst {
    SPELLS.get(spell).map_or(Burst::None, |s| s.burst)
}

/// What a placed spell leaves on the map.
pub(super) fn lasting(spell: usize) -> Lasting {
    SPELLS.get(spell).map_or(Lasting::Instant, |s| s.lasting)
}

/// The spells on the map as the rules see them.
pub(super) fn casts(table: &Table) -> Vec<Cast<'_>> {
    floor_casts(&table.session.spells)
}

pub(super) fn floor_casts(spells: &[PlacedSpell]) -> Vec<Cast<'_>> {
    spells
        .iter()
        .map(|s| Cast {
            lasting: lasting(s.spell),
            cells: &s.cells,
        })
        .collect()
}

/// Light of the map with its spells: darkness, and walls of fire that hide and burn.
pub(super) fn light(table: &Table) -> LightMap {
    super::draw::floors::floor_light(table, &table.session.scene)
}
const PREVIEW_ALPHA: f32 = 0.3;

/// Where the spell being placed would go now.
#[derive(Resource, Default)]
pub(super) struct SpellAim {
    /// Where a cone or a line starts, after the first click.
    pub origin: Option<Point>,
    preview: Option<Area>,
    target: Option<(usize, u64)>,
}

/// A drawn cell of a spell; the placed ones breathe.
#[derive(Component, Default)]
pub(super) struct SpellDrawing;

#[derive(Component)]
#[require(SpellDrawing)]
pub(super) struct SpellCell {
    color: [f32; 3],
    /// Placed spells breathe in their own time; the preview stays still.
    glow: Option<f32>,
    lasting: Lasting,
}

fn rgb(color: [u8; 3]) -> [f32; 3] {
    color.map(|c| f32::from(c) / 255.0)
}

/// The area under the mouse, and a click that places it.
#[allow(clippy::too_many_arguments)]
pub(super) fn aim_spell(
    gm_view: Res<GmView>,
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    menu: Res<GmMenu>,
    mut aim: ResMut<SpellAim>,
    mut table: ResMut<Table>,
) {
    let (Some(Placing::Spell(_)), Some(armed)) = (table.session.placing, table.session.armed_spell)
    else {
        if aim.origin.is_some() || aim.preview.is_some() {
            *aim = SpellAim::default();
        }
        return;
    };
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let floor = table.session.scene.active_floor();
    let target = Some((floor, table.session.spell_selection));
    if aim.target != target {
        *aim = SpellAim {
            target,
            ..default()
        };
    }
    if menu.blocks_mouse() {
        return;
    }
    let grid = table.session.scene.grid();
    let Some(at) = window
        .cursor_position()
        .and_then(|c| gm_map_view(window, &gm_view).point_at(c.x, c.y, grid))
        .map(|(x, y)| Point::new(x, y))
    else {
        if aim.preview.is_some() {
            aim.preview = None;
        }
        return;
    };
    let origin = aim.origin.unwrap_or_else(|| snap_origin(armed.shape, at));
    let angle = if aim.origin.is_some() {
        angle_to(origin, at)
    } else {
        0.0
    };
    let area = Area {
        shape: armed.shape,
        reach: armed.reach,
        origin,
        angle,
    };
    if aim.preview != Some(area) {
        aim.preview = Some(area);
    }
    if !mouse.just_pressed(MouseButton::Left) || menu.blocks_mouse() {
        return;
    }
    if armed.shape.aimed() && aim.origin.is_none() {
        aim.origin = Some(origin);
        return;
    }
    table.session.cast_spell(area, time.elapsed_secs_f64());
    aim.origin = None;
}

/// Removes finished flashes before redrawing the map.
pub(super) fn expire_spells(time: Res<Time>, mut table: ResMut<Table>) {
    let now = time.elapsed_secs_f64();
    if table.session.has_expired_spells(now) {
        table.session.expire_spells(now);
    }
}

/// Draws the placed spells on both windows and the one being aimed on the GM map, again
/// only when the map, the spells or the aim changed.
pub(super) fn draw_spells(
    gm_view: Res<GmView>,
    mut commands: Commands,
    table: Res<Table>,
    aim: Res<SpellAim>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    old: Query<Entity, With<SpellDrawing>>,
) {
    if !table.is_changed() && !aim.is_changed() && !gm_view.is_changed() {
        return;
    }
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let grid = table.session.scene.grid();
    let (gm_cell, gm_left, gm_top) = gm_map_view(window, &gm_view).fit(grid);
    let (left, top, cell) = map_corner(&table);
    let on_gm = |pos: CellPos| {
        #[allow(clippy::cast_precision_loss)]
        let (x, y) = (
            gm_left + (pos.x as f32 + 0.5) * gm_cell,
            gm_top + (pos.y as f32 + 0.5) * gm_cell,
        );
        Vec2::new(x - window.width() / 2.0, window.height() / 2.0 - y)
    };
    let on_table = |pos: CellPos| {
        #[allow(clippy::cast_precision_loss)]
        Vec2::new(
            left + (pos.x as f32 + 0.5) * cell,
            -(top + (pos.y as f32 + 0.5) * cell),
        )
    };
    let mut draw = |placed: &PlacedSpell, n: usize, pos: CellPos, gm: bool| {
        let Some(spell) = SPELLS.get(placed.spell) else {
            return;
        };
        let color = rgb(spell.color);
        let kind = spell.lasting;
        let (at, size, z) = if gm {
            (on_gm(pos), gm_cell, Z_GM)
        } else {
            (on_table(pos), cell, Z_TABLE)
        };
        #[allow(clippy::cast_precision_loss)]
        let phase = n as f32 * 1.7;
        let mut entity = commands.spawn((
            SpellCell {
                color,
                glow: Some(phase + seed(pos)),
                lasting: kind,
            },
            Sprite::from_color(
                Color::srgba(color[0], color[1], color[2], alpha(kind)),
                Vec2::splat(size),
            ),
            Transform::from_xyz(at.x, at.y, z),
        ));
        if !gm {
            entity.insert(RenderLayers::layer(TABLE_LAYER));
        }
    };
    for (n, placed) in table.session.spells.iter().enumerate() {
        for &pos in &placed.cells {
            draw(placed, n, pos, true);
        }
    }
    let public = table.session.table_scene();
    let view = table_core::render::TavernView::new(&public, table.session.table_floor());
    for surface in std::iter::once(view.active()).chain(view.lower_levels()) {
        let floor = surface.active_floor();
        for (n, placed) in table.session.spells_on_floor(floor).iter().enumerate() {
            for &pos in &placed.cells {
                if view.shows_spell_cell(floor, pos) {
                    draw(placed, n, pos, false);
                }
            }
        }
    }
    draw_preview(
        &mut commands,
        &table,
        &aim,
        window,
        &on_gm,
        (gm_cell, gm_left, gm_top),
    );
}

/// The spell being aimed, on the GM map only, and where a cone or line starts.
fn draw_preview(
    commands: &mut Commands,
    table: &Table,
    aim: &SpellAim,
    window: &Window,
    on_gm: &dyn Fn(CellPos) -> Vec2,
    (gm_cell, gm_left, gm_top): (f32, f32, f32),
) {
    let Some(area) = aim.preview else {
        return;
    };
    let color = rgb(table
        .session
        .armed_spell
        .and_then(|a| SPELLS.get(a.spell))
        .map_or([255, 255, 255], |s| s.color));
    let cells = covered(&with_casts(&table.session.scene, &casts(table)), &area);
    for pos in cells {
        let at = on_gm(pos);
        commands.spawn((
            SpellCell {
                color,
                glow: None,
                lasting: Lasting::Instant,
            },
            Sprite::from_color(
                Color::srgba(color[0], color[1], color[2], PREVIEW_ALPHA),
                Vec2::splat(gm_cell * 0.9),
            ),
            Transform::from_xyz(at.x, at.y, Z_GM + 0.01),
        ));
    }
    // Where a cone or a line starts, until it is aimed.
    if let Some(origin) = aim.origin {
        let (x, y) = (gm_left + origin.x * gm_cell, gm_top + origin.y * gm_cell);
        commands.spawn((
            SpellCell {
                color,
                glow: None,
                lasting: Lasting::Instant,
            },
            Sprite::from_color(
                Color::srgb(color[0], color[1], color[2]),
                Vec2::splat((gm_cell * 0.3).max(4.0)),
            ),
            Transform::from_xyz(
                x - window.width() / 2.0,
                window.height() / 2.0 - y,
                Z_GM + 0.02,
            ),
        ));
    }
}

/// A small offset per cell, so fire flickers cell by cell and clouds drift across.
fn seed(pos: CellPos) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let (x, y) = (pos.x as f32, pos.y as f32);
    (x * 12.9898 + y * 78.233).sin().abs() * 6.0 + x * 0.35
}

/// Placed spells breathe: their cells brighten and fade a little, each in its own way.
pub(super) fn glow_spells(time: Res<Time>, mut cells: Query<(&SpellCell, &mut Sprite)>) {
    let t = time.elapsed_secs();
    for (cell, mut sprite) in &mut cells {
        if let Some(phase) = cell.glow {
            let (speed, depth) = breath(cell.lasting);
            let alpha = alpha(cell.lasting) * (1.0 - depth + depth * (t * speed + phase).sin());
            let [r, g, b] = cell.color;
            sprite.color = Color::srgba(r, g, b, alpha);
        }
    }
}
