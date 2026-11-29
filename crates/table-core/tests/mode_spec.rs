use table_core::ribbon::Icon;
use table_core::tools::{Mode, ToolKind};

#[test]
fn every_mode_spec_matches_its_tool_and_ribbon() {
    for tool in ToolKind::ALL {
        for &mode in tool.modes() {
            let spec = mode.spec();
            assert_eq!(spec.tool, tool);
            assert_eq!(spec.icon, table_core::ribbon::mode_icon(mode));
            assert_eq!(spec.uses_brush, mode.uses_brush());
            assert_eq!(spec.name, mode.name());
            assert_eq!(spec.hint, mode.hint());
        }
    }
}

#[test]
fn room_modes_keep_their_own_ribbon_metadata() {
    let fill = Mode::TerrainFill.spec();
    assert_eq!(fill.icon, Icon::Fill);
    assert_eq!(fill.name, "Залить комнату");
    assert!(!fill.uses_brush);

    let fog = Mode::FogRoom.spec();
    assert_eq!(fog.icon, Icon::Room);
    assert_eq!(fog.name, "Показать комнату");
    assert!(!fog.uses_brush);
}
