#![allow(clippy::unwrap_used)]

use table_core::edit::brush_cells;
use table_core::grid::{CellPos, GridSize};
use table_core::pack::pack_from_ron;
use table_core::placement::{VegetationDensity, fits, ghost, undergrowth_at_density};
use table_core::scene::{Rotation, Scene, ThemeId};

#[test]
fn vegetation_can_overlap_even_at_the_same_anchor() {
    let pack = pack_from_ron(include_str!("../../../assets/packs/dndavid/pack.ron")).unwrap();
    let mut scene = Scene::new("forest", GridSize::new(16, 16).unwrap(), ThemeId(0));
    let tree = pack.prop("tree_green").unwrap();
    let bush = pack.prop("bush").unwrap();
    scene
        .add_object(tree.place(CellPos::new(2, 2), Rotation::R0))
        .unwrap();
    let place = |cell| {
        fits(
            &scene,
            &pack.props,
            &ghost(&bush.place(cell, Rotation::R0)),
            bush.placement,
        )
    };
    assert!(place(CellPos::new(3, 3)));
    assert!(place(CellPos::new(2, 2)));
}

#[test]
fn the_density_setting_changes_how_many_plants_the_brush_places() {
    let pack = pack_from_ron(include_str!("../../../assets/packs/dndavid/pack.ron")).unwrap();
    let grid = GridSize::new(24, 24).unwrap();
    let scene = Scene::new("forest", grid, ThemeId(0));
    let cells = brush_cells(grid, CellPos::new(12, 12), 7);
    let counts = VegetationDensity::ALL
        .map(|density| undergrowth_at_density(&scene, &pack, &cells, density).len());
    assert!(
        counts.windows(2).all(|pair| pair[0] < pair[1]),
        "{counts:?}"
    );
}
