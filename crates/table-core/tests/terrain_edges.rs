use table_core::grid::CellPos;
use table_core::terrain_edges::{Sample, overlay};

const DIRT: Sample = Sample {
    rgb: [124, 91, 63],
    flowing: false,
};
const GRASS: Sample = Sample {
    rgb: [64, 98, 49],
    flowing: false,
};
const WATER: Sample = Sample {
    rgb: [33, 75, 96],
    flowing: true,
};

#[test]
fn unlike_dry_materials_mix_at_the_shared_edge_and_keep_their_centers() {
    let cell = CellPos::new(4, 4);
    let neighbor = |delta| (delta == [1, 0]).then_some(GRASS);
    assert_eq!(overlay(cell, [0.5, 0.5], false, neighbor), [0, 0, 0, 0]);
    let mixed = overlay(cell, [1.0, 0.5], false, neighbor);
    assert_eq!(mixed, [64, 98, 49, 128]);
}

#[test]
fn shores_extend_from_land_into_water_and_curve_through_diagonal_corners() {
    let cell = CellPos::new(4, 4);
    let west = |delta| (delta == [-1, 0]).then_some(DIRT);
    let northwest = |delta| (delta == [-1, -1]).then_some(DIRT);
    assert!(overlay(cell, [0.0, 0.5], true, west)[3] > 220);
    assert!(overlay(cell, [0.03, 0.03], true, northwest)[3] > 0);
    assert_eq!(overlay(cell, [0.5, 0.5], true, west)[3], 0);
    assert_eq!(overlay(cell, [1.0, 0.5], false, |_| Some(WATER))[3], 0);
}

#[test]
fn the_sand_tint_is_a_narrow_band_inside_the_shore() {
    let cell = CellPos::new(4, 4);
    let land = |delta| (delta == [-1, 0]).then_some(DIRT);
    let dry_edge = overlay(cell, [0.0, 0.5], true, land);
    assert_eq!(dry_edge[0], DIRT.rgb[0]);
    assert!((1_u8..25).any(|x| {
        let pixel = overlay(cell, [f32::from(x) / 100.0, 0.5], true, land);
        pixel[0] > DIRT.rgb[0] + 20 && pixel[3] > 80
    }));
    assert_eq!(overlay(cell, [0.5, 0.5], true, land), [0; 4]);
}
