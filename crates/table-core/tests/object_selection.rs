#![allow(clippy::unwrap_used)]

use table_core::calibration::Calibration;
use table_core::grid::{CellPos, GridSize};
use table_core::menu::Command;
use table_core::pack::pack_from_ron;
use table_core::scene::{Rotation, Scene, ThemeId};
use table_core::session::{Carry, Session};
use table_core::tools::Mode;
use table_core::viewport::{ScreenSize, Viewport};

#[test]
fn selected_objects_preview_turns_and_commit_once_at_the_destination() {
    let pack = pack_from_ron(include_str!("../../../assets/packs/dndavid/pack.ron")).unwrap();
    let grid = GridSize::new(16, 16).unwrap();
    let mut scene = Scene::new("objects", grid, ThemeId(0));
    let source = CellPos::new(2, 2);
    let target = CellPos::new(8, 8);
    let id = scene
        .add_object(pack.prop("tree_small").unwrap().place(source, Rotation::R0))
        .unwrap();
    let screen = ScreenSize {
        width_px: 1280,
        height_px: 720,
    };
    let mut session = Session::new(scene, Viewport::new(screen, Calibration::default()));
    assert!(session.pick_object(id));
    assert_eq!(session.tools.mode(), Mode::Select);
    assert_eq!(session.carrying, Some(Carry::Object(id)));
    session.apply(Some(&pack), Command::TurnProp);
    assert_eq!(session.scene.objects()[0].rotation, Rotation::R0);
    assert_eq!(
        session.carried_object_at(target).unwrap().rotation,
        Rotation::R90
    );
    session.begin_edit();
    session.select_at(&pack.props, target);
    assert!(session.finish_edit());
    assert_eq!(session.scene.objects()[0].pos, target);
    assert_eq!(session.scene.objects()[0].rotation, Rotation::R90);
    session.apply(Some(&pack), Command::Undo);
    assert_eq!(session.scene.objects()[0].pos, source);
    assert_eq!(session.scene.objects()[0].rotation, Rotation::R0);
}
