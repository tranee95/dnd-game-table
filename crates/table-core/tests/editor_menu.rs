use table_core::toolbar::MENU_TITLES;

#[test]
fn the_top_menu_keeps_only_the_requested_sections() {
    assert_eq!(
        MENU_TITLES.as_slice(),
        [
            "Файл",
            "Карта",
            "Сцена",
            "Этажи",
            "Заклинания",
            "Заметки",
            "Вид"
        ]
    );
}

#[test]
fn floor_menu_keeps_full_management_and_quick_commands_together() {
    use table_core::menu::{Command, MenuInfo};
    use table_core::screens::FloorAction;
    let mut scene = table_core::demo::demo_tavern();
    assert!(scene.add_floor_above("Gallery").is_some());
    let menus = table_core::toolbar::menu_bar(&scene, &MenuInfo::default());
    let floor_commands: Vec<_> = menus
        .iter()
        .filter(|m| m.title == "Этажи")
        .flat_map(|m| m.entries.iter().filter_map(|e| e.command))
        .collect();
    for command in [Command::Floors, Command::CycleFloor, Command::ShowFloor] {
        assert!(floor_commands.contains(&command));
    }
    for action in [
        FloorAction::Add,
        FloorAction::Rename,
        FloorAction::Elevation,
        FloorAction::Ceiling,
        FloorAction::ToggleContour,
        FloorAction::Preview,
    ] {
        assert!(floor_commands.contains(&Command::FloorAction(action)));
    }
}
