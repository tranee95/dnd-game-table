//! Signed pointer positions are relative to the unchanged grid until mouse-up.
use super::{
    Campaign, CampaignSceneId, Cell, CellKind, CellPos, Change, Construction, ConstructionError,
    Growth, MAX_SIDE, Session, WallDetail, WallPath,
};
use crate::{edit::Paint, tools::Mode};

type Point = (i64, i64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WallShape {
    #[default]
    Rectangle,
    Circle,
}

#[derive(Clone, Copy, Debug)]
pub enum WallEvent {
    Press(Point),
    Move(Point),
    /// Move the center by the same delta as the pointer, keeping the radius.
    Translate(Point),
    Release(Point),
}

#[derive(Debug)]
pub(crate) struct WallGesture {
    pub(super) moving: Option<super::reposition::MovingCircle>,
    shape: WallShape,
    floor: bool,
    rounded: bool,
    trail: Vec<Point>,
    start: Option<Point>,
    end: Option<Point>,
    held: bool,
    label: String,
    conflict: Option<CellPos>,
}

impl Default for WallGesture {
    fn default() -> Self {
        Self {
            shape: WallShape::Rectangle,
            floor: true,
            rounded: true,
            trail: Vec::new(),
            moving: None,
            start: None,
            end: None,
            held: false,
            label: String::new(),
            conflict: None,
        }
    }
}

impl Session {
    pub fn set_room_floor(&mut self, theme: crate::scene::ThemeId, look: u8) {
        self.cancel_wall_gesture();
        self.terrain = Paint::Floor;
        self.terrain_theme = Some(theme);
        self.terrain_look = look;
    }
    #[must_use]
    pub fn building_walls(&self) -> bool {
        matches!(
            self.tools.mode(),
            Mode::WallFreehand | Mode::WallRoom | Mode::WallLine
        )
    }
    #[must_use]
    pub const fn wall_shape(&self) -> WallShape {
        self.wall_gesture.shape
    }
    #[must_use]
    pub const fn wall_rounded(&self) -> bool {
        self.wall_gesture.rounded
    }
    #[must_use]
    pub const fn wall_active(&self) -> bool {
        self.wall_gesture.start.is_some()
    }
    #[must_use]
    pub const fn wall_endpoint(&self) -> Option<(i64, i64)> {
        self.wall_gesture.end
    }
    #[must_use]
    pub fn wall_center(&self) -> Option<Point> {
        if !self.drawing_circle() {
            return None;
        }
        if self.wall_gesture.moving.is_some() {
            self.wall_gesture.end
        } else {
            self.wall_gesture.start
        }
    }

    #[must_use]
    pub fn drawing_circle(&self) -> bool {
        self.wall_shape() == WallShape::Circle && self.tools.mode() == Mode::WallRoom
    }

    #[must_use]
    pub fn creating_room_floor(&self) -> bool {
        self.tools.mode() == Mode::WallRoom && self.wall_gesture.floor
    }

    pub(super) fn toggle_room_floor(&mut self) {
        self.cancel_wall_gesture();
        self.wall_gesture.floor = !self.wall_gesture.floor;
    }

    #[must_use]
    pub fn moving_circle(&self) -> bool {
        self.wall_gesture.moving.is_some()
    }
    #[must_use]
    pub const fn wall_held(&self) -> bool {
        self.wall_gesture.held
    }
    #[must_use]
    pub fn wall_label(&self) -> &str {
        &self.wall_gesture.label
    }
    #[must_use]
    pub const fn wall_conflict(&self) -> Option<CellPos> {
        self.wall_gesture.conflict
    }

    pub fn set_wall_shape(&mut self, shape: WallShape) {
        self.cancel_wall_gesture();
        self.wall_gesture.shape = shape;
    }

    pub fn toggle_wall_rounding(&mut self) {
        self.cancel_wall_gesture();
        self.wall_gesture.rounded = !self.wall_gesture.rounded;
    }

    pub fn cancel_wall_gesture(&mut self) {
        self.construction = None;
        self.wall_gesture = WallGesture {
            shape: self.wall_shape(),
            floor: self.wall_gesture.floor,
            rounded: self.wall_rounded(),
            ..WallGesture::default()
        };
    }

    fn wall_error(&mut self, error: ConstructionError) {
        self.construction = None;
        match error {
            ConstructionError::Bounds => crate::tr!(
                "Растяните фигуру в пределах 1000 × 1000 клеток",
                "Drag within the 1000 × 1000 cell limit"
            ),
            ConstructionError::FixedGrid => crate::tr!(
                "За границей карты · расширение выключено",
                "Outside the map · expansion is off"
            ),
            ConstructionError::Conflict(pos) => {
                self.wall_gesture.conflict = Some(pos);
                match self.scene.cell(pos).map(|c| c.kind) {
                    Some(
                        CellKind::GateLeaf { .. }
                        | CellKind::Gate { .. }
                        | CellKind::Door { .. }
                        | CellKind::Window,
                    ) => crate::tr!("Здесь есть проём", "Opening in the way"),
                    Some(CellKind::Wall) if self.moving_circle() => {
                        crate::tr!("Здесь уже есть стена", "Wall in the way")
                    }
                    _ if self.scene.stair_at(self.scene.landing(pos)).is_some() => {
                        crate::tr!("Здесь лестница", "Stairs in the way")
                    }
                    _ if self.scene.object_at(pos).is_some() => {
                        crate::tr!("Здесь стоит предмет", "Object in the way")
                    }
                    _ => crate::tr!(
                        "Здесь ограждение, вырез или повреждённая стена",
                        "Railing, floor opening or damaged wall in the way"
                    ),
                }
            }
            ConstructionError::Stale => crate::tr!(
                "Карта изменилась · начните заново",
                "Map changed · start again"
            ),
            ConstructionError::Save(_) => crate::tr!(
                "Построение невозможно сохранить",
                "Cannot save this construction"
            ),
        }
        .clone_into(&mut self.wall_gesture.label);
    }

    /// Returns the offset to apply to the GM camera after a successful release.
    pub fn wall_event(
        &mut self,
        event: WallEvent,
        target: Option<(&Campaign, CampaignSceneId)>,
    ) -> Option<Growth> {
        if !self.building_walls() {
            return None;
        }
        let line = self.tools.mode() == Mode::WallLine;
        let end = match event {
            WallEvent::Press(p) => {
                if !line || self.wall_gesture.start.is_none() {
                    self.cancel_wall_gesture();
                    if self.drawing_circle() {
                        self.wall_gesture.moving = self.lift_circle(p);
                    }
                    self.wall_gesture.start = Some(p);
                }
                self.wall_gesture.held = true;
                p
            }
            WallEvent::Translate(p) => {
                if self.drawing_circle()
                    && self.wall_held()
                    && !self.moving_circle()
                    && let (Some(a), Some(b)) = (self.wall_gesture.start, self.wall_gesture.end)
                    && a != b
                {
                    self.wall_gesture.start = Some((
                        a.0.saturating_add(p.0.saturating_sub(b.0)),
                        a.1.saturating_add(p.1.saturating_sub(b.1)),
                    ));
                }
                p
            }
            WallEvent::Move(p) => p,
            WallEvent::Release(p) if self.wall_held() => p,
            WallEvent::Release(_) => return None,
        };
        let start = self.wall_gesture.start?;
        if self.wall_gesture.end != Some(end) {
            if self.tools.mode() == Mode::WallFreehand {
                self.wall_gesture.trail.push(end);
            }
            self.wall_gesture.end = Some(end);
            self.wall_gesture.conflict = None;
            if let Err(error) = self.plan_drag(start, end) {
                self.wall_error(error);
            }
        }
        if !matches!(event, WallEvent::Release(_)) {
            return None;
        }
        self.wall_gesture.held = false;
        if self.moving_circle() && start == end {
            self.cancel_wall_gesture();
            return None;
        }
        let growth = self.construction_preview().map(|d| d.growth);
        if growth.is_none() {
            self.wall_gesture.moving = None;
        }
        if growth.is_none() && (!line || start == end) {
            self.wall_gesture.start = None;
        }
        let growth = growth?;
        if let Err(error) = self.commit_construction(target) {
            self.cancel_wall_gesture();
            self.wall_error(error);
            return None;
        }
        self.cancel_wall_gesture();
        if line {
            self.wall_gesture.start = Some((
                end.0 + i64::from(growth.shift_x),
                end.1 + i64::from(growth.shift_y),
            ));
        }
        Some(growth)
    }

    fn plan_drag(&mut self, start: Point, end: Point) -> Result<(), ConstructionError> {
        if self
            .construction
            .as_ref()
            .is_some_and(|d| d.source != self.scene)
        {
            self.wall_gesture.start = None;
            return Err(ConstructionError::Stale);
        }
        let mode = self.tools.mode();
        let room = self.creating_room_floor();
        if let Some(moving) = self.wall_gesture.moving.as_ref() {
            let plan = &moving.plan;
            self.wall_gesture.label = dimensions(
                plan,
                room,
                true,
                plan.changes
                    .iter()
                    .filter(|c| c.cell.kind == CellKind::Floor)
                    .count(),
            );
            self.construction = Some(moving.preview(&self.scene, end)?);
            return Ok(());
        }
        let wall = Cell {
            kind: CellKind::Wall,
            theme: self.wall_theme.unwrap_or(self.scene.theme),
            look: self.wall_look,
        };
        let floor = Cell {
            kind: CellKind::Floor,
            theme: self
                .terrain_theme
                .filter(|_| self.terrain == Paint::Floor)
                .unwrap_or(self.scene.theme),
            look: if self.terrain == Paint::Floor {
                self.terrain_look
            } else {
                0
            },
        };
        let (mut plan, origin) = self
            .wall_gesture
            .build(start, end, wall, floor, mode)
            .ok_or(ConstructionError::Bounds)?;
        let inside = plan
            .changes
            .iter()
            .filter(|c| c.cell.kind == CellKind::Floor)
            .count();
        self.wall_gesture.label = if mode == Mode::WallFreehand {
            format!("{} {}", plan.changes.len(), crate::tr!("кл.", "cells"))
        } else {
            dimensions(&plan, room, self.drawing_circle(), inside)
        };
        plan.changes
            .retain(|c| room || c.cell.kind == CellKind::Wall);
        // Keep the existing palette behaviour when no explicit material was chosen.
        for change in &mut plan.changes {
            let theme = if change.cell.kind == CellKind::Wall {
                self.wall_theme
            } else {
                self.terrain_theme.filter(|_| self.terrain == Paint::Floor)
            };
            if theme.is_none()
                && let Ok(x) = u32::try_from(origin.0 + i64::from(change.pos.x))
                && let Ok(y) = u32::try_from(origin.1 + i64::from(change.pos.y))
                && let Some(cell) = self.scene.cell(CellPos::new(x, y))
            {
                change.cell.theme = cell.theme;
            }
        }
        self.preview_construction(&plan, origin)?;
        Ok(())
    }
}

fn dimensions(plan: &Construction, room: bool, circle: bool, inside: usize) -> String {
    use std::fmt::Write;
    let (w, h) = (plan.width, plan.height);
    let cells = crate::tr!("кл.", "cells");
    let ft = crate::tr!("фт.", "ft");
    let mut label = if circle {
        format!("Ø {w} {cells} · {} {ft}", w * 5)
    } else {
        format!("{w} × {h} {cells} · {} × {} {ft}", w * 5, h * 5)
    };
    if room {
        if inside == 0 {
            label.push_str(crate::tr!(
                " · Нет места для пола",
                " · No space for a floor"
            ));
        } else {
            let _ = write!(
                label,
                " · {} {inside} {cells}",
                crate::tr!("внутри", "inside")
            );
        }
    }
    label
}

impl WallGesture {
    fn build(
        &self,
        a: Point,
        b: Point,
        wall: Cell,
        floor: Cell,
        mode: Mode,
    ) -> Option<(Construction, Point)> {
        if mode == Mode::WallFreehand {
            return freehand(&self.trail, wall, self.rounded);
        }
        let dx = u32::try_from(a.0.abs_diff(b.0)).ok()?;
        let dy = u32::try_from(a.1.abs_diff(b.1)).ok()?;
        if dx >= MAX_SIDE
            || dy >= MAX_SIDE
            || [a.0, a.1, b.0, b.1]
                .iter()
                .any(|v| v.unsigned_abs() >= u64::from(MAX_SIDE))
        {
            return None;
        }
        let origin = (a.0.min(b.0), a.1.min(b.1));
        if mode == Mode::WallLine && a != b {
            let local = |p: Point| {
                Some(CellPos::new(
                    u32::try_from(p.0 - origin.0).ok()?,
                    u32::try_from(p.1 - origin.1).ok()?,
                ))
            };
            return Some((
                Construction::line(local(a)?, local(b)?, wall, self.rounded)?,
                origin,
            ));
        }
        if mode != Mode::WallLine && self.shape == WallShape::Circle {
            let d = dx * dx + dy * dy;
            let r = (d + d.isqrt()).isqrt();
            let offset = i64::from(r);
            return Some((
                Construction::circle(r, wall, floor)?,
                (a.0 - offset, a.1 - offset),
            ));
        }
        Some((
            rectangle(
                dx,
                dy,
                wall,
                floor,
                self.rounded,
                self.floor && mode == Mode::WallRoom,
            ),
            origin,
        ))
    }
}

/// Keep the complete stroke in the original grid, including excursions left
/// and above it. Crossings and retraced sections only paint each cell once.
fn freehand(trail: &[Point], wall: Cell, rounded: bool) -> Option<(Construction, Point)> {
    let mut min = *trail.first()?;
    let mut max = min;
    for &(x, y) in trail {
        if x.unsigned_abs().max(y.unsigned_abs()) >= u64::from(MAX_SIDE) {
            return None;
        }
        min = (min.0.min(x), min.1.min(y));
        max = (max.0.max(x), max.1.max(y));
    }
    let local = |p: Point| {
        Some(CellPos::new(
            u32::try_from(p.0 - min.0).ok()?,
            u32::try_from(p.1 - min.1).ok()?,
        ))
    };
    let last = local(max)?;
    if last.x >= MAX_SIDE || last.y >= MAX_SIDE {
        return None;
    }
    let mut changes = Vec::new();
    if trail.len() == 1 {
        changes.push(Change {
            pos: local(min)?,
            cell: wall,
            detail: None,
        });
    }
    let mut seen = std::collections::HashSet::new();
    for pair in trail.windows(2) {
        let a = local(pair[0])?;
        let b = local(pair[1])?;
        let (from, to) = (a.min(b), a.max(b));
        let detail = Some(WallDetail {
            path: WallPath::Line { from, to },
            rounded,
            opening: None,
        });
        for pos in crate::edit::line_cells(from, to) {
            if seen.insert(pos) {
                changes.push(Change {
                    pos,
                    cell: wall,
                    detail,
                });
            }
        }
    }
    Some((
        Construction {
            width: last.x + 1,
            height: last.y + 1,
            changes,
        },
        min,
    ))
}

fn rectangle(dx: u32, dy: u32, wall: Cell, floor: Cell, rounded: bool, room: bool) -> Construction {
    let mut changes = Vec::new();
    for y in 0..=dy {
        for x in 0..=dx {
            let edge = x == 0 || y == 0 || x == dx || y == dy;
            if !edge && !room {
                continue;
            }
            let (from, to) = if (y == 0 || y == dy) && dx > 0 {
                (CellPos::new(0, y), CellPos::new(dx, y))
            } else {
                (CellPos::new(x, 0), CellPos::new(x, dy))
            };
            let detail = (edge && from != to).then_some(WallDetail {
                path: WallPath::Line { from, to },
                rounded,
                opening: None,
            });
            changes.push(Change {
                pos: CellPos::new(x, y),
                cell: if edge { wall } else { floor },
                detail,
            });
        }
    }
    Construction {
        width: dx + 1,
        height: dy + 1,
        changes,
    }
}
