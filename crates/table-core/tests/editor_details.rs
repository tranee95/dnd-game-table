#![allow(clippy::unwrap_used)]
use table_core::{
    calibration::Calibration,
    grid::{CellPos, GridSize},
    light::{
        LightLevel::{Bright, Dark, Dim},
        compute_scene_lightmap,
    },
    palette::{
        PanelHit,
        mini::{MiniLayout, MiniState},
    },
    ribbon::{Icon, icon_file},
    scene::{Cell, CellKind, Scene, ThemeId},
    toolbar::Rect,
};
const P: fn(u32, u32) -> CellPos = CellPos::new;

fn room(opening: CellKind) -> Scene {
    let mut scene = Scene::new("Hall", GridSize::new(18, 15).unwrap(), ThemeId(0));
    for y in 2..=12 {
        for x in 5..=15 {
            let kind = if (x, y) == (5, 7) {
                opening
            } else if x == 5 || x == 15 || y == 2 || y == 12 {
                CellKind::Wall
            } else {
                CellKind::Floor
            };
            scene
                .set_cell(
                    P(x, y),
                    Cell {
                        kind,
                        ..Cell::default()
                    },
                )
                .unwrap();
        }
    }
    scene
}

#[test]
fn editor_detail_ambient_follows_an_open_passage_but_stops_at_fixtures() {
    for kind in [CellKind::Floor, CellKind::Void, CellKind::Breach] {
        let scene = room(kind);
        for level in [Bright, Dim] {
            assert_eq!(
                compute_scene_lightmap(&scene, level, &[]).get(P(14, 11)),
                level,
                "{kind:?}"
            );
        }
    }
    for kind in [
        CellKind::Window,
        CellKind::Gate { open: true },
        CellKind::Door {
            open: true,
            secret: false,
        },
    ] {
        let light = compute_scene_lightmap(&room(kind), Bright, &[]);
        assert_eq!(light.get(P(6, 7)), Bright);
        assert_eq!(light.get(P(14, 11)), Dark);
    }
}

#[test]
fn editor_detail_painted_room_light_extends_through_the_window_only() {
    let mut scene = room(CellKind::Window);
    scene.set_light_zone(P(6, 7), Some(Bright));
    let light = compute_scene_lightmap(&scene, Dark, &[]);
    assert_eq!(light.get(P(5, 7)), Bright);
    assert_eq!(light.get(P(4, 7)), Bright);
    assert_eq!(light.get(P(2, 7)), Dim);
    assert_eq!(light.get(P(0, 7)), Dark);
    assert_eq!(light.get(P(4, 3)), Dark);
    assert_eq!(light.get(P(7, 7)), Dark);
    scene
        .set_cell(
            P(5, 7),
            Cell {
                kind: CellKind::Wall,
                ..Cell::default()
            },
        )
        .unwrap();
    assert_eq!(compute_scene_lightmap(&scene, Dark, &[]).get(P(4, 7)), Dark);
}

#[test]
fn editor_detail_dim_light_and_obstacles_limit_the_window_beam() {
    let mut scene = room(CellKind::Wall);
    let window = P(10, 12);
    assert!(table_core::edit::place_window(&mut scene, window));
    scene.set_light_zone(P(10, 11), Some(Dim));
    let light = compute_scene_lightmap(&scene, Dark, &[]);
    assert_eq!(light.get(P(10, 13)), Dim);
    assert_eq!(light.get(P(10, 14)), Dim);
    assert_eq!(light.get(P(12, 14)), Dark);
    scene
        .set_cell(
            P(10, 13),
            Cell {
                kind: CellKind::Wall,
                ..Cell::default()
            },
        )
        .unwrap();
    assert_eq!(
        compute_scene_lightmap(&scene, Dark, &[]).get(P(10, 14)),
        Dark
    );
}

#[test]
fn editor_detail_minimap_has_a_single_control_column() {
    let mini = MiniLayout::new(Rect {
        x: 0.,
        y: 0.,
        w: 1024.,
        h: 720.,
    });
    let m = mini.minimap;
    assert_eq!(
        mini.at(MiniState::default(), m.x + m.w - 35., m.y + 12.),
        Some(PanelHit::FoldMini)
    );
    assert!(mini.overview().w >= m.w - 85.);
    for (hit, r) in mini.table_scale_buttons() {
        assert_eq!(mini.at(MiniState::default(), r.x + 1., r.y + 1.), Some(hit));
    }
}

#[test]
fn editor_detail_calibration_steps_by_four_pixels() {
    let c = Calibration::default();
    assert_eq!(c.bigger().cell_px(), 68);
    assert_eq!(c.smaller().cell_px(), 60);
    assert_eq!(c.bigger().smaller(), c);
    assert_eq!(Calibration::from_measured_px(53.).unwrap().cell_px(), 52);
}

#[test]
fn editor_detail_shape_has_a_geometric_icon() {
    assert_eq!(icon_file(Icon::Rect), "nested-hexagons.svg");
}
