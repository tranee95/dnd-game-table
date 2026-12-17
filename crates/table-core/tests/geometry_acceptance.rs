//! 8.5.0 A13–A15. Compare a real editor gesture with a hand-cellulated tower,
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
