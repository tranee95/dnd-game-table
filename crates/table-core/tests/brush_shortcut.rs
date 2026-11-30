use table_core::keys::brush_wheel_command;
use table_core::menu::Command;
use table_core::tools::Mode;

#[test]
fn alt_wheel_resizes_active_brushes_only() {
    for mode in [Mode::TerrainBrush, Mode::PropScatter, Mode::FogBrush] {
        assert_eq!(brush_wheel_command(mode, 1), Some(Command::BrushBigger));
        assert_eq!(brush_wheel_command(mode, -1), Some(Command::BrushSmaller));
        assert_eq!(brush_wheel_command(mode, 0), None);
    }
    for mode in [Mode::Select, Mode::PropPlace, Mode::SpellCast] {
        assert_eq!(brush_wheel_command(mode, 1), None);
    }
}
