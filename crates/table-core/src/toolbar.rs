//! The GM window's menu bar and button row: the same commands as the right-click menu,
//! always in sight. What they hold and where each button lies is decided here; the app only
//! draws them.

use crate::edit::{Paint, Tool};
use crate::effects::EffectKind;
use crate::menu::{Command, MenuEntry, MenuInfo, Placing, context_menu};
use crate::scene::Scene;
use crate::spells::{SPELLS, describe};

/// Titles of the menu bar, in order.
pub const MENU_TITLES: [&str; 7] = [
    "Редактор",
    "Карта",
    "Туман",
    "Сцена",
    "Предметы",
    "Эффекты",
    "Заклинания",
];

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

/// The menus of the menu bar, in order: the right-click menu's sections without the
/// actions on a clicked cell, and the effects to place with the left button.
#[must_use]
pub fn menu_bar(scene: &Scene, info: &MenuInfo) -> Vec<BarMenu> {
    let mut menus: Vec<BarMenu> = Vec::new();
    for e in context_menu(scene, None, info) {
        match (e.command, menus.last_mut()) {
            (None, _) => menus.push(BarMenu {
                title: match e.label.as_str() {
                    "Карта на столе" => "Карта".to_owned(),
                    other => other.to_owned(),
                },
                entries: Vec::new(),
            }),
            (Some(_), Some(menu)) => menu.entries.push(e),
            (Some(_), None) => {}
        }
    }
    if let (Some(name), Some(props)) = (
        &info.prop_name,
        menus.iter_mut().find(|m| m.title == "Предметы"),
    ) {
        let label = mark(
            info.placing == Some(Placing::Prop),
            &format!("Ставить «{name}» левой кнопкой"),
        );
        props.entries.insert(0, entry(label, Command::ArmProp));
    }
    menus.push(BarMenu {
        title: "Эффекты".to_owned(),
        entries: EffectKind::ALL
            .into_iter()
            .map(|kind| {
                let armed = info.placing == Some(Placing::Effect(kind));
                let label = mark(armed, &format!("Ставить «{}» левой кнопкой", kind.name()));
                entry(label, Command::ArmEffect(kind))
            })
            .collect(),
    });
    let mut spells = crate::menu::Menu(
        SPELLS
            .iter()
            .enumerate()
            .map(|(i, spell)| {
                let armed = info.placing == Some(Placing::Spell(i));
                let label = format!("«{}»: {}", spell.name, describe(spell.shape, spell.reach));
                entry(mark(armed, &label), Command::ArmSpell(i))
            })
            .collect(),
    );
    if info.spells > 0 {
        spells.spells_off(info.spells);
    }
    menus.push(BarMenu {
        title: "Заклинания".to_owned(),
        entries: spells.0,
    });
    menus
}

/// The way back from the map, in the top-left corner before the menus: it saves the scene
/// and returns to where it was opened from.
#[must_use]
pub fn back_button(info: &MenuInfo) -> Button {
    let to = if info.in_campaign {
        "к кампании"
    } else {
        "в реестр сцен"
    };
    Button {
        label: crate::screens::BACK_LABEL.to_owned(),
        hint: format!("Сохранить сцену и вернуться {to}."),
        command: Command::ToRegistry,
        active: false,
        group: false,
    }
}

/// The buttons that act on the table at once and are never lit.
const TABLE_BUTTONS: [(&str, &str, Command, bool, bool); 4] = [
    (
        "← Стол",
        "Повернуть карту на столе против часовой. Клавиша <.",
        Command::TurnCounterclockwise,
        false,
        true,
    ),
    (
        "Стол →",
        "Повернуть карту на столе по часовой. Клавиша >.",
        Command::TurnClockwise,
        false,
        false,
    ),
    (
        "Свет",
        "Общий свет: темнота, сумерки, день. Клавиша N.",
        Command::NextLight,
        false,
        true,
    ),
    (
        "Тема",
        "Следующая тема текстур. Клавиша T.",
        Command::NextTheme,
        false,
        false,
    ),
];

/// The curtain's button, lit while the table is closed.
const fn curtain_row(closed: bool) -> (&'static str, &'static str, Command, bool, bool) {
    (
        "Шторка",
        "Стол становится чёрным, игроки не видят карту; ещё раз открывает. Клавиша Пробел.",
        Command::ToggleCurtain,
        closed,
        true,
    )
}

/// The button row: what the left button does, drawing tools and materials, and the table.
#[must_use]
pub fn toolbar(info: &MenuInfo) -> Vec<Button> {
    let fog = !info.editing && info.placing.is_none();
    let draw = info.editing && info.placing.is_none();
    let tool = |t: Tool| draw && info.tool == t;
    let paint = |p: Paint| draw && info.paint == p;
    // Label, hint, command, lit, starts a group.
    let rows: [(&str, &str, Command, bool, bool); 11] = [
        (
            "Туман",
            "Левая кнопка открывает туман, с Shift скрывает. Tab переключает.",
            Command::FogMode,
            fog,
            false,
        ),
        (
            "Рисование",
            "Левая кнопка рисует сцену. Tab переключает.",
            Command::DrawMode,
            draw,
            false,
        ),
        (
            "Кисть",
            "Кисть: рисует под курсором. Клавиша B, размер [ и ].",
            Command::SetTool(Tool::Brush),
            tool(Tool::Brush),
            true,
        ),
        (
            "Прямоуг.",
            "Прямоугольник от нажатия до отпускания, у стены пустой внутри. Клавиша U.",
            Command::SetTool(Tool::Rect),
            tool(Tool::Rect),
            false,
        ),
        (
            "Комната",
            "Комната: стены по краю, пол внутри. Клавиша K.",
            Command::SetTool(Tool::Room),
            tool(Tool::Room),
            false,
        ),
        (
            "Линия",
            "Стена по точкам: щёлкайте точки, правая кнопка или Esc — конец. Клавиша L.",
            Command::SetTool(Tool::Line),
            tool(Tool::Line),
            false,
        ),
        (
            "Заливка",
            "Заливка: вся область того же вида. Клавиша F.",
            Command::SetTool(Tool::Fill),
            tool(Tool::Fill),
            false,
        ),
        (
            "Пол",
            "Рисовать пол. Клавиша Z.",
            Command::SetPaint(Paint::Floor),
            paint(Paint::Floor),
            true,
        ),
        (
            "Стена",
            "Рисовать стены. Клавиша X.",
            Command::SetPaint(Paint::Wall),
            paint(Paint::Wall),
            false,
        ),
        (
            "Дверь",
            "Ставить двери. Клавиша C.",
            Command::SetPaint(Paint::Door),
            paint(Paint::Door),
            false,
        ),
        (
            "Пустота",
            "Стирать до пустоты. Клавиша V.",
            Command::SetPaint(Paint::Void),
            paint(Paint::Void),
            false,
        ),
    ];
    rows.into_iter()
        .chain(TABLE_BUTTONS)
        .chain([curtain_row(info.curtain)])
        .map(|(label, hint, command, active, group)| Button {
            label: label.to_owned(),
            hint: hint.to_owned(),
            command,
            active,
            group,
        })
        .collect()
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
    fn contains(&self, x: f32, y: f32) -> bool {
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
                y += BAR_HEIGHT + BAR_SPACING;
            }
            rects.push(Rect {
                x,
                y,
                w,
                h: BAR_HEIGHT,
            });
            x += w;
        }
        Self { rects, top }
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
    use crate::effects::EffectKind;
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
            spells: 0,
            curtain: false,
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
            assert!(m.entries.iter().any(|e| e.command.is_some()), "{}", m.title);
        }
        let got = all(&menus);
        for kind in EffectKind::ALL {
            assert!(got.contains(&Command::ArmEffect(kind)), "{kind:?}");
        }
        assert!(got.contains(&Command::ArmProp));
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
    fn the_armed_effect_is_marked_in_the_menu_bar() {
        let armed = MenuInfo {
            placing: Some(Placing::Effect(EffectKind::Fireplace)),
            ..info()
        };
        let menus = menu_bar(&demo_tavern(), &armed);
        let effects = menus.iter().find(|m| m.title == "Эффекты").unwrap();
        for e in &effects.entries {
            let marked = e.label.starts_with("• ");
            let is_it = e.command == Some(Command::ArmEffect(EffectKind::Fireplace));
            assert_eq!(marked, is_it, "{}", e.label);
        }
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
    fn buttons_switch_modes_tools_materials_and_the_table() {
        let buttons = toolbar(&info());
        let got: Vec<Command> = buttons.iter().map(|b| b.command).collect();
        for c in [
            Command::FogMode,
            Command::DrawMode,
            Command::TurnCounterclockwise,
            Command::TurnClockwise,
            Command::NextLight,
            Command::NextTheme,
        ] {
            assert!(got.contains(&c), "{c:?}");
        }
        for tool in [Tool::Brush, Tool::Rect, Tool::Room, Tool::Line, Tool::Fill] {
            assert!(got.contains(&Command::SetTool(tool)), "{tool:?}");
        }
        for paint in [Paint::Floor, Paint::Wall, Paint::Door, Paint::Void] {
            assert!(got.contains(&Command::SetPaint(paint)), "{paint:?}");
        }
        for b in &buttons {
            assert!(!b.label.is_empty() && !b.hint.is_empty(), "{b:?}");
            assert!(b.label.chars().count() <= 12, "short labels: {}", b.label);
        }
    }

    #[test]
    fn the_buttons_show_what_the_left_button_does_now() {
        let active = |info: &MenuInfo| -> Vec<Command> {
            toolbar(info)
                .into_iter()
                .filter(|b| b.active)
                .map(|b| b.command)
                .collect()
        };
        assert_eq!(active(&info()), [Command::FogMode]);
        let drawing = MenuInfo {
            editing: true,
            tool: Tool::Room,
            paint: Paint::Wall,
            ..info()
        };
        assert_eq!(
            active(&drawing),
            [
                Command::DrawMode,
                Command::SetTool(Tool::Room),
                Command::SetPaint(Paint::Wall)
            ]
        );
        let placing = MenuInfo {
            placing: Some(Placing::Prop),
            ..drawing
        };
        assert!(
            active(&placing).is_empty(),
            "placing is neither fog nor drawing"
        );
    }

    #[test]
    fn the_hint_names_the_key() {
        let buttons = toolbar(&info());
        let room = buttons
            .iter()
            .find(|b| b.command == Command::SetTool(Tool::Room))
            .unwrap();
        assert!(room.hint.contains('K'), "{}", room.hint);
        let line = buttons
            .iter()
            .find(|b| b.command == Command::SetTool(Tool::Line))
            .unwrap();
        assert!(line.hint.contains('L'), "{}", line.hint);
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

    #[test]
    fn the_curtain_button_is_lit_while_the_table_is_closed() {
        let curtain = |info: &MenuInfo| {
            toolbar(info)
                .into_iter()
                .find(|b| b.command == Command::ToggleCurtain)
                .expect("a curtain button")
        };
        let open = curtain(&info());
        assert_eq!(open.label, "Шторка");
        assert!(!open.active);
        assert!(open.group, "it stands apart");
        assert!(open.hint.contains("Пробел"));
        let closed = MenuInfo {
            curtain: true,
            ..info()
        };
        assert!(curtain(&closed).active);
    }
}
