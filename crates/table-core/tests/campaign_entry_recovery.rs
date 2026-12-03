#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::Path;
use table_core::campaign::Campaign;
use table_core::files::scene_to_ron;
use table_core::grid::GridSize;
use table_core::scene::{Scene, ThemeId};
use table_core::store::{
    add_registry_campaign_entry, free_file_name, load_campaigns, load_registry,
    recover_campaign_entry, save_campaign, scene_path,
};

fn room(name: &str) -> Scene {
    Scene::new(name, GridSize::new(2, 2).unwrap(), ThemeId(0))
}

// A process has synced the intent and linked the completed scene into the registry.
// The campaign write may or may not have finished before the process died.
fn interrupted(registry: &Path, name: &str, scene: &Scene, id: u32) {
    let journal = registry.join(".campaign-entry");
    fs::create_dir_all(&journal).unwrap();
    let stage = journal.join("stage");
    fs::write(&stage, scene_to_ron(scene).unwrap()).unwrap();
    fs::write(journal.join("intent"), format!(r#"(campaign:"one",registry:"{name}",id:{id})"#)).unwrap();
    fs::hard_link(stage, scene_path(registry, name)).unwrap();
}

#[test]
fn interrupted_batch_keeps_finished_items_and_retries_only_the_incomplete_pair() {
    let root = tempfile::tempdir().unwrap();
    let registry = root.path().join("scenes");
    let campaigns = root.path().join("campaigns");
    let mut one = Campaign::new("one");
    save_campaign(&campaigns, "one", &one).unwrap();
    save_campaign(&campaigns, "other", &Campaign::new("other")).unwrap();
    let other = scene_path(&campaigns, "other");
    let other_bytes = fs::read(&other).unwrap();
    add_registry_campaign_entry(&registry, &campaigns, "one", &mut one, "first", &room("first")).unwrap();
    let first = scene_path(&registry, "first");
    let first_bytes = fs::read(&first).unwrap();
    interrupted(&registry, "second", &room("second"), 2);
    recover_campaign_entry(&registry, &campaigns).unwrap();
    recover_campaign_entry(&registry, &campaigns).unwrap();
    assert!(!scene_path(&registry, "second").exists());
    let name = free_file_name(&registry, "second");
    assert_eq!(name, "second");
    add_registry_campaign_entry(&registry, &campaigns, "one", &mut one, &name, &room("second")).unwrap();
    assert_eq!(load_registry(&registry).0.len(), 2);
    assert_eq!(load_campaigns(&campaigns).0[0].1.scenes().len(), 2);
    assert_eq!(fs::read(first).unwrap(), first_bytes);
    assert_eq!(fs::read(other).unwrap(), other_bytes);
}

#[test]
fn recovery_preserves_replacement_even_when_its_bytes_match_and_preserves_committed_pair() {
    let root = tempfile::tempdir().unwrap();
    let registry = root.path().join("scenes");
    let campaigns = root.path().join("campaigns");
    let mut one = Campaign::new("one");
    save_campaign(&campaigns, "one", &one).unwrap();
    let scene = room("collision");
    interrupted(&registry, "collision", &scene, 1);
    let collision = scene_path(&registry, "collision");
    let bytes = fs::read(&collision).unwrap();
    fs::remove_file(&collision).unwrap();
    fs::write(&collision, &bytes).unwrap();
    recover_campaign_entry(&registry, &campaigns).unwrap();
    assert_eq!(fs::read(&collision).unwrap(), bytes);
    let retry = free_file_name(&registry, "collision");
    let id = one.add_scene_copy(&scene, Some(retry.clone()));
    interrupted(&registry, &retry, &scene, id.0);
    save_campaign(&campaigns, "one", &one).unwrap();
    recover_campaign_entry(&registry, &campaigns).unwrap();
    recover_campaign_entry(&registry, &campaigns).unwrap();
    assert_eq!(fs::read(scene_path(&registry, &retry)).unwrap(), bytes);
    assert_eq!(fs::read(collision).unwrap(), bytes);
    assert_eq!(load_campaigns(&campaigns).0[0].1.scenes().len(), 1);
}
