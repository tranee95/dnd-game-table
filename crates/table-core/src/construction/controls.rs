//! One row for wall tools. The same rectangles drive picking and drawing.
use super::{RoomKind, RoomOperation, Session, WallShape};
use crate::{menu::Command, toolbar::Rect, tools::Mode};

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
    RemoveDividers,
    Round,
}

#[derive(Debug)]
pub struct WallButton {
    pub action: WallControl,
    pub symbol: Option<&'static str>,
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
                self.shape_options_mut().sides = n.clamp(3, 12);
            }
            WallControl::Roughness(n) => {
                self.cancel_wall_gesture();
                self.shape_options_mut().roughness = n.min(6);
            }
            WallControl::Floor => self.toggle_room_floor(),
            WallControl::RemoveDividers => {
                self.cancel_wall_gesture();
                self.wall_gesture.operation = if self.room_operation() == RoomOperation::Merge {
                    RoomOperation::Build
                } else {
                    RoomOperation::Merge
                };
            }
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
        let mut x = 10.0;
        let mut buttons = Vec::new();
        let mut button =
            |action, label: &'static str, symbol: Option<&'static str>, selected, gap: f32| {
                x += gap;
                let w = if symbol.is_some() { 28. } else { 32. };
                buttons.push(WallButton {
                    action,
                    label,
                    symbol,
                    selected,
                    rect: Rect {
                        x,
                        y: top + 3.,
                        w,
                        h: 26.,
                    },
                });
                x += w + 3.0;
            };
        let digits = [
            "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12",
        ];
        if doors {
            use crate::walls::WallAxis::{Horizontal, Vertical};
            for (axis, hint) in [
                (
                    None,
                    crate::tr!(
                        "Авто · подобрать направление проёма по стене",
                        "Auto · fit the opening to the wall"
                    ),
                ),
                (
                    Some(Horizontal),
                    crate::tr!(
                        "Горизонтальный проём · проход сверху вниз",
                        "Horizontal opening · cross from top to bottom"
                    ),
                ),
                (
                    Some(Vertical),
                    crate::tr!(
                        "Вертикальный проём · проход слева направо",
                        "Vertical opening · cross from left to right"
                    ),
                ),
            ] {
                button(
                    WallControl::Axis(axis),
                    hint,
                    None,
                    !self.tools.restore_opening && self.tools.opening_axis == axis,
                    0.,
                );
            }
            button(
                WallControl::Restore,
                crate::tr!(
                    "Снять проём · восстановить исходную стену",
                    "Remove opening · restore the original wall"
                ),
                None,
                self.tools.restore_opening,
                12.,
            );
        } else {
            if !terrain {
                for (m, hint) in [
                    (
                        Mode::WallFreehand,
                        crate::tr!(
                            "Произвольная стена · ведите мышью с зажатой ЛКМ",
                            "Freehand wall · hold and drag to draw"
                        ),
                    ),
                    (
                        Mode::WallLine,
                        crate::tr!(
                            "Линия · соединяйте точки прямыми стенами",
                            "Line · join points with straight walls"
                        ),
                    ),
                    (
                        Mode::WallRoom,
                        crate::tr!(
                            "Комната · выберите форму и нарисуйте помещение",
                            "Room · select a shape and draw a room"
                        ),
                    ),
                    (
                        Mode::WallCorridor,
                        crate::tr!(
                            "Коридор · соединить комнаты проходом с боковыми стенами",
                            "Corridor · connect rooms with a walled passage"
                        ),
                    ),
                ] {
                    button(WallControl::Mode(m), hint, None, mode == m, 0.);
                }
            }
            if matches!(mode, Mode::WallRoom | Mode::WallCorridor) {
                button(
                    WallControl::Kind(RoomKind::Building),
                    crate::tr!(
                        "Строение · обычные стены и крыша",
                        "Building · use walls and roofing"
                    ),
                    None,
                    self.room_kind() == RoomKind::Building,
                    12.,
                );
                button(
                    WallControl::Kind(RoomKind::Natural),
                    crate::tr!(
                        "Природное · скальные стены и природное покрытие",
                        "Natural · use rock walls and natural cover"
                    ),
                    None,
                    self.room_kind() == RoomKind::Natural,
                    0.,
                );
            }
            if mode == Mode::WallCorridor {
                for n in 1..=5 {
                    button(
                        WallControl::Width(n),
                        crate::tr!(
                            "Ширина прохода в клетках без учёта стен",
                            "Passage width in cells, excluding walls"
                        ),
                        Some(digits[usize::from(n)]),
                        self.wall_gesture.width == n,
                        if n == 1 { 12. } else { 0. },
                    );
                }
            }
            if mode == Mode::WallRoom || terrain {
                let drawing = mode == Mode::WallRoom || mode == Mode::TerrainRect;
                for (shape, hint) in [
                    (
                        WallShape::Rectangle,
                        crate::tr!(
                            "Прямоугольник · тяните от угла к углу",
                            "Rectangle · drag between opposite corners"
                        ),
                    ),
                    (
                        WallShape::Circle,
                        crate::tr!(
                            "Круг · тяните от центра к краю",
                            "Circle · drag from center to rim"
                        ),
                    ),
                    (
                        WallShape::Ellipse,
                        crate::tr!(
                            "Эллипс · растяните рамку по диагонали",
                            "Ellipse · drag across the bounding box"
                        ),
                    ),
                    (
                        WallShape::Polygon,
                        crate::tr!(
                            "Многоугольник · тяните от центра к вершине",
                            "Polygon · drag from center to vertex"
                        ),
                    ),
                    (
                        WallShape::Points,
                        crate::tr!(
                            "По точкам · замкните контур на первой точке",
                            "By points · click the first point to close the shape"
                        ),
                    ),
                    (
                        WallShape::Cave,
                        crate::tr!(
                            "Пещера · нарисовать область с неровным краем",
                            "Cave · draw a region with an irregular edge"
                        ),
                    ),
                ] {
                    button(
                        WallControl::Shape(shape),
                        hint,
                        None,
                        drawing && self.wall_shape() == shape,
                        if shape == WallShape::Rectangle {
                            12.
                        } else {
                            0.
                        },
                    );
                }
                if drawing && self.wall_shape() == WallShape::Polygon {
                    let n = self.wall_gesture.options(mode).sides;
                    button(
                        WallControl::Sides(n - 1),
                        crate::tr!("Уменьшить число сторон", "Decrease side count"),
                        Some("−"),
                        false,
                        12.,
                    );
                    button(
                        WallControl::Sides(n),
                        crate::tr!("Число сторон многоугольника", "Polygon side count"),
                        Some(digits[usize::from(n)]),
                        true,
                        0.,
                    );
                    button(
                        WallControl::Sides(n + 1),
                        crate::tr!("Увеличить число сторон", "Increase side count"),
                        Some("+"),
                        false,
                        0.,
                    );
                } else if drawing && self.wall_shape() == WallShape::Cave {
                    let n = self.wall_gesture.options(mode).roughness;
                    button(
                        WallControl::Roughness(n.saturating_sub(1)),
                        crate::tr!("Сделать края пещеры ровнее", "Smooth the cave outline"),
                        Some("−"),
                        false,
                        12.,
                    );
                    button(
                        WallControl::Roughness(n),
                        crate::tr!("Неровность краёв пещеры", "Cave roughness"),
                        Some(digits[usize::from(n)]),
                        true,
                        0.,
                    );
                    button(
                        WallControl::Roughness(n + 1),
                        crate::tr!(
                            "Сделать края пещеры неровнее",
                            "Make the cave outline rougher"
                        ),
                        Some("+"),
                        false,
                        0.,
                    );
                }
            }
            if mode == Mode::WallRoom {
                button(
                    WallControl::Floor,
                    crate::tr!(
                        "Создать пол · заполнить комнату при рисовании",
                        "Add floor · fill the room while drawing"
                    ),
                    None,
                    self.creating_room_floor(),
                    12.,
                );
                button(
                    WallControl::RemoveDividers,
                    crate::tr!(
                        "Убирать стены при пересечении",
                        "Remove walls where rooms overlap"
                    ),
                    None,
                    self.room_operation() == RoomOperation::Merge,
                    0.,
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
                    crate::tr!(
                        "Скруглять углы · переключить между плавными и острыми углами",
                        "Round corners · switch between curved and sharp corners"
                    ),
                    None,
                    self.wall_rounded(),
                    12.,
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
