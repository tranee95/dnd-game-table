#[test]
fn legacy_upgrade_notice_appears_once() -> std::io::Result<()> {
    use table_core::screens::claim_legacy_upgrade_notice;
    let dir = tempfile::tempdir()?;
    let versions = dir.path().join("versions");
    let current = versions.join("7.0.2");
    std::fs::create_dir_all(&current)?;
    assert!(!claim_legacy_upgrade_notice(&current));
    let previous = versions.join("7.0.1");
    std::fs::create_dir(&previous)?;
    std::fs::write(previous.join("dnd-table.exe"), [])?;
    assert!(claim_legacy_upgrade_notice(&current));
    assert!(!claim_legacy_upgrade_notice(&current));
    Ok(())
}
