//! The mouse pointer over the GM map: its shape follows the chosen tool, the cells the left
//! button would change are tinted, and a short tag next to it says what the button does.
//! What to show comes from `table-core`; this only draws it.

use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::window::{CursorIcon, PrimaryWindow, SystemCursorIcon};
use table_core::cursor::{Block, CursorLook, Mark, Pointer, cursor_look};
use table_core::edit::Paint;
use table_core::grid::CellPos;
use table_core::layout::cell_name;
use table_core::menu::Placing;
use table_core::pack::Prop;
use table_core::placement::{self, Placement};
use table_core::scene::GateSide;

use super::gm_menu::{GmMenu, menu_info};
use super::map_view::{GmMapState, over_table_handle};
use super::{GmView, Table, gm_map_view, ui_font};
use crate::textures::Pack;

const Z_MARK: f32 = 4.0;
const Z_TAG: f32 = 18.0;
const TAG_BACK: Color = Color::srgba(0.05, 0.045, 0.04, 0.9);
const TAG_TEXT: Color = Color::srgb(0.95, 0.92, 0.85);
const TAG_FONT: f32 = 14.0;
/// The tag sits this far right of and below the pointer's tip.
const TAG_OFFSET: Vec2 = Vec2::new(18.0, 20.0);

/// Tinted cells, their mark, the block and the window size they were drawn for.
type MarksKey = (Vec<CellPos>, Mark, Option<Block>, (u32, u32), Vec<CellPos>);

#[derive(Resource, Default)]
pub(super) struct GmPointer {
    /// What the look was worked out from, and the look: it is worked out again only when
    /// the cell, Shift, the window or the table change.
    seen: Option<(Option<CellPos>, bool, (u32, u32))>,
    look: Option<CursorLook>,
    /// What the tinted cells and the tag on screen show.
    marks_for: Option<MarksKey>,
    tag_for: Option<String>,
    railing: Option<(CellPos, GateSide, bool)>,
    opening: Option<table_core::construction::OpeningPlan>,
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
        Pointer::Hand => SystemCursorIcon::Grab,
        Pointer::Crosshair => SystemCursorIcon::Crosshair,
        Pointer::Cell => SystemCursorIcon::Cell,
        Pointer::Copy => SystemCursorIcon::Copy,
        Pointer::NotAllowed => SystemCursorIcon::NotAllowed,
    }
}

/// Sets the pointer's shape and redraws the tint and the tag when they change.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_lines)]
pub(super) fn show_pointer(
    #[cfg(debug_assertions)] capture: Option<Res<super::wall_capture::Capture>>,
    gm_view: Res<GmView>,
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    table: Res<Table>,
    pack: Option<Res<Pack>>,
    menu: Res<GmMenu>,
    map_state: Res<GmMapState>,
    mut state: ResMut<GmPointer>,
    gm_windows: Query<(Entity, &Window, Option<&CursorIcon>), With<PrimaryWindow>>,
    marks: Query<Entity, With<PointerMark>>,
    mut tags: Query<(Entity, &PointerTag, &mut Transform)>,
) {
    let Ok((window_entity, window, current)) = gm_windows.single() else {
        return;
    };
    let grid = table.session.scene.grid();
    let view = gm_map_view(window, &gm_view);
    let cursor = window.cursor_position();
    #[cfg(debug_assertions)]
    let cursor = capture.as_ref().map_or(cursor, |c| c.0);
    let over_handle = gm_view.table_frame
        && table.session.scene.active_floor() == table.session.table_floor()
        && !menu.blocks_mouse()
        && cursor.is_some_and(|c| over_table_handle(view, grid, table.session.viewport, c));
    // Over the bars or an open menu the pointer is a plain arrow.
    let cell = cursor
        .filter(|_| !menu.blocks_mouse() && !over_handle)
        .and_then(|c| gm_view.edit_cell.or_else(|| view.cell_at(c.x, c.y, grid)));
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let size = (window.width() as u32, window.height() as u32);
    let seen = Some((cell, shift, size));
    let fresh =
        table.is_changed() || gm_view.is_changed() || pack.as_ref().is_some_and(Res::is_changed);
    let refresh = fresh || state.seen != seen || state.look.is_none();
    if refresh {
        let info = menu_info(&table, pack.as_deref());
        let prop_size = pack
            .as_ref()
            .and_then(|p| p.def.props.get(table.session.prop))
            .map(|p| (p.width, p.height));
        state.look = Some(cursor_look(
            &table.session.scene,
            &info,
            cell,
            shift,
            prop_size,
            table.session.stroke_start.filter(|_| table.session.editing),
        ));
        // Over a note the tag reads it out, so the GM need not open the menu.
        if table.session.tools.mode() == table_core::tools::Mode::Pointer
            && let Some(look) = state.look.as_mut()
            && let Some(reason) = cell.and_then(|p| table.session.ping_blocked(p))
        {
            look.pointer = Pointer::NotAllowed;
            look.mark = Mark::Blocked;
            look.tag = reason.into();
        } else if let (Some(look), Some(note)) = (
            state.look.as_mut(),
            cell.and_then(|c| table.session.scene.note_at(c)),
        ) {
            let text: String = note.text.chars().take(70).collect();
            let label = crate::tr_format!("Заметка: {text}", "Note: {text}");
            if table.session.tools.mode() == table_core::tools::Mode::Route {
                look.tag.push('\n');
                look.tag.push_str(&label);
            } else {
                look.tag = label;
            }
        } else if let (Some(look), Some(c)) = (state.look.as_mut(), cell)
            && let Some(Placing::Prop | Placing::Effect(_)) = table.session.placing
        {
            let how = crate::tr!(
                "R — поворот · колесо — масштаб · Esc — отмена",
                "R to rotate · Scroll to zoom · Esc to cancel"
            );
            look.tag = crate::tr_format!(
                "{} · клетка {}\n{how}",
                "{} · cell {}\n{how}",
                look.tag,
                cell_name(c)
            );
        }
        if let (Some(look), Some(pack), Some(c)) = (state.look.as_mut(), pack.as_deref(), cell) {
            mark_refusals(look, &table, &pack.def.props, c);
        }
        if table.session.building_walls()
            && let Some(look) = state.look.as_mut()
        {
            if !table.session.wall_label().is_empty() {
                look.cells.clear();
                look.blocked.clear();
                look.block = None;
                look.tag.clear();
                if cursor.is_some_and(|c| view.cell_coordinate(c.x, c.y, grid).is_some()) {
                    look.tag.push_str(table.session.wall_label());
                    look.pointer = if table.session.moving_circle()
                        && table.session.construction_preview().is_some()
                    {
                        Pointer::Hand
                    } else if table.session.construction_preview().is_some()
                        || (table.session.corridor_anchor().is_some()
                            && table.session.wall_conflict().is_none()
                            && table.session.wall_endpoint() == table.session.corridor_anchor())
                        || (table.session.drawing_points()
                            && table.session.wall_conflict().is_none())
                    {
                        Pointer::Crosshair
                    } else {
                        Pointer::NotAllowed
                    };
                }
            } else if cell.is_some_and(|p| table.session.circle_handle(p)) {
                look.pointer = Pointer::Hand;
                look.cells.clear();
                crate::tr!("Перетащите круг за центр", "Drag the circle by its center")
                    .clone_into(&mut look.tag);
            } else if cell.is_some()
                && table.session.tools.mode() == table_core::tools::Mode::WallCorridor
            {
                crate::tr!(
                    "Коридор · укажите начало прохода",
                    "Corridor · choose the start of the passage"
                )
                .clone_into(&mut look.tag);
            } else if cell.is_some() && table.session.drawing_circle() {
                crate::tr!(
                    "Круг · тяните от центра к краю",
                    "Circle · drag from center to edge"
                )
                .clone_into(&mut look.tag);
            } else if cell.is_some()
                && table.session.tools.mode() == table_core::tools::Mode::WallRoom
                && !table.session.creating_room_floor()
            {
                if table.session.room_operation()
                    == table_core::construction::RoomOperation::Subtract
                {
                    crate::tr!(
                        "Вычесть · убрать пол внутри",
                        "Subtract · clear interior floor"
                    )
                } else {
                    crate::tr!("Только стены", "Walls only")
                }
                .clone_into(&mut look.tag);
            } else if let Some(pos) = cell
                && table.session.tools.mode() == table_core::tools::Mode::WallFreehand
            {
                look.cells = vec![pos];
                table.session.tools.mode().name().clone_into(&mut look.tag);
            }
        }
        state.seen = seen;
    }
    let mut update_opening = false;
    if refresh {
        let mut opening = None;
        if table.session.tools.tool() == table_core::tools::ToolKind::Doors
            && let Some(p) = cell
            && let Some(look) = state.look.as_mut()
        {
            look.blocked.clear();
            look.cells.clear();
            match table
                .session
                .opening_plan_with_pack(p, pack.as_deref().map(|p| &p.def))
            {
                Ok(plan) => {
                    let axis = match plan.axis {
                        table_core::walls::WallAxis::Horizontal => {
                            crate::tr!("горизонталь", "horizontal")
                        }
                        table_core::walls::WallAxis::Vertical => {
                            crate::tr!("вертикаль", "vertical")
                        }
                    };
                    let name = if plan.restore {
                        crate::tr!("Снять проём", "Restore wall")
                    } else {
                        table.session.tools.mode().name()
                    };
                    look.tag = format!("{name} · {axis}");
                    look.pointer = Pointer::Crosshair;
                    opening = Some(plan);
                }
                Err(reason) => {
                    reason.clone_into(&mut look.tag);
                    look.pointer = Pointer::NotAllowed;
                    look.blocked.push(p);
                }
            }
        }
        update_opening = opening != state.opening;
        state.opening = opening;
    }
    let Some(look) = state.look.clone() else {
        return;
    };

    let wanted = CursorIcon::System(
        if map_state.dragging_table()
            || look.pointer == Pointer::Hand && mouse.pressed(MouseButton::Left)
        {
            SystemCursorIcon::Grabbing
        } else if over_handle {
            SystemCursorIcon::Grab
        } else {
            icon(look.pointer)
        },
    );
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
    let marks_for = Some((
        look.cells.clone(),
        look.mark,
        look.block,
        size,
        look.blocked.clone(),
    ));
    let railing = cell.zip(cursor).and_then(|(pos, c)| {
        if !table.session.editing || table.session.placing.is_some() {
            return None;
        }
        let (x, y) = view.point_at(c.x, c.y, grid)?;
        let edge = GateSide::nearest_edge(x.fract(), y.fract());
        table.session.tools.mode().rail(edge)?;
        Some((pos, edge, table.session.scene.supports_railing(pos, edge)))
    });
    if update_opening
        || state.marks_for != marks_for
        || gm_view.is_changed()
        || state.railing != railing
    {
        state.railing = railing;
        state.marks_for = marks_for;
        for entity in &marks {
            commands.entity(entity).despawn();
        }
        if let Some((pos, side, allowed)) = railing {
            let (px, left, top) = view.fit(grid);
            let (dx, dy, vertical) = match side {
                GateSide::North => (0.5, 0.0, false),
                GateSide::South => (0.5, 1.0, false),
                GateSide::West => (0.0, 0.5, true),
                GateSide::East => (1.0, 0.5, true),
            };
            let size = if vertical {
                Vec2::new(3.0, px)
            } else {
                Vec2::new(px, 3.0)
            };
            #[allow(clippy::cast_precision_loss)]
            let at = Vec2::new(
                left + (pos.x as f32 + dx) * px - window.width() / 2.0,
                window.height() / 2.0 - top - (pos.y as f32 + dy) * px,
            );
            commands.spawn((
                PointerMark,
                Sprite::from_color(
                    if allowed {
                        Color::srgb(1.0, 0.8, 0.2)
                    } else {
                        Color::srgb(0.8, 0.2, 0.2)
                    },
                    size,
                ),
                Transform::from_xyz(at.x, at.y, Z_MARK),
            ));
        } else if let Some(plan) = &state.opening {
            draw_opening(&mut commands, plan, window, view.fit(grid));
        } else {
            draw_marks(&mut commands, &look, window, view.fit(grid));
        }
    }
    if state.tag_for.as_deref() != Some(look.tag.as_str()) {
        for (entity, _, _) in &tags {
            commands.entity(entity).despawn();
        }
        state.tag_for = Some(look.tag.clone());
        if let (false, Some(c)) = (look.tag.is_empty(), cursor) {
            spawn_tag(&mut commands, &look.tag, c, window);
        }
    }
}

/// Splits off the cells that would refuse what the left button puts there: a prop where
/// its kind cannot stand, a wall over a prop on the floor.
fn mark_refusals(look: &mut CursorLook, table: &Table, props: &[Prop], cell: CellPos) {
    let preview = if table.session.placing == Some(Placing::Prop) {
        props.get(table.session.prop).map(|prop| {
            let new = prop.place(cell, table.session.rotation);
            (placement::ghost(&new), prop.placement)
        })
    } else {
        table.session.carried_object_at(cell).map(|object| {
            let (rule, _) = placement::rule(props, &object.prop);
            (object, rule)
        })
    };
    if let Some((object, rule)) = preview {
        let checked = placement::check(&table.session.scene, props, &object, rule);
        if checked
            .iter()
            .any(|&(c, _)| !table.session.scene.grid().contains(c))
        {
            return;
        }
        look.cells = checked
            .iter()
            .filter(|(_, ok)| *ok)
            .map(|&(c, _)| c)
            .collect();
        look.blocked = checked
            .iter()
            .filter(|(_, ok)| !*ok)
            .map(|&(c, _)| c)
            .collect();
        if !look.blocked.is_empty() {
            look.tag = crate::tr_format!(
                "Сюда нельзя: {}",
                "Cannot place here: {}",
                where_it_goes(rule)
            );
            look.pointer = Pointer::NotAllowed;
        }
    } else if table.session.editing
        && table.session.placing.is_none()
        && matches!(look.mark, Mark::Paint(Paint::Wall | Paint::Door))
    {
        look.blocked = look
            .cells
            .iter()
            .copied()
            .filter(|&c| !placement::wall_allowed(&table.session.scene, props, c))
            .collect();
        look.cells.retain(|c| !look.blocked.contains(c));
    }
}

/// Where a prop of this kind may stand, said to the GM.
fn where_it_goes(placement: Placement) -> &'static str {
    match placement {
        Placement::Floor => crate::tr!("только на свободный пол", "requires a clear floor"),
        Placement::Ground => crate::tr!(
            "нужна свободная земля или пол",
            "requires clear ground or floor"
        ),
        Placement::Rug => crate::tr!(
            "только на пол, ковры не друг на друга",
            "requires a floor without rugs"
        ),
        Placement::OnTop => crate::tr!("только на стол", "requires a table"),
        Placement::AgainstWall => {
            crate::tr!("только на пол у стены", "requires floor next to a wall")
        }
        Placement::InWall => crate::tr!("только в стену", "requires a wall"),
        Placement::Crossing => crate::tr!(
            "нужно свободное место над землёй или водой",
            "requires clear space over ground or water"
        ),
    }
}

#[allow(clippy::cast_precision_loss)]
fn draw_opening(
    commands: &mut Commands,
    plan: &table_core::construction::OpeningPlan,
    window: &Window,
    (px, left, top): (f32, f32, f32),
) {
    let mut mark = |p: CellPos, color, size| {
        let x = left + (p.x as f32 + 0.5) * px - window.width() / 2.0;
        let y = window.height() / 2.0 - top - (p.y as f32 + 0.5) * px;
        commands.spawn((
            PointerMark,
            Sprite::from_color(color, size),
            Transform::from_xyz(x, y, Z_MARK),
        ));
    };
    for c in &plan.adjustments {
        let color = if c.cell.kind == table_core::scene::CellKind::Wall {
            tint(Mark::Paint(Paint::Wall))
        } else {
            tint(Mark::Place)
        };
        mark(c.pos, color, Vec2::splat(px));
    }
    let size = if plan.restore {
        Vec2::splat(px)
    } else if plan.axis == table_core::walls::WallAxis::Vertical {
        Vec2::new(px * 0.26, px)
    } else {
        Vec2::new(px, px * 0.26)
    };
    for &p in &plan.leaves {
        mark(p, Color::srgba(1.0, 0.76, 0.15, 0.9), size);
    }
}

/// Tints the cells one by one and a block in one piece.
fn draw_marks(
    commands: &mut Commands,
    look: &CursorLook,
    window: &Window,
    (cell_px, left, top): (f32, f32, f32),
) {
    // GM camera: world origin at the window center, y up.
    #[allow(clippy::cast_precision_loss)]
    let center = |x: f32, y: f32| {
        Vec2::new(
            left + x * cell_px - window.width() / 2.0,
            window.height() / 2.0 - (top + y * cell_px),
        )
    };
    #[allow(clippy::cast_precision_loss)]
    for c in &look.blocked {
        let at = center(c.x as f32 + 0.5, c.y as f32 + 0.5);
        commands.spawn((
            PointerMark,
            Sprite::from_color(tint(Mark::Blocked), Vec2::splat(cell_px)),
            Transform::from_xyz(at.x, at.y, Z_MARK + 0.01),
        ));
    }
    let color = tint(look.mark);
    for c in &look.cells {
        #[allow(clippy::cast_precision_loss)]
        let at = center(c.x as f32 + 0.5, c.y as f32 + 0.5);
        commands.spawn((
            PointerMark,
            Sprite::from_color(color, Vec2::splat(cell_px)),
            Transform::from_xyz(at.x, at.y, Z_MARK),
        ));
    }
    if let Some(block) = look.block {
        #[allow(clippy::cast_precision_loss)]
        let (x0, y0, x1, y1) = (
            block.from.x.min(block.to.x) as f32,
            block.from.y.min(block.to.y) as f32,
            (block.from.x.max(block.to.x) + 1) as f32,
            (block.from.y.max(block.to.y) + 1) as f32,
        );
        let at = center(f32::midpoint(x0, x1), f32::midpoint(y0, y1));
        commands.spawn((
            PointerMark,
            Sprite::from_color(
                tint(block.mark),
                Vec2::new((x1 - x0) * cell_px, (y1 - y0) * cell_px),
            ),
            Transform::from_xyz(at.x, at.y, Z_MARK),
        ));
    }
}

/// The tag next to the pointer: a dark back and the text.
fn spawn_tag(commands: &mut Commands, text: &str, cursor: Vec2, window: &Window) {
    let longest = text.lines().map(|l| l.chars().count()).max().unwrap_or(0);
    #[allow(clippy::cast_precision_loss)]
    let (width, height) = (
        longest as f32 * TAG_FONT * 0.6 + 14.0,
        text.lines().count().max(1) as f32 * 18.0 + 4.0,
    );
    let at = tag_at(cursor, width, window).extend(Z_TAG);
    commands
        .spawn((
            PointerTag(width),
            Transform::from_translation(at),
            Visibility::default(),
        ))
        .with_children(|tag| {
            tag.spawn((
                Sprite::from_color(TAG_BACK, Vec2::new(width, height)),
                Anchor::CENTER_LEFT,
                Transform::default(),
            ));
            tag.spawn((
                Text2d::new(text.to_owned()),
                ui_font(TAG_FONT),
                TextColor(TAG_TEXT),
                Anchor::CENTER_LEFT,
                Transform::from_xyz(7.0, 0.0, 0.1),
            ));
        });
}
