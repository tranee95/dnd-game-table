use table_core::calibration::Calibration;
use table_core::grid::{CellPos, GridError, GridSize};
use table_core::scene::{Cell, CellKind, Scene, ThemeId};
use table_core::session::Session;
use table_core::spells::{Area, Armed, Point};
use table_core::viewport::{ScreenSize, Viewport};

fn ground() -> Result<Session, GridError> {
    let scene = Scene::new("Ground", GridSize::new(9, 9)?, ThemeId(0));
    Ok(Session::new(
        scene,
        Viewport::new(
            ScreenSize {
                width_px: 800,
                height_px: 600,
            },
            Calibration::default(),
        ),
    ))
}

fn surface(kind: CellKind, look: u8) -> Cell {
    Cell {
        kind,
        theme: ThemeId(0),
        look,
    }
}

#[test]
fn an_outdoor_cast_matches_a_single_floor_scene_for_each_template() {
    let mut gm = ground().unwrap();
    let pos = CellPos::new(4, 4);
    gm.scene.set_cell(pos, surface(CellKind::Void, 3)).unwrap();
    gm.scene
        .set_cell(CellPos::new(4, 5), surface(CellKind::Wall, 0))
        .unwrap();
    let single = gm.scene.clone();
    let upper = gm.scene.add_floor_above("Gallery").unwrap();
    gm.select_floor(0);
    for spell in 0..table_core::spells::SPELLS.len() {
        let armed = Armed::new(spell).unwrap();
        let area = Area {
            shape: armed.shape,
            reach: armed.reach,
            origin: Point::center(pos),
            angle: 0.5,
        };
        gm.armed_spell = Some(armed);
        assert!(gm.cast_spell(area, 1.0));
        assert_eq!(
            gm.spells[0].cells,
            table_core::spells::covered(&single, &area)
        );
        assert!(gm.spells_on_floor(upper).is_empty());
        gm.spells.clear();
    }
}
