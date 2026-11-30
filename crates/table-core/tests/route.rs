#![allow(clippy::unwrap_used)]

use table_core::calibration::Calibration;
use table_core::grid::{CellPos, GridSize};
use table_core::menu::Command;
use table_core::scene::{Cell, CellKind, Scene, ThemeId};
use table_core::session::Session;
use table_core::viewport::{ScreenSize, Viewport};

fn session() -> Session {
    let grid = GridSize::new(8, 8).unwrap();
    let mut scene = Scene::new("route", grid, ThemeId(0));
    for y in 0..grid.rows() {
        for x in 0..grid.cols() {
            scene
                .set_cell(
                    CellPos::new(x, y),
                    Cell {
                        kind: CellKind::Floor,
                        ..Cell::default()
                    },
                )
                .unwrap();
        }
    }
    let screen = ScreenSize {
        width_px: 1280,
        height_px: 720,
    };
    Session::new(scene, Viewport::new(screen, Calibration::default()))
}

#[test]
fn diagonals_alternate_across_waypoints_and_route_can_be_cleared() {
    let mut session = session();
    for cell in [CellPos::new(1, 1), CellPos::new(2, 2), CellPos::new(3, 3)] {
        session.apply(None, Command::RoutePoint(cell));
    }
    assert_eq!(session.route_feet(), 15);
    session.apply(None, Command::ClearRoute);
    assert!(session.route.is_empty());
}

#[test]
fn route_goes_around_a_closed_door_and_never_cuts_its_corner() {
    let mut session = session();
    let door = CellPos::new(2, 2);
    session
        .scene
        .set_cell(
            door,
            Cell {
                kind: CellKind::Door {
                    open: false,
                    secret: false,
                },
                ..Cell::default()
            },
        )
        .unwrap();
    let from = CellPos::new(1, 2);
    let to = CellPos::new(3, 2);
    session.apply(None, Command::RoutePoint(from));
    session.apply(None, Command::RoutePoint(to));
    assert_eq!(session.route.first(), Some(&from));
    assert_eq!(session.route.last(), Some(&to));
    assert_eq!(session.route_feet(), 20);
    assert!(!session.route.contains(&door));
    assert!(
        session
            .route
            .windows(2)
            .all(|leg| { leg[0].x.abs_diff(leg[1].x).max(leg[0].y.abs_diff(leg[1].y)) == 1 })
    );
}
