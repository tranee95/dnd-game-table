//! The right-click menu in the GM window: every key action, plus actions on the clicked cell.
//! What the menu holds and where it lies comes from `table-core`; this only draws it and
//! passes the chosen command on.

mod search;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::window::PrimaryWindow;
use table_core::cell_menu::{Here, balcony_menu, context_menu, thing_menu};
use table_core::edit::Tool;
use table_core::grid::CellPos;
use table_core::menu::{Command, MenuEntry, MenuInfo, MenuLayout, ROW_HEIGHT};
use table_core::scene::{Rotation, ThemeId};
use table_core::spells::SPELLS;

use table_core::session::Carry;

use super::{GmView, Table, apply, gm_map_view, ui_font};
use crate::textures::Pack;

const Z_MENU: f32 = 20.0;
const BORDER: f32 = 1.0;
const PAD: f32 = 12.0;
const MENU_BACK: Color = Color::srgba(0.07, 0.065, 0.06, 0.97);
const MENU_EDGE: Color = Color::srgb(0.45, 0.36, 0.22);
const HOVER: Color = Color::srgb(0.32, 0.24, 0.13);
const TITLE: Color = Color::srgb(0.86, 0.7, 0.4);
const LABEL: Color = Color::srgb(0.93, 0.91, 0.86);
const KEY: Color = Color::srgb(0.6, 0.58, 0.54);

#[derive(Resource, Default)]
#[allow(clippy::struct_excessive_bools)]
pub(super) struct GmMenu {
    open: Option<OpenMenu>,
    search: Option<search::Search>,
    pub(super) chosen_tile: Option<String>,
    /// The left button chose from or closed the menu: fog painting waits until it is let go.
    swallow: bool,
    over_minimap: bool,
    /// Keep the release with the minimap even if it folded away on press.
    minimap_press: bool,
    /// The drawing is out of date.
    dirty: bool,
    pub(super) floor_popup: bool,
}

struct OpenMenu {
    layout: MenuLayout,
    entries: Vec<MenuEntry>,
    hover: Option<usize>,
}

impl GmMenu {
    #[cfg(test)]
    pub(super) fn open_layout(&self) -> Option<MenuLayout> {
        self.open.as_ref().map(|menu| menu.layout)
    }

    #[cfg(test)]
    pub(super) fn command_point(&self, command: Command) -> Option<Vec2> {
        let menu = self.open.as_ref()?;
        let row = menu
            .entries
            .iter()
            .position(|entry| entry.command == Some(command))?;
        let (x, y) = menu.layout.row_corner(row);
        Some(Vec2::new(x + 12.0, y + ROW_HEIGHT / 2.0))
    }

    pub(super) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub(super) fn confirming_fog(&self) -> bool {
        self.open.as_ref().is_some_and(|m| {
            m.entries
                .iter()
                .any(|e| matches!(e.command, Some(Command::RevealAll | Command::HideAll)))
        })
    }

    /// True while the mouse belongs to the menu.
    pub(super) fn blocks_mouse(&self) -> bool {
        self.blocks_panel() || self.minimap_pointer()
    }

    pub(super) fn minimap_pointer(&self) -> bool {
        self.over_minimap || self.minimap_press
    }

    pub(super) fn blocks_panel(&self) -> bool {
        self.open.is_some() || self.swallow
    }

    /// Opens a list of entries with its top-left corner here, as a menu-bar title does.
    pub(super) fn open_at(&mut self, entries: Vec<MenuEntry>, x: f32, y: f32, window: &Window) {
        self.floor_popup = false;
        let layout = MenuLayout::place(x, y, entries.len(), window.width(), window.height());
        self.open = Some(OpenMenu {
            hover: None,
            layout,
            entries,
        });
        self.dirty = true;
    }

    pub(super) fn open_floor_popup(
        &mut self,
        scene: &table_core::scene::Scene,
        manage: bool,
        window: &Window,
    ) {
        let entries = table_core::toolbar::floor_popup(scene, manage);
        let (_, button) = table_core::layout::floor_buttons(window.width(), window.height())[0];
        #[allow(clippy::cast_precision_loss)]
        let y = button.y - entries.len() as f32 * ROW_HEIGHT;
        let width = entries
            .iter()
            .map(|e| table_core::toolbar::label_width(&e.label, 19.) + 24.)
            .fold(266., f32::max)
            .min(window.width());
        let mut layout = MenuLayout::place_with_width(
            button.x,
            y,
            entries.len(),
            window.width(),
            button.y,
            width,
        );
        // Keep the whole menu above the floor shortcuts, even when it wraps.
        #[allow(clippy::cast_precision_loss)]
        let columns = layout.columns() as f32;
        layout.column_width = width.min(window.width() / columns);
        self.open = Some(OpenMenu {
            entries,
            layout,
            hover: None,
        });
        self.dirty = true;
        self.floor_popup = true;
    }

    pub(super) fn select_floor_entry(&mut self, table: &mut Table, window: &Window, cursor: Vec2) {
        let selection = self.open.as_ref().and_then(|o| {
            let row = o.layout.row_at(cursor.x, cursor.y)?;
            let entry = o.entries.get(row)?;
            Some((entry.command, matches!(entry.label.as_str(), "↑" | "↓")))
        });
        if matches!(selection, Some((None, _))) {
            self.swallow_click();
            return;
        }
        self.close();
        if let Some((Some(command), arrow)) = selection {
            table.session.apply(None, command);
            if arrow && matches!(command, Command::SelectFloor(_)) {
                self.open_floor_popup(&table.session.scene, false, window);
            }
        }
        self.swallow_click();
    }

    /// The left button did something already: fog painting and drawing wait until it is let go.
    pub(super) fn swallow_click(&mut self) {
        self.swallow = true;
    }

    pub(super) fn release_click(&mut self) {
        self.swallow = false;
    }

    pub(super) fn close(&mut self) {
        self.search = None;
        self.floor_popup = false;
        if self.open.take().is_some() {
            self.dirty = true;
        }
    }
}

/// What the menus need to know about the table to say what each line does.
pub(super) fn menu_info(table: &Table, pack: Option<&Pack>) -> MenuInfo {
    MenuInfo {
        prop_name: pack
            .and_then(|p| p.def.props.get(table.session.prop))
            .map(|p| p.display_name().to_owned()),
        route_feet: table.session.preview_feet(),
        ambient: table.session.scene.ambient,
        brush: table.session.brush,
        prop_turn: match table.session.rotation {
            Rotation::R0 => 0,
            Rotation::R90 => 90,
            Rotation::R180 => 180,
            Rotation::R270 => 270,
        },
        editing: table.session.editing,
        tool: table.session.tool,
        paint: table.session.paint,
        looks: pack.map_or_else(Vec::new, |p| {
            let theme = table.session.stroke_theme().unwrap_or_else(|| {
                table
                    .session
                    .scene
                    .cell(CellPos::new(0, 0))
                    .map_or(ThemeId(0), |c| c.theme)
            });
            p.def
                .choices(theme, table.session.paint.kind())
                .iter()
                .map(|m| m.display_name().to_owned())
                .collect()
        }),
        look: table.session.look,
        placing: table.session.placing,
        tools: table.session.tools.clone(),
        in_campaign: table.session.in_campaign,
        carrying: table.session.carrying.and_then(|carry| match carry {
            Carry::Object(id) => {
                let object = table.session.scene.objects().iter().find(|o| o.id == id)?;
                Some(
                    pack.and_then(|p| p.def.prop(&object.prop))
                        .map_or_else(|| object.prop.clone(), |p| p.display_name().to_owned()),
                )
            }
            Carry::Light(id) => Some(table_core::game_tools::light_name(id)),
            Carry::Effect(id) => {
                let effect = table.session.scene.effects().iter().find(|e| e.id == id)?;
                Some(effect.kind.name().to_owned())
            }
        }),
        spells: table.session.spells.len(),
        curtain: table.session.curtain.is_closed(),
        ..MenuInfo::default()
    }
}

/// What the short menu needs to know about one cell: the names of what stands in it.
fn here_at(table: &Table, pack: Option<&Pack>, cell: CellPos) -> Here {
    let scene = &table.session.scene;
    Here {
        active: Some(table.session.tools.tool()),
        props: scene
            .objects()
            .iter()
            .filter(|o| o.covers(cell))
            .map(|object| {
                let name = pack
                    .and_then(|p| p.def.prop(&object.prop))
                    .map_or_else(|| object.prop.clone(), |p| p.display_name().to_owned());
                (object.id, name)
            })
            .collect(),
        casts: table
            .session
            .spells
            .iter()
            .rev()
            .filter(|s| s.cells.contains(&cell))
            .filter_map(|s| Some((s.into(), SPELLS.get(s.spell)?.display_name().to_owned())))
            .collect(),
        spell: table
            .session
            .spells
            .iter()
            .rev()
            .find(|s| s.cells.contains(&cell))
            .and_then(|s| SPELLS.get(s.spell))
            .map(|s| s.display_name().to_owned()),
        spells: table.session.spells.len(),
        looks: match (pack, scene.cell(cell)) {
            (Some(p), Some(at)) => p
                .def
                .choices(at.theme, at.kind)
                .iter()
                .map(|m| m.display_name().to_owned())
                .collect(),
            _ => Vec::new(),
        },
    }
}

/// The menu info with what the GM window shows: layers, grid and the table's frame.
pub(super) fn with_view(info: MenuInfo, view: &GmView) -> MenuInfo {
    MenuInfo {
        layers: view.layers,
        grid: view.grid,
        table_frame: view.table_frame,
        ..info
    }
}

/// A piece of the drawn menu.
#[derive(Component)]
pub(super) struct MenuPart;

fn shift(keys: &ButtonInput<KeyCode>) -> bool {
    keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
}

fn open_cell_menu(
    menu: &mut GmMenu,
    table: &Table,
    pack: Option<&Pack>,
    window: &Window,
    gm_view: &GmView,
    cursor: Vec2,
) {
    let grid = table.session.scene.grid();
    let cell = gm_map_view(window, gm_view).cell_at(cursor.x, cursor.y, grid);
    let here = cell.map(|c| here_at(table, pack, c)).unwrap_or_default();
    let mut entries = context_menu(&table.session.scene, cell, &here);
    if let Some(confirm) = table_core::cell_menu::confirm_stair_exit(&table.session, cell) {
        entries.insert(0, confirm);
    }
    if entries.is_empty() {
        menu.close();
        return;
    }
    let layout = MenuLayout::place(
        cursor.x,
        cursor.y,
        entries.len(),
        window.width(),
        window.height(),
    );
    menu.floor_popup = false;
    menu.open = Some(OpenMenu {
        hover: layout.row_at(cursor.x, cursor.y),
        layout,
        entries,
    });
    menu.dirty = true;
}

fn backtrack(
    table: &mut Table,
    menu: &GmMenu,
    window: &Window,
    gm_view: &GmView,
    cursor: Vec2,
) -> bool {
    table.session.drawing_points()
        && !menu.is_open()
        && super::gm_map_view(window, gm_view)
            .cell_coordinate(cursor.x, cursor.y, table.session.scene.grid())
            .is_some()
        && table.session.pop_wall_point()
}

/// Right click opens the menu, a left click on a line does it, anything else closes it.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(super) fn handle_menu(
    mut aim: Option<ResMut<super::spells::SpellAim>>,
    panel: Res<super::panel::GmPanel>,
    mut typed: MessageReader<bevy::input::keyboard::KeyboardInput>,
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    gm_view: Res<GmView>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
    pack: Option<Res<Pack>>,
    mut table: ResMut<Table>,
    mut menu: ResMut<GmMenu>,
) {
    // Suppress the closing frame (including its wheel) and a held click,
    // but never the next press, even if no idle frame occurred between them.
    if menu.swallow && (!mouse.pressed(MouseButton::Left) || mouse.just_pressed(MouseButton::Left))
    {
        menu.release_click();
    }

    let Ok(window) = gm_windows.single() else {
        return;
    };
    menu.over_minimap = panel.over_minimap(window);
    if mouse.just_pressed(MouseButton::Left) {
        menu.minimap_press = menu.over_minimap && !menu.is_open() && !menu.searching();
    } else if !mouse.pressed(MouseButton::Left) && !mouse.just_released(MouseButton::Left) {
        menu.minimap_press = false;
    }
    let confirming = menu.confirming_fog();
    if confirming && (keys.just_pressed(KeyCode::Escape) || mouse.just_pressed(MouseButton::Right))
    {
        menu.close();
        menu.swallow_click();
        return;
    }
    if !confirming
        && menu.search_input(
            &mut table,
            pack.as_deref(),
            window,
            &keys,
            &mouse,
            &mut typed,
            &mut wheel,
        )
    {
        return;
    }
    if menu.over_minimap && !menu.is_open() {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        menu.close();
    }
    let Some(cursor) = window.cursor_position() else {
        // Nothing stays lit once the mouse leaves the window.
        if let Some(open) = menu.open.as_mut()
            && open.hover.take().is_some()
        {
            menu.dirty = true;
        }
        return;
    };
    let floor_command =
        table_core::layout::floor_command_at(window.width(), window.height(), cursor.x, cursor.y);
    if mouse.just_pressed(MouseButton::Right) && !shift(&keys) {
        if backtrack(&mut table, &menu, window, &gm_view, cursor) {
            return;
        }
        if !menu.is_open()
            && table.session.wall_active()
            && super::gm_map_view(window, &gm_view)
                .cell_coordinate(cursor.x, cursor.y, table.session.scene.grid())
                .is_some()
        {
            table.session.cancel_wall_gesture();
            return;
        }
        if floor_command == Some(Command::CycleFloor) {
            menu.open_floor_popup(&table.session.scene, true, window);
            return;
        }
        // The right button first ends a line of points being drawn.
        if table.session.editing
            && table.session.tool == Tool::Line
            && table.session.stroke_start.is_some()
        {
            table.session.stroke_start = None;
            return;
        }
        // The right button over the panel is the panel's: it keeps favourites.
        if super::editor_layout(window)
            .side
            .is_some_and(|s| s.contains(cursor.x, cursor.y))
        {
            return;
        }
        if !menu.is_open()
            && let Some(aim) = aim.as_deref_mut()
            && aim.origin.is_some()
            && super::gm_map_view(window, &gm_view)
                .cell_at(cursor.x, cursor.y, table.session.scene.grid())
                .is_some()
        {
            *aim = default();
            return;
        }
        // What the select tool carries is put back by the right button.
        if table.session.carrying.is_some() {
            table.session.clear_selection();
            return;
        }
        open_cell_menu(&mut menu, &table, pack.as_deref(), window, &gm_view, cursor);
        return;
    }
    if menu.floor_popup && mouse.just_pressed(MouseButton::Left) {
        if let Some(command) = floor_command {
            menu.close();
            if command != Command::CycleFloor {
                table.session.apply(None, command);
            }
            menu.swallow_click();
        } else {
            menu.select_floor_entry(&mut table, window, cursor);
        }
        return;
    }
    let Some(open) = menu.open.as_mut() else {
        return;
    };
    let hover = open
        .layout
        .row_at(cursor.x, cursor.y)
        .filter(|&row| open.entries.get(row).is_some_and(|e| e.command.is_some()));
    if hover != open.hover {
        open.hover = hover;
        menu.dirty = true;
    }
    if mouse.just_pressed(MouseButton::Left) {
        let command = menu
            .open
            .as_ref()
            .and_then(|o| o.hover.and_then(|row| o.entries[row].command));
        if let Some(entries) = command.and_then(|cmd| submenu(&table, pack.as_deref(), cmd)) {
            if let Some(open) = menu.open.as_ref() {
                let (x, y) = (open.layout.left, open.layout.top);
                menu.open_at(entries, x, y, window);
                menu.swallow = true;
            }
            return;
        }
        if let Some(Command::SelectFloor(floor)) = command {
            table.session.select_floor(floor);
            menu.open_floor_popup(&table.session.scene, false, window);
            menu.swallow_click();
            return;
        }
        if let Some(command) = command {
            apply(&mut table, pack.as_deref(), command);
        }
        menu.close();
        // A click on the menu bar closes this list and goes on to the bar, so another
        // title or a button works at once; anywhere else the click ends here.
        let on_bar = cursor.y < super::gm_bar::bars_bottom(window.width());
        if confirming || command.is_some() || !on_bar {
            menu.swallow = true;
        }
    }
}

fn entry_space(
    menu: &GmMenu,
    entry: &MenuEntry,
    table: Option<&Table>,
    width: f32,
) -> (&'static str, f32) {
    let key = if menu.floor_popup
        && !matches!(entry.label.as_str(), "↑" | "↓")
        && let Some(Command::SelectFloor(index)) = entry.command
        && let Some(t) = table
        && index == t.session.table_floor()
    {
        if t.session.curtain.is_closed() {
            crate::tr!("Под шторкой", "Covered")
        } else {
            crate::tr!("На столе", "On table")
        }
    } else {
        entry.key
    };
    let space = width
        - if key.is_empty() {
            0.
        } else {
            table_core::toolbar::label_width(key, 13.)
        };
    (key, space)
}

/// Draws the open menu over the GM window, again only when it changed.
#[allow(clippy::too_many_arguments)]
pub(super) fn redraw_menu(
    table: Option<Res<Table>>,
    mut commands: Commands,
    mut menu: ResMut<GmMenu>,
    old: Query<Entity, With<MenuPart>>,
    mut roof_tiles: Local<super::roof::Tiles>,
    pack: Option<Res<Pack>>,
    mut images: Option<ResMut<Assets<Image>>>,
    gm_windows: Query<&Window, With<PrimaryWindow>>,
) {
    if !menu.dirty {
        return;
    }
    menu.dirty = false;
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let (Some(open), Ok(window)) = (menu.open.as_ref(), gm_windows.single()) else {
        return;
    };
    // GM camera: world origin at the window center, y up.
    let to_world = |x: f32, y: f32| Vec2::new(x - window.width() / 2.0, window.height() / 2.0 - y);
    let layout = &open.layout;
    let (width, height) = (layout.width(), layout.height());
    let center = to_world(layout.left + width / 2.0, layout.top + height / 2.0);
    commands.spawn((
        MenuPart,
        Sprite::from_color(MENU_EDGE, Vec2::new(width, height) + 2.0 * BORDER),
        Transform::from_xyz(center.x, center.y, Z_MENU),
    ));
    commands.spawn((
        MenuPart,
        Sprite::from_color(MENU_BACK, Vec2::new(width, height)),
        Transform::from_xyz(center.x, center.y, Z_MENU + 0.1),
    ));
    for (row, entry) in open.entries.iter().enumerate() {
        let (row_left, top) = layout.row_corner(row);
        let middle = top + ROW_HEIGHT / 2.0;
        if open.hover == Some(row)
            || matches!(entry.command, Some(Command::SelectFloor(_)))
                && entry.label.starts_with('•')
        {
            let at = to_world(row_left + layout.column_width / 2.0, middle);
            commands.spawn((
                MenuPart,
                Sprite::from_color(HOVER, Vec2::new(layout.column_width, ROW_HEIGHT)),
                Transform::from_xyz(at.x, at.y, Z_MENU + 0.2),
            ));
        }
        let (size, color) = if entry.command.is_some() {
            (15.0, LABEL)
        } else {
            (13.0, TITLE)
        };
        let indent = if entry.command.is_some() {
            PAD + 8.0
        } else {
            PAD
        };
        let (key, space) =
            entry_space(&menu, entry, table.as_deref(), layout.column_width - indent);
        let at = to_world(row_left + indent, middle);
        commands.spawn((
            MenuPart,
            Text2d::new(super::library_draw::fitted_label(&entry.label, space, size)),
            ui_font(size),
            TextColor(color),
            Anchor::CENTER_LEFT,
            Transform::from_xyz(at.x, at.y, Z_MENU + 0.3),
        ));
        if let Some(Command::EditRoof(_, _, table_core::scene::RoofEdit::Finish(material))) =
            entry.command
            && let Some(images) = images.as_deref_mut()
            && let Some(pack) = pack.as_deref()
        {
            let pos = CellPos::new(0, 0);
            let sprite = roof_tiles.sprite(
                images,
                pack,
                material,
                table_core::render::RoofTile::full(pos),
                None,
                ROW_HEIGHT - 4.0,
            );
            let at = to_world(row_left + layout.column_width - ROW_HEIGHT, middle);
            commands.spawn((
                MenuPart,
                sprite,
                Transform::from_xyz(at.x, at.y, Z_MENU + 0.4),
            ));
        }
        if !key.is_empty() {
            let at = to_world(row_left + layout.column_width - PAD, middle);
            commands.spawn((
                MenuPart,
                Text2d::new(key),
                ui_font(13.0),
                TextColor(KEY),
                Anchor::CENTER_RIGHT,
                Transform::from_xyz(at.x, at.y, Z_MENU + 0.3),
            ));
        }
    }
}

fn submenu(table: &Table, pack: Option<&Pack>, command: Command) -> Option<Vec<MenuEntry>> {
    let scene = &table.session.scene;
    match command {
        Command::Game(table_core::game_tools::GameAction::AskFog(reveal)) => {
            Some(table_core::game_tools::fog_confirmation(reveal))
        }
        Command::StairScale(cell, feet) => Some(table_core::cell_menu::stair_scale(
            &table.session,
            cell,
            feet,
        )),
        Command::StairMenu(cell) => Some(table_core::cell_menu::stair_menu(
            &table.session,
            cell,
            pack.map(|p| &p.def),
        )),
        Command::BalconyMenu(cell) => Some(balcony_menu(scene, cell, None)),
        Command::BalconySide(cell, side) => Some(balcony_menu(scene, cell, Some(side))),
        Command::MenuFor(cell, thing) => {
            let here = here_at(table, pack, cell);
            Some(thing_menu(scene, cell, thing, &here))
        }
        _ => None,
    }
}
