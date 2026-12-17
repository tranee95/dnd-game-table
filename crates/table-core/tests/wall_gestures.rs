//! Wall tools in the regular editor.
#![allow(clippy::unwrap_used)]
use table_core::{
    calibration::Calibration,
    construction::{WallControl, WallEvent, WallShape},
    grid::{CellPos, GridSize},
    menu::Command,
    scene::{Cell, CellKind, Scene, ThemeId, WallPath},
    session::Session,
    tools::Mode,
    viewport::{ScreenSize, Viewport},
};
const P: fn(u32, u32) -> CellPos = CellPos::new;

fn game(mode: Mode) -> Session {
    let mut s = Session::new(
        Scene::new("Map", GridSize::new(20, 16).unwrap(), ThemeId(0)),
        Viewport::new(
            ScreenSize {
                width_px: 1280,
                height_px: 720,
            },
            Calibration::default(),
        ),
    );
    s.apply(None, Command::SetMode(mode));
    s
}

fn drag(s: &mut Session, a: (i64, i64), b: (i64, i64)) {
    s.begin_edit();
    s.wall_event(WallEvent::Press(a), None);
    s.wall_event(WallEvent::Move(b), None);
    s.wall_event(WallEvent::Release(b), None);
    s.finish_edit();
}

#[test]
fn room_preview_is_exact_and_release_makes_one_edit() {
    let mut s = game(Mode::WallRoom);
    s.wall_theme = Some(ThemeId(1));
    s.wall_look = 3;
    s.terrain_theme = Some(ThemeId(2));
    s.terrain_look = 5;
    let original = s.scene.clone();
    s.begin_edit();
    s.wall_event(WallEvent::Press((10, 8)), None);
    s.wall_event(WallEvent::Move((1, 1)), None);
    let draft = s.construction_preview().unwrap();
    assert_eq!(draft.changes.len(), 80);
    assert_eq!(
        draft
            .changes
            .iter()
            .filter(|c| c.cell.kind == CellKind::Wall)
            .count(),
        32
    );
    assert!(s.wall_label().contains("48"));
    assert!(s.wall_label().contains("50 × 40"));
    let changes = draft.changes.clone();
    assert_eq!(s.scene, original);
    s.wall_event(WallEvent::Release((1, 1)), None);
    assert!(!s.finish_edit());
    for c in changes {
        assert_eq!(s.scene.cell(c.pos), Some(c.cell));
    }
    assert_eq!(
        s.scene.cell(P(1, 1)).unwrap(),
        Cell {
            theme: ThemeId(1),
            look: 3,
            kind: CellKind::Wall
        }
    );
    assert_eq!(
        s.scene.cell(P(2, 2)).unwrap(),
        Cell {
            theme: ThemeId(2),
            look: 5,
            kind: CellKind::Floor
        }
    );
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, original);
}

#[test]
fn floor_checkbox_switches_between_round_room_and_outline() {
    let mut s = game(Mode::WallRoom);
    s.wall_control(WallControl::Floor);
    s.set_wall_shape(WallShape::Circle);
    drag(&mut s, (7, 7), (10, 11));
    assert_eq!(s.scene.cell(P(7, 7)).unwrap().kind, CellKind::Void);
    assert_eq!(
        s.scene.wall_geometry()[&P(12, 7)].path,
        WallPath::Circle {
            center: P(7, 7),
            radius: 5
        }
    );
    s.wall_control(WallControl::Floor);
    drag(&mut s, (7, 7), (12, 7));
    assert_eq!(s.scene.cell(P(7, 7)).unwrap().kind, CellKind::Floor);
    assert_eq!(s.scene.cell(P(2, 2)).unwrap().kind, CellKind::Void);
}

#[test]
fn cancel_near_edge_and_lost_focus_do_not_grow_or_arm_release() {
    let mut s = game(Mode::WallRoom);
    s.set_wall_shape(WallShape::Circle);
    let original = s.scene.clone();
    for i in 0..4 {
        s.apply(None, Command::SetMode(Mode::WallRoom));
        s.wall_event(WallEvent::Press((1, 1)), None);
        s.wall_event(WallEvent::Move((5, 1)), None);
        assert_eq!(s.construction_preview().unwrap().grid.cols(), 23);
        match i {
            0 => {
                assert_eq!(s.escape(), None);
            }
            1 => s.cancel_wall_gesture(),
            2 => s.apply(None, Command::SetMode(Mode::WallLine)),
            _ => s.open_scene(original.clone(), s.viewport),
        }
        s.wall_event(WallEvent::Release((5, 1)), None);
        assert_eq!(s.scene, original);
        assert!(s.construction_preview().is_none());
    }
    s.apply(None, Command::SetMode(Mode::WallRoom));
    drag(&mut s, (1, 1), (5, 1));
    assert_eq!(s.scene.grid().cols(), 23);
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, original);
}

#[test]
fn chained_lines_include_the_first_cell_and_escape_finishes_the_chain() {
    let mut s = game(Mode::WallLine);
    drag(&mut s, (2, 2), (2, 2));
    assert_eq!(s.scene.cell(P(2, 2)).unwrap().kind, CellKind::Wall);
    s.wall_event(WallEvent::Move((5, 5)), None);
    assert!(s.construction_preview().is_some());
    drag(&mut s, (5, 5), (5, 5));
    let first = s.scene.clone();
    drag(&mut s, (8, 5), (8, 5));
    assert_eq!(s.scene.cell(P(7, 5)).unwrap().kind, CellKind::Wall);
    s.wall_event(WallEvent::Move((12, 5)), None);
    assert_eq!(s.escape(), None);
    assert_eq!(s.tools.mode(), Mode::WallLine);
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, first);
    drag(&mut s, (15, 5), (15, 5));
    assert_eq!(s.scene.cell(P(9, 5)).unwrap().kind, CellKind::Void);
}

#[test]
fn rounded_is_visual_only_and_hidden_on_circles() {
    let mut s = game(Mode::WallRoom);
    assert!(s.wall_rounded());
    s.toggle_wall_rounding();
    drag(&mut s, (1, 1), (5, 5));
    s.toggle_wall_rounding();
    drag(&mut s, (8, 1), (12, 5));
    assert!(!s.scene.wall_geometry()[&P(1, 1)].rounded);
    assert!(s.scene.wall_geometry()[&P(8, 1)].rounded);
    for x in 1..=5 {
        for y in 1..=5 {
            assert_eq!(s.scene.cell(P(x, y)), s.scene.cell(P(x + 7, y)));
        }
    }
    s.set_wall_shape(WallShape::Circle);
    drag(&mut s, (8, 10), (11, 10));
    assert!(!s.scene.wall_geometry()[&P(11, 10)].rounded);
    assert!(s.wall_rounded());
}

#[test]
fn invalid_endpoint_cannot_commit_last_good_preview() {
    let mut s = game(Mode::WallRoom);
    s.scene.auto_expand = false;
    let original = s.scene.clone();
    s.wall_event(WallEvent::Press((1, 1)), None);
    s.wall_event(WallEvent::Move((5, 5)), None);
    s.wall_event(WallEvent::Release((-1, 6)), None);
    assert_eq!(s.scene, original);
    assert!(!s.wall_label().is_empty());
    drag(&mut s, (2, 2), (2, 6));
    assert_eq!(s.scene.cell(P(2, 4)).unwrap().kind, CellKind::Wall);
}

#[test]
fn context_row_and_floor_choice_follow_room_mode() {
    let mut s = game(Mode::WallRoom);
    let buttons = s.wall_controls(800.0, 90.0);
    assert!(
        buttons
            .iter()
            .all(|b| b.rect.x + b.rect.w <= 800.0 && b.rect.y >= 90.0)
    );
    assert!(
        buttons
            .iter()
            .any(|b| b.action == WallControl::Round && b.selected)
    );
    s.wall_control(WallControl::Shape(WallShape::Circle));
    assert!(
        !s.wall_controls(800.0, 90.0)
            .iter()
            .any(|b| b.action == WallControl::Round)
    );
    s.wall_control(WallControl::Mode(Mode::WallLine));
    assert!(
        s.wall_controls(800.0, 90.0)
            .iter()
            .any(|b| b.action == WallControl::Round)
    );
    assert!(
        !s.wall_controls(800.0, 90.0)
            .iter()
            .any(|b| matches!(b.action, WallControl::Shape(_)))
    );
}
#[test]
fn rounded_corner_trims_only_the_exposed_wall_edge() {
    use table_core::construction::WallTrim;
    let mut s = game(Mode::WallRoom);
    drag(&mut s, (1, 1), (6, 6));
    let trim = WallTrim::at(&s.scene, P(1, 1), |_| true).unwrap();
    assert!(trim.cut([0.01, 0.01]));
    assert!(!trim.cut([0.5, 0.5]));
    assert!(!trim.cut([0.9, 0.01]));
    assert!(WallTrim::at(&s.scene, P(1, 1), |_| false).is_none());
    assert!(WallTrim::at(&s.scene, P(3, 1), |_| true).is_none());
}

#[test]
fn changing_only_the_finish_redraws_both_maps_without_relighting() {
    let mut s = game(Mode::WallRoom);
    let mut redraw = table_core::render::RedrawState::default();
    drag(&mut s, (2, 2), (7, 7));
    redraw.update(&s);
    s.toggle_wall_rounding();
    s.wall_event(WallEvent::Press((2, 2)), None);
    s.wall_event(WallEvent::Move((7, 7)), None);
    let preview = redraw.update(&s);
    assert!(!preview.tiles && !preview.gm_map);
    s.wall_event(WallEvent::Release((7, 7)), None);
    let applied = redraw.update(&s);
    assert!(applied.tiles && applied.gm_map);
    assert!(!applied.light);
    s.apply(None, Command::Undo);
    let undo = redraw.update(&s);
    assert!(undo.tiles && undo.gm_map);
    assert!(s.scene.wall_geometry()[&P(2, 2)].rounded);
}

#[test]
fn wall_remove_and_railings_still_offer_a_way_back_to_drawing() {
    for mode in [
        Mode::WallRemove,
        Mode::WoodRail,
        Mode::StoneRail,
        Mode::IronRail,
    ] {
        let mut s = game(mode);
        let buttons = s.wall_controls(860.0, 0.0);
        assert_eq!(buttons.len(), 4);
        assert_eq!(
            buttons.iter().map(|b| b.action).collect::<Vec<_>>(),
            [
                Mode::WallFreehand,
                Mode::WallLine,
                Mode::WallRoom,
                Mode::WallCorridor
            ]
            .map(WallControl::Mode)
        );
        s.wall_control(WallControl::Mode(Mode::WallRoom));
        assert_eq!(s.tools.mode(), Mode::WallRoom);
    }
}

#[test]
fn visible_ring_continues_between_diagonal_stones_without_covering_a_base() {
    use table_core::construction::WallTrim;
    let mut s = game(Mode::WallRoom);
    s.set_wall_shape(WallShape::Circle);
    drag(&mut s, (7, 7), (12, 7));
    // A diagonal pinch between (9,2) and (10,3).
    let p = P(10, 2);
    assert_eq!(s.scene.cell(p).unwrap().kind, CellKind::Void);
    let arc = WallTrim::at(&s.scene, p, |_| true).unwrap();
    assert!(arc.cut([0.01, 0.99]));
    assert!(!arc.cut([0.2, 0.8]));
    assert!(WallTrim::at(&s.scene, p, |cell| cell == p).is_none());
    let gap = P(9, 2);
    table_core::edit::remove_walls(&mut s.scene, &[gap]);
    assert!(WallTrim::at(&s.scene, gap, |_| true).is_none());
}

#[test]
fn preview_texture_source_matches_the_final_floor_without_changing_the_original() {
    let mut s = game(Mode::WallRoom);
    let original = s.scene.clone();
    s.set_room_floor(ThemeId(1), 2);
    assert_eq!(s.tools.mode(), Mode::WallRoom);
    s.set_wall_shape(WallShape::Circle);
    s.wall_event(WallEvent::Press((6, 6)), None);
    s.wall_event(WallEvent::Move((11, 6)), None);
    let draft = s.construction_preview().unwrap();
    let preview = draft.texture_scene().unwrap();
    assert_eq!(s.scene, original);
    assert_eq!(preview.cell(P(6, 6)).unwrap().theme, ThemeId(1));
    s.wall_event(WallEvent::Release((11, 6)), None);
    assert_eq!(preview, s.scene);
}

#[test]
fn shift_moves_the_whole_preview_then_resumes_sizing_from_the_new_center() {
    for floor in [true, false] {
        let mut s = game(Mode::WallRoom);
        if !floor {
            s.wall_control(WallControl::Floor);
        }
        s.set_wall_shape(WallShape::Circle);
        let original = s.scene.clone();
        s.wall_event(WallEvent::Press((5, 6)), None);
        s.wall_event(WallEvent::Move((8, 6)), None);
        s.wall_event(WallEvent::Translate((12, 7)), None);
        assert_eq!(s.wall_center(), Some((9, 7)));
        assert!(s.wall_label().contains("Ø 7"));
        assert_eq!(s.scene, original);
        s.wall_event(WallEvent::Release((13, 7)), None);
        assert_eq!(
            s.scene.wall_geometry()[&P(13, 7)].path,
            WallPath::Circle {
                center: P(9, 7),
                radius: 4
            }
        );
        s.apply(None, Command::Undo);
        assert_eq!(s.scene, original);
    }
}

#[test]
fn move_a_placed_room_repeatedly_restores_terrain_and_undo_one_step_at_a_time() {
    let mut s = game(Mode::WallRoom);
    s.set_wall_shape(WallShape::Circle);
    s.scene
        .set_cell(
            P(3, 5),
            Cell {
                kind: CellKind::Floor,
                theme: ThemeId(1),
                look: 2,
            },
        )
        .unwrap();
    let original = s.scene.clone();
    drag(&mut s, (5, 5), (8, 5));
    let first = s.scene.clone();
    assert!(s.circle_handle(P(5, 5)));
    s.wall_look = 4;
    s.wall_event(WallEvent::Press((5, 5)), None);
    s.wall_event(WallEvent::Move((8, 6)), None);
    assert_eq!(s.wall_center(), Some((8, 6)));
    assert_eq!(s.scene, first);
    assert_eq!(
        s.construction_preview()
            .unwrap()
            .texture_scene()
            .unwrap()
            .cell(P(3, 5)),
        original.cell(P(3, 5))
    );
    s.wall_event(WallEvent::Release((8, 6)), None);
    assert_eq!(s.scene.cell(P(3, 5)), original.cell(P(3, 5)));
    assert_eq!(s.scene.cell(P(11, 6)), first.cell(P(8, 5)));
    let second = s.scene.clone();
    drag(&mut s, (8, 6), (15, 6));
    assert_eq!(s.scene.cell(P(8, 6)), original.cell(P(8, 6)));
    assert_eq!(
        s.scene.wall_geometry()[&P(18, 6)].path,
        WallPath::Circle {
            center: P(15, 6),
            radius: 3
        }
    );
    for before in [second, first, original] {
        s.apply(None, Command::Undo);
        assert_eq!(s.scene, before);
    }
}

#[test]
fn moving_an_outline_leaves_contents_and_cancel_or_blocked_move_is_a_noop() {
    let mut s = game(Mode::WallRoom);
    s.wall_control(WallControl::Floor);
    s.set_wall_shape(WallShape::Circle);
    s.scene
        .set_cell(
            P(5, 5),
            Cell {
                kind: CellKind::Floor,
                ..Cell::default()
            },
        )
        .unwrap();
    s.scene
        .set_cell(
            P(15, 8),
            Cell {
                kind: CellKind::Window,
                ..Cell::default()
            },
        )
        .unwrap();
    drag(&mut s, (5, 5), (8, 5));
    let placed = s.scene.clone();
    s.wall_event(WallEvent::Press((5, 5)), None);
    s.wall_event(WallEvent::Move((0, 1)), None);
    assert_eq!(s.construction_preview().unwrap().grid.cols(), 23);
    assert_eq!(s.escape(), None);
    s.wall_event(WallEvent::Release((0, 1)), None);
    assert_eq!(s.scene, placed);
    drag(&mut s, (5, 5), (12, 8));
    assert_eq!(s.scene, placed);
    drag(&mut s, (5, 5), (0, 1));
    assert_eq!(s.scene.grid().cols(), 23);
    assert_eq!(s.scene.cell(P(8, 7)).unwrap().kind, CellKind::Floor);
    assert!(s.circle_handle(P(3, 3)));
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, placed);
    assert!(s.circle_handle(P(5, 5)));
    table_core::edit::remove_walls(&mut s.scene, &[P(8, 5)]);
    assert!(!s.circle_handle(P(5, 5)));
}

#[test]
fn freehand_follows_the_entire_stroke_without_filling_or_committing_early() {
    let mut s = game(Mode::WallFreehand);
    s.set_wall_shape(WallShape::Circle);
    assert!(!s.drawing_circle());
    let before = s.scene.clone();
    s.wall_event(WallEvent::Press((8, 6)), None);
    for p in [(8, 2), (3, 2), (3, 6), (5, 6), (3, 6)] {
        s.wall_event(WallEvent::Move(p), None);
    }
    assert_eq!(s.scene, before);
    let draft = s.construction_preview().unwrap();
    assert_eq!(draft.changes.len(), 16);
    assert!(draft.changes.iter().all(|c| c.cell.kind == CellKind::Wall));
    s.wall_event(WallEvent::Release((4, 7)), None);
    for p in [P(8, 4), P(5, 2), P(3, 5), P(5, 6), P(4, 7)] {
        assert_eq!(s.scene.cell(p).unwrap().kind, CellKind::Wall);
        assert!(s.scene.wall_geometry()[&p].rounded);
    }
    assert_eq!(s.scene.cell(P(6, 4)).unwrap().kind, CellKind::Void);
    assert!(!s.wall_active());
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, before);
}

#[test]
fn freehand_cancellation_conflicts_and_a_single_click_are_atomic() {
    let mut s = game(Mode::WallFreehand);
    s.scene
        .set_cell(
            P(6, 2),
            Cell {
                kind: CellKind::Window,
                ..Cell::default()
            },
        )
        .unwrap();
    let before = s.scene.clone();
    s.wall_event(WallEvent::Press((2, 2)), None);
    s.wall_event(WallEvent::Move((8, 2)), None);
    s.wall_event(WallEvent::Move((8, 5)), None);
    assert_eq!(s.wall_conflict(), Some(P(6, 2)));
    s.wall_event(WallEvent::Release((8, 5)), None);
    assert_eq!(s.scene, before);
    s.wall_event(WallEvent::Press((2, 2)), None);
    s.wall_event(WallEvent::Move((-2, 3)), None);
    s.cancel_wall_gesture();
    s.wall_event(WallEvent::Release((-2, 3)), None);
    assert_eq!(s.scene, before);
    drag(&mut s, (4, 4), (4, 4));
    assert_eq!(s.scene.cell(P(4, 4)).unwrap().kind, CellKind::Wall);
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, before);
}

#[test]
fn room_remembers_floor_choice_and_preserves_existing_floor_when_unchecked() {
    let mut s = game(Mode::WallRoom);
    let inside = Cell {
        kind: CellKind::Floor,
        theme: ThemeId(1),
        look: 3,
    };
    s.scene.set_cell(P(4, 4), inside).unwrap();
    let floor_selected = |s: &Session| {
        s.wall_controls(900.0, 0.0)
            .into_iter()
            .find(|b| b.action == WallControl::Floor)
            .map(|b| b.selected)
    };
    assert_eq!(floor_selected(&s), Some(true));
    s.wall_control(WallControl::Floor);
    s.wall_control(WallControl::Mode(Mode::WallFreehand));
    assert_eq!(floor_selected(&s), None);
    assert!(
        !s.wall_controls(900.0, 0.0)
            .iter()
            .any(|b| matches!(b.action, WallControl::Shape(_)))
    );
    s.wall_control(WallControl::Mode(Mode::WallRoom));
    assert_eq!(floor_selected(&s), Some(false));
    drag(&mut s, (2, 2), (6, 6));
    assert_eq!(s.scene.cell(P(4, 4)), Some(inside));
    assert_eq!(s.scene.cell(P(3, 3)).unwrap().kind, CellKind::Void);
    assert_eq!(s.scene.cell(P(2, 4)).unwrap().kind, CellKind::Wall);
}
