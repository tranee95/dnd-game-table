#[test]
fn release_contains_only_the_game_executable() {
    let build = include_str!("../../../tools/build-release.ps1");
    assert!(build.contains("release/dnd-table.exe"));
    assert!(build.contains("dnd-table-windows-x64.zip"));
    assert!(!build.contains("table-launcher.exe"));
    assert!(!build.contains("DND_UPDATE_COMMAND"));
}

#[test]
fn game_entrypoint_registers_background_updates() {
    let main = include_str!("../../table-app/src/main.rs");
    // The executable opts into the updater through Bevy. The app's first-ready-menu
    // regression test exercises the registered systems and their scheduling.
    assert!(main.contains("table::background_updates"));
    assert!(!main.contains("updater::"));
}
