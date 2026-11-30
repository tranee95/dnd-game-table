use table_core::menu::MenuInfo;
use table_core::pack::pack_from_ron;
use table_core::palette::{Picture, Tab, palette};
use table_core::scene::ThemeId;

#[test]
fn any_scene_can_use_materials_from_every_theme() {
    let pack = pack_from_ron(include_str!("../../../assets/packs/dndavid/pack.ron")).unwrap();
    for tab in [Tab::Terrain, Tab::Walls] {
        let pictures = |theme| {
            palette(tab, &pack, theme, &MenuInfo::default(), 0, Default::default())
                .into_iter()
                .map(|tile| tile.picture)
                .collect::<Vec<_>>()
        };
        assert_eq!(pictures(ThemeId(0)), pictures(ThemeId(2)));
        let ids = if tab == Tab::Walls {
            ["wall_sandstone", "wall_grey", "wall_moss"].as_slice()
        } else {
            ["wood_warm", "cobble", "cave_floor", "grass", "dirt", "swamp"].as_slice()
        };
        for id in ids {
            assert!(pictures(ThemeId(0)).contains(&Picture::Material((*id).into())));
        }
    }
}
