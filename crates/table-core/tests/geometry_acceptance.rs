//! Geometry A13–A15. Compare a real editor gesture with a hand-cellulated tower,
//! then exercise the exported adventure with the actual terrain and props.
#![allow(clippy::unwrap_used)]
#[path = "../examples/geometry_demo/keep.rs"]
mod keep;
use table_core::{
    construction::{WallEvent, WallShape},
    edit::room_cells,
    files::{scene_from_ron, scene_to_ron},
    grid::{CellPos, GridSize},
    light::{LightLevel, LightSource, compute_scene_lightmap, line_of_sight},
    menu::Command,
    pack::TexturePack,
    render::TavernView,
    scene::{Cell, CellKind, GateSide, Scene, ThemeId},
    session::Session,
    spells::{Area, Point, Reach, Shape, covered, light_with_casts},
    tools::Mode,
};
const P: fn(u32, u32) -> CellPos = CellPos::new;
const DOOR: CellPos = CellPos::new(6, 11);
const WINDOW: CellPos = CellPos::new(6, 1);
const SECRET: CellPos = CellPos::new(1, 6);
const GATE: CellPos = CellPos::new(16, 16);

fn loaded(scene: &Scene) -> Scene {
    let copy = scene_from_ron(&scene_to_ron(scene).unwrap()).unwrap();
    assert_eq!(&copy, scene);
    copy
}

fn route(gm: &mut Session, pack: Option<&TexturePack>, from: CellPos, to: CellPos) -> u64 {
    gm.apply(pack, Command::ClearRoute);
    gm.apply(pack, Command::RoutePoint(from));
    gm.apply(pack, Command::RoutePoint(to));
    assert_eq!(gm.route.first(), Some(&from));
    gm.route_feet()
}

fn area(scene: &Scene, from: CellPos, reach: Reach) -> Vec<CellPos> {
    covered(
        scene,
        &Area {
            shape: Shape::Sphere { radius_ft: 15 },
            reach,
            origin: Point::center(from),
            angle: 0.,
        },
    )
}

fn empty() -> Scene {
    Scene::new("Control", GridSize::new(13, 13).unwrap(), ThemeId(0))
}

fn tower() -> Scene {
    let mut gm = keep::session(empty());
    gm.apply(None, Command::SetMode(Mode::WallRoom));
    gm.set_wall_shape(WallShape::Circle);
    gm.wall_event(WallEvent::Press((6, 6)), None);
    gm.wall_event(WallEvent::Release((11, 6)), None).unwrap();
    for (mode, pos) in [
        (Mode::Door, DOOR),
        (Mode::Window, WINDOW),
        (Mode::SecretDoor, SECRET),
        (Mode::Gate, P(11, 6)),
    ] {
        gm.apply(None, Command::SetMode(mode));
        let plan = gm.opening_plan(pos).unwrap();
        gm.commit_opening(&plan, None).unwrap();
    }
    loaded(&gm.scene)
}

// The expected 11-cell tower is drawn by hand, independent of the shape rasterizer.
fn reference() -> Scene {
    let mut scene = empty();
    for (y, row) in [
        "   ##w##   ",
        "  #.....#  ",
        " #.......# ",
        "#.........#",
        "#.........#",
        "s.........v",
        "#.........^",
        "#.........#",
        " #.......# ",
        "  #.....#  ",
        "   ##d##   ",
    ]
    .iter()
    .enumerate()
    {
        for (x, b) in row.bytes().enumerate() {
            let kind = match b {
                b'#' => CellKind::Wall,
                b'.' => CellKind::Floor,
                b'w' => CellKind::Window,
                b'd' | b's' => CellKind::Door {
                    open: false,
                    secret: b == b's',
                },
                b'v' => CellKind::GateLeaf {
                    open: false,
                    toward: GateSide::South,
                },
                b'^' => CellKind::GateLeaf {
                    open: false,
                    toward: GateSide::North,
                },
                _ => continue,
            };
            let pos = P(u32::try_from(x + 1).unwrap(), u32::try_from(y + 1).unwrap());
            scene
                .set_cell(
                    pos,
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
fn tower_matches_manual_cells_for_each_game_rule() {
    let mut actual = tower();
    let mut manual = reference();
    for y in 0..13 {
        for x in 0..13 {
            let p = P(x, y);
            assert_eq!(
                actual.cell(p).unwrap().kind,
                manual.cell(p).unwrap().kind,
                "{p:?}"
            );
        }
    }
    for change in [None, Some(DOOR), Some(P(11, 7)), Some(SECRET)] {
        if let Some(pos) = change {
            assert_eq!(
                actual.toggle_door(pos).unwrap(),
                manual.toggle_door(pos).unwrap()
            );
        }
        assert_eq!(actual.roof_cells(), manual.roof_cells());
        for (from, to) in [
            (P(6, 10), P(6, 12)),
            (P(6, 2), P(6, 0)),
            (P(10, 6), P(12, 6)),
            (P(2, 6), P(0, 6)),
        ] {
            let mut real = keep::session(actual.clone());
            let mut expected = keep::session(manual.clone());
            assert_eq!(
                route(&mut real, None, from, to),
                route(&mut expected, None, from, to)
            );
            assert_eq!(real.route, expected.route);
            assert_eq!(
                room_cells(&actual, from, true),
                room_cells(&manual, from, true)
            );
            let illuminate = |scene| {
                compute_scene_lightmap(scene, LightLevel::Dark, &[LightSource::torch(from)])
            };
            assert_eq!(illuminate(&actual).levels(), illuminate(&manual).levels());
            for reach in Reach::ALL {
                assert_eq!(area(&actual, from, reach), area(&manual, from, reach));
            }
        }
    }
}

#[test]
fn openings_separate_movement_light_spells_and_room_reveal() {
    let mut gm = keep::session(tower());
    let (inside, outside) = (P(6, 10), P(6, 12));
    let (sill, daylight) = (P(6, 2), P(6, 0));
    assert_eq!(route(&mut gm, None, inside, outside), 0);
    assert_eq!(route(&mut gm, None, sill, daylight), 0);
    assert!(!line_of_sight(&gm.scene, inside, outside));
    assert!(line_of_sight(&gm.scene, sill, daylight));
    for reach in Reach::ALL {
        for (a, b) in [(inside, outside), (sill, daylight)] {
            assert_eq!(
                area(&gm.scene, a, reach).contains(&b),
                reach == Reach::Through
            );
        }
    }
    for (pos, a, b) in [(DOOR, inside, outside), (P(11, 7), P(10, 6), P(12, 6))] {
        gm.scene.toggle_door(pos).unwrap();
        assert_eq!(route(&mut gm, None, a, b), 10);
        assert!(line_of_sight(&gm.scene, a, b));
        assert!(area(&gm.scene, a, Reach::Sight).contains(&b));
        assert!(!room_cells(&gm.scene, a, false).contains(&b));
    }
    gm.scene
        .set_cell(
            DOOR,
            Cell {
                kind: CellKind::Floor,
                ..Cell::default()
            },
        )
        .unwrap();
    assert!(room_cells(&gm.scene, inside, false).contains(&outside));
}

#[test]
fn diagonal_wall_keeps_the_corner_closed_and_the_distance_parity() {
    let mut gm = keep::session(empty());
    gm.apply(None, Command::SetMode(Mode::WallLine));
    gm.wall_event(WallEvent::Press((0, 0)), None);
    gm.wall_event(WallEvent::Release((12, 12)), None).unwrap();
    let (a, b) = (P(5, 7), P(7, 5));
    assert_eq!(route(&mut gm, None, a, b), 0);
    assert!(!line_of_sight(&gm.scene, a, b));
    assert!(!area(&gm.scene, a, Reach::Spread).contains(&b));
    assert_eq!(route(&mut gm, None, P(2, 6), P(3, 7)), 5);
    gm.apply(None, Command::RoutePoint(P(4, 8)));
    assert_eq!(gm.route_feet(), 15);
}

#[test]
fn the_grove_entrance_never_adds_clay_tiles_to_the_canopy() {
    let scene = loaded(&keep::build(&keep::catalog()));
    let mut cells = 0;
    for &p in scene.roof_cells() {
        if p.x >= 25 && p.y >= 13 {
            assert_eq!(
                scene.roof_material(p),
                table_core::scene::RoofMaterial::Grass,
                "{p:?}"
            );
            cells += 1;
        }
    }
    assert!(cells > 30);
}

#[test]
fn reopening_an_outdoor_entrance_still_works_after_adding_a_basement() {
    let pack = keep::catalog();
    let mut gm = keep::session(loaded(&keep::build(&pack)));
    for (pos, mode) in [
        (DOOR, Mode::Door),
        (GATE, Mode::Gate),
        (WINDOW, Mode::Window),
        (SECRET, Mode::SecretDoor),
    ] {
        assert!(gm.scene.restore_wall(pos));
        gm.apply(Some(&pack), Command::SetMode(mode));
        let plan = gm.opening_plan_with_pack(pos, Some(&pack)).unwrap();
        gm.commit_opening_with_pack(&plan, None, Some(&pack))
            .unwrap();
    }
}

#[test]
fn keep_routes_respect_gates_props_and_the_bend_into_the_mine() {
    let pack = keep::catalog();
    let mut gm = keep::session(loaded(&keep::build(&pack)));
    let (road, court) = (P(16, 20), P(16, 11));
    assert_eq!(route(&mut gm, Some(&pack), road, court), 0);
    for leaf in [GATE, P(17, 16)] {
        assert!(gm.scene.toggle_door(leaf).unwrap());
        assert!(route(&mut gm, Some(&pack), road, court) > 0);
        assert!(gm.route.contains(&GATE) || gm.route.contains(&P(17, 16)));
        assert!(!gm.scene.toggle_door(leaf).unwrap());
    }
    for end in [P(6, 6), P(29, 6)] {
        assert!(route(&mut gm, Some(&pack), court, end) > 0);
        assert_eq!(gm.route.last(), Some(&end));
        assert!(!gm.route.contains(&P(15, 11)));
    }
    for (entry, end) in [(P(6, 14), P(6, 17)), (P(26, 19), P(29, 16))] {
        assert_eq!(route(&mut gm, Some(&pack), road, end), 0);
        assert!(gm.scene.toggle_door(entry).unwrap());
        assert!(route(&mut gm, Some(&pack), road, end) > 0);
        assert!(gm.route.contains(&entry));
    }
}

#[test]
fn stair_routes_light_and_floor_projection_survive_reload() {
    use table_core::scene::BalconyEdge;
    let pack = keep::catalog();
    let mut gm = keep::session(loaded(&keep::build(&pack)));
    for (floor, p) in [(1, P(19, 6)), (2, P(19, 13))] {
        gm.apply(None, Command::ClearRoute);
        gm.select_floor(0);
        gm.apply(Some(&pack), Command::RoutePoint(p));
        gm.select_floor(floor);
        gm.apply(Some(&pack), Command::RoutePoint(p));
        assert_eq!(gm.route_feet(), 30);
        assert_eq!(gm.table_floor(), 0);
    }
    let landing = P(19, 13);
    assert!(route(&mut gm, Some(&pack), landing, P(6, 6)) > 0);
    assert!(TavernView::new(&gm.scene, 2).active_surface(P(6, 6)));
    assert!(TavernView::new(&gm.scene, 0).active_surface(P(6, 6)));
    assert_eq!(
        light_with_casts(&gm.scene, &[]).get(landing),
        LightLevel::Dim
    );
    gm.apply(None, Command::ToggleStair(landing));
    assert_eq!(
        light_with_casts(&gm.scene, &[]).get(landing),
        LightLevel::Dark
    );
    gm.select_floor(1);
    gm.show_selected_floor();
    assert_eq!(gm.table_floor(), 1);
    let view = TavernView::new(&gm.scene, gm.table_floor());
    for pos in [P(6, 6), P(6, 17), P(29, 6), P(29, 16)] {
        assert!(view.roof_at(pos), "{pos:?}");
    }
    for pos in [P(15, 6), P(16, 6), P(15, 11), P(16, 19)] {
        assert_eq!(view.source_floor(pos), 0);
        assert!(!view.roof_at(pos));
        assert!(view.lower_revealed(pos));
    }
    for x in 15..=16 {
        let rail = P(x, 7);
        assert!(view.active_surface(rail));
        assert_eq!(
            view.active().balcony()[&rail].edges[0],
            Some(BalconyEdge::IronRailing)
        );
    }
}

#[test]
fn secret_in_a_curve_restores_the_whole_player_view_even_in_partial_fog() {
    let pack = keep::catalog();
    let mut gm = keep::session(loaded(&keep::build(&pack)));
    for pos in [SECRET, P(26, 19)] {
        assert!(gm.scene.restore_wall(pos));
        let mut wall = gm.scene.clone();
        gm.apply(Some(&pack), Command::SetMode(Mode::SecretDoor));
        let plan = gm.opening_plan_with_pack(pos, Some(&pack)).unwrap();
        gm.commit_opening_with_pack(&plan, None, Some(&pack))
            .unwrap();
        gm.scene = loaded(&gm.scene);
        assert_eq!(wall.table_view(), gm.scene.table_view());
        let grid = wall.grid();
        for scene in [&mut wall, &mut gm.scene] {
            scene
                .fog_mut()
                .set_revealed(grid, P(pos.x, pos.y - 1), false);
        }
        assert_eq!(wall.table_view(), gm.scene.table_view());
        assert!(gm.scene.toggle_door(pos).unwrap());
        assert_ne!(wall.table_view(), gm.scene.table_view());
        assert!(gm.scene.restore_wall(pos));
        assert_eq!(gm.scene, wall);
    }
}
