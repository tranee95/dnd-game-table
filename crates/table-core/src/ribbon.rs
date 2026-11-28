//! The ribbon under the menu bar: square buttons with pixel icons, the key in the corner and
//! a hint on hover. It holds the same commands as the old button row, plus the brush size,
//! and shows the materials as texture swatches.

use crate::edit::{Paint, Tool};
use crate::menu::{Command, MenuInfo};
use crate::toolbar::{BarLayout, toolbar};

/// Side of a square ribbon button.
pub const RIBBON_BUTTON: f32 = 40.0;
/// Width of the brush size shown between its minus and plus.
pub const RIBBON_NUMBER: f32 = 28.0;
/// Side of an icon in its own pixels; drawn twice as big.
pub const ICON_SIDE: usize = 16;

/// A picture on a ribbon button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Fog,
    Draw,
    Brush,
    Rect,
    Room,
    Line,
    Fill,
    Smaller,
    Bigger,
    TurnLeft,
    TurnRight,
    Light,
    Theme,
}

impl Icon {
    pub const ALL: [Self; 13] = [
        Self::Fog,
        Self::Draw,
        Self::Brush,
        Self::Rect,
        Self::Room,
        Self::Line,
        Self::Fill,
        Self::Smaller,
        Self::Bigger,
        Self::TurnLeft,
        Self::TurnRight,
        Self::Light,
        Self::Theme,
    ];
}

/// What a ribbon button shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Icon(Icon),
    /// The texture this material is drawn with.
    Swatch(Paint),
    /// A number that is not pressed: the brush size.
    Number(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RibbonButton {
    pub face: Face,
    /// The key that does the same, shown in the button's corner; empty when there is none.
    pub key: &'static str,
    pub hint: String,
    /// `None` for what is only shown.
    pub command: Option<Command>,
    /// Lit: this is what the left button does now.
    pub active: bool,
    /// Starts a new group, with a wider gap before it.
    pub group: bool,
}

/// The icon and key of a command of the button row.
const fn face_of(command: Command) -> Option<(Face, &'static str)> {
    Some(match command {
        Command::FogMode => (Face::Icon(Icon::Fog), "Tab"),
        Command::DrawMode => (Face::Icon(Icon::Draw), "Tab"),
        Command::SetTool(Tool::Brush) => (Face::Icon(Icon::Brush), "B"),
        Command::SetTool(Tool::Rect) => (Face::Icon(Icon::Rect), "U"),
        Command::SetTool(Tool::Room) => (Face::Icon(Icon::Room), "K"),
        Command::SetTool(Tool::Line) => (Face::Icon(Icon::Line), "L"),
        Command::SetTool(Tool::Fill) => (Face::Icon(Icon::Fill), "F"),
        Command::SetPaint(Paint::Floor) => (Face::Swatch(Paint::Floor), "Z"),
        Command::SetPaint(Paint::Wall) => (Face::Swatch(Paint::Wall), "X"),
        Command::SetPaint(Paint::Door) => (Face::Swatch(Paint::Door), "C"),
        Command::SetPaint(Paint::Void) => (Face::Swatch(Paint::Void), "V"),
        Command::TurnCounterclockwise => (Face::Icon(Icon::TurnLeft), "<"),
        Command::TurnClockwise => (Face::Icon(Icon::TurnRight), ">"),
        Command::NextLight => (Face::Icon(Icon::Light), "N"),
        Command::NextTheme => (Face::Icon(Icon::Theme), "T"),
        _ => return None,
    })
}

/// The ribbon: the button row's commands as icons and swatches, the brush size after the
/// tools.
#[must_use]
pub fn ribbon(info: &MenuInfo) -> Vec<RibbonButton> {
    let mut out = Vec::new();
    for b in toolbar(info) {
        let Some((face, key)) = face_of(b.command) else {
            continue;
        };
        if b.command == Command::SetPaint(Paint::Floor) {
            out.push(RibbonButton {
                face: Face::Icon(Icon::Smaller),
                key: "[",
                hint: "Кисть меньше. Клавиша [.".to_owned(),
                command: Some(Command::BrushSmaller),
                active: false,
                group: true,
            });
            out.push(RibbonButton {
                face: Face::Number(info.brush),
                key: "",
                hint: format!("Размер кисти: {}.", info.brush),
                command: None,
                active: false,
                group: false,
            });
            out.push(RibbonButton {
                face: Face::Icon(Icon::Bigger),
                key: "]",
                hint: "Кисть больше. Клавиша ].".to_owned(),
                command: Some(Command::BrushBigger),
                active: false,
                group: false,
            });
        }
        out.push(RibbonButton {
            face,
            key,
            hint: b.hint,
            command: Some(b.command),
            active: b.active,
            group: b.group,
        });
    }
    out
}

/// Where each ribbon button lies, wrapping onto a new row in a narrow window.
#[must_use]
pub fn ribbon_layout(buttons: &[RibbonButton], left: f32, top: f32, max_width: f32) -> BarLayout {
    let widths: Vec<f32> = buttons
        .iter()
        .map(|b| match b.face {
            Face::Number(_) => RIBBON_NUMBER,
            Face::Icon(_) | Face::Swatch(_) => RIBBON_BUTTON,
        })
        .collect();
    let groups: Vec<bool> = buttons.iter().map(|b| b.group).collect();
    BarLayout::place_high(&widths, &groups, left, top, max_width, RIBBON_BUTTON)
}

/// The icon as rows of `#` (drawn) and `.` (clear), [`ICON_SIDE`] by [`ICON_SIDE`].
#[must_use]
#[allow(clippy::too_many_lines)]
pub const fn icon_rows(icon: Icon) -> [&'static str; ICON_SIDE] {
    match icon {
        // A cloud over an eye: fog the GM opens.
        Icon::Fog => [
            "................",
            ".....####.......",
            "...##....##.....",
            "..#........###..",
            ".#............#.",
            ".#............#.",
            "..############..",
            "................",
            "................",
            "....########....",
            "..##...##...##..",
            ".#....####....#.",
            "..##...##...##..",
            "....########....",
            "................",
            "................",
        ],
        // A pencil.
        Icon::Draw => [
            "................",
            "...........##...",
            "..........#..#..",
            ".........#..##..",
            "........#..#.#..",
            ".......#..#.#...",
            "......#..#.#....",
            ".....#..#.#.....",
            "....#..#.#......",
            "...#..#.#.......",
            "...##..#........",
            "...#.##.........",
            "...###..........",
            "...##...........",
            "................",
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
        Icon::Smaller => [
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "...##########...",
            "...##########...",
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
        ],
        Icon::Bigger => [
            "................",
            "................",
            "................",
            "................",
            ".......##.......",
            ".......##.......",
            ".......##.......",
            "...##########...",
            "...##########...",
            ".......##.......",
            ".......##.......",
            ".......##.......",
            "................",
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
        // A sun.
        Icon::Light => [
            "................",
            ".......#........",
            "..#....#....#...",
            "...#.......#....",
            "......###.......",
            ".....#####......",
            "....#######.....",
            "##..#######..##.",
            "....#######.....",
            ".....#####......",
            "......###.......",
            "...#.......#....",
            "..#....#....#...",
            ".......#........",
            "................",
            "................",
        ],
        // Three swatches: the next set of textures.
        Icon::Theme => [
            "................",
            "................",
            ".######.........",
            ".#....#.........",
            ".#.##.#.........",
            ".#....######....",
            ".######....#....",
            "......#.##.#....",
            "......#....#####",
            "......######...#",
            "..........#.##.#",
            "..........#....#",
            "..........######",
            "................",
            "................",
            "................",
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::Placing;

    fn info() -> MenuInfo {
        MenuInfo {
            brush: 3,
            editing: true,
            tool: Tool::Room,
            paint: Paint::Wall,
            ..MenuInfo::default()
        }
    }

    #[test]
    fn the_ribbon_keeps_every_command_of_the_button_row() {
        let got: Vec<Command> = ribbon(&info()).iter().filter_map(|b| b.command).collect();
        for b in toolbar(&info()) {
            assert!(got.contains(&b.command), "{:?}", b.command);
        }
        assert!(got.contains(&Command::BrushSmaller) && got.contains(&Command::BrushBigger));
    }

    #[test]
    fn every_button_has_a_hint_and_a_pressed_one_its_key() {
        for b in ribbon(&info()) {
            assert!(!b.hint.is_empty(), "{b:?}");
            if b.command.is_some() {
                assert!(!b.key.is_empty(), "{b:?}");
            }
        }
    }

    #[test]
    fn the_brush_size_sits_between_minus_and_plus_after_the_tools() {
        let r = ribbon(&info());
        let at = |c: Command| r.iter().position(|b| b.command == Some(c)).unwrap();
        let size = r
            .iter()
            .position(|b| b.face == Face::Number(3))
            .expect("brush size shown");
        assert_eq!(at(Command::BrushSmaller) + 1, size);
        assert_eq!(size + 1, at(Command::BrushBigger));
        assert!(at(Command::SetTool(Tool::Fill)) < at(Command::BrushSmaller));
        assert!(at(Command::BrushBigger) < at(Command::SetPaint(Paint::Floor)));
        assert!(r[at(Command::BrushSmaller)].group, "a group of its own");
    }

    #[test]
    fn materials_show_as_swatches_and_the_lit_buttons_follow_the_mode() {
        let r = ribbon(&info());
        for p in [Paint::Floor, Paint::Wall, Paint::Door, Paint::Void] {
            let b = r
                .iter()
                .find(|b| b.command == Some(Command::SetPaint(p)))
                .unwrap();
            assert_eq!(b.face, Face::Swatch(p));
        }
        let lit: Vec<Command> = r
            .iter()
            .filter(|b| b.active)
            .filter_map(|b| b.command)
            .collect();
        assert_eq!(
            lit,
            [
                Command::DrawMode,
                Command::SetTool(Tool::Room),
                Command::SetPaint(Paint::Wall)
            ]
        );
        let placing = MenuInfo {
            placing: Some(Placing::Prop),
            ..info()
        };
        assert!(!ribbon(&placing).iter().any(|b| b.active));
    }

    #[test]
    fn ribbon_buttons_are_square_and_wrap_in_a_narrow_window() {
        let r = ribbon(&info());
        let wide = ribbon_layout(&r, 16.0, 40.0, 1500.0);
        assert_eq!(wide.len(), r.len());
        assert!((wide.height() - RIBBON_BUTTON).abs() < 0.01, "one row");
        let first = wide.rect(0);
        assert!((first.w - RIBBON_BUTTON).abs() < 0.01 && (first.h - RIBBON_BUTTON).abs() < 0.01);
        let narrow = ribbon_layout(&r, 16.0, 40.0, 400.0);
        assert!(narrow.height() > RIBBON_BUTTON, "wraps");
        for i in 0..narrow.len() {
            let b = narrow.rect(i);
            assert!(b.x + b.w <= 416.0 + 0.01);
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
    fn every_icon_command_of_the_ribbon_has_its_own_icon() {
        let icons: Vec<Icon> = ribbon(&info())
            .iter()
            .filter_map(|b| match b.face {
                Face::Icon(i) => Some(i),
                _ => None,
            })
            .collect();
        for icon in Icon::ALL {
            assert_eq!(icons.iter().filter(|&&i| i == icon).count(), 1, "{icon:?}");
        }
    }
}
