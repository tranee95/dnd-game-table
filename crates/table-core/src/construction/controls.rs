//! One row for wall tools. The same rectangles drive picking and drawing.
use super::{RoomKind, RoomOperation, Session, WallShape};
use crate::{
    menu::Command,
    toolbar::{Rect, label_width},
    tools::Mode,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallControl {
    Axis(Option<crate::walls::WallAxis>),
    Restore,
    Mode(Mode),
    Shape(WallShape),
    Kind(RoomKind),
    Operation(RoomOperation),
    Width(u8),
    Sides(u8),
    Roughness(u8),
    Floor,
    Round,
}

#[derive(Debug)]
pub struct WallButton {
    pub action: WallControl,
    pub label: &'static str,
    pub selected: bool,
    pub rect: Rect,
}

impl Session {
    pub fn wall_control(&mut self, control: WallControl) {
        match control {
            WallControl::Axis(axis) => {
                self.tools.opening_axis = axis;
                self.tools.restore_opening = false;
                self.stroke_start = None;
            }
            WallControl::Restore => {
                self.tools.restore_opening = !self.tools.restore_opening;
                self.stroke_start = None;
            }
            WallControl::Mode(mode) => self.set_mode(Command::SetMode(mode)),
            WallControl::Shape(shape) => {
                if self.tools.tool() == crate::tools::ToolKind::Terrain {
                    self.set_mode(Command::SetMode(Mode::TerrainRect));
                }
                self.set_wall_shape(shape);
            }
            WallControl::Kind(kind) => {
                self.cancel_wall_gesture();
                if self.tools.mode() == Mode::WallCorridor {
                    self.wall_gesture.corridor_kind = kind;
                } else {
                    self.wall_gesture.room_kind = Some(kind);
                }
                self.sync_tools();
            }
            WallControl::Operation(op) => {
                self.cancel_wall_gesture();
                self.wall_gesture.operation = op;
            }
            WallControl::Width(n) => {
                self.cancel_wall_gesture();
                self.wall_gesture.width = n.clamp(1, 5);
            }
            WallControl::Sides(n) => {
                self.cancel_wall_gesture();
                self.wall_gesture.sides = n.clamp(3, 12);
            }
            WallControl::Roughness(n) => {
                self.cancel_wall_gesture();
                self.wall_gesture.roughness = n.min(6);
            }
            WallControl::Floor => self.toggle_room_floor(),
            WallControl::Round => self.toggle_wall_rounding(),
        }
    }

    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub fn wall_controls(&self, width: f32, top: f32) -> Vec<WallButton> {
        let doors = self.tools.tool() == crate::tools::ToolKind::Doors;
        let terrain = self.tools.tool() == crate::tools::ToolKind::Terrain;
        if !doors && !terrain && self.tools.tool() != crate::tools::ToolKind::Walls {
            return Vec::new();
        }
        let mode = self.tools.mode();
        let compact = width < 1190.0 || mode == Mode::WallRoom && width < 1750.;
        let mut x = 10.0;
        let mut buttons = Vec::new();
        let mut button = |action, label: &'static str, selected, gap: f32| {
            x += gap;
            let w = label_width(label, 13.0)
                + if matches!(action, WallControl::Round | WallControl::Floor) {
                    18.0
                } else {
                    0.0
                };
            buttons.push(WallButton {
                action,
                label,
                selected,
                rect: Rect {
                    x,
                    y: top + 3.0,
                    w,
                    h: 26.0,
                },
            });
            x += w + 4.0;
        };
        if doors {
            use crate::walls::WallAxis::{Horizontal, Vertical};
            for (axis, label) in [
                (None, crate::tr!("Авто", "Auto")),
                (Some(Horizontal), crate::tr!("По горизонтали", "Horizontal")),
                (Some(Vertical), crate::tr!("По вертикали", "Vertical")),
            ] {
                button(
                    WallControl::Axis(axis),
                    label,
                    !self.tools.restore_opening && self.tools.opening_axis == axis,
                    0.0,
                );
            }
            button(
                WallControl::Restore,
                crate::tr!("Снять проём", "Restore wall"),
                self.tools.restore_opening,
                12.0,
            );
        } else {
            if !terrain {
                for (m, name) in [
                    (
                        Mode::WallFreehand,
                        if width < 1200. {
                            crate::tr!("От руки", "Freehand")
                        } else {
                            Mode::WallFreehand.name()
                        },
                    ),
                    (Mode::WallLine, crate::tr!("Линия", "Line")),
                    (Mode::WallRoom, Mode::WallRoom.name()),
                    (Mode::WallCorridor, Mode::WallCorridor.name()),
                ] {
                    button(WallControl::Mode(m), name, mode == m, 0.0);
                }
            }
            if matches!(mode, Mode::WallRoom | Mode::WallCorridor) {
                for (kind, label) in [
                    (RoomKind::Building, crate::tr!("Строение", "Building")),
                    (RoomKind::Natural, crate::tr!("Природное", "Natural")),
                ] {
                    button(
                        WallControl::Kind(kind),
                        label,
                        kind == self.room_kind(),
                        if kind == RoomKind::Building { 12. } else { 0. },
                    );
                }
            }
            if mode == Mode::WallCorridor {
                let w = self.wall_gesture.width;
                for (n, label) in [
                    (1, crate::tr!("Ширина 1", "Width 1")),
                    (2, "2"),
                    (3, "3"),
                    (4, "4"),
                    (5, "5"),
                ] {
                    button(
                        WallControl::Width(n),
                        label,
                        w == n,
                        if n == 1 { 12. } else { 0. },
                    );
                }
            }
            if mode == Mode::WallRoom || terrain {
                for (shape, name, gap) in [
                    (
                        WallShape::Rectangle,
                        if compact {
                            crate::tr!("Прям.", "Rect")
                        } else {
                            crate::tr!("Прямоугольник", "Rectangle")
                        },
                        12.0,
                    ),
                    (WallShape::Circle, crate::tr!("Круг", "Circle"), 0.0),
                    (WallShape::Ellipse, crate::tr!("Эллипс", "Ellipse"), 0.0),
                    (
                        WallShape::Polygon,
                        if compact {
                            crate::tr!("Многоуг.", "Polygon")
                        } else {
                            crate::tr!("Многоугольник", "Polygon")
                        },
                        0.0,
                    ),
                    (WallShape::Points, crate::tr!("По точкам", "By points"), 0.0),
                    (WallShape::Cave, crate::tr!("Пещера", "Cave"), 0.0),
                ] {
                    button(
                        WallControl::Shape(shape),
                        name,
                        self.wall_shape() == shape && (!terrain || mode == Mode::TerrainRect),
                        gap,
                    );
                }
                if mode == Mode::WallRoom || mode == Mode::TerrainRect {
                    let digits = [
                        "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12",
                    ];
                    if self.wall_shape() == WallShape::Polygon {
                        let n = self.wall_gesture.sides;
                        button(
                            WallControl::Sides(n - 1),
                            crate::tr!("Сторон −", "Sides −"),
                            false,
                            10.,
                        );
                        button(WallControl::Sides(n), digits[n as usize], true, 0.);
                        button(WallControl::Sides(n + 1), "+", false, 0.);
                    } else if self.wall_shape() == WallShape::Cave {
                        let n = self.wall_gesture.roughness;
                        button(
                            WallControl::Roughness(n.saturating_sub(1)),
                            crate::tr!("Неровность −", "Roughness −"),
                            false,
                            10.,
                        );
                        button(WallControl::Roughness(n), digits[n as usize], true, 0.);
                        button(WallControl::Roughness(n + 1), "+", false, 0.);
                    }
                }
            }
            if mode == Mode::WallRoom {
                for (op, label) in [
                    (RoomOperation::Build, crate::tr!("Построить", "Build")),
                    (RoomOperation::Merge, crate::tr!("Объединить", "Merge")),
                    (RoomOperation::Subtract, crate::tr!("Вычесть", "Subtract")),
                ] {
                    button(
                        WallControl::Operation(op),
                        label,
                        self.room_operation() == op,
                        if op == RoomOperation::Build { 12. } else { 0. },
                    );
                }
            }
            if mode == Mode::WallRoom && self.room_operation() == RoomOperation::Build {
                button(
                    WallControl::Floor,
                    if compact {
                        crate::tr!("Пол", "Floor")
                    } else {
                        crate::tr!("Создать пол", "Add floor")
                    },
                    self.creating_room_floor(),
                    12.0,
                );
            }
            if self.building_walls()
                && (!matches!(mode, Mode::TerrainRect | Mode::WallRoom)
                    || matches!(
                        self.wall_shape(),
                        WallShape::Rectangle | WallShape::Polygon | WallShape::Points
                    ))
            {
                button(
                    WallControl::Round,
                    if compact {
                        crate::tr!("Скруглять", "Round")
                    } else {
                        crate::tr!("Скруглять углы", "Round corners")
                    },
                    self.wall_rounded(),
                    12.0,
                );
            }
        }
        let scale = (width / x).min(1.0);
        for b in &mut buttons {
            b.rect.x *= scale;
            b.rect.w *= scale;
        }
        buttons
    }
}
