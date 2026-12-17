use std::collections::HashSet;
use std::fs;
use std::path::Path;

use table_core::demo::starter::{PACKS, append_pack, seed_library, starter_scenes};
use table_core::grid::CellPos;
use table_core::pack::{TexturePack, generation::scene_themes_from_catalog, pack_from_ron};
use table_core::placement::misplaced;
use table_core::scene::{CellKind, ThemeId};
use table_core::store::load_registry;

fn catalog() -> (TexturePack, TexturePack) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs");
    let base = fs::read_to_string(root.join("dndavid/pack.ron"))
        .ok()
        .and_then(|text| pack_from_ron(&text).ok())
        .unwrap_or_else(|| panic!("could not load the DnDavid pack"));
    let mut merged = base.clone();
    let mut manifests = Vec::new();
    for folder in PACKS {
        let dir = root.join(folder);
        let pack = fs::read_to_string(dir.join("pack.ron"))
            .ok()
            .and_then(|text| pack_from_ron(&text).ok())
            .unwrap_or_else(|| panic!("could not load {folder}"));
        let assignments = fs::read_to_string(dir.join("scene_themes.ron")).unwrap_or_default();
        for material in &pack.materials {
            let image = fs::read(dir.join("textures").join(&material.file)).unwrap_or_default();
            assert!(image.starts_with(b"\x89PNG\r\n\x1a\n"), "{}", material.file);
            let side = |i| u32::from_be_bytes([image[i], image[i + 1], image[i + 2], image[i + 3]]);
            assert!(pack.check_tile(&material.file, side(16), side(20)).is_ok());
        }
        append_pack(&mut merged, pack.clone()).unwrap_or_else(|error| panic!("{error}"));
        manifests.push((folder, pack, assignments));
    }
    for (folder, pack, assignments) in manifests {
        scene_themes_from_catalog(&assignments, &pack, &merged)
            .unwrap_or_else(|error| panic!("{folder}: {error:?}"));
    }
    (base, merged)
}

#[test]
fn four_new_maps_per_biome_include_playable_linked_floors() {
    let (base, pack) = catalog();
    assert_eq!(
        base.themes.len(),
        3,
        "the starter palette IDs follow these three"
    );
    assert_eq!(&pack.themes[..base.themes.len()], &base.themes);
    let scenes = starter_scenes(&pack).unwrap();
    assert_eq!(scenes.len(), 32);
    assert!(scenes.iter().any(|s| s.adjacent_floor(false).is_some()));
    assert!(scenes.iter().any(|s| s.adjacent_floor(true).is_some()));
    assert_eq!(PACKS.len(), 8);
    let names: HashSet<_> = scenes.iter().map(|scene| &scene.name).collect();
    assert_eq!(names.len(), scenes.len());
    let mut layouts = HashSet::new();
    for (i, biome) in scenes.as_chunks::<4>().0.iter().enumerate() {
        assert!(biome.iter().any(|s| s.floors().len() > 1), "biome {i}");
        let theme = ThemeId(u16::try_from(base.themes.len() + i).unwrap());
        for scene in biome {
            assert_eq!(scene.theme, theme);
            assert_eq!(scene.active_floor(), 0);
            assert_eq!(scene.stairs().len() + 1, scene.floors().len());
            for index in 0..scene.floors().len() {
                let map = scene.at_floor(index);
                assert!(
                    misplaced(&map, &pack.props).is_empty(),
                    "{} floor {index}",
                    scene.name
                );
                assert!(!map.notes().is_empty() && !map.lights().is_empty());
            }
            let saved = table_core::files::scene_to_ron(scene).unwrap();
            assert_eq!(&table_core::files::scene_from_ron(&saved).unwrap(), scene);
            assert!(scene.validate().is_ok());
            let grid = scene.grid();
            let kinds = || {
                (0..grid.rows()).flat_map(move |y| {
                    (0..grid.cols())
                        .filter_map(move |x| scene.cell(CellPos::new(x, y)).map(|cell| cell.kind))
                })
            };
            assert!(kinds().any(|kind| kind == CellKind::Floor));
            assert!(kinds().any(|kind| kind == CellKind::Wall));
            let layout: String = kinds()
                .map(|kind| match kind {
                    CellKind::Floor => 'f',
                    CellKind::Wall => '#',
                    CellKind::Door { .. } => '+',
                    _ => '.',
                })
                .collect();
            assert!(layouts.insert(layout), "duplicate layout: {}", scene.name);
            let props: HashSet<_> = scene.objects().iter().map(|object| &object.prop).collect();
            assert!(
                scene.objects().len() >= 9 && props.len() >= 6,
                "{}",
                scene.name
            );
            assert!(misplaced(scene, &pack.props).is_empty(), "{}", scene.name);
            assert!(scene.fog().areas().len() >= 2, "{}", scene.name);
            assert!(scene.effects().len() >= 2, "{}", scene.name);
            assert!(scene.shown_effects().next().is_none(), "{}", scene.name);
            assert!(
                scene
                    .effects()
                    .iter()
                    .any(|effect| effect.kind.light(effect.pos).is_some())
            );
        }
    }
    for id in ["coast_water", "marsh_water", "volcanic_lava"] {
        assert!(pack.material(id).unwrap().flow, "{id}");
    }
}

#[test]
fn a_fresh_library_gets_the_scenes_only_once() {
    let (_, pack) = catalog();
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("fresh");
    assert!(seed_library(&dir, &pack).unwrap());
    let (scenes, errors) = load_registry(&dir);
    assert!(errors.is_empty());
    assert_eq!(scenes.len(), 32);
    assert!(scenes.iter().all(|(_, scene)| scene.effects().len() >= 2));
    let edited = dir.join(format!("{}.ron", scenes[0].0.file));
    fs::write(&edited, "user data").unwrap();
    assert!(!seed_library(&dir, &pack).unwrap());
    assert_eq!(fs::read_to_string(edited).unwrap(), "user data");
    let existing = temp.path().join("existing");
    fs::create_dir(&existing).unwrap();
    fs::write(existing.join("personal.txt"), "keep").unwrap();
    assert!(seed_library(&existing, &pack).unwrap());
    assert_eq!(load_registry(&existing).0.len(), 32);
    assert_eq!(
        fs::read_to_string(existing.join("personal.txt")).unwrap(),
        "keep"
    );
    fs::remove_file(existing.join(format!("{}.ron", scenes[0].0.file))).unwrap();
    assert!(!seed_library(&existing, &pack).unwrap());
    assert_eq!(load_registry(&existing).0.len(), 31);
}

#[test]
fn missing_object_blocks_only_scenes_using_it() {
    let (_, pack) = catalog();
    let scenes = starter_scenes(&pack).unwrap();
    let id = "chapel_altar";
    let inventory = table_core::pack::SceneResources::new(
        &pack,
        pack.materials.iter().map(|m| m.id.clone()).collect(),
        pack.props
            .iter()
            .filter(|p| p.id != id)
            .map(|p| p.id.clone())
            .collect(),
    );
    assert!(
        scenes
            .iter()
            .any(|s| s.objects().iter().all(|o| o.prop != id))
    );
    for scene in scenes {
        let affected = scene.objects().iter().any(|o| o.prop == id);
        assert_eq!(inventory.missing(&scene).contains(id), affected);
    }
}

#[test]
fn mature_trees_in_the_starter_collection_have_unpaved_planting_ground() {
    let (_, pack) = catalog();
    for scene in starter_scenes(&pack).unwrap() {
        for tree in scene
            .objects()
            .iter()
            .filter(|o| o.prop.starts_with("tree_"))
        {
            let (width, height) = tree.footprint();
            for y in tree.pos.y..tree.pos.y + height {
                for x in tree.pos.x..tree.pos.x + width {
                    let cell = scene.cell(CellPos::new(x, y)).unwrap();
                    assert!(
                        cell.kind == CellKind::Void && !pack.material_for(cell).flow,
                        "{}: {} at ({x}, {y}) on {}",
                        scene.name,
                        tree.prop,
                        pack.material_for(cell).id
                    );
                }
            }
        }
    }
}

#[test]
fn the_woodland_hut_uses_real_boards_and_the_oasis_has_open_water() {
    let (_, pack) = catalog();
    let scenes = starter_scenes(&pack).unwrap();
    let material_at = |cell| pack.material_for(cell).id.as_str();
    let lodge = scenes
        .iter()
        .find(|s| s.objects().iter().any(|o| o.prop == "oak_hatch") && s.theme == ThemeId(7))
        .unwrap();
    assert_eq!(
        material_at(lodge.cell(CellPos::new(18, 7)).unwrap()),
        "wood_warm"
    );
    let oasis = scenes
        .iter()
        .find(|s| s.objects().iter().any(|o| o.prop == "tree_bright") && s.theme == ThemeId(8))
        .unwrap();
    assert!(
        pack.material_for(oasis.cell(CellPos::new(17, 4)).unwrap())
            .flow
    );
}

#[test]
fn floor_symbols_allow_tokens_light_and_spell_areas_to_cross() {
    let (_, pack) = catalog();
    for id in ["stone_rosette", "dragon_inlay", "rune_mosaic", "star_chart"] {
        let prop = pack
            .prop(id)
            .unwrap_or_else(|| panic!("missing floor inlay {id}"));
        assert_eq!(prop.placement, table_core::placement::Placement::Rug);
        assert!(!prop.blocks.movement && !prop.blocks.light && !prop.blocks.areas);
    }
}

#[test]
fn lodge_undergrowth_preserves_established_landmark_ids() {
    let (_, pack) = catalog();
    let scenes = starter_scenes(&pack).unwrap();
    let lodge = scenes
        .iter()
        .find(|s| s.notes().iter().any(|n| n.text.contains("Зарубки")))
        .unwrap();
    assert_eq!(lodge.notes()[0].id.0, 34);
    let added: Vec<_> = lodge.objects().iter().filter(|o| o.id.0 >= 35).collect();
    assert!(added.len() >= 2);
    for plant in added {
        assert!(matches!(
            plant.prop.as_str(),
            "woodland_fern" | "russet_mushrooms"
        ));
        assert!(!plant.blocks.movement && !plant.blocks.light && !plant.blocks.areas);
        assert_eq!(lodge.cell(plant.pos).unwrap().kind, CellKind::Void);
    }
}

#[test]
fn procedural_themes_generate_repeatable_editable_scenes_from_the_merged_catalog() {
    use table_core::generation::{Density, Dungeon, Options};
    use table_core::grid::GridSize;

    let (_, pack) = catalog();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs");
    let mut tested = HashSet::new();
    let mut settlement_layouts = Vec::new();
    for folder in std::iter::once("dndavid").chain(PACKS) {
        let dir = root.join(folder);
        let source = pack_from_ron(&fs::read_to_string(dir.join("pack.ron")).unwrap()).unwrap();
        let manifest = fs::read_to_string(dir.join("scene_themes.ron")).unwrap();
        for theme in scene_themes_from_catalog(&manifest, &source, &pack).unwrap() {
            assert!(tested.insert(theme.id.clone()));
            let materials: HashSet<_> = theme.zones.iter().flat_map(|z| &z.materials).collect();
            let props: HashSet<_> = theme.zones.iter().flat_map(|z| &z.props).collect();
            for (width, height, rooms, seed) in [(13, 10, 1, 71), (36, 24, 6, 73)] {
                let options = Options {
                    grid: GridSize::new(width, height).unwrap(),
                    rooms,
                    seed,
                };
                let generate = || {
                    Dungeon::new(options, &theme, &pack)
                        .unwrap_or_else(|e| panic!("{} {options:?}: {e:?}", theme.id))
                };
                let plan = generate();
                let furnish =
                    |plan: &Dungeon, variant| plan.furnish(Density::Dense, variant, &theme, &pack);
                let first = furnish(&plan, 0);
                let alternate = furnish(&plan, 1);
                if width == 36 && matches!(theme.id.as_str(), "starter_city" | "starter_frost") {
                    let kinds: Vec<_> = (0..height)
                        .flat_map(|y| (0..width).map(move |x| CellPos::new(x, y)))
                        .map(|pos| first.cell(pos).unwrap().kind)
                        .collect();
                    settlement_layouts.push(kinds);
                }
                assert_eq!(first, furnish(&generate(), 0), "{}", theme.id);
                for scene in [&first, &alternate] {
                    assert!(
                        scene.validate().is_ok() && plan.reaches_goals(scene, &pack),
                        "{}",
                        theme.id
                    );
                    let bad = misplaced(scene, &pack.props);
                    assert!(
                        bad.is_empty(),
                        "{} {options:?}: {:?}",
                        theme.id,
                        scene
                            .objects()
                            .iter()
                            .filter(|o| bad.contains(&o.id))
                            .collect::<Vec<_>>()
                    );
                    assert!(
                        scene.objects().iter().all(|p| props.contains(&p.prop)),
                        "{}",
                        theme.id
                    );
                }
                let mut painted = HashSet::new();
                for y in 0..height {
                    for x in 0..width {
                        let pos = CellPos::new(x, y);
                        let cell = first.cell(pos).unwrap();
                        assert_eq!(Some(cell), alternate.cell(pos));
                        let id = &pack.material_for(cell).id;
                        painted.insert(id.as_str());
                        assert!(materials.contains(id), "{} at {pos:?}: {id}", theme.id);
                    }
                }
                if theme.id == "starter_city" && width == 36 {
                    assert!(
                        ["city_street", "city_pavers", "dirt"]
                            .iter()
                            .all(|id| painted.contains(id))
                    );
                }
            }
        }
    }
    assert_eq!(settlement_layouts.len(), 2);
    assert_ne!(settlement_layouts[0], settlement_layouts[1]);
    assert!(tested.contains("castle"));
    assert_eq!(tested.len(), PACKS.len() + 5);
}

#[test]
fn a_fireball_crosses_a_generated_shoreline_in_both_directions() {
    use table_core::generation::{Density, Dungeon, Options};
    use table_core::grid::GridSize;
    use table_core::spells::{Area, Point, SPELLS, covered};

    let (_, pack) = catalog();
    let source =
        pack_from_ron(include_str!("../../../assets/packs/starter-coast/pack.ron")).unwrap();
    let theme = scene_themes_from_catalog(
        include_str!("../../../assets/packs/starter-coast/scene_themes.ron"),
        &source,
        &pack,
    )
    .unwrap()
    .into_iter()
    .find(|theme| theme.id == "starter_coast")
    .unwrap();
    let grid = GridSize::new(36, 24).unwrap();
    let plan = Dungeon::new(
        Options {
            grid,
            rooms: 6,
            seed: 73,
        },
        &theme,
        &pack,
    )
    .unwrap();
    let scene = plan.furnish(Density::Normal, 0, &theme, &pack);
    let material = |pos| pack.material_for(scene.cell(pos).unwrap()).id.as_str();
    let (sand, water) = (0..grid.rows())
        .flat_map(|y| (1..grid.cols()).map(move |x| (CellPos::new(x - 1, y), CellPos::new(x, y))))
        .find(|&(sand, water)| {
            material(sand) == "coast_sand"
                && material(water) == "coast_water"
                && !scene
                    .objects()
                    .iter()
                    .any(|prop| prop.blocks.areas && (prop.covers(sand) || prop.covers(water)))
        })
        .expect("generated coast must contain an unobstructed sand-to-water boundary");

    let fireball = SPELLS
        .iter()
        .find(|spell| spell.name == "Огненный шар")
        .unwrap();
    for (origin, neighbor) in [(sand, water), (water, sand)] {
        let area = Area {
            shape: fireball.shape,
            origin: Point::center(origin),
            angle: 0.0,
            reach: fireball.reach,
        };
        assert!(
            !scene.blocks_at(origin).areas,
            "caster on {}",
            material(origin)
        );
        assert!(
            covered(&scene, &area).contains(&neighbor),
            "{} to {}",
            material(origin),
            material(neighbor)
        );
    }
}

#[test]
fn starter_material_images_are_unique() {
    let packs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/packs");
    let mut seen = std::collections::HashMap::new();
    for folder in std::iter::once("dndavid").chain(PACKS) {
        let root = packs.join(folder);
        let manifest = fs::read_to_string(root.join("pack.ron")).unwrap_or_default();
        let pack = pack_from_ron(&manifest).unwrap_or_else(|e| panic!("{e:?}"));
        for material in pack.materials {
            let path = root.join("textures").join(material.file);
            let bytes = fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            if let Some(previous) = seen.insert(bytes, path.clone()) {
                assert_eq!(path, previous, "duplicate material source image");
            }
        }
    }
}
