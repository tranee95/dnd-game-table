#![allow(clippy::unwrap_used)]
use table_core::{
    calibration::Calibration,
    cell_menu::{Here, Thing, context_menu, thing_menu, things_at},
    demo::demo_tavern,
    effects::EffectKind,
    grid::CellPos,
    menu::{Command, MenuInfo},
    ribbon::ribbon,
    session::Session,
    spells::{PlacedSpell, Point},
    tools::Mode,
    viewport::{ScreenSize, Viewport},
};
fn game() -> Session {
    Session::new(
        demo_tavern(),
        Viewport::new(
            ScreenSize {
                width_px: 1280,
                height_px: 720,
            },
            Calibration::default(),
        ),
    )
}
fn spell(cell: CellPos, spell: usize) -> PlacedSpell {
    PlacedSpell {
        cast_id: None,
        spell,
        cells: vec![cell],
        from: Point::center(cell),
        angle: 0.,
        cast_at: 1.,
    }
}
#[test]
fn ui03_lamp_and_smoke_are_two_targets() {
    let mut s = game();
    let cell = CellPos::new(8, 7);
    let here = Here::default();
    let n = things_at(&s.scene, cell, &here).len();
    s.scene.add_effect(EffectKind::Smoke, cell).unwrap();
    s.scene.add_effect(EffectKind::Lamp, cell).unwrap();
    assert_eq!(things_at(&s.scene, cell, &here).len(), n + 2);
    let rows = context_menu(&s.scene, Some(cell), &here);
    for name in ["Дым", "Лампа"] {
        assert!(rows.iter().any(|r| r.label.contains(name)));
    }
}
#[test]
fn ui03_remove_only_the_latest_spell_under_the_cursor() {
    let mut s = game();
    let p = CellPos::new(8, 7);
    s.spells.extend([spell(p, 2), spell(p, 4)]);
    s.apply(None, Command::RemoveSpellAt(p));
    assert_eq!(s.spells.len(), 1);
    assert_eq!(s.spells[0].spell, 2);
}
#[test]
fn ui03_cell_cannot_clear_all_casts() {
    let p = CellPos::new(8, 7);
    let here = Here {
        spell: Some("Паутина".into()),
        spells: 2,
        ..Here::default()
    };
    assert!(
        !thing_menu(&demo_tavern(), p, Thing::Spell, &here)
            .iter()
            .any(|e| e.command == Some(Command::ClearSpells))
    );
}
#[test]
fn ui03_fog_never_changes_the_entire_floor_with_one_click() {
    let mut info = MenuInfo::default();
    info.tools.set_mode(Mode::FogBrush);
    let buttons = ribbon(&info);
    assert!(
        !buttons
            .iter()
            .any(|b| matches!(b.command, Some(Command::RevealAll | Command::HideAll)))
    );
    for name in ["Показать", "Скрыть"] {
        assert!(buttons.iter().any(|b| b.label() == Some(name)));
    }
}
#[test]
fn ui03_spell_size_and_reach_survive_hand() {
    let mut s = game();
    s.apply(None, Command::ArmSpell(0));
    s.apply(None, Command::BrushBigger);
    s.apply(None, Command::TurnProp);
    let armed = s.armed_spell;
    s.apply(None, Command::SetMode(Mode::Hand));
    s.apply(None, s.tools.quick_action(Command::SetMode(Mode::Hand)));
    assert_eq!(s.armed_spell, armed);
}

#[test]
fn ui03_effect_actions_address_one_instance_and_leave_light_levels_alone() {
    use table_core::{game_tools::GameAction as A, scene::Rotation};
    let mut s = game();
    let p = CellPos::new(8, 7);
    let to = CellPos::new(9, 7);
    let ambient = s.scene.ambient;
    let lamp = s.scene.add_effect(EffectKind::Lamp, p).unwrap();
    s.apply(None, Command::ArmEffect(EffectKind::Wind));
    s.apply(None, Command::TurnProp);
    s.apply(None, Command::PlaceEffectAt(p, EffectKind::Wind));
    let wind = s.scene.effect_at(p).unwrap().id;
    assert_eq!(s.scene.effect_at(p).unwrap().rotation, Rotation::R90);
    s.apply(None, Command::Game(A::Turn(wind, true)));
    s.apply(None, Command::Game(A::Move(wind)));
    s.select_at(&[], to);
    assert_eq!(s.scene.effect_at(p).unwrap().id, lamp);
    assert_eq!(s.scene.effect_at(to).unwrap().rotation, Rotation::R180);
    assert_eq!(s.scene.ambient, ambient);
}
#[test]
fn ui03_list_hit_regions_are_bounded_and_scroll_on_small_windows() {
    use table_core::{
        game_tools::GameAction as A,
        palette::{PaletteLayout, PanelHit},
        toolbar::Rect,
    };
    let mut s = game();
    for _ in 0..20 {
        s.scene
            .add_effect(EffectKind::Smoke, CellPos::new(8, 7))
            .unwrap();
    }
    for h in [240., 304., 406., 560., 872.] {
        let side = Rect {
            x: 570.,
            y: 144.,
            w: 340.,
            h,
        };
        for m in [
            Mode::FogRoom,
            Mode::EffectPlace,
            Mode::LightSource,
            Mode::SpellCast,
            Mode::SpellRemove,
        ] {
            s.apply(None, Command::SetMode(m));
            if m == Mode::EffectPlace {
                s.apply(None, Command::Game(A::List(true)));
            }
            let layout = PaletteLayout::place(side, &[], 0, 0).with_game(&s, side, 0);
            if m == Mode::EffectPlace && h < 560. {
                assert!(layout.list_max > 0);
            }
            assert!(!layout.settings.is_empty());
            for (i, f) in layout.settings.iter().enumerate() {
                let r = f.rect;
                assert!(
                    r.y >= layout.minimap.y + layout.minimap.h
                        && r.y + r.h <= side.y + side.h
                        && r.x >= side.x
                        && r.x + r.w <= side.x + side.w
                );
                assert_eq!(
                    layout.at(r.x + 0.5 * r.w, r.y + 0.5 * r.h),
                    Some(PanelHit::Setting(i))
                );
            }
        }
    }
}

#[test]
fn ui03_dismiss_specific_cast_even_when_another_covers_it() {
    use table_core::game_tools::GameAction;
    let mut s = game();
    let p = CellPos::new(8, 7);
    s.spells.extend([spell(p, 2), spell(p, 4)]);
    let dismiss = Command::Game(GameAction::RemoveCast((&s.spells[0]).into()));
    s.apply(None, dismiss);
    s.apply(None, dismiss);
    assert_eq!(s.spells.len(), 1);
    assert_eq!(s.spells[0].spell, 4);
}
#[test]
fn ui03_back_to_catalog_from_removal_restores_placement() {
    use table_core::game_tools::GameAction;
    let mut s = game();
    for (remove, place) in [
        (Mode::LightRemove, Mode::LightSource),
        (Mode::EffectRemove, Mode::EffectPlace),
        (Mode::SpellRemove, Mode::SpellCast),
    ] {
        s.apply(None, Command::SetMode(remove));
        s.apply(None, Command::Game(GameAction::List(true)));
        s.apply(None, Command::Game(GameAction::List(false)));
        assert_eq!(s.tools.mode(), place);
        assert!(!s.tools.on_map);
    }
}

#[test]
fn ui03_hidden_catalog_never_offers_numeric_shortcuts() {
    use table_core::{game_tools::GameAction, palette::PaletteLayout, toolbar::Rect};
    let mut s = game();
    let side = Rect {
        x: 570.,
        y: 144.,
        w: 340.,
        h: 540.,
    };
    s.apply(None, Command::SetMode(Mode::SpellCast));
    let visible = |s: &Session| {
        PaletteLayout::place(side, &[], 14, 0)
            .with_game(s, side, 0)
            .in_sight()
    };
    assert!(!visible(&s).is_empty());
    s.apply(None, Command::Game(GameAction::List(true)));
    assert!(visible(&s).is_empty());
    s.apply(None, Command::SetMode(Mode::LightRemove));
    assert!(visible(&s).is_empty());
}
