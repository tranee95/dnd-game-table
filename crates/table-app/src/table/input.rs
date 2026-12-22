//! Keys and the left and right mouse buttons over the GM map, turned into core's `Command`s
//! and session calls. The rules are in `table-core` (`keys`, `session`).

// These files were cut from `table.rs` and share its imports and constants.
#[allow(clippy::wildcard_imports)]
use super::*;

use std::time::Duration;
use table_core::session::Carry;
use table_core::tools::Mode;

#[derive(Default, Resource)]
pub(super) struct ObjectClicks {
    previous: Option<(Carry, Vec2, Duration, Mode)>,
    pending: Option<PendingPlacement>,
}

/// Only placements on an occupied cell need to wait for a possible second click.
/// Never send the provisional item to the players or put it into undo history.
struct PendingPlacement {
    cell: CellPos,
    cursor: Vec2,
    scene: table_core::scene::Scene,
    prop: usize,
    placing: Placing,
}

impl PendingPlacement {
    fn commit(self, table: &mut Table, pack: Option<&Pack>, window: &Window, gm_view: &mut GmView) {
        let s = &mut table.session;
        if s.scene != self.scene || s.placing != Some(self.placing) || s.prop != self.prop {
            return;
        }
        // The first press bypassed grow_map so a double click could pick without editing.
        // Grow and place in one edit, translating the original cell even if the mouse moved.
        s.begin_edit();
        let mut cell = self.cell;
        let old = s.scene.grid();
        let pos = (i64::from(cell.x), i64::from(cell.y));
        if let Some(growth) = s.expand_for_edit(pos, pack.map(|p| &p.def)) {
            cell = growth.translate(cell);
            if gm_view.zoom.zoom > GmZoom::FIT.zoom {
                gm_view.zoom = gm_map_view(window, gm_view).zoom_after_growth(
                    old,
                    s.scene.grid(),
                    growth,
                    (self.cursor.x, self.cursor.y),
                );
            }
        }
        match self.placing {
            Placing::Prop => apply(table, pack, Command::PlacePropAt(cell)),
            Placing::Effect(kind) => apply(table, pack, Command::PlaceEffectAt(cell, kind)),
            _ => unreachable!("only props and effects wait for a second click"),
        }
        table.session.finish_edit();
    }
}

/// Two nearby presses on the same item switch to Select and keep it in hand.
#[allow(clippy::too_many_arguments)]
pub(super) fn pick_on_double_click(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    clock: Res<Time<Real>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut gm_view: ResMut<GmView>,
    mut menu: ResMut<gm_menu::GmMenu>,
    mut table: ResMut<Table>,
    mut clicks: ResMut<ObjectClicks>,
    pack: Option<Res<Pack>>,
) {
    const INTERVAL: Duration = Duration::from_millis(450);
    const DISTANCE_SQUARED: f32 = 36.0;
    if clicks.previous.is_none() && !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let mode = table.session.tools.mode();
    let now = clock.elapsed();
    let window = windows.single().ok().filter(|window| window.focused);
    let target_at = |table: &Table, gm_view: &GmView| {
        window.and_then(|window| {
            let cursor = window.cursor_position()?;
            let cell = gm_map_view(window, gm_view).cell_at(
                cursor.x,
                cursor.y,
                table.session.scene.grid(),
            )?;
            Some((
                table.session.selectable_at(cell, gm_view.layers)?,
                cursor,
                cell,
            ))
        })
    };
    let left = mouse.just_pressed(MouseButton::Left);
    let blocked = mouse.just_pressed(MouseButton::Right)
        || mouse.pressed(MouseButton::Middle)
        || keys.any_pressed([
            KeyCode::AltLeft,
            KeyCode::AltRight,
            KeyCode::ShiftLeft,
            KeyCode::ShiftRight,
        ])
        || menu.blocks_mouse();
    if let Some((previous, location, time, tool)) = clicks.previous {
        let nearby = target_at(&table, &gm_view).is_some_and(|(id, cursor, _)| {
            id == previous && cursor.distance_squared(location) <= DISTANCE_SQUARED
        });
        let within = now.saturating_sub(time) <= INTERVAL;
        if tool == mode
            && nearby
            && within
            && !menu.is_open()
            && !mouse.just_pressed(MouseButton::Right)
        {
            if !left {
                return;
            }
            if !blocked && table.session.pick(previous) {
                *clicks = default();
                menu.swallow_click();
                return;
            }
        }
        clicks.previous = None;
        if let Some(pending) = clicks.pending.take()
            && !keys.just_pressed(KeyCode::Escape)
            && !mouse.just_pressed(MouseButton::Right)
            && let Some(window) = window
        {
            pending.commit(&mut table, pack.as_deref(), window, &mut gm_view);
            if left {
                // A fast click on a different cell starts a separate undo step.
                table.session.begin_edit();
            }
        }
    }
    if blocked || !left {
        return;
    }
    let Some((id, cursor, cell)) = target_at(&table, &gm_view) else {
        return;
    };
    clicks.previous = Some((id, cursor, now, mode));
    let Some(placing @ (Placing::Prop | Placing::Effect(_))) = table.session.placing else {
        return;
    };
    clicks.pending = Some(PendingPlacement {
        cell,
        cursor,
        scene: table.session.scene.clone(),
        prop: table.session.prop,
        placing,
    });
    menu.swallow_click();
}

/// The editor's name for a key of the window, if it has a command (see `table_core::keys`).
pub(super) fn key_of(code: KeyCode) -> Option<Key> {
    let letter = |c| Some(Key::Letter(c));
    match code {
        KeyCode::KeyS => letter('S'),
        KeyCode::KeyM => letter('M'),
        KeyCode::KeyW => letter('W'),
        KeyCode::KeyP => letter('P'),
        KeyCode::KeyE => letter('E'),
        KeyCode::KeyL => letter('L'),
        KeyCode::KeyF => letter('F'),
        KeyCode::KeyR => letter('R'),
        KeyCode::KeyZ => letter('Z'),
        KeyCode::KeyN => letter('N'),
        KeyCode::KeyG => letter('G'),
        KeyCode::KeyO => letter('O'),
        KeyCode::KeyH => letter('H'),
        KeyCode::Period => Some(Key::Period),
        KeyCode::Comma => Some(Key::Comma),
        KeyCode::Equal | KeyCode::NumpadAdd => Some(Key::Plus),
        KeyCode::Minus | KeyCode::NumpadSubtract => Some(Key::Minus),
        KeyCode::BracketLeft => Some(Key::BracketLeft),
        KeyCode::BracketRight => Some(Key::BracketRight),
        KeyCode::Space => Some(Key::Space),
        KeyCode::Home => Some(Key::Home),
        _ => None,
    }
}

/// Bevy can receive the press and release of a short chord in the same frame.
pub(super) fn ctrl_active(keys: &ButtonInput<KeyCode>) -> bool {
    let control = [KeyCode::ControlLeft, KeyCode::ControlRight];
    keys.any_pressed(control) || keys.any_just_pressed(control)
}

pub(super) fn search_pressed(keys: &ButtonInput<KeyCode>) -> bool {
    ctrl_active(keys) && keys.just_pressed(KeyCode::KeyF)
}

impl ObjectClicks {
    // Resolve an occupied-cell click before a shortcut can act on the previous object.
    // Control on its own can be the first half of Ctrl+Z.
    fn before_shortcut(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        table: &mut Table,
        pack: Option<&Pack>,
        window: Option<&Window>,
        gm_view: &mut ResMut<GmView>,
    ) -> bool {
        let ctrl = ctrl_active(keys);
        if self.pending.is_some()
            && keys
                .get_just_pressed()
                .any(|code| !matches!(code, KeyCode::ControlLeft | KeyCode::ControlRight))
            && let Some(pending) = self.pending.take()
        {
            self.previous = None;
            if keys.just_pressed(KeyCode::Escape)
                || (ctrl && keys.just_pressed(KeyCode::KeyZ))
                || (!ctrl && keys.just_pressed(KeyCode::Delete))
            {
                return true;
            }
            if let Some(window) = window.filter(|w| w.focused) {
                pending.commit(table, pack, window, gm_view);
            }
            table.session.begin_edit();
        }
        false
    }
}

/// The keys of the GM window, each turned into the same [`Command`] the menu gives.
pub(super) fn handle_keys(
    keys: Res<ButtonInput<KeyCode>>,
    pack: Option<Res<Pack>>,
    (menu, panel, mut clicks): (
        Res<gm_menu::GmMenu>,
        Res<panel::GmPanel>,
        ResMut<ObjectClicks>,
    ),
    mut gm_view: ResMut<GmView>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut table: ResMut<Table>,
) {
    // Letters typed into the palette's search are not commands.
    if panel.typing() || menu.searching() || menu.confirming_fog() {
        return;
    }
    if clicks.before_shortcut(
        &keys,
        &mut table,
        pack.as_deref(),
        windows.single().ok(),
        &mut gm_view,
    ) {
        return;
    }
    let ctrl = ctrl_active(&keys);
    let step = |code| i32::from(keys.just_pressed(code));
    let dx = step(KeyCode::ArrowRight) - step(KeyCode::ArrowLeft);
    let dy = step(KeyCode::ArrowDown) - step(KeyCode::ArrowUp);
    let mut commands = Vec::new();
    if dx != 0 || dy != 0 {
        commands.push(Command::Pan { dx, dy });
    }
    let editing_window = windows
        .single()
        .ok()
        .filter(|w| w.focused && !menu.is_open());
    let hovered = |window: &Window| {
        window
            .cursor_position()
            .filter(|_| !panel.over_minimap(window) && !menu.blocks_mouse())
            .and_then(|p| {
                gm_map_view(window, &gm_view).cell_at(p.x, p.y, table.session.scene.grid())
            })
            .and_then(|cell| table.session.selectable_at(cell, gm_view.layers))
    };
    let delete = !ctrl && keys.just_pressed(KeyCode::Delete);
    if delete && let Some(window) = editing_window {
        commands.extend(
            table
                .session
                .carrying
                .or_else(|| hovered(window))
                .map(Carry::remove_command),
        );
    }
    let page_up = keys.just_pressed(KeyCode::PageUp);
    let page_down = keys.just_pressed(KeyCode::PageDown);
    if !ctrl
        && !menu.is_open()
        && page_up != page_down
        && let Some(floor) = table.session.scene.adjacent_floor(page_up)
    {
        commands.push(Command::SelectFloor(floor));
    }
    if !ctrl
        && !menu.is_open()
        && keys.just_pressed(KeyCode::KeyD)
        && let Ok(window) = windows.single()
        && !panel.over_minimap(window)
        && let Some(cursor) = window.cursor_position()
        && let Some(cell) =
            gm_map_view(window, &gm_view).cell_at(cursor.x, cursor.y, table.session.scene.grid())
        && table
            .session
            .scene
            .cell(cell)
            .is_some_and(|cell| cell.kind.opening().is_some())
    {
        commands.push(Command::ToggleDoor(cell));
    }
    commands.extend(
        keys.get_just_pressed()
            .filter_map(|&code| key_of(code))
            .filter_map(|key| command_for_key(key, ctrl))
            .filter_map(|cmd| match cmd {
                Command::TurnProp if delete => None,
                Command::TurnProp => table.session.rotation_command(hovered(editing_window?)),
                _ => Some(table.session.tools.quick_action(cmd)),
            }),
    );
    for (i, key) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3]
        .into_iter()
        .enumerate()
    {
        // With the fog tool, the first three digits toggle named areas.
        if keys.just_pressed(key)
            && table.session.tools.tool() == table_core::tools::ToolKind::Fog
            && let Some(id) = table.session.scene.fog().areas().get(i).map(|a| a.id)
        {
            commands.push(Command::ToggleArea(id));
        }
    }
    // Esc first closes an open menu; then the session decides (see `Session::escape`).
    if keys.just_pressed(KeyCode::Escape)
        && !menu.is_open()
        && let Some(command) = table.session.escape()
    {
        commands.push(command);
    }
    for command in commands {
        apply(&mut table, pack.as_deref(), command);
    }
}

/// Does one GM command to the table.
pub(super) fn apply(table: &mut Table, pack: Option<&Pack>, command: Command) {
    if matches!(
        command,
        Command::NextLight
            | Command::SetAmbient(_)
            | Command::SetZoneAt(..)
            | Command::RemoveLightAt(_)
            | Command::RemovePropAt(_)
            | Command::RemoveEffectAt(_)
    ) {
        info!(?command, "Map edit command");
    }
    table.session.apply(pack.map(|p| &p.def), command);
}

/// Left mouse button over the GM map reveals fog with the brush; with Shift it hides.
pub(super) fn paint_fog(
    gm_view: Res<GmView>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    menu: Res<gm_menu::GmMenu>,
    mut table: ResMut<Table>,
) {
    let action = table.session.tools.mode().spec().action;
    let starts = mouse.just_pressed(MouseButton::Left);
    let acts = match action {
        ModeAction::FogBrush => mouse.pressed(MouseButton::Left),
        ModeAction::FogRoom => starts || mouse.just_released(MouseButton::Left),
        _ => false,
    };
    if !acts {
        return;
    }
    let grid = table.session.scene.grid();
    let cell = gm_windows
        .single()
        .ok()
        .filter(|_| !menu.blocks_mouse())
        .and_then(|window| {
            window
                .cursor_position()
                .and_then(|cursor| gm_map_view(window, &gm_view).cell_at(cursor.x, cursor.y, grid))
        });
    if action == ModeAction::FogRoom && starts {
        table.session.stroke_start = cell;
        return;
    }
    let pending_room = if action == ModeAction::FogRoom {
        table.session.stroke_start.take()
    } else {
        None
    };
    let Some(cell) = cell else {
        return;
    };
    let reveal =
        table.session.tools.fog_hide == keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if action == ModeAction::FogRoom {
        if pending_room != Some(cell) {
            return;
        }
        let cells = table_core::edit::room_cells(&table.session.scene, cell, true);
        let fog = table.session.scene.fog_mut();
        for c in cells {
            fog.set_revealed(grid, c, reveal);
        }
        return;
    }
    let brush = table.session.brush;
    // Only mark the table changed when a cell really changed, so light is not recomputed
    // on every frame while the button is held.
    let changed = table
        .bypass_change_detection()
        .session
        .scene
        .fog_mut()
        .brush(grid, cell, brush, reveal);
    if changed > 0 {
        table.set_changed();
    }
}

/// While a prop or effect is chosen, each left click on the GM map places one. The select
/// tool picks up what stands in the clicked cell and puts it down at the next click; the
/// eraser wipes props and effects off the cells under the brush while the button is held.
pub(super) fn place_on_click(
    mouse: Res<ButtonInput<MouseButton>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    gm_view: Res<GmView>,
    pack: Option<Res<Pack>>,
    menu: Res<gm_menu::GmMenu>,
    mut table: ResMut<Table>,
) {
    let action = table.session.tools.mode().spec().action;
    let hover = (action == ModeAction::Route
        && !menu.blocks_mouse()
        && (!table.session.route.is_empty() || table.session.resumed_stair.is_some()))
    .then(|| {
        let window = gm_windows.single().ok()?;
        let cursor = window.cursor_position()?;
        gm_map_view(window, &gm_view).cell_at(cursor.x, cursor.y, table.session.scene.grid())
    })
    .flatten();
    if table.session.route_preview.as_ref().map(|(p, _)| *p) != hover {
        table
            .session
            .preview_route(pack.as_deref().map(|p| &p.def), hover);
    }
    if matches!(action, ModeAction::Pointer | ModeAction::Route) {
        if mouse.just_pressed(MouseButton::Left)
            && !menu.blocks_mouse()
            && let Ok(window) = gm_windows.single()
            && let Some(cell) = window.cursor_position().and_then(|c| {
                gm_map_view(window, &gm_view).cell_at(c.x, c.y, table.session.scene.grid())
            })
        {
            let command = if action == ModeAction::Pointer {
                Command::PointAt(cell)
            } else {
                Command::RoutePoint(cell)
            };
            apply(&mut table, pack.as_deref(), command);
        }
        return;
    }
    if action == ModeAction::ScatterProps {
        if mouse.pressed(MouseButton::Left)
            && !menu.blocks_mouse()
            && let Some(pack) = pack
            && let Ok(window) = gm_windows.single()
            && let Some(cell) = gm_view.edit_cell.or_else(|| {
                window.cursor_position().and_then(|c| {
                    gm_map_view(window, &gm_view).cell_at(c.x, c.y, table.session.scene.grid())
                })
            })
            && table.session.brush_last != Some(cell)
        {
            table.session.scatter_props(&pack.def, cell);
        }
        return;
    }
    let Some(placing) = table.session.placing else {
        return;
    };
    let erasing = placing == Placing::Erase && mouse.pressed(MouseButton::Left);
    if !(mouse.just_pressed(MouseButton::Left) || erasing) || menu.blocks_mouse() {
        return;
    }
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    let grid = table.session.scene.grid();
    let Some(cell) = gm_view
        .edit_cell
        .or_else(|| gm_map_view(window, &gm_view).cell_at(cursor.x, cursor.y, grid))
    else {
        return;
    };
    if erasing && mouse.just_pressed(MouseButton::Left) {
        info!(mode = ?table.session.tools.mode(), ?cell, "Map eraser stroke started");
    }
    let command = match placing {
        Placing::Prop => Command::PlacePropAt(cell),
        Placing::Effect(kind) => Command::PlaceEffectAt(cell, kind),
        Placing::Select => {
            let props = pack.as_deref().map_or(&[][..], |p| &p.def.props[..]);
            table.session.select_visible_at(props, cell, gm_view.layers);
            return;
        }
        Placing::Erase => {
            // Only a real change marks the table changed: holding the button over bare floor
            // costs nothing.
            if table.bypass_change_detection().session.erase_at(cell) {
                table.set_changed();
            }
            return;
        }
        // Spells aim with fractions of a cell: `spells::aim_spell` places them.
        Placing::Spell(_) => return,
    };
    apply(&mut table, pack.as_deref(), command);
}

/// Shift + right click removes one item using the same priority as Delete.
pub(super) fn remove_props(
    menu: Res<gm_menu::GmMenu>,
    gm_view: Res<GmView>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    mut table: ResMut<Table>,
) {
    if menu.blocks_mouse()
        || !mouse.just_pressed(MouseButton::Right)
        || !keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
    {
        return;
    }
    let Ok(window) = gm_windows.single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    let grid = table.session.scene.grid();
    if let Some(cell) = gm_map_view(window, &gm_view).cell_at(cursor.x, cursor.y, grid) {
        let Some(target) = table
            .session
            .carrying
            .or_else(|| table.session.selectable_at(cell, gm_view.layers))
        else {
            return;
        };
        apply(&mut table, None, target.remove_command());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_control_chord_survives_a_press_and_release_in_one_frame() {
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::ControlLeft);
        keys.press(KeyCode::KeyZ);
        keys.release(KeyCode::KeyZ);
        keys.release(KeyCode::ControlLeft);

        assert!(ctrl_active(&keys));
        keys.clear();
        assert!(!ctrl_active(&keys));
    }
}
