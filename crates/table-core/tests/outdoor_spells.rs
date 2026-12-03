use table_core::calibration::Calibration;
use table_core::grid::{CellPos, GridError, GridSize};
use table_core::scene::{BalconyMark, Cell, CellKind, Scene, ThemeId};
use table_core::session::Session;
use table_core::spells::{Area, Armed, Point, Reach, Shape};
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
fn repainting_a_gallery_opening_seals_the_throw_onto_outdoor_ground() {
    let mut session = ground().unwrap();
    let pos = CellPos::new(4, 4);
    let caster = session.scene.landing(pos);
    let upper = session.scene.add_floor_above("Gallery").unwrap();
    session
        .scene
        .set_cell(pos, surface(CellKind::Floor, 0))
        .unwrap();
    session
        .scene
        .set_balcony_mark(pos, BalconyMark::FloorOpening, true);
    session
        .scene
        .set_cell(pos, surface(CellKind::Void, 3))
        .unwrap();
    session.spell_caster = Some(caster);
    let area = Area {
        shape: Shape::Sphere { radius_ft: 20 },
        origin: Point::center(pos),
        angle: 0.0,
        reach: Reach::Spread,
    };
    assert_eq!(
        session.spell_preview(upper, area).unwrap().unwrap_err(),
        session.scene.landing(pos)
    );
}

#[test]
fn outdoor_fireball_preview_and_placed_slices_match_across_a_gallery() {
    let mut session = ground().unwrap();
    let grass = CellPos::new(4, 4);
    let road = CellPos::new(3, 4);
    let water = CellPos::new(2, 4);
    for (pos, look) in [(grass, 1), (road, 3), (water, 2)] {
        session
            .scene
            .set_cell(pos, surface(CellKind::Void, look))
            .unwrap();
    }
    let caster = session.scene.landing(road);
    let upper = session.scene.add_floor_above("Gallery").unwrap();
    let deck = CellPos::new(5, 4);
    for pos in [grass, deck] {
        session
            .scene
            .set_cell(pos, surface(CellKind::Floor, 0))
            .unwrap();
    }
    session
        .scene
        .set_balcony_mark(grass, BalconyMark::FloorOpening, true);
    session
        .scene
        .set_balcony_mark(deck, BalconyMark::Deck, true);
    session.spell_caster = Some(caster);
    session.armed_spell = Armed::new(0);
    let area = Area {
        shape: Shape::Sphere { radius_ft: 20 },
        origin: Point::center(grass),
        angle: 0.0,
        reach: Reach::Spread,
    };
    let preview = session.spell_preview(0, area).unwrap().unwrap();
    assert!([grass, road, water].iter().all(|p| preview[0].contains(p)));
    assert!(preview[upper].contains(&deck));
    assert!(!preview[upper].contains(&grass));
    session.spell_target = Some((0, area));
    assert!(session.apply_spell_target(0.0));
    for (i, slice) in preview.iter().enumerate() {
        assert_eq!(&session.spells_on_floor(i)[0].cells, slice);
    }
}

#[test]
fn choosing_a_caster_on_the_road_respects_a_wall_of_force() {
    use table_core::spells::{Lasting, PlacedSpell, SPELLS};

    let mut session = ground().unwrap();
    let road = CellPos::new(3, 3);
    session
        .scene
        .set_cell(road, surface(CellKind::Void, 3))
        .unwrap();
    session.spells.push(PlacedSpell {
        spell: SPELLS
            .iter()
            .position(|s| s.lasting == Lasting::Force)
            .unwrap(),
        cast_id: None,
        cells: vec![road],
        from: Point::center(road),
        angle: 0.0,
        cast_at: 0.0,
    });
    session.choose_spell_caster(road);
    assert_eq!(session.spell_caster, None);
    session.spells.clear();
    session.choose_spell_caster(road);
    assert_eq!(session.spell_caster, Some(session.scene.landing(road)));
}
