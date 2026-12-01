#![allow(clippy::unwrap_used)]

use table_core::preferences::{
    DisplayId, Language, Preferences, SettingButton, choose_displays, save_preferences,
    set_language, settings_layout,
};

fn display(x: i32) -> DisplayId {
    DisplayId {
        name: "Identical monitor".into(),
        position: [x, 0],
        size: [1920, 1080],
    }
}

#[test]
fn preferences_survive_reopening() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("settings.ron");
    let preferences = Preferences {
        language: Language::English,
        data_dir: Some(directory.path().join("Сцены и кампании")),
        gm_display: Some(display(-1920)),
        table_display: Some(display(1920)),
    };
    save_preferences(&file, &preferences).unwrap();
    assert_eq!(Preferences::load(&file).unwrap(), preferences);
    assert_eq!(Language::English.text("Настройки", "Settings"), "Settings");
    assert_eq!(Language::Russian.text("Настройки", "Settings"), "Настройки");
}

#[test]
fn chooses_two_named_displays_even_when_hardware_names_are_identical() {
    let displays = [display(0), display(1920), display(-1920), display(3840)];
    assert_eq!(
        choose_displays(
            &displays,
            Some(0),
            Some(&display(-1920)),
            Some(&display(3840))
        ),
        Some((2, 3)),
    );
}

#[test]
fn connected_display_keeps_its_role_when_the_other_is_unplugged() {
    let displays = [display(0), display(1920), display(-1920)];
    assert_eq!(
        choose_displays(&displays, Some(0), Some(&display(3840)), Some(&display(0))),
        Some((1, 0)),
    );
    assert_eq!(
        choose_displays(&displays[..1], Some(0), None, None),
        Some((0, 0))
    );
    assert_eq!(choose_displays(&[], None, None, None), None);
}

#[test]
fn settings_offer_both_roles_for_every_connected_display() {
    let width = 420.0;
    let height = 448.0;
    let count = 7;
    let rows = settings_layout(width, height, count, 0).rows;
    let mut gm = Vec::new();
    let mut table = Vec::new();
    for page in 0..count.div_ceil(rows) {
        let layout = settings_layout(width, height, count, page);
        for (action, rect) in layout.buttons {
            assert!(rect.x >= 0.0 && rect.y >= 0.0);
            assert!(rect.x + rect.w <= width && rect.y + rect.h <= height);
            match action {
                SettingButton::Gm(Some(i)) => gm.push(i),
                SettingButton::Table(Some(i)) => table.push(i),
                _ => {}
            }
        }
    }
    assert_eq!(gm, (0..count).collect::<Vec<_>>());
    assert_eq!(gm, table);
}

#[test]
fn language_switch_reaches_the_library_and_editor() {
    use table_core::pack::pack_from_ron;
    use table_core::screens::{RegistryButton, RegistryMode, header_buttons};
    use table_core::spells::SPELLS;
    use table_core::toolbar::menu_titles;
    use table_core::tools::Mode;

    let pack = pack_from_ron(include_str!("../../../assets/packs/dndavid/pack.ron")).unwrap();
    set_language(Language::English);
    let titles = menu_titles();
    let buttons = header_buttons(900.0, RegistryMode::Browse, 0);
    let spell = SPELLS[0].display_name();
    let mode = Mode::Hand.name();
    let material = pack.materials[0].display_name();
    set_language(Language::Russian);

    assert_eq!(titles[0], "File");
    assert!(
        buttons
            .iter()
            .any(|(button, name, _)| *button == RegistryButton::NewScene && name == "+ New scene")
    );
    assert_eq!(spell, "Fireball");
    assert_eq!(mode, "Hand");
    assert_eq!(material, "Light planks");
    assert_eq!(menu_titles()[0], "Файл");
    assert_eq!(pack.materials[0].display_name(), "Светлые доски");
}
