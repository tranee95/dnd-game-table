//! The short right-click menu: only what can be done to the things in the clicked cell.
//! When the cell holds several things (a barrel on a floor, a note by a door), the menu
//! first asks which one, and then shows that one's actions.

use crate::grid::CellPos;
use crate::light::LightLevel;
use crate::menu::{Command, MenuEntry};
use crate::scene::{BalconyCell, BalconyEdge, BalconyMark, CellKind, GateSide, ObjectId, Scene};

/// Something in a cell the right-click menu acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thing {
    Cast(crate::game_tools::CastKey),
    Prop(ObjectId),
    Effect(crate::effects::EffectId),
    /// A light source with a radius.
    Light(crate::scene::LightId),
    Spell,
    Note,
    Door,
    /// The cell's own texture: floor, wall or emptiness.
    Ground,
    Textures,
    /// The cell's own painted light level.
    Zone,
}

/// What the menu needs to know about the clicked cell besides the scene.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Here {
    pub active: Option<crate::tools::ToolKind>,
    /// Display names of the objects covering the cell.
    pub props: Vec<(ObjectId, String)>,
    /// Name of a spell covering the cell.
    pub spell: Option<String>,
    pub casts: Vec<(crate::game_tools::CastKey, String)>,
    /// How many spells are on the map.
    pub spells: usize,
    /// Names of the theme's textures for the cell's kind, the default first.
    pub looks: Vec<String>,
}

/// The things in the cell, in the order the chooser lists them.
#[must_use]
pub fn things_at(scene: &Scene, cell: CellPos, here: &Here) -> Vec<Thing> {
    let Some(kind) = scene.cell(cell).map(|c| c.kind) else {
        return Vec::new();
    };
    let mut things = Vec::new();
    things.extend(
        scene
            .objects()
            .iter()
            .rev()
            .filter(|o| o.covers(cell))
            .map(|o| Thing::Prop(o.id)),
    );
    things.extend(
        scene
            .effects()
            .iter()
            .rev()
            .filter(|e| e.pos == cell)
            .map(|e| Thing::Effect(e.id)),
    );
    things.extend(
        scene
            .lights()
            .iter()
            .rev()
            .filter(|l| l.source.pos == cell)
            .map(|l| Thing::Light(l.id)),
    );
    things.extend(here.casts.iter().map(|(key, _)| Thing::Cast(*key)));
    if here.casts.is_empty() && here.spell.is_some() {
        things.push(Thing::Spell);
    }
    if scene.note_at(cell).is_some() {
        things.push(Thing::Note);
    }
    if scene.light_zone(cell).is_some() {
        things.push(Thing::Zone);
    }
    things.push(if kind.opening().is_some() {
        Thing::Door
    } else {
        Thing::Ground
    });
    if let Some(tool) = here.active {
        use crate::tools::ToolKind as T;
        things.sort_by_key(|thing| {
            let group = match thing {
                Thing::Prop(_) => T::Props,
                Thing::Light(_) | Thing::Zone => T::Light,
                Thing::Effect(id)
                    if scene
                        .effects()
                        .iter()
                        .any(|e| e.id == *id && e.kind.light(cell).is_some()) =>
                {
                    T::Light
                }
                Thing::Effect(_) => T::Effects,
                Thing::Cast(_) | Thing::Spell => T::Spells,
                Thing::Door => T::Doors,
                Thing::Ground if kind == CellKind::Wall => T::Walls,
                Thing::Ground | Thing::Textures => T::Terrain,
                Thing::Note => return true,
            };
            tool != group
        });
    }
    things
}

/// The menu for a right click on `cell` (`None` when the click missed the map).
#[must_use]
pub fn context_menu(scene: &Scene, cell: Option<CellPos>, here: &Here) -> Vec<MenuEntry> {
    let Some(cell) = cell else {
        return Vec::new();
    };
    let things = things_at(scene, cell, here);
    let mut entries = match things.as_slice() {
        [] => Vec::new(),
        [one] => thing_menu(scene, cell, *one, here),
        many => {
            let mut menu = vec![title(crate::tr!("Что в клетке?", "What’s in this cell?"))];
            menu.extend(many.iter().map(|&thing| {
                item(
                    name(scene, cell, thing, here),
                    Command::MenuFor(cell, thing),
                )
            }));
            menu
        }
    };
    if !things.is_empty() && scene.floors().len() > 1 {
        entries.push(item(
            crate::tr!("Лестница…", "Stair…"),
            Command::StairMenu(cell),
        ));
        if scene.adjacent_floor(false).is_some() {
            let view = crate::render::TavernView::new(scene, scene.active_floor());
            if !view.active_surface(cell) {
                let floor = view.source_floor(cell);
                if view.roof_at(cell) {
                    use crate::scene::{RoofEdit, RoofMaterial};
                    for (material, name) in [
                        (RoofMaterial::Clay, crate::tr!("Черепица", "Clay tiles")),
                        (RoofMaterial::Slate, crate::tr!("Сланец", "Slate")),
                        (RoofMaterial::Shingle, crate::tr!("Гонт", "Wood shingles")),
                        (RoofMaterial::Rock, crate::tr!("Скала", "Rock")),
                        (RoofMaterial::Earth, crate::tr!("Земля", "Earth")),
                        (RoofMaterial::Grass, crate::tr!("Трава", "Grass")),
                    ] {
                        entries.push(item(
                            name,
                            Command::EditRoof(floor, cell, RoofEdit::Finish(material)),
                        ));
                    }
                    entries.push(item(
                        crate::tr!("Убрать клетку крыши", "Remove roof cell"),
                        Command::EditRoof(floor, cell, crate::scene::RoofEdit::RemoveCell),
                    ));
                    entries.push(item(
                        crate::tr!("Удалить крышу", "Remove roof"),
                        Command::EditRoof(floor, cell, crate::scene::RoofEdit::RemoveRoof),
                    ));
                } else {
                    entries.push(item(
                        crate::tr!("Добавить клетку крыши", "Add roof cell"),
                        Command::EditRoof(floor, cell, crate::scene::RoofEdit::AddCell),
                    ));
                }
            }
            entries.push(item(
                crate::tr!("Балкон…", "Balcony…"),
                Command::BalconyMenu(cell),
            ));
        }
        entries.push(item(
            crate::tr!("Отметить позицию на этаже…", "Mark position on floor…"),
            Command::FloorPosition(cell),
        ));
    }
    entries
}

/// Actions available at this end of a flight in the GM window.
#[must_use]
pub fn stair_menu(
    session: &crate::session::Session,
    cell: CellPos,
    pack: Option<&crate::pack::TexturePack>,
) -> Vec<MenuEntry> {
    let end = session.scene.landing(cell);
    if let Some(stair) = session.scene.stair_at(end) {
        let feet = stair.feet(&session.scene);
        vec![
            item(
                crate::tr!(
                    "На лестнице · остановиться здесь…",
                    "On stairs · stop here…"
                ),
                Command::StairScale(cell, 0),
            ),
            title(&crate::tr_format!(
                "Длина пути: {feet} фт",
                "Flight length: {feet} ft"
            )),
            item(
                crate::tr!("Осмотреть другой конец", "Inspect other landing"),
                Command::InspectStair(cell),
            ),
            item(
                crate::tr!("Маршрут через этот марш", "Route via this flight"),
                Command::TraverseStair(cell),
            ),
            item(
                if stair.open {
                    crate::tr!("Закрыть пролёт для света", "Enclose flight")
                } else {
                    crate::tr!("Открыть пролёт для света", "Open flight to light")
                },
                Command::ToggleStair(cell),
            ),
            item(
                crate::tr!("Длина +5 фт", "Length +5 ft"),
                Command::StairLength(cell, Some(true)),
            ),
            item(
                crate::tr!("Длина −5 фт", "Length −5 ft"),
                Command::StairLength(cell, Some(false)),
            ),
            item(
                crate::tr!("Рассчитать прямой марш", "Calculate straight flight"),
                Command::StairLength(cell, None),
            ),
            item(
                crate::tr!("Удалить лестницу", "Remove stair"),
                Command::RemoveStair(cell),
            ),
        ]
    } else if !crate::route::accessible(&session.scene, pack, end) {
        vec![title(crate::tr!(
            "Площадка недоступна",
            "Landing is blocked"
        ))]
    } else {
        [true, false]
            .into_iter()
            .map(|above| MenuEntry {
                label: if above {
                    crate::tr!("Лестница наверх", "Stairs up")
                } else {
                    crate::tr!("Лестница вниз", "Stairs down")
                }
                .to_owned(),
                key: "",
                command: session
                    .scene
                    .adjacent_floor(above)
                    .map(|_| Command::LinkStair(cell, above)),
            })
            .collect()
    }
}

/// The GM can inspect the same scale from either landing.
#[must_use]
pub fn stair_scale(session: &crate::session::Session, cell: CellPos, feet: u64) -> Vec<MenuEntry> {
    let scene = &session.scene;
    let Some(stair) = scene.stair_at(scene.landing(cell)) else {
        return Vec::new();
    };
    let [low, high] = stair.ascending(scene);
    let length = stair.feet(scene);
    let low = scene
        .floors()
        .nth(low.floor)
        .map_or("", |f| f.name.as_str());
    let high = scene
        .floors()
        .nth(high.floor)
        .map_or("", |f| f.name.as_str());
    let feet = feet.min(length) / 5 * 5;
    let mut rows = vec![title(&format!("{low}  0 — {length}  {high}"))];
    if feet > 0 {
        rows.push(item("−5", Command::StairScale(cell, feet - 5)));
    }
    if session.can_stop_on_stair(stair) {
        rows.push(item(
            crate::tr_format!("Остановиться здесь · {feet} фт", "Stop here · {feet} ft"),
            Command::StopOnStair(cell, feet),
        ));
    }
    if feet < length {
        rows.push(item("+5", Command::StairScale(cell, feet + 5)));
    }
    rows.extend(stair.positions.iter().enumerate().map(|(i, p)| {
        item(
            crate::tr_format!(
                "Продолжить маршрут · {} · {} фт",
                "Continue route · {} · {} ft",
                p.name,
                p.feet
            ),
            Command::ResumeStair(cell, i),
        )
    }));
    rows
}

#[must_use]
pub fn confirm_stair_exit(
    session: &crate::session::Session,
    cell: Option<CellPos>,
) -> Option<MenuEntry> {
    let (i, name) = session.resumed_stair.as_ref()?;
    let measure = session.measured_points().take(session.route.len()).last()?;
    (Some(measure.0) == cell
        && measure.1.floor == session.scene.active_floor()
        && session
            .scene
            .stairs()
            .get(*i)?
            .positions
            .iter()
            .any(|p| &p.name == name))
    .then(|| {
        item(
            crate::tr_format!("Подтвердить выход · {name}", "Confirm exit · {name}"),
            Command::ConfirmStairExit,
        )
    })
}

/// The editor selects one side of the clicked balcony cell before choosing its edge style.
#[must_use]
pub fn balcony_menu(scene: &Scene, cell: CellPos, side: Option<GateSide>) -> Vec<MenuEntry> {
    let mark = scene.balcony().get(&cell).copied().unwrap_or_default();
    let mut entries = vec![title(crate::tr!("Балкон", "Balcony"))];
    if let Some(side) = side {
        let edge = BalconyCell::SIDES
            .into_iter()
            .zip(mark.edges)
            .find_map(|(candidate, edge)| (side == candidate).then_some(edge))
            .flatten();
        for (label, kind, action) in [
            (
                crate::tr!("Открытый край", "Open edge"),
                BalconyEdge::Open,
                BalconyMark::OpenEdge(side),
            ),
            (
                crate::tr!("Перила", "Railing"),
                BalconyEdge::Railing,
                BalconyMark::Railing(side),
            ),
            (
                crate::tr!("Проём", "Opening"),
                BalconyEdge::Opening,
                BalconyMark::Opening(side),
            ),
        ] {
            let selected = edge == Some(kind);
            entries.push(item(
                if selected {
                    format!("✓ {label}")
                } else {
                    label.to_owned()
                },
                Command::SetBalcony(cell, action, !selected),
            ));
        }
        entries.push(item(
            crate::tr!("Назад", "Back"),
            Command::BalconyMenu(cell),
        ));
    } else {
        let deck = if mark.deck {
            crate::tr!("Убрать отметку настила", "Unmark decking")
        } else {
            crate::tr!("Отметить настил", "Mark decking")
        };
        entries.push(item(
            deck,
            Command::SetBalcony(cell, BalconyMark::Deck, !mark.deck),
        ));
        let opening = if mark.opening {
            crate::tr!("Убрать проём в перекрытии", "Remove floor opening")
        } else {
            crate::tr!("Проём в перекрытии", "Opening in the floor")
        };
        entries.push(item(
            opening,
            Command::SetBalcony(cell, BalconyMark::FloorOpening, !mark.opening),
        ));
        for (side, name) in [
            (GateSide::North, crate::tr!("Северный край…", "North edge…")),
            (GateSide::East, crate::tr!("Восточный край…", "East edge…")),
            (GateSide::South, crate::tr!("Южный край…", "South edge…")),
            (GateSide::West, crate::tr!("Западный край…", "West edge…")),
        ] {
            entries.push(item(name, Command::BalconySide(cell, side)));
        }
    }
    entries
}

/// The actions on one thing in the cell.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn thing_menu(scene: &Scene, cell: CellPos, thing: Thing, here: &Here) -> Vec<MenuEntry> {
    let mut menu = vec![title(&name(scene, cell, thing, here))];
    match thing {
        Thing::Prop(id) => {
            turns(&mut menu, |clockwise| Command::TurnObject(id, clockwise));
            menu.push(item(
                crate::tr!("Убрать предмет", "Remove prop"),
                Command::RemoveObject(id),
            ));
        }
        Thing::Effect(id) => {
            use crate::game_tools::GameAction as A;
            turns(&mut menu, |clockwise| Command::Game(A::Turn(id, clockwise)));
            menu.push(item(
                crate::tr!("Перенести", "Move"),
                Command::Game(A::Move(id)),
            ));
            menu.push(item(
                crate::tr_format!("Убрать: {}", "Remove: {}", name(scene, cell, thing, here)),
                Command::Game(A::Remove(id)),
            ));
        }
        Thing::Light(id) => {
            use crate::game_tools::GameAction as A;
            menu.push(item(
                crate::tr!("Перенести", "Move"),
                Command::Game(A::MoveLight(id)),
            ));
            menu.push(item(
                crate::tr_format!(
                    "Убрать: {}",
                    "Remove: {}",
                    crate::game_tools::light_name(id)
                ),
                Command::Game(A::RemoveLight(id)),
            ));
        }
        Thing::Spell | Thing::Cast(_) => {
            let command = if let Thing::Cast(key) = thing {
                Command::Game(crate::game_tools::GameAction::RemoveCast(key))
            } else {
                Command::RemoveSpellAt(cell)
            };
            menu.push(item(
                crate::tr!("Убрать это заклинание", "Remove this spell"),
                command,
            ));
        }
        Thing::Note => {
            menu.push(item(
                crate::tr!("Изменить заметку…", "Edit note…"),
                Command::EditNoteAt(cell),
            ));
            menu.push(item(
                crate::tr!("Удалить заметку", "Delete note"),
                Command::RemoveNoteAt(cell),
            ));
        }
        Thing::Zone => {
            let now = scene.light_zone(cell);
            for level in [LightLevel::Bright, LightLevel::Dim, LightLevel::Dark] {
                if now != Some(level) {
                    menu.push(item(
                        crate::tr_format!("Сделать: {}", "Set to {}", level_word(level)),
                        Command::SetZoneAt(cell, Some(level)),
                    ));
                }
            }
            menu.push(item(
                crate::tr!("Убрать зону света", "Remove light zone"),
                Command::SetZoneAt(cell, None),
            ));
        }
        Thing::Door => {
            let kind = scene.cell(cell).map_or(CellKind::default(), |c| c.kind);
            let toggle = match kind {
                CellKind::Gate { open: true } | CellKind::GateLeaf { open: true, .. } => {
                    crate::tr!("Закрыть ворота", "Close gate")
                }
                CellKind::Gate { open: false } | CellKind::GateLeaf { open: false, .. } => {
                    crate::tr!("Открыть ворота", "Open gate")
                }
                CellKind::Door { open: true, .. } => crate::tr!("Закрыть дверь", "Close door"),
                _ => crate::tr!("Открыть дверь", "Open door"),
            };
            let mut toggle = item(toggle, Command::ToggleDoor(cell));
            toggle.key = "D";
            menu.push(toggle);
            if let CellKind::Door { secret, .. } = kind {
                let secret = if secret {
                    crate::tr!("Сделать обычной", "Make door visible")
                } else {
                    crate::tr!(
                        "Сделать тайной (стол видит стену)",
                        "Make secret (players see a wall)"
                    )
                };
                menu.push(item(secret, Command::ToggleSecretDoor(cell)));
            }
            ground_actions(&mut menu, scene, cell, here);
        }
        Thing::Textures => {
            if let Some(at) = scene.cell(cell) {
                for (i, look) in (0..=u8::MAX).zip(&here.looks) {
                    let mark = if i == at.look { "•" } else { " " };
                    menu.push(item(format!("{mark} {look}"), Command::SetLookAt(cell, i)));
                }
            }
        }
        Thing::Ground => ground_actions(&mut menu, scene, cell, here),
    }
    menu
}

/// Textures of the cell, a note and wiping: what any cell offers by itself.
fn ground_actions(menu: &mut Vec<MenuEntry>, scene: &Scene, cell: CellPos, here: &Here) {
    let Some(at) = scene.cell(cell) else {
        return;
    };
    if at.kind == CellKind::Wall {
        menu.push(item(
            crate::tr!("Сделать пролом", "Breach wall"),
            Command::BreachWallAt(cell),
        ));
    }
    if here.looks.len() > 1 {
        menu.push(item(
            name(scene, cell, Thing::Textures, here),
            Command::MenuFor(cell, Thing::Textures),
        ));
    }
    if scene.note_at(cell).is_none() {
        menu.push(item(
            crate::tr!("Заметка мастера сюда…", "Add a GM note here…"),
            Command::AddNoteAt(cell),
        ));
    }
    if at.kind != CellKind::Void {
        menu.push(item(
            crate::tr!("Стереть клетку", "Erase cell"),
            Command::EraseCellAt(cell),
        ));
    }
}

/// Turning both ways, by the command for one way.
fn turns(menu: &mut Vec<MenuEntry>, command: impl Fn(bool) -> Command) {
    for (clockwise, way) in [
        (true, crate::tr!("по часовой", "clockwise")),
        (false, crate::tr!("против часовой", "counterclockwise")),
    ] {
        menu.push(item(
            crate::tr_format!("Повернуть {way}", "Rotate {way}"),
            command(clockwise),
        ));
    }
}

/// How the menu calls the thing: its kind and, where it has one, its name.
fn name(scene: &Scene, cell: CellPos, thing: Thing, here: &Here) -> String {
    match thing {
        Thing::Textures => crate::tr!(
            "Изменить текстуру этой клетки…",
            "Change this cell’s texture…"
        )
        .into(),
        Thing::Prop(id) => match here.props.iter().find(|(key, _)| *key == id) {
            Some((_, prop)) => crate::tr_format!("Предмет «{prop}»", "Prop “{prop}”"),
            None => crate::tr!("Предмет", "Prop").to_owned(),
        },
        Thing::Effect(id) => scene.effects().iter().find(|e| e.id == id).map_or_else(
            || crate::tr!("Эффект", "Effect").to_owned(),
            |e| {
                if e.kind.light(cell).is_some() {
                    crate::tr_format!("Свет «{}»", "Light “{}”", e.kind.name())
                } else {
                    crate::tr_format!("Эффект «{}»", "Effect “{}”", e.kind.name())
                }
            },
        ),
        Thing::Light(id) => crate::game_tools::light_name(id),
        Thing::Cast(key) => here
            .casts
            .iter()
            .find(|(k, _)| *k == key)
            .map_or_else(String::new, |(_, name)| {
                crate::tr_format!("Заклинание «{name}»", "Spell “{name}”")
            }),
        Thing::Spell => crate::tr_format!(
            "Заклинание «{}»",
            "Spell “{}”",
            here.spell.as_deref().unwrap_or("")
        ),
        Thing::Note => {
            let text: String = scene
                .note_at(cell)
                .map(|n| n.text.chars().take(30).collect())
                .unwrap_or_default();
            crate::tr_format!("Заметка «{text}»", "Note “{text}”")
        }
        Thing::Zone => crate::tr_format!(
            "Зона света: {}",
            "Light zone: {}",
            scene.light_zone(cell).map_or("", level_word)
        ),
        Thing::Door => match scene.cell(cell).map(|c| c.kind) {
            Some(CellKind::Door { secret: true, .. }) => {
                crate::tr!("Тайная дверь", "Secret door").to_owned()
            }
            Some(CellKind::Gate { .. } | CellKind::GateLeaf { .. }) => {
                crate::tr!("Ворота", "Gate").to_owned()
            }
            _ => crate::tr!("Дверь", "Door").to_owned(),
        },
        Thing::Ground => match scene.cell(cell).map(|c| c.kind) {
            Some(CellKind::Floor) => crate::tr!("Пол", "Floor").to_owned(),
            Some(CellKind::Wall) => crate::tr!("Стена", "Wall").to_owned(),
            Some(CellKind::Window) => crate::tr!("Окно", "Window").to_owned(),
            Some(CellKind::Breach) => crate::tr!("Пролом", "Breach").to_owned(),
            _ => crate::tr!("Пустота", "Empty cell").to_owned(),
        },
    }
}

fn level_word(level: LightLevel) -> &'static str {
    match level {
        LightLevel::Bright => crate::tr!("освещено", "bright"),
        LightLevel::Dim => crate::tr!("слабо освещено", "dim"),
        LightLevel::Dark => crate::tr!("темнота", "dark"),
    }
}

fn title(label: &str) -> MenuEntry {
    MenuEntry {
        label: label.to_owned(),
        key: "",
        command: None,
    }
}

fn item(label: impl Into<String>, command: Command) -> MenuEntry {
    MenuEntry {
        label: label.into(),
        key: "",
        command: Some(command),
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
        assert!(got.contains(&Command::MenuFor(EMPTY, Thing::Textures)));
        assert!(got.contains(&Command::EraseCellAt(EMPTY)));
        for gone in [
            Command::ToggleCurtain,
            Command::CellBigger,
            Command::CellSmaller,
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
        let entries = thing_menu(&scene, EMPTY, Thing::Textures, &here());
        assert!(label_of(&entries, Command::SetLookAt(EMPTY, look)).starts_with('•'));
        let other = 1 - look.min(1);
        assert!(!label_of(&entries, Command::SetLookAt(EMPTY, other)).starts_with('•'));
    }

    #[test]
    fn a_prop_on_a_floor_asks_which_of_them() {
        let scene = demo_tavern();
        let cell = scene.objects()[0].pos;
        let at = Here {
            props: vec![(scene.objects()[0].id, "Стол".into())],
            ..here()
        };
        let entries = context_menu(&scene, Some(cell), &at);
        assert_eq!(
            commands(&entries),
            [
                Command::MenuFor(cell, Thing::Prop(scene.objects()[0].id)),
                Command::MenuFor(cell, Thing::Ground)
            ]
        );
        assert!(
            label_of(
                &entries,
                Command::MenuFor(cell, Thing::Prop(scene.objects()[0].id))
            )
            .contains("Стол")
        );
        assert!(label_of(&entries, Command::MenuFor(cell, Thing::Ground)).contains("Пол"));
    }

    #[test]
    fn a_prop_turns_both_ways_and_goes_away() {
        let scene = demo_tavern();
        let cell = scene.objects()[0].pos;
        let id = scene.objects()[0].id;
        let entries = thing_menu(&scene, cell, Thing::Prop(id), &here());
        assert_eq!(
            commands(&entries),
            [
                Command::TurnObject(id, true),
                Command::TurnObject(id, false),
                Command::RemoveObject(id),
            ]
        );
    }

    #[test]
    fn an_effect_turns_and_goes_away() {
        let mut scene = demo_tavern();
        let id = scene.add_effect(EffectKind::Fireplace, EMPTY).unwrap();
        let entries = context_menu(&scene, Some(EMPTY), &here());
        let choose = label_of(&entries, Command::MenuFor(EMPTY, Thing::Effect(id)));
        assert!(choose.contains("Камин"), "{choose}");
        let got = commands(&thing_menu(&scene, EMPTY, Thing::Effect(id), &here()));
        assert!(
            got.contains(&Command::Game(crate::game_tools::GameAction::Turn(
                id, true
            )))
        );
        assert!(got.contains(&Command::Game(crate::game_tools::GameAction::Remove(id))));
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
        use crate::game_tools::GameAction as A;
        let mut scene = demo_tavern();
        let id = scene
            .add_light(LightSource {
                pos: EMPTY,
                bright_ft: 20,
                dim_ft: 20,
            })
            .unwrap();
        assert!(things_at(&scene, EMPTY, &here()).contains(&Thing::Light(id)));
        let got = commands(&thing_menu(&scene, EMPTY, Thing::Light(id), &here()));
        assert_eq!(
            got,
            [
                Command::Game(A::MoveLight(id)),
                Command::Game(A::RemoveLight(id))
            ]
        );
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
        assert_eq!(commands(&entries), [Command::RemoveSpellAt(EMPTY)]);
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
        let id = scene.add_effect(EffectKind::Smoke, EMPTY).unwrap();
        scene.add_note(EMPTY, "Тайник").unwrap();
        let things = things_at(&scene, EMPTY, &here());
        assert_eq!(things, [Thing::Effect(id), Thing::Note, Thing::Ground]);
    }
}
