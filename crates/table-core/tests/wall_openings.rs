//! Editable openings and continuous masonry on the tactical grid.
#![allow(clippy::unwrap_used)]
use table_core::{
    calibration::Calibration,
    construction::{WallControl, WallEvent, WallShape},
    files::{campaign_from_ron, campaign_to_ron, scene_from_ron, scene_to_ron},
    grid::{CellPos, GridSize},
    menu::Command,
    scene::{Cell, CellKind, Scene, ThemeId},
    session::Session,
    tools::Mode,
    viewport::{ScreenSize, Viewport},
    walls::{
        Masonry,
        WallAxis::{Horizontal, Vertical},
    },
};
const P: fn(u32, u32) -> CellPos = CellPos::new;
fn game() -> Session {
    Session::new(
        Scene::new("Workshop", GridSize::new(22, 18).unwrap(), ThemeId(0)),
        Viewport::new(
            ScreenSize {
                width_px: 1280,
                height_px: 720,
            },
            Calibration::default(),
        ),
    )
}
fn draw(s: &mut Session, mode: Mode, a: (i64, i64), b: (i64, i64)) {
    s.apply(None, Command::SetMode(mode));
    s.wall_event(WallEvent::Press(a), None);
    s.wall_event(WallEvent::Release(b), None).unwrap();
    s.cancel_wall_gesture();
}
fn diagonal() -> Session {
    let mut s = game();
    s.wall_look = 3;
    draw(&mut s, Mode::WallLine, (2, 2), (15, 15));
    s
}
#[test]
fn earlier_openings_survive_scene_and_campaign_migration() {
    let mut s = scene_from_ron(include_str!("fixtures/scene_v15_opening.ron")).unwrap();
    assert!(s.restore_wall(P(2, 2)));
    assert_eq!(s.cell(P(2, 2)).unwrap().look, 2);
    let c = campaign_from_ron(include_str!("fixtures/campaign_v20_opening.ron")).unwrap();
    assert_eq!(c.trash().len(), 1);
    assert_eq!(campaign_from_ron(&campaign_to_ron(&c).unwrap()).unwrap(), c);
}
#[test]
fn diagonal_openings_clear_approaches_and_restore_the_exact_original() {
    for axis in [Horizontal, Vertical] {
        for mode in [Mode::Door, Mode::SecretDoor, Mode::Window, Mode::Gate] {
            let mut s = diagonal();
            let p = P(7, 7);
            let before = s.scene.clone();
            s.apply(None, Command::SetMode(mode));
            s.wall_control(WallControl::Axis(Some(axis)));
            let plan = s.opening_plan(p).unwrap();
            assert_eq!(plan.axis, axis);
            assert_eq!(plan.leaves.len(), if mode == Mode::Gate { 2 } else { 1 });
            assert!(!plan.adjustments.is_empty());
            assert_eq!(s.scene, before);
            s.commit_opening(&plan, None).unwrap();
            if mode == Mode::SecretDoor {
                assert_eq!(s.scene.table_view(), before);
            }
            let mut loaded = scene_from_ron(&scene_to_ron(&s.scene).unwrap()).unwrap();
            for leaf in &plan.leaves {
                assert_eq!(loaded.wall_geometry()[leaf].opening.unwrap().axis, axis);
                for delta in [-1, 1] {
                    let next = if axis == Horizontal {
                        P(leaf.x, leaf.y.checked_add_signed(delta).unwrap())
                    } else {
                        P(leaf.x.checked_add_signed(delta).unwrap(), leaf.y)
                    };
                    assert!(!loaded.cell(next).unwrap().kind.is_partition());
                }
                if mode == Mode::Gate {
                    loaded.toggle_door(*leaf).unwrap();
                    let open = loaded.cell(*leaf).unwrap().kind.opening();
                    assert!(
                        plan.leaves
                            .iter()
                            .all(|&q| loaded.cell(q).unwrap().kind.opening() == open)
                    );
                }
            }
            assert!(loaded.restore_wall(*plan.leaves.last().unwrap()));
            assert_eq!(loaded, before);
            s.apply(None, Command::Undo);
            assert_eq!(s.scene, before);
        }
    }
}
#[test]
fn circular_openings_use_the_tangent_and_both_gate_leaves() {
    let mut s = game();
    s.set_wall_shape(WallShape::Circle);
    draw(&mut s, Mode::WallRoom, (9, 9), (14, 9));
    let original = s.scene.clone();
    for (p, axis) in [(P(9, 4), Horizontal), (P(14, 9), Vertical)] {
        for mode in [Mode::Gate, Mode::Window, Mode::SecretDoor, Mode::Door] {
            s.apply(None, Command::SetMode(mode));
            let plan = s.opening_plan(p).unwrap();
            assert_eq!(plan.axis, axis);
            assert!(plan.adjustments.is_empty());
            s.commit_opening(&plan, None).unwrap();
            if mode == Mode::SecretDoor {
                assert_eq!(s.scene.table_view(), original);
            }
            s.wall_control(WallControl::Restore);
            let removal = s.opening_plan(*plan.leaves.last().unwrap()).unwrap();
            s.commit_opening(&removal, None).unwrap();
            assert_eq!(s.scene, original);
        }
    }
}
#[test]
fn overlapping_edits_block_restore_and_stale_plans_never_overwrite() {
    let mut s = diagonal();
    let p = P(8, 8);
    s.apply(None, Command::SetMode(Mode::Door));
    let plan = s.opening_plan(p).unwrap();
    s.commit_opening(&plan, None).unwrap();
    assert!(s.commit_opening(&plan, None).is_err());
    let q = plan.adjustments[0].pos;
    let mut changed = s.scene.cell(q).unwrap();
    changed.look = 5;
    s.scene.set_cell(q, changed).unwrap();
    let edited = s.scene.clone();
    assert!(!s.scene.restore_wall(p));
    assert_eq!(s.scene, edited);
}
#[test]
fn junctions_and_isolated_gate_leave_no_partial_openings() {
    let mut s = game();
    draw(&mut s, Mode::WallLine, (1, 6), (14, 6));
    draw(&mut s, Mode::WallLine, (6, 1), (6, 13));
    s.apply(None, Command::SetMode(Mode::Gate));
    assert!(s.opening_plan(P(6, 6)).is_err());
    s.scene
        .set_cell(
            P(18, 12),
            Cell {
                kind: CellKind::Wall,
                ..Cell::default()
            },
        )
        .unwrap();
    assert!(s.opening_plan(P(18, 12)).is_err());
}
#[test]
fn diagonals_keep_a_continuous_grain_and_never_cover_a_free_base() {
    let game = diagonal();
    let first = Masonry::at(&game.scene, P(7, 7), |_| true).unwrap();
    let second = Masonry::at(&game.scene, P(8, 8), |_| true).unwrap();
    let [x, y] = first.uv([0.5, 0.5]);
    let [u, v] = second.uv([0.5, 0.5]);
    assert!((y - v).abs() < 0.001);
    assert!((u - x - 2.0_f32.sqrt()).abs() < 0.001);
    for cell in [P(7, 6), P(8, 7), P(6, 8)] {
        if let Some(m) = Masonry::at(&game.scene, cell, |_| true) {
            for uv in [[0.5, 0.5], [0.8, 0.8], [0.1, 0.7]] {
                assert!(!m.stone(uv));
            }
        }
    }
}
