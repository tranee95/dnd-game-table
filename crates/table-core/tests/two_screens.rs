#![allow(clippy::unwrap_used)]
use table_core::{
    calibration::Calibration,
    cell_menu::{Here, context_menu},
    demo::demo_tavern,
    grid::CellPos,
    menu::Command,
    session::Session,
    viewport::{ScreenSize, Viewport},
};
fn game() -> Session {
    Session::new(
        demo_tavern(),
        Viewport::new(
            ScreenSize {
                width_px: 320,
                height_px: 240,
            },
            Calibration::default(),
        ),
    )
}
#[test]
fn ui04_no_delayed_ping_when_the_curtain_opens() {
    let mut s = game();
    let cell = CellPos::new(2, 2);
    s.apply(None, Command::RevealAll);
    s.curtain.close();
    s.apply(None, Command::PointAt(cell));
    assert_eq!(s.visible_pointer(), None);
    s.curtain.toggle();
    assert_eq!(s.visible_pointer(), None);
    s.apply(None, Command::PointAt(cell));
    assert_eq!(s.visible_pointer(), Some(cell));
}
#[test]
fn ui04_panning_cannot_publish_a_rejected_ping() {
    let mut s = game();
    if s.curtain.is_closed() {
        s.curtain.toggle();
    }
    s.apply(None, Command::RevealAll);
    let cell = CellPos::new(21, 11);
    s.apply(None, Command::PointAt(cell));
    assert_eq!(s.visible_pointer(), None);
    s.viewport.center_on(cell, s.scene.grid());
    assert_eq!(s.visible_pointer(), None);
}
#[test]
fn ui04_materials_do_not_crowd_the_first_level() {
    let s = game();
    let at = CellPos::new(8, 7);
    let here = Here {
        looks: vec!["Доски".into(), "Камень".into()],
        ..Here::default()
    };
    let list = context_menu(&s.scene, Some(at), &here);
    assert!(
        list.iter()
            .any(|e| e.label == "Изменить текстуру этой клетки…")
    );
    assert!(
        !list
            .iter()
            .any(|e| matches!(e.command, Some(Command::SetLookAt(..))))
    );
}
