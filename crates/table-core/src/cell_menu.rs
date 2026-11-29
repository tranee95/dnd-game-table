//! The short right-click menu: only what can be done to the things in the clicked cell.
//! When the cell holds several things (a barrel on a floor, a note by a door), the menu
//! first asks which one, and then shows that one's actions.

use crate::grid::CellPos;
use crate::light::LightLevel;
use crate::menu::{Command, MenuEntry};
use crate::scene::Scene;

/// Something in a cell the right-click menu acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thing {
    Prop,
    Effect,
    /// A light source with a radius.
    Light,
    Spell,
    Note,
    Door,
    /// The cell's own texture: floor, wall or emptiness.
    Ground,
    /// The cell's own painted light level.
    Zone,
}

/// What the menu needs to know about the clicked cell besides the scene.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Here {
    /// Name of the prop standing in the cell.
    pub prop_name: Option<String>,
    /// Name of a spell covering the cell.
    pub spell: Option<String>,
    /// How many spells are on the map.
    pub spells: usize,
    /// Names of the theme's textures for the cell's kind, the default first.
    pub looks: Vec<String>,
}

/// The things in the cell, in the order the chooser lists them.
#[must_use]
pub fn things_at(_scene: &Scene, _cell: CellPos, _here: &Here) -> Vec<Thing> {
    Vec::new()
}

/// The menu for a right click on `cell` (`None` when the click missed the map).
#[must_use]
pub fn context_menu(_scene: &Scene, _cell: Option<CellPos>, _here: &Here) -> Vec<MenuEntry> {
    Vec::new()
}

/// The actions on one thing in the cell.
#[must_use]
pub fn thing_menu(_scene: &Scene, _cell: CellPos, _thing: Thing, _here: &Here) -> Vec<MenuEntry> {
    Vec::new()
}

#[allow(dead_code)]
fn level_word(level: LightLevel) -> &'static str {
    match level {
        LightLevel::Bright => "освещено",
        LightLevel::Dim => "слабо освещено",
        LightLevel::Dark => "темнота",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::{DEMO_DOOR, demo_tavern};
    use crate::effects::EffectKind;
    use crate::light::LightSource;

    const EMPTY: CellPos = CellPos::new(6, 6);

    fn here() -> Here {
        Here {
            looks: vec!["Доски".into(), "Ковёр".into()],
            ..Here::default()
        }
    }

    fn commands(entries: &[MenuEntry]) -> Vec<Command> {
        entries.iter().filter_map(|e| e.command).collect()
    }

    fn label_of(entries: &[MenuEntry], command: Command) -> String {
        entries
            .iter()
            .find(|e| e.command == Some(command))
            .map_or_else(
                || panic!("no {command:?} in {entries:#?}"),
                |e| e.label.clone(),
            )
    }

    #[test]
    fn a_miss_of_the_map_opens_no_menu() {
        assert_eq!(context_menu(&demo_tavern(), None, &here()), []);
    }

    #[test]
    fn a_bare_floor_shows_only_its_own_actions() {
        let entries = context_menu(&demo_tavern(), Some(EMPTY), &here());
        assert!(entries[0].command.is_none(), "starts with a title");
        assert!(entries[0].label.contains("Пол"), "{:?}", entries[0]);
        let got = commands(&entries);
        assert!(got.contains(&Command::AddNoteAt(EMPTY)));
        assert!(got.contains(&Command::SetLookAt(EMPTY, 1)));
        assert!(got.contains(&Command::EraseCellAt(EMPTY)));
        for gone in [
            Command::ToggleCurtain,
            Command::CellBigger,
            Command::CellSmaller,
            Command::NextTheme,
            Command::SaveScene,
            Command::TurnClockwise,
            Command::PlaceEffectAt(EMPTY, EffectKind::Smoke),
            Command::RevealAt(EMPTY),
        ] {
            assert!(!got.contains(&gone), "{gone:?} should be gone");
        }
    }

    #[test]
    fn the_cell_texture_in_use_is_marked() {
        let scene = demo_tavern();
        let look = scene.cell(EMPTY).unwrap().look;
        let entries = context_menu(&scene, Some(EMPTY), &here());
        assert!(label_of(&entries, Command::SetLookAt(EMPTY, look)).starts_with('•'));
        let other = 1 - look.min(1);
        assert!(!label_of(&entries, Command::SetLookAt(EMPTY, other)).starts_with('•'));
    }

    #[test]
    fn a_prop_on_a_floor_asks_which_of_them() {
        let scene = demo_tavern();
        let cell = scene.objects()[0].pos;
        let at = Here {
            prop_name: Some("Стол".into()),
            ..here()
        };
        let entries = context_menu(&scene, Some(cell), &at);
        assert_eq!(
            commands(&entries),
            [
                Command::MenuFor(cell, Thing::Prop),
                Command::MenuFor(cell, Thing::Ground)
            ]
        );
        assert!(label_of(&entries, Command::MenuFor(cell, Thing::Prop)).contains("Стол"));
        assert!(label_of(&entries, Command::MenuFor(cell, Thing::Ground)).contains("Пол"));
    }

    #[test]
    fn a_prop_turns_both_ways_and_goes_away() {
        let scene = demo_tavern();
        let cell = scene.objects()[0].pos;
        let entries = thing_menu(&scene, cell, Thing::Prop, &here());
        assert_eq!(
            commands(&entries),
            [
                Command::TurnPropAt {
                    cell,
                    clockwise: true
                },
                Command::TurnPropAt {
                    cell,
                    clockwise: false
                },
                Command::RemovePropAt(cell),
            ]
        );
    }

    #[test]
    fn an_effect_turns_and_goes_away() {
        let mut scene = demo_tavern();
        scene.add_effect(EffectKind::Fireplace, EMPTY).unwrap();
        let entries = context_menu(&scene, Some(EMPTY), &here());
        let choose = label_of(&entries, Command::MenuFor(EMPTY, Thing::Effect));
        assert!(choose.contains("Камин"), "{choose}");
        let got = commands(&thing_menu(&scene, EMPTY, Thing::Effect, &here()));
        assert!(got.contains(&Command::TurnEffectAt {
            cell: EMPTY,
            clockwise: true
        }));
        assert!(got.contains(&Command::RemoveEffectAt(EMPTY)));
    }

    #[test]
    fn a_door_opens_and_turns_secret() {
        let mut scene = demo_tavern();
        let entries = context_menu(&scene, Some(DEMO_DOOR), &here());
        assert!(entries[0].label.contains("Дверь"), "{:?}", entries[0]);
        assert_eq!(
            label_of(&entries, Command::ToggleDoor(DEMO_DOOR)),
            "Открыть дверь"
        );
        assert_eq!(
            label_of(&entries, Command::ToggleSecretDoor(DEMO_DOOR)),
            "Сделать тайной (стол видит стену)"
        );
        crate::edit::place_door(&mut scene, DEMO_DOOR, true);
        let entries = context_menu(&scene, Some(DEMO_DOOR), &here());
        assert!(
            entries[0].label.contains("Тайная дверь"),
            "{:?}",
            entries[0]
        );
        assert_eq!(
            label_of(&entries, Command::ToggleSecretDoor(DEMO_DOOR)),
            "Сделать обычной"
        );
    }

    #[test]
    fn a_light_source_can_be_taken_away() {
        let mut scene = demo_tavern();
        scene
            .add_light(LightSource {
                pos: EMPTY,
                bright_ft: 20,
                dim_ft: 20,
            })
            .unwrap();
        assert!(things_at(&scene, EMPTY, &here()).contains(&Thing::Light));
        let got = commands(&thing_menu(&scene, EMPTY, Thing::Light, &here()));
        assert_eq!(got, [Command::RemoveLightAt(EMPTY)]);
    }

    #[test]
    fn a_light_zone_changes_level_or_goes_away() {
        let mut scene = demo_tavern();
        scene.set_light_zone(EMPTY, Some(LightLevel::Dark));
        let entries = context_menu(&scene, Some(EMPTY), &here());
        let choose = label_of(&entries, Command::MenuFor(EMPTY, Thing::Zone));
        assert!(choose.contains("темнота"), "{choose}");
        let got = commands(&thing_menu(&scene, EMPTY, Thing::Zone, &here()));
        assert_eq!(
            got,
            [
                Command::SetZoneAt(EMPTY, Some(LightLevel::Bright)),
                Command::SetZoneAt(EMPTY, Some(LightLevel::Dim)),
                Command::SetZoneAt(EMPTY, None),
            ]
        );
    }

    #[test]
    fn a_spell_over_the_cell_comes_off_alone_or_with_the_rest() {
        let scene = demo_tavern();
        let at = Here {
            spell: Some("Огненный шар".into()),
            spells: 2,
            ..here()
        };
        let entries = context_menu(&scene, Some(EMPTY), &at);
        let choose = label_of(&entries, Command::MenuFor(EMPTY, Thing::Spell));
        assert!(choose.contains("Огненный шар"), "{choose}");
        let entries = thing_menu(&scene, EMPTY, Thing::Spell, &at);
        assert_eq!(
            commands(&entries),
            [Command::RemoveSpellAt(EMPTY), Command::ClearSpells]
        );
        assert!(label_of(&entries, Command::ClearSpells).contains('2'));
    }

    #[test]
    fn a_note_is_edited_or_removed_and_the_floor_offers_no_second_one() {
        let mut scene = demo_tavern();
        scene.add_note(EMPTY, "Под половицей кошель").unwrap();
        let entries = context_menu(&scene, Some(EMPTY), &here());
        let choose = label_of(&entries, Command::MenuFor(EMPTY, Thing::Note));
        assert!(choose.contains("Под половицей"), "{choose}");
        let got = commands(&thing_menu(&scene, EMPTY, Thing::Note, &here()));
        assert_eq!(
            got,
            [Command::EditNoteAt(EMPTY), Command::RemoveNoteAt(EMPTY)]
        );
        let ground = commands(&thing_menu(&scene, EMPTY, Thing::Ground, &here()));
        assert!(!ground.contains(&Command::AddNoteAt(EMPTY)));
    }

    #[test]
    fn a_wall_and_emptiness_are_named_and_emptiness_is_not_wiped() {
        let scene = demo_tavern();
        let wall = CellPos::new(0, 0);
        let entries = context_menu(&scene, Some(wall), &here());
        assert!(entries[0].label.contains("Стена"), "{:?}", entries[0]);
        let mut scene = demo_tavern();
        scene
            .set_cell(EMPTY, crate::scene::Cell::default())
            .unwrap();
        let entries = context_menu(&scene, Some(EMPTY), &Here::default());
        assert!(entries[0].label.contains("Пустота"), "{:?}", entries[0]);
        let got = commands(&entries);
        assert!(!got.contains(&Command::EraseCellAt(EMPTY)));
        assert!(got.contains(&Command::AddNoteAt(EMPTY)));
    }

    #[test]
    fn the_chooser_lists_things_on_top_before_the_ground() {
        let mut scene = demo_tavern();
        scene.add_effect(EffectKind::Smoke, EMPTY).unwrap();
        scene.add_note(EMPTY, "Тайник").unwrap();
        let things = things_at(&scene, EMPTY, &here());
        assert_eq!(things, [Thing::Effect, Thing::Note, Thing::Ground]);
    }
}
