//! GM-only command and note lookup. Each result reuses the ordinary editor commands.
use crate::{
    layout::cell_name,
    menu::{Command, MenuInfo},
    pack::TexturePack,
    palette::{Tab, palette},
    scene::{Scene, ThemeId},
    tools::{Mode, ToolKind},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scope {
    Tools,
    Floor,
    Scene,
}

#[derive(Debug)]
pub struct Choice {
    pub title: String,
    pub group: String,
    pub commands: Vec<Command>,
    /// Stable palette key, independent of the current search, category and page.
    pub tile: Option<String>,
}

fn fog_choice(mode: Mode, hide: bool) -> Choice {
    let title = match (mode, hide) {
        (Mode::FogRoom, true) => crate::tr!("Скрыть комнату", "Hide room"),
        (_, true) => crate::tr!("Скрыть кистью", "Hide with brush"),
        (_, false) => mode.name(),
    };
    Choice {
        title: title.into(),
        group: ToolKind::Fog.name().into(),
        commands: vec![
            Command::SetMode(mode),
            Command::Game(crate::game_tools::GameAction::FogHide(hide)),
        ],
        tile: None,
    }
}

#[must_use]
pub fn catalog(info: &MenuInfo, pack: Option<&TexturePack>, theme: ThemeId) -> Vec<Choice> {
    let mut choices = Vec::new();
    for tool in ToolKind::ALL {
        let section = Command::SetToolKind(tool);
        let title =
            crate::ribbon::RibbonButton::command_label(section).unwrap_or_else(|| tool.name());
        if tool != ToolKind::Select {
            choices.push(Choice {
                title: title.into(),
                group: tool.key().into(),
                commands: vec![info.tools.ribbon_action(section)],
                tile: None,
            });
        }
        for &mode in tool.modes() {
            if tool == ToolKind::Fog {
                for hide in [false, true] {
                    choices.push(fog_choice(mode, hide));
                }
                continue;
            }
            let command = Command::SetMode(mode);
            let label =
                crate::ribbon::RibbonButton::command_label(command).unwrap_or_else(|| mode.name());
            choices.push(Choice {
                title: label.into(),
                group: if tool == ToolKind::Select {
                    crate::tr!("Быстрые инструменты", "Quick tools")
                } else {
                    title
                }
                .into(),
                commands: vec![command],
                tile: None,
            });
        }
    }
    let restore = Command::Construction(crate::construction::WallControl::Restore);
    choices.push(Choice {
        title: crate::ribbon::RibbonButton::command_label(restore)
            .unwrap_or_default()
            .into(),
        group: crate::tr!("Двери и окна", "Doors and windows").into(),
        // Selecting a specific opening resets the toggle before enabling removal.
        commands: vec![
            Command::SetMode(info.tools.mode_of(ToolKind::Doors)),
            restore,
        ],
        tile: None,
    });
    let mut standard = info.clone();
    standard.tools.set_mode(Mode::WallFreehand);
    for tab in Tab::ALL {
        let mut tiles = if tab == Tab::Spells {
            crate::palette::game::spells(info)
        } else if let Some(pack) = pack {
            palette(tab, pack, theme, &standard, 0)
        } else {
            continue;
        };
        if tab == Tab::Walls
            && let Some(pack) = pack
        {
            let mut rails = standard.clone();
            rails.tools.set_mode(Mode::WoodRail);
            tiles.extend(palette(tab, pack, theme, &rails, 0));
        }
        for tile in tiles {
            if let Some(choice) = choices
                .iter_mut()
                .find(|c| c.title == tile.name && c.commands == tile.commands)
            {
                choice.tile = Some(tile.key);
                continue;
            }
            let railing = tile.group == "railing";
            let mut commands = tile.commands;
            if tab == Tab::Walls && !railing {
                commands.insert(0, Command::SetMode(Mode::WallFreehand));
            }
            if tab == Tab::Terrain {
                commands.insert(0, Command::SetMode(Mode::TerrainBrush));
            }
            choices.push(Choice {
                title: tile.name,
                tile: Some(tile.key),
                group: if railing {
                    crate::tr!("Перила", "Railings")
                } else if tab == Tab::Spells {
                    ToolKind::Spells.name()
                } else {
                    tab.name()
                }
                .into(),
                commands,
            });
        }
    }
    choices
}

#[must_use]
pub fn notes(scene: &Scene, scope: Scope) -> Vec<Choice> {
    let mut result = Vec::new();
    for (index, floor) in scene.floors().enumerate() {
        if scope == Scope::Floor && index != scene.active_floor() {
            continue;
        }
        for note in scene.at_floor(index).notes() {
            let mut commands = Vec::new();
            if index != scene.active_floor() {
                commands.push(Command::SelectFloor(index));
            }
            commands.push(Command::CenterGmOn(note.pos));
            result.push(Choice {
                title: format!(
                    "{} · {}",
                    cell_name(note.pos),
                    note.text.split_whitespace().collect::<Vec<_>>().join(" ")
                ),
                group: floor.name.clone(),
                tile: None,
                commands,
            });
        }
    }
    result
}

fn fold(text: &str) -> String {
    text.to_lowercase().replace('ё', "е")
}

#[must_use]
pub fn matches(choices: &[Choice], query: &str) -> Vec<usize> {
    let q = fold(query.trim());
    let mut hits: Vec<_> = choices
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let title = fold(&c.title);
            let alias = match c.commands.as_slice() {
                [Command::SetMode(Mode::StoneRail)] => {
                    crate::tr!("Каменные перила", "Stone railings")
                }
                [Command::SetMode(mode)] if mode.tool() != ToolKind::Fog => mode.name(),
                _ => "",
            };
            let label = match c.commands.as_slice() {
                [cmd]
                | [
                    cmd,
                    Command::Game(crate::game_tools::GameAction::FogHide(_)),
                ] => crate::ribbon::RibbonButton::command_label(*cmd).unwrap_or_default(),
                _ => "",
            };
            let whole = format!(
                "{} {} {} {}",
                title,
                fold(&c.group),
                fold(alias),
                fold(label)
            );
            if !q.split_whitespace().all(|word| whole.contains(word)) {
                return None;
            }
            Some((
                if title == q {
                    0
                } else if title.starts_with(&q) {
                    1
                } else if title.contains(&q) {
                    2
                } else {
                    3
                },
                i,
            ))
        })
        .collect();
    hits.sort_unstable();
    hits.into_iter().map(|(_, i)| i).collect()
}
