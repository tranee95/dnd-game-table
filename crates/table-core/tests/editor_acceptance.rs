//! End-to-end editor compatibility against frozen files. Only temporary copies are writable.
#![allow(clippy::unwrap_used)]

use std::{fs, path::Path};
use table_core::{
    calibration::Calibration,
    campaign::Campaign,
    construction::WallEvent,
    edit::Paint,
    grid::{CellPos, GridSize},
    menu::Command,
    scene::{Scene, ThemeId},
    session::Session,
    store::{load_campaigns, read_scene, save_campaign, save_scene, scene_path},
    tools::{Mode, ToolKind},
    viewport::{ScreenSize, Viewport},
};

fn editor(scene: Scene) -> Session {
    Session::new(
        scene,
        Viewport::new(
            ScreenSize {
                width_px: 1280,
                height_px: 720,
            },
            Calibration::default(),
        ),
    )
}

fn copies(prefix: &str, mut check: impl FnMut(&Path, &str)) {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut found = false;
    for entry in fs::read_dir(fixtures).unwrap() {
        let source = entry.unwrap().path();
        let name = source.file_stem().unwrap().to_str().unwrap();
        if !name.starts_with(prefix) || source.extension().is_none_or(|ext| ext != "ron") {
            continue;
        }
        let dir = tempfile::tempdir().unwrap();
        fs::copy(&source, scene_path(dir.path(), name)).unwrap();
        eprintln!("Checking {name}");
        check(dir.path(), name);
        found = true;
    }
    assert!(found, "missing {prefix} fixtures");
}

fn change_setting(scene: Scene) -> Scene {
    let original = scene.auto_expand;
    let mut s = editor(scene);
    s.apply(None, Command::ToggleAutoExpand);
    assert_ne!(s.scene.auto_expand, original);
    s.scene
}

#[test]
fn ui05_legacy_scene_edits_survive_reopening() {
    copies("scene_", |dir, file| {
        let path = scene_path(dir, file);
        let edited = change_setting(read_scene(&path).unwrap());
        save_scene(dir, file, &edited).unwrap();
        assert_eq!(read_scene(&path).unwrap(), edited, "{file}");
    });
}

fn open_campaign(dir: &Path) -> Campaign {
    let (mut list, errors) = load_campaigns(dir);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(list.len(), 1);
    list.pop().unwrap().1
}

#[test]
fn ui05_legacy_campaign_edits_preserve_other_content() {
    copies("campaign_", |dir, file| {
        let mut campaign = open_campaign(dir);
        let id = campaign
            .scenes()
            .first()
            .map(|entry| entry.id)
            .unwrap_or_else(|| campaign.add_scene_copy(&table_core::demo::demo_tavern(), None));
        let scene = campaign.scene_mut(id).unwrap();
        *scene = change_setting(scene.clone());
        save_campaign(dir, file, &campaign).unwrap();
        assert_eq!(open_campaign(dir), campaign, "{file}");
    });
}

#[test]
fn ui05_room_surface_and_hand_survive_switches_and_save() {
    let mut s = editor(Scene::new(
        "Зал",
        GridSize::new(24, 20).unwrap(),
        ThemeId(0),
    ));
    let draw = |s: &mut Session, a, b| {
        s.wall_event(WallEvent::Press(a), None);
        s.wall_event(WallEvent::Move(b), None);
        s.wall_event(WallEvent::Release(b), None).unwrap();
    };
    s.apply(None, Command::SetMode(Mode::WallRoom));
    s.set_room_floor(ThemeId(0), 1);
    draw(&mut s, (3, 3), (20, 16));
    s.apply(None, Command::SetMode(Mode::TerrainRect));
    s.apply(None, Command::SetPaint(Paint::Floor));
    s.apply(None, Command::SetMaterial(ThemeId(0), 2));
    draw(&mut s, (6, 6), (12, 12));
    s.apply(None, Command::SetToolKind(ToolKind::Walls));
    let hand = Command::SetMode(Mode::Hand);
    s.apply(None, hand);
    s.apply(None, s.tools.quick_action(hand));
    assert_eq!(s.tools.mode(), Mode::WallRoom);
    assert_eq!(s.room_floor_material(), (Some(ThemeId(0)), 1));
    assert_eq!(s.scene.cell(CellPos::new(9, 9)).unwrap().look, 2);
    assert_eq!(s.scene.cell(CellPos::new(15, 9)).unwrap().look, 1);
    let dir = tempfile::tempdir().unwrap();
    save_scene(dir.path(), "зал", &s.scene).unwrap();
    assert_eq!(read_scene(&scene_path(dir.path(), "зал")).unwrap(), s.scene);
}
