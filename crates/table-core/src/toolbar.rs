//! The GM window's menu bar and button row: the same commands as the right-click menu,
//! always in sight. What they hold and where each button lies is decided here; the app only
//! draws them.

use crate::layers::Layer;
use crate::menu::{Command, Menu, MenuEntry, MenuInfo, Placing};
use crate::scene::Scene;
use crate::spells::{SPELLS, describe};

/// Titles of the menu bar, in order.
pub const MENU_TITLES: [&str; 6] = ["Файл", "Карта", "Сцена", "Заклинания", "Заметки", "Вид"];

#[must_use]
pub fn menu_titles() -> [&'static str; 6] {
    match crate::preferences::language() {
        crate::preferences::Language::Russian => MENU_TITLES,
        crate::preferences::Language::English => {
            ["File", "Map", "Scene", "Spells", "Notes", "View"]
        }
    }
}

/// One menu of the menu bar: its title and what drops down under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarMenu {
    pub title: String,
    pub entries: Vec<MenuEntry>,
}

/// A button of the button row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    pub label: String,
    /// Shown while the mouse rests on the button: what it does and its key.
    pub hint: String,
    pub command: Command,
    /// Lit: this is what the left button does now.
    pub active: bool,
    /// Starts a new group, with a wider gap before it.
    pub group: bool,
}

fn mark(on: bool, label: &str) -> String {
    if on {
        format!("• {label}")
    } else {
        format!("   {label}")
    }
}

fn entry(label: String, command: Command) -> MenuEntry {
    MenuEntry {
        label,
        key: "",
        command: Some(command),
    }
}

/// The menus of the menu bar, in order. The map menu includes the fog room commands.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn menu_bar(scene: &Scene, info: &MenuInfo) -> Vec<BarMenu> {
    let [
        file,
        map_title,
        scene_title,
        spells_title,
        notes_title,
        view_title,
    ] = menu_titles();
    let back = if info.in_campaign {
        crate::tr!(
            "Сохранить и вернуться к кампании",
            "Save and return to campaign"
        )
    } else {
        crate::tr!(
            "Сохранить и вернуться в реестр",
            "Save and return to scene library"
        )
    };
    let mut menus: Vec<BarMenu> = vec![BarMenu {
        title: file.to_owned(),
        entries: vec![
            MenuEntry {
                label: crate::tr!("   Сохранить сцену", "   Save scene").to_owned(),
                key: "Ctrl+S",
                command: Some(Command::SaveScene),
            },
            entry(format!("   {back}"), Command::ToRegistry),
        ],
    }];
    let mut map = Menu(Vec::new());
    map.table_section(None, info.curtain);
    map.fog_section(scene, None, info.brush);
    map.0.retain(|entry| entry.command.is_some());
    menus.push(BarMenu {
        title: map_title.to_owned(),
        entries: map.0,
    });
    let mut scene_menu = Menu(Vec::new());
    scene_menu.scene_section(scene, None, info.in_campaign);
    scene_menu.0.push(entry(
        mark(
            scene.auto_expand,
            crate::tr!("Авторасширение сцены", "Auto-expand scene"),
        ),
        Command::ToggleAutoExpand,
    ));
    scene_menu.0.push(entry(
        crate::screens::FloorAction::Rename.title().to_owned(),
        Command::FloorAction(crate::screens::FloorAction::Rename),
    ));
    menus.push(BarMenu {
        title: scene_title.to_owned(),
        entries: scene_menu.0.into_iter().skip(1).collect(),
    });
    let mut spells = Menu(
        SPELLS
            .iter()
            .enumerate()
            .map(|(i, spell)| {
                let armed = info.placing == Some(Placing::Spell(i));
                let label = format!(
                    "«{}»: {}",
                    spell.display_name(),
                    describe(spell.shape, spell.reach)
                );
                entry(mark(armed, &label), Command::ArmSpell(i))
            })
            .collect(),
    );
    if info.spells > 0 {
        spells.spells_off(info.spells);
    }
    menus.push(BarMenu {
        title: spells_title.to_owned(),
        entries: spells.0,
    });
    let notes = if scene.notes().is_empty() {
        vec![MenuEntry {
            label: crate::tr!("В сцене пока нет заметок", "No notes in this scene yet").to_owned(),
            key: "",
            command: None,
        }]
    } else {
        scene
            .notes()
            .iter()
            .map(|note| {
                let title: String = note
                    .text
                    .lines()
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take(36)
                    .collect();
                entry(
                    format!("{} · {title}", crate::layout::cell_name(note.pos)),
                    Command::CenterGmOn(note.pos),
                )
            })
            .collect()
    };
    menus.push(BarMenu {
        title: notes_title.to_owned(),
        entries: notes,
    });
    let mut view = vec![
        entry(
            crate::tr!("Очистить маршрут", "Clear route").to_owned(),
            Command::ClearRoute,
        ),
        MenuEntry {
            label: mark(info.grid, crate::tr!("Сетка", "Grid")),
            key: "G",
            command: Some(Command::ToggleGrid),
        },
        entry(
            mark(info.table_frame, crate::tr!("Рамка стола", "Table frame")),
            Command::ToggleTableFrame,
        ),
        MenuEntry {
            label: crate::tr!("   Приблизить", "   Zoom in").to_owned(),
            key: crate::tr!("колесо", "wheel"),
            command: Some(Command::ZoomIn),
        },
        entry(
            crate::tr!("   Отдалить", "   Zoom out").to_owned(),
            Command::ZoomOut,
        ),
        MenuEntry {
            label: crate::tr!("   Вся карта", "   Fit map").to_owned(),
            key: "Home",
            command: Some(Command::ZoomFit),
        },
    ];
    view.extend(Layer::ALL.into_iter().map(|layer| {
        entry(
            mark(
                info.layers.shows(layer),
                &crate::tr_format!("Слой: {}", "Layer: {}", layer.hint()),
            ),
            Command::ToggleLayer(layer),
        )
    }));
    for action in [
        crate::screens::FloorAction::Preview,
        crate::screens::FloorAction::ToggleContour,
    ] {
        view.push(entry(
            action.title().to_owned(),
            Command::FloorAction(action),
        ));
    }
    menus.push(BarMenu {
        title: view_title.to_owned(),
        entries: view,
    });
    menus
}

#[must_use]
pub fn floor_popup(scene: &Scene, manage: bool) -> Vec<MenuEntry> {
    use crate::screens::FloorAction;
    if manage {
        return [FloorAction::Add, FloorAction::AddBelow, FloorAction::Delete]
            .into_iter()
            .map(|action| MenuEntry {
                label: action.title().to_owned(),
                key: "",
                command: (action != FloorAction::Delete || scene.floors().len() > 1)
                    .then_some(Command::FloorAction(action)),
            })
            .collect();
    }
    let arrow = |above, label: &str| MenuEntry {
        label: label.to_owned(),
        key: "",
        command: scene.adjacent_floor(above).map(Command::SelectFloor),
    };
    let mut items = vec![arrow(true, "↑")];
    let mut floors: Vec<_> = scene.floors().enumerate().collect();
    floors.sort_by_key(|(_, f)| std::cmp::Reverse(f.elevation_ft));
    let mut zero = false;
    let ground = crate::tr!("Нулевой уровень", "Ground level");
    for (index, f) in floors {
        if f.elevation_ft < 0 && !zero {
            items.push(MenuEntry {
                label: ground.to_owned(),
                key: "",
                command: None,
            });
            zero = true;
        }
        let name = if f.elevation_ft == 0 {
            zero = true;
            format!("{} · {ground}", f.name)
        } else {
            f.name.clone()
        };
        items.push(entry(
            mark(index == scene.active_floor(), &name),
            Command::SelectFloor(index),
        ));
    }
    if !zero {
        items.push(MenuEntry {
            label: ground.to_owned(),
            key: "",
            command: None,
        });
    }
    items.push(arrow(false, "↓"));
    items
}

/// What the menu bar shows at its right end: the scene and its size.
#[must_use]
pub fn scene_line(name: &str, cols: u32, rows: u32) -> String {
    crate::tr_format!(
        "Сцена: {name} · {cols}×{rows} клеток",
        "Scene: {name} · {cols}×{rows} cells"
    )
}

/// The way back from the map, in the top-left corner before the menus: it saves the scene
/// and returns to where it was opened from.
#[must_use]
pub fn back_button(info: &MenuInfo) -> Button {
    let to = if info.in_campaign {
        crate::tr!("к кампании", "to the campaign")
    } else {
        crate::tr!("в реестр сцен", "to the scene library")
    };
    Button {
        label: crate::screens::back_label().to_owned(),
        hint: crate::tr_format!(
            "Сохранить сцену и вернуться {to}.",
            "Save the scene and return {to}."
        ),
        command: Command::ToRegistry,
        active: false,
        group: false,
    }
}

/// Height of a bar button, the space between buttons and the wider gap between groups,
/// in logical pixels of the GM window.
pub const BAR_HEIGHT: f32 = 30.0;
pub const BAR_SPACING: f32 = 4.0;
pub const GROUP_GAP: f32 = 14.0;

/// Width of a button that fits its label at this font size.
#[must_use]
pub fn label_width(label: &str, font_px: f32) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let chars = label.chars().count() as f32;
    chars * font_px * 0.6 + 20.0
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    /// The point lies inside: left and top edges count, right and bottom ones do not.
    #[must_use]
    pub fn contains(&self, x: f32, y: f32) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }
}

/// Where each button of a bar lies: left to right, onto a new row when the window is too
/// narrow. Logical pixels, origin at the window's top-left.
#[derive(Debug, Clone, PartialEq)]
pub struct BarLayout {
    rects: Vec<Rect>,
    top: f32,
}

impl BarLayout {
    #[must_use]
    pub fn place(widths: &[f32], groups: &[bool], left: f32, top: f32, max_width: f32) -> Self {
        Self::place_high(widths, groups, left, top, max_width, BAR_HEIGHT)
    }

    /// Like [`BarLayout::place`], with buttons this high.
    #[must_use]
    pub fn place_high(
        widths: &[f32],
        groups: &[bool],
        left: f32,
        top: f32,
        max_width: f32,
        height: f32,
    ) -> Self {
        let mut rects = Vec::with_capacity(widths.len());
        let (mut x, mut y) = (left, top);
        for (i, &w) in widths.iter().enumerate() {
            if i > 0 {
                x += if groups.get(i).copied().unwrap_or(false) {
                    GROUP_GAP
                } else {
                    BAR_SPACING
                };
            }
            if i > 0 && x + w > left + max_width {
                x = left;
                y += height + BAR_SPACING;
            }
            rects.push(Rect { x, y, w, h: height });
            x += w;
        }
        Self { rects, top }
    }

    /// Moves a button to end at `right_edge`, if nothing else on its row is in the way.
    pub fn push_right(&mut self, i: usize, right_edge: f32) {
        let Some(&r) = self.rects.get(i) else {
            return;
        };
        let x = right_edge - r.w;
        let blocked = self
            .rects
            .iter()
            .enumerate()
            .any(|(j, o)| j != i && (o.y - r.y).abs() < 0.5 && o.x + o.w > x && o.x >= r.x);
        if x > r.x && !blocked {
            self.rects[i].x = x;
        }
    }

    /// # Panics
    /// When there is no such button.
    #[must_use]
    pub fn rect(&self, i: usize) -> Rect {
        self.rects[i]
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.rects.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rects.is_empty()
    }

    /// The button under a point.
    #[must_use]
    pub fn at(&self, x: f32, y: f32) -> Option<usize> {
        self.rects.iter().position(|r| r.contains(x, y))
    }

    /// From the top of the first row to the bottom of the last.
    #[must_use]
    pub fn height(&self) -> f32 {
        self.rects
            .iter()
            .map(|r| r.y + r.h)
            .fold(self.top, f32::max)
            - self.top
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_tavern;
    use crate::edit::{Paint, Tool};
    use crate::menu::{Command, MenuInfo};

    fn info() -> MenuInfo {
        MenuInfo {
            prop_name: Some("Бочка".into()),
            brush: 1,
            prop_turn: 0,
            editing: false,
            tool: Tool::Brush,
            paint: Paint::Floor,
            looks: Vec::new(),
            look: 0,
            placing: None,
            in_campaign: false,
            carrying: None,
            layers: crate::layers::Layers::default(),
            grid: false,
            table_frame: false,
            spells: 0,
            curtain: false,
            tools: crate::tools::ToolState::default(),
        }
    }

    fn all(menus: &[BarMenu]) -> Vec<Command> {
        menus
            .iter()
            .flat_map(|m| m.entries.iter().filter_map(|e| e.command))
            .collect()
    }

    #[test]
    fn the_map_goes_back_from_the_top_left_corner() {
        let back = back_button(&info());
        assert_eq!(back.label, crate::screens::BACK_LABEL);
        assert_eq!(back.command, Command::ToRegistry);
        assert!(back.hint.contains("реестр"));
        let campaign = back_button(&MenuInfo {
            in_campaign: true,
            carrying: None,
            ..info()
        });
        assert!(campaign.hint.contains("кампани"));
    }

    #[test]
    fn the_menu_bar_has_every_section_and_nothing_tied_to_a_cell() {
        let menus = menu_bar(&demo_tavern(), &info());
        let titles: Vec<&str> = menus.iter().map(|m| m.title.as_str()).collect();
        assert_eq!(titles, MENU_TITLES);
        for m in &menus {
            assert!(!m.entries.is_empty(), "{}", m.title);
            if m.title != "Заметки" {
                assert!(m.entries.iter().any(|e| e.command.is_some()), "{}", m.title);
            }
        }
        let got = all(&menus);
        assert!(got.contains(&Command::NextLight));
        assert!(got.contains(&Command::TurnClockwise));
        assert!(got.contains(&Command::SaveScene) && got.contains(&Command::ToRegistry));
        assert!(!got.iter().any(|c| matches!(
            c,
            Command::CenterOn(_)
                | Command::RevealAt(_)
                | Command::HideAt(_)
                | Command::PlacePropAt(_)
                | Command::PlaceEffectAt(..)
                | Command::AddNoteAt(_)
                | Command::EditNoteAt(_)
                | Command::RemoveNoteAt(_)
        )));
    }

    #[test]
    fn the_map_menu_keeps_fog_room_controls() {
        let scene = demo_tavern();
        let menus = menu_bar(&scene, &info());
        let map = menus.iter().find(|m| m.title == "Карта").unwrap();
        let areas = scene.fog().areas();
        assert_ne!(areas, []);
        for area in areas {
            assert!(
                map.entries
                    .iter()
                    .any(|entry| { entry.command == Some(Command::ToggleArea(area.id)) })
            );
        }
    }

    #[test]
    fn file_saves_and_goes_back_and_view_holds_grid_zoom_and_layers() {
        let menus = menu_bar(&demo_tavern(), &info());
        let file = &menus[0];
        assert_eq!(file.title, crate::tr!("Файл", "File"));
        let got: Vec<Command> = file.entries.iter().filter_map(|e| e.command).collect();
        assert_eq!(got, [Command::SaveScene, Command::ToRegistry]);
        let is_view = |menu: &&BarMenu| menu.title == crate::tr!("Вид", "View");
        let view = menus.iter().find(is_view).unwrap();
        let got: Vec<Command> = view.entries.iter().filter_map(|e| e.command).collect();
        for c in [
            Command::ToggleGrid,
            Command::ToggleTableFrame,
            Command::ZoomIn,
            Command::ZoomOut,
            Command::ZoomFit,
            Command::ToggleLayer(Layer::Fog),
        ] {
            assert!(got.contains(&c), "{c:?}");
        }
        let grid_on = MenuInfo {
            grid: true,
            ..info()
        };
        let menus = menu_bar(&demo_tavern(), &grid_on);
        let grid = menus
            .iter()
            .find(is_view)
            .unwrap()
            .entries
            .iter()
            .find(|e| e.command == Some(Command::ToggleGrid))
            .unwrap();
        assert!(grid.label.starts_with("• "), "{}", grid.label);
    }

    #[test]
    fn the_scene_line_names_the_scene_and_its_size() {
        assert_eq!(
            scene_line("Таверна", 24, 14),
            "Сцена: Таверна · 24×14 клеток"
        );
    }

    #[test]
    fn notes_menu_points_to_cells_in_the_gm_view() {
        let mut scene = demo_tavern();
        let cell = crate::grid::CellPos::new(2, 3);
        scene.add_note(cell, "Рычаг за алтарём").unwrap();
        let menus = menu_bar(&scene, &info());
        let notes = menus.iter().find(|menu| menu.title == "Заметки").unwrap();
        assert!(notes.entries.iter().any(|item| {
            item.label.contains("Рычаг за алтарём")
                && item.command == Some(Command::CenterGmOn(cell))
        }));
    }

    #[test]
    fn the_spells_menu_arms_every_spell_and_marks_the_armed_one() {
        let menus = menu_bar(&demo_tavern(), &info());
        let spells = menus.iter().find(|m| m.title == "Заклинания").unwrap();
        let armable: Vec<Command> = spells.entries.iter().filter_map(|e| e.command).collect();
        assert_eq!(
            armable,
            (0..crate::spells::SPELLS.len())
                .map(Command::ArmSpell)
                .collect::<Vec<_>>()
        );
        assert!(spells.entries[0].label.contains("Огненный шар"));
        assert!(spells.entries[0].label.contains("20 фт"));
        let armed = MenuInfo {
            placing: Some(Placing::Spell(1)),
            spells: 3,
            ..info()
        };
        let menus = menu_bar(&demo_tavern(), &armed);
        let spells = menus.iter().find(|m| m.title == "Заклинания").unwrap();
        for e in &spells.entries {
            let marked = e.label.starts_with("• ");
            assert_eq!(
                marked,
                e.command == Some(Command::ArmSpell(1)),
                "{}",
                e.label
            );
        }
        assert_eq!(
            spells.entries.last().and_then(|e| e.command),
            Some(Command::ClearSpells)
        );
    }

    #[test]
    fn buttons_lie_left_to_right_and_wrap_inside_the_window() {
        let widths = [80.0, 120.0, 60.0, 200.0];
        let gaps = [false, false, true, false];
        let bar = BarLayout::place(&widths, &gaps, 16.0, 40.0, 400.0);
        let r: Vec<_> = (0..4).map(|i| bar.rect(i)).collect();
        assert_eq!((r[0].x, r[0].y), (16.0, 40.0));
        assert!(r[1].x >= r[0].x + r[0].w, "no overlap");
        assert!(r[2].x > r[1].x + r[1].w + 4.0, "a gap before a new group");
        assert!(r[3].y > r[0].y, "too wide: goes to the next row");
        for x in &r {
            assert!(x.x + x.w <= 16.0 + 400.0);
            assert_eq!(
                bar.at(x.x + x.w / 2.0, x.y + x.h / 2.0),
                Some(r.iter().position(|y| y == x).unwrap())
            );
        }
        assert_eq!(bar.at(5.0, 5.0), None);
        assert!((bar.height() - 2.0 * r[0].h).abs() <= 2.0 * BAR_SPACING + 0.01);
    }

    #[test]
    fn a_label_is_wide_enough_for_its_text() {
        assert!(label_width("Комната", 15.0) > label_width("Пол", 15.0));
        assert!(label_width("Пол", 15.0) >= 3.0 * 7.0);
    }
}
