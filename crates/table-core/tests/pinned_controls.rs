use table_core::layout::EditorLayout;
use table_core::palette::PaletteLayout;

#[test]
fn pinned_keyboard_controls_take_focus_from_the_campaign_dock() {
    let layout = EditorLayout::new(1280.0, 720.0, 92.0);
    assert!(layout.takes_editor_focus(44.0, 50.0, &table_core::tools::ToolState::default()));
    let undo = table_core::layout::undo_button(1280., 720.);
    assert!(layout.takes_editor_focus(
        undo.x + 1.,
        undo.y + 1.,
        &table_core::tools::ToolState::default()
    ));
    let side = layout.side.unwrap_or_else(|| panic!("palette is visible"));
    let palette = PaletteLayout::place(side, &[], 0, 0);
    assert!(layout.takes_editor_focus(
        palette.search.x + 2.0,
        palette.search.y + 2.0,
        &table_core::tools::ToolState::default()
    ));
    assert!(!layout.takes_editor_focus(
        layout.map.x + layout.map.w - 40.0,
        layout.map.y + 30.0,
        &table_core::tools::ToolState::default()
    ));
    assert!(!layout.takes_editor_focus(
        side.x + side.w + 10.0,
        240.0,
        &table_core::tools::ToolState::default()
    ));
    assert!(!layout.takes_editor_focus(50.0, 400.0, &table_core::tools::ToolState::default()));
}
