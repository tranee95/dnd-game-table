//! Signed pointer positions are relative to the unchanged grid until mouse-up.
use super::{
    Campaign, CampaignSceneId, Cell, CellKind, CellPos, Change, Construction, ConstructionError,
    Growth, MAX_SIDE, Session, WallDetail, WallPath,
};
use super::{RoomKind, RoomOperation};
use crate::{edit::Paint, tools::Mode};

type Point = (i64, i64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WallShape {
    #[default]
    Rectangle,
    Circle,
    Ellipse,
    Polygon,
    Points,
    Cave,
}

#[derive(Clone, Copy, Debug)]
pub enum WallEvent {
    Press(Point),
    Move(Point),
    /// Move the center by the same delta as the pointer, keeping the radius.
    Translate(Point),
    Release(Point),
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ShapeOptions {
    pub(super) sides: u8,
    pub(super) roughness: u8,
    rounded: bool,
}
impl Default for ShapeOptions {
    fn default() -> Self {
        Self {
            sides: 6,
            roughness: 3,
            rounded: true,
        }
    }
}

#[derive(Debug)]
pub(crate) struct WallGesture {
    pub(super) moving: Option<super::reposition::MovingCircle>,
    shape: WallShape,
    pub(super) room_kind: Option<RoomKind>,
    pub(super) corridor_kind: RoomKind,
    pub(crate) natural_wall: Option<(crate::scene::ThemeId, u8)>,
    pub(crate) natural_floor: Option<(crate::scene::ThemeId, u8)>,
    pub(super) building_floor: Option<(crate::scene::ThemeId, u8)>,
    terrain_shape: WallShape,
    walls: ShapeOptions,
    surfaces: ShapeOptions,
    floor: bool,
    pub(super) operation: RoomOperation,
    pub(super) width: u8,
    previous: Option<Point>,
    passage: super::corridor::Passage,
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
            room_kind: None,
            corridor_kind: RoomKind::Building,
            natural_wall: None,
            natural_floor: None,
            building_floor: None,
            terrain_shape: WallShape::Rectangle,
            walls: ShapeOptions::default(),
            surfaces: ShapeOptions::default(),
            floor: true,
            operation: RoomOperation::Merge,
            width: 1,
            previous: None,
            passage: super::corridor::Passage::default(),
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
        if self.room_kind() == RoomKind::Natural {
            self.wall_gesture.natural_floor = Some((theme, look));
            return;
        }
        self.wall_gesture.building_floor = Some((theme, look));
    }
    #[must_use]
    pub fn building_walls(&self) -> bool {
        matches!(
            self.tools.mode(),
            Mode::WallFreehand
                | Mode::WallRoom
                | Mode::WallLine
                | Mode::WallCorridor
                | Mode::TerrainRect
        )
    }
    #[must_use]
    pub fn wall_shape(&self) -> WallShape {
        if self.tools.mode() == Mode::TerrainRect {
            self.wall_gesture.terrain_shape
        } else {
            self.wall_gesture.shape
        }
    }
    #[must_use]
    pub const fn wall_rounded(&self) -> bool {
        self.wall_gesture.options(self.tools.mode()).rounded
    }
    pub(super) fn shape_options_mut(&mut self) -> &mut ShapeOptions {
        if self.tools.mode() == Mode::TerrainRect {
            &mut self.wall_gesture.surfaces
        } else {
            &mut self.wall_gesture.walls
        }
    }
    #[must_use]
    pub fn corridor_anchor(&self) -> Option<Point> {
        (self.tools.mode() == Mode::WallCorridor)
            .then_some(self.wall_gesture.start)
            .flatten()
    }

    /// Full clear width, including unchanged room tiles, in pre-growth coordinates.
    #[must_use]
    pub fn corridor_preview_lanes(&self) -> &[(i64, i64)] {
        if self.tools.mode() == Mode::WallCorridor && self.construction_preview().is_some() {
            &self.wall_gesture.passage.pending
        } else {
            &[]
        }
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
        self.tools.mode() == Mode::WallCorridor
            || self.tools.mode() == Mode::WallRoom
                && self.wall_gesture.floor
                && self.room_operation() != RoomOperation::Subtract
    }

    #[must_use]
    pub const fn room_operation(&self) -> RoomOperation {
        self.wall_gesture.operation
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
        if self.tools.mode() == Mode::TerrainRect {
            self.wall_gesture.terrain_shape = shape;
        } else {
            if shape == WallShape::Cave || self.wall_gesture.shape == WallShape::Cave {
                self.wall_gesture.room_kind = None;
            }
            self.wall_gesture.shape = shape;
            self.sync_tools();
        }
    }

    pub fn toggle_wall_rounding(&mut self) {
        self.cancel_wall_gesture();
        self.shape_options_mut().rounded = !self.wall_rounded();
    }

    pub fn cancel_wall_gesture(&mut self) {
        self.construction = None;
        self.wall_gesture = WallGesture {
            shape: self.wall_gesture.shape,
            room_kind: self.wall_gesture.room_kind,
            corridor_kind: self.wall_gesture.corridor_kind,
            natural_wall: self.wall_gesture.natural_wall,
            natural_floor: self.wall_gesture.natural_floor,
            building_floor: self.wall_gesture.building_floor,
            terrain_shape: self.wall_gesture.terrain_shape,
            walls: self.wall_gesture.walls,
            surfaces: self.wall_gesture.surfaces,
            floor: self.wall_gesture.floor,
            operation: self.wall_gesture.operation,
            width: self.wall_gesture.width,
            ..WallGesture::default()
        };
    }

    fn wall_error(&mut self, error: ConstructionError) {
        self.construction = None;
        match error {
            ConstructionError::InvalidShape => crate::tr!(
                "Нет связного пола · растяните фигуру",
                "No connected floor · enlarge the shape"
            ),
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

    #[must_use]
    pub fn drawing_points(&self) -> bool {
        matches!(self.tools.mode(), Mode::WallRoom | Mode::TerrainRect)
            && self.wall_shape() == WallShape::Points
    }
    #[must_use]
    pub fn wall_points(&self) -> &[Point] {
        if self.drawing_points() {
            &self.wall_gesture.trail
        } else {
            &[]
        }
    }

    pub fn pop_wall_point(&mut self) -> bool {
        if !self.drawing_points() || self.wall_gesture.trail.pop().is_none() {
            return false;
        }
        if self.wall_gesture.trail.is_empty() {
            self.cancel_wall_gesture();
        } else {
            self.construction = None;
            self.wall_gesture.end = None;
            self.wall_gesture.held = false;
            self.wall_gesture.conflict = None;
            self.wall_gesture.label.clear();
        }
        true
    }

    fn point_event(
        &mut self,
        event: WallEvent,
        target: Option<(&Campaign, CampaignSceneId)>,
    ) -> Option<Growth> {
        let p = match event {
            WallEvent::Press(p) => {
                if self.wall_gesture.start.is_none() {
                    self.cancel_wall_gesture();
                    self.wall_gesture.start = Some(p);
                }
                self.wall_gesture.held = true;
                p
            }
            WallEvent::Release(p) if self.wall_held() => {
                self.wall_gesture.held = false;
                if self.wall_gesture.trail.is_empty() {
                    self.wall_gesture.start = Some(p);
                }
                p
            }
            WallEvent::Move(p) if self.wall_active() => p,
            _ => return None,
        };
        let first = self.wall_gesture.start?;
        let close = p == first && !self.wall_gesture.trail.is_empty();
        let release = matches!(event, WallEvent::Release(_));
        if self.wall_gesture.end != Some(p) {
            self.wall_gesture.end = Some(p);
            self.wall_gesture.conflict = None;
            let points = self.wall_gesture.vertices(p);
            if points.len() < 3 || !super::area::valid(&points) {
                self.construction = None;
                self.wall_gesture.label = if points.len() < 3 {
                    crate::tr!(
                        "Поставьте ещё точку · ПКМ — назад",
                        "Add a point · right-click to undo"
                    )
                } else {
                    self.wall_gesture.conflict = u32::try_from(p.0)
                        .ok()
                        .zip(u32::try_from(p.1).ok())
                        .map(|(x, y)| CellPos::new(x, y));
                    crate::tr!(
                        "Самопересечение или нулевая площадь · ПКМ — назад",
                        "Crossing or zero area · right-click to undo"
                    )
                }
                .into();
            } else if let Err(e) = self.plan_drag(first, p) {
                self.wall_error(e);
            }
        }
        if !release {
            return None;
        }
        if !close {
            if self.wall_gesture.trail.last() != Some(&p) {
                self.wall_gesture.trail.push(p);
            }
            return None;
        }
        let growth = self.construction_preview()?.growth;
        let result = self.commit_construction(target);
        self.cancel_wall_gesture();
        if let Err(e) = result {
            self.wall_error(e);
            return None;
        }
        Some(growth)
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
        if self.drawing_points() {
            return self.point_event(event, target);
        }
        let passage = self.tools.mode() == Mode::WallCorridor;
        let line = self.tools.mode() == Mode::WallLine || passage;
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
        if passage && start == end {
            self.construction = None;
            self.wall_gesture.conflict = None;
            self.wall_gesture.end = Some(end);
            self.wall_gesture.label = crate::tr!(
                "Коридор · укажите следующую точку",
                "Corridor · choose next point"
            )
            .into();
            if matches!(event, WallEvent::Release(_)) {
                self.wall_gesture.held = false;
            }
            return None;
        }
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
        let path = std::mem::take(&mut self.wall_gesture.passage);
        self.cancel_wall_gesture();
        if passage {
            self.wall_gesture.passage = path.advance(growth);
        }
        if line {
            self.wall_gesture.previous = passage.then_some((
                start.0 + i64::from(growth.shift_x),
                start.1 + i64::from(growth.shift_y),
            ));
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
        let (theme, look) = self.room_wall_material();
        let wall = Cell {
            kind: CellKind::Wall,
            theme: theme.unwrap_or(self.scene.theme),
            look,
        };
        let (theme, look) = self.room_floor_material();
        let floor = Cell {
            kind: CellKind::Floor,
            theme: theme.unwrap_or(self.scene.theme),
            look,
        };
        let terrain = mode == Mode::TerrainRect;
        let (mut plan, origin) = self
            .wall_gesture
            .build(start, end, wall, floor, mode)
            .ok_or_else(|| {
                if matches!(mode, Mode::WallRoom | Mode::TerrainRect)
                    && matches!(
                        self.wall_shape(),
                        WallShape::Ellipse
                            | WallShape::Polygon
                            | WallShape::Points
                            | WallShape::Cave
                    )
                {
                    ConstructionError::InvalidShape
                } else {
                    ConstructionError::Bounds
                }
            })?;
        let inside = plan
            .changes
            .iter()
            .filter(|c| c.cell.kind == CellKind::Floor)
            .count();
        self.wall_gesture.label = if mode == Mode::WallCorridor {
            let w = self.wall_gesture.width;
            let len = start.0.abs_diff(end.0).max(start.1.abs_diff(end.1)) + 1;
            format!(
                "{} {w} · {} {len} {}",
                crate::tr!("Ширина", "Width"),
                crate::tr!("длина", "length"),
                crate::tr!("кл.", "cells")
            )
        } else if mode == Mode::WallFreehand {
            format!("{} {}", plan.changes.len(), crate::tr!("кл.", "cells"))
        } else {
            dimensions(&plan, room, self.drawing_circle(), inside)
        };
        if mode == Mode::WallRoom && self.room_operation() == RoomOperation::Build && !room {
            plan.changes.retain(|c| c.cell.kind == CellKind::Wall);
        }
        self.finish_plan(plan, origin, terrain, floor)
    }

    fn finish_plan(
        &mut self,
        mut plan: Construction,
        origin: Point,
        terrain: bool,
        floor: Cell,
    ) -> Result<(), ConstructionError> {
        // Keep the existing palette behaviour when no explicit material was chosen.
        for change in &mut plan.changes {
            if terrain {
                change.cell = Cell {
                    kind: if self.terrain == Paint::Void {
                        CellKind::Void
                    } else {
                        CellKind::Floor
                    },
                    theme: self.terrain_theme.unwrap_or(self.scene.theme),
                    look: self.terrain_look,
                };
            }
            let theme = if terrain {
                self.terrain_theme
            } else if change.cell.kind == CellKind::Wall {
                self.room_wall_material().0
            } else {
                self.room_floor_material().0
            };
            // A corridor has one floor material across all terrain themes.
            if theme.is_none()
                && !(self.tools.mode() == Mode::WallCorridor && change.cell.kind == CellKind::Floor)
                && let Ok(x) = u32::try_from(origin.0 + i64::from(change.pos.x))
                && let Ok(y) = u32::try_from(origin.1 + i64::from(change.pos.y))
                && let Some(cell) = self.scene.cell(CellPos::new(x, y))
            {
                change.cell.theme = cell.theme;
            }
        }
        if terrain {
            use std::fmt::Write;
            let round = match self.wall_shape() {
                WallShape::Ellipse | WallShape::Circle | WallShape::Cave => true,
                _ => self.wall_rounded(),
            };
            let draft = plan.filtered_draft(&self.scene, origin, Some(round))?;
            if !draft.skipped.is_empty() {
                let _ = write!(
                    self.wall_gesture.label,
                    " · {} {}",
                    crate::tr!("пропуск", "skipped"),
                    draft.skipped.len()
                );
            }
            self.construction = Some(draft);
        } else if matches!(self.tools.mode(), Mode::WallRoom | Mode::WallCorridor) {
            use std::fmt::Write;
            let mut draft = if self.tools.mode() == Mode::WallCorridor {
                plan.passage(&self.scene, origin, &mut self.wall_gesture.passage)?
            } else {
                plan.room_draft(
                    &self.scene,
                    origin,
                    self.room_operation(),
                    self.creating_room_floor().then_some(floor),
                )?
            };
            draft.cover_room(self.room_kind());
            if !draft.removed.is_empty() {
                let _ = write!(
                    self.wall_gesture.label,
                    " · {} {}",
                    crate::tr!("убрать", "remove"),
                    draft.removed.len()
                );
            }
            if !draft.skipped.is_empty() {
                let _ = write!(
                    self.wall_gesture.label,
                    " · {} {}",
                    crate::tr!("оставить стен", "kept walls"),
                    draft.skipped.len()
                );
            }
            self.construction = Some(draft);
        } else {
            self.preview_construction(&plan, origin)?;
        }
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
    fn vertices(&self, p: Point) -> Vec<Point> {
        let mut points = self.trail.clone();
        if points.first() != Some(&p) && points.last() != Some(&p) {
            points.push(p);
        }
        points
    }
    pub(super) const fn options(&self, mode: Mode) -> ShapeOptions {
        if matches!(mode, Mode::TerrainRect) {
            self.surfaces
        } else {
            self.walls
        }
    }
    fn build(
        &self,
        a: Point,
        b: Point,
        wall: Cell,
        floor: Cell,
        mode: Mode,
    ) -> Option<(Construction, Point)> {
        let options = self.options(mode);
        if mode == Mode::WallFreehand {
            return freehand(&self.trail, wall, options.rounded);
        }
        let (dx, dy) = extents(a, b)?;
        if mode == Mode::WallCorridor {
            return super::corridor::segment(
                a,
                b,
                self.width,
                self.previous,
                options.rounded,
                wall,
                floor,
            );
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
                Construction::line(local(a)?, local(b)?, wall, options.rounded)?,
                origin,
            ));
        }
        let terrain = mode == Mode::TerrainRect;
        let shape = if terrain {
            self.terrain_shape
        } else {
            self.shape
        };
        if mode != Mode::WallLine {
            match shape {
                WallShape::Ellipse | WallShape::Cave => {
                    return Some((
                        super::area::oval(
                            dx,
                            dy,
                            wall,
                            floor,
                            if shape == WallShape::Cave {
                                options.roughness
                            } else {
                                0
                            },
                            terrain,
                        )?,
                        origin,
                    ));
                }
                WallShape::Polygon => {
                    return super::area::polygon(
                        &super::area::regular(a, b, options.sides),
                        wall,
                        floor,
                        options.rounded,
                        terrain,
                    );
                }
                WallShape::Points => {
                    return super::area::polygon(
                        &self.vertices(b),
                        wall,
                        floor,
                        options.rounded,
                        terrain,
                    );
                }
                _ => {}
            }
        }
        if mode != Mode::WallLine && shape == WallShape::Circle {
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
                options.rounded,
                terrain
                    || mode == Mode::WallRoom
                        && (self.floor || self.operation != RoomOperation::Build),
            ),
            origin,
        ))
    }
}

fn extents(a: Point, b: Point) -> Option<(u32, u32)> {
    let dx = u32::try_from(a.0.abs_diff(b.0)).ok()?;
    let dy = u32::try_from(a.1.abs_diff(b.1)).ok()?;
    (dx < MAX_SIDE
        && dy < MAX_SIDE
        && [a.0, a.1, b.0, b.1]
            .iter()
            .all(|v| v.unsigned_abs() < u64::from(MAX_SIDE)))
    .then_some((dx, dy))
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
