//! The private navigation map follows the GM's floor across open parts of the scene.
#![allow(clippy::unwrap_used)]
use table_core::grid::{CellPos, GridSize};
use table_core::preview::{MINI, minimap_frame};
use table_core::render::{LOWER_FACTOR, roof_color};
use table_core::scene::{Cell, CellKind, Scene, ThemeId};

#[test]
fn gm_minimap_keeps_roofs_bright_and_dims_only_the_exposed_lower_market() {
    let mut scene = Scene::new("Market", GridSize::new(9, 4).unwrap(), ThemeId(0));
    for start in [0, 6] {
        for y in 0..3 {
            for x in 0..3 {
                let pos = CellPos::new(start + x, y);
                let kind = if x == 1 && y == 1 {
                    CellKind::Floor
                } else {
                    CellKind::Wall
                };
                scene
                    .set_cell(
                        pos,
                        Cell {
                            kind,
                            ..Cell::default()
                        },
                    )
                    .unwrap();
            }
        }
    }
    let market = CellPos::new(4, 1);
    let bridge = CellPos::new(4, 2);
    let upper = scene.add_floor_above("Bridge").unwrap();
    scene
        .set_cell(
            bridge,
            Cell {
                kind: CellKind::Floor,
                ..Cell::default()
            },
        )
        .unwrap();
    let paved = vec![[212, 184, 140, 255]; (MINI * MINI) as usize];
    let planks = vec![[132, 70, 32, 255]; (MINI * MINI) as usize];
    let picture = minimap_frame(
        &scene,
        |_, c| {
            Some(if c.kind == CellKind::Void {
                &paved
            } else {
                &planks
            })
        },
        |_| None,
    );
    let pixel = |p: CellPos| {
        let x = (2 * p.x + 1) * picture.width / (2 * scene.grid().cols());
        let y = (2 * p.y + 1) * picture.height / (2 * scene.grid().rows());
        let i = ((y * picture.width + x) * 4) as usize;
        &picture.pixels[i..i + 4]
    };
    for p in [CellPos::new(1, 1), CellPos::new(7, 1)] {
        assert_eq!(
            pixel(p),
            roof_color(p),
            "both roofs at full brightness in a private view"
        );
    }
    let dim = |c: u8| u8::try_from(u16::from(c) * u16::from(LOWER_FACTOR) / 255).unwrap();
    assert_eq!(pixel(market), [dim(212), dim(184), dim(140), 255]);
    assert_eq!(pixel(bridge), [132, 70, 32, 255]);
    assert_eq!(scene.active_floor(), upper);
}
