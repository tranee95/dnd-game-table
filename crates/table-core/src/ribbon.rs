//! The ribbon under the menu bar, laid out as in the editor's design: tools, brush size,
//! paints as texture swatches, eyes of the layers, view buttons, the edit/game switch and
//! the table frame button. Square buttons with pixel icons, the key in the corner and a hint
//! on hover.

use crate::edit::{Paint, Tool};
use crate::layers::Layer;
use crate::menu::{Command, MenuInfo, Placing};
use crate::toolbar::{BarLayout, label_width};

/// Side of a square ribbon button.
pub const RIBBON_BUTTON: f32 = 40.0;
/// Width of a brush size button and of a layer's eye.
pub const SIZE_WIDTH: f32 = 26.0;
pub const EYE_WIDTH: f32 = 46.0;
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
}

impl Icon {
    pub const ALL: [Self; 12] = [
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
    ];
}

/// What a ribbon button shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Face {
    /// The group's name, written upwards; not pressed.
    Caption(&'static str),
    Icon(Icon),
    /// The texture this material is drawn with, its name under it.
    Swatch(Paint),
    /// A brush size: cells across.
    Size(u32),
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

/// The paint's short name under its swatch.
#[must_use]
pub const fn paint_name(paint: Paint) -> &'static str {
    match paint {
        Paint::Floor => "Пол",
        Paint::Wall => "Стена",
        Paint::Door => "Дверь",
        Paint::Void => "Пусто",
    }
}

/// The ribbon's buttons, left to right.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn ribbon(info: &MenuInfo) -> Vec<RibbonButton> {
    let draw = info.editing && info.placing.is_none();
    let tool = |t: Tool| draw && info.tool == t;
    let paint = |p: Paint| draw && info.paint == p;
    let mut out = vec![
        caption("ИНСТР."),
        button(
            Face::Icon(Icon::Select),
            "S",
            "Выбор: щёлкните предмет или эффект, затем клетку, куда его перенести. Клавиша S.",
            Command::ArmSelect,
            info.placing == Some(Placing::Select),
        ),
        button(
            Face::Icon(Icon::Brush),
            "B",
            "Кисть: рисует под курсором. Клавиша B.",
            Command::SetTool(Tool::Brush),
            tool(Tool::Brush),
        ),
        button(
            Face::Icon(Icon::Rect),
            "U",
            "Прямоугольник от нажатия до отпускания, у стены пустой внутри. Клавиша U.",
            Command::SetTool(Tool::Rect),
            tool(Tool::Rect),
        ),
        button(
            Face::Icon(Icon::Room),
            "K",
            "Комната: стены по краю, пол внутри. Клавиша K.",
            Command::SetTool(Tool::Room),
            tool(Tool::Room),
        ),
        button(
            Face::Icon(Icon::Line),
            "L",
            "Стена по точкам: щёлкайте точки, правая кнопка или Esc — конец. Клавиша L.",
            Command::SetTool(Tool::Line),
            tool(Tool::Line),
        ),
        button(
            Face::Icon(Icon::Fill),
            "F",
            "Заливка: вся область того же вида. Клавиша F.",
            Command::SetTool(Tool::Fill),
            tool(Tool::Fill),
        ),
        button(
            Face::Icon(Icon::Erase),
            "A",
            "Ластик: стирает предметы и эффекты под кистью. Клавиша A.",
            Command::ArmErase,
            info.placing == Some(Placing::Erase),
        ),
        caption("РАЗМЕР"),
    ];
    for (across, radius) in [(1, 0), (3, 1), (5, 2)] {
        out.push(button(
            Face::Size(across),
            "",
            &format!(
                "Кисть в {across} клетк{}. Клавиши [ и ].",
                if across == 1 { "у" } else { "и" }
            ),
            Command::SetBrush(radius),
            info.brush == radius,
        ));
    }
    out.push(caption("КРАСКА"));
    for (p, key) in [
        (Paint::Floor, "Z"),
        (Paint::Wall, "X"),
        (Paint::Door, "C"),
        (Paint::Void, "V"),
    ] {
        let hint = match p {
            Paint::Floor => "Рисовать пол. Клавиша Z.",
            Paint::Wall => "Рисовать стены. Клавиша X.",
            Paint::Door => "Ставить двери. Клавиша C.",
            Paint::Void => "Стирать до пустоты. Клавиша V.",
        };
        out.push(button(
            Face::Swatch(p),
            key,
            hint,
            Command::SetPaint(p),
            paint(p),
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
        "Правка: левая кнопка рисует сцену. Tab переключает.",
        Command::DrawMode,
        info.editing,
    );
    edit.group = true;
    out.push(edit);
    out.push(button(
        Face::Text("Игра".to_owned()),
        "",
        "Игра: левая кнопка открывает туман, с Shift скрывает. Tab переключает.",
        Command::FogMode,
        !info.editing,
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
        Face::Text(format!(
            "▣ Стол: {}",
            if info.table_frame {
                "рамка видна"
            } else {
                "рамка скрыта"
            }
        )),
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

/// Width of a ribbon button.
#[must_use]
pub fn button_width(face: &Face) -> f32 {
    match face {
        Face::Caption(_) => CAPTION_WIDTH,
        Face::Icon(_) | Face::Swatch(_) => RIBBON_BUTTON,
        Face::Size(_) => SIZE_WIDTH,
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layers::Layers;

    fn info() -> MenuInfo {
        MenuInfo {
            brush: 1,
            editing: true,
            tool: Tool::Room,
            paint: Paint::Wall,
            ..MenuInfo::default()
        }
    }

    fn commands(r: &[RibbonButton]) -> Vec<Command> {
        r.iter().filter_map(|b| b.command).collect()
    }

    #[test]
    fn the_ribbon_has_every_button_of_the_design_in_order() {
        let got = commands(&ribbon(&info()));
        let want = [
            Command::ArmSelect,
            Command::SetTool(Tool::Brush),
            Command::SetTool(Tool::Rect),
            Command::SetTool(Tool::Room),
            Command::SetTool(Tool::Line),
            Command::SetTool(Tool::Fill),
            Command::ArmErase,
            Command::SetBrush(0),
            Command::SetBrush(1),
            Command::SetBrush(2),
            Command::SetPaint(Paint::Floor),
            Command::SetPaint(Paint::Wall),
            Command::SetPaint(Paint::Door),
            Command::SetPaint(Paint::Void),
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
        ];
        assert_eq!(got, want);
        let captions: Vec<&str> = ribbon(&info())
            .iter()
            .filter_map(|b| match b.face {
                Face::Caption(c) => Some(c),
                _ => None,
            })
            .collect();
        assert_eq!(captions, ["ИНСТР.", "РАЗМЕР", "КРАСКА", "СЛОИ", "ВИД"]);
    }

    #[test]
    fn every_button_has_a_hint_and_tools_and_paints_their_key() {
        for b in ribbon(&info()) {
            if b.command.is_some() {
                assert!(!b.hint.is_empty(), "{b:?}");
            }
            if matches!(b.face, Face::Icon(_) | Face::Swatch(_)) {
                assert!(!b.key.is_empty(), "{b:?}");
                assert!(b.hint.contains(b.key), "{b:?}");
            }
        }
    }

    #[test]
    fn the_lit_buttons_follow_the_mode_size_and_view() {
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
                Command::SetTool(Tool::Room),
                Command::SetBrush(1),
                Command::SetPaint(Paint::Wall),
                Command::DrawMode
            ]
        );
        let game = MenuInfo {
            editing: false,
            brush: 2,
            grid: true,
            table_frame: true,
            ..info()
        };
        assert_eq!(
            lit(&game),
            [
                Command::SetBrush(2),
                Command::ToggleGrid,
                Command::FogMode,
                Command::ToggleTableFrame
            ]
        );
        let select = MenuInfo {
            placing: Some(Placing::Select),
            ..info()
        };
        assert!(lit(&select).contains(&Command::ArmSelect));
        assert!(!lit(&select).contains(&Command::SetTool(Tool::Room)));
        let erase = MenuInfo {
            placing: Some(Placing::Erase),
            ..info()
        };
        assert!(lit(&erase).contains(&Command::ArmErase));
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
        assert_eq!(label(&info()), Face::Text("▣ Стол: рамка скрыта".into()));
        let on = MenuInfo {
            table_frame: true,
            ..info()
        };
        assert_eq!(label(&on), Face::Text("▣ Стол: рамка видна".into()));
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
        let mut used: Vec<Icon> = ribbon(&info())
            .iter()
            .filter_map(|b| match b.face {
                Face::Icon(i) => Some(i),
                _ => None,
            })
            .collect();
        used.extend([Icon::Eye, Icon::EyeOff]);
        for icon in Icon::ALL {
            assert!(used.contains(&icon), "{icon:?}");
        }
    }
}
