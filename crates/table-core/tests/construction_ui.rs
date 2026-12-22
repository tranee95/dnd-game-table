#![allow(clippy::unwrap_used)]

use table_core::{
    calibration::Calibration,
    construction::{WallControl, WallShape},
    demo::demo_tavern,
    edit::Paint,
    menu::{Command, MenuInfo},
    ribbon::ribbon,
    scene::ThemeId,
    session::Session,
    tools::{Mode, ToolKind},
    viewport::{ScreenSize, Viewport},
};

fn editor() -> Session {
    Session::new(
        demo_tavern(),
        Viewport::new(
            ScreenSize {
                width_px: 1280,
                height_px: 720,
            },
            Calibration::default(),
        ),
    )
}

#[test]
fn ui02_wall_section_has_three_groups_and_only_current_actions() {
    for (mode, label) in [
        (Mode::WallRoom, "Стены"),
        (Mode::SecretDoor, "Двери и окна"),
        (Mode::IronRail, "Перила"),
    ] {
        let mut info = MenuInfo::default();
        info.tools.set_mode(mode);
        let buttons = ribbon(&info);
        for group in ["Стены", "Двери и окна", "Перила"] {
            let b = buttons
                .iter()
                .find(|b| b.label() == Some(group))
                .unwrap_or_else(|| panic!("{mode:?}: missing {group}"));
            assert_eq!(b.active, label == group);
        }
        for (m, visible) in [
            (Mode::WallRoom, mode == Mode::WallRoom),
            (Mode::WallRemove, mode == Mode::WallRoom),
            (Mode::Door, false),
            (Mode::SecretDoor, false),
            (Mode::Gate, false),
            (Mode::Window, false),
            (Mode::WoodRail, false),
            (Mode::IronRail, false),
            (Mode::StoneRail, false),
        ] {
            assert_eq!(
                buttons
                    .iter()
                    .any(|b| b.command == Some(Command::SetMode(m))),
                visible
            );
        }
    }
}

#[test]
fn ui02_choosing_room_floor_does_not_replace_surface_brush() {
    let mut s = editor();
    s.apply(None, Command::SetPaint(Paint::Void));
    s.apply(None, Command::SetMaterial(ThemeId(1), 2));
    let before = (s.paint, s.stroke_theme(), s.look);
    s.apply(None, Command::SetMode(Mode::WallRoom));
    s.wall_control(WallControl::Shape(WallShape::Ellipse));
    s.set_room_floor(ThemeId(2), 3);
    s.apply(None, Command::SetToolKind(ToolKind::Terrain));
    assert_eq!((s.paint, s.stroke_theme(), s.look), before);
    s.apply(None, Command::SetToolKind(ToolKind::Walls));
    assert_eq!(s.wall_shape(), WallShape::Ellipse);
    assert_eq!(s.room_floor_material(), (Some(ThemeId(2)), 3));
}

#[test]
fn ui02_returning_to_doors_preserves_restore_and_axis() {
    let mut s = editor();
    s.apply(None, Command::SetMode(Mode::Gate));
    let axis = Some(table_core::walls::WallAxis::Vertical);
    s.wall_control(WallControl::Axis(axis));
    s.wall_control(WallControl::Restore);
    s.apply(None, Command::SetMode(Mode::WallCorridor));
    s.apply(None, Command::SetToolKind(ToolKind::Doors));
    assert!(s.tools.restore_opening);
    assert_eq!(s.tools.opening_axis, axis);
    s.apply(None, Command::SetMode(Mode::Door));
    assert!(!s.tools.restore_opening);
}

#[test]
fn ui02_settings_hit_only_visible_commands_and_keep_search_fixed() {
    use table_core::{
        palette::{PaletteLayout, PanelHit},
        toolbar::Rect,
    };
    let mut s = editor();
    for h in [230., 340., 520., 865.] {
        let panel = Rect {
            x: 560.,
            y: 144.,
            w: 340.,
            h,
        };
        for mode in [
            Mode::WallRoom,
            Mode::WallCorridor,
            Mode::TerrainRect,
            Mode::TerrainErase,
            Mode::CutFloor,
            Mode::WallRemove,
            Mode::Door,
            Mode::IronRail,
            Mode::PropScatter,
            Mode::PropRemove,
        ] {
            s.apply(None, Command::SetMode(mode));
            if s.building_walls() {
                s.set_wall_shape(WallShape::Polygon);
            }
            let base = PaletteLayout::place(panel, &[], 10, 0);
            let layout = base.clone().with_settings(&s, None);
            assert_eq!(layout.search, base.search);
            assert!(!layout.settings.is_empty());
            for (i, b) in layout.settings.iter().enumerate() {
                let r = b.rect;
                assert!(
                    r.w >= 30.
                        && r.h >= 20.
                        && r.y >= panel.y
                        && r.y + r.h <= layout.search.y
                        && r.x + r.w <= panel.x + panel.w
                );
                assert_eq!(
                    layout.at(r.x + r.w / 2., r.y + r.h / 2.),
                    Some(PanelHit::Setting(i))
                );
            }
            if matches!(
                mode,
                Mode::TerrainErase
                    | Mode::CutFloor
                    | Mode::WallRemove
                    | Mode::PropRemove
                    | Mode::PropScatter
            ) {
                assert!(layout.hide_materials);
                assert_eq!(layout.at(layout.search.x + 2., layout.search.y + 2.), None);
            }
        }
    }
}
#[test]
fn ui02_shape_parameters_are_independent_for_rooms_and_surfaces() {
    let mut s = editor();
    s.apply(None, Command::SetMode(Mode::WallRoom));
    s.set_wall_shape(WallShape::Polygon);
    s.wall_control(WallControl::Sides(9));
    let rounded = s.wall_rounded();
    s.apply(None, Command::SetMode(Mode::TerrainRect));
    s.set_wall_shape(WallShape::Polygon);
    s.wall_control(WallControl::Sides(4));
    s.toggle_wall_rounding();
    s.apply(None, Command::SetMode(Mode::WallRoom));
    assert_eq!(s.wall_rounded(), rounded);
    assert!(
        s.wall_controls(1200., 0.)
            .iter()
            .any(|b| b.action == WallControl::Sides(9))
    );
}

#[test]
fn ui02_draw_refinish_install_door_and_restore_original_wall() {
    use table_core::{
        construction::WallEvent,
        grid::{CellPos, GridSize},
        scene::{CellKind, Scene},
    };
    let mut s = editor();
    s.scene = Scene::new("Test", GridSize::new(40, 32).unwrap(), ThemeId(0));
    let draw = |s: &mut Session, start, end| {
        s.wall_event(WallEvent::Press(start), None);
        s.wall_event(WallEvent::Move(end), None);
        s.wall_event(WallEvent::Release(end), None).unwrap();
    };
    s.apply(None, Command::SetMode(Mode::WallRoom));
    s.set_room_floor(ThemeId(0), 1);
    draw(&mut s, (5, 5), (19, 18));
    let center = CellPos::new(11, 11);
    let door = CellPos::new(10, 5);
    let wall = s.scene.cell(door).unwrap();
    assert_eq!(wall.kind, CellKind::Wall);
    assert_eq!(s.scene.cell(center).unwrap().look, 1);
    s.apply(None, Command::SetMode(Mode::TerrainRect));
    s.apply(None, Command::SetPaint(Paint::Floor));
    s.apply(None, Command::SetMaterial(ThemeId(0), 2));
    draw(&mut s, (8, 8), (14, 14));
    assert_eq!(s.scene.cell(center).unwrap().look, 2);
    s.apply(None, Command::SetMode(Mode::Door));
    s.commit_opening(&s.opening_plan(door).unwrap(), None)
        .unwrap();
    assert!(matches!(
        s.scene.cell(door).unwrap().kind,
        CellKind::Door { .. }
    ));
    s.apply(None, Command::Construction(WallControl::Restore));
    s.commit_opening(&s.opening_plan(door).unwrap(), None)
        .unwrap();
    assert_eq!(s.scene.cell(door).unwrap(), wall);
    assert_eq!(s.scene.cell(center).unwrap().look, 2);
    s.apply(None, Command::SetToolKind(ToolKind::Walls));
    assert_eq!(s.room_floor_material(), (Some(ThemeId(0)), 1));
}

#[test]
fn unified_openings_and_railings_have_only_groups_and_restore_on_the_ribbon() {
    use table_core::ribbon::rows::RibbonRow;
    for mode in [Mode::Gate, Mode::WoodRail] {
        let mut info = MenuInfo::default();
        info.tools.set_mode(mode);
        let buttons = ribbon(&info);
        let actions: Vec<_> = buttons
            .iter()
            .filter(|b| b.row() == RibbonRow::Actions && !b.group)
            .filter_map(|b| b.command)
            .collect();
        if mode == Mode::Gate {
            assert_eq!(actions, [Command::Construction(WallControl::Restore)]);
        } else {
            assert!(actions.is_empty());
        }
    }
}
