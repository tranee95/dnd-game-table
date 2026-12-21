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
            (Mode::Door, mode == Mode::SecretDoor),
            (Mode::IronRail, mode == Mode::IronRail),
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
