#[test]
fn release_uses_native_launcher() {
    let build = include_str!("../../../tools/build-release.ps1");
    assert!(build.contains("table-launcher"));
    assert!(!build.contains("DND_UPDATE_COMMAND"));
}
