//! Roof inference over courtyards, openings and exterior paving.
#![allow(clippy::unwrap_used)]
use table_core::grid::{CellPos, GridSize};
use table_core::scene::{BalconyMark, Cell, CellKind, Scene, ThemeId};

#[test]
fn an_open_atrium_preserves_the_roof_around_it() {
    let mut scene = Scene::new("Atrium", GridSize::new(9, 9).unwrap(), ThemeId(0));
    for y in 1..8 {
        for x in 1..8 {
            let pos = CellPos::new(x, y);
            let kind = if x == 1 || x == 7 || y == 1 || y == 7 {
                CellKind::Wall
            } else if (3..6).contains(&x) && (3..6).contains(&y) {
                CellKind::Void
            } else {
                CellKind::Floor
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
    let opening = CellPos::new(4, 2);
    scene.set_balcony_mark(opening, BalconyMark::FloorOpening, true);
    let roofs = scene.roof_cells();
    assert!(roofs.contains(&CellPos::new(1, 1)), "corner eave");
    assert!(roofs.contains(&CellPos::new(1, 4)), "wall eave");
    assert!(!roofs.contains(&CellPos::new(0, 4)), "outside ground");
    assert!(roofs.contains(&CellPos::new(2, 4)));
    assert!(roofs.contains(&CellPos::new(6, 4)));
    assert!(!roofs.contains(&CellPos::new(4, 4)));
    assert!(!roofs.contains(&opening));
    scene
        .set_cell(
            CellPos::new(1, 4),
            Cell {
                kind: CellKind::Breach,
                ..Cell::default()
            },
        )
        .unwrap();
    assert!(scene.roof_cells().is_empty());
}
