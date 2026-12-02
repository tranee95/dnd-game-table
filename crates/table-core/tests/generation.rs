use table_core::generation::{Density, Dungeon, Options, SizeError};
use table_core::grid::GridSize;
use table_core::pack::{TexturePack, generation::scene_themes_from_ron, pack_from_ron};
use table_core::placement::misplaced;

const PACK: &str = include_str!("../../../assets/packs/dndavid/pack.ron");
const THEMES: &str = include_str!("../../../assets/packs/dndavid/scene_themes.ron");

fn pack() -> TexturePack {
    pack_from_ron(PACK).unwrap()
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
        assert_eq!(plan.goals().len(), usize::from(rooms) + 1);
        let sparse = plan.furnish(Density::Sparse, 0, theme, &pack);
        let first = plan.furnish(Density::Dense, 0, theme, &pack);
        let second = plan.furnish(Density::Dense, 1, theme, &pack);
        for scene in [&sparse, &first, &second] {
            scene.validate().unwrap();
            assert!(plan.reaches_goals(scene, &pack));
            assert!(misplaced(scene, &pack.props).is_empty());
            assert!(!scene.lights().is_empty());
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
    let Err(SizeError { suggested, .. }) = Dungeon::new(options, theme, &pack) else {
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
