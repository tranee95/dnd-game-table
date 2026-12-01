#[test]
fn release_contains_only_the_game_executable() {
    let build = include_str!("../../../tools/build-release.ps1");
    assert!(!build.contains("table-launcher.exe"));
    assert!(!build.contains("DND_UPDATE_COMMAND"));
    let main = include_str!("../../table-app/src/main.rs");
    assert!(main.contains("updater::before_start"));
}
