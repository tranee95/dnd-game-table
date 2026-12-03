#![allow(clippy::unwrap_used)]

use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use table_core::campaign::Campaign;
use table_core::files::{campaign_from_ron, campaign_to_ron, scene_to_ron};
use table_core::grid::GridSize;
use table_core::scene::{Scene, ThemeId};
use table_core::store::{
    add_registry_campaign_entry, free_file_name, load_campaigns, load_registry,
    recover_campaign_entry, save_campaign, scene_path,
};

fn room(name: &str) -> Scene {
    Scene::new(name, GridSize::new(2, 2).unwrap(), ThemeId(0))
}

// A process synced its intent and committed the campaign, then stopped before moving
// the staged scene into its registry filename. Build that on-disk state without cleanup.
fn interrupted(registry: &Path, campaigns: &Path, name: &str) {
    let journal = registry.join(".campaign-entry");
    fs::create_dir_all(&journal).unwrap();
    let manifest = scene_path(campaigns, "one");
    let before = fs::read_to_string(&manifest).unwrap();
    let mut campaign = campaign_from_ron(&before).unwrap();
    let scene = room(name);
    campaign.add_scene_copy(&scene, Some(name.into()));
    let after = campaign_to_ron(&campaign).unwrap();
    fs::write(journal.join("stage"), scene_to_ron(&scene).unwrap()).unwrap();
    fs::write(journal.join("before"), &before).unwrap();
    fs::write(
        journal.join("intent"),
        format!(
            r#"(campaign:"one",registry:"{name}",before:"{:x}",after:"{:x}")"#,
            Sha256::digest(before.as_bytes()),
            Sha256::digest(after.as_bytes())
        ),
    )
    .unwrap();
    fs::write(manifest, after).unwrap();
}

#[test]
fn interrupted_batch_preserves_finished_items_and_retries_only_the_incomplete_pair() {
    let root = tempfile::tempdir().unwrap();
    let registry = root.path().join("scenes");
    let campaigns = root.path().join("campaigns");
    let mut one = Campaign::new("one");
    save_campaign(&campaigns, "one", &one).unwrap();
    save_campaign(&campaigns, "other", &Campaign::new("other")).unwrap();
    let other = scene_path(&campaigns, "other");
    let other_bytes = fs::read(&other).unwrap();
    add_registry_campaign_entry(
        &registry,
        &campaigns,
        "one",
        &mut one,
        "first",
        &room("first"),
    )
    .unwrap();
    let first = scene_path(&registry, "first");
    let first_bytes = fs::read(&first).unwrap();
    let manifest = scene_path(&campaigns, "one");
    let annotated = format!(
        "{}\n// GM's own file annotation\n",
        fs::read_to_string(&manifest).unwrap()
    );
    fs::write(&manifest, annotated).unwrap();
    one = load_campaigns(&campaigns).0.remove(0).1;
    let before = fs::read(&manifest).unwrap();
    interrupted(&registry, &campaigns, "second");
    assert_ne!(fs::read(&manifest).unwrap(), before);
    recover_campaign_entry(&registry, &campaigns).unwrap();
    recover_campaign_entry(&registry, &campaigns).unwrap();
    assert_eq!(fs::read(&manifest).unwrap(), before);
    assert!(!scene_path(&registry, "second").exists());
    let name = free_file_name(&registry, "second");
    assert_eq!(name, "second");
    add_registry_campaign_entry(
        &registry,
        &campaigns,
        "one",
        &mut one,
        &name,
        &room("second"),
    )
    .unwrap();
    assert_eq!(load_registry(&registry).0.len(), 2);
    assert_eq!(load_campaigns(&campaigns).0[0].1.scenes().len(), 2);
    assert_eq!(fs::read(first).unwrap(), first_bytes);
    assert_eq!(fs::read(other).unwrap(), other_bytes);
}

#[test]
fn recovery_preserves_identical_collision_and_committed_entry_edited_in_place() {
    let root = tempfile::tempdir().unwrap();
    let registry = root.path().join("scenes");
    let campaigns = root.path().join("campaigns");
    save_campaign(&campaigns, "one", &Campaign::new("one")).unwrap();
    interrupted(&registry, &campaigns, "collision");
    let collision = scene_path(&registry, "collision");
    let bytes = fs::read(registry.join(".campaign-entry/stage")).unwrap();
    fs::write(&collision, &bytes).unwrap();
    recover_campaign_entry(&registry, &campaigns).unwrap();
    assert_eq!(fs::read(&collision).unwrap(), bytes);
    let retry = free_file_name(&registry, "collision");
    interrupted(&registry, &campaigns, &retry);
    let entry = scene_path(&registry, &retry);
    fs::rename(registry.join(".campaign-entry/stage"), &entry).unwrap();
    let edited = scene_to_ron(&room("edited by user")).unwrap();
    fs::write(&entry, &edited).unwrap();
    recover_campaign_entry(&registry, &campaigns).unwrap();
    recover_campaign_entry(&registry, &campaigns).unwrap();
    assert_eq!(fs::read_to_string(&entry).unwrap(), edited);
    assert_eq!(fs::read(collision).unwrap(), bytes);
    assert_eq!(load_campaigns(&campaigns).0[0].1.scenes().len(), 1);
}

#[test]
fn moved_missing_and_damaged_manifests_keep_their_data_and_release_the_journal() {
    for replacement in [
        None,
        Some("invalid RON".to_owned()),
        Some(campaign_to_ron(&Campaign::new("replacement")).unwrap()),
    ] {
        let root = tempfile::tempdir().unwrap();
        let registry = root.path().join("scenes");
        let campaigns = root.path().join("campaigns");
        save_campaign(&campaigns, "one", &Campaign::new("one")).unwrap();
        interrupted(&registry, &campaigns, "lost");
        let manifest = scene_path(&campaigns, "one");
        let renamed = scene_path(&campaigns, "renamed");
        let moved_bytes = fs::read(&manifest).unwrap();
        fs::rename(&manifest, &renamed).unwrap();
        if let Some(text) = &replacement {
            fs::write(&manifest, text).unwrap();
        }
        recover_campaign_entry(&registry, &campaigns).unwrap();
        assert_eq!(fs::read(&renamed).unwrap(), moved_bytes);
        assert_eq!(fs::read_to_string(&manifest).ok(), replacement);
        assert!(scene_path(&registry, "lost").is_file());
        let mut other = Campaign::new("other");
        save_campaign(&campaigns, "other", &other).unwrap();
        add_registry_campaign_entry(
            &registry,
            &campaigns,
            "other",
            &mut other,
            "another",
            &room("another"),
        )
        .unwrap();
    }
}

#[test]
fn stale_campaign_cannot_overwrite_a_second_writer() {
    let root = tempfile::tempdir().unwrap();
    let registry = root.path().join("scenes");
    let campaigns = root.path().join("campaigns");
    let mut current = Campaign::new("one");
    let mut stale = current.clone();
    save_campaign(&campaigns, "one", &current).unwrap();
    add_registry_campaign_entry(
        &registry,
        &campaigns,
        "one",
        &mut current,
        "first",
        &room("first"),
    )
    .unwrap();
    let manifest = scene_path(&campaigns, "one");
    let bytes = fs::read(&manifest).unwrap();
    assert!(
        add_registry_campaign_entry(
            &registry,
            &campaigns,
            "one",
            &mut stale,
            "second",
            &room("second")
        )
        .is_err()
    );
    assert_eq!(fs::read(manifest).unwrap(), bytes);
    assert!(!scene_path(&registry, "second").exists());
}

#[cfg(windows)]
#[test]
fn sharing_violation_leaves_the_intent_pending_until_retry() {
    use std::os::windows::fs::OpenOptionsExt;

    let root = tempfile::tempdir().unwrap();
    let registry = root.path().join("scenes");
    let campaigns = root.path().join("campaigns");
    let mut one = Campaign::new("one");
    save_campaign(&campaigns, "one", &one).unwrap();
    let manifest = scene_path(&campaigns, "one");
    let old_bytes = fs::read(&manifest).unwrap();
    interrupted(&registry, &campaigns, "room");
    let locked = fs::File::options()
        .read(true)
        .share_mode(0)
        .open(&manifest)
        .unwrap();
    assert!(recover_campaign_entry(&registry, &campaigns).is_err());
    assert!(registry.join(".campaign-entry/intent").is_file());
    assert!(registry.join(".campaign-entry/stage").is_file());
    assert!(!scene_path(&registry, "room").exists());
    drop(locked);
    recover_campaign_entry(&registry, &campaigns).unwrap();
    assert_eq!(fs::read(&manifest).unwrap(), old_bytes);
    let name = free_file_name(&registry, "room");
    assert_eq!(name, "room");
    add_registry_campaign_entry(&registry, &campaigns, "one", &mut one, &name, &room("room"))
        .unwrap();
    recover_campaign_entry(&registry, &campaigns).unwrap();
    assert_eq!(load_registry(&registry).0.len(), 1);
    assert_eq!(load_campaigns(&campaigns).0[0].1.scenes().len(), 1);
}

#[test]
fn snapshot_reports_a_busy_writer_and_then_works_with_a_read_only_lock_file() {
    use table_core::store::load_registry_and_campaigns;

    let root = tempfile::tempdir().unwrap();
    let registry = root.path().join("scenes");
    let campaigns = root.path().join("campaigns");
    let mut one = Campaign::new("one");
    save_campaign(&campaigns, "one", &one).unwrap();
    add_registry_campaign_entry(
        &registry,
        &campaigns,
        "one",
        &mut one,
        "first",
        &room("first"),
    )
    .unwrap();
    let lock = registry.join(".campaign-entry/lock");
    let writer = fs::File::options()
        .read(true)
        .write(true)
        .open(&lock)
        .unwrap();
    writer.try_lock().unwrap();
    assert!(load_registry_and_campaigns(&registry, &campaigns).is_err());
    drop(writer);
    let original = fs::metadata(&lock).unwrap().permissions();
    let mut read_only = original.clone();
    read_only.set_readonly(true);
    fs::set_permissions(&lock, read_only).unwrap();
    let snapshot = load_registry_and_campaigns(&registry, &campaigns);
    fs::set_permissions(&lock, original).unwrap();
    let ((entries, _), (loaded, _)) = snapshot.unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(loaded[0].1, one);
}

#[test]
fn two_campaign_creators_that_selected_the_same_name_preserve_the_first_manifest() {
    use table_core::store::create_campaign;

    let root = tempfile::tempdir().unwrap();
    let campaigns = root.path();
    let first_name = free_file_name(campaigns, "game");
    let second_name = free_file_name(campaigns, "game");
    assert_eq!(first_name, second_name);
    let mut first = Campaign::new("game");
    first.players.push("First window".into());
    let mut second = Campaign::new("game");
    second.players.push("Second window".into());
    create_campaign(campaigns, &first_name, &first).unwrap();
    let manifest = scene_path(campaigns, &first_name);
    let original = fs::read(&manifest).unwrap();
    assert!(create_campaign(campaigns, &second_name, &second).is_err());
    assert_eq!(fs::read(&manifest).unwrap(), original);
    assert_eq!(load_campaigns(campaigns).0.len(), 1);
    let retry = free_file_name(campaigns, "game");
    create_campaign(campaigns, &retry, &second).unwrap();
    assert_eq!(fs::read(manifest).unwrap(), original);
    assert_eq!(load_campaigns(campaigns).0.len(), 2);
}

#[test]
fn publication_rejects_a_byte_change_to_the_version_an_editor_loaded() {
    let root = tempfile::tempdir().unwrap();
    let registry = root.path().join("registry");
    let campaigns = root.path().join("campaigns");
    save_campaign(&campaigns, "one", &Campaign::new("one")).unwrap();
    let mut editor = load_campaigns(&campaigns).0.remove(0).1;
    let manifest = scene_path(&campaigns, "one");
    let annotated = format!(
        "{}\n// new annotation\n",
        fs::read_to_string(&manifest).unwrap()
    );
    fs::write(&manifest, &annotated).unwrap();
    assert!(
        add_registry_campaign_entry(
            &registry,
            &campaigns,
            "one",
            &mut editor,
            "room",
            &room("room")
        )
        .is_err()
    );
    assert_eq!(fs::read_to_string(&manifest).unwrap(), annotated);
    assert!(!registry.join(".campaign-entry/intent").exists());
    assert!(!scene_path(&registry, "room").exists());
    assert!(editor.scenes().is_empty());
}

#[test]
fn ordinary_save_publication_and_recovery_exclude_writers_to_the_same_manifest() {
    let root = tempfile::tempdir().unwrap();
    let registry = root.path().join("scenes");
    let campaigns = root.path().join("campaigns");
    let mut one = Campaign::new("one");
    save_campaign(&campaigns, "one", &one).unwrap();
    let mut editor = load_campaigns(&campaigns).0.remove(0).1;
    editor.players.push("Mira".into());
    let locks = campaigns.join(".campaign-locks");
    fs::create_dir_all(&locks).unwrap();
    let writer = fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(locks.join("one.lock"))
        .unwrap();
    writer.try_lock().unwrap();
    let original = fs::read(scene_path(&campaigns, "one")).unwrap();
    assert!(save_campaign(&campaigns, "one", &editor).is_err());
    assert!(
        add_registry_campaign_entry(
            &registry,
            &campaigns,
            "one",
            &mut one,
            "first",
            &room("first")
        )
        .is_err()
    );
    assert_eq!(fs::read(scene_path(&campaigns, "one")).unwrap(), original);
    save_campaign(&campaigns, "other", &Campaign::new("other")).unwrap();
    interrupted(&registry, &campaigns, "first");
    let provisional = load_campaigns(&campaigns).0.remove(0).1;
    assert!(recover_campaign_entry(&registry, &campaigns).is_err());
    assert!(registry.join(".campaign-entry/intent").is_file());
    drop(writer);
    recover_campaign_entry(&registry, &campaigns).unwrap();
    assert!(save_campaign(&campaigns, "one", &provisional).is_err());
    assert_eq!(fs::read(scene_path(&campaigns, "one")).unwrap(), original);
    add_registry_campaign_entry(
        &registry,
        &campaigns,
        "one",
        &mut one,
        "first",
        &room("first"),
    )
    .unwrap();
    let committed = fs::read(scene_path(&campaigns, "one")).unwrap();
    assert!(save_campaign(&campaigns, "one", &editor).is_err());
    assert_eq!(fs::read(scene_path(&campaigns, "one")).unwrap(), committed);
    let old_clone = one.clone();
    one.players.push("Current editor".into());
    save_campaign(&campaigns, "one", &one).unwrap();
    assert!(save_campaign(&campaigns, "one", &old_clone).is_err());
    assert_eq!(load_campaigns(&campaigns).0[0].1, one);
}
