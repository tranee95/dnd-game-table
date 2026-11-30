use table_core::calibration::Calibration;
use table_core::demo::demo_tavern;
use table_core::grid::CellPos;
use table_core::light::LightLevel;
use table_core::menu::Command;
use table_core::render::{RedrawChanges, RedrawState};
use table_core::scene::ThemeId;
use table_core::session::Session;
use table_core::spells::{Lasting, PlacedSpell, Point, SPELLS};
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
fn only_spells_that_affect_light_invalidate_map_textures() {
    let mut session = tavern();
    let mut redraw = RedrawState::default();
    redraw.update(&session);
    for (spell, flags) in SPELLS.iter().enumerate() {
        session.spells.push(PlacedSpell {
            spell,
            cells: vec![CellPos::new(1, 1)],
            from: Point::new(1.0, 1.0),
            angle: 0.0,
            cast_at: 0.0,
        });
        let expected = matches!(
            flags.lasting,
            Lasting::Darkness | Lasting::Fire | Lasting::Cloud
        );
        assert_eq!(
            redraw.update(&session).pixels,
            expected,
            "casting {}",
            flags.name
        );
        session.spells.clear();
        assert_eq!(
            redraw.update(&session).pixels,
            expected,
            "removing {}",
            flags.name
        );
    }
}
