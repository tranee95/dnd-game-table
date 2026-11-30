//! The keys of the GM window and the commands they give, in one table. The ribbon and the
//! menus show keys from the same names, and a test keeps them equal.

use crate::menu::Command;
use crate::tools::{Mode, ToolKind};

/// A key the editor listens to, without the windowing library's names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A letter, in upper case.
    Letter(char),
    Period,
    Comma,
    Plus,
    Minus,
    BracketLeft,
    BracketRight,
    Tab,
    Space,
    Home,
}

/// A step of Alt + wheel over the GM map changes the active brush size.
#[must_use]
pub const fn brush_wheel_command(mode: Mode, step: i32) -> Option<Command> {
    if !mode.uses_brush() || step == 0 {
        return None;
    }
    if step > 0 {
        Some(Command::BrushBigger)
    } else {
        Some(Command::BrushSmaller)
    }
}

/// The command a key gives; `ctrl` is held. Arrows, Esc, the digits and the keys the palette
/// takes are not here: they depend on what is open.
#[must_use]
pub fn command_for_key(key: Key, ctrl: bool) -> Option<Command> {
    if ctrl {
        return match key {
            Key::Letter('S') => Some(Command::SaveScene),
            Key::Letter('Z') => Some(Command::Undo),
            _ => None,
        };
    }
    let command = match key {
        Key::Period => Command::TurnClockwise,
        Key::Comma => Command::TurnCounterclockwise,
        Key::Plus => Command::CellBigger,
        Key::Minus => Command::CellSmaller,
        Key::BracketLeft => Command::BrushSmaller,
        Key::BracketRight => Command::BrushBigger,
        Key::Tab => Command::ToggleEditor,
        Key::Space => Command::ToggleCurtain,
        Key::Home => Command::ZoomFit,
        Key::Letter('R') => Command::TurnProp,
        Key::Letter('N') => Command::NextLight,
        Key::Letter('G') => Command::ToggleGrid,
        Key::Letter('H') => Command::SetMode(Mode::Hand),
        Key::Letter(letter) => {
            let tool = ToolKind::ALL
                .into_iter()
                .find(|t| t.key().chars().eq([letter]))?;
            Command::SetToolKind(tool)
        }
    };
    Some(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_is_picked_by_the_key_it_shows() {
        for tool in ToolKind::ALL {
            let letter = tool.key().chars().next().unwrap();
            assert_eq!(
                command_for_key(Key::Letter(letter), false),
                Some(Command::SetToolKind(tool)),
                "{tool:?} shows the key {letter}"
            );
        }
    }

    #[test]
    fn tool_keys_are_all_different() {
        let keys: Vec<&str> = ToolKind::ALL.iter().map(|t| t.key()).collect();
        for (i, key) in keys.iter().enumerate() {
            assert!(!keys[i + 1..].contains(key), "{key} picks two tools");
        }
    }

    #[test]
    fn undo_and_save_have_distinct_control_shortcuts() {
        assert_eq!(command_for_key(Key::Letter('Z'), true), Some(Command::Undo));
        assert_eq!(
            command_for_key(Key::Letter('S'), true),
            Some(Command::SaveScene)
        );
        assert_eq!(command_for_key(Key::Letter('W'), true), None);
        assert_eq!(command_for_key(Key::Space, true), None);
        assert_eq!(
            command_for_key(Key::Letter('S'), false),
            Some(Command::SetToolKind(ToolKind::Select))
        );
    }

    #[test]
    fn the_other_keys_give_their_commands() {
        let cases = [
            (Key::Space, Command::ToggleCurtain),
            (Key::Tab, Command::ToggleEditor),
            (Key::Home, Command::ZoomFit),
            (Key::Plus, Command::CellBigger),
            (Key::Minus, Command::CellSmaller),
            (Key::BracketLeft, Command::BrushSmaller),
            (Key::BracketRight, Command::BrushBigger),
            (Key::Letter('R'), Command::TurnProp),
            (Key::Letter('N'), Command::NextLight),
            (Key::Letter('G'), Command::ToggleGrid),
        ];
        for (key, command) in cases {
            assert_eq!(command_for_key(key, false), Some(command), "{key:?}");
        }
    }

    #[test]
    fn keys_of_the_old_editor_do_nothing() {
        for letter in ['B', 'U', 'K', 'X', 'C', 'V', 'Q', 'D', 'A', 'T'] {
            assert_eq!(
                command_for_key(Key::Letter(letter), false),
                None,
                "{letter}"
            );
        }
    }
}
