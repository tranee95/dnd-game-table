use table_core::toolbar::MENU_TITLES;

#[test]
fn the_top_menu_keeps_only_the_requested_sections() {
    assert_eq!(
        MENU_TITLES.as_slice(),
        ["Файл", "Карта", "Сцена", "Заметки сцены", "Вид"]
    );
}

#[test]
fn scene_menu_keeps_floor_properties() {
    use table_core::{
        menu::{Command, MenuInfo},
        screens::FloorAction,
    };
    let scene = table_core::demo::demo_tavern();
    let menus = table_core::toolbar::menu_bar(&scene, &MenuInfo::default());
    let scene_menu = menus.iter().find(|menu| menu.title == "Сцена").unwrap();
    assert!(
        scene_menu
            .entries
            .iter()
            .any(|entry| entry.command == Some(Command::FloorAction(FloorAction::Rename)))
    );
}

#[test]
fn floor_management_keeps_private_floor_preview_accessible() {
    let scene = table_core::demo::demo_tavern();
    let preview = table_core::menu::Command::FloorAction(table_core::screens::FloorAction::Preview);
    assert!(
        table_core::toolbar::floor_popup(&scene, true)
            .iter()
            .any(|entry| entry.command == Some(preview))
    );
}
