//! The well is the landmark. From the south gate the party can go west
//! to the watchtower, east to the mine or take either stair from the keep.
#![allow(clippy::unwrap_used)]
use table_core::{
    calibration::Calibration,
    construction::{
        RoomKind, WallControl as C,
        WallEvent::{Move, Press, Release},
        WallShape as Shape,
    },
    demo::starter::{PACKS, append_pack},
    grid::{CellPos, GridSize},
    light::{LightLevel, LightSource},
    menu::Command,
    pack::{TexturePack, pack_from_ron},
    placement::misplaced,
    scene::{
        BalconyMark, Cell, CellKind, GateSide, RoofEdit, RoofMaterial, Rotation, Scene, ThemeId,
    },
    session::Session,
    tools::Mode,
    viewport::{ScreenSize, Viewport},
};

const P: fn(u32, u32) -> CellPos = CellPos::new;
type Point = (i64, i64);

pub fn catalog() -> TexturePack {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs");
    let load = |folder: &str| {
        pack_from_ron(&std::fs::read_to_string(root.join(folder).join("pack.ron")).unwrap())
            .unwrap()
    };
    let mut pack = load("dndavid");
    for folder in PACKS {
        append_pack(&mut pack, load(folder)).unwrap();
    }
    pack
}

pub fn session(scene: Scene) -> Session {
    Session::new(
        scene,
        Viewport::new(
            ScreenSize {
                width_px: 1920,
                height_px: 1080,
            },
            Calibration::default(),
        ),
    )
}

fn material(pack: &TexturePack, kind: CellKind, id: &str) -> Cell {
    let (theme, look, _) = pack
        .catalog(kind)
        .into_iter()
        .find(|(_, _, mat)| mat.id == id)
        .unwrap_or_else(|| panic!("material {id}"));
    Cell { kind, theme, look }
}

fn masonry(gm: &mut Session, pack: &TexturePack, wall: &str, floor: &str) {
    let wall = material(pack, CellKind::Wall, wall);
    gm.wall_theme = Some(wall.theme);
    gm.wall_look = wall.look;
    let floor = material(pack, CellKind::Floor, floor);
    gm.set_room_floor(floor.theme, floor.look);
}

fn stroke(gm: &mut Session, start: Point, stop: Point) {
    gm.wall_event(Press(start), None);
    gm.wall_event(Move(stop), None);
    gm.wall_event(Release(stop), None)
        .unwrap_or_else(|| panic!("stroke {start:?} to {stop:?}"));
}

fn room(gm: &mut Session, shape: Shape, start: Point, stop: Point) {
    gm.wall_control(C::Mode(Mode::WallRoom));
    gm.set_wall_shape(shape);
    stroke(gm, start, stop);
    gm.cancel_wall_gesture();
}

fn passage(gm: &mut Session, points: &[Point]) {
    gm.wall_control(C::Mode(Mode::WallCorridor));
    gm.wall_control(C::Kind(RoomKind::Building));
    gm.wall_control(C::Width(2));
    let first = points[0];
    gm.wall_event(Press(first), None);
    gm.wall_event(Release(first), None);
    for &point in &points[1..] {
        stroke(gm, point, point);
    }
    gm.cancel_wall_gesture();
}

fn opening(gm: &mut Session, mode: Mode, p: CellPos) {
    gm.apply(None, Command::SetMode(mode));
    let plan = gm
        .opening_plan(p)
        .unwrap_or_else(|err| panic!("{mode:?} at {p:?}: {err:?}"));
    gm.commit_opening(&plan, None).unwrap();
}

fn furnish(scene: &mut Scene, pack: &TexturePack, items: &[(&str, u32, u32)]) {
    for &(id, x, y) in items {
        let item = pack.prop(id).unwrap().place(P(x, y), Rotation::R0);
        scene
            .add_object(item)
            .unwrap_or_else(|e| panic!("{id} at {x},{y}: {e:?}"));
    }
    if let Some(id) = misplaced(scene, &pack.props).into_iter().next() {
        let prop = scene.objects().iter().find(|o| o.id == id).unwrap();
        panic!("misplaced {} at {:?}", prop.prop, prop.pos);
    }
}

fn approach(scene: &mut Scene, pack: &TexturePack) {
    let [wood, grass, trail, road, rock] = [
        "forest_needle",
        "grass",
        "trail_dirt",
        "road_stone",
        "rock_grey",
    ]
    .map(|id| material(pack, CellKind::Void, id));
    for y in 0..22u32 {
        for x in 0..38u32 {
            let cell = if y >= 15 && (15..=18).contains(&x) {
                road
            } else if ((5..=15).contains(&x) && y.abs_diff(12 + (x - 5) / 2) <= 1)
                || ((18..=29).contains(&x) && y.abs_diff(18 + (x - 18) / 6) <= 1)
            {
                trail
            } else if x >= 25 && y < 11 + (x % 3) {
                rock
            } else if (x + 3 * y) % 11 < 3 || x < 4 || !(3..=18).contains(&y) {
                wood
            } else {
                grass
            };
            scene.set_cell(P(x, y), cell).unwrap();
        }
    }
}

fn ground(gm: &mut Session, pack: &TexturePack) {
    approach(&mut gm.scene, pack);
    gm.init_natural_materials(pack);
    masonry(gm, pack, "wall_grey", "wood_warm");
    room(gm, Shape::Circle, (6, 6), (11, 6));
    masonry(gm, pack, "wall_timber", "wood_carved");
    room(gm, Shape::Circle, (6, 17), (9, 17));
    masonry(gm, pack, "city_wall", "stone_tiles");
    room(gm, Shape::Rectangle, (12, 4), (21, 16));
    room(gm, Shape::Cave, (25, 1), (35, 10));
    room(gm, Shape::Cave, (25, 13), (34, 20));
    gm.scene
        .edit_roof(0, P(29, 16), RoofEdit::Finish(RoofMaterial::Grass));
    masonry(gm, pack, "city_wall", "cobble");
    passage(gm, &[(6, 6), (16, 6)]);
    passage(gm, &[(17, 11), (22, 11), (29, 6)]);
    for (mode, p) in [
        (Mode::Gate, P(16, 16)),
        (Mode::Door, P(6, 11)),
        (Mode::Door, P(6, 14)),
        (Mode::Window, P(6, 1)),
        (Mode::SecretDoor, P(1, 6)),
        (Mode::Window, P(17, 4)),
    ] {
        opening(gm, mode, p);
    }
    opening(gm, Mode::Door, P(26, 19));
    let stone = material(pack, CellKind::Floor, "coast_paving");
    let cobble = material(pack, CellKind::Floor, "cobble");
    for y in 9..=14 {
        for x in 13..=18 {
            let p = P(x, y);
            gm.scene.edit_roof(0, p, RoofEdit::RemoveCell);
            gm.scene
                .set_cell(
                    p,
                    if (14..=16).contains(&x) && (10..=12).contains(&y) {
                        stone
                    } else {
                        cobble
                    },
                )
                .unwrap();
        }
    }
    gm.scene
        .edit_roof(0, P(6, 6), RoofEdit::Finish(RoofMaterial::Slate));
    for pos in [
        P(16, 14),
        P(6, 5),
        P(6, 17),
        P(19, 13),
        P(19, 6),
        P(22, 11),
        P(30, 5),
        P(29, 16),
    ] {
        gm.scene.add_light(LightSource::torch(pos)).unwrap();
    }
    let grid = gm.scene.grid();
    for (name, a, b) in [
        ("Западная башня", P(1, 1), P(11, 11)),
        ("Дозорная башня", P(3, 14), P(9, 20)),
        ("Двор", P(12, 4), P(21, 16)),
        ("Штольня", P(22, 1), P(35, 12)),
        ("Лесное укрытие", P(25, 13), P(34, 20)),
    ] {
        gm.scene
            .fog_mut()
            .add_area(grid, name, table_core::edit::rect_cells(grid, a, b))
            .unwrap();
    }
    landmarks(&mut gm.scene, pack);
}

fn landmarks(scene: &mut Scene, pack: &TexturePack) {
    for (pos, text) in [
        (
            P(6, 17),
            "Дозорная башня. Попробуйте заменить дверь окном и проверить путь к тропе.",
        ),
        (
            P(16, 17),
            "Южные ворота. Откройте любую створку и проложите маршрут к колодцу.",
        ),
        (
            P(15, 11),
            "Колодец. Западный переход ведёт в башню, восточный — к вагонетке в штольне.",
        ),
        (
            P(2, 6),
            "Потайной выход в западной стене. Сравните экран мастера и стол до и после открытия.",
        ),
        (
            P(19, 6),
            "Подъём на галерею. Проверьте свет и обзор сквозь проём в полу.",
        ),
        (P(19, 13), "Спуск в подвал. Длина лестницы — 30 футов."),
        (
            P(29, 6),
            "Штольня. С галереи видна скала над проходом. Южнее — укрытие под кронами.",
        ),
    ] {
        scene.add_note(pos, text).unwrap();
    }
    furnish(
        scene,
        pack,
        &[
            ("well", 15, 11),
            ("column_stone", 13, 9),
            ("column_stone", 18, 9),
            ("flag_crimson", 15, 17),
            ("flag_crimson", 18, 17),
            ("barrel", 13, 14),
            ("crate", 14, 14),
            ("table_round_chairs", 4, 4),
            ("book_lectern", 8, 4),
            ("barrel", 3, 8),
            ("ore_cart", 30, 4),
            ("rocks_stone", 28, 5),
            ("russet_mushrooms", 31, 7),
            ("crate", 32, 5),
            ("tree_small", 0, 13),
            ("tree_small", 0, 17),
            ("tree_small", 10, 13),
            ("tree_small", 1, 10),
            ("tree_small", 10, 19),
            ("tree_green", 22, 0),
            ("tree_small", 19, 1),
            ("tree_bright", 34, 12),
            ("tree_green", 20, 18),
            ("tree_small", 35, 17),
            ("tree_small", 23, 14),
            ("tree_small", 11, 0),
            ("tree_small", 0, 0),
            ("woodland_fern", 2, 12),
            ("barrel", 5, 18),
            ("crate", 7, 18),
            ("woodland_fern", 10, 15),
            ("woodland_fern", 11, 18),
            ("woodland_fern", 23, 17),
            ("woodland_fern", 25, 20),
            ("rocks_stone", 35, 10),
            ("rocks_stone", 36, 9),
            ("rocks_stone", 24, 6),
            ("stool_stump", 28, 16),
            ("split_firewood", 31, 16),
            ("crate", 29, 15),
        ],
    );
}

pub fn build(pack: &TexturePack) -> Scene {
    let grid = GridSize::new(38, 22).unwrap();
    let mut gm = session(Scene::new("Крепость у старого колодца", grid, ThemeId(0)));
    gm.scene.rename_floor("Двор и штольня");
    gm.scene.fog_mut().set_all(grid, true);
    gm.scene.ambient = LightLevel::Bright;
    ground(&mut gm, pack);

    let gallery = gm.scene.add_floor_above("Галерея").unwrap();
    masonry(&mut gm, pack, "wall_timber", "wood_carved");
    room(&mut gm, Shape::Rectangle, (12, 4), (21, 8));

    for x in 15..=16 {
        gm.scene
            .set_balcony_mark(P(x, 6), BalconyMark::FloorOpening, true);
        gm.scene
            .set_balcony_mark(P(x, 7), BalconyMark::IronRailing(GateSide::North), true);
        gm.scene.edit_roof(gallery, P(x, 6), RoofEdit::RemoveCell);
    }
    furnish(
        &mut gm.scene,
        pack,
        &[("book_lectern", 13, 5), ("flag_crimson", 20, 5)],
    );
    gm.scene
        .add_note(
            P(17, 6),
            "Открытый пролёт. За перилами виден зал нижнего этажа.",
        )
        .unwrap();
    gm.select_floor(0);
    gm.apply(None, Command::LinkStair(P(19, 6), true));

    let cellar = gm.scene.insert_floor("Подвал", false).unwrap();
    masonry(&mut gm, pack, "wall_moss", "bricks_dark");
    room(&mut gm, Shape::Rectangle, (11, 8), (22, 17));
    room(&mut gm, Shape::Circle, (6, 6), (10, 6));
    passage(&mut gm, &[(6, 6), (12, 12)]);
    gm.scene.ambient = LightLevel::Dark;
    gm.scene.add_light(LightSource::torch(P(6, 5))).unwrap();
    gm.scene
        .add_note(
            P(6, 6),
            "Склеп под западной башней. Проверьте маршрут через наклонный ход к лестнице.",
        )
        .unwrap();
    gm.scene
        .add_light(LightSource {
            pos: P(15, 12),
            bright_ft: 10,
            dim_ft: 5,
        })
        .unwrap();
    furnish(
        &mut gm.scene,
        pack,
        &[
            ("chapel_altar", 5, 4),
            ("grave_slab", 4, 6),
            ("grave_slab", 8, 5),
            ("rune_mosaic", 13, 11),
            ("barrels_row", 17, 9),
            ("crate", 20, 10),
            ("barrel", 20, 11),
            ("column_stone", 16, 10),
            ("column_stone", 16, 15),
        ],
    );
    gm.scene
        .add_note(
            P(15, 12),
            "Тайник под колодцем. Закройте лестницу и сравните освещение у площадки.",
        )
        .unwrap();
    gm.select_floor(0);
    gm.apply(None, Command::LinkStair(P(19, 13), false));
    assert_eq!(gm.scene.adjacent_floor(false), Some(cellar));
    assert_eq!(gm.scene.stairs().len(), 2);
    gm.scene.validate().unwrap();
    gm.scene
}
