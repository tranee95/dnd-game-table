//! The GM ribbon groups the tool selector, modes, tool actions and view controls.

use crate::game_tools::GameAction;
use crate::menu::{Command, MenuInfo};
use crate::toolbar::label_width;
use crate::tools::{MAX_BRUSH, MIN_BRUSH, Mode, ToolKind};

/// Side of a square ribbon button.
pub const RIBBON_BUTTON: f32 = 36.0;
/// Width of the brush slider.
pub const SLIDER_WIDTH: f32 = 72.0;
/// Width of a group's caption, written upwards before it.
pub const CAPTION_WIDTH: f32 = 12.0;
pub const TEXT_FONT: f32 = 14.0;
/// The icon pack the ribbon's pictures come from, from the repository's root.
pub const ICON_PACK: &str = "assets/packs/game-icons";

/// A picture on a ribbon button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Select,
    Hand,
    Brush,
    Rect,
    Room,
    Line,
    Fill,
    Erase,
    Grid,
    TurnLeft,
    TurnRight,
    Eye,
    EyeOff,
    Stack,
    Terrain,
    Walls,
    Props,
    Effects,
    Lamp,
    Fog,
    Spells,
    Door,
    SecretDoor,
    Gate,
    Window,
    WallRemove,
    Stamp,
    Flame,
    Sun,
    Moon,
    Dark,
    Trash,
}

impl Icon {
    pub const ALL: [Self; 32] = [
        Self::Select,
        Self::Hand,
        Self::Brush,
        Self::Rect,
        Self::Room,
        Self::Line,
        Self::Fill,
        Self::Erase,
        Self::Grid,
        Self::TurnLeft,
        Self::TurnRight,
        Self::Eye,
        Self::EyeOff,
        Self::Stack,
        Self::Terrain,
        Self::Walls,
        Self::Props,
        Self::Effects,
        Self::Lamp,
        Self::Fog,
        Self::Spells,
        Self::Door,
        Self::SecretDoor,
        Self::Gate,
        Self::Window,
        Self::WallRemove,
        Self::Stamp,
        Self::Flame,
        Self::Sun,
        Self::Moon,
        Self::Dark,
        Self::Trash,
    ];
}

/// What a ribbon button shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Face {
    /// The group's name, written upwards; not pressed.
    Caption(&'static str),
    Icon(Icon),
    /// The brush size slider, at this many cells across.
    Slider(u32),
    /// Words: the edit and game halves of the switch, the table frame button.
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RibbonButton {
    pub face: Face,
    /// The key that does the same, shown in the button's corner; empty when there is none.
    pub key: &'static str,
    pub hint: String,
    /// `None` for a caption.
    pub command: Option<Command>,
    /// Lit: on, or what the left button does now.
    pub active: bool,
    /// Starts a new group, with a wider gap before it.
    pub group: bool,
    /// Stands at the ribbon's right end.
    pub right: bool,
}

fn button(
    face: Face,
    key: &'static str,
    hint: &str,
    command: Command,
    active: bool,
) -> RibbonButton {
    RibbonButton {
        face,
        key,
        hint: hint.to_owned(),
        command: Some(command),
        active,
        group: false,
        right: false,
    }
}

fn caption(name: &'static str) -> RibbonButton {
    RibbonButton {
        face: Face::Caption(name),
        key: "",
        hint: String::new(),
        command: None,
        active: false,
        group: true,
        right: false,
    }
}

/// The picture of a tool's button.
#[must_use]
pub const fn tool_icon(tool: ToolKind) -> Icon {
    match tool {
        ToolKind::Select => Icon::Select,
        ToolKind::Terrain => Icon::Terrain,
        ToolKind::Walls => Icon::Walls,
        ToolKind::Props => Icon::Props,
        ToolKind::Effects => Icon::Effects,
        ToolKind::Light => Icon::Lamp,
        ToolKind::Fog => Icon::Fog,
        ToolKind::Spells => Icon::Spells,
        ToolKind::Doors => Icon::Door,
    }
}

/// The picture of a mode's button.
#[must_use]
pub const fn mode_icon(mode: Mode) -> Icon {
    mode.spec().icon
}

/// One-click actions of a tool after its modes: the whole map's fog, every spell at once.
fn tool_actions(tool: ToolKind, info: &MenuInfo) -> Vec<RibbonButton> {
    match tool {
        ToolKind::Select if info.tools.mode() == Mode::Route => vec![button(
            Face::Icon(Icon::Trash),
            "",
            crate::tr!(
                "Очистить маршрут. Клавиша Esc.",
                "Clear the route. Press Esc."
            ),
            Command::ClearRoute,
            false,
        )],
        ToolKind::Props if info.tools.mode() == Mode::PropScatter => {
            let density = info.tools.vegetation_density;
            vec![button(
                Face::Text(format!("{}/4", density as u8 + 1)),
                "",
                &crate::tr_format!(
                    "Плотность кисти: {}. Нажмите, чтобы изменить.",
                    "Brush density: {}. Click to change.",
                    density.name()
                ),
                Command::SetVegetationDensity(density.next()),
                false,
            )]
        }
        ToolKind::Light => vec![button(
            Face::Text(crate::tr_format!(
                "Этаж · {}",
                "Floor · {}",
                crate::palette::level_name(info.ambient)
            )),
            "N",
            crate::tr!(
                "Переключить общее освещение этажа. Клавиша N.",
                "Cycle floor lighting. Press N."
            ),
            Command::NextLight,
            false,
        )],
        ToolKind::Fog => vec![
            button(
                Face::Icon(Icon::Eye),
                "",
                crate::tr!(
                    "Показать · Shift временно скрывает",
                    "Reveal · Shift temporarily hides"
                ),
                Command::Game(GameAction::FogHide(false)),
                !info.tools.fog_hide,
            ),
            button(
                Face::Icon(Icon::EyeOff),
                "",
                crate::tr!(
                    "Скрыть · Shift временно показывает",
                    "Hide · Shift temporarily reveals"
                ),
                Command::Game(GameAction::FogHide(true)),
                info.tools.fog_hide,
            ),
        ],
        ToolKind::Spells => vec![
            button(
                Face::Text(crate::tr_format!(
                    "На карте · {}",
                    "Active · {}",
                    info.spells
                )),
                "",
                crate::tr!("Список действующих заклинаний", "Active spells"),
                Command::Game(GameAction::List(!info.tools.on_map)),
                info.tools.on_map,
            ),
            button(
                Face::Icon(Icon::Trash),
                "",
                &crate::tr_format!(
                    "Убрать все заклинания с карты ({}).",
                    "Remove all spells from the map ({}).",
                    info.spells
                ),
                Command::ClearSpells,
                false,
            ),
        ],
        _ => Vec::new(),
    }
}

fn construction_groups(tools: &crate::tools::ToolState) -> Vec<RibbonButton> {
    use crate::construction::WallControl;
    let doors = tools.tool() == ToolKind::Doors;
    let mut groups = vec![
        button(
            Face::Icon(Icon::Walls),
            "",
            crate::tr!("Вернуться к построению стен", "Resume building walls"),
            Command::Construction(WallControl::Mode(tools.last_wall)),
            !doors && !tools.railing(),
        ),
        button(
            Face::Icon(Icon::Door),
            "O",
            crate::tr!("Двери и окна · O", "Doors and windows · O"),
            Command::SetToolKind(ToolKind::Doors),
            doors,
        ),
        button(
            Face::Icon(Icon::Line),
            "",
            crate::tr!("Выбрать вид перил", "Choose a railing finish"),
            Command::Construction(WallControl::Mode(tools.last_rail)),
            tools.railing(),
        ),
    ];
    for group in &mut groups {
        group.group = true;
    }
    groups
}

/// The ribbon's buttons, left to right.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn ribbon(info: &MenuInfo) -> Vec<RibbonButton> {
    let tools = &info.tools;
    let mut out = Vec::new();
    for mode in [Mode::Select, Mode::Hand, Mode::Pointer, Mode::Route] {
        let key = match mode {
            Mode::Hand => "H",
            Mode::Select => "S",
            _ => "",
        };
        out.push(button(
            Face::Icon(mode_icon(mode)),
            key,
            mode.hint(),
            Command::SetMode(mode),
            tools.mode() == mode,
        ));
    }
    for tool in ToolKind::ALL
        .into_iter()
        .filter(|t| !matches!(t, ToolKind::Select | ToolKind::Doors))
    {
        out.push(button(
            Face::Icon(tool_icon(tool)),
            tool.key(),
            &crate::tr_format!("{}. Клавиша {}.", "{}. Press {}.", tool.name(), tool.key()),
            Command::SetToolKind(tool),
            tools.tool() == tool || (tool == ToolKind::Walls && tools.tool() == ToolKind::Doors),
        ));
    }
    if matches!(tools.tool(), ToolKind::Walls | ToolKind::Doors) {
        out.extend(construction_groups(tools));
    }
    let modes = if tools.railing() {
        &[Mode::WoodRail, Mode::IronRail, Mode::StoneRail][..]
    } else if tools.tool() == ToolKind::Select {
        &[]
    } else {
        tools.tool().modes()
    };
    for &mode in modes {
        out.push(button(
            Face::Icon(mode_icon(mode)),
            "",
            &format!("{}: {}", mode.name(), mode.hint()),
            Command::SetMode(mode),
            tools.mode() == mode && !(tools.tool() == ToolKind::Doors && tools.restore_opening),
        ));
    }
    if tools.tool() == ToolKind::Doors {
        out.push(button(
            Face::Icon(Icon::WallRemove),
            "",
            crate::tr!(
                "Восстановить стену вместо проёма",
                "Replace an opening with a wall"
            ),
            Command::Construction(crate::construction::WallControl::Restore),
            tools.restore_opening,
        ));
    }
    out.extend(tool_actions(tools.tool(), info));
    if tools.mode().uses_brush() {
        out.push(caption(crate::tr!("РАЗМЕР", "SIZE")));
        let size = tools.brush();
        out.push(button(
            Face::Slider(size),
            "",
            &match crate::preferences::language() {
                crate::preferences::Language::Russian => format!(
                    "Кисть в {size} клет{}. Alt + колесо, [ и ].",
                    cells_word(size)
                ),
                crate::preferences::Language::English => {
                    format!("Brush size: {size} · Alt + wheel or [ and ].")
                }
            },
            Command::SetBrush(size),
            false,
        ));
    }
    if tools.mode() == Mode::PropPlace {
        out.push(button(
            Face::Text(crate::tr_format!(
                "Повернуть · {}°",
                "Rotate · {}°",
                info.prop_turn
            )),
            "R",
            crate::tr!("Повернуть предмет · R", "Rotate prop · R"),
            Command::TurnProp,
            false,
        ));
    }
    out.push(button(
        Face::Icon(Icon::Grid),
        "G",
        crate::tr!(
            "Сетка на карте мастера. Клавиша G.",
            "Toggle the GM grid. Press G."
        ),
        Command::ToggleGrid,
        info.grid,
    ));
    out.push(button(
        Face::Icon(Icon::TurnLeft),
        "<",
        crate::tr!(
            "Повернуть карту на столе против часовой. Клавиша <.",
            "Rotate the table counterclockwise. Press <."
        ),
        Command::TurnCounterclockwise,
        false,
    ));
    out.push(button(
        Face::Icon(Icon::TurnRight),
        ">",
        crate::tr!(
            "Повернуть карту на столе по часовой. Клавиша >.",
            "Rotate the table clockwise. Press >."
        ),
        Command::TurnClockwise,
        false,
    ));
    let mut curtain = button(
        Face::Text(
            if info.curtain {
                crate::tr!("Открыть шторку", "Open curtain")
            } else {
                crate::tr!("Закрыть шторку", "Close curtain")
            }
            .to_owned(),
        ),
        "",
        crate::tr!(
            "Открыть или закрыть карту шторкой. Клавиша Пробел.",
            "Toggle the curtain over the players’ map. Press Space."
        ),
        Command::ToggleCurtain,
        info.curtain,
    );
    curtain.group = true;
    out.push(curtain);
    let mut frame = button(
        Face::Text(crate::tr!("▣ Рамка", "▣ Frame").to_owned()),
        "",
        crate::tr!(
            "Рамка на карте мастера вокруг того, что сейчас видно на столе.",
            "Show the current table viewport on the GM map."
        ),
        Command::ToggleTableFrame,
        info.table_frame,
    );
    frame.group = true;
    frame.right = true;
    out.push(frame);
    out
}

/// «клетку», «клетки» or «клеток» after a number.
const fn cells_word(n: u32) -> &'static str {
    let (last, two) = (n % 10, n % 100);
    if last == 1 && two != 11 {
        "ку"
    } else if last >= 2 && last <= 4 && !(two >= 12 && two <= 14) {
        "ки"
    } else {
        "ок"
    }
}

/// The brush size under the mouse at `x` on a slider that starts at `left` and is `width`
/// wide: the smallest at the left end, the largest at the right.
#[must_use]
pub fn slider_size(left: f32, width: f32, x: f32) -> u32 {
    let part = if width > 0.0 {
        ((x - left) / width).clamp(0.0, 1.0)
    } else {
        0.0
    };
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let size = MIN_BRUSH + (part * (MAX_BRUSH - MIN_BRUSH) as f32).round() as u32;
    size.clamp(MIN_BRUSH, MAX_BRUSH)
}

/// Where the knob of a slider at `size` stands, as a part of its width from 0 to 1.
#[must_use]
pub fn slider_part(size: u32) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let part = size.saturating_sub(MIN_BRUSH) as f32 / (MAX_BRUSH - MIN_BRUSH) as f32;
    part.clamp(0.0, 1.0)
}

/// Width of a ribbon button.
#[must_use]
pub fn button_width(face: &Face) -> f32 {
    match face {
        Face::Caption(_) => CAPTION_WIDTH,
        Face::Icon(_) => RIBBON_BUTTON,
        Face::Slider(_) => SLIDER_WIDTH,
        Face::Text(t) => label_width(t, TEXT_FONT),
    }
}

pub mod rows;
pub use rows::{ROW_STEP, RibbonRow, ribbon_layout};

/// The icon's SVG file in the `icons` folder of [`ICON_PACK`].
#[must_use]
pub const fn icon_file(icon: Icon) -> &'static str {
    match icon {
        Icon::Select => "arrow-cursor.svg",
        Icon::Brush => "paint-brush.svg",
        Icon::Rect => "stone-wall.svg",
        Icon::Room => "castle.svg",
        Icon::Line => "quill.svg",
        Icon::Fill => "paint-bucket.svg",
        Icon::Erase => "broom.svg",
        Icon::Grid => "empty-chessboard.svg",
        Icon::TurnLeft => "anticlockwise-rotation.svg",
        Icon::TurnRight => "clockwise-rotation.svg",
        Icon::Eye => "eye-target.svg",
        Icon::EyeOff => "sight-disabled.svg",
        Icon::Stack => "stack.svg",
        Icon::Terrain => "grass.svg",
        Icon::Walls => "brick-wall.svg",
        Icon::Props => "wooden-crate.svg",
        Icon::Effects => "magic-swirl.svg",
        Icon::Lamp => "torch.svg",
        Icon::Fog => "fog.svg",
        Icon::Spells => "spell-book.svg",
        Icon::Door => "wooden-door.svg",
        Icon::SecretDoor => "secret-door.svg",
        Icon::Gate => "gate.svg",
        Icon::Window => "window.svg",
        Icon::Hand => "punch.svg",
        Icon::WallRemove => "broken-wall.svg",
        Icon::Stamp => "stamper.svg",
        Icon::Flame => "flame.svg",
        Icon::Sun => "sun.svg",
        Icon::Moon => "candle-light.svg",
        Icon::Dark => "moon.svg",
        Icon::Trash => "trash-can.svg",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::{Mode, ToolKind, ToolState};

    fn info() -> MenuInfo {
        let mut tools = ToolState::default();
        tools.set_mode(Mode::WallRoom);
        MenuInfo {
            tools,
            ..MenuInfo::default()
        }
    }

    fn with_mode(mode: Mode) -> MenuInfo {
        let mut i = info();
        i.tools.set_mode(mode);
        i
    }

    fn commands(r: &[RibbonButton]) -> Vec<Command> {
        r.iter().filter_map(|b| b.command).collect()
    }

    fn captions(r: &[RibbonButton]) -> Vec<&'static str> {
        r.iter()
            .filter_map(|b| match b.face {
                Face::Caption(c) => Some(c),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn editor_retains_modes_and_commands_for_every_section() {
        for tool in ToolKind::ALL {
            for &mode in tool.modes() {
                let buttons = ribbon(&with_mode(mode));
                let got = commands(&buttons);
                for cmd in [
                    Command::ToggleGrid,
                    Command::TurnCounterclockwise,
                    Command::TurnClockwise,
                    Command::ToggleCurtain,
                    Command::ToggleTableFrame,
                ] {
                    assert!(got.contains(&cmd), "{mode:?}: {cmd:?}");
                }
                for &m in tool.modes() {
                    assert_eq!(
                        got.contains(&Command::SetMode(m)),
                        tool != ToolKind::Doors,
                        "{mode:?}: {m:?}"
                    );
                }
                if tool == ToolKind::Walls {
                    assert!(got.contains(&Command::SetToolKind(ToolKind::Doors)));
                }
                if mode == Mode::Route {
                    assert!(got.contains(&Command::ClearRoute));
                }
                if mode == Mode::PropScatter {
                    assert!(got.contains(&Command::SetVegetationDensity(
                        with_mode(mode).tools.vegetation_density.next()
                    )));
                }
            }
        }
    }

    #[test]
    fn the_brush_slider_shows_only_for_brush_modes() {
        let slider = |info: &MenuInfo| {
            ribbon(info).into_iter().find_map(|b| match b.face {
                Face::Slider(size) => Some(size),
                _ => None,
            })
        };
        assert_eq!(slider(&info()), None, "a room is drawn without a brush");
        let terrain = with_mode(Mode::TerrainBrush);
        assert_eq!(slider(&terrain), Some(terrain.tools.brush()));
        assert!(captions(&ribbon(&terrain)).contains(&"РАЗМЕР"));
        assert!(slider(&with_mode(Mode::FogBrush)).is_some());
        assert!(slider(&with_mode(Mode::FogRoom)).is_none());
    }

    #[test]
    fn the_slider_runs_from_the_smallest_to_the_largest_brush() {
        assert_eq!(slider_size(100.0, 140.0, 90.0), MIN_BRUSH);
        assert_eq!(slider_size(100.0, 140.0, 300.0), MAX_BRUSH);
        assert_eq!(slider_size(100.0, 140.0, 170.0), 8);
        assert!((slider_part(MIN_BRUSH)).abs() < 1e-6);
        assert!((slider_part(MAX_BRUSH) - 1.0).abs() < 1e-6);
        assert_eq!(cells_word(1), "ку");
        assert_eq!(cells_word(3), "ки");
        assert_eq!(cells_word(11), "ок");
        assert_eq!(cells_word(15), "ок");
    }

    #[test]
    fn fog_has_both_directions() {
        let got = commands(&ribbon(&with_mode(Mode::FogRoom)));
        assert!(got.contains(&Command::Game(GameAction::FogHide(false))));
        assert!(got.contains(&Command::Game(GameAction::FogHide(true))));
        assert!(!commands(&ribbon(&info())).contains(&Command::RevealAll));
    }

    #[test]
    fn light_indicator_tracks_scene_ambient_and_uses_the_n_command() {
        use crate::keys::{Key, command_for_key};
        use crate::light::LightLevel;

        for ambient in [LightLevel::Dark, LightLevel::Dim, LightLevel::Bright] {
            let info = MenuInfo {
                ambient,
                ..with_mode(Mode::LightSource)
            };
            let button = ribbon(&info).into_iter().find(|b| b.key == "N").unwrap();
            assert_eq!(
                button.face,
                Face::Text(format!("Этаж · {}", crate::palette::level_name(ambient)))
            );
            assert_eq!(button.command, command_for_key(Key::Letter('N'), false));
        }
    }

    #[test]
    fn spells_cast_remove_and_clear() {
        let got = commands(&ribbon(&with_mode(Mode::SpellCast)));
        assert!(got.contains(&Command::SetMode(Mode::SpellCast)));
        assert!(got.contains(&Command::SetMode(Mode::SpellRemove)));
        assert!(got.contains(&Command::ClearSpells));
    }

    #[test]
    fn every_button_has_a_hint_and_tools_their_key() {
        for tool in ToolKind::ALL {
            let mut i = info();
            i.tools.set_tool(tool);
            for b in ribbon(&i) {
                if b.command.is_some() {
                    assert!(!b.hint.is_empty(), "{b:?}");
                }
                if let Some(Command::SetToolKind(_)) = b.command {
                    assert!(!b.key.is_empty(), "{b:?}");
                    assert!(b.hint.contains(b.key), "{b:?}");
                }
            }
        }
    }

    #[test]
    fn the_lit_buttons_follow_the_tool_mode_and_view() {
        let lit = |info: &MenuInfo| -> Vec<Command> {
            ribbon(info)
                .iter()
                .filter(|b| b.active)
                .filter_map(|b| b.command)
                .collect()
        };
        assert_eq!(
            lit(&info()),
            [
                Command::SetToolKind(ToolKind::Walls),
                Command::Construction(crate::construction::WallControl::Mode(Mode::WallRoom)),
                Command::SetMode(Mode::WallRoom)
            ]
        );
        let mut fog = MenuInfo {
            grid: true,
            table_frame: true,
            ..info()
        };
        fog.tools.set_tool(ToolKind::Fog);
        assert_eq!(
            lit(&fog),
            [
                Command::SetToolKind(ToolKind::Fog),
                Command::SetMode(Mode::FogBrush),
                Command::Game(GameAction::FogHide(false)),
                Command::ToggleGrid,
                Command::ToggleTableFrame
            ]
        );
    }

    #[test]
    fn frame_button_says_its_state() {
        let label = |info: &MenuInfo| {
            ribbon(info)
                .into_iter()
                .find(|b| b.command == Some(Command::ToggleTableFrame))
                .map(|b| b.face)
                .unwrap()
        };
        assert_eq!(label(&info()), Face::Text("▣ Рамка".into()));
    }

    #[test]
    fn the_curtain_button_is_lit_while_the_table_is_closed() {
        let curtain = |info: &MenuInfo| {
            ribbon(info)
                .into_iter()
                .find(|b| b.command == Some(Command::ToggleCurtain))
                .expect("a curtain button")
        };
        let open = curtain(&info());
        assert_eq!(open.face, Face::Text("Закрыть шторку".into()));
        assert!(!open.active);
        assert!(open.group, "it stands apart");
        assert!(open.hint.contains("Пробел"));
        let closed = MenuInfo {
            curtain: true,
            ..info()
        };
        assert!(curtain(&closed).active);
    }

    #[test]
    fn the_frame_button_stands_at_the_right_end() {
        let r = ribbon(&info());
        let layout = ribbon_layout(&r, 16.0, 40.0, 1568.0);
        let last = layout.rect(r.len() - 1);
        assert!((last.x + last.w - 1584.0).abs() < 0.01, "{last:?}");
        assert!(layout.height() <= 3. * ROW_STEP);
        let before = layout.rect(r.len() - 2);
        assert!(before.x + before.w < last.x);
    }

    #[test]
    fn every_tool_fits_three_rows_of_a_laptop_window() {
        for tool in ToolKind::ALL {
            for &mode in tool.modes() {
                let r = ribbon(&with_mode(mode));
                let layout = ribbon_layout(&r, 16.0, 40.0, 1568.0);
                assert!(layout.height() <= 3. * ROW_STEP, "{mode:?} wraps");
            }
        }
    }

    #[test]
    fn ribbon_buttons_wrap_in_a_narrow_window() {
        let r = ribbon(&info());
        let narrow = ribbon_layout(&r, 16.0, 40.0, 500.0);
        assert!(narrow.height() > RIBBON_BUTTON, "wraps");
        for i in 0..narrow.len() {
            let b = narrow.rect(i);
            assert!(b.x + b.w <= 516.0 + 0.01, "{i}: {b:?}");
            assert!(b.x >= 16.0 - 0.01);
        }
    }

    #[test]
    fn icons_name_distinct_svg_files_of_the_pack() {
        let mut seen = Vec::new();
        for icon in Icon::ALL {
            let file = icon_file(icon);
            assert!(
                std::path::Path::new(file)
                    .extension()
                    .is_some_and(|e| e == "svg"),
                "{icon:?}: {file}"
            );
            assert!(!file.contains('/'), "{icon:?}: {file}");
            assert!(!seen.contains(&file), "{icon:?} looks like another icon");
            seen.push(file);
        }
    }

    #[test]
    fn every_icon_is_used() {
        let mut used: Vec<Icon> = Vec::new();
        for tool in ToolKind::ALL {
            let mut i = info();
            i.tools.set_tool(tool);
            used.extend(ribbon(&i).iter().filter_map(|b| match b.face {
                Face::Icon(i) => Some(i),
                _ => None,
            }));
        }
        used.extend([Icon::Eye, Icon::EyeOff, Icon::Stack]);
        for icon in Icon::ALL {
            assert!(used.contains(&icon), "{icon:?}");
        }
    }
}
