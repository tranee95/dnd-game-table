#![allow(clippy::unwrap_used)]

use table_core::{
    calibration::Calibration,
    campaign::Campaign,
    edit::{paint_room, place_door, place_gate, room_cells},
    files::{campaign_from_ron, campaign_to_ron, scene_from_ron, scene_to_ron},
    grid::{CellPos, GridSize},
    light::{LightLevel, LightSource, line_of_sight},
    menu::Command,
    scene::{Scene, ThemeId},
    session::Session,
    spells::light_with_casts,
    viewport::{ScreenSize, Viewport},
};

const P: fn(u32, u32) -> CellPos = CellPos::new;

fn reference() -> Scene {
    let grid = GridSize::new(9, 7).unwrap();
    let mut scene = Scene::new("Reference", grid, ThemeId(0));
    paint_room(&mut scene, P(1, 1), P(7, 5));
    assert!(place_door(&mut scene, P(1, 3), false));
    assert!(place_gate(&mut scene, P(4, 1)));
    scene.ambient = LightLevel::Dark;
    scene.add_light(LightSource::torch(P(3, 3))).unwrap();
    scene.fog_mut().set_all(grid, false);
    for cell in room_cells(&scene, P(3, 3), true) {
        scene.fog_mut().set_revealed(grid, cell, true);
    }
    scene
}

#[test]
fn frozen_geometry_baseline_preserves_both_campaign_copies() {
    let scene = scene_from_ron(include_str!("fixtures/scene_v14_geometry.ron")).unwrap();
    assert_eq!(scene, reference());
    assert_eq!(
        scene_from_ron(&scene_to_ron(&scene).unwrap()).unwrap(),
        scene
    );
    let mut campaign =
        campaign_from_ron(include_str!("fixtures/campaign_v19_geometry.ron")).unwrap();
    assert_eq!(campaign.resume_scene().unwrap().1, &scene);
    assert_eq!(campaign.trash().len(), 1);
    let removed = campaign.trash()[0].id;
    let mut opened = scene.clone();
    opened.toggle_door(P(1, 3)).unwrap();
    assert_eq!(campaign.trash()[0].scene, opened);
    let saved = campaign_to_ron(&campaign).unwrap();
    campaign = campaign_from_ron(&saved).unwrap();
    assert!(campaign.restore_scene(removed));
    assert_eq!(campaign.scene(removed), Some(&opened));
    assert_eq!(campaign.resume_scene().unwrap().1, &scene);
}

#[test]
fn geometry_baseline_pins_door_gate_light_fog_roof_and_undo() {
    let scene = reference();
    let inside = P(3, 3);
    let outside = P(0, 3);
    let door = P(1, 3);
    assert_eq!(scene.roof_cells().len(), 35);
    assert_eq!(room_cells(&scene, inside, false).len(), 15);
    assert!(scene.fog().is_revealed(scene.grid(), door));
    assert!(!scene.fog().is_revealed(scene.grid(), outside));
    assert!(!line_of_sight(&scene, inside, outside));
    assert_eq!(light_with_casts(&scene, &[]).get(outside), LightLevel::Dark);
    let screen = ScreenSize {
        width_px: 1280,
        height_px: 720,
    };
    let mut session = Session::new(scene.clone(), Viewport::new(screen, Calibration::default()));
    session.begin_edit();
    assert!(session.scene.toggle_door(door).unwrap());
    assert!(line_of_sight(&session.scene, inside, outside));
    assert_eq!(
        light_with_casts(&session.scene, &[]).get(outside),
        LightLevel::Bright
    );
    assert_eq!(room_cells(&session.scene, inside, false).len(), 15);
    assert_eq!(session.scene.roof_cells(), scene.roof_cells());
    assert!(session.scene.toggle_door(P(4, 1)).unwrap());
    for leaf in [P(4, 1), P(5, 1)] {
        assert_eq!(session.scene.cell(leaf).unwrap().kind.opening(), Some(true));
    }
    assert!(!session.scene.toggle_door(P(5, 1)).unwrap());
    assert!(session.finish_edit());
    session.apply(None, Command::Undo);
    assert_eq!(session.scene, scene);
}
