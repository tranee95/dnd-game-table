#![allow(clippy::unwrap_used)]
use table_core::{
    calibration::Calibration,
    cell_menu::{Here, context_menu},
    demo::demo_tavern,
    grid::CellPos,
    menu::Command,
    session::Session,
    viewport::{ScreenSize, Viewport},
};
fn game() -> Session {
    Session::new(
        demo_tavern(),
        Viewport::new(
            ScreenSize {
                width_px: 320,
                height_px: 240,
            },
            Calibration::default(),
        ),
    )
}
#[test]
fn ui04_no_delayed_ping_when_the_curtain_opens() {
    let mut s = game();
    let cell = CellPos::new(2, 2);
    s.apply(None, Command::RevealAll);
    s.curtain.close();
    s.apply(None, Command::PointAt(cell));
    assert_eq!(s.visible_pointer(), None);
    s.curtain.toggle();
    assert_eq!(s.visible_pointer(), None);
    s.apply(None, Command::PointAt(cell));
    assert_eq!(s.visible_pointer(), Some(cell));
}
#[test]
fn ui04_panning_cannot_publish_a_rejected_ping() {
    let mut s = game();
    if s.curtain.is_closed() {
        s.curtain.toggle();
    }
    s.apply(None, Command::RevealAll);
    let cell = CellPos::new(21, 11);
    s.apply(None, Command::PointAt(cell));
    assert_eq!(s.visible_pointer(), None);
    s.viewport.center_on(cell, s.scene.grid());
    assert_eq!(s.visible_pointer(), None);
}
#[test]
fn ui04_materials_do_not_crowd_the_first_level() {
    let s = game();
    let at = CellPos::new(8, 7);
    let here = Here {
        looks: vec!["Доски".into(), "Камень".into()],
        ..Here::default()
    };
    let list = context_menu(&s.scene, Some(at), &here);
    assert!(
        list.iter()
            .any(|e| e.label == "Изменить текстуру этой клетки…")
    );
    assert!(
        !list
            .iter()
            .any(|e| matches!(e.command, Some(Command::SetLookAt(..))))
    );
}

#[test]
fn ui04_quick_actions_replace_the_previous_catalog_and_undo_a_whole_leg() {
    use table_core::{palette::PaletteLayout, toolbar::Rect, tools::Mode};
    let mut s = game();
    let side = Rect {
        x: 570.,
        y: 144.,
        w: 340.,
        h: 304.,
    };
    for m in [Mode::Select, Mode::Hand, Mode::Pointer, Mode::Route] {
        s.apply(None, Command::SetMode(m));
        let l = PaletteLayout::place(side, &[], 5, 0).with_game(&s, side, 0);
        assert!(l.hide_materials && !l.settings.is_empty(), "{m:?}");
    }
    s.apply(None, Command::RoutePoint(CellPos::new(4, 6)));
    s.apply(None, Command::RoutePoint(CellPos::new(9, 6)));
    assert!(s.route.len() > 2);
    let l = PaletteLayout::place(side, &[], 0, 0).with_game(&s, side, 0);
    let undo = l
        .settings
        .iter()
        .find(|f| f.text == "Убрать точку")
        .unwrap()
        .command
        .unwrap();
    s.apply(None, undo);
    assert_eq!(s.route, [CellPos::new(4, 6)]);
    assert_eq!(s.route_feet(), 0);
}
#[test]
fn ui04_note_search_changes_only_the_gm_floor() {
    use table_core::search::{Scope, matches, notes};
    let mut s = game();
    let first = s.table_floor();
    s.try_insert_floor("Подвал", false, |_| Ok::<_, ()>(()))
        .unwrap();
    let cellar = s.scene.active_floor();
    s.scene.add_note(CellPos::new(7, 7), "Секрет мёда").unwrap();
    s.select_floor(first);
    assert_eq!(
        matches(&notes(&s.scene, Scope::Floor), "секрет меда"),
        [] as [usize; 0]
    );
    let all = notes(&s.scene, Scope::Scene);
    let ids = matches(&all, "h8 МЕДА");
    assert_eq!(ids.len(), 1);
    for &cmd in &all[ids[0]].commands {
        s.apply(None, cmd);
    }
    assert_eq!(s.scene.active_floor(), cellar);
    assert_eq!(s.table_floor(), first);
}
#[test]
fn ui04_white_and_gold_frame_directions_follow_quarter_turns() {
    use table_core::{palette::mini::direction, toolbar::Rect};
    let r = Rect {
        x: 10.,
        y: 20.,
        w: 80.,
        h: 50.,
    };
    assert_eq!(
        [0, 1, 2, 3].map(|i| direction(r, i)),
        [(50., 20.), (10., 45.), (50., 70.), (90., 45.)]
    );
}

#[test]
fn ui04_context_prioritizes_active_layer_even_with_stacked_effects() {
    use table_core::{
        cell_menu::{Thing, things_at},
        effects::EffectKind,
        tools::ToolKind,
    };
    let mut s = game();
    let p = CellPos::new(8, 7);
    let lamp = s.scene.add_effect(EffectKind::Lamp, p).unwrap();
    let smoke = s.scene.add_effect(EffectKind::Smoke, p).unwrap();
    for (tool, id) in [(ToolKind::Light, lamp), (ToolKind::Effects, smoke)] {
        let here = Here {
            active: Some(tool),
            ..Here::default()
        };
        assert_eq!(things_at(&s.scene, p, &here)[0], Thing::Effect(id));
    }
}
#[test]
fn ui04_legend_mask_is_transparent_over_revealed_cells_only() {
    let mut s = game();
    s.apply(None, Command::HideAll);
    let grid = s.scene.grid();
    s.scene
        .fog_mut()
        .set_revealed(grid, CellPos::new(0, 0), true);
    let mask = table_core::palette::mini::fog_mask(&s.scene);
    assert_eq!(mask.pixels[3], 0);
    assert!(mask.pixels.last().unwrap() > &0);
}

#[test]
fn ui04_opening_respects_fog_of_the_floor_visible_below() {
    let mut s = game();
    s.apply(None, Command::HideAll);
    s.try_insert_floor("Верх", true, |_| Ok::<_, ()>(()))
        .unwrap();
    s.apply(None, Command::ShowFloor);
    s.apply(None, Command::RevealAll);
    if s.curtain.is_closed() {
        s.curtain.toggle();
    }
    let cell = CellPos::new(0, 0);
    assert!(!table_core::render::TavernView::new(&s.scene, s.table_floor()).active_surface(cell));
    s.apply(None, Command::PointAt(cell));
    assert_eq!(s.visible_pointer(), None);
    assert_ne!(table_core::palette::mini::fog_mask(&s.scene).pixels[3], 0);
    let upper = s.scene.active_floor();
    s.select_floor(s.scene.adjacent_floor(false).unwrap());
    s.apply(None, Command::RevealAll);
    s.select_floor(upper);
    assert_eq!(s.visible_pointer(), None);
    s.apply(None, Command::PointAt(cell));
    assert_eq!(s.visible_pointer(), Some(cell));
    assert_eq!(table_core::palette::mini::fog_mask(&s.scene).pixels[3], 0);
}

#[test]
fn ui04_choosing_a_lower_prop_targets_only_that_object() {
    use table_core::{
        cell_menu::{thing_menu, things_at},
        scene::{Blocks, NewObject, Rotation},
    };
    let mut s = game();
    let pos = CellPos::new(2, 2);
    let add = |prop: &str| NewObject {
        prop: prop.into(),
        pos,
        width: 1,
        height: 1,
        rotation: Rotation::R0,
        blocks: Blocks::NONE,
    };
    let rug = s.scene.add_object(add("rug")).unwrap();
    let cup = s.scene.add_object(add("cup")).unwrap();
    let here = Here::default();
    let things = things_at(&s.scene, pos, &here);
    assert!(things.len() >= 3);
    let actions = thing_menu(&s.scene, pos, things[1], &here);
    s.apply(None, actions[1].command.unwrap());
    assert_eq!(s.scene.object_at(pos).unwrap().rotation, Rotation::R0);
    s.apply(None, actions.last().unwrap().command.unwrap());
    assert_eq!(s.scene.object_at(pos).unwrap().id, cup);
    assert!(!s.scene.objects().iter().any(|o| o.id == rug));
}
