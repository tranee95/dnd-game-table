//! The mouse pointer over the GM map: its shape follows the chosen tool, the cells the left
//! button would change are tinted, and a short tag next to it says what the button does.
//! What to show comes from `table-core`; this only draws it.

use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::window::{CursorIcon, PrimaryWindow, SystemCursorIcon};
use table_core::cursor::{CursorLook, Mark, Pointer, cursor_look};
use table_core::edit::Paint;

use super::gm_menu::{GmMenu, menu_info};
use super::{Table, gm_map_view, ui_font};
use crate::textures::Pack;

const Z_MARK: f32 = 4.0;
const Z_TAG: f32 = 18.0;
const TAG_BACK: Color = Color::srgba(0.05, 0.045, 0.04, 0.9);
const TAG_TEXT: Color = Color::srgb(0.95, 0.92, 0.85);
const TAG_FONT: f32 = 14.0;
/// The tag sits this far right of and below the pointer's tip.
const TAG_OFFSET: Vec2 = Vec2::new(18.0, 20.0);

#[derive(Resource, Default)]
pub(super) struct GmPointer {
    /// What the drawing shows, so it is rebuilt only when that changes.
    drawn: Option<(CursorLook, u32, u32)>,
}

/// A tinted cell under the pointer.
#[derive(Component)]
pub(super) struct PointerMark;

/// The tag next to the pointer, and how wide it is.
#[derive(Component)]
pub(super) struct PointerTag(f32);

/// Where the tag's left middle goes, in GM camera space: right of and below the pointer,
/// or flipped left and up where it would leave the window.
fn tag_at(cursor: Vec2, width: f32, window: &Window) -> Vec2 {
    let x = if cursor.x + TAG_OFFSET.x + width > window.width() {
        cursor.x - TAG_OFFSET.x - width
    } else {
        cursor.x + TAG_OFFSET.x
    };
    let y = if cursor.y + TAG_OFFSET.y + 12.0 > window.height() {
        cursor.y - TAG_OFFSET.y
    } else {
        cursor.y + TAG_OFFSET.y
    };
    Vec2::new(x - window.width() / 2.0, window.height() / 2.0 - y)
}

fn tint(mark: Mark) -> Color {
    match mark {
        Mark::Reveal => Color::srgba(1.0, 0.92, 0.6, 0.28),
        Mark::Hide => Color::srgba(0.1, 0.12, 0.3, 0.55),
        Mark::Paint(Paint::Floor) => Color::srgba(0.85, 0.7, 0.45, 0.4),
        Mark::Paint(Paint::Wall) => Color::srgba(0.6, 0.6, 0.65, 0.5),
        Mark::Paint(Paint::Door) => Color::srgba(0.65, 0.38, 0.15, 0.55),
        Mark::Paint(Paint::Void) => Color::srgba(0.9, 0.2, 0.2, 0.35),
        Mark::Place => Color::srgba(0.35, 0.85, 0.4, 0.4),
        Mark::Blocked => Color::srgba(0.95, 0.2, 0.15, 0.45),
    }
}

fn icon(pointer: Pointer) -> SystemCursorIcon {
    match pointer {
        Pointer::Arrow => SystemCursorIcon::Default,
        Pointer::Crosshair => SystemCursorIcon::Crosshair,
        Pointer::Cell => SystemCursorIcon::Cell,
        Pointer::Copy => SystemCursorIcon::Copy,
        Pointer::NotAllowed => SystemCursorIcon::NotAllowed,
    }
}

/// Sets the pointer's shape and redraws the tint and the tag when they change.
#[allow(clippy::too_many_arguments)]
pub(super) fn show_pointer(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    table: Res<Table>,
    pack: Option<Res<Pack>>,
    menu: Res<GmMenu>,
    mut state: ResMut<GmPointer>,
    gm_windows: Query<(Entity, &Window, Option<&CursorIcon>), With<PrimaryWindow>>,
    marks: Query<Entity, With<PointerMark>>,
    mut tags: Query<(Entity, &PointerTag, &mut Transform)>,
) {
    let Ok((window_entity, window, current)) = gm_windows.single() else {
        return;
    };
    let grid = table.scene.grid();
    let view = gm_map_view(window);
    let cursor = window.cursor_position();
    // Over the bars or an open menu the pointer is a plain arrow.
    let cell = cursor
        .filter(|_| !menu.blocks_mouse())
        .and_then(|c| view.cell_at(c.x, c.y, grid));
    let info = menu_info(&table, pack.as_deref());
    let prop_size = pack
        .as_ref()
        .and_then(|p| p.def.props.get(table.prop))
        .map(|p| (p.width, p.height));
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let look = cursor_look(
        &table.scene,
        &info,
        cell,
        shift,
        prop_size,
        table.stroke_start.filter(|_| table.editing),
    );

    let wanted = CursorIcon::System(icon(look.pointer));
    if current != Some(&wanted) {
        commands.entity(window_entity).insert(wanted);
    }
    // The tag follows the mouse every frame; the rest is rebuilt only on a change.
    if let Some(c) = cursor {
        for (_, tag, mut transform) in &mut tags {
            let at = tag_at(c, tag.0, window);
            transform.translation.x = at.x;
            transform.translation.y = at.y;
        }
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let key = (look, window.width() as u32, window.height() as u32);
    if state.drawn.as_ref() == Some(&key) {
        return;
    }
    for entity in marks.iter().chain(tags.iter().map(|(e, _, _)| e)) {
        commands.entity(entity).despawn();
    }
    let look = &key.0;
    let (cell_px, left, top) = view.fit(grid);
    let color = tint(look.mark);
    for c in &look.cells {
        #[allow(clippy::cast_precision_loss)]
        let (x, y) = (c.x as f32, c.y as f32);
        let at = Vec2::new(
            left + (x + 0.5) * cell_px - window.width() / 2.0,
            window.height() / 2.0 - (top + (y + 0.5) * cell_px),
        );
        commands.spawn((
            PointerMark,
            Sprite::from_color(color, Vec2::splat(cell_px)),
            Transform::from_xyz(at.x, at.y, Z_MARK),
        ));
    }
    if let (false, Some(c)) = (look.tag.is_empty(), cursor) {
        #[allow(clippy::cast_precision_loss)]
        let width = look.tag.chars().count() as f32 * TAG_FONT * 0.58 + 14.0;
        let at = tag_at(c, width, window).extend(Z_TAG);
        commands
            .spawn((
                PointerTag(width),
                Transform::from_translation(at),
                Visibility::default(),
            ))
            .with_children(|tag| {
                tag.spawn((
                    Sprite::from_color(TAG_BACK, Vec2::new(width, 22.0)),
                    Anchor::CENTER_LEFT,
                    Transform::default(),
                ));
                tag.spawn((
                    Text2d::new(look.tag.clone()),
                    ui_font(TAG_FONT),
                    TextColor(TAG_TEXT),
                    Anchor::CENTER_LEFT,
                    Transform::from_xyz(7.0, 0.0, 0.1),
                ));
            });
    }
    state.drawn = Some(key);
}
