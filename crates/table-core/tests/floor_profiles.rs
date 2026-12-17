//! Fractional eaves and neighbouring storey outlines share the authored path.
#![allow(clippy::unwrap_used)]
use table_core::{
    calibration::Calibration,
    construction::{WallControl, WallEvent, WallShape},
    grid::{CellPos, GridSize},
    menu::Command,
    render::{FloorProfile, RoofTile, TavernView},
    scene::{Cell, CellKind, RoofEdit, Scene, ThemeId},
    session::Session,
    tools::Mode,
    viewport::{ScreenSize, Viewport},
};

const P: fn(u32, u32) -> CellPos = CellPos::new;

fn game() -> Session {
    Session::new(
        Scene::new("Towers", GridSize::new(20, 20).unwrap(), ThemeId(0)),
        Viewport::new(
            ScreenSize {
                width_px: 1280,
                height_px: 720,
            },
            Calibration::default(),
        ),
    )
}
fn drag(s: &mut Session, mode: Mode, a: (i64, i64), b: (i64, i64)) {
    s.apply(None, Command::SetMode(mode));
    s.wall_event(WallEvent::Press(a), None);
    s.wall_event(WallEvent::Release(b), None).unwrap();
    s.cancel_wall_gesture();
}
fn tower() -> Scene {
    let mut s = game();
    s.set_wall_shape(WallShape::Circle);
    drag(&mut s, Mode::WallRoom, (9, 9), (14, 9));
    s.scene
}

#[test]
fn tower_roof_is_a_disk_and_both_storey_outlines_are_rings() {
    let mut scene = tower();
    let upper = scene.add_floor_above("Upper").unwrap();
    let view = TavernView::new(&scene, upper);
    let lower = view.lower().unwrap();
    let footprint = view.roof_footprint(0);
    for y in 3..=15 {
        for x in 3..=15 {
            let p = P(x, y);
            let wall = FloorProfile::wall(lower, p);
            let roof = RoofTile::at(lower, &footprint, p, |_| true);
            for a in [0.04, 0.5, 0.96] {
                for b in [0.04, 0.5, 0.96] {
                    let uv = [a, b];
                    let r = (f32::from(u16::try_from(x).unwrap()) + a - 9.5)
                        .hypot(f32::from(u16::try_from(y).unwrap()) + b - 9.5);
                    assert_eq!(
                        wall.contains(uv),
                        (4.5..=5.5).contains(&r),
                        "wall {p:?} {uv:?}"
                    );
                    assert_eq!(
                        roof.is_some_and(|t| t.profile.contains(uv)),
                        r <= 5.5,
                        "roof {p:?} {uv:?}"
                    );
                }
            }
        }
    }
    assert!(!view.roof_at(P(13, 13)));
    assert!(view.roof_at(P(13, 12)));
    let mut upper_view = lower.clone();
    upper_view.insert_floor("Basement", false).unwrap();
    assert_eq!(
        FloorProfile::wall(lower, P(13, 12)),
        FloorProfile::wall(
            &upper_view.at_floor(upper_view.adjacent_floor(true).unwrap()),
            P(13, 12)
        )
    );
}

#[test]
fn manual_cuts_and_fog_cannot_be_bridged_by_a_neighbouring_arc() {
    let mut scene = tower();
    let p = P(13, 12);
    let outer = P(13, 13);
    assert!(RoofTile::at(&scene, scene.roof_cells(), outer, |q| q == outer).is_none());
    assert!(RoofTile::at(&scene, scene.roof_cells(), p, |q| q != p).is_none());
    scene.edit_roof(0, p, RoofEdit::RemoveCell);
    assert!(RoofTile::at(&scene, scene.roof_cells(), p, |_| true).is_none());
    scene.edit_roof(0, p, RoofEdit::AddCell);
    assert!(
        RoofTile::at(&scene, scene.roof_cells(), p, |_| true)
            .unwrap()
            .profile
            .contains([0.99, 0.99])
    );
}

#[test]
fn rounded_and_sharp_rectangle_use_the_selected_corner_style() {
    for rounded in [false, true] {
        let mut s = game();
        if !rounded {
            s.wall_control(WallControl::Round);
        }
        drag(&mut s, Mode::WallRoom, (2, 2), (10, 10));
        let scene = &s.scene;
        let p = P(2, 2);
        let roof = RoofTile::at(scene, scene.roof_cells(), p, |_| true).unwrap();
        for shape in [roof.profile, FloorProfile::wall(scene, p)] {
            assert_eq!(shape.contains([0.02, 0.02]), !rounded);
            assert!(shape.contains([0.5, 0.5]));
        }
    }
}

#[test]
fn diagonal_roof_fills_the_room_side_and_clips_the_exterior() {
    let mut s = game();
    for y in 3..12 {
        for x in 3..y {
            s.scene
                .set_cell(
                    P(x, y),
                    Cell {
                        kind: CellKind::Floor,
                        ..Cell::default()
                    },
                )
                .unwrap();
        }
    }
    for (a, b) in [((2, 2), (12, 12)), ((12, 12), (2, 12)), ((2, 12), (2, 2))] {
        drag(&mut s, Mode::WallLine, a, b);
    }
    let scene = &s.scene;
    let roof = scene.roof_cells();
    assert!(roof.contains(&P(5, 9)));
    for corner in [P(2, 2), P(2, 3), P(3, 3), P(11, 11), P(11, 12), P(12, 12)] {
        assert!(roof.contains(&corner), "uncovered tip {corner:?}");
    }
    for (p, uv, covered) in [
        (P(2, 2), [0.92, 0.08], false),
        (P(2, 2), [0.05, 0.95], true),
        (P(12, 12), [0.92, 0.08], false),
        (P(12, 12), [0.05, 0.95], true),
        (P(6, 6), [0.96, 0.04], false),
        (P(6, 6), [0.04, 0.96], true),
        (P(6, 5), [0.04, 0.96], true),
    ] {
        assert_eq!(FloorProfile::wall(scene, p).contains(uv), covered);
        assert_eq!(
            RoofTile::at(scene, roof, p, |_| true).is_some_and(|t| t.profile.contains(uv)),
            covered
        );
    }
    assert!(
        RoofTile::at(scene, roof, P(6, 7), |_| true)
            .unwrap()
            .profile
            .contains([0.04, 0.96])
    );
}

#[test]
fn neighbouring_roof_does_not_flatten_the_tower_eave() {
    let mut s = game();
    s.set_wall_shape(WallShape::Circle);
    drag(&mut s, Mode::WallRoom, (5, 5), (9, 5));
    s.set_wall_shape(WallShape::Rectangle);
    drag(&mut s, Mode::WallRoom, (1, 10), (9, 12));
    let p = P(6, 9);
    let t = RoofTile::at(&s.scene, s.scene.roof_cells(), p, |_| true).unwrap();
    assert!(!t.profile.contains([0.98, 0.98]));
    assert!(t.profile.contains([0.5, 0.5]));
}

#[test]
fn overlay_follows_both_radii_across_the_viewport_and_retains_upper_dashes() {
    use table_core::render::floor_outline;
    let mut scene = tower();
    scene.add_floor_above("Upper").unwrap();
    let pixels = floor_outline(&scene, false, [3.0, 3.0, 16.0, 16.0], [260, 260]);
    let mut solid = 0;
    let mut translucent = 0;
    for (i, rgba) in pixels.as_chunks::<4>().0.iter().enumerate() {
        if rgba[3] == 0 {
            continue;
        }
        let x = f32::from(u16::try_from(i % 260).unwrap()) + 0.5 - 130.;
        let y = f32::from(u16::try_from(i / 260).unwrap()) + 0.5 - 130.;
        let r = x.hypot(y);
        assert!(
            ((r - 100.).abs() - 10.).abs() < 1.6,
            "unexpected edge at {x} {y}"
        );
        assert_eq!(&rgba[..3], &[158, 212, 255]);
        solid += 1;
        translucent += usize::from(rgba[3] < 200);
    }
    assert!(solid > 1000 && translucent > 100);
    let clipped = floor_outline(&scene, false, [9.0, 9.0, 16.0, 16.0], [140, 140]);
    for (y, line) in clipped.as_chunks::<{ 140 * 4 }>().0.iter().enumerate() {
        let start = ((y + 120) * 260 + 120) * 4;
        assert_eq!(line, &pixels[start..start + 140 * 4]);
    }
    scene.select_floor(0);
    scene.insert_floor("Basement", false).unwrap();
    let dashed = floor_outline(&scene, true, [3.0, 3.0, 16.0, 16.0], [260, 260]);
    let amber = dashed
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|c| c[3] != 0 && c[..3] == [255, 177, 80])
        .count();
    assert!(amber > solid / 3 && amber < solid * 2 / 3);
}

#[test]
fn tower_slopes_converge_once_even_with_a_touching_roof() {
    let mut s = game();
    s.set_wall_shape(WallShape::Circle);
    drag(&mut s, Mode::WallRoom, (5, 5), (9, 5));
    s.set_wall_shape(WallShape::Rectangle);
    drag(&mut s, Mode::WallRoom, (1, 10), (9, 12));
    let roof = s.scene.roof_cells();
    for (p, expected) in [
        (P(5, 5), [0; 4]),
        (P(5, 8), [2, 2, 0, 2]),
        (P(7, 3), [0, 0, 2, 2]),
    ] {
        assert_eq!(
            RoofTile::at(&s.scene, roof, p, |_| true).unwrap().slopes,
            expected
        );
    }
}

#[test]
fn closed_line_and_freehand_outlines_get_a_roof_without_painting_the_ground() {
    use WallEvent::{Move, Press, Release};
    for mode in [Mode::WallLine, Mode::WallFreehand] {
        let mut s = game();
        let a = (2, 3);
        let b = (15, 6);
        let c = (9, 15);
        let inside = P(9, 8);
        if mode == Mode::WallFreehand {
            s.apply(None, Command::SetMode(mode));
            s.wall_event(Press(a), None);
            s.wall_event(Move(b), None);
            s.wall_event(Move(c), None);
            s.wall_event(Release(a), None).unwrap();
        } else {
            drag(&mut s, mode, a, b);
            drag(&mut s, mode, b, c);
            assert!(s.scene.roof_cells().is_empty());
            drag(&mut s, mode, c, a);
        }
        assert_eq!(s.scene.cell(inside).unwrap().kind, CellKind::Void);
        assert!(s.scene.roof_cells().contains(&inside), "{mode:?}");
        assert!(!s.scene.roof_cells().contains(&P(3, 13)));
        let top = s.scene.add_floor_above("Upper").unwrap();
        assert!(TavernView::new(&s.scene, top).roof_at(inside));
        s.scene.edit_roof(0, inside, RoofEdit::RemoveCell);
        let view = TavernView::new(&s.scene, top);
        assert!(!view.roof_at(inside));
        assert!(view.roof_at(P(9, 9)));
    }
}

#[test]
fn unpaved_point_room_covers_the_same_area_including_inward_and_acute_corners() {
    use WallEvent::{Press, Release};
    for outline in [
        &[(2, 2), (14, 2), (14, 11), (8, 11), (8, 6), (2, 6), (2, 2)][..],
        &[(12, 1), (16, 16), (4, 16), (12, 1)][..],
    ] {
        let draw = |floor: bool| {
            let mut s = game();
            s.apply(None, Command::SetMode(Mode::WallRoom));
            s.set_wall_shape(WallShape::Points);
            if !floor {
                s.wall_control(WallControl::Floor);
            }
            for &p in outline {
                s.wall_event(Press(p), None);
                s.wall_event(Release(p), None);
            }
            s.scene
        };
        let paved = draw(true);
        let mut bare = draw(false);
        assert!(!paved.roof_cells().is_empty());
        assert_eq!(bare.roof_cells(), paved.roof_cells());
        for &p in bare.wall_geometry().keys() {
            assert!(bare.roof_cells().contains(&p), "missing eave at {p:?}");
        }
        if outline.len() == 7 {
            assert!(!bare.roof_cells().contains(&P(5, 9)));
            bare.set_cell(P(6, 2), Cell::default()).unwrap();
            assert!(bare.roof_cells().is_empty());
        }
    }
}

#[test]
fn a_void_atrium_inside_a_paved_room_with_detailed_walls_stays_open() {
    let mut s = game();
    drag(&mut s, Mode::WallRoom, (1, 1), (15, 15));
    for x in 6..11 {
        for y in 6..11 {
            s.scene.set_cell(P(x, y), Cell::default()).unwrap();
        }
    }
    assert!(s.scene.roof_cells().contains(&P(5, 8)));
    assert!(!s.scene.roof_cells().contains(&P(8, 8)));
}
