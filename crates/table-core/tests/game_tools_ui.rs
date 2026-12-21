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
