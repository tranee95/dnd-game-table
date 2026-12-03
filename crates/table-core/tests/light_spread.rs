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
    scene
        .add_light(LightSource::torch(CellPos::new(0, 0)))
        .unwrap();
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

#[test]
fn hidden_gallery_lamp_lights_the_hall_via_the_railing() {
    use table_core::effects::EffectKind;
    use table_core::menu::Command;
    use table_core::render::{FloorProjection, RedrawState, TavernView};
    use table_core::scene::{BalconyMark, Ceiling, GateSide};
    use table_core::session::Session;
    use table_core::spells::light_with_casts;
    use table_core::viewport::{ScreenSize, Viewport};

    let grid = GridSize::new(5, 1).unwrap();
    let pos = |x| CellPos::new(x, 0);
    let floor = Cell {
        kind: CellKind::Floor,
        ..Cell::default()
    };
    let mut hall = Scene::new("Hall", grid, ThemeId(0));
    hall.configure_floor("Hall", 0, Ceiling::Feet(20));
    hall.ambient = LightLevel::Dark;
    for x in 0..5 {
        hall.set_cell(pos(x), floor).unwrap();
    }
    hall.fog_mut().set_all(grid, true);
    let mut gm = Session::new(
        hall,
        Viewport::new(
            ScreenSize {
                width_px: 800,
                height_px: 600,
            },
            table_core::calibration::Calibration::default(),
        ),
    );
    let gallery = gm.scene.add_floor_above("Gallery").unwrap();
    gm.scene.configure_floor("Gallery", 15, Ceiling::OpenSky);
    gm.scene.ambient = LightLevel::Bright;
    for x in 0..3 {
        gm.scene.set_cell(pos(x), floor).unwrap();
    }
    gm.scene.fog_mut().set_all(grid, false);
    gm.apply(None, Command::SetBalcony(pos(2), BalconyMark::Deck, true));
    gm.apply(None, Command::SetZoneAt(pos(2), Some(LightLevel::Bright)));
    let mut redraw = RedrawState::default();
    redraw.update(&gm);
    let light = |gm: &Session| light_with_casts(&gm.scene.at_floor(0), &[]);
    gm.scene.add_effect(EffectKind::Lamp, pos(2)).unwrap();
    assert_eq!(light(&gm).get(pos(2)), LightLevel::Dark);
    gm.apply(
        None,
        Command::SetBalcony(pos(2), BalconyMark::Railing(GateSide::East), true),
    );
    assert!(redraw.update(&gm).table_light);
    let lit = light(&gm);
    assert_eq!(lit.get(pos(3)), LightLevel::Dim);
    assert_eq!(lit.get(pos(2)), LightLevel::Dim);
    assert_eq!(lit.get(pos(0)), LightLevel::Dark);
    assert_eq!(gm.scene.shown_effects().count(), 0);
    assert_eq!(
        TavernView::new(&gm.scene, 0).cell(pos(2)),
        FloorProjection::Active
    );
    gm.select_floor(0);
    redraw.update(&gm);
    gm.scene.configure_floor("Hall", 0, Ceiling::Feet(5));
    assert_eq!(light(&gm).get(pos(3)), LightLevel::Dark);
    let changes = redraw.update(&gm);
    assert!(changes.light && changes.table_light);
    gm.scene.configure_floor("Hall", 0, Ceiling::OpenSky);
    assert_eq!(light(&gm), lit);
    let changes = redraw.update(&gm);
    assert!(changes.light && changes.table_light);
    gm.select_floor(gallery);
    assert!(gm.show_selected_floor());
    assert_eq!(gm.table_floor(), gallery);
    assert_eq!(light(&gm), lit);
    assert_eq!(
        TavernView::new(&gm.scene, gallery).cell(pos(3)),
        FloorProjection::Below
    );
    gm.scene
        .set_cell(
            pos(3),
            Cell {
                kind: CellKind::Wall,
                ..floor
            },
        )
        .unwrap();
    assert_eq!(light(&gm).get(pos(3)), LightLevel::Dark);
    gm.scene.set_cell(pos(3), Cell::default()).unwrap();
    gm.scene.remove_effect(gm.scene.effects()[0].id);
    assert_eq!(light(&gm).get(pos(3)), LightLevel::Dark);
}

#[test]
fn open_stairs_and_successive_openings_share_one_radius() {
    use table_core::files::scene_from_ron;
    use table_core::menu::Command;
    use table_core::scene::{BalconyMark, Ceiling};
    use table_core::session::Session;
    use table_core::spells::light_with_casts;
    use table_core::viewport::{ScreenSize, Viewport};

    let mut scene = scene_from_ron(include_str!("fixtures/scene_v9_stairs.ron")).unwrap();
    let pos = CellPos::new(0, 0);
    scene.ambient = LightLevel::Dark;
    scene.add_light(LightSource::torch(pos)).unwrap();
    let mut gm = Session::new(
        scene,
        Viewport::new(
            ScreenSize {
                width_px: 800,
                height_px: 600,
            },
            table_core::calibration::Calibration::default(),
        ),
    );
    gm.select_floor(1);
    gm.scene.ambient = LightLevel::Dark;
    gm.scene.add_floor_above("Roof").unwrap();
    gm.scene.ambient = LightLevel::Dark;
    gm.scene.configure_floor("Roof", 40, Ceiling::OpenSky);
    gm.scene
        .set_balcony_mark(pos, BalconyMark::FloorOpening, true);
    assert_eq!(light_with_casts(&gm.scene, &[]).get(pos), LightLevel::Dim);
    gm.scene.configure_floor("Roof", 41, Ceiling::OpenSky);
    assert_eq!(light_with_casts(&gm.scene, &[]).get(pos), LightLevel::Dark);
    gm.select_floor(1);
    gm.apply(None, Command::ToggleStair(pos));
    assert_eq!(light_with_casts(&gm.scene, &[]).get(pos), LightLevel::Dark);
}
