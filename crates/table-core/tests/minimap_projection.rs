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

#[test]
fn hidden_deck_annotations_belong_to_the_private_minimap_on_both_floors() {
    use table_core::calibration::Calibration;
    use table_core::preview::floor_frame;
    use table_core::scene::{BalconyMark, GateSide};
    use table_core::viewport::{ScreenSize, Viewport};
    let mut scene = Scene::new("Gallery", GridSize::new(3, 3).unwrap(), ThemeId(0));
    let p = CellPos::new(1, 1);
    let upper = scene.add_floor_above("Deck").unwrap();
    scene
        .set_cell(
            p,
            Cell {
                kind: CellKind::Floor,
                ..Cell::default()
            },
        )
        .unwrap();
    let grid = scene.grid();
    for level in [0, upper] {
        scene.select_floor(level);
        scene.fog_mut().set_all(grid, false);
    }
    let baseline = scene.clone();
    scene.set_balcony_mark(p, BalconyMark::Deck, true);
    scene.set_balcony_mark(p, BalconyMark::Railing(GateSide::North), true);
    let calibration = Calibration::default();
    let viewport = Viewport::new(
        ScreenSize {
            width_px: 3 * calibration.cell_px(),
            height_px: 3 * calibration.cell_px(),
        },
        calibration,
    );
    for level in [upper, 0] {
        let before = baseline.at_floor(level);
        let marked = scene.at_floor(level);
        assert!(
            floor_frame(&before, viewport, |_, _| None, |_| None)
                == floor_frame(&marked, viewport, |_, _| None, |_| None),
            "player fog hides the balcony on floor {level}"
        );
        assert!(
            minimap_frame(&before, |_, _| None, |_| None)
                != minimap_frame(&marked, |_, _| None, |_| None),
            "GM sees the balcony on floor {level}"
        );
    }
}

#[test]
fn two_storeys_below_is_darker_than_one() {
    let mut scene = Scene::new("Depth", GridSize::new(1, 1).unwrap(), ThemeId(0));
    let tile = vec![[255; 4]; (MINI * MINI) as usize];
    scene.add_floor_above("Gallery").unwrap();
    scene.add_floor_above("Bridge").unwrap();
    let frame = minimap_frame(&scene, |_, _| Some(&tile), |_| None);
    assert_eq!(frame.pixels[0], 111);
}

#[test]
fn intentional_opening_looks_past_inferred_roofs_but_an_authored_roof_stops_it() {
    use table_core::render::TavernView;
    use table_core::scene::{BalconyMark, RoofEdit};
    let mut scene = Scene::new("Hall", GridSize::new(3, 3).unwrap(), ThemeId(0));
    let p = CellPos::new(1, 1);
    for y in 0..3 {
        for x in 0..3 {
            let cell = CellPos::new(x, y);
            scene
                .set_cell(
                    cell,
                    Cell {
                        kind: if cell == p {
                            CellKind::Floor
                        } else {
                            CellKind::Wall
                        },
                        ..Cell::default()
                    },
                )
                .unwrap();
        }
    }
    assert!(scene.roof_cells().contains(&p));
    let mid = scene.add_floor_above("Gallery").unwrap();
    scene
        .set_cell(
            p,
            Cell {
                kind: CellKind::Floor,
                ..Cell::default()
            },
        )
        .unwrap();
    scene.set_balcony_mark(p, BalconyMark::FloorOpening, true);
    let top = scene.add_floor_above("Balcony").unwrap();
    scene
        .set_cell(
            p,
            Cell {
                kind: CellKind::Floor,
                ..Cell::default()
            },
        )
        .unwrap();
    scene.set_balcony_mark(p, BalconyMark::FloorOpening, true);
    let view = TavernView::new(&scene, top);
    assert_eq!(view.source_floor(p), 0);
    assert!(!view.roof_at(p));
    assert!(!view.roof_footprint(0).contains(&p));
    scene.edit_roof(mid, p, RoofEdit::AddCell);
    let view = TavernView::new(&scene, top);
    assert_eq!(view.source_floor(p), mid);
    assert!(view.roof_at(p));
}
