//! Persistence and atomic construction on existing maps.
#![allow(clippy::unwrap_used)]
use table_core::{
    calibration::Calibration,
    campaign::Campaign,
    construction::{Construction, ConstructionError},
    edit::{self, Paint},
    files::{campaign_from_ron, campaign_to_ron, scene_from_ron, scene_to_ron},
    geometry_pilot::{Action, Study, Tower},
    grid::{CellPos, GridSize},
    menu::Command,
    scene::{BalconyMark, Cell, CellKind, Scene, ThemeId, WallPath},
    session::Session,
    viewport::{ScreenSize, Viewport},
    walls::WallAxis,
};
const P: fn(u32, u32) -> CellPos = CellPos::new;
fn session(scene: Scene) -> Session {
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
fn empty() -> Scene {
    Scene::new("Test", GridSize::new(12, 12).unwrap(), ThemeId(0))
}
fn wall() -> Cell {
    Cell {
        kind: CellKind::Wall,
        theme: ThemeId(1),
        look: 2,
    }
}
fn circle() -> Construction {
    Construction::circle(
        3,
        wall(),
        Cell {
            kind: CellKind::Floor,
            ..Cell::default()
        },
    )
    .unwrap()
}

#[test]
fn pilot_round_trip_keeps_the_door_curve_and_local_break_in_active_and_trashed_copies() {
    let tower = Tower::default();
    let mut game = session(tower.build());
    let mut study = Study::default();
    let mut campaign = Campaign::new("Geometry");
    let other = campaign.add_scene_copy(&game.scene, None);
    assert!(campaign.trash_scene(other));
    study.apply(&mut game, Action::Break);
    study.apply(&mut game, Action::Secret);
    let active = campaign.add_scene_copy(&game.scene, None);
    assert!(campaign.open_scene(active));
    let loaded = scene_from_ron(&scene_to_ron(&game.scene).unwrap()).unwrap();
    assert_eq!(loaded, game.scene);
    assert_eq!(Tower::from_scene(&loaded), Some(tower));
    assert!(!loaded.wall_geometry().contains_key(&P(6, 1)));
    assert!(
        loaded
            .wall_geometry()
            .values()
            .any(|w| matches!(w.path, WallPath::Line { .. }))
    );
    let opening = loaded.wall_geometry()[&tower.door()].opening.unwrap();
    assert_eq!(opening.axis, WallAxis::Vertical);
    let public = loaded.table_view();
    assert_eq!(public.wall_geometry()[&tower.door()].opening, None);
    let mut copy = campaign_from_ron(&campaign_to_ron(&campaign).unwrap()).unwrap();
    assert_eq!(copy.scene(active), Some(&loaded));
    assert!(copy.restore_scene(other));
    assert_eq!(copy.scene(other), Some(&tower.build()));
}

#[test]
fn legacy_floors_default_to_plain_cells_and_bad_geometry_is_rejected() {
    let old = scene_from_ron(include_str!("fixtures/scene_v14_geometry.ron")).unwrap();
    assert!(old.wall_geometry().is_empty());
    let c = campaign_from_ron(include_str!("fixtures/campaign_v19_geometry.ron")).unwrap();
    assert!(
        c.scenes()
            .iter()
            .chain(c.trash())
            .all(|s| s.scene.wall_geometry().is_empty())
    );
    let data = scene_to_ron(&Tower::default().build()).unwrap();
    assert!(data.contains("radius: 5"));
    for radius in [0, 1001, u32::MAX] {
        let malformed = data.replacen("radius: 5", &format!("radius: {radius}"), 1);
        assert!(scene_from_ron(&malformed).is_err());
    }
}

#[test]
fn cancelling_then_committing_growth_is_one_undo_across_floors() {
    let mut original = Tower::default().build();
    original.add_note(P(6, 6), "Keep").unwrap();
    original.add_floor_above("Gallery").unwrap();
    let mut game = session(original.clone());
    let plan = circle();
    let preview = game.preview_construction(&plan, (-3, -2)).unwrap();
    assert_eq!(preview.grid, GridSize::new(27, 15).unwrap());
    assert_eq!(game.scene, original);
    game.escape();
    assert!(!game.commit_construction(None).unwrap());
    assert_eq!(game.scene, original);
    game.preview_construction(&plan, (-3, -2)).unwrap();
    assert!(game.commit_construction(None).unwrap());
    assert_eq!(game.scene.grid(), GridSize::new(27, 15).unwrap());
    assert!(!game.scene.fog().is_revealed(game.scene.grid(), P(0, 3)));
    assert_eq!(
        game.scene.wall_geometry()[&P(6, 3)].path,
        WallPath::Circle {
            center: P(3, 3),
            radius: 3
        }
    );
    let lower = game.scene.at_floor(0);
    assert_eq!(lower.notes()[0].pos, P(9, 8));
    assert_eq!(
        lower.wall_geometry()[&P(14, 8)].path,
        WallPath::Circle {
            center: P(9, 8),
            radius: 5
        }
    );
    let loaded = scene_from_ron(&scene_to_ron(&game.scene).unwrap()).unwrap();
    assert!(loaded.same_content(&game.scene));
    game.apply(None, Command::Undo);
    assert_eq!(game.scene, original);
}

#[test]
fn changes_are_rejected_before_overwriting_an_object_opening_or_stale_scene() {
    use table_core::scene::{Blocks, NewObject, Rotation};
    let mut game = session(empty());
    let plan = circle();
    game.preview_construction(&plan, (0, 0)).unwrap();
    game.scene.add_note(P(0, 0), "changed").unwrap();
    assert!(matches!(
        game.commit_construction(None),
        Err(ConstructionError::Stale)
    ));
    assert_eq!(game.scene.notes().len(), 1);
    for variant in 0..4 {
        let mut original = empty();
        let at = P(3, 3);
        match variant {
            0 => {
                original.set_balcony_mark(at, BalconyMark::FloorOpening, true);
            }
            1 => {
                original
                    .add_object(NewObject {
                        prop: "crate".into(),
                        width: 2,
                        height: 2,
                        pos: at,
                        rotation: Rotation::R0,
                        blocks: Blocks::ALL,
                    })
                    .unwrap();
            }
            2 => {
                edit::paint(&mut original, &[at, P(4, 3)], Paint::Wall);
                assert!(edit::place_gate(&mut original, at));
            }
            _ => {
                edit::paint(&mut original, &[at], Paint::Wall);
                assert!(edit::place_window(&mut original, at));
            }
        }
        let mut game = session(original.clone());
        assert!(matches!(
            game.preview_construction(&plan, (-1, 0)),
            Err(ConstructionError::Conflict(_))
        ));
        assert!(!game.commit_construction(None).unwrap());
        assert_eq!(game.scene, original);
    }
}

#[test]
fn invalid_extent_and_failed_save_validation_leave_no_edit_or_history() {
    let mut game = session(empty());
    let plan = circle();
    for origin in [(995, 0), (i64::MIN, 1), (1, i64::MAX)] {
        assert!(game.preview_construction(&plan, origin).is_err());
    }
    game.scene.auto_expand = false;
    assert!(game.preview_construction(&plan, (-1, 0)).is_err());
    game.preview_construction(&plan, (0, 0)).unwrap();
    let campaign = Campaign::new("missing");
    assert!(
        game.commit_construction(Some((&campaign, table_core::campaign::CampaignSceneId(1))))
            .is_err()
    );
    assert!(game.scene.wall_geometry().is_empty());
    game.apply(None, Command::Undo);
    assert!(!game.scene.auto_expand);
}

#[test]
fn sparse_undo_and_opening_restore_keep_the_original_material() {
    let mut game = session(empty());
    game.preview_construction(&circle(), (1, 1)).unwrap();
    game.commit_construction(None).unwrap();
    let pos = P(7, 4);
    let saved = game.scene.clone();
    game.begin_edit();
    assert!(edit::place_door(&mut game.scene, pos, true));
    game.finish_edit();
    assert_eq!(game.scene.table_view().cell(pos), Some(wall()));
    let mut loaded = scene_from_ron(&scene_to_ron(&game.scene).unwrap()).unwrap();
    assert!(loaded.restore_wall(pos));
    assert_eq!(loaded, saved);
    game.apply(None, Command::Undo);
    assert_eq!(game.scene, saved);
    game.preview_construction(&circle(), (1, 1)).unwrap();
    assert!(!game.commit_construction(None).unwrap());
    game.apply(None, Command::Undo);
    assert_eq!(game.scene, empty());
}

#[test]
fn newer_scene_and_campaign_files_survive_an_attempted_save() {
    use table_core::store::{save_campaign, save_scene, scene_path};
    let dir = tempfile::tempdir().unwrap();
    let path = scene_path(dir.path(), "future");
    let future_scene = scene_to_ron(&empty())
        .unwrap()
        .replacen("format: 17", "format: 18", 1);
    std::fs::write(&path, &future_scene).unwrap();
    assert!(save_scene(dir.path(), "future", &empty()).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), future_scene);
    let campaign = Campaign::new("future");
    let future_campaign =
        campaign_to_ron(&campaign)
            .unwrap()
            .replacen("format: 22", "format: 23", 1);
    std::fs::write(&path, &future_campaign).unwrap();
    assert!(save_campaign(dir.path(), "future", &campaign).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), future_campaign);
}

#[test]
fn a_paired_gate_restores_both_textures_and_its_axis_in_one_operation() {
    let mut game = session(empty());
    let line = Construction::line(P(0, 0), P(4, 0), wall(), true).unwrap();
    game.preview_construction(&line, (2, 2)).unwrap();
    game.commit_construction(None).unwrap();
    let original = game.scene.clone();
    assert!(edit::place_gate(&mut game.scene, P(3, 2)));
    let mut loaded = scene_from_ron(&scene_to_ron(&game.scene).unwrap()).unwrap();
    for pos in [P(3, 2), P(4, 2)] {
        assert_eq!(
            loaded.wall_geometry()[&pos].opening.unwrap().axis,
            WallAxis::Horizontal
        );
    }
    assert!(loaded.restore_wall(P(4, 2)));
    assert_eq!(loaded, original);
}

#[test]
fn stairs_and_their_projected_footprint_and_neighbouring_railings_are_protected() {
    let mut scene = empty();
    let landing = P(4, 4);
    edit::paint(&mut scene, &[landing], Paint::Floor);
    scene.add_floor_above("Upper").unwrap();
    edit::paint(&mut scene, &[landing, P(8, 8)], Paint::Floor);
    let mut game = session(scene);
    game.apply(None, Command::LinkStair(landing, false));
    assert_eq!(game.scene.stairs().len(), 1);
    assert!(game.scene.set_balcony_mark(
        P(8, 8),
        BalconyMark::Railing(table_core::scene::GateSide::East),
        true
    ));
    let original = game.scene.clone();
    let line = Construction::line(P(0, 0), P(1, 0), wall(), false).unwrap();
    for origin in [(4, 4), (4, 3), (9, 8)] {
        assert!(matches!(
            game.preview_construction(&line, origin),
            Err(ConstructionError::Conflict(_))
        ));
    }
    assert_eq!(game.scene, original);
    game.preview_construction(&line, (0, 0)).unwrap();
    game.select_floor(0);
    assert!(game.construction_preview().is_none());
}

#[test]
fn growing_past_a_route_keeps_the_anchor_and_discards_the_old_preview() {
    let mut scene = empty();
    edit::paint(&mut scene, &[P(4, 4), P(5, 4), P(6, 4)], Paint::Floor);
    let mut game = session(scene);
    game.apply(None, Command::RoutePoint(P(4, 4)));
    game.preview_route(None, Some(P(6, 4)));
    assert_eq!(game.measured_points().count(), 3);
    let line = Construction::line(P(0, 0), P(1, 0), wall(), false).unwrap();
    game.preview_construction(&line, (-2, 0)).unwrap();
    assert_eq!(game.measured_points().count(), 3);
    assert!(game.commit_construction(None).unwrap());
    let points: Vec<_> = game.measured_points().map(|(pos, _)| pos).collect();
    assert_eq!(points, vec![P(6, 4)]);
}

#[test]
fn growing_above_a_stair_reserves_its_new_projected_footprint() {
    let mut scene = empty();
    let landing = P(4, 0);
    edit::paint(&mut scene, &[landing], Paint::Floor);
    scene.add_floor_above("Upper").unwrap();
    edit::paint(&mut scene, &[landing], Paint::Floor);
    let mut game = session(scene);
    game.apply(None, Command::LinkStair(landing, false));
    assert_eq!(game.scene.stairs().len(), 1);
    let original = game.scene.clone();
    let line = Construction::line(P(0, 0), P(1, 0), wall(), false).unwrap();
    assert!(matches!(
        game.preview_construction(&line, (4, -1)),
        Err(ConstructionError::Conflict(_))
    ));
    assert_eq!(game.scene, original);
    game.preview_construction(&line, (5, -1)).unwrap();
    assert!(game.commit_construction(None).unwrap());
    let stairs = game.scene.projected_stair_pictures().next().unwrap();
    assert!(stairs.covers(P(4, 0)));
    assert!(!stairs.covers(P(5, 0)));
}

#[test]
fn growing_outside_the_grid_respects_existing_boundary_railings() {
    let mut scene = empty();
    scene.add_floor_above("Gallery").unwrap();
    let edge = P(0, 8);
    edit::paint(&mut scene, &[edge], Paint::Floor);
    assert!(scene.set_balcony_mark(
        edge,
        BalconyMark::IronRailing(table_core::scene::GateSide::West),
        true
    ));
    let mut game = session(scene.clone());
    let line = Construction::line(P(0, 0), P(1, 0), wall(), false).unwrap();
    assert!(matches!(
        game.preview_construction(&line, (-2, 8)),
        Err(ConstructionError::Conflict(_))
    ));
    assert_eq!(game.scene, scene);
}

#[test]
fn pilot_disk_checkpoint_survives_a_new_session_and_rejects_an_unrelated_scene() {
    let dir = tempfile::tempdir().unwrap();
    let mut game = session(Tower::default().build());
    let mut study = Study::default();
    let small = Tower::drag(P(5, 5), P(8, 5)).unwrap();
    study.apply(&mut game, Action::Build(small));
    study.apply(&mut game, Action::Break);
    study.apply(&mut game, Action::Secret);
    let saved = game.scene.clone();
    study.save(&game, dir.path()).unwrap();
    let mut reopened = session(Tower::default().build());
    let mut fresh = Study::default();
    fresh.load(&mut reopened, dir.path()).unwrap();
    assert_eq!(reopened.scene, saved);
    assert_eq!(fresh.tower, small);
    table_core::store::save_scene(dir.path(), "geometry-pilot", &empty()).unwrap();
    assert!(fresh.load(&mut reopened, dir.path()).is_err());
    assert_eq!(reopened.scene, saved);
}
