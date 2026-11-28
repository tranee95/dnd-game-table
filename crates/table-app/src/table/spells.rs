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
use table_core::menu::{Command, Placing};
use table_core::spells::{
    Area, Point, Reach, SPELLS, Shape, angle_to, covered, describe, next_reach, snap_origin,
};

use super::gm_menu::GmMenu;
use super::{TABLE_LAYER, Table, gm_map_view, map_corner};

/// Above the light, under the fog: players see a spell only where the fog is open.
const Z_TABLE: f32 = -0.45;
/// Over the GM map and its props, under the note marks.
const Z_GM: f32 = -0.35;
const ALPHA: f32 = 0.45;
const PREVIEW_ALPHA: f32 = 0.3;

/// A spell on the map.
#[derive(Debug, Clone)]
pub(super) struct PlacedSpell {
    pub spell: usize,
    pub cells: Vec<CellPos>,
}

/// The spell the left button places, as the GM resized it and chose how walls stop it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Armed {
    pub spell: usize,
    pub shape: Shape,
    pub reach: Reach,
}

impl Armed {
    pub(super) fn new(spell: usize) -> Option<Self> {
        SPELLS.get(spell).map(|s| Self {
            spell,
            shape: s.shape,
            reach: s.reach,
        })
    }

    /// Five feet bigger or smaller.
    pub(super) fn resize(&mut self, bigger: bool) {
        let ft = self.shape.size_ft();
        let ft = if bigger { ft + 5 } else { ft.saturating_sub(5) };
        self.shape = self.shape.with_size(ft.min(300));
    }

    pub(super) fn next_reach(&mut self) {
        self.reach = next_reach(self.shape, self.reach);
    }

    /// What the left button does, for the status line.
    pub(super) fn status(&self) -> String {
        let name = SPELLS.get(self.spell).map_or("", |s| s.name);
        let how = describe(self.shape, self.reach);
        let next = if self.shape.aimed() {
            "щёлкните, откуда, потом куда"
        } else {
            "щёлкните, где центр"
        };
        format!("ставит «{name}»: {how}; {next}. [ ] размер, R огибание, Esc хватит")
    }
}

/// The spell commands: taking spells off, and while a spell is chosen, [ and ] size it and
/// R changes how walls stop it. True when the command was one of them.
pub(super) fn apply(table: &mut Table, command: Command) -> bool {
    let placing_spell = matches!(table.placing, Some(Placing::Spell(_)));
    match command {
        Command::RemoveSpellAt(cell) => table.spells.retain(|s| !s.cells.contains(&cell)),
        Command::ClearSpells => table.spells.clear(),
        Command::BrushBigger | Command::BrushSmaller | Command::TurnProp if placing_spell => {
            if let Some(armed) = table.armed_spell.as_mut() {
                match command {
                    Command::TurnProp => armed.next_reach(),
                    _ => armed.resize(matches!(command, Command::BrushBigger)),
                }
            }
        }
        _ => return false,
    }
    true
}

/// Where the spell being placed would go now.
#[derive(Resource, Default)]
pub(super) struct SpellAim {
    /// Where a cone or a line starts, after the first click.
    pub origin: Option<Point>,
    preview: Option<Area>,
}

/// A drawn cell of a spell; the placed ones glow slowly.
#[derive(Component)]
pub(super) struct SpellCell {
    color: [f32; 3],
    /// Placed spells pulse; the preview stays still.
    glow: Option<f32>,
}

fn rgb(color: [u8; 3]) -> [f32; 3] {
    color.map(|c| f32::from(c) / 255.0)
}

/// The area under the mouse, and a click that places it.
pub(super) fn aim_spell(
    mouse: Res<ButtonInput<MouseButton>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    menu: Res<GmMenu>,
    mut aim: ResMut<SpellAim>,
    mut table: ResMut<Table>,
) {
    let (Some(Placing::Spell(_)), Some(armed)) = (table.placing, table.armed_spell) else {
        if aim.origin.is_some() || aim.preview.is_some() {
            *aim = SpellAim::default();
        }
        return;
    };
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let grid = table.scene.grid();
    let Some(at) = window
        .cursor_position()
        .and_then(|c| gm_map_view(window).point_at(c.x, c.y, grid))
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
    let cells = covered(&table.scene, &area);
    table.spells.push(PlacedSpell {
        spell: armed.spell,
        cells,
    });
    aim.origin = None;
}

/// Draws the placed spells on both windows and the one being aimed on the GM map, again
/// only when the map, the spells or the aim changed.
pub(super) fn draw_spells(
    mut commands: Commands,
    table: Res<Table>,
    aim: Res<SpellAim>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    old: Query<Entity, With<SpellCell>>,
) {
    if !table.is_changed() && !aim.is_changed() {
        return;
    }
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let grid = table.scene.grid();
    let (gm_cell, gm_left, gm_top) = gm_map_view(window).fit(grid);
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
    for (n, placed) in table.spells.iter().enumerate() {
        let Some(spell) = SPELLS.get(placed.spell) else {
            continue;
        };
        let color = rgb(spell.color);
        #[allow(clippy::cast_precision_loss)]
        let phase = n as f32 * 1.7;
        for &pos in &placed.cells {
            let at = on_gm(pos);
            commands.spawn((
                SpellCell {
                    color,
                    glow: Some(phase),
                },
                Sprite::from_color(
                    Color::srgba(color[0], color[1], color[2], ALPHA),
                    Vec2::splat(gm_cell),
                ),
                Transform::from_xyz(at.x, at.y, Z_GM),
            ));
            let at = on_table(pos);
            commands.spawn((
                SpellCell {
                    color,
                    glow: Some(phase),
                },
                Sprite::from_color(
                    Color::srgba(color[0], color[1], color[2], ALPHA),
                    Vec2::splat(cell),
                ),
                Transform::from_xyz(at.x, at.y, Z_TABLE),
                RenderLayers::layer(TABLE_LAYER),
            ));
        }
    }
    let Some(area) = aim.preview else {
        return;
    };
    let color = rgb(table
        .armed_spell
        .and_then(|a| SPELLS.get(a.spell))
        .map_or([255, 255, 255], |s| s.color));
    for pos in covered(&table.scene, &area) {
        let at = on_gm(pos);
        commands.spawn((
            SpellCell { color, glow: None },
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
            SpellCell { color, glow: None },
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

/// Placed spells breathe: their cells brighten and fade a little, each spell in its own time.
pub(super) fn glow_spells(time: Res<Time>, mut cells: Query<(&SpellCell, &mut Sprite)>) {
    let t = time.elapsed_secs();
    for (cell, mut sprite) in &mut cells {
        if let Some(phase) = cell.glow {
            let alpha = ALPHA * (0.8 + 0.2 * (t * 2.2 + phase).sin());
            let [r, g, b] = cell.color;
            sprite.color = Color::srgba(r, g, b, alpha);
        }
    }
}
