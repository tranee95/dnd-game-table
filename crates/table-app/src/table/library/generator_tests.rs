#![allow(clippy::unwrap_used)]

use super::{Library, PrimaryWindow, Screen, Table, screen_input};
use crate::table::generator::{Action, Layout};
use bevy::input::{keyboard::KeyboardInput, mouse::MouseWheel};
use bevy::prelude::*;
use bevy::window::{FileDragAndDrop, WindowResolution};
use table_core::calibration::Calibration;
use table_core::display::TableMonitor;
use table_core::grid::{CellPos, GridSize};
use table_core::scene::{Scene, ThemeId};
use table_core::screens::{RegistryButton, RegistryMode, header_buttons};
use table_core::session::Session;
use table_core::store::load_registry;
use table_core::viewport::{ScreenSize, Viewport};

fn click(app: &mut App, window: Entity, rect: table_core::registry::TileRect) {
    let world = app.world_mut();
    world
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(
            rect.x + rect.w / 2.0,
            rect.y + rect.h / 2.0,
        )));
    world
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.update();
    let world = app.world_mut();
    let opened_editor = *world.resource::<Screen>() == Screen::Edit;
    let mut mouse = world.resource_mut::<ButtonInput<MouseButton>>();
    if opened_editor {
        assert!(!mouse.pressed(MouseButton::Left));
    }
    mouse.reset(MouseButton::Left);
}

fn control(app: &mut App, window: Entity, action: Action) {
    let world = app.world();
    let gm = world.get::<Window>(window).unwrap();
    let generator = world.resource::<Library>().generator.as_ref().unwrap();
    let layout = Layout::new(gm.width(), gm.height(), generator);
    let rect = layout
        .items
        .into_iter()
        .find(|&(item, _)| item == action)
        .unwrap()
        .1;
    click(app, window, rect);
}

fn setup(root: &std::path::Path) -> (App, Entity, Scene) {
    let mut app = App::new();
    app.add_message::<KeyboardInput>()
        .add_message::<MouseWheel>()
        .add_message::<FileDragAndDrop>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<Assets<Image>>()
        .insert_non_send(crate::table::audio::Preview::default())
        .insert_resource(Screen::Registry)
        .insert_resource(Library::new(root))
        .add_systems(Startup, crate::textures::load_pack)
        .add_systems(Update, screen_input);
    let world = app.world_mut();
    let window = world
        .spawn((
            PrimaryWindow,
            Window {
                resolution: WindowResolution::new(1280, 800),
                ..default()
            },
        ))
        .id();
    let old = Scene::new(
        "Previously shown",
        GridSize::new(12, 10).unwrap(),
        ThemeId(0),
    );
    let viewport = Viewport::new(
        ScreenSize {
            width_px: 1537,
            height_px: 1025,
        },
        Calibration::default(),
    );
    let mut session = Session::new(old.clone(), viewport);
    session.curtain.toggle();
    world.insert_resource(Table {
        window,
        camera: window,
        session,
        map: window,
        map_image: default(),
        gm_map: window,
        gm_image: default(),
        shade: window,
        shade_image: default(),
        fog: window,
        fog_image: default(),
        monitor: TableMonitor::Separate(1),
        monitor_name: "Test TV".to_owned(),
    });
    app.update();
    (app, window, old)
}

fn cells(scene: &Scene) -> Vec<table_core::scene::Cell> {
    let grid = scene.grid();
    (0..grid.rows())
        .flat_map(|y| (0..grid.cols()).map(move |x| scene.cell(CellPos::new(x, y)).unwrap()))
        .collect()
}

#[test]
fn generator_registry_actions_preview_reroll_and_save_with_curtain_closed() {
    let root = tempfile::tempdir().unwrap();
    let (mut app, window, old) = setup(root.path());
    let open = header_buttons(1280.0, RegistryMode::Browse, 0)
        .into_iter()
        .find(|(button, _, _)| *button == RegistryButton::Generate)
        .unwrap()
        .2;
    click(&mut app, window, open);
    control(&mut app, window, Action::TableSize);
    {
        let mut library = app.world_mut().resource_mut::<Library>();
        let state = library.generator.as_mut().unwrap();
        state.seed = "100".to_owned();
        state.rooms = "4".to_owned();
    }
    control(&mut app, window, Action::Preview);
    let draft = |app: &App| {
        app.world()
            .resource::<Library>()
            .generator
            .as_ref()
            .unwrap()
            .draft
            .as_ref()
            .unwrap()
            .scene
            .clone()
    };
    for (i, &(id, _, _)) in crate::table::generator::THEMES.iter().enumerate() {
        control(&mut app, window, Action::Theme(i));
        let state = app
            .world()
            .resource::<Library>()
            .generator
            .as_ref()
            .unwrap();
        assert_eq!(state.selected, i);
        assert_eq!(state.seed, "100");
        assert!(state.draft.is_some(), "{id}");
    }
    control(&mut app, window, Action::Theme(1));
    let first = draft(&app);
    assert_eq!(first.grid(), GridSize::new(24, 16).unwrap());
    control(&mut app, window, Action::Furnish);
    let refurnished = draft(&app);
    assert_eq!(cells(&first), cells(&refurnished));
    assert_eq!(first.lights(), refurnished.lights());
    assert_ne!(first.objects(), refurnished.objects());
    control(&mut app, window, Action::Alternate);
    let alternate = draft(&app);
    assert_ne!(cells(&alternate), cells(&first));
    let dir = app.world().resource::<Library>().dir.clone();
    assert_eq!(load_registry(&dir).0.as_slice(), []);
    assert_eq!(app.world().resource::<Table>().session.scene, old);

    control(&mut app, window, Action::Create);
    let world = app.world();
    assert_eq!(*world.resource::<Screen>(), Screen::Edit);
    assert!(world.resource::<Library>().generator.is_none());
    let table = world.resource::<Table>();
    assert!(table.session.curtain.is_closed());
    assert_eq!(table.session.scene, alternate);
    let saved = load_registry(&dir).0;
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].1, alternate);
}

#[test]
fn compact_generator_exposes_every_shipped_theme_without_overlapping_controls() {
    use crate::table::generator::THEMES;
    use crate::textures::Pack;
    use std::collections::BTreeSet;
    let root = tempfile::tempdir().unwrap();
    let (mut app, window, _) = setup(root.path());
    let open = header_buttons(1280.0, RegistryMode::Browse, 0)
        .into_iter()
        .find(|(button, _, _)| *button == RegistryButton::Generate)
        .unwrap()
        .2;
    click(&mut app, window, open);
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .resolution
        .set(420.0, 448.0);
    app.world_mut()
        .resource_mut::<Library>()
        .generator
        .as_mut()
        .unwrap()
        .seed = "73".to_owned();
    control(&mut app, window, Action::Preview);
    let state = app
        .world()
        .resource::<Library>()
        .generator
        .as_ref()
        .unwrap();
    let layout = Layout::new(420.0, 448.0, state);
    let mut ids = BTreeSet::new();
    let pack = app.world().resource::<Pack>();
    let catalog: BTreeSet<_> = pack.scene_themes.iter().map(|t| t.id.clone()).collect();
    assert_eq!(catalog.len(), 13);
    let mut buttons = Vec::new();
    for (index, &(action, rect)) in layout.items.iter().enumerate() {
        assert!(
            rect.x >= layout.panel.x
                && rect.y >= layout.panel.y
                && rect.x + rect.w <= layout.panel.x + layout.panel.w
                && rect.y + rect.h <= layout.panel.y + layout.panel.h,
            "{action:?} outside panel"
        );
        assert!(
            layout.items[index + 1..]
                .iter()
                .all(|(_, other)| rect.x + rect.w <= other.x
                    || other.x + other.w <= rect.x
                    || rect.y + rect.h <= other.y
                    || other.y + other.h <= rect.y),
            "{action:?} overlaps another control"
        );
        if let Action::Theme(i) = action {
            let id = THEMES[i].0;
            assert!(ids.insert(id.to_owned()));
            let theme = pack
                .scene_themes
                .iter()
                .find(|theme| theme.id == id)
                .unwrap();
            buttons.push((
                action,
                i,
                crate::tr!(&theme.name, &theme.name_en).to_owned(),
            ));
        }
    }
    assert_eq!(ids, catalog);
    for (action, i, name) in buttons {
        control(&mut app, window, action);
        let state = app
            .world()
            .resource::<Library>()
            .generator
            .as_ref()
            .unwrap();
        assert_eq!(state.selected, i);
        assert_eq!(state.draft.as_ref().unwrap().scene.name, name);
    }
}
