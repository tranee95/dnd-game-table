#![allow(clippy::unwrap_used)]
use table_core::{
    calibration::Calibration,
    campaign::Campaign,
    construction::{WallEvent::*, WallShape},
    files::*,
    grid::{CellPos, GridSize},
    menu::Command,
    scene::{RoofEdit, RoofMaterial, Scene, ThemeId},
    session::Session,
    tools::Mode,
    viewport::{ScreenSize, Viewport},
};

const P: fn(u32, u32) -> CellPos = CellPos::new;
fn game() -> Session {
    let mut s = Session::new(
        Scene::new("Cave", GridSize::new(24, 14).unwrap(), ThemeId(0)),
        Viewport::new(
            ScreenSize {
                width_px: 1280,
                height_px: 720,
            },
            Calibration::default(),
        ),
    );
    s.apply(None, Command::SetMode(Mode::WallRoom));
    s
}
fn draw(s: &mut Session, a: (i64, i64), b: (i64, i64)) {
    s.wall_event(Press(a), None);
    s.wall_event(Release(b), None).unwrap();
    s.cancel_wall_gesture();
}

#[test]
fn cave_and_connected_tower_keep_separate_coverings() {
    let mut s = game();
    draw(&mut s, (1, 1), (8, 11));
    s.set_wall_shape(WallShape::Cave);
    draw(&mut s, (12, 1), (22, 11));
    let cave = P(17, 6);
    let tower = P(4, 6);
    assert!(s.scene.roof_cells().contains(&cave));
    assert_ne!(s.scene.roof_material(cave), RoofMaterial::Clay);
    let before = s.scene.clone();
    s.apply(None, Command::Undo);
    assert_eq!(s.scene.roof_material(cave), RoofMaterial::Clay);
    draw(&mut s, (12, 1), (22, 11));
    assert_eq!(s.scene, before);
    s.apply(None, Command::SetMode(Mode::WallCorridor));
    draw(&mut s, (4, 6), (17, 6));
    assert!(s.scene.roof_cells().contains(&P(10, 6)));
    s.scene
        .edit_roof(0, tower, RoofEdit::Finish(RoofMaterial::Slate));
    assert_eq!(s.scene.roof_material(tower), RoofMaterial::Slate);
    assert_eq!(s.scene.roof_material(cave), before.roof_material(cave));
    s.scene.edit_roof(0, tower, RoofEdit::RemoveRoof);
    assert!(s.scene.roof_cells().contains(&cave));
    assert!(!s.scene.roof_cells().contains(&tower));
    let mut c = Campaign::new("Caves");
    c.add_scene_copy(&s.scene, None);
    assert_eq!(campaign_from_ron(&campaign_to_ron(&c).unwrap()).unwrap(), c);
    assert_eq!(
        scene_from_ron(&scene_to_ron(&s.scene).unwrap()).unwrap(),
        s.scene
    );
}

#[test]
fn old_caves_keep_their_original_roofs_even_in_trash() {
    let old = scene_from_ron(include_str!("fixtures/scene_v17_cave.ron")).unwrap();
    let c = campaign_from_ron(include_str!("fixtures/campaign_v22_cave.ron")).unwrap();
    assert!(old.roof_cells().contains(&P(6, 6)));
    for scene in [&old, &c.scenes()[0].scene, &c.trash()[0].scene] {
        assert_eq!(scene.roof_material(P(6, 6)), RoofMaterial::Clay);
        assert_eq!(
            scene_from_ron(&scene_to_ron(scene).unwrap()).unwrap(),
            *scene
        );
    }
    assert_eq!(campaign_from_ron(&campaign_to_ron(&c).unwrap()).unwrap(), c);
    assert_eq!((SCENE_FORMAT, CAMPAIGN_FORMAT), (18, 23));
}
