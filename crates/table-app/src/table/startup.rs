//! The editor starts receiving input only after the graphical resources and library exist.
use super::{
    Table,
    gm_bar::Icons,
    library::{Library, SCREEN_LAYER},
    living::Art,
    logo::Logo,
    ui_font,
};
use crate::textures::{CatalogDiagnostics, Pack};
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;

#[derive(Resource)]
pub(super) struct Ready;

#[derive(Component)]
pub(super) struct StartupMessage;

pub(super) fn show_loading(mut commands: Commands) {
    commands.spawn((
        StartupMessage,
        Text2d::new(crate::tr!(
            "Подготовка библиотеки и игрового стола…",
            "Preparing the library and player table…"
        )),
        ui_font(20.0),
        Transform::from_xyz(0.0, 0.0, 80.0),
        RenderLayers::layer(SCREEN_LAYER),
    ));
}

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Loaded<'w> {
    catalog: Option<Res<'w, Pack>>,
    diagnostics: Res<'w, CatalogDiagnostics>,
    logo: Option<Res<'w, Logo>>,
    icons: Option<Res<'w, Icons>>,
    art: Option<Res<'w, Art>>,
    library: Res<'w, Library>,
    table: Option<Res<'w, Table>>,
}

pub(super) fn finish(
    mut commands: Commands,
    loaded: Loaded,
    mut label: Single<(Entity, &mut Text2d), With<StartupMessage>>,
) {
    if loaded.catalog.is_none()
        || loaded.logo.is_none()
        || loaded.art.is_none()
        || loaded.icons.is_none()
    {
        let issue = loaded
            .diagnostics
            .0
            .first()
            .map_or("logo / icons / effects", String::as_str);
        let message = crate::tr_format!(
            "Ошибка загрузки ресурсов: {issue}",
            "Resource loading failed: {issue}"
        );
        if label.1.0 != message {
            label.1.0 = message;
        }
        return;
    }
    if loaded.table.is_some() {
        info!(
            scenes = loaded.library.scenes.len(),
            unavailable = loaded.library.unavailable.len(),
            "Editor ready"
        );
        commands.entity(label.0).despawn();
        commands.insert_resource(Ready);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::super::*;
    use table_core::demo::starter::seed_library;
    use table_core::preferences::DisplayId;
    use table_core::screens::TileAction;

    #[test]
    fn registry_open_action_opens_every_installed_map() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = App::new();
        app.init_resource::<Assets<Image>>()
            .init_resource::<settings::Settings>()
            .insert_resource(settings::Displays {
                ids: vec![DisplayId {
                    name: "Test".into(),
                    position: [0, 0],
                    size: [1280, 720],
                }],
                entities: vec![Entity::PLACEHOLDER],
                primary: Some(0),
            })
            .add_systems(Startup, (load_pack, open_table_window));
        app.update();
        let pack = app.world().resource::<Pack>();
        let mut registry = library::Library::new(tmp.path());
        seed_library(&registry.dir, &pack.def).unwrap();
        registry.reload();
        assert_eq!(registry.scenes.len(), 37);
        for (_, scene) in &registry.scenes {
            assert!(
                table_core::placement::misplaced(scene, &pack.def.props).is_empty(),
                "{}",
                scene.name
            );
        }
        app.insert_resource(registry)
            .add_systems(Update, check_registry_actions);
        app.update();
    }

    fn check_registry_actions(
        pack: Res<Pack>,
        mut registry: ResMut<library::Library>,
        mut table: ResMut<Table>,
    ) {
        for omit_altar in [false, true] {
            let props = pack
                .props
                .keys()
                .filter(|id| !omit_altar || id.as_str() != "chapel_altar")
                .cloned()
                .collect();
            registry.resources = Some(table_core::pack::SceneResources::new(
                &pack.def,
                pack.tiles.keys().cloned().collect(),
                props,
            ));
            registry.reload();
            let page = library::page(&registry, Screen::Registry, 1280.0, &[]);
            assert_eq!(page.tiles.len(), registry.scenes.len());
            let mut blocked = 0;
            let cases: Vec<_> = page
                .tiles
                .iter()
                .map(|tile| {
                    let scene = tile.scene.unwrap();
                    let unavailable = omit_altar
                        && (0..scene.floors().len()).any(|i| {
                            scene
                                .at_floor(i)
                                .objects()
                                .iter()
                                .any(|o| o.prop == "chapel_altar")
                        });
                    assert_eq!(tile.about.contains("chapel_altar"), unavailable);
                    (tile.key.clone(), scene.name.clone(), unavailable)
                })
                .collect();
            for (file, name, unavailable) in cases {
                let mut screen = Screen::Registry;
                let mut ctx = library::Ctx {
                    library: &mut registry,
                    table: Some(&mut table),
                    screen: &mut screen,
                };
                library_actions::tile_pressed(&mut ctx, TileAction::Open, &file);
                if unavailable {
                    blocked += 1;
                    assert_eq!(screen, Screen::Registry);
                    assert!(registry.notice.as_deref().unwrap().contains("chapel_altar"));
                } else {
                    assert_eq!(screen, Screen::Edit);
                    assert_eq!(table.session.scene.name, name);
                }
            }
            assert_eq!(blocked > 0, omit_altar);
            assert!(blocked < registry.scenes.len());
        }
    }
}
