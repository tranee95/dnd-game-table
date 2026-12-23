#![allow(clippy::unwrap_used)]

use table_core::generation::{Density, Dungeon, GenerationError, Options, SizeError};
use table_core::grid::GridSize;
use table_core::pack::{TexturePack, generation::scene_themes_from_ron, pack_from_ron};
use table_core::placement::misplaced;

const PACK: &str = include_str!("../../../assets/packs/dndavid/pack.ron");
const THEMES: &str = include_str!("../../../assets/packs/dndavid/scene_themes.ron");

fn pack() -> TexturePack {
    pack_from_ron(PACK).unwrap()
}

#[test]
fn auto_room_count_leaves_enough_rooms_to_loop_on_one_table_screen() {
    use table_core::generation::default_rooms;
    assert_eq!(default_rooms(GridSize::new(24, 16).unwrap()), 4);
    assert_eq!(default_rooms(GridSize::new(16, 24).unwrap()), 4);
    assert_eq!(default_rooms(GridSize::new(36, 24).unwrap()), 6);
    assert_eq!(default_rooms(GridSize::new(8, 8).unwrap()), 1);
}

#[test]
fn dungeon_generation_preserves_paths_and_repeats_seeds() {
    let pack = pack();
    let themes = scene_themes_from_ron(THEMES, &pack).unwrap();
    let theme = &themes[1];
    for (width, height, rooms, seed) in [(9, 9, 1, 71), (24, 16, 4, 100), (36, 24, 7, 321)] {
        let grid = GridSize::new(width, height).unwrap();
        let options = Options { grid, rooms, seed };
        let plan = Dungeon::new(options, theme, &pack).unwrap();
        assert_eq!(plan.goals().len(), usize::from(rooms) + 2);
        let sparse = plan.furnish(Density::Sparse, 0, theme, &pack);
        let first = plan.furnish(Density::Dense, 0, theme, &pack);
        let second = plan.furnish(Density::Dense, 1, theme, &pack);
        for scene in [&sparse, &first, &second] {
            scene.validate().unwrap();
            assert!(plan.reaches_goals(scene, &pack));
            assert_eq!(misplaced(scene, &pack.props).as_slice(), []);
            assert_ne!(scene.lights(), []);
        }
        for y in 0..height {
            for x in 0..width {
                let cell = table_core::grid::CellPos::new(x, y);
                assert_eq!(first.cell(cell), second.cell(cell));
                if plan.reserved(cell) {
                    assert!(!first.objects().iter().any(|o| o.covers(cell)));
                }
            }
        }
        assert_eq!(first.lights(), second.lights());
        assert!(first.objects().len() >= sparse.objects().len());
        assert_eq!(
            first,
            Dungeon::new(options, theme, &pack)
                .unwrap()
                .furnish(Density::Dense, 0, theme, &pack)
        );
        if rooms > 1 {
            assert_ne!(first.objects(), second.objects());
            let next = Dungeon::new(
                Options {
                    seed: seed + 1,
                    ..options
                },
                theme,
                &pack,
            )
            .unwrap()
            .furnish(Density::Dense, 0, theme, &pack);
            assert!((0..height).any(|y| (0..width).any(|x| {
                let pos = table_core::grid::CellPos::new(x, y);
                first.cell(pos).unwrap().kind != next.cell(pos).unwrap().kind
            })));
        }
        let text = table_core::files::scene_to_ron(&first).unwrap();
        assert_eq!(table_core::files::scene_from_ron(&text).unwrap(), first);
    }
}

#[test]
fn dungeon_generation_suggests_a_feasible_size() {
    let pack = pack();
    let themes = scene_themes_from_ron(THEMES, &pack).unwrap();
    let theme = &themes[1];
    let options = Options {
        grid: GridSize::new(7, 9).unwrap(),
        rooms: 7,
        seed: 321,
    };
    let Err(GenerationError::Size(SizeError { suggested, .. })) =
        Dungeon::new(options, theme, &pack)
    else {
        panic!("seven rooms unexpectedly fit");
    };
    assert!(
        Dungeon::new(
            Options {
                grid: suggested,
                ..options
            },
            theme,
            &pack
        )
        .is_ok()
    );
}

#[test]
fn woodland_dressing_preserves_forest_fork_and_author_masks() {
    use table_core::demo::starter::{PACKS, append_pack};
    use table_core::generation::{NaturalArea, dress_woodland};
    use table_core::grid::CellPos;
    use table_core::pack::generation::scene_themes_from_catalog;

    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let mut pack = pack();
    let mut forest_pack = None;
    for name in PACKS {
        let root = assets.join("packs").join(name);
        let extra =
            pack_from_ron(&std::fs::read_to_string(root.join("pack.ron")).unwrap()).unwrap();
        if name == "starter-forest" {
            forest_pack = Some(extra.clone());
        }
        append_pack(&mut pack, extra).unwrap();
    }
    let forest = include_str!("../../../assets/packs/starter-forest/scene_themes.ron");
    let theme = &scene_themes_from_catalog(forest, &forest_pack.unwrap(), &pack).unwrap()[0];
    let mut before = table_core::demo::starter::starter_scenes(&pack)
        .unwrap()
        .into_iter()
        .find(|s| s.theme == table_core::scene::ThemeId(7) && s.grid().rows() == 32)
        .unwrap();
    let crossing = pack
        .prop("wide_timber_bridge")
        .unwrap()
        .place(CellPos::new(0, 26), table_core::scene::Rotation::R0);
    before.add_object(crossing).unwrap();
    let grid = before.grid();
    let all: Vec<_> = (0..grid.rows())
        .flat_map(|y| (0..grid.cols()).map(move |x| CellPos::new(x, y)))
        .collect();
    let protected: Vec<_> = all
        .iter()
        .copied()
        .filter(|&pos| {
            pack.material_for(before.cell(pos).unwrap()).id == "trail_dirt"
                || (10..=15).contains(&pos.x) && (11..=17).contains(&pos.y)
        })
        .collect();
    let apply = |variant| {
        dress_woodland(
            &before,
            NaturalArea {
                cover: &all,
                props: &all,
                protected: &protected,
            },
            2026,
            Density::Dense,
            variant,
            theme,
            &pack,
        )
    };
    let after = apply(0);
    assert_eq!(after, apply(0));
    assert_ne!(after.objects(), apply(1).objects());
    assert!(after.objects().starts_with(before.objects()));
    assert!(after.objects().len() > before.objects().len());
    assert_eq!(after.lights(), before.lights());
    assert_eq!(after.light_zones(), before.light_zones());
    assert_eq!(after.effects(), before.effects());
    assert_eq!(after.fog(), before.fog());
    assert_eq!(after.notes(), before.notes());
    let alternate = apply(1);
    for &pos in &all {
        assert_eq!(after.cell(pos), alternate.cell(pos));
        if protected.contains(&pos) || (pos.x <= 2 && (25..=29).contains(&pos.y)) {
            assert_eq!(after.cell(pos), before.cell(pos));
            assert!(
                after.objects()[before.objects().len()..]
                    .iter()
                    .all(|o| !o.covers(pos))
            );
        }
    }
}

#[test]
fn composition_gives_a_great_hall_space_for_paired_columns_and_side_wings() {
    use table_core::{grid::CellPos, scene::CellKind};
    let pack = pack();
    let themes = scene_themes_from_ron(THEMES, &pack).unwrap();
    let theme = &themes[1];
    let grid = GridSize::new(64, 48).unwrap();
    let mut halls = 0;
    let mut approaches = std::collections::HashSet::new();
    for seed in 0..12 {
        let plan = Dungeon::new(
            Options {
                grid,
                rooms: 12,
                seed,
            },
            theme,
            &pack,
        )
        .unwrap();
        let scene = plan.furnish(Density::Normal, 0, theme, &pack);
        assert!(plan.reaches_goals(&scene, &pack));
        approaches.insert(plan.goals()[0].x);
        let columns: Vec<_> = scene
            .objects()
            .iter()
            .filter(|p| p.prop == "column_stone")
            .collect();
        let wide = (0..grid.rows()).any(|y| {
            (0..=grid.cols() - 14).any(|x| {
                (x..x + 14).all(|x| scene.cell(CellPos::new(x, y)).unwrap().kind == CellKind::Floor)
            })
        });
        if columns.len() >= 4
            && wide
            && columns
                .iter()
                .filter(|col| scene.light_at(col.pos).is_some())
                .count()
                >= 4
        {
            halls += 1;
        }
    }
    assert!(halls >= 3, "only {halls} monumental plans");
    assert!(approaches.len() >= 5);
}

#[test]
fn composition_preserves_light_ids_when_furnishing_either_floor() {
    let pack = pack();
    let themes = scene_themes_from_ron(THEMES, &pack).unwrap();
    let theme = &themes[1];
    for (width, height, rooms, seed) in [(64, 16, 2, 3), (64, 48, 12, 1)] {
        let grid = GridSize::new(width, height).unwrap();
        let plan = Dungeon::new(Options { grid, rooms, seed }, theme, &pack).unwrap();
        let sparse = plan.furnish(Density::Sparse, 0, theme, &pack);
        let dense = plan.furnish(Density::Dense, 1, theme, &pack);
        for floor in 0..sparse.floors().len() {
            assert_eq!(
                sparse.at_floor(floor).lights(),
                dense.at_floor(floor).lights()
            );
        }
    }
}

#[test]
fn composition_places_a_winding_river_between_two_inhabited_banks() {
    use table_core::{grid::CellPos, light::LightLevel};
    let pack = pack();
    let themes = scene_themes_from_ron(THEMES, &pack).unwrap();
    let theme = themes.iter().find(|t| t.id == "roads_crossings").unwrap();
    let grid = GridSize::new(48, 36).unwrap();
    let mut spans = std::collections::BTreeSet::new();
    for seed in 0..6 {
        let plan = Dungeon::new(
            Options {
                grid,
                rooms: 8,
                seed,
            },
            theme,
            &pack,
        )
        .unwrap();
        let mut scene = plan.furnish(Density::Dense, 1, theme, &pack);
        let rows: Vec<_> = (0..grid.cols())
            .map(|x| {
                (0..grid.rows())
                    .find(|&y| {
                        pack.material_for(scene.cell(CellPos::new(x, y)).unwrap())
                            .flow
                    })
                    .unwrap()
            })
            .collect();
        assert!(
            rows.iter().max().unwrap() - rows.iter().min().unwrap() >= 3,
            "straight river at seed {seed}"
        );
        let bridge = scene
            .objects()
            .iter()
            .find(|p| {
                pack.prop(&p.prop).unwrap().placement == table_core::placement::Placement::Crossing
            })
            .unwrap();
        spans.insert(bridge.footprint().1);
        assert!(bridge.pos.y > 3);
        assert!(
            scene
                .objects()
                .iter()
                .any(|p| pack.prop(&p.prop).unwrap().category == "nature")
        );
        assert_eq!(misplaced(&scene, &pack.props).as_slice(), []);
        let rooms = &plan.goals()[1..9];
        assert!(rooms.iter().any(|p| p.y < bridge.pos.y));
        assert!(rooms.iter().any(|p| p.y > bridge.pos.y + 2));
        assert_ne!(scene.ambient, LightLevel::Dark);
        assert!(plan.reaches_goals(&scene, &pack));
        let id = bridge.id;
        scene.remove_object(id).unwrap();
        assert!(!plan.reaches_goals(&scene, &pack));
    }
    assert_eq!(spans.into_iter().collect::<Vec<_>>(), [3, 4]);
}

#[test]
fn dungeon_routes_offer_detours_without_leaks_around_doors() {
    use table_core::grid::CellPos;
    use table_core::scene::CellKind;

    let pack = pack();
    let themes = scene_themes_from_ron(THEMES, &pack).unwrap();
    for (width, height, rooms, seed) in [
        (16, 8, 2, 0),
        (36, 24, 7, 321),
        (24, 16, 4, 100),
        (48, 16, 5, 2),
        (16, 48, 5, 2),
    ] {
        let grid = GridSize::new(width, height).unwrap();
        let plan = Dungeon::new(Options { grid, rooms, seed }, &themes[1], &pack).unwrap();
        let mut scene = plan.furnish(Density::Dense, 0, &themes[1], &pack);
        while let Some(object) = scene.objects().last() {
            scene.remove_object(object.id);
        }
        let mut doors = 0;
        let mut detours = 0;
        for y in 0..height {
            for x in 0..width {
                let pos = CellPos::new(x, y);
                let mut cell = scene.cell(pos).unwrap();
                if cell.kind.opening().is_none() {
                    continue;
                }
                doors += 1;
                let mut barricaded = scene.clone();
                cell.kind = CellKind::Wall;
                barricaded.set_cell(pos, cell).unwrap();
                if plan.reaches_goals(&barricaded, &pack) {
                    detours += 1;
                }
                let floor = |x, y| scene.cell(CellPos::new(x, y)).unwrap().kind == CellKind::Floor;
                assert!(floor(x - 1, y) && floor(x + 1, y) || floor(x, y - 1) && floor(x, y + 1));
            }
        }
        // A room may have several routes out, but every one must cross a door.
        for &start in plan.goals() {
            let mut stack = vec![start];
            let mut visited = std::collections::HashSet::new();
            while let Some(p) = stack.pop() {
                if !visited.insert(p) {
                    continue;
                }
                assert!(
                    p == start || !plan.goals().contains(&p),
                    "{start:?} leaks into {p:?}"
                );
                for (x, y) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let next = CellPos::new(p.x.wrapping_add_signed(x), p.y.wrapping_add_signed(y));
                    if grid.contains(next) && scene.cell(next).unwrap().kind == CellKind::Floor {
                        stack.push(next);
                    }
                }
            }
        }
        if rooms == 2 {
            assert_eq!((doors, detours), (4, 0));
        } else {
            assert!(
                detours >= 8,
                "{grid:?}, seed {seed}: expected a loop through four rooms"
            );
            assert!(doors >= rooms * 2 + 2);
        }
    }
}

#[test]
fn houses_and_crossings_have_distinct_walkable_layouts() {
    let pack = pack();
    let themes = scene_themes_from_ron(THEMES, &pack).unwrap();
    let options = Options {
        grid: GridSize::new(36, 24).unwrap(),
        rooms: 4,
        seed: 21,
    };
    let kinds = |id: &str| {
        let theme = themes.iter().find(|theme| theme.id == id).unwrap();
        let plan = Dungeon::new(options, theme, &pack).unwrap();
        let scene = plan.furnish(Density::Dense, 1, theme, &pack);
        assert!(plan.reaches_goals(&scene, &pack));
        (0..24)
            .flat_map(|y| (0..36).map(move |x| table_core::grid::CellPos::new(x, y)))
            .map(|pos| scene.cell(pos).unwrap().kind)
            .collect::<Vec<_>>()
    };
    assert_ne!(kinds("tavern_house"), kinds("roads_crossings"));
    let goals = |id: &str| {
        Dungeon::new(options, themes.iter().find(|t| t.id == id).unwrap(), &pack)
            .unwrap()
            .goals()
            .to_vec()
    };
    assert_ne!(goals("tavern_house"), goals("roads_crossings"));
}

#[test]
fn the_road_crosses_running_water_on_an_editable_bridge() {
    use table_core::grid::CellPos;
    let pack = pack();
    let themes = scene_themes_from_ron(THEMES, &pack).unwrap();
    let theme = themes
        .iter()
        .find(|theme| theme.id == "roads_crossings")
        .unwrap();
    for seed in 0..8 {
        let plan = Dungeon::new(
            Options {
                grid: GridSize::new(24, 16).unwrap(),
                rooms: 4,
                seed,
            },
            theme,
            &pack,
        )
        .unwrap();
        let mut scene = plan.furnish(Density::Dense, 0, theme, &pack);
        let entry = plan.goals()[0];
        let bridge = scene.object_at(entry).unwrap();
        let end = CellPos::new(entry.x, bridge.footprint().1 - 1);
        let id = bridge.id;
        assert!(!pack.material_for(scene.cell(entry).unwrap()).flow);
        assert!(!pack.material_for(scene.cell(end).unwrap()).flow);
        assert!(
            pack.material_for(scene.cell(CellPos::new(entry.x, 1)).unwrap())
                .flow
        );
        assert!(plan.reaches_goals(&scene, &pack));
        scene.remove_object(id).unwrap();
        assert!(!plan.reaches_goals(&scene, &pack));
    }
}

#[test]
fn castle_approaches_pass_through_editable_gates() {
    use table_core::scene::CellKind;
    let pack = pack();
    let themes = scene_themes_from_ron(THEMES, &pack).unwrap();
    let theme = themes.iter().find(|theme| theme.id == "castle").unwrap();
    let options = Options {
        grid: GridSize::new(36, 24).unwrap(),
        rooms: 5,
        seed: 21,
    };
    let plan = Dungeon::new(options, theme, &pack).unwrap();
    let scene = plan.furnish(Density::Dense, 0, theme, &pack);
    for pos in [plan.goals().first().unwrap(), plan.goals().last().unwrap()] {
        assert_eq!(
            scene.cell(*pos).unwrap().kind,
            CellKind::Gate { open: false }
        );
    }
    assert!(plan.reaches_goals(&scene, &pack));
}

#[test]
fn reroll_skips_duplicate_furnishings_in_a_small_dungeon() {
    let pack = pack();
    let themes = scene_themes_from_ron(THEMES, &pack).unwrap();
    let theme = &themes[1];
    let options = Options {
        grid: GridSize::new(9, 9).unwrap(),
        rooms: 1,
        seed: 19,
    };
    let plan = Dungeon::new(options, theme, &pack).unwrap();
    let current = plan.furnish(Density::Sparse, 0, theme, &pack);
    let (variant, next) = plan
        .next_furnishing(Density::Sparse, 0, &current, theme, &pack)
        .unwrap();
    assert_ne!(current.objects(), next.objects());
    assert_eq!(next, plan.furnish(Density::Sparse, variant, theme, &pack));
}

#[test]
fn constrained_room_reports_when_no_new_furnishing_fits() {
    let mut pack = pack();
    let themes = scene_themes_from_ron(THEMES, &pack).unwrap();
    let theme = &themes[1];
    let options = Options {
        grid: GridSize::new(9, 9).unwrap(),
        rooms: 1,
        seed: 19,
    };
    for prop in &mut pack.props {
        prop.width = 8;
        prop.height = 8;
    }
    let plan = Dungeon::new(options, theme, &pack).unwrap();
    let current = plan.furnish(Density::Sparse, 3, theme, &pack);
    assert_eq!(current.objects(), []);
    assert!(
        plan.next_furnishing(Density::Sparse, 3, &current, theme, &pack)
            .is_none()
    );
}

#[test]
fn reroll_skips_arrangements_that_differ_only_in_object_order() {
    use table_core::scene::NewObject;

    let pack = pack();
    let themes = scene_themes_from_ron(THEMES, &pack).unwrap();
    let theme = &themes[1];
    let plan = Dungeon::new(
        Options {
            grid: GridSize::new(24, 16).unwrap(),
            rooms: 4,
            seed: 100,
        },
        theme,
        &pack,
    )
    .unwrap();
    let next = plan.furnish(Density::Dense, 1, theme, &pack);
    let mut reordered = next.clone();
    assert!(next.objects().len() >= 2);
    for object in next.objects() {
        reordered.remove_object(object.id).unwrap();
    }
    for object in next.objects().iter().rev() {
        reordered
            .add_object(NewObject {
                prop: object.prop.clone(),
                pos: object.pos,
                width: object.width,
                height: object.height,
                rotation: object.rotation,
                blocks: object.blocks,
            })
            .unwrap();
    }

    let alternative = plan.next_furnishing(Density::Dense, 0, &reordered, theme, &pack);
    assert!(alternative.is_none_or(|(variant, _)| variant > 1));
}

#[test]
fn generated_storeys_have_clear_linked_landings_and_persist() {
    use table_core::grid::CellPos;
    let pack = pack();
    let themes = scene_themes_from_ron(THEMES, &pack).unwrap();
    for (id, elevation) in [
        ("tavern_house", 30),
        ("castle", 30),
        ("stone_dungeon", -30),
        ("crypt_cave", -30),
        ("roads_crossings", 0),
    ] {
        let theme = themes.iter().find(|t| t.id == id).unwrap();
        for (w, h, rooms) in [(16, 16, 4), (36, 24, 6)] {
            let grid = GridSize::new(w, h).unwrap();
            let plan = Dungeon::new(
                Options {
                    grid,
                    rooms,
                    seed: 73,
                },
                theme,
                &pack,
            )
            .unwrap();
            let scene = plan.furnish(Density::Dense, 0, theme, &pack);
            assert!(plan.reaches_goals(&scene, &pack));
            if elevation == 0 || w == 16 {
                assert_eq!(scene.floors().len(), 1);
                continue;
            }
            assert_eq!(scene.floors().len(), 2, "{id}");
            assert_eq!(scene.active_floor(), 0);
            assert_eq!(scene.at_floor(1).floor().elevation_ft, elevation);
            assert_ne!(scene.stairs(), []);
            let rerolled = plan.furnish(Density::Dense, 1, theme, &pack);
            assert_eq!(scene.stairs(), rerolled.stairs());
            for stair in scene.stairs() {
                assert_eq!(stair.feet(&scene), 30);
                for end in stair.ends {
                    let level = scene.at_floor(end.floor);
                    assert_eq!(misplaced(&level, &pack.props).as_slice(), []);
                    for y in end.cell.y - 1..=end.cell.y + 1 {
                        let pos = CellPos::new(end.cell.x, y);
                        assert_eq!(
                            level.cell(pos).unwrap().kind,
                            table_core::scene::CellKind::Floor
                        );
                        assert!(level.object_at(pos).is_none());
                        if end.floor == 1 {
                            assert!(!level.fog().is_revealed(grid, pos));
                        }
                    }
                }
            }
            let text = table_core::files::scene_to_ron(&scene).unwrap();
            assert_eq!(table_core::files::scene_from_ron(&text).unwrap(), scene);
        }
    }
}
