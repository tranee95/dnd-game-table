//! The GM's right-click menu: every action the keys do, plus actions on the clicked cell.
//! Keys and the menu both produce a [`Command`], so they always do the same thing.

use crate::fog::FogAreaId;
use crate::grid::CellPos;
use crate::scene::Scene;

/// One thing the GM can do to the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    TurnClockwise,
    TurnCounterclockwise,
    /// Moves the view in screen directions, in whole cells.
    Pan {
        dx: i32,
        dy: i32,
    },
    CenterOn(CellPos),
    CellBigger,
    CellSmaller,
    RevealAt(CellPos),
    HideAt(CellPos),
    ToggleArea(FogAreaId),
    BrushBigger,
    BrushSmaller,
    ToggleDoor(CellPos),
    NextLight,
    NextTheme,
    PlacePropAt(CellPos),
    RemovePropAt(CellPos),
    NextProp,
    PrevProp,
    TurnProp,
}

/// A line of the menu: a section title (no command) or an action with its key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuEntry {
    pub label: String,
    /// The key that does the same, shown at the right edge; empty when there is none.
    pub key: &'static str,
    pub command: Option<Command>,
}

/// What the menu shows besides the scene: the GM's current tools.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuInfo {
    /// Name of the prop the GM would place, if a texture pack is loaded.
    pub prop_name: Option<String>,
    pub brush: u32,
    /// Turn of the prop the GM would place, in degrees.
    pub prop_turn: u32,
}

/// The menu for a right click on `cell` (`None` when the click missed the map).
#[must_use]
pub fn context_menu(scene: &Scene, cell: Option<CellPos>, info: &MenuInfo) -> Vec<MenuEntry> {
    let _ = (scene, cell, info);
    Vec::new()
}

/// Height of one menu line and the menu's width, in logical pixels of the GM window.
pub const ROW_HEIGHT: f32 = 26.0;
pub const MENU_WIDTH: f32 = 400.0;

/// Where an open menu lies in the GM window (logical pixels, origin at the top-left).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuLayout {
    pub left: f32,
    pub top: f32,
    pub rows: usize,
}

impl MenuLayout {
    /// Opens the menu with its corner at the click, moved so it stays inside the window.
    #[must_use]
    pub fn place(x: f32, y: f32, rows: usize, window_width: f32, window_height: f32) -> Self {
        let _ = (x, y, window_width, window_height);
        Self {
            left: 0.0,
            top: 0.0,
            rows,
        }
    }

    #[must_use]
    pub fn height(&self) -> f32 {
        0.0
    }

    /// The line under a point, if the point is on the menu.
    #[must_use]
    pub fn row_at(&self, x: f32, y: f32) -> Option<usize> {
        let _ = (x, y);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::{DEMO_DOOR, demo_tavern};

    fn info() -> MenuInfo {
        MenuInfo {
            prop_name: Some("Бочка".into()),
            brush: 1,
            prop_turn: 0,
        }
    }

    fn commands(entries: &[MenuEntry]) -> Vec<Command> {
        entries.iter().filter_map(|e| e.command).collect()
    }

    fn label_of(entries: &[MenuEntry], command: Command) -> String {
        entries
            .iter()
            .find(|e| e.command == Some(command))
            .map(|e| e.label.clone())
            .unwrap_or_else(|| panic!("no {command:?} in {entries:#?}"))
    }

    #[test]
    fn every_key_action_is_in_the_menu() {
        let scene = demo_tavern();
        for cell in [None, Some(CellPos::new(5, 5))] {
            let got = commands(&context_menu(&scene, cell, &info()));
            for want in [
                Command::TurnClockwise,
                Command::TurnCounterclockwise,
                Command::CellBigger,
                Command::CellSmaller,
                Command::BrushBigger,
                Command::BrushSmaller,
                Command::NextLight,
                Command::NextTheme,
                Command::NextProp,
                Command::PrevProp,
                Command::TurnProp,
            ] {
                assert!(got.contains(&want), "{want:?} missing for {cell:?}");
            }
            for area in scene.fog().areas() {
                assert!(got.contains(&Command::ToggleArea(area.id)));
            }
        }
    }

    #[test]
    fn click_outside_the_map_has_no_cell_actions() {
        let got = commands(&context_menu(&demo_tavern(), None, &info()));
        assert!(!got.iter().any(|c| matches!(
            c,
            Command::CenterOn(_)
                | Command::RevealAt(_)
                | Command::HideAt(_)
                | Command::ToggleDoor(_)
                | Command::PlacePropAt(_)
                | Command::RemovePropAt(_)
        )));
    }

    #[test]
    fn click_on_floor_offers_cell_actions() {
        let cell = CellPos::new(6, 6);
        let got = commands(&context_menu(&demo_tavern(), Some(cell), &info()));
        for want in [
            Command::CenterOn(cell),
            Command::RevealAt(cell),
            Command::HideAt(cell),
            Command::PlacePropAt(cell),
        ] {
            assert!(got.contains(&want), "{want:?}");
        }
        assert!(!got.contains(&Command::ToggleDoor(cell)));
        assert!(!got.contains(&Command::RemovePropAt(cell)));
    }

    #[test]
    fn place_names_the_chosen_prop() {
        let cell = CellPos::new(6, 6);
        let entries = context_menu(&demo_tavern(), Some(cell), &info());
        assert!(label_of(&entries, Command::PlacePropAt(cell)).contains("Бочка"));
        let none = MenuInfo {
            prop_name: None,
            ..info()
        };
        let got = commands(&context_menu(&demo_tavern(), Some(cell), &none));
        assert!(!got.contains(&Command::PlacePropAt(cell)));
    }

    #[test]
    fn click_on_a_door_opens_or_closes_it() {
        let mut scene = demo_tavern();
        let entries = context_menu(&scene, Some(DEMO_DOOR), &info());
        assert_eq!(
            label_of(&entries, Command::ToggleDoor(DEMO_DOOR)),
            "Открыть дверь"
        );
        scene.toggle_door(DEMO_DOOR).unwrap();
        let entries = context_menu(&scene, Some(DEMO_DOOR), &info());
        assert_eq!(
            label_of(&entries, Command::ToggleDoor(DEMO_DOOR)),
            "Закрыть дверь"
        );
    }

    #[test]
    fn click_on_a_prop_can_remove_it() {
        let scene = demo_tavern();
        let cell = scene.objects()[0].pos;
        let got = commands(&context_menu(&scene, Some(cell), &info()));
        assert!(got.contains(&Command::RemovePropAt(cell)));
    }

    #[test]
    fn rooms_say_whether_they_open_or_close() {
        let mut scene = demo_tavern();
        let area = scene.fog().areas()[0].clone();
        let entries = context_menu(&scene, None, &info());
        let label = label_of(&entries, Command::ToggleArea(area.id));
        assert!(
            label.contains("Открыть") && label.contains(&area.name),
            "{label}"
        );
        let grid = scene.grid();
        scene.fog_mut().set_area(grid, area.id, true);
        let entries = context_menu(&scene, None, &info());
        assert!(label_of(&entries, Command::ToggleArea(area.id)).contains("Закрыть"));
    }

    #[test]
    fn sections_have_titles() {
        let entries = context_menu(&demo_tavern(), Some(CellPos::new(6, 6)), &info());
        assert!(entries[0].command.is_none(), "starts with a title");
        assert!(entries.iter().filter(|e| e.command.is_none()).count() >= 3);
    }

    #[test]
    fn menu_opens_at_the_click() {
        let m = MenuLayout::place(100.0, 50.0, 10, 1280.0, 720.0);
        assert_eq!((m.left, m.top), (100.0, 50.0));
        assert!((m.height() - 10.0 * ROW_HEIGHT).abs() < 1e-3);
    }

    #[test]
    fn menu_stays_inside_the_window() {
        let m = MenuLayout::place(1250.0, 700.0, 10, 1280.0, 720.0);
        assert!(m.left + MENU_WIDTH <= 1280.0 && m.left >= 0.0);
        assert!(m.top + m.height() <= 720.0 && m.top >= 0.0);
        // Taller than the window: it starts at the top.
        let tall = MenuLayout::place(10.0, 300.0, 100, 1280.0, 720.0);
        assert!(tall.top.abs() < 1e-3);
    }

    #[test]
    fn row_under_the_pointer() {
        let m = MenuLayout::place(100.0, 50.0, 10, 1280.0, 720.0);
        assert_eq!(m.row_at(110.0, 51.0), Some(0));
        assert_eq!(m.row_at(110.0, 50.0 + ROW_HEIGHT * 2.5), Some(2));
        assert_eq!(m.row_at(110.0, 50.0 + ROW_HEIGHT * 10.0 + 1.0), None);
        assert_eq!(m.row_at(99.0, 60.0), None);
        assert_eq!(m.row_at(100.0 + MENU_WIDTH + 1.0, 60.0), None);
    }
}
