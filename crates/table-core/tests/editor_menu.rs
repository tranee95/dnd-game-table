use table_core::toolbar::MENU_TITLES;

#[test]
fn the_top_menu_keeps_only_the_requested_sections() {
    assert_eq!(
        MENU_TITLES.as_slice(),
        ["Файл", "Карта", "Сцена", "Заклинания", "Заметки", "Вид"]
    );
}
