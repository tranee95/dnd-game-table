#![allow(clippy::unwrap_used)]

use table_core::light::LightLevel;
use table_core::menu::MenuInfo;
use table_core::pack::pack_from_ron;
use table_core::palette::{Picture, Tab, palette};
use table_core::scene::ThemeId;

#[test]
fn any_scene_can_use_materials_from_every_theme() {
    let pack = pack_from_ron(include_str!("../../../assets/packs/dndavid/pack.ron")).unwrap();
    for tab in [Tab::Terrain, Tab::Walls] {
        let pictures = |theme| {
            palette(tab, &pack, theme, &MenuInfo::default(), 0, LightLevel::Dark)
                .into_iter()
                .map(|tile| tile.picture)
                .collect::<Vec<_>>()
        };
        assert_eq!(pictures(ThemeId(0)), pictures(ThemeId(2)));
        let ids = if tab == Tab::Walls {
            ["wall_sandstone", "wall_grey", "wall_moss"].as_slice()
        } else {
            [
                "wood_warm",
                "cobble",
                "cave_floor",
                "grass",
                "dirt",
                "swamp",
            ]
            .as_slice()
        };
        for id in ids {
            assert!(pictures(ThemeId(0)).contains(&Picture::Material((*id).into())));
        }
    }
}

#[test]
fn painting_uses_the_selected_material_on_cells_from_different_themes() {
    use table_core::edit::{Paint, paint_material};
    use table_core::grid::{CellPos, GridSize};
    use table_core::scene::{Cell, CellKind, Scene};

    let pack = pack_from_ron(include_str!("../../../assets/packs/dndavid/pack.ron")).unwrap();
    let grid = GridSize::new(3, 1).unwrap();
    let mut scene = Scene::new("mixed", grid, ThemeId(0));
    let cells = [CellPos::new(0, 0), CellPos::new(1, 0)];
    scene
        .set_cell(
            cells[1],
            Cell {
                theme: ThemeId(2),
                ..Cell::default()
            },
        )
        .unwrap();
    let (theme, look, _) = pack
        .catalog(CellKind::Floor)
        .into_iter()
        .find(|(_, _, material)| material.id == "stone_tiles")
        .unwrap();
    assert_eq!(
        paint_material(&mut scene, &cells, Paint::Floor, Some(theme), look),
        2
    );
    for pos in cells {
        assert_eq!(
            pack.material_for(scene.cell(pos).unwrap()).id,
            "stone_tiles"
        );
    }
    assert_eq!(scene.cell(CellPos::new(2, 0)).unwrap().theme, ThemeId(0));
}
