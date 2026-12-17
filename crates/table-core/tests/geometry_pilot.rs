//! Acceptance tests for the isolated construction pilot.
#![allow(clippy::unwrap_used)]
use table_core::{
    calibration::Calibration,
    edit::room_cells,
    geometry_pilot::{Tower, surface},
    grid::CellPos,
    light::{LightLevel, line_of_sight},
    menu::Command,
    scene::CellKind,
    session::Session,
    spells::light_with_casts,
    viewport::{ScreenSize, Viewport},
};

const P: fn(u32, u32) -> CellPos = CellPos::new;

fn session() -> Session {
    Session::new(
        Tower::default().build(),
        Viewport::new(
            ScreenSize {
                width_px: 1280,
                height_px: 720,
            },
            Calibration::default(),
        ),
    )
}

#[test]
fn geometry_pilot_drag_is_atomic_and_undo_restores_the_control_scene() {
    let mut game = session();
    let original = game.scene.clone();
    assert!(Tower::drag(P(0, 0), P(5, 0)).is_none());
    assert!(Tower::drag(P(6, 6), P(6, 6)).is_none());
    let draft = Tower::drag(P(5, 5), P(9, 5)).unwrap();
    let preview = draft.build();
    assert_eq!(draft.diameter(), 9);
    assert_eq!(game.scene, original);
    game.begin_edit();
    game.scene = preview.clone();
    assert!(game.finish_edit());
    assert_eq!(game.scene, preview);
    game.apply(None, Command::Undo);
    assert_eq!(game.scene, original);
}

#[test]
fn geometry_pilot_closed_tower_seals_light_route_and_room_until_the_door_opens() {
    let mut game = session();
    let tower = Tower::default();
    let inside = P(6, 6);
    let beyond = P(12, 6);
    let target = P(19, 9);
    assert_eq!(tower.diameter(), 11);
    assert_eq!(tower.door(), P(11, 6));
    let room = room_cells(&game.scene, inside, false);
    assert!(room.contains(&P(10, 6)));
    assert!(!room.contains(&beyond));
    assert!(game.scene.roof_cells().contains(&inside));
    assert!(!line_of_sight(&game.scene, inside, beyond));
    assert_eq!(
        light_with_casts(&game.scene, &[]).get(beyond),
        LightLevel::Dark
    );
    game.apply(None, Command::RoutePoint(inside));
    game.apply(None, Command::RoutePoint(target));
    assert_eq!(game.unreachable_target(), Some(target));
    assert!(game.scene.toggle_door(tower.door()).unwrap());
    assert!(line_of_sight(&game.scene, inside, beyond));
    assert_ne!(
        light_with_casts(&game.scene, &[]).get(beyond),
        LightLevel::Dark
    );
    assert_eq!(room_cells(&game.scene, inside, false), room);
    game.apply(None, Command::ClearRoute);
    game.apply(None, Command::RoutePoint(inside));
    game.apply(None, Command::RoutePoint(target));
    assert_eq!(game.route.last(), Some(&target));
    assert!(game.route.contains(&tower.door()));
    assert!(game.route.contains(&P(14, 7)));
}

#[test]
fn geometry_pilot_secret_door_matches_unbroken_masonry() {
    let tower = Tower::default();
    let mut scene = tower.build();
    tower.set_entrance(&mut scene, Some(true));
    let player = scene.table_view();
    tower.set_entrance(&mut scene, None);
    assert_eq!(scene.cell(tower.door()).unwrap().kind, CellKind::Wall);
    assert_eq!(player.cell(tower.door()), scene.cell(tower.door()));
    for y in 0_u16..48 {
        for x in 0_u16..48 {
            let sample = |s| {
                surface(
                    tower,
                    s,
                    10.0 + f32::from(x) / 16.0,
                    5.0 + f32::from(y) / 16.0,
                )
            };
            assert_eq!(sample(&scene), sample(&player));
        }
    }
}

#[test]
fn geometry_pilot_curves_respect_the_grid_and_miniature_bases() {
    for radius in 3..=5 {
        let tower = Tower::drag(P(6, 6), P(6 + radius, 6)).unwrap();
        let scene = tower.build();
        for y in 0_u16..13 {
            for x in 0_u16..24 {
                let pos = P(x.into(), y.into());
                let cx = f32::from(x) + 0.5;
                let cy = f32::from(y) + 0.5;
                if scene.cell(pos).unwrap().kind == CellKind::Wall {
                    assert!(surface(tower, &scene, cx, cy).stone(), "{pos:?}");
                } else {
                    for angle in 0_u16..32 {
                        let a = f32::from(angle) * std::f32::consts::TAU / 32.0;
                        assert!(
                            !surface(tower, &scene, cx + 0.499 * a.cos(), cy + 0.499 * a.sin())
                                .stone(),
                            "{pos:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn geometry_pilot_undo_tracks_the_visible_curve_and_respects_fog() {
    use table_core::geometry_pilot::{Action, Study};
    let mut study = Study::default();
    let mut game = session();
    let original = game.scene.clone();
    study.apply(&mut game, Action::Fog);
    let grid = game.scene.grid();
    assert!(!game.scene.fog().is_revealed(grid, P(19, 9)));
    let draft = Tower::drag(P(5, 5), P(9, 5)).unwrap();
    study.apply(&mut game, Action::Build(draft));
    assert_eq!(study.tower, draft);
    assert!(!game.scene.fog().is_revealed(grid, P(19, 9)));
    study.apply(&mut game, Action::Break);
    assert_eq!(game.scene.cell(P(5, 1)).unwrap().kind, CellKind::Floor);
    assert!(!surface(draft, &game.scene, 5.5, 1.5).stone());
    study.apply(&mut game, Action::Undo);
    assert!(surface(draft, &game.scene, 5.5, 1.5).stone());
    study.apply(&mut game, Action::Undo);
    assert_eq!(study.tower, Tower::default());
    study.apply(&mut game, Action::Undo);
    assert_eq!(game.scene, original);
}

#[test]
fn geometry_pilot_ring_has_no_visual_breaks_at_tile_edges() {
    let tower = Tower::default();
    let scene = tower.build();
    for degree in 35_u16..=325 {
        let angle = f32::from(degree).to_radians();
        assert!(
            surface(
                tower,
                &scene,
                6.5 + 5.0 * angle.cos(),
                6.5 + 5.0 * angle.sin()
            )
            .stone(),
            "gap at {degree} degrees"
        );
    }
    assert_eq!(
        scene.cell(P(6, 6)).unwrap().theme,
        table_core::scene::ThemeId(1)
    );
}

#[test]
fn every_supported_drag_has_a_sealed_tower_and_accessible_reference_room() {
    use table_core::geometry_pilot::{Action, Study};
    for y in 0..13 {
        for x in 0..13 {
            for radius in 3..=5 {
                let Some(tower) = Tower::drag(P(x, y), P(x + radius, y)) else {
                    continue;
                };
                let mut game = session();
                let mut study = Study::default();
                study.apply(&mut game, Action::Build(tower));
                study.apply(&mut game, Action::Route);
                assert!(game.unreachable_target().is_some(), "{tower:?}");
                assert!(game.scene.roof_cells().contains(&P(x, y)), "{tower:?}");
                study.apply(&mut game, Action::Toggle);
                study.apply(&mut game, Action::Route);
                assert_eq!(game.route.last(), Some(&P(19, 9)), "{tower:?}");
                assert!(game.route.contains(&tower.door()), "{tower:?}");
            }
        }
    }
}

#[test]
fn restored_door_follows_the_same_masonry_course_as_the_ring() {
    let tower = Tower::default();
    let mut scene = tower.build();
    tower.set_entrance(&mut scene, None);
    let north = surface(tower, &scene, 6.5, 1.5);
    for degrees in -14_i16..=14 {
        let a = f32::from(degrees).to_radians();
        let stone = surface(tower, &scene, 6.5 + 5.0 * a.cos(), 6.5 + 5.0 * a.sin());
        assert!(stone.stone());
        assert!((stone.uv[1] - north.uv[1]).abs() < 0.001);
    }
}
