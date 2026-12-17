//! One row for wall tools. The same rectangles drive picking and drawing.
use super::{Session, WallShape};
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
            WallControl::Shape(shape) => self.set_wall_shape(shape),
            WallControl::Floor => self.toggle_room_floor(),
            WallControl::Round => self.toggle_wall_rounding(),
        }
    }

    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub fn wall_controls(&self, width: f32, top: f32) -> Vec<WallButton> {
        let doors = self.tools.tool() == crate::tools::ToolKind::Doors;
        if !doors && self.tools.tool() != crate::tools::ToolKind::Walls {
            return Vec::new();
        }
        let mode = self.tools.mode();
        let compact = width < 850.0;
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
            for (m, name) in [
                (Mode::WallFreehand, Mode::WallFreehand.name()),
                (Mode::WallLine, crate::tr!("Линия", "Line")),
                (Mode::WallRoom, Mode::WallRoom.name()),
            ] {
                button(WallControl::Mode(m), name, mode == m, 0.0);
            }
            if mode == Mode::WallRoom {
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
                ] {
                    button(
                        WallControl::Shape(shape),
                        name,
                        self.wall_shape() == shape,
                        gap,
                    );
                }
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
            if self.building_walls() && !self.drawing_circle() {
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
