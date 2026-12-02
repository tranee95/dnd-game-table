#![allow(clippy::unwrap_used)]

use table_core::grid::{CellPos, GridSize};
use table_core::light::{LightLevel, LightSource, compute_lightmap, line_of_sight};
use table_core::scene::{Cell, CellKind, Scene, ThemeId};

#[test]
fn torch_reaches_around_the_end_of_a_wall_but_respects_its_radius() {
    let mut scene = Scene::new("corner", GridSize::new(12, 6).unwrap(), ThemeId(0));
    for y in 1..6 {
        scene
            .set_cell(
                CellPos::new(3, y),
                Cell {
                    kind: CellKind::Wall,
                    ..Cell::default()
                },
            )
            .unwrap();
    }
    let source = CellPos::new(1, 2);
    let in_shadow = CellPos::new(5, 2);
    assert!(!line_of_sight(&scene, source, in_shadow));
    let map = compute_lightmap(&scene, LightLevel::Dark, &[LightSource::torch(source)]);
    assert_eq!(map.get(in_shadow), LightLevel::Dim);
    assert_eq!(map.get(CellPos::new(9, 2)), LightLevel::Dark);
    scene
        .set_cell(
            CellPos::new(3, 0),
            Cell {
                kind: CellKind::Wall,
                ..Cell::default()
            },
        )
        .unwrap();
    let sealed = compute_lightmap(&scene, LightLevel::Dark, &[LightSource::torch(source)]);
    assert_eq!(sealed.get(in_shadow), LightLevel::Dark);
}

#[test]
fn torch_spends_its_radius_reaching_the_gallery() {
    use table_core::scene::BalconyMark;
    use table_core::spells::light_with_casts;

    let mut scene = Scene::new("Hall", GridSize::new(10, 1).unwrap(), ThemeId(0));
    scene.ambient = LightLevel::Dark;
    scene.add_light(LightSource::torch(CellPos::new(0, 0))).unwrap();
    scene.add_floor_above("Gallery").unwrap();
    scene.ambient = LightLevel::Dark;
    let opening = CellPos::new(2, 0);
    assert_eq!(light_with_casts(&scene, &[]).get(opening), LightLevel::Dark);
    scene.set_balcony_mark(opening, BalconyMark::FloorOpening, true);
    let map = light_with_casts(&scene, &[]);
    assert_eq!(map.get(opening), LightLevel::Bright);
    assert_eq!(map.get(CellPos::new(6, 0)), LightLevel::Dim);
    assert_eq!(map.get(CellPos::new(7, 0)), LightLevel::Dark);
}
