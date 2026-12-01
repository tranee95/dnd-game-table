use table_core::preferences::{DisplayId, Language, Preferences, choose_displays, save_preferences};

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
        choose_displays(&displays, Some(0), Some(&display(-1920)), Some(&display(3840))),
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
    assert_eq!(choose_displays(&displays[..1], Some(0), None, None), Some((0, 0)));
    assert_eq!(choose_displays(&[], None, None, None), None);
}
