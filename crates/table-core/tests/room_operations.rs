//! Stage 6 uses real editor gestures, including the release and undo boundaries.
#![allow(clippy::unwrap_used)]
use table_core::{
    calibration::Calibration,
    construction::{RoomOperation as Op, WallControl as C, WallEvent::*, WallShape},
    edit::room_cells,
    files::{scene_from_ron, scene_to_ron},
    grid::{CellPos, GridSize},
    menu::Command,
    scene::{
        BalconyMark, Cell,
        CellKind::{self, Floor, Void, Wall},
        Scene, ThemeId,
    },
    session::Session,
    tools::Mode,
    viewport::{ScreenSize, Viewport},
};
type Point = (i64, i64);
const P: fn(u32, u32) -> CellPos = CellPos::new;
fn game() -> Session {
    let mut s = Session::new(
        Scene::new("Rooms", GridSize::new(40, 32).unwrap(), ThemeId(0)),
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
fn kind(s: &Session, x: u32, y: u32) -> CellKind {
    s.scene.cell(P(x, y)).unwrap().kind
}
fn draw(s: &mut Session, a: Point, b: Point) {
    let old = s.scene.clone();
    s.wall_event(Press(a), None);
    s.wall_event(Move(b), None);
    assert_eq!(s.scene, old);
    let expected = s.construction_preview().unwrap().texture_scene().unwrap();
    s.wall_event(Release(b), None).unwrap();
    assert_eq!(s.scene, expected);
    let loaded = scene_from_ron(&scene_to_ron(&s.scene).unwrap()).unwrap();
    assert!(s.scene.same_content(&loaded));
}
fn corridor(s: &mut Session, w: u8) {
    s.wall_control(C::Mode(Mode::WallCorridor));
    s.wall_control(C::Width(w));
}

fn paved() -> Session {
    let mut s = game();
    let paving = Cell {
        kind: Floor,
        theme: ThemeId(1),
        look: 2,
    };
    for y in 0..32 {
        for x in 0..40 {
            s.scene.set_cell(P(x, y), paving).unwrap();
        }
    }
    s
}

#[test]
fn drawing_buttons_have_compact_hit_targets_and_descriptive_hover_text() {
    let mut s = game();
    for mode in [
        Mode::WallRoom,
        Mode::WallCorridor,
        Mode::Door,
        Mode::TerrainRect,
    ] {
        s.wall_control(C::Mode(mode));
        for shape in [WallShape::Rectangle, WallShape::Cave, WallShape::Polygon] {
            s.set_wall_shape(shape);
            let row = s.wall_controls(960., 25.);
            assert!(row.iter().any(|b| b.selected));
            for b in row {
                assert!((26.0..=36.0).contains(&b.rect.w), "{b:?}");
                assert!(b.label.chars().count() >= 12, "{b:?}");
            }
        }
    }
}

#[test]
fn intersecting_rooms_remove_internal_corners_by_default_for_all_shapes() {
    for shape in [
        WallShape::Rectangle,
        WallShape::Circle,
        WallShape::Ellipse,
        WallShape::Polygon,
        WallShape::Points,
        WallShape::Cave,
    ] {
        let mut s = paved();
        draw(&mut s, (2, 2), (14, 12));
        let old = s.scene.clone();
        s.set_wall_shape(shape);
        if shape == WallShape::Points {
            for p in [(8, 6), (24, 6), (24, 20), (8, 20), (8, 6)] {
                s.wall_event(Press(p), None);
                s.wall_event(Release(p), None);
            }
        } else if matches!(shape, WallShape::Circle | WallShape::Polygon) {
            draw(&mut s, (16, 13), (24, 13));
        } else {
            draw(&mut s, (8, 6), (24, 20));
        }
        for x in 13..=15 {
            for y in 11..=13 {
                assert_eq!(kind(&s, x, y), Floor, "{shape:?} at {x} {y}");
            }
        }
        assert!(
            room_cells(&s.scene, P(4, 4), false).contains(&P(17, 14)),
            "{shape:?}"
        );
        assert!(s.scene.roof_cells().contains(&P(17, 14)), "{shape:?}");
        assert_eq!(kind(&s, 2, 4), Wall);
        s.apply(None, Command::Undo);
        assert_eq!(s.scene, old);
    }
}

#[test]
fn engulfed_towers_leave_no_diagonal_wall_fragments() {
    for radius in 2..=7 {
        let mut s = game();
        s.set_wall_shape(WallShape::Circle);
        draw(&mut s, (10, 10), (10 + radius, 10));
        let old = s.scene.clone();
        s.set_wall_shape(WallShape::Rectangle);
        draw(&mut s, (1, 1), (19, 19));
        for y in 2..19 {
            for x in 2..19 {
                assert_eq!(kind(&s, x, y), Floor, "radius {radius}, {x} {y}");
            }
        }
        s.apply(None, Command::Undo);
        assert_eq!(s.scene, old);
    }
}

#[test]
fn merging_outlines_keeps_the_floor_switch_off() {
    let mut s = game();
    s.wall_control(C::Floor);
    draw(&mut s, (2, 2), (12, 12));
    draw(&mut s, (7, 6), (18, 17));
    for p in [P(7, 8), P(12, 8), P(12, 12), P(9, 12), P(16, 14)] {
        assert_eq!(s.scene.cell(p).unwrap().kind, Void);
    }
    assert_eq!(kind(&s, 2, 4), Wall);
    assert_eq!(kind(&s, 18, 9), Wall);
    assert!(s.scene.roof_cells().is_empty());
}

#[test]
fn room_toolbar_keeps_the_floor_switch_and_leaves_connections_to_corridors() {
    let mut s = game();
    for shape in [
        WallShape::Rectangle,
        WallShape::Circle,
        WallShape::Ellipse,
        WallShape::Polygon,
        WallShape::Points,
        WallShape::Cave,
    ] {
        s.wall_control(C::Shape(shape));
        for width in [900., 1920.] {
            let controls = s.wall_controls(width, 0.);
            assert!(!controls.iter().any(|b| matches!(b.action, C::Operation(_))));
            assert!(controls.iter().any(|b| b.action == C::Floor));
            assert!(
                controls
                    .iter()
                    .any(|b| b.action == C::Mode(Mode::WallCorridor))
            );
        }
    }
    s.wall_control(C::Shape(WallShape::Rectangle));
    assert!(
        s.wall_controls(900., 0.)
            .iter()
            .any(|b| b.action == C::RemoveDividers && b.selected)
    );
    s.wall_control(C::RemoveDividers);
    assert_eq!(s.room_operation(), Op::Build);
    draw(&mut s, (2, 2), (10, 12));
    draw(&mut s, (10, 2), (18, 12));
    assert_eq!(kind(&s, 10, 7), Wall);
    corridor(&mut s, 2);
    draw(&mut s, (7, 7), (13, 7));
    assert_eq!(kind(&s, 10, 6), Wall);
    assert_eq!(kind(&s, 10, 7), Floor);
    assert_eq!(kind(&s, 10, 8), Floor);
    assert_eq!(kind(&s, 10, 9), Wall);
}

#[test]
fn diagonal_corridor_replaces_outdoor_paving_but_keeps_every_room_open() {
    let mut s = paved();
    for (a, b) in [((1, 1), (9, 9)), ((12, 12), (20, 20)), ((23, 23), (31, 31))] {
        draw(&mut s, a, b);
    }
    let old = s.scene.clone();
    corridor(&mut s, 3);
    s.set_room_floor(ThemeId(2), 1);
    s.wall_event(Press((5, 5)), None);
    s.wall_event(Move((27, 27)), None);
    let preview = s.construction_preview().unwrap().texture_scene().unwrap();
    for i in 5..=27 {
        for y in i - 1..=i + 1 {
            assert!(s.corridor_preview_lanes().contains(&(i, y)));
        }
    }
    assert_eq!(s.scene, old);
    s.wall_event(Release((27, 27)), None).unwrap();
    assert_eq!(s.scene, preview);
    assert_eq!(s.corridor_preview_lanes(), []);
    for i in [5, 6, 16, 17, 26, 27] {
        for x in i - 3..=i + 2 {
            assert_eq!(s.scene.cell(P(x, i)), old.cell(P(x, i)), "room at {x}, {i}");
        }
    }
    for i in [10, 11, 21, 22] {
        for x in i - 1..=i + 1 {
            assert_eq!(
                s.scene.cell(P(x, i)),
                Some(Cell {
                    kind: Floor,
                    theme: ThemeId(2),
                    look: 1
                }),
                "paved gap {x}, {i}"
            );
        }
        assert_eq!(kind(&s, i - 2, i), Wall);
        assert_eq!(kind(&s, i + 2, i), Wall);
    }
    s.cancel_wall_gesture();
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, old);
}

#[test]
fn continuing_a_corridor_preserves_the_room_opened_by_the_first_segment() {
    for start in [4, -3] {
        let mut s = paved();
        s.scene.auto_expand = true;
        draw(&mut s, (8, 4), (18, 14));
        let original = s.scene.clone();
        corridor(&mut s, 1);
        s.set_room_floor(ThemeId(2), 1);
        s.wall_event(Press((start, 9)), None);
        let growth = s.wall_event(Release((13, 9)), None).unwrap();
        let shift = growth.shift_x;
        let end = (23 + i64::from(shift), 9);
        s.wall_event(Move(end), None);
        let preview = s.construction_preview().unwrap().texture_scene().unwrap();
        s.wall_event(Press(end), None);
        s.wall_event(Release(end), None).unwrap();
        assert_eq!(s.scene, preview);
        for x in 9..18 {
            for y in 8..=10 {
                assert_eq!(s.scene.cell(P(x + shift, y)), original.cell(P(x, y)));
            }
        }
        assert_eq!(kind(&s, 18 + shift, 9), Floor);
        assert_eq!(kind(&s, 20 + shift, 8), Wall);
        assert_eq!(kind(&s, 20 + shift, 10), Wall);
    }
}

#[test]
fn a_passage_across_an_unfloored_chamber_does_not_add_partitions() {
    let mut s = game();
    s.wall_control(C::Floor);
    draw(&mut s, (8, 4), (18, 14));
    corridor(&mut s, 3);
    draw(&mut s, (4, 9), (24, 9));
    for x in 9..18 {
        assert_eq!(kind(&s, x, 7), Void);
        assert_eq!(kind(&s, x, 11), Void);
        assert_eq!(kind(&s, x, 9), Floor);
    }
    for x in [6, 20] {
        assert_eq!(kind(&s, x, 7), Wall);
        assert_eq!(kind(&s, x, 11), Wall);
    }
}

#[test]
fn corridor_builds_both_flanks_between_rooms_on_paving() {
    for width in 1..=5 {
        let mut s = paved();
        draw(&mut s, (3, 2), (17, 8));
        draw(&mut s, (3, 12), (17, 20));
        let old = s.scene.clone();
        corridor(&mut s, width);
        draw(&mut s, (10, 6), (10, 15));
        let left = 10 - u32::from((width - 1) / 2);
        let right = left + u32::from(width) - 1;
        for y in 8..=12 {
            for x in left..=right {
                assert_eq!(kind(&s, x, y), Floor);
            }
            for x in [left - 1, right + 1] {
                assert_eq!(kind(&s, x, y), Wall, "width {width}, {x} {y}");
                assert_eq!(kind(&s, x, 7), Floor);
                assert_eq!(kind(&s, x, 13), Floor);
            }
        }
        assert!(s.scene.roof_cells().contains(&P(10, 10)));
        s.cancel_wall_gesture();
        s.apply(None, Command::Undo);
        assert_eq!(s.scene, old);
    }
}

#[test]
fn merge_on_pavement_connects_rooms_and_keeps_the_outer_boundary() {
    use table_core::scene::RoofEdit;
    let mut s = paved();
    s.wall_control(C::Operation(Op::Build));
    draw(&mut s, (2, 2), (10, 12));
    draw(&mut s, (16, 2), (24, 12));
    s.scene.edit_roof(0, P(8, 4), RoofEdit::RemoveCell);
    s.scene.edit_roof(0, P(13, 4), RoofEdit::AddCell);
    let old = s.scene.clone();
    draw(&mut s, (7, 4), (19, 10));
    assert_eq!(kind(&s, 10, 7), Wall);
    assert_eq!(kind(&s, 16, 7), Wall);
    s.apply(None, Command::Undo);
    s.wall_control(C::Operation(Op::Merge));
    draw(&mut s, (7, 4), (19, 10));
    for x in 10..=16 {
        assert_eq!(kind(&s, x, 4), Wall);
        assert_eq!(kind(&s, x, 10), Wall);
        assert_eq!(kind(&s, x, 7), Floor);
    }
    assert_eq!(kind(&s, 8, 4), Floor);
    assert_eq!(kind(&s, 19, 8), Floor);
    assert!(s.scene.roof_cells().contains(&P(13, 7)));
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, old);
}

#[test]
fn corridor_turn_on_paving_has_the_same_walls_as_on_empty_ground() {
    for w in 1..=5 {
        let build = |mut s: Session| {
            corridor(&mut s, w);
            draw(&mut s, (6, 6), (24, 6));
            draw(&mut s, (24, 23), (24, 23));
            s
        };
        let paved = build(paved());
        let bare = build(game());
        for y in 0..32 {
            for x in 0..40 {
                assert_eq!(
                    kind(&paved, x, y) == Wall,
                    kind(&bare, x, y) == Wall,
                    "w={w} {x} {y}"
                );
            }
        }
    }
}

#[test]
fn build_preserves_dividers_and_merge_opens_only_the_overlap() {
    let mut s = game();
    s.wall_control(C::Operation(Op::Build));
    s.set_room_floor(ThemeId(1), 2);
    draw(&mut s, (2, 2), (12, 12));
    let old = s.scene.clone();
    s.set_room_floor(ThemeId(2), 1);
    draw(&mut s, (8, 4), (18, 10));
    assert_eq!(kind(&s, 12, 7), Wall);
    assert_eq!(kind(&s, 8, 7), Wall);
    assert_eq!(s.scene.cell(P(9, 7)), old.cell(P(9, 7)));
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, old);
    s.wall_control(C::Operation(Op::Merge));
    s.wall_event(Press((8, 4)), None);
    s.wall_event(Move((18, 10)), None);
    let preview = s.construction_preview().unwrap();
    assert!(preview.removed.contains(&P(12, 7)));
    assert!(!preview.removed.contains(&P(12, 4)));
    s.wall_event(Release((18, 10)), None).unwrap();
    for x in 3..18 {
        assert_eq!(kind(&s, x, 7), Floor);
    }
    assert_eq!(kind(&s, 12, 3), Wall);
    assert_eq!(kind(&s, 12, 4), Wall);
    assert_eq!(s.scene.cell(P(9, 7)), old.cell(P(9, 7)));
    assert_eq!(s.scene.cell(P(12, 7)).unwrap().theme, ThemeId(2));
    assert!(room_cells(&s.scene, P(3, 7), false).contains(&P(17, 7)));
    assert!(s.scene.roof_cells().contains(&P(12, 7)));
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, old);
}
#[test]
fn shared_wall_opens_but_corner_touch_and_ambiguous_partition_do_not() {
    let mut s = game();
    draw(&mut s, (2, 2), (10, 10));
    s.wall_control(C::Operation(Op::Merge));
    draw(&mut s, (10, 10), (17, 17));
    assert_eq!(kind(&s, 10, 10), Wall);
    assert!(!room_cells(&s.scene, P(4, 4), false).contains(&P(12, 12)));
    s.apply(None, Command::Undo);
    s.scene
        .set_cell(
            P(14, 6),
            Cell {
                kind: Wall,
                ..Cell::default()
            },
        )
        .unwrap();
    s.wall_event(Press((10, 3)), None);
    s.wall_event(Move((18, 9)), None);
    assert!(
        s.construction_preview()
            .unwrap()
            .skipped
            .contains(&P(14, 6))
    );
    s.wall_event(Release((18, 9)), None).unwrap();
    assert_eq!(kind(&s, 10, 6), Floor);
    assert_eq!(kind(&s, 14, 6), Wall);
    assert_eq!(kind(&s, 10, 3), Wall);
}
#[test]
fn subtract_on_an_upper_floor_keeps_the_lower_floor_and_does_not_cut_a_hole() {
    let mut s = game();
    draw(&mut s, (1, 1), (19, 19));
    let top = s.scene.add_floor_above("Upper").unwrap();
    s.scene.select_floor(top);
    draw(&mut s, (2, 2), (18, 18));
    let before = s.scene.clone();
    s.wall_control(C::Operation(Op::Subtract));
    draw(&mut s, (6, 6), (13, 13));
    assert_eq!(kind(&s, 6, 8), Wall);
    assert_eq!(kind(&s, 7, 8), Void);
    assert!(!s.scene.balcony().contains_key(&P(7, 8)));
    assert_eq!(s.scene.at_floor(0).cell(P(7, 8)).unwrap().kind, Floor);
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, before);
}
#[test]
fn corridor_anchor_is_private_and_a_turn_is_one_more_undo_step() {
    let mut s = game();
    corridor(&mut s, 2);
    let old = s.scene.clone();
    s.wall_event(Press((5, 6)), None);
    s.wall_event(Release((5, 6)), None);
    assert!(s.wall_active());
    assert_eq!(s.scene, old);
    draw(&mut s, (19, 6), (19, 6));
    let straight = s.scene.clone();
    for y in 5..=8 {
        assert_eq!(kind(&s, 10, y), if y == 5 || y == 8 { Wall } else { Floor });
    }
    draw(&mut s, (19, 23), (19, 23));
    for y in 6..=23 {
        for x in 19..=20 {
            assert_eq!(kind(&s, x, y), Floor);
        }
    }
    for x in 5..=19 {
        for y in 6..=7 {
            assert_eq!(kind(&s, x, y), Floor);
        }
    }
    s.cancel_wall_gesture();
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, straight);
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, old);
}
#[test]
fn every_width_routes_both_ways_above_ground_and_is_direction_independent() {
    for w in 1..=5 {
        for b in [(29, 6), (26, 24), (14, 26), (28, 10)] {
            let mut s = game();
            let top = s.scene.add_floor_above("Upper").unwrap();
            s.scene.select_floor(top);
            corridor(&mut s, w);
            draw(&mut s, (6, 6), b);
            let first = s.scene.clone();
            s.cancel_wall_gesture();
            s.apply(None, Command::Undo);
            draw(&mut s, b, (6, 6));
            assert_eq!(s.scene, first);
            let to = P(u32::try_from(b.0).unwrap(), u32::try_from(b.1).unwrap());
            s.cancel_wall_gesture();
            for p in [P(6, 6), to] {
                s.apply(None, Command::RoutePoint(p));
            }
            assert_eq!(s.route.last(), Some(&to), "{w} {b:?}");
        }
    }
}
#[test]
fn corridor_enters_a_tower_and_cave_without_replacing_their_floors() {
    let mut s = game();
    s.set_wall_shape(WallShape::Circle);
    draw(&mut s, (7, 10), (12, 10));
    s.set_wall_shape(WallShape::Cave);
    draw(&mut s, (22, 3), (38, 19));
    let old = s.scene.clone();
    corridor(&mut s, 1);
    s.set_room_floor(ThemeId(2), 1);
    draw(&mut s, (7, 10), (30, 10));
    assert_eq!(s.scene.cell(P(8, 10)), old.cell(P(8, 10)));
    assert_eq!(kind(&s, 12, 10), Floor);
    assert_eq!(kind(&s, 12, 9), Wall);
    assert!(room_cells(&s.scene, P(7, 10), false).contains(&P(30, 10)));
    assert!(s.scene.roof_cells().contains(&P(17, 10)));
}
#[test]
fn protected_cells_reject_every_operation_without_a_partial_edit() {
    for op in [Op::Build, Op::Merge, Op::Subtract] {
        let mut s = game();
        draw(&mut s, (2, 2), (12, 12));
        s.scene
            .set_cell(
                P(12, 6),
                Cell {
                    kind: CellKind::Window,
                    ..Cell::default()
                },
            )
            .unwrap();
        let before = s.scene.clone();
        s.wall_control(C::Operation(op));
        s.wall_event(Press((8, 4)), None);
        s.wall_event(Release((19, 9)), None);
        assert_eq!(s.scene, before);
        assert_eq!(s.wall_conflict(), Some(P(12, 6)));
        corridor(&mut s, 1);
        s.wall_event(Press((8, 6)), None);
        s.wall_event(Release((17, 6)), None);
        assert_eq!(s.scene, before);
        assert_eq!(s.wall_conflict(), Some(P(12, 6)));
    }
    let mut s = game();
    corridor(&mut s, 3);
    s.scene
        .set_balcony_mark(P(10, 10), BalconyMark::FloorOpening, true);
    let before = s.scene.clone();
    s.wall_event(Press((4, 10)), None);
    s.wall_event(Release((16, 10)), None);
    assert_eq!(s.scene, before);
}
#[test]
fn corridor_growth_includes_both_walls_and_keeps_the_next_anchor_aligned() {
    let mut s = game();
    s.scene.auto_expand = true;
    corridor(&mut s, 3);
    let old = s.scene.clone();
    s.wall_event(Press((6, 0)), None);
    let by = s.wall_event(Release((-2, 0)), None).unwrap();
    assert_eq!(by.shift_y, 2);
    s.wall_event(Move((4, 12)), None);
    assert!(s.construction_preview().is_some());
    s.cancel_wall_gesture();
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, old);
    s.scene.auto_expand = false;
    s.wall_event(Press((6, 0)), None);
    s.wall_event(Release((14, 0)), None);
    assert!(s.construction_preview().is_none());
    assert_eq!(s.scene.grid(), old.grid());
}

#[test]
fn diagonal_passage_reuses_diagonal_masonry_and_leaves_clear_lanes() {
    use table_core::scene::WallPath;
    let mut s = game();
    corridor(&mut s, 2);
    draw(&mut s, (4, 4), (24, 19));
    for x in 5..24 {
        assert_eq!((0..32).filter(|&y| kind(&s, x, y) == Floor).count(), 2);
    }
    assert!(
        s.scene
            .wall_geometry()
            .values()
            .any(|d| matches!(d.path,WallPath::Line{from,to} if from.x!=to.x && from.y!=to.y))
    );
}

#[test]
fn a_turn_has_the_same_cells_in_reverse_and_does_not_narrow() {
    for w in 1..=5 {
        for b in [(24, 6), (23, 17)] {
            let build = |a, c| {
                let mut s = game();
                corridor(&mut s, w);
                draw(&mut s, a, b);
                draw(&mut s, c, c);
                s.scene
            };
            let forward = build((6, 6), (24, 25));
            let reverse = build((24, 25), (6, 6));
            for x in 0..40 {
                for y in 0..32 {
                    assert_eq!(
                        forward.cell(P(x, y)),
                        reverse.cell(P(x, y)),
                        "{b:?} {w} at {x} {y}"
                    );
                }
            }
            let left = (w - 1) / 2;
            for x in 0..w {
                for y in 0..w {
                    let p = P(
                        u32::try_from(b.0).unwrap() + u32::from(x) - u32::from(left),
                        u32::try_from(b.1).unwrap() + u32::from(y) - u32::from(left),
                    );
                    assert_eq!(forward.cell(p).unwrap().kind, Floor);
                }
            }
        }
    }
}

#[test]
fn joined_tower_roof_does_not_expose_ground_inside_the_passage() {
    use table_core::render::RoofTile;
    let mut s = game();
    s.set_wall_shape(WallShape::Circle);
    draw(&mut s, (4, 4), (8, 4));
    corridor(&mut s, 2);
    draw(&mut s, (5, 4), (11, 8));
    draw(&mut s, (17, 8), (17, 8));
    s.cancel_wall_gesture();
    s.set_wall_shape(WallShape::Rectangle);
    s.apply(None, Command::SetMode(Mode::WallRoom));
    draw(&mut s, (17, 6), (21, 11));
    let roof = s.scene.roof_cells();
    let seam = |visible: fn(CellPos) -> bool| {
        RoofTile::at(&s.scene, roof, P(8, 5), visible)
            .unwrap()
            .profile
    };
    let join = seam(|_| true);
    assert!(
        join.contains([0.98, 0.9]),
        "{join:?} {:?}",
        RoofTile::at(&s.scene, roof, P(9, 5), |_| true)
    );
    assert!(!join.contains([0.999, 0.05]));
    assert!(!seam(|q| q != P(9, 5)).contains([0.98, 0.9]));
    for p in [P(7, 7), P(9, 6)] {
        let tile = RoofTile::at(&s.scene, roof, p, |_| true).unwrap();
        for u in [0.02, 0.98] {
            for v in [0.02, 0.98] {
                assert!(tile.profile.contains([u, v]), "{p:?} {u} {v}");
            }
        }
    }
}
