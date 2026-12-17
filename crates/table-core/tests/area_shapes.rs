//! Shared footprints in the editor.
#![allow(clippy::unwrap_used)]
use table_core::{
    calibration::Calibration,
    construction::{WallControl as Control, WallEvent::*, WallShape as Shape},
    edit::room_cells,
    files::*,
    grid::{CellPos, GridSize},
    menu::Command,
    scene::{Cell, CellKind, Scene, ThemeId},
    session::Session,
    tools::Mode,
    viewport::{ScreenSize, Viewport},
};
const P: fn(u32, u32) -> CellPos = CellPos::new;
fn game(mode: Mode, shape: Shape) -> Session {
    let mut s = Session::new(
        Scene::new("Areas", GridSize::new(36, 32).unwrap(), ThemeId(0)),
        Viewport::new(
            ScreenSize {
                width_px: 1280,
                height_px: 720,
            },
            Calibration::default(),
        ),
    );
    s.apply(None, Command::SetMode(mode));
    s.set_wall_shape(shape);
    s
}
fn click(s: &mut Session, p: (i64, i64)) {
    s.wall_event(Press(p), None);
    s.wall_event(Release(p), None);
}
fn drag(s: &mut Session, a: (i64, i64), b: (i64, i64)) {
    s.wall_event(Press(a), None);
    s.wall_event(Move(b), None);
    let preview = s.construction_preview().unwrap().texture_scene().unwrap();
    assert_ne!(preview, s.scene);
    s.wall_event(Release(b), None).unwrap();
    assert_eq!(preview, s.scene);
    assert_eq!(
        scene_from_ron(&scene_to_ron(&s.scene).unwrap()).unwrap(),
        s.scene
    );
}
fn cells(scene: &Scene) -> Vec<Cell> {
    (0..scene.grid().rows())
        .flat_map(|y| (0..scene.grid().cols()).map(move |x| scene.cell(P(x, y)).unwrap()))
        .collect()
}
fn enclosed(s: &Session) {
    let count = cells(&s.scene)
        .iter()
        .filter(|c| c.kind == CellKind::Floor)
        .count();
    assert!(count > 0);
    let p = s
        .scene
        .roof_cells()
        .iter()
        .find(|&&p| s.scene.cell(p).unwrap().kind == CellKind::Floor)
        .unwrap();
    assert_eq!(room_cells(&s.scene, *p, false).len(), count);
}
#[test]
fn closed_shapes_commit_preview_once_and_preserve_floor_when_disabled() {
    for (shape, a, b) in [
        (Shape::Ellipse, (2, 3), (28, 14)),
        (Shape::Polygon, (15, 15), (24, 18)),
        (Shape::Cave, (3, 2), (29, 25)),
    ] {
        let mut s = game(Mode::WallRoom, shape);
        let empty = s.scene.clone();
        drag(&mut s, a, b);
        enclosed(&s);
        let outline = s.scene.wall_geometry().clone();
        s.apply(None, Command::Undo);
        assert_eq!(s.scene, empty);
        s.wall_control(Control::Floor);
        drag(&mut s, a, b);
        assert_eq!(&outline, s.scene.wall_geometry());
        assert!(!cells(&s.scene).iter().any(|c| c.kind == CellKind::Floor));
    }
}
#[test]
fn cave_is_stable_reversible_and_roughness_changes_the_footprint() {
    let mut s = game(Mode::WallRoom, Shape::Cave);
    let mut previous = None;
    for n in [0, 3, 6] {
        s.wall_control(Control::Roughness(n));
        s.wall_event(Press((3, 3)), None);
        s.wall_event(Move((30, 25)), None);
        let plan = s.construction_preview().unwrap().changes.clone();
        s.wall_event(Move((23, 17)), None);
        s.wall_event(Move((30, 25)), None);
        assert_eq!(plan, s.construction_preview().unwrap().changes);
        s.cancel_wall_gesture();
        drag(&mut s, (30, 25), (3, 3));
        enclosed(&s);
        let current = cells(&s.scene);
        assert_ne!(previous.replace(current.clone()), Some(current));
        s.apply(None, Command::Undo);
    }
}
#[test]
fn polygon_rotation_and_corner_finish_are_independent() {
    let mut s = game(Mode::WallRoom, Shape::Polygon);
    for n in 3..=12 {
        s.wall_control(Control::Sides(n));
        drag(&mut s, (16, 16), (27, 17));
        enclosed(&s);
        let first = s.scene.clone();
        s.apply(None, Command::Undo);
        s.wall_control(Control::Round);
        drag(&mut s, (16, 16), (27, 17));
        assert_eq!(cells(&first), cells(&s.scene));
        assert_eq!(first.roof_cells(), s.scene.roof_cells());
        assert_ne!(first.wall_geometry(), s.scene.wall_geometry());
        s.apply(None, Command::Undo);
        if n == 3 {
            drag(&mut s, (16, 16), (16, 27));
            assert_ne!(cells(&first), cells(&s.scene));
            s.apply(None, Command::Undo);
        }
    }
}
#[test]
fn concave_points_close_on_first_vertex_only_and_handle_backtracking() {
    let mut s = game(Mode::WallRoom, Shape::Points);
    let before = s.scene.clone();
    for p in [(2, 2), (20, 2), (20, 10), (12, 10), (12, 22), (4, 21)] {
        click(&mut s, p);
    }
    assert!(s.pop_wall_point());
    click(&mut s, (2, 22));
    assert_eq!(s.scene, before);
    s.wall_event(Move((2, 2)), None);
    let draft = s.construction_preview().unwrap().texture_scene().unwrap();
    click(&mut s, (2, 2));
    assert_eq!(s.scene, draft);
    enclosed(&s);
    assert_eq!(s.scene.cell(P(17, 15)).unwrap().kind, CellKind::Void);
    s.apply(None, Command::Undo);
    assert_eq!(s.scene, before);
    for p in [(2, 2), (20, 20), (2, 20), (20, 2), (2, 2)] {
        click(&mut s, p);
    }
    assert_eq!(s.scene, before);
    assert!(s.wall_active() && !s.wall_label().is_empty() && s.construction_preview().is_none());
    s.cancel_wall_gesture();
    assert!(!s.wall_active());
}
#[test]
fn terrain_uses_same_area_skips_partitions_and_keeps_corner_style() {
    for shape in [
        Shape::Rectangle,
        Shape::Circle,
        Shape::Ellipse,
        Shape::Polygon,
        Shape::Cave,
    ] {
        let mut s = game(Mode::TerrainRect, shape);
        let p = P(12, 12);
        s.scene
            .set_cell(
                p,
                Cell {
                    kind: CellKind::Wall,
                    ..Cell::default()
                },
            )
            .unwrap();
        let before = s.scene.clone();
        let (a, b) = if matches!(shape, Shape::Circle | Shape::Polygon) {
            ((12, 12), (21, 12))
        } else {
            ((3, 3), (21, 21))
        };
        drag(&mut s, a, b);
        assert_eq!(s.scene.cell(p), before.cell(p));
        assert_eq!(s.scene.cell(P(13, 12)).unwrap().kind, CellKind::Floor);
        assert!(s.scene.wall_geometry().is_empty());
        if shape == Shape::Rectangle {
            assert!(s.scene.rounded_ground(P(3, 3)));
        }
        s.apply(None, Command::Undo);
        assert_eq!(s.scene, before);
    }
}
#[test]
fn previous_formats_migrate_without_inventing_ground_rounding() {
    let scene = scene_from_ron(include_str!("fixtures/scene_v16_shapes.ron")).unwrap();
    assert!(!scene.rounded_ground(P(1, 1)));
    assert_eq!(
        scene_from_ron(&scene_to_ron(&scene).unwrap()).unwrap(),
        scene
    );
    let campaign = campaign_from_ron(include_str!("fixtures/campaign_v21_shapes.ron")).unwrap();
    assert_eq!(campaign.trash().len(), 1);
    assert_eq!(
        campaign_from_ron(&campaign_to_ron(&campaign).unwrap()).unwrap(),
        campaign
    );
}
#[test]
fn shape_controls_show_only_relevant_options() {
    for mode in [Mode::WallRoom, Mode::TerrainRect] {
        for shape in [Shape::Ellipse, Shape::Polygon, Shape::Points, Shape::Cave] {
            let s = game(mode, shape);
            let row = s.wall_controls(1100., 0.);
            assert!(
                row.iter()
                    .any(|b| b.action == Control::Shape(shape) && b.selected)
            );
            assert_eq!(
                row.iter().any(|b| b.action == Control::Round),
                matches!(shape, Shape::Polygon | Shape::Points)
            );
            assert!(row.last().unwrap().rect.x + row.last().unwrap().rect.w <= 1100.);
        }
    }
}
