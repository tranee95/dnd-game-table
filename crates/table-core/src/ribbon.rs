//! The ribbon under the menu bar, laid out as in the editor's design: tools, brush size,
//! paints as texture swatches, eyes of the layers, view buttons, the edit/game switch and
//! the table frame button. Square buttons with icons from the icon pack, the key in the corner and a hint
//! on hover.

use crate::layers::Layer;
use crate::menu::{Command, MenuInfo};
use crate::toolbar::{BarLayout, label_width};
use crate::tools::{MAX_BRUSH, MIN_BRUSH, Mode, ToolKind};

/// Side of a square ribbon button.
pub const RIBBON_BUTTON: f32 = 36.0;
/// Width of the brush slider and of a layer's eye.
pub const SLIDER_WIDTH: f32 = 72.0;
pub const EYE_WIDTH: f32 = 42.0;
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
    Undo,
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
    pub const ALL: [Self; 33] = [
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
        Self::Undo,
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
    /// A layer's eye, open while the layer shows.
    Eye(Layer, bool),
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
        ToolKind::Fog => vec![
            button(
                Face::Icon(Icon::Eye),
                "",
                crate::tr!(
                    "Показать всю карту игрокам.",
                    "Reveal the entire map to players."
                ),
                Command::RevealAll,
                false,
            ),
            button(
                Face::Icon(Icon::EyeOff),
                "",
                crate::tr!(
                    "Скрыть всю карту туманом войны.",
                    "Hide the entire map with fog of war."
                ),
                Command::HideAll,
                false,
            ),
        ],
        ToolKind::Spells => vec![button(
            Face::Icon(Icon::Trash),
            "",
            &crate::tr_format!(
                "Убрать все заклинания с карты ({}).",
                "Remove all spells from the map ({}).",
                info.spells
            ),
            Command::ClearSpells,
            false,
        )],
        _ => Vec::new(),
    }
}

/// The ribbon's buttons, left to right.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn ribbon(info: &MenuInfo) -> Vec<RibbonButton> {
    let tools = &info.tools;
    let mut out = vec![caption(crate::tr!("ИНСТР.", "TOOLS"))];
    for tool in ToolKind::ALL {
        out.push(button(
            Face::Icon(tool_icon(tool)),
            tool.key(),
            &crate::tr_format!("{}. Клавиша {}.", "{}. Press {}.", tool.name(), tool.key()),
            Command::SetToolKind(tool),
            tools.tool() == tool,
        ));
    }
    out.push(caption(crate::tr!("РЕЖИМ", "MODE")));
    for &mode in tools.tool().modes() {
        out.push(button(
            Face::Icon(mode_icon(mode)),
            if mode == Mode::Hand { "H" } else { "" },
            &format!("{}: {}", mode.name(), mode.hint()),
            Command::SetMode(mode),
            tools.mode() == mode,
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
    out.push(caption(crate::tr!("СЛОИ", "LAYERS")));
    for layer in Layer::ALL {
        let shows = info.layers.shows(layer);
        let hint = crate::tr_format!(
            "{} у мастера: {}. На столе видно всё.",
            "{} on the GM view: {}. The table view is unaffected.",
            if shows {
                crate::tr!("Скрыть", "Hide")
            } else {
                crate::tr!("Показать", "Show")
            },
            layer.hint()
        );
        out.push(button(
            Face::Eye(layer, shows),
            "",
            &hint,
            Command::ToggleLayer(layer),
            false,
        ));
    }
    out.push(caption(crate::tr!("ВИД", "VIEW")));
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
    out.push(button(
        Face::Icon(Icon::Undo),
        "Ctrl+Z",
        crate::tr!(
            "Отменить последнее изменение. Ctrl+Z.",
            "Undo the last edit. Ctrl+Z."
        ),
        Command::Undo,
        false,
    ));
    let mut edit = button(
        Face::Text(crate::tr!("Правка", "Edit").to_owned()),
        "",
        crate::tr!(
            "Правка: в руке последний инструмент рисования. Tab переключает.",
            "Edit mode uses your last drawing tool. Press Tab to switch."
        ),
        Command::DrawMode,
        !tools.in_game(),
    );
    edit.group = true;
    out.push(edit);
    out.push(button(
        Face::Text(crate::tr!("Игра", "Play").to_owned()),
        "",
        crate::tr!(
            "Игра: в руке туман войны, левая кнопка открывает, с Shift скрывает. Tab переключает.",
            "Play mode uses fog of war. Left click reveals and Shift hides. Press Tab to switch."
        ),
        Command::FogMode,
        tools.in_game(),
    ));
    let mut curtain = button(
        Face::Text(crate::tr!("Шторка", "Curtain").to_owned()),
        "",
        crate::tr!(
            "Шторка: стол становится чёрным, игроки не видят карту; ещё раз открывает. Клавиша Пробел.",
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
        Face::Eye(..) => EYE_WIDTH,
        Face::Text(t) => label_width(t, TEXT_FONT),
    }
}

/// Where each ribbon button lies, wrapping onto a new row in a narrow window; the buttons
/// marked `right` move to the right end of their row when there is room.
#[must_use]
pub fn ribbon_layout(buttons: &[RibbonButton], left: f32, top: f32, max_width: f32) -> BarLayout {
    let widths: Vec<f32> = buttons.iter().map(|b| button_width(&b.face)).collect();
    let groups: Vec<bool> = buttons.iter().map(|b| b.group).collect();
    let mut layout = BarLayout::place_high(&widths, &groups, left, top, max_width, RIBBON_BUTTON);
    for (i, b) in buttons.iter().enumerate() {
        if b.right {
            layout.push_right(i, left + max_width);
        }
    }
    layout
}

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
        Icon::Undo => "backward-time.svg",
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
    use crate::layers::Layers;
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
    fn upper_ribbon_preserves_every_control_in_order_for_each_mode() {
        let tools = [
            (ToolKind::Select, Icon::Select),
            (ToolKind::Terrain, Icon::Terrain),
            (ToolKind::Walls, Icon::Walls),
            (ToolKind::Props, Icon::Props),
            (ToolKind::Effects, Icon::Effects),
            (ToolKind::Light, Icon::Lamp),
            (ToolKind::Fog, Icon::Fog),
            (ToolKind::Spells, Icon::Spells),
            (ToolKind::Doors, Icon::Door),
        ];
        for (tool, _) in tools {
            for &mode in tool.modes() {
                let info = with_mode(mode);
                let mut expected = vec![(None, Face::Caption("ИНСТР."))];
                expected.extend(
                    tools.map(|(kind, icon)| (Some(Command::SetToolKind(kind)), Face::Icon(icon))),
                );
                expected.push((None, Face::Caption("РЕЖИМ")));
                expected.extend(
                    tool.modes()
                        .iter()
                        .map(|&m| (Some(Command::SetMode(m)), Face::Icon(m.spec().icon))),
                );
                match mode {
                    Mode::Route => {
                        expected.push((Some(Command::ClearRoute), Face::Icon(Icon::Trash)))
                    }
                    Mode::PropScatter => {
                        let density = info.tools.vegetation_density;
                        expected.push((
                            Some(Command::SetVegetationDensity(density.next())),
                            Face::Text(format!("{}/4", density as u8 + 1)),
                        ));
                    }
                    Mode::FogBrush | Mode::FogRoom => expected.extend([
                        (Some(Command::RevealAll), Face::Icon(Icon::Eye)),
                        (Some(Command::HideAll), Face::Icon(Icon::EyeOff)),
                    ]),
                    Mode::SpellCast | Mode::SpellRemove => {
                        expected.push((Some(Command::ClearSpells), Face::Icon(Icon::Trash)))
                    }
                    _ => {}
                }
                if mode.uses_brush() {
                    let size = info.tools.brush();
                    expected.extend([
                        (None, Face::Caption("РАЗМЕР")),
                        (Some(Command::SetBrush(size)), Face::Slider(size)),
                    ]);
                }
                expected.push((None, Face::Caption("СЛОИ")));
                for layer in [
                    Layer::Floor,
                    Layer::Walls,
                    Layer::Props,
                    Layer::Effects,
                    Layer::Light,
                    Layer::Fog,
                ] {
                    expected.push((
                        Some(Command::ToggleLayer(layer)),
                        Face::Eye(layer, info.layers.shows(layer)),
                    ));
                }
                expected.extend([
                    (None, Face::Caption("ВИД")),
                    (Some(Command::ToggleGrid), Face::Icon(Icon::Grid)),
                    (
                        Some(Command::TurnCounterclockwise),
                        Face::Icon(Icon::TurnLeft),
                    ),
                    (Some(Command::TurnClockwise), Face::Icon(Icon::TurnRight)),
                    (Some(Command::DrawMode), Face::Text("Правка".into())),
                    (Some(Command::FogMode), Face::Text("Игра".into())),
                    (Some(Command::ToggleCurtain), Face::Text("Шторка".into())),
                    (
                        Some(Command::ToggleTableFrame),
                        Face::Text("▣ Рамка".into()),
                    ),
                ]);
                let actual: Vec<_> = ribbon(&info)
                    .into_iter()
                    .map(|b| (b.command, b.face))
                    .collect();
                assert_eq!(actual, expected, "{mode:?}");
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
    fn fog_of_war_shows_and_hides_the_whole_map_at_once() {
        let got = commands(&ribbon(&with_mode(Mode::FogRoom)));
        assert!(got.contains(&Command::RevealAll));
        assert!(got.contains(&Command::HideAll));
        assert!(!commands(&ribbon(&info())).contains(&Command::RevealAll));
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
                Command::SetMode(Mode::WallRoom),
                Command::DrawMode
            ]
        );
        let mut game = MenuInfo {
            grid: true,
            table_frame: true,
            ..info()
        };
        game.tools.set_game(true);
        assert_eq!(
            lit(&game),
            [
                Command::SetToolKind(ToolKind::Fog),
                Command::SetMode(Mode::FogBrush),
                Command::ToggleGrid,
                Command::FogMode,
                Command::ToggleTableFrame
            ]
        );
    }

    #[test]
    fn eyes_close_on_hidden_layers_and_the_frame_button_says_its_state() {
        let mut layers = Layers::default();
        layers.toggle(Layer::Fog);
        let hidden = MenuInfo { layers, ..info() };
        let r = ribbon(&hidden);
        let eye = |l: Layer| {
            r.iter()
                .find_map(|b| match b.face {
                    Face::Eye(x, shows) if x == l => Some(shows),
                    _ => None,
                })
                .unwrap()
        };
        assert!(!eye(Layer::Fog) && eye(Layer::Floor));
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
        assert_eq!(open.face, Face::Text("Шторка".into()));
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
        assert!((layout.height() - RIBBON_BUTTON).abs() < 0.01, "one row");
        let before = layout.rect(r.len() - 2);
        assert!(before.x + before.w < last.x);
    }

    #[test]
    fn every_tool_fits_one_row_of_a_laptop_window() {
        for tool in ToolKind::ALL {
            for &mode in tool.modes() {
                let r = ribbon(&with_mode(mode));
                let layout = ribbon_layout(&r, 16.0, 40.0, 1568.0);
                assert!(
                    (layout.height() - RIBBON_BUTTON).abs() < 0.01,
                    "{mode:?} wraps"
                );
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
