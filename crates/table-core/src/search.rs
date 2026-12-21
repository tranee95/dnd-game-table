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
}

#[must_use]
pub fn catalog(info: &MenuInfo, pack: Option<&TexturePack>, theme: ThemeId) -> Vec<Choice> {
    let mut choices = Vec::new();
    for tool in ToolKind::ALL {
        let title = match tool {
            ToolKind::Terrain => crate::tr!("Поверхности", "Surfaces"),
            ToolKind::Walls => crate::tr!("Стены и проёмы", "Walls and openings"),
            ToolKind::Props => crate::tr!("Объекты и растительность", "Objects and vegetation"),
            ToolKind::Effects => crate::tr!("Эффекты окружения", "Environment effects"),
            _ => tool.name(),
        };
        if tool != ToolKind::Select {
            choices.push(Choice {
                title: title.into(),
                group: tool.key().into(),
                commands: vec![Command::SetToolKind(tool)],
            });
        }
        for &mode in tool.modes() {
            choices.push(Choice {
                title: mode.name().into(),
                group: if tool == ToolKind::Select {
                    crate::tr!("Быстрые инструменты", "Quick tools")
                } else {
                    title
                }
                .into(),
                commands: vec![Command::SetMode(mode)],
            });
        }
    }
    let mut standard = info.clone();
    standard.tools.set_mode(Mode::WallFreehand);
    for tab in Tab::ALL {
        let tiles = if tab == Tab::Spells {
            crate::palette::game::spells(info)
        } else if let Some(pack) = pack {
            palette(tab, pack, theme, &standard, 0)
        } else {
            continue;
        };
        for tile in tiles {
            if choices
                .iter()
                .any(|c| c.title == tile.name && c.commands == tile.commands)
            {
                continue;
            }
            let mut commands = tile.commands;
            if tab == Tab::Walls {
                commands.insert(0, Command::SetMode(Mode::WallFreehand));
            }
            if tab == Tab::Terrain {
                commands.insert(0, Command::SetMode(Mode::TerrainBrush));
            }
            choices.push(Choice {
                title: tile.name,
                group: if tab == Tab::Spells {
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
            let whole = format!("{} {}", title, fold(&c.group));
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
