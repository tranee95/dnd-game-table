#![allow(clippy::unwrap_used)]

use table_core::calibration::Calibration;
use table_core::grid::{CellPos, GridSize};
use table_core::menu::Command;
use table_core::scene::{Cell, CellKind, Scene, ThemeId};
use table_core::session::Session;
use table_core::viewport::{ScreenSize, Viewport};

fn session() -> Session {
    let grid = GridSize::new(8, 8).unwrap();
    let mut scene = Scene::new("route", grid, ThemeId(0));
    for y in 0..grid.rows() {
        for x in 0..grid.cols() {
            scene
                .set_cell(
                    CellPos::new(x, y),
                    Cell {
                        kind: CellKind::Floor,
                        ..Cell::default()
                    },
                )
                .unwrap();
        }
    }
    let screen = ScreenSize {
        width_px: 1280,
        height_px: 720,
    };
    Session::new(scene, Viewport::new(screen, Calibration::default()))
}

#[test]
fn diagonals_alternate_across_waypoints_and_route_can_be_cleared() {
    let mut session = session();
    for cell in [CellPos::new(1, 1), CellPos::new(2, 2), CellPos::new(3, 3)] {
        session.apply(None, Command::RoutePoint(cell));
    }
    assert_eq!(session.route_feet(), 15);
    session.preview_route(None, Some(CellPos::new(5, 5)));
    assert_eq!(session.preview_feet(), 30);
    assert_eq!(session.route_feet(), 15);
    session.preview_route(None, None);
    assert_eq!(session.preview_feet(), 15);
    session.apply(None, Command::ClearRoute);
    assert_eq!(session.route, []);
}

#[test]
fn route_goes_around_a_closed_door_and_never_cuts_its_corner() {
    let mut session = session();
    let door = CellPos::new(2, 2);
    session
        .scene
        .set_cell(
            door,
            Cell {
                kind: CellKind::Door {
                    open: false,
                    secret: false,
                },
                ..Cell::default()
            },
        )
        .unwrap();
    let from = CellPos::new(1, 2);
    let to = CellPos::new(3, 2);
    session.apply(None, Command::RoutePoint(from));
    session.apply(None, Command::RoutePoint(to));
    assert_eq!(session.route.first(), Some(&from));
    assert_eq!(session.route.last(), Some(&to));
    assert_eq!(session.route_feet(), 20);
    assert!(!session.route.contains(&door));
    assert!(
        session
            .route
            .windows(2)
            .all(|leg| { leg[0].x.abs_diff(leg[1].x).max(leg[0].y.abs_diff(leg[1].y)) == 1 })
    );
}

#[test]
fn hall_stair_gallery_costs_35_feet_and_keeps_tv_downstairs() {
    let mut gm = session();
    let pos = |x| CellPos::new(x, 2);
    let gallery = gm.scene.add_floor_above("Gallery").unwrap();
    for x in 4..=6 {
        gm.scene
            .set_cell(
                pos(x),
                Cell {
                    kind: CellKind::Floor,
                    ..Cell::default()
                },
            )
            .unwrap();
    }
    gm.select_floor(0);
    gm.apply(None, Command::StartStair(pos(2)));
    gm.select_floor(gallery);
    gm.apply(None, Command::FinishStair(pos(4)));
    let options = table_core::cell_menu::stair_menu(&gm, pos(4), None);
    assert!(
        options
            .iter()
            .all(|e| !matches!(e.command, Some(Command::StairLength(..))))
    );
    for cmd in [
        Command::ToggleStair(pos(4)),
        Command::RemoveStair(pos(4)),
        Command::TraverseStair(pos(4)),
        Command::InspectStair(pos(4)),
    ] {
        assert!(options.iter().any(|e| e.command == Some(cmd)));
    }
    for (from, start, to, end) in [(0, 0, gallery, 6), (gallery, 6, 0, 0)] {
        gm.apply(None, Command::ClearRoute);
        gm.select_floor(from);
        gm.apply(None, Command::RoutePoint(pos(start)));
        gm.select_floor(to);
        gm.apply(None, Command::RoutePoint(pos(end)));
        assert_eq!(gm.route_feet(), 55);
        let (last, _) = gm
            .measured_points()
            .take_while(|(_, m)| m.feet <= 50)
            .last()
            .unwrap();
        assert_eq!(last, pos(if from == 0 { 5 } else { 1 }));
        assert_eq!(gm.table_floor(), 0);
    }
}

#[test]
fn legacy_balcony_files_keep_markers_and_new_stairs_round_trip() {
    use table_core::files::{campaign_from_ron, campaign_to_ron, scene_from_ron, scene_to_ron};
    let scene = scene_from_ron(include_str!("fixtures/scene_v8_balcony.ron")).unwrap();
    let mut campaign =
        campaign_from_ron(include_str!("fixtures/campaign_v10_balcony.ron")).unwrap();
    assert_eq!(campaign.scenes()[0].scene, scene);
    let mut gm = session();
    gm.open_scene(scene, gm.viewport);
    let cell = CellPos::new(0, 0);
    gm.apply(None, Command::StartStair(cell));
    gm.select_floor(1);
    assert_eq!(gm.scene.floor_positions()[0].label, "Mira");
    gm.apply(None, Command::FinishStair(cell));
    gm.apply(None, Command::ToggleStair(cell));
    gm.apply(None, Command::StairLength(cell, Some(true)));
    gm.scene.grow_to_include(-1, -1).unwrap();
    let stair = &gm.scene.stairs()[0];
    assert_eq!(stair.manual_ft, Some(35));
    assert!(!stair.open);
    assert!(stair.ends.iter().all(|p| p.cell == CellPos::new(1, 1)));
    gm.select_floor(0);
    let id = campaign.scenes()[0].id;
    *campaign.scene_mut(id).unwrap() = gm.scene.clone();
    assert_eq!(
        gm.scene,
        scene_from_ron(&scene_to_ron(&gm.scene).unwrap()).unwrap()
    );
    assert_eq!(
        campaign,
        campaign_from_ron(&campaign_to_ron(&campaign).unwrap()).unwrap()
    );
}

#[test]
fn preview_and_forced_stair_preserve_parity_and_exclude_blocked_landings() {
    let mut gm = session();
    let p = CellPos::new;
    let base = p(2, 2);
    let upper = p(4, 2);
    let goal = p(5, 3);
    gm.scene.add_floor_above("Gallery").unwrap();
    for x in 0..8 {
        for y in 0..8 {
            gm.scene
                .set_cell(
                    p(x, y),
                    Cell {
                        kind: CellKind::Floor,
                        ..Cell::default()
                    },
                )
                .unwrap();
        }
    }
    gm.select_floor(0);
    gm.apply(None, Command::StartStair(base));
    gm.select_floor(1);
    gm.apply(None, Command::FinishStair(upper));
    gm.select_floor(0);
    gm.apply(None, Command::RoutePoint(p(1, 1)));
    gm.select_floor(1);
    gm.apply(None, Command::RoutePoint(p(8, 8)));
    assert_eq!(gm.unreachable_target(), Some(p(8, 8)));
    gm.preview_route(None, Some(goal));
    assert_eq!(gm.unreachable_target(), None);
    assert_eq!(gm.measured_points().last().unwrap().1.feet, 50);
    assert_eq!(gm.route_feet(), 0);
    assert_eq!(gm.table_floor(), 0);
    gm.select_floor(0);
    gm.apply(None, Command::TraverseStair(base));
    assert_eq!(gm.scene.active_floor(), 1);
    gm.apply(None, Command::RoutePoint(goal));
    assert_eq!(gm.route_feet(), 50);
    gm.apply(None, Command::ClearRoute);
    gm.scene
        .set_cell(
            upper,
            Cell {
                kind: CellKind::Wall,
                ..Cell::default()
            },
        )
        .unwrap();
    gm.select_floor(0);
    gm.apply(None, Command::RoutePoint(base));
    gm.select_floor(1);
    gm.apply(None, Command::RoutePoint(goal));
    assert_eq!(gm.route_unreachable, Some(goal));
    gm.select_floor(0);
    gm.apply(None, Command::TraverseStair(base));
    assert_eq!(gm.scene.active_floor(), 0);
}

#[test]
fn automatic_route_chooses_shorter_flight_and_manual_route_uses_selected_one() {
    let mut gm = session();
    let a = CellPos::new(1, 2);
    let b = CellPos::new(2, 2);
    gm.scene.add_floor_above("Gallery").unwrap();
    for cell in [a, b] {
        gm.scene
            .set_cell(
                cell,
                Cell {
                    kind: CellKind::Floor,
                    ..Cell::default()
                },
            )
            .unwrap();
    }
    for cell in [a, b] {
        gm.select_floor(0);
        gm.apply(None, Command::StartStair(cell));
        gm.select_floor(1);
        gm.apply(None, Command::FinishStair(cell));
    }
    for _ in 0..4 {
        gm.apply(None, Command::StairLength(a, Some(true)));
    }
    gm.select_floor(0);
    gm.apply(None, Command::RoutePoint(a));
    gm.select_floor(1);
    gm.apply(None, Command::RoutePoint(a));
    assert_eq!(gm.route_feet(), 40);
    gm.apply(None, Command::ClearRoute);
    gm.select_floor(0);
    gm.apply(None, Command::TraverseStair(a));
    assert_eq!(gm.route_feet(), 50);
    assert_eq!(gm.table_floor(), 0);
}

#[test]
fn lyra_resumes_from_either_landing_without_moving_until_confirmation() {
    use table_core::files::{scene_from_ron, scene_to_ron};
    let mut gm = session();
    let cell = CellPos::new(0, 0);
    gm.open_scene(
        scene_from_ron(include_str!("fixtures/scene_v9_stairs.ron")).unwrap(),
        gm.viewport,
    );
    assert!(gm.stop_on_stair(cell, "Lyra", 10));
    assert!(gm.stop_on_stair(cell, "Mira", 5));
    gm.apply(None, Command::ClearRoute);
    for (floor, feet) in [(1, 5), (0, 10)] {
        gm.select_floor(floor);
        gm.apply(None, Command::ResumeStair(cell, 0));
        gm.preview_route(None, Some(cell));
        assert_eq!(gm.measured_points().last().unwrap().1.feet, feet);
        assert_eq!(gm.scene.stairs()[0].positions[0].feet, 10);
    }
    for (floor, feet) in [(0, 5), (1, 10)] {
        gm.select_floor(floor);
        gm.apply(None, Command::ResumeStair(cell, 0));
        gm.apply(None, Command::TraverseStair(cell));
        assert_eq!(gm.scene.active_floor(), 1 - floor);
        assert_eq!(gm.route_feet(), feet);
        assert_eq!(gm.scene.stairs()[0].positions[0].feet, 10);
    }
    assert!(gm.stop_on_stair(cell, "Lyra", 5));
    assert_eq!(gm.scene.stairs()[0].positions.len(), 2);
    assert_eq!(gm.scene.stairs()[0].positions[0].feet, 5);
    gm.apply(None, Command::ResumeStair(cell, 0));
    gm.apply(None, Command::RoutePoint(cell));
    gm.apply(None, Command::ConfirmStairExit);
    assert_eq!(gm.scene.stairs()[0].positions.len(), 1);
    let saved = scene_from_ron(&scene_to_ron(&gm.scene).unwrap()).unwrap();
    assert_eq!(saved.stairs()[0].positions[0].name, "Mira");
}

#[test]
fn stair_positions_follow_the_table_fog_curtain_and_campaign_copy() {
    use table_core::files::{campaign_from_ron, campaign_to_ron};
    let mut campaign = campaign_from_ron(include_str!("fixtures/campaign_v11_stairs.ron")).unwrap();
    let mut gm = session();
    let copy = &campaign.scenes()[0];
    let id = copy.id;
    gm.open_scene(copy.scene.clone(), gm.viewport);
    let cell = CellPos::new(0, 0);
    assert_eq!(gm.scene.stairs()[0].positions, []);
    assert!(gm.stop_on_stair(cell, "Lyra", 10));
    assert!(gm.stop_on_stair(cell, "Mira", 5));
    assert_eq!(gm.table_stair_positions(), []);
    gm.curtain.toggle();
    let lower = gm.table_stair_positions();
    assert_eq!(lower.len(), 1);
    assert!(lower[0].1.contains("Lyra, 10"));
    gm.select_floor(1);
    assert_eq!(lower, gm.table_stair_positions());
    gm.show_selected_floor();
    let upper = gm.table_stair_positions();
    assert!(upper[0].1.contains("Lyra, 5"));
    assert!(upper[0].1.contains("Mira, 10"));
    let grid = gm.scene.grid();
    gm.scene.fog_mut().set_revealed(grid, cell, false);
    assert_eq!(gm.table_stair_positions(), []);
    assert_eq!(gm.scene.stairs()[0].positions.len(), 2);
    gm.select_floor(0);
    *campaign.scene_mut(id).unwrap() = gm.scene;
    assert_eq!(
        campaign_from_ron(&campaign_to_ron(&campaign).unwrap()).unwrap(),
        campaign
    );
}

#[test]
fn a_character_can_only_transfer_to_a_flight_reached_by_the_route() {
    let mut gm = session();
    let first = CellPos::new(0, 0);
    let next = CellPos::new(3, 0);
    gm.scene.add_floor_above("Gallery").unwrap();
    for cell in [first, next] {
        gm.scene
            .set_cell(
                cell,
                Cell {
                    kind: CellKind::Floor,
                    ..Cell::default()
                },
            )
            .unwrap();
        gm.select_floor(0);
        gm.apply(None, Command::StartStair(cell));
        gm.select_floor(1);
        gm.apply(None, Command::FinishStair(cell));
    }
    assert!(gm.stop_on_stair(first, "Lyra", 5));
    assert!(!gm.stop_on_stair(next, "Lyra", 5));
    gm.apply(None, Command::ResumeStair(first, 0));
    assert!(!gm.stop_on_stair(next, "Lyra", 5));
    assert_eq!(gm.scene.stairs()[0].positions.len(), 1);
    assert_eq!(gm.scene.stairs()[1].positions, []);
    gm.select_floor(0);
    gm.apply(None, Command::RoutePoint(next));
    assert!(gm.stop_on_stair(next, "Lyra", 5));
    assert_eq!(gm.scene.stairs()[0].positions, []);
    assert_eq!(gm.scene.stairs()[1].positions[0].name, "Lyra");
}

#[test]
fn choosing_stair_up_creates_both_landings_immediately() {
    let mut gm = session();
    let cell = CellPos::new(1, 1);
    let upper = gm.scene.add_floor_above("Gallery").unwrap();
    gm.scene
        .set_cell(
            cell,
            Cell {
                kind: CellKind::Floor,
                ..Cell::default()
            },
        )
        .unwrap();
    gm.select_floor(0);
    let command = table_core::cell_menu::stair_menu(&gm, cell, None)
        .into_iter()
        .find(|entry| entry.label == "Лестница наверх")
        .and_then(|entry| entry.command)
        .unwrap();
    gm.apply(None, command);
    assert_eq!(gm.scene.stairs().len(), 1);
    let stair = &gm.scene.stairs()[0];
    assert_eq!(stair.ascending(&gm.scene)[1].floor, upper);
    assert!(stair.ends.iter().all(|landing| landing.cell == cell));
    assert_eq!(gm.table_floor(), 0);
}

#[test]
fn changing_the_length_of_a_measured_stair_clears_the_route() {
    let mut gm = session();
    let scene =
        table_core::files::scene_from_ron(include_str!("fixtures/scene_v9_stairs.ron")).unwrap();
    gm.open_scene(scene, gm.viewport);
    let cell = CellPos::new(0, 0);
    gm.apply(None, Command::RoutePoint(cell));
    gm.apply(None, Command::TraverseStair(cell));
    let measured = gm.route_feet();
    assert!(measured > 0);
    gm.apply(None, Command::StairLength(cell, Some(true)));
    assert_eq!(gm.scene.stairs()[0].feet(&gm.scene), measured + 5);
    assert_eq!(gm.route_feet(), 0);
}

#[test]
fn a_basement_keeps_the_outdoor_approach_walkable_only_at_ground_level() {
    let mut gm = session();
    let from = CellPos::new(3, 5);
    let to = CellPos::new(3, 6);
    gm.scene.set_cell(to, Cell::default()).unwrap();
    let walk = |gm: &mut Session| {
        gm.apply(None, Command::ClearRoute);
        gm.apply(None, Command::RoutePoint(from));
        gm.apply(None, Command::RoutePoint(to));
        gm.route.clone()
    };
    assert_eq!(walk(&mut gm), [from, to]);
    let cellar = gm.scene.insert_floor("Cellar", false).unwrap();
    gm.select_floor(0);
    assert_eq!(walk(&mut gm), [from, to]);
    let gallery = gm.scene.add_floor_above("Gallery").unwrap();
    for level in [cellar, gallery] {
        gm.select_floor(level);
        gm.scene
            .set_cell(
                from,
                Cell {
                    kind: CellKind::Floor,
                    ..Cell::default()
                },
            )
            .unwrap();
        assert_eq!(walk(&mut gm), [from]);
    }
}
