use table_core::keys::{Key, command_for_key};
use table_core::menu::Command;
use table_core::palette::Tab;
use table_core::tools::{Mode, ModeAction, ToolKind};

#[test]
fn doors_and_secret_doors_have_their_own_tool_and_palette_tab() {
    assert_eq!(Mode::Door.tool(), ToolKind::Doors);
    assert_eq!(Mode::SecretDoor.tool(), ToolKind::Doors);
    assert!(!ToolKind::Walls.modes().contains(&Mode::Door));
    assert!(Tab::ALL.contains(&Tab::Doors));
}

#[test]
fn hand_has_a_dedicated_non_painting_mode() {
    assert_eq!(ToolKind::Hand.modes(), &[Mode::Hand]);
    assert_eq!(Mode::Hand.spec().action, ModeAction::PanCamera);
    assert!(!Mode::Hand.uses_brush());
    assert_eq!(
        command_for_key(Key::Letter('H'), false),
        Some(Command::SetToolKind(ToolKind::Hand))
    );
}
