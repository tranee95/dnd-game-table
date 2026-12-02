use table_core::grid::{CellPos, GridSize};
use table_core::scene::{Cell, CellKind, Scene, ThemeId};
use table_core::walls::{WALL_LINE, wall_outline_region};

#[test]
fn visible_section_of_long_wall_has_no_false_end_caps() {
    let mut scene = Scene::new("wall", GridSize::new(8, 3).unwrap(), ThemeId(0));
    for x in 1..7 {
        scene
            .set_cell(
                CellPos::new(x, 1),
                Cell {
                    kind: CellKind::Wall,
                    theme: ThemeId(0),
                    look: 0,
                },
            )
            .unwrap();
    }
    let strips = wall_outline_region(&scene, WALL_LINE, 3..5, 0..3);
    assert_eq!(strips.len(), 2);
    assert!(strips.iter().all(|s| (s.left - 3.0).abs() < f32::EPSILON
        && (s.width - 2.0).abs() < f32::EPSILON
        && (s.height - WALL_LINE).abs() < f32::EPSILON));
}
