use table_core::calibration::Calibration;
use table_core::demo::demo_tavern;
use table_core::grid::CellPos;
use table_core::light::LightLevel;
use table_core::menu::Command;
use table_core::render::{RedrawChanges, RedrawState};
use table_core::scene::ThemeId;
use table_core::session::Session;
use table_core::tools::ToolKind;
use table_core::viewport::{ScreenSize, Viewport};

fn tavern() -> Session {
    let screen = ScreenSize {
        width_px: 640,
        height_px: 480,
    };
    Session::new(demo_tavern(), Viewport::new(screen, Calibration::default()))
}

#[test]
fn changing_tool_does_not_rebuild_the_map() {
    let mut session = tavern();
    let mut redraw = RedrawState::default();
    let initial = redraw.update(&session);
    assert!(initial.light && initial.pixels && initial.tiles && initial.gm_props && initial.grid);

    session.set_mode(Command::SetToolKind(ToolKind::Walls));
    assert_eq!(redraw.update(&session), RedrawChanges::default());
}

#[test]
fn panning_updates_table_geometry_without_repainting_pixels_or_gm_props() {
    let mut session = tavern();
    let mut redraw = RedrawState::default();
    redraw.update(&session);
    session.viewport.pan_by(1, 0, session.scene.grid());
    assert_eq!(session.viewport.pan(), CellPos::new(1, 0));

    assert_eq!(
        redraw.update(&session),
        RedrawChanges {
            viewport: true,
            tiles: true,
            grid: true,
            ..RedrawChanges::default()
        }
    );
}

#[test]
fn fog_and_texture_edits_invalidate_different_layers() {
    let mut session = tavern();
    let mut redraw = RedrawState::default();
    redraw.update(&session);
    let grid = session.scene.grid();
    let cell = CellPos::new(1, 1);
    let revealed = session.scene.fog().is_revealed(grid, cell);
    session.scene.fog_mut().set_revealed(grid, cell, !revealed);

    assert_eq!(
        redraw.update(&session),
        RedrawChanges {
            pixels: true,
            fog: true,
            gm_map: true,
            ..RedrawChanges::default()
        }
    );

    session.scene.paint_theme(ThemeId(42));
    assert_eq!(
        redraw.update(&session),
        RedrawChanges {
            tiles: true,
            gm_map: true,
            ..RedrawChanges::default()
        }
    );
}

#[test]
fn notes_and_light_do_not_rebuild_unrelated_geometry() {
    let mut session = tavern();
    let mut redraw = RedrawState::default();
    redraw.update(&session);
    session.scene.add_note(CellPos::new(1, 1), "Note").unwrap();
    assert_eq!(
        redraw.update(&session),
        RedrawChanges {
            gm_props: true,
            ..RedrawChanges::default()
        }
    );

    session
        .scene
        .set_light_zone(CellPos::new(1, 1), Some(LightLevel::Dim));
    assert_eq!(
        redraw.update(&session),
        RedrawChanges {
            light: true,
            pixels: true,
            gm_map: true,
            ..RedrawChanges::default()
        }
    );
}

#[test]
fn reopening_the_single_floor_hall_drops_gallery_light_from_both_views() {
    use table_core::light::LightSource;
    use table_core::scene::BalconyMark;
    let mut gm = tavern();
    let original = gm.scene.clone();
    let pos = CellPos::new(2, 2);
    gm.scene.add_floor_above("Gallery").unwrap();
    gm.scene.add_light(LightSource::torch(pos)).unwrap();
    gm.scene
        .set_balcony_mark(pos, BalconyMark::FloorOpening, true);
    gm.select_floor(0);
    let mut redraw = RedrawState::default();
    redraw.update(&gm);
    gm.open_scene(original, gm.viewport);
    let changes = redraw.update(&gm);
    assert!(changes.light && changes.table_light);
}

#[test]
fn a_spell_two_floors_below_invalidates_table_light() {
    use table_core::spells::{PlacedSpell, Point};
    let mut gm = tavern();
    gm.try_add_floor_above("Gallery", |_| Ok::<_, ()>(()))
        .unwrap();
    gm.try_add_floor_above("Tower", |_| Ok::<_, ()>(()))
        .unwrap();
    gm.show_selected_floor();
    let mut redraw = RedrawState::default();
    redraw.update(&gm);
    gm.select_floor(0);
    gm.spells.push(PlacedSpell {
        cast_id: None,
        spell: 0,
        cells: vec![CellPos::new(2, 2)],
        from: Point::new(2.0, 2.0),
        angle: 0.0,
        cast_at: 0.0,
    });
    gm.select_floor(2);
    assert!(redraw.update(&gm).table_light);
}

#[test]
fn contour_button_cycles_available_neighbors_on_the_gm_only() {
    let mut session = tavern();
    session.scene.insert_floor("Gallery", true).unwrap();
    session.select_floor(0);
    session.scene.insert_floor("Cellar", false).unwrap();
    session.select_floor(0);
    let mut redraw = RedrawState::default();
    redraw.update(&session);
    for expected in [(true, false), (false, true), (true, true), (false, false)] {
        session.apply(None, Command::CycleFloorContours);
        assert_eq!(
            (session.show_lower_floor, session.show_upper_floor),
            expected
        );
        assert_eq!(
            redraw.update(&session),
            RedrawChanges {
                gm_contour: true,
                ..RedrawChanges::default()
            }
        );
        assert_eq!(session.table_floor(), 0);
    }
}
