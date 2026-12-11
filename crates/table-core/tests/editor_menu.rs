use table_core::toolbar::MENU_TITLES;

#[test]
fn the_top_menu_keeps_only_the_requested_sections() {
    assert_eq!(
        MENU_TITLES.as_slice(),
        ["Файл", "Карта", "Сцена", "Заклинания", "Заметки", "Вид"]
    );
}

#[test]
fn floor_properties_and_view_helpers_use_the_existing_menus() {
    use table_core::{
        menu::{Command, MenuInfo},
        screens::FloorAction,
    };
    let scene = table_core::demo::demo_tavern();
    let menus = table_core::toolbar::menu_bar(&scene, &MenuInfo::default());
    for (title, action) in [
        ("Сцена", FloorAction::Rename),
        ("Вид", FloorAction::Preview),
        ("Вид", FloorAction::ToggleContour),
    ] {
        assert!(
            menus
                .iter()
                .filter(|menu| menu.title == title)
                .flat_map(|menu| &menu.entries)
                .any(|entry| entry.command == Some(Command::FloorAction(action)))
        );
    }
}
