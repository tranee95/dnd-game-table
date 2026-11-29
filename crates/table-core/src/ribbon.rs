//! The ribbon under the menu bar, laid out as in the editor's design: tools, brush size,
//! paints as texture swatches, eyes of the layers, view buttons, the edit/game switch and
//! the table frame button. Square buttons with pixel icons, the key in the corner and a hint
//! on hover.

use crate::layers::Layer;
use crate::light::LightLevel;
use crate::menu::{Command, MenuInfo};
use crate::toolbar::{BarLayout, label_width};
use crate::tools::{MAX_BRUSH, MIN_BRUSH, Mode, ToolKind};

/// Side of a square ribbon button.
pub const RIBBON_BUTTON: f32 = 40.0;
/// Width of the brush slider and of a layer's eye.
pub const SLIDER_WIDTH: f32 = 80.0;
pub const EYE_WIDTH: f32 = 44.0;
/// Width of a group's caption, written upwards before it.
pub const CAPTION_WIDTH: f32 = 12.0;
pub const TEXT_FONT: f32 = 14.0;
/// Side of an icon in its own pixels; drawn twice as big.
pub const ICON_SIDE: usize = 16;

/// A picture on a ribbon button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Select,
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
    Terrain,
    Walls,
    Props,
    Effects,
    Lamp,
    Fog,
    Spells,
    Door,
    SecretDoor,
    WallRemove,
    Stamp,
    Flame,
    Sun,
    Moon,
    Dark,
    Trash,
}

impl Icon {
    pub const ALL: [Self; 28] = [
        Self::Select,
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
        Self::Terrain,
        Self::Walls,
        Self::Props,
        Self::Effects,
        Self::Lamp,
        Self::Fog,
        Self::Spells,
        Self::Door,
        Self::SecretDoor,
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
    }
}

/// The picture of a mode's button.
#[must_use]
pub const fn mode_icon(mode: Mode) -> Icon {
    match mode {
        Mode::Select => Icon::Select,
        Mode::TerrainBrush | Mode::FogBrush => Icon::Brush,
        Mode::TerrainRect | Mode::WallRect => Icon::Rect,
        Mode::TerrainFill => Icon::Fill,
        Mode::TerrainErase
        | Mode::PropRemove
        | Mode::EffectRemove
        | Mode::LightRemove
        | Mode::SpellRemove => Icon::Erase,
        Mode::WallRoom | Mode::FogRoom => Icon::Room,
        Mode::WallLine => Icon::Line,
        Mode::Door => Icon::Door,
        Mode::SecretDoor => Icon::SecretDoor,
        Mode::WallRemove => Icon::WallRemove,
        Mode::PropPlace | Mode::EffectPlace => Icon::Stamp,
        Mode::LightSource => Icon::Flame,
        Mode::LightZone(LightLevel::Bright) => Icon::Sun,
        Mode::LightZone(LightLevel::Dim) => Icon::Moon,
        Mode::LightZone(LightLevel::Dark) => Icon::Dark,
        Mode::SpellCast => Icon::Spells,
    }
}

/// One-click actions of a tool after its modes: the whole map's fog, every spell at once.
fn tool_actions(tool: ToolKind, info: &MenuInfo) -> Vec<RibbonButton> {
    match tool {
        ToolKind::Fog => vec![
            button(
                Face::Icon(Icon::Eye),
                "",
                "Показать всю карту игрокам.",
                Command::RevealAll,
                false,
            ),
            button(
                Face::Icon(Icon::EyeOff),
                "",
                "Скрыть всю карту туманом войны.",
                Command::HideAll,
                false,
            ),
        ],
        ToolKind::Spells => vec![button(
            Face::Icon(Icon::Trash),
            "",
            &format!("Убрать все заклинания с карты ({}).", info.spells),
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
    let mut out = vec![caption("ИНСТР.")];
    for tool in ToolKind::ALL {
        out.push(button(
            Face::Icon(tool_icon(tool)),
            tool.key(),
            &format!("{}. Клавиша {}.", tool.name(), tool.key()),
            Command::SetToolKind(tool),
            tools.tool() == tool,
        ));
    }
    out.push(caption("РЕЖИМ"));
    for &mode in tools.tool().modes() {
        out.push(button(
            Face::Icon(mode_icon(mode)),
            "",
            &format!("{}: {}", mode.name(), mode.hint()),
            Command::SetMode(mode),
            tools.mode() == mode,
        ));
    }
    out.extend(tool_actions(tools.tool(), info));
    if tools.mode().uses_brush() {
        out.push(caption("РАЗМЕР"));
        let size = tools.brush();
        out.push(button(
            Face::Slider(size),
            "",
            &format!("Кисть в {size} клет{}. Клавиши [ и ].", cells_word(size)),
            Command::SetBrush(size),
            false,
        ));
    }
    out.push(caption("СЛОИ"));
    for layer in Layer::ALL {
        let shows = info.layers.shows(layer);
        let hint = format!(
            "{} у мастера: {}. На столе видно всё.",
            if shows {
                "Скрыть"
            } else {
                "Показать"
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
    out.push(caption("ВИД"));
    out.push(button(
        Face::Icon(Icon::Grid),
        "G",
        "Сетка на карте мастера. Клавиша G.",
        Command::ToggleGrid,
        info.grid,
    ));
    out.push(button(
        Face::Icon(Icon::TurnLeft),
        "<",
        "Повернуть карту на столе против часовой. Клавиша <.",
        Command::TurnCounterclockwise,
        false,
    ));
    out.push(button(
        Face::Icon(Icon::TurnRight),
        ">",
        "Повернуть карту на столе по часовой. Клавиша >.",
        Command::TurnClockwise,
        false,
    ));
    let mut edit = button(
        Face::Text("Правка".to_owned()),
        "",
        "Правка: в руке последний инструмент рисования. Tab переключает.",
        Command::DrawMode,
        !tools.in_game(),
    );
    edit.group = true;
    out.push(edit);
    out.push(button(
        Face::Text("Игра".to_owned()),
        "",
        "Игра: в руке туман войны, левая кнопка открывает, с Shift скрывает. Tab переключает.",
        Command::FogMode,
        tools.in_game(),
    ));
    let mut curtain = button(
        Face::Text("Шторка".to_owned()),
        "",
        "Шторка: стол становится чёрным, игроки не видят карту; ещё раз открывает. Клавиша Пробел.",
        Command::ToggleCurtain,
        info.curtain,
    );
    curtain.group = true;
    out.push(curtain);
    let mut frame = button(
        Face::Text("▣ Рамка".to_owned()),
        "",
        "Рамка на карте мастера вокруг того, что сейчас видно на столе.",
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

/// The icon as rows of `#` (drawn) and `.` (clear), [`ICON_SIDE`] by [`ICON_SIDE`].
#[must_use]
#[allow(clippy::too_many_lines)]
pub const fn icon_rows(icon: Icon) -> [&'static str; ICON_SIDE] {
    match icon {
        // An arrow pointer.
        Icon::Select => [
            "................",
            "...#............",
            "...##...........",
            "...#.#..........",
            "...#..#.........",
            "...#...#........",
            "...#....#.......",
            "...#.....#......",
            "...#......#.....",
            "...#....#####...",
            "...#..#.#.......",
            "...#.#...#......",
            "...##....#......",
            "...#......#.....",
            "..........#.....",
            "................",
        ],
        // A round brush with its center.
        Icon::Brush => [
            "................",
            "................",
            ".....######.....",
            "....#......#....",
            "...#........#...",
            "..#..........#..",
            "..#....##....#..",
            "..#...####...#..",
            "..#...####...#..",
            "..#....##....#..",
            "..#..........#..",
            "...#........#...",
            "....#......#....",
            ".....######.....",
            "................",
            "................",
        ],
        Icon::Rect => [
            "................",
            "................",
            "................",
            ".##############.",
            ".#............#.",
            ".#............#.",
            ".#............#.",
            ".#............#.",
            ".#............#.",
            ".#............#.",
            ".#............#.",
            ".#............#.",
            ".##############.",
            "................",
            "................",
            "................",
        ],
        // Walls round a floor.
        Icon::Room => [
            "................",
            "................",
            ".##############.",
            ".##############.",
            ".##..........##.",
            ".##..........##.",
            ".##..#..#..#.##.",
            ".##..........##.",
            ".##..#..#..#.##.",
            ".##..........##.",
            ".##..........##.",
            ".#####....#####.",
            ".#####....#####.",
            "................",
            "................",
            "................",
        ],
        // A line through points.
        Icon::Line => [
            "................",
            ".............##.",
            ".............##.",
            "............#...",
            "...........#....",
            "..........#.....",
            "......##.#......",
            "......###.......",
            ".....#..........",
            "....#...........",
            "...#............",
            "..#.............",
            ".##.............",
            ".##.............",
            "................",
            "................",
        ],
        // A bucket pouring.
        Icon::Fill => [
            "................",
            "......#.........",
            ".....#.#........",
            "....#...#.......",
            "...#.....#......",
            "..#.......#.....",
            ".#.........#....",
            "..#.......#.##..",
            "...#.....#..##..",
            "....#...#...###.",
            ".....#.#....###.",
            "......#.....###.",
            ".............#..",
            "................",
            "................",
            "................",
        ],
        // An arrow turning counterclockwise.
        Icon::TurnLeft => [
            "................",
            "................",
            "..#..######.....",
            "..##.#.....##...",
            "..###.......#...",
            "..####.......#..",
            "..#####......#..",
            ".............#..",
            ".............#..",
            ".............#..",
            "............#...",
            "...#.......#....",
            "....#######.....",
            "................",
            "................",
            "................",
        ],
        Icon::TurnRight => [
            "................",
            "................",
            ".....######..#..",
            "...##.....#.##..",
            "...#.......###..",
            "..#.......####..",
            "..#......#####..",
            "..#.............",
            "..#.............",
            "..#.............",
            "...#............",
            "....#.......#...",
            ".....#######....",
            "................",
            "................",
            "................",
        ],
        // An eraser.
        Icon::Erase => [
            "................",
            "................",
            ".........###....",
            "........#...#...",
            ".......#.....#..",
            "......#.....#...",
            ".....#.....#....",
            "....###...#.....",
            "...#...###......",
            "..#.....#.......",
            "..#....#........",
            "...#..#.........",
            "....##..........",
            "....#########...",
            "................",
            "................",
        ],
        Icon::Grid => [
            "................",
            "................",
            ".#############..",
            ".#...#...#...#..",
            ".#...#...#...#..",
            ".#...#...#...#..",
            ".#############..",
            ".#...#...#...#..",
            ".#...#...#...#..",
            ".#...#...#...#..",
            ".#############..",
            ".#...#...#...#..",
            ".#...#...#...#..",
            ".#############..",
            "................",
            "................",
        ],
        // An open eye: the layer shows.
        Icon::Eye => [
            "................",
            "................",
            "................",
            "................",
            ".....######.....",
            "...##......##...",
            "..#....##....#..",
            ".#....####....#.",
            ".#....####....#.",
            "..#....##....#..",
            "...##......##...",
            ".....######.....",
            "................",
            "................",
            "................",
            "................",
        ],
        // A crossed eye: the layer is hidden.
        Icon::EyeOff => [
            "................",
            "................",
            "..#.............",
            "...#............",
            "....#######.....",
            "...##.#....##...",
            "..#....#.....#..",
            ".#......#.....#.",
            ".#.......#....#.",
            "..#.......#..#..",
            "...##......###..",
            ".....#######.#..",
            ".............#..",
            "..............#.",
            "................",
            "................",
        ],
        // A patch of ground with grass tufts.
        Icon::Terrain => [
            "................",
            "................",
            "................",
            "....#.....#.....",
            "...#.#...#.#....",
            "..#...#.#...#...",
            "................",
            ".#############..",
            ".#...........#..",
            ".#..#.....#..#..",
            ".#...........#..",
            ".#.....#.....#..",
            ".#...........#..",
            ".#############..",
            "................",
            "................",
        ],
        // Bricks.
        Icon::Walls => [
            "................",
            "................",
            ".##############.",
            ".#.....#......#.",
            ".##############.",
            ".#...#.....#..#.",
            ".##############.",
            ".#.....#......#.",
            ".##############.",
            ".#...#.....#..#.",
            ".##############.",
            ".#.....#......#.",
            ".##############.",
            "................",
            "................",
            "................",
        ],
        // A barrel.
        Icon::Props => [
            "................",
            "....########....",
            "...#........#...",
            "..#..........#..",
            "..############..",
            "..#..........#..",
            ".#............#.",
            ".#............#.",
            ".##############.",
            ".#............#.",
            ".#............#.",
            "..#..........#..",
            "..############..",
            "..#..........#..",
            "...#........#...",
            "....########....",
        ],
        // Swirls of smoke.
        Icon::Effects => [
            "................",
            ".......####.....",
            "......#....#....",
            ".....#..##..#...",
            ".....#.#..#.#...",
            "......#..#..#...",
            ".......##..#....",
            "..........#.....",
            "....####.#......",
            "...#....#.......",
            "..#..##..#......",
            "..#.#..#.#......",
            "...#..#..#......",
            "....##..#.......",
            ".......#........",
            "................",
        ],
        // A hanging lantern.
        Icon::Lamp => [
            "................",
            ".......##.......",
            "......#..#......",
            ".......##.......",
            ".....######.....",
            "....#......#....",
            "....#..##..#....",
            "....#.#..#.#....",
            "....#.#..#.#....",
            "....#..##..#....",
            "....#......#....",
            ".....######.....",
            "......####......",
            "................",
            "................",
            "................",
        ],
        // A cloud.
        Icon::Fog => [
            "................",
            "................",
            "................",
            "......####......",
            ".....#....#.....",
            "...###.....#....",
            "..#.........##..",
            ".#............#.",
            ".#............#.",
            "..############..",
            "................",
            ".#.#.#.#.#.#.#..",
            "................",
            "..#.#.#.#.#.#.#.",
            "................",
            "................",
        ],
        // A burst star.
        Icon::Spells => [
            "................",
            ".......#........",
            ".......#........",
            "..#....#....#...",
            "...#...#...#....",
            "....#.###.#.....",
            ".....#####......",
            ".#############..",
            ".....#####......",
            "....#.###.#.....",
            "...#...#...#....",
            "..#....#....#...",
            ".......#........",
            ".......#........",
            "................",
            "................",
        ],
        // A door in a wall.
        Icon::Door => [
            "................",
            ".##############.",
            ".##..........##.",
            ".##.########.##.",
            ".##.#......#.##.",
            ".##.#......#.##.",
            ".##.#......#.##.",
            ".##.#....#.#.##.",
            ".##.#....#.#.##.",
            ".##.#......#.##.",
            ".##.#......#.##.",
            ".##.#......#.##.",
            ".##.########.##.",
            ".##..........##.",
            ".##############.",
            "................",
        ],
        // A dashed door.
        Icon::SecretDoor => [
            "................",
            ".##############.",
            ".##..........##.",
            ".##.#.#.#.#..##.",
            ".##..........##.",
            ".##.#......#.##.",
            ".##..........##.",
            ".##.#....#.#.##.",
            ".##..........##.",
            ".##.#......#.##.",
            ".##..........##.",
            ".##.#.#.#.#..##.",
            ".##..........##.",
            ".##..........##.",
            ".##############.",
            "................",
        ],
        // A wall crossed out.
        Icon::WallRemove => [
            "................",
            ".#............#.",
            "..#..........#..",
            ".###########.##.",
            ".#..#.....#.#.#.",
            ".####.#####...#.",
            ".#.....##.#...#.",
            ".#######.######.",
            ".#.....##.#...#.",
            ".#...##..##...#.",
            ".###########..#.",
            ".#..#.....#.#.#.",
            ".#####...######.",
            "..#..........#..",
            ".#............#.",
            "................",
        ],
        // A plus: put one here.
        Icon::Stamp => [
            "................",
            "................",
            ".......##.......",
            ".......##.......",
            ".......##.......",
            ".......##.......",
            ".......##.......",
            "..############..",
            "..############..",
            ".......##.......",
            ".......##.......",
            ".......##.......",
            ".......##.......",
            ".......##.......",
            "................",
            "................",
        ],
        // A flame.
        Icon::Flame => [
            "................",
            ".......#........",
            ".......##.......",
            "......###.......",
            "......####......",
            ".....#####.#....",
            "....######.##...",
            "....###.####....",
            "...###...###....",
            "...##.....##....",
            "...##..#..##....",
            "...##.###.##....",
            "....#.###.#.....",
            ".....#####......",
            "......###.......",
            "................",
        ],
        // A sun.
        Icon::Sun => [
            "................",
            ".......#........",
            "..#....#....#...",
            "...#.......#....",
            "......###.......",
            ".....#####......",
            "....#######.....",
            ".##.#######.##..",
            "....#######.....",
            ".....#####......",
            "......###.......",
            "...#.......#....",
            "..#....#....#...",
            ".......#........",
            "................",
            "................",
        ],
        // A crescent moon.
        Icon::Moon => [
            "................",
            "......####......",
            "....###.........",
            "...##...........",
            "..##............",
            "..##............",
            ".##.............",
            ".##.............",
            ".##.............",
            ".##.............",
            "..##............",
            "..##............",
            "...##.......#...",
            "....####..##....",
            ".......###......",
            "................",
        ],
        // A black disc in a ring.
        Icon::Dark => [
            "................",
            ".....######.....",
            "...##......##...",
            "..#..######..#..",
            "..#.########.#..",
            ".#.##########.#.",
            ".#.##########.#.",
            ".#.##########.#.",
            ".#.##########.#.",
            ".#.##########.#.",
            "..#.########.#..",
            "..#..######..#..",
            "...##......##...",
            ".....######.....",
            "................",
            "................",
        ],
        // A bin: take all away.
        Icon::Trash => [
            "................",
            "......####......",
            "..############..",
            "................",
            "...##########...",
            "...#..#..#..#...",
            "...#..#..#..#...",
            "...#..#..#..#...",
            "...#..#..#..#...",
            "...#..#..#..#...",
            "...#..#..#..#...",
            "...#..#..#..#...",
            "...#..#..#..#...",
            "...##########...",
            "................",
            "................",
        ],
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
    fn the_ribbon_shows_the_tools_then_only_the_chosen_tools_modes() {
        let got = commands(&ribbon(&info()));
        let mut want: Vec<Command> = ToolKind::ALL.map(Command::SetToolKind).to_vec();
        want.extend(ToolKind::Walls.modes().iter().map(|&m| Command::SetMode(m)));
        want.extend([
            Command::ToggleLayer(Layer::Floor),
            Command::ToggleLayer(Layer::Walls),
            Command::ToggleLayer(Layer::Props),
            Command::ToggleLayer(Layer::Effects),
            Command::ToggleLayer(Layer::Light),
            Command::ToggleLayer(Layer::Fog),
            Command::ToggleGrid,
            Command::TurnCounterclockwise,
            Command::TurnClockwise,
            Command::DrawMode,
            Command::FogMode,
            Command::ToggleCurtain,
            Command::ToggleTableFrame,
        ]);
        assert_eq!(got, want);
        assert_eq!(
            captions(&ribbon(&info())),
            ["ИНСТР.", "РЕЖИМ", "СЛОИ", "ВИД"]
        );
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
    fn icons_are_square_distinct_and_never_blank() {
        let mut seen = Vec::new();
        for icon in Icon::ALL {
            let rows = icon_rows(icon);
            for row in rows {
                assert_eq!(row.len(), ICON_SIDE, "{icon:?}: {row}");
                assert!(row.chars().all(|c| c == '#' || c == '.'), "{icon:?}: {row}");
            }
            assert!(rows.iter().any(|r| r.contains('#')), "{icon:?}");
            assert!(!seen.contains(&rows), "{icon:?} looks like another icon");
            seen.push(rows);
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
        used.extend([Icon::Eye, Icon::EyeOff]);
        for icon in Icon::ALL {
            assert!(used.contains(&icon), "{icon:?}");
        }
    }
}
