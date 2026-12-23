//! The GM's session: the open scene and everything the editor remembers about what the left
//! button does. No windows and no pictures, so every rule here is tested. The app keeps one
//! of these inside its `Table` resource and only draws it.

use crate::edit::{Paint, Tool};
use crate::effects::{EffectId, EffectKind};
use crate::grid::{CellPos, GridSize, MAX_SIDE};
use crate::light::LightLevel;
use crate::menu::{Command, Placing};
use crate::pack::{Prop, TexturePack};
use crate::placement::{self, breaks_rules};
use crate::scene::{Cell, CellKind, Growth, MapObject, ObjectId, Rotation, Scene, ThemeId};
use crate::screens::Curtain;
use crate::spells::{Armed, PlacedSpell};
use crate::tools::{Mode, ModeAction, ToolKind, ToolState};
use crate::viewport::Viewport;

/// What the select tool picked up and carries to the next click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carry {
    Object(ObjectId),
    Effect(EffectId),
    Light(crate::scene::LightId),
}

impl Carry {
    #[must_use]
    pub fn remove_command(self) -> Command {
        use crate::game_tools::GameAction as A;
        match self {
            Self::Object(id) => Command::RemoveObject(id),
            Self::Effect(id) => Command::Game(A::Remove(id)),
            Self::Light(id) => Command::Game(A::RemoveLight(id)),
        }
    }
}

/// A drawing tool and the material and texture it draws with.
type Stroke = (Tool, (Paint, u8));

const UNDO_LIMIT: usize = 30;

/// Adds a strip when the cursor or tool footprint reaches either end of an axis.
fn extend_axis(size: u32, pos: i64, before: u32, after: u32) -> (u32, u32) {
    const STRIP: u32 = 4;
    let room = MAX_SIDE - size;
    let end = pos.saturating_add(i64::from(after));
    let overlap = u32::try_from(
        end.saturating_sub(i64::from(size - 1))
            .clamp(0, i64::from(room)),
    )
    .unwrap_or_default();
    let trailing = if end >= i64::from(size.saturating_sub(2)) {
        STRIP + overlap
    } else {
        0
    };
    // First make room for a footprint crossing the right or bottom edge.
    let leading = if pos <= i64::from(before.max(1)) {
        let available = room - overlap;
        let extra = i64::from(before)
            .saturating_sub(pos)
            .clamp(0, i64::from(available));
        (STRIP + u32::try_from(extra).unwrap_or_default()).min(available)
    } else {
        0
    };
    (size + leading + trailing.min(room - leading), leading)
}

type FloorSpells = std::collections::HashMap<usize, Vec<PlacedSpell>>;

#[derive(Debug)]
struct UndoStep {
    circle: Option<crate::construction::PlacedCircle>,
    scene: Option<crate::scene::UndoEdit>,
    spells: Option<Vec<PlacedSpell>>,
    inactive: Option<FloorSpells>,
    growth: Growth,
}

#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Editor options toggle independently."
)]
pub struct Session {
    pub scene: Scene,
    pub show_lower_floor: bool,
    pub show_upper_floor: bool,
    table_floor: usize,
    inactive_floor_spells: FloorSpells,
    before_inactive: Option<FloorSpells>,
    history: std::collections::VecDeque<UndoStep>,
    before_edit: Option<(Scene, Vec<PlacedSpell>)>,
    pub(crate) construction: Option<crate::construction::Draft>,
    pub(crate) wall_gesture: crate::construction::WallGesture,
    edit_growth: Growth,
    pub route: Vec<CellPos>,
    /// Exclusive end of each user waypoint in the expanded obstacle-aware route.
    pub(crate) route_ends: Vec<usize>,
    pub measures: Vec<crate::route::Measure>,
    pub route_preview: Option<(CellPos, Option<crate::route::RouteLeg>)>,
    pub resumed_stair: Option<(usize, String)>,
    pub pending_stair: Option<crate::scene::Landing>,
    pub route_unreachable: Option<CellPos>,
    pub pointer: Option<CellPos>,
    pub pointer_generation: u64,
    /// The chosen tool, its mode and every tool's brush. The fields below up to `placing`
    /// follow from it (see [`Session::sync_tools`]); the drawing code reads them.
    pub tools: ToolState,
    /// What the terrain tool paints: floor inside or ground outside, and which texture.
    pub terrain: Paint,
    pub terrain_look: u8,
    pub terrain_theme: Option<ThemeId>,
    /// Which of the theme's wall textures the walls tool draws.
    pub wall_look: u8,
    pub wall_theme: Option<ThemeId>,
    /// The effect the effects tool puts down, and the fire or lamp the light tool does.
    pub effect: EffectKind,
    pub light_effect: EffectKind,
    /// The spell the spells tool lays.
    pub spell: usize,
    /// Changes on explicit reselection, even for the same spell. Size changes retain the aim.
    pub spell_selection: u64,
    /// Brush radius in cells of the chosen tool.
    pub brush: u32,
    /// The left button draws the scene with `tool` and `paint` instead of painting fog.
    pub editing: bool,
    pub tool: Tool,
    pub paint: Paint,
    /// Which of the theme's textures drawn cells show: water instead of grass, a rug instead
    /// of boards.
    pub look: u8,
    /// Where a rectangle or room stroke started, or the last point of a line of points.
    pub stroke_start: Option<CellPos>,
    /// The cell the brush was on last frame while the button is held.
    pub brush_last: Option<CellPos>,
    /// Prop placed by the right mouse button: index into the pack's props, and its turn.
    pub prop: usize,
    pub rotation: Rotation,
    /// The left button places this prop or effect instead of painting fog or drawing.
    pub placing: Option<Placing>,
    pub viewport: Viewport,
    /// Saving now or going back to the registry, asked for by a menu command or a key.
    pub wants: Option<Command>,
    /// Why the scene could not be written, shown in the status line until a save works.
    pub save_note: Option<String>,
    /// The scene is a campaign's copy in play, not a registry scene.
    pub in_campaign: bool,
    /// What the select tool carries, waiting for the cell to put it in.
    pub carrying: Option<Carry>,
    carried_rotation: Option<Rotation>,
    /// The GM window's view commands, done where the window is known.
    pub view_wants: Vec<Command>,
    /// Spells on the map. They are not part of the scene and never saved.
    pub spells: Vec<PlacedSpell>,
    /// The spell the left button places while `placing` is a spell.
    pub armed_spell: Option<Armed>,
    last_armed: Option<Armed>,
    /// The black cover over the table; closed when the program starts.
    pub curtain: Curtain,
    /// Whether the GM has opened the separate view for the scene image.
    pub showing_image: bool,
    active_handout: Option<crate::handouts::HandoutId>,
    /// Cells where the last stroke could not put a wall, flashed red, and when.
    pub refused: (Vec<CellPos>, f64),
}

impl Session {
    #[must_use]
    pub fn new(scene: Scene, viewport: Viewport) -> Self {
        let mut session = Self {
            table_floor: scene.active_floor(),
            scene,
            show_lower_floor: false,
            show_upper_floor: false,
            inactive_floor_spells: FloorSpells::default(),
            before_inactive: None,
            history: std::collections::VecDeque::new(),
            before_edit: None,
            construction: None,
            wall_gesture: crate::construction::WallGesture::default(),
            edit_growth: Growth::default(),
            route: Vec::new(),
            route_ends: Vec::new(),
            measures: Vec::new(),
            resumed_stair: None,
            pending_stair: None,
            route_preview: None,
            route_unreachable: None,
            pointer: None,
            pointer_generation: 0,
            tools: ToolState::default(),
            terrain: Paint::Floor,
            terrain_look: 0,
            terrain_theme: None,
            wall_look: 0,
            wall_theme: None,
            effect: EffectKind::Smoke,
            light_effect: EffectKind::Campfire,
            spell: 0,
            spell_selection: 0,
            brush: 1,
            editing: false,
            tool: Tool::Brush,
            paint: Paint::Floor,
            look: 0,
            stroke_start: None,
            brush_last: None,
            prop: 0,
            rotation: Rotation::R0,
            placing: None,
            viewport,
            wants: None,
            save_note: None,
            in_campaign: false,
            carrying: None,
            carried_rotation: None,
            view_wants: Vec::new(),
            spells: Vec::new(),
            armed_spell: None,
            last_armed: None,
            curtain: Curtain::default(),
            showing_image: false,
            active_handout: None,
            refused: (Vec::new(), 0.0),
        };
        session.sync_tools();
        session
    }

    /// Puts a scene on the table: the view as given, the left button drawing it, spells
    /// gone (they dissipate when the GM leaves a scene).
    pub fn open_scene(&mut self, scene: Scene, viewport: Viewport) {
        self.viewport = viewport;
        self.history.clear();
        self.resumed_stair = None;
        self.route.clear();
        self.route_ends.clear();
        self.measures.clear();
        self.route_preview = None;
        self.route_unreachable = None;
        self.pointer = None;
        self.before_edit = None;
        self.cancel_wall_gesture();
        self.before_inactive = None;
        self.edit_growth = Growth::default();
        self.carrying = None;
        self.table_floor = scene.active_floor();
        self.scene = scene;
        self.show_lower_floor = false;
        self.show_upper_floor = false;
        self.pending_stair = None;
        self.inactive_floor_spells.clear();
        self.showing_image = false;
        self.active_handout = None;
        self.tools.set_tool(ToolKind::Terrain);
        self.stroke_start = None;
        self.brush_last = None;
        self.look = 0;
        self.wants = None;
        self.save_note = None;
        self.spells.clear();
        self.armed_spell = None;
        self.last_armed = None;
        self.sync_tools();
    }

    #[must_use]
    pub const fn active_handout(&self) -> Option<crate::handouts::HandoutId> {
        self.active_handout
    }

    pub fn show_handout(
        &mut self,
        collection: &crate::handouts::Handouts,
        id: crate::handouts::HandoutId,
    ) -> bool {
        if collection.card(id).is_none() {
            return false;
        }
        self.active_handout = Some(id);
        self.showing_image = true;
        true
    }

    pub fn return_from_handout(&mut self) {
        if self.active_handout.take().is_some() {
            self.showing_image = false;
        }
    }

    #[must_use]
    pub const fn table_floor(&self) -> usize {
        self.table_floor
    }

    #[must_use]
    pub fn table_scene(&self) -> std::borrow::Cow<'_, Scene> {
        self.scene.table_at_floor(self.table_floor)
    }

    #[must_use]
    pub fn spells_on_floor(&self, floor: usize) -> &[PlacedSpell] {
        if floor == self.scene.active_floor() {
            &self.spells
        } else {
            self.inactive_floor_spells
                .get(&floor)
                .map_or(&[], Vec::as_slice)
        }
    }

    /// Place the armed spell using only the terrain and effects on the selected floor.
    pub fn cast_spell(&mut self, area: crate::spells::Area, now: f64) -> bool {
        use crate::spells::{Cast, SPELLS, covered, with_casts};
        let Some(armed) = self.armed_spell else {
            return false;
        };
        let casts: Vec<_> = self
            .spells
            .iter()
            .filter_map(|s| {
                Some(Cast {
                    lasting: SPELLS.get(s.spell)?.lasting,
                    cells: &s.cells,
                })
            })
            .collect();
        let cells = covered(&with_casts(&self.scene, &casts), &area);
        self.spells.push(PlacedSpell {
            cast_id: None,
            spell: armed.spell,
            cells,
            from: area.origin,
            angle: area.angle,
            cast_at: now,
        });
        true
    }

    /// Stable floor indices follow creation order, independently of elevation.
    pub fn cycle_floor(&mut self) -> bool {
        let next = (self.scene.active_floor() + 1) % self.scene.floors().len();
        self.select_floor(next)
    }

    pub fn show_selected_floor(&mut self) -> bool {
        let next = self.scene.active_floor();
        if next == self.table_floor {
            return false;
        }
        self.table_floor = next;
        true
    }

    pub fn mark_floor_position(&mut self, pos: CellPos, label: &str) -> bool {
        self.begin_edit();
        let changed = self.scene.set_floor_position(pos, label);
        self.finish_edit();
        changed
    }

    /// Switches the floor that existing tools edit, preserving what players see.
    pub fn select_floor(&mut self, floor: usize) -> bool {
        let previous = self.scene.active_floor();
        if !self.scene.select_floor(floor) {
            return false;
        }
        self.reset_for_floor(previous);
        true
    }

    /// Prepares an empty floor and switches only after its candidate scene passes the check.
    ///
    /// # Errors
    /// Propagates the check's error without changing the open scene.
    pub fn try_add_floor_above<E>(
        &mut self,
        name: &str,
        check: impl FnOnce(&Scene) -> Result<(), E>,
    ) -> Result<bool, E> {
        self.try_insert_floor(name, true, check)
    }

    /// # Errors
    /// Returns the candidate save check error before changing the scene.
    pub fn try_insert_floor<E>(
        &mut self,
        name: &str,
        above: bool,
        check: impl FnOnce(&Scene) -> Result<(), E>,
    ) -> Result<bool, E> {
        let previous = self.scene.active_floor();
        let mut candidate = self.scene.clone();
        if candidate.insert_floor(name, above).is_none() {
            return Ok(false);
        }
        check(&candidate)?;
        self.scene = candidate;
        self.reset_for_floor(previous);
        Ok(true)
    }

    pub fn delete_selected_floor(&mut self) -> bool {
        let removed = self.scene.active_floor();
        if !self.scene.remove_selected_floor() {
            return false;
        }
        if self.table_floor == removed {
            self.curtain.close();
            self.table_floor = self.scene.active_floor();
        } else if self.table_floor > removed {
            self.table_floor -= 1;
        }
        self.spells.clear();
        self.inactive_floor_spells = self
            .inactive_floor_spells
            .drain()
            .filter(|(index, _)| *index != removed)
            .map(|(index, spells)| (index - usize::from(index > removed), spells))
            .collect();
        self.spells = self
            .inactive_floor_spells
            .remove(&self.scene.active_floor())
            .unwrap_or_default();
        self.clear_floor_edit_state();
        self.resumed_stair = None;
        self.pending_stair = None;
        self.route.clear();
        self.route_ends.clear();
        self.route_preview = None;
        self.measures.clear();
        true
    }

    fn reset_for_floor(&mut self, previous: usize) {
        self.route_preview = None;
        let spells = self
            .inactive_floor_spells
            .remove(&self.scene.active_floor())
            .unwrap_or_default();
        self.inactive_floor_spells
            .insert(previous, std::mem::replace(&mut self.spells, spells));
        self.clear_floor_edit_state();
    }

    fn clear_floor_edit_state(&mut self) {
        self.cancel_wall_gesture();
        self.history.clear();
        self.before_edit = None;
        self.before_inactive = None;
        self.edit_growth = Growth::default();
        self.route_unreachable = None;
        self.pointer = None;
        self.carrying = None;
        self.carried_rotation = None;
        self.stroke_start = None;
        self.brush_last = None;
        self.refused.0.clear();
    }

    /// The spell commands: taking spells off, and while a spell is chosen, [ and ] size it
    /// and R changes how walls stop it. True when the command was one of them.
    fn apply_spell_command(&mut self, command: Command) -> bool {
        let placing_spell = matches!(self.placing, Some(Placing::Spell(_)));
        match command {
            Command::RemoveSpellAt(_)
            | Command::Game(crate::game_tools::GameAction::RemoveCast(_))
            | Command::ClearSpells => {
                let single = self.spells.iter().rposition(|s| match command {
                    Command::RemoveSpellAt(cell) => s.cells.contains(&cell),
                    Command::Game(crate::game_tools::GameAction::RemoveCast(key)) => {
                        key == s.into()
                    }
                    _ => false,
                });
                let remove = |index| command == Command::ClearSpells || Some(index) == single;
                let ids: std::collections::HashSet<_> = self
                    .spells
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| remove(*i))
                    .filter_map(|(_, s)| s.cast_id)
                    .collect();
                if !ids.is_empty() {
                    self.remember_inactive_spells();
                    for spells in self.inactive_floor_spells.values_mut() {
                        spells.retain(|s| s.cast_id.is_none_or(|id| !ids.contains(&id)));
                    }
                }
                if let Some(i) = single {
                    self.spells.remove(i);
                } else if command == Command::ClearSpells {
                    self.spells.clear();
                }
            }
            Command::BrushBigger | Command::BrushSmaller | Command::TurnProp if placing_spell => {
                if let Some(armed) = self.armed_spell.as_mut() {
                    match command {
                        Command::TurnProp => armed.next_reach(),
                        _ => armed.resize(matches!(command, Command::BrushBigger)),
                    }
                }
            }
            _ => return false,
        }
        true
    }

    /// What Esc does for the editor when no menu is open: first it ends a line being drawn,
    /// then it drops what the select tool carries, and only then does it go back to the
    /// select tool. Returns the command to do, if any.
    pub fn escape(&mut self) -> Option<Command> {
        if self.wall_active() || self.construction.is_some() {
            self.cancel_wall_gesture();
            return None;
        }
        if self.pending_stair.take().is_some() {
            return None;
        }
        if self.carrying.is_none()
            && (self.resumed_stair.is_some()
                || !self.route.is_empty()
                || self.route_unreachable.is_some())
        {
            return Some(Command::ClearRoute);
        }
        if self.stroke_start.is_some() {
            self.stroke_start = None;
        } else if self.carrying.take().is_some() {
            self.carried_rotation = None;
        } else if self.tools.tool() != ToolKind::Select {
            return Some(Command::SetToolKind(ToolKind::Select));
        }
        None
    }

    /// Fills the fields the drawing code reads (`editing`, `tool`, `paint`, `look`, `placing`,
    /// `brush`) from the chosen tool and mode.
    pub fn sync_tools(&mut self) {
        let action = self.tools.mode().spec().action;
        let (terrain, wall) = (
            (self.terrain, self.terrain_look),
            (Paint::Wall, self.room_wall_material().1),
        );
        // What the old drawing code does for each mode: a stroke, or placing something.
        let (stroke, placing): (Option<Stroke>, Option<Placing>) = match action {
            ModeAction::Select => (None, Some(Placing::Select)),
            ModeAction::Terrain(tool) => (Some((tool, terrain)), None),
            ModeAction::EraseTerrain => (Some((Tool::Brush, (Paint::Void, 0))), None),
            ModeAction::Wall(tool) => (Some((tool, wall)), None),
            // Shown by the pointer as one door cell or a floor brush; done in `editor`.
            ModeAction::Door { .. } | ModeAction::Gate | ModeAction::Window => {
                (Some((Tool::Brush, (Paint::Door, 0))), None)
            }
            ModeAction::RemoveWalls | ModeAction::LightZone(_) => {
                (Some((Tool::Brush, (Paint::Floor, 0))), None)
            }
            ModeAction::PlaceProp => (None, Some(Placing::Prop)),

            ModeAction::PlaceEffect => (None, Some(Placing::Effect(self.effect))),
            ModeAction::PlaceLight => (None, Some(Placing::Effect(self.light_effect))),
            ModeAction::RemoveProps | ModeAction::RemoveEffects | ModeAction::RemoveLights => {
                (None, Some(Placing::Erase))
            }
            ModeAction::CastSpell => (None, Some(Placing::Spell(self.spell))),
            ModeAction::ScatterProps
            | ModeAction::PanCamera
            | ModeAction::Pointer
            | ModeAction::Route
            | ModeAction::RemoveSpell
            | ModeAction::FogBrush
            | ModeAction::FogRoom => (None, None),
        };
        self.editing = stroke.is_some() || action == ModeAction::RemoveSpell;
        if let Some((tool, (paint, look))) = stroke {
            self.tool = tool;
            self.paint = paint;
            self.look = look;
        }
        if placing != self.placing {
            if let Some(armed) = self.armed_spell {
                self.last_armed = Some(armed);
            }
            self.armed_spell = match placing {
                Some(Placing::Spell(i)) => self
                    .last_armed
                    .filter(|a| a.spell == i)
                    .or_else(|| Armed::new(i)),
                _ => None,
            };
            self.stroke_start = None;
        }
        self.placing = placing;
        self.brush = self.tools.radius();
    }

    /// What the left button does from now on: which tool and mode, and what it draws with.
    pub fn set_mode(&mut self, command: Command) {
        self.cancel_wall_gesture();
        // Whatever the select tool carried is dropped where it stood.
        self.clear_selection();
        let before = self.tools.mode();
        match command {
            Command::SetToolKind(tool) => self.tools.set_tool(tool),
            Command::SetMode(mode) => self.tools.set_mode(mode),
            Command::ArmProp => self.tools.set_mode(Mode::PropPlace),
            Command::ArmSelect => self.tools.set_mode(Mode::Select),
            Command::ArmErase => self.tools.set_mode(Mode::PropRemove),
            Command::ArmEffect(kind) => {
                if kind.light(CellPos::new(0, 0)).is_some() {
                    self.light_effect = kind;
                    self.tools.set_mode(Mode::LightSource);
                } else {
                    self.effect = kind;
                    self.tools.set_mode(Mode::EffectPlace);
                }
            }
            Command::ArmSpell(i) => {
                self.spell_selection = self.spell_selection.wrapping_add(1);
                self.spell = i;
                self.tools.set_mode(Mode::SpellCast);
                self.armed_spell = None;
                self.last_armed = None;
                // Choosing a spell again starts its aim afresh.
                self.placing = None;
            }
            Command::SetTool(tool) => {
                let mode = match tool {
                    Tool::Brush => Mode::TerrainBrush,
                    Tool::Rect => Mode::TerrainRect,
                    Tool::Fill => Mode::TerrainFill,
                    Tool::Room => Mode::WallRoom,
                    Tool::Line => Mode::WallLine,
                };
                self.tools.set_mode(mode);
            }
            Command::SetPaint(paint) => match paint {
                Paint::Floor | Paint::Void => {
                    if self.terrain != paint {
                        self.terrain_look = 0;
                        self.terrain_theme = None;
                    }
                    self.terrain = paint;
                    if self.tools.mode_of(ToolKind::Terrain) == Mode::TerrainErase {
                        self.tools.set_mode(Mode::TerrainBrush);
                    } else {
                        self.tools.set_tool(ToolKind::Terrain);
                    }
                }
                Paint::Wall => {
                    let mode = self.tools.mode_of(ToolKind::Walls);
                    if matches!(
                        mode,
                        Mode::WallFreehand | Mode::WallRoom | Mode::WallLine | Mode::WallCorridor
                    ) {
                        self.tools.set_tool(ToolKind::Walls);
                    } else {
                        self.tools.set_mode(Mode::WallFreehand);
                    }
                }
                Paint::Door => self.tools.set_mode(Mode::Door),
            },
            Command::SetLook(look) | Command::SetMaterial(_, look) => {
                let theme = match command {
                    Command::SetMaterial(theme, _) => Some(theme),
                    _ => None,
                };
                if self.tools.tool() == ToolKind::Walls {
                    if self.room_kind() == crate::construction::RoomKind::Natural {
                        self.wall_gesture.natural_wall =
                            Some((theme.unwrap_or(self.scene.theme), look));
                    } else {
                        self.wall_look = look;
                        self.wall_theme = theme;
                    }
                } else {
                    self.terrain_look = look;
                    self.terrain_theme = theme;
                }
            }
            _ => {}
        }
        if self.tools.mode() != before {
            self.stroke_start = None;
        }
        self.sync_tools();
    }

    fn remember_inactive_spells(&mut self) {
        if self.before_edit.is_some() && self.before_inactive.is_none() {
            self.before_inactive = Some(self.inactive_floor_spells.clone());
        }
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    pub fn begin_edit(&mut self) {
        if self.before_edit.is_none() {
            self.before_edit = Some((self.scene.clone(), self.spells.clone()));
        }
    }

    pub(crate) fn attach_circle(&mut self, circle: crate::construction::PlacedCircle) {
        if let Some(step) = self.history.back_mut() {
            step.circle = Some(circle);
        }
    }

    pub(crate) fn recent_circles(
        &self,
    ) -> impl Iterator<Item = (&crate::construction::PlacedCircle, Growth)> {
        let mut shift = Growth::default();
        self.history.iter().rev().filter_map(move |step| {
            let offset = shift;
            shift.shift_x += step.growth.shift_x;
            shift.shift_y += step.growth.shift_y;
            Some((step.circle.as_ref()?, offset))
        })
    }

    pub(crate) fn installing_edit(&self) -> bool {
        // The app opens an empty edit on mouse down, before dispatching a tool.
        self.before_edit
            .as_ref()
            .is_some_and(|(scene, spells)| scene != &self.scene || spells != &self.spells)
            || self.before_inactive.is_some()
    }

    pub(crate) fn install_construction(&mut self, scene: Scene, growth: Growth) -> bool {
        self.begin_edit();
        self.route_preview = None;
        self.scene = scene;
        if growth != Growth::default() {
            self.shift_after_growth(growth);
        }
        self.finish_edit()
    }

    /// Makes room at the edge for a building tool and returns the old origin's new offset.
    /// The caller uses this offset to keep drawing in the same cell.
    pub fn expand_for_edit(
        &mut self,
        (x, y): (i64, i64),
        pack: Option<&TexturePack>,
    ) -> Option<Growth> {
        let grid = self.scene.grid();
        if !self.scene.auto_expand {
            return None;
        }
        let action = self.tools.mode().spec().action;
        let (before, after) = match action {
            ModeAction::Terrain(Tool::Brush) => {
                let radius = crate::edit::brush_radius(self.paint, self.brush);
                ([radius; 2], [radius; 2])
            }
            ModeAction::ScatterProps | ModeAction::LightZone(_) => {
                ([self.brush; 2], [self.brush; 2])
            }
            ModeAction::PlaceProp => {
                let prop = pack?.props.get(self.prop)?;
                let (w, h) = match self.rotation {
                    Rotation::R0 | Rotation::R180 => (prop.width, prop.height),
                    Rotation::R90 | Rotation::R270 => (prop.height, prop.width),
                };
                ([0; 2], [w.saturating_sub(1), h.saturating_sub(1)])
            }
            ModeAction::Terrain(_)
            | ModeAction::Wall(_)
            | ModeAction::PlaceEffect
            | ModeAction::PlaceLight => ([0; 2], [0; 2]),
            ModeAction::Door { .. }
                if self
                    .scene
                    .cell(grid.clamp_cell((x, y)))
                    .is_some_and(|c| c.kind == CellKind::Wall) =>
            {
                ([0; 2], [0; 2])
            }
            _ => return None,
        };
        let (cols, shift_x) = extend_axis(grid.cols(), x, before[0], after[0]);
        let (rows, shift_y) = extend_axis(grid.rows(), y, before[1], after[1]);
        if (cols, rows) == (grid.cols(), grid.rows()) {
            return None;
        }
        let grid = GridSize::new(cols, rows).ok()?;
        let growth = Growth { shift_x, shift_y };
        self.begin_edit();
        self.scene.expand(grid, growth);
        self.shift_after_growth(growth);
        Some(growth)
    }

    fn shift_after_growth(&mut self, growth: Growth) {
        let Growth { shift_x, shift_y } = growth;
        self.edit_growth.shift_x += shift_x;
        self.edit_growth.shift_y += shift_y;
        self.stroke_start = self.stroke_start.map(|p| growth.translate(p));
        self.brush_last = self.brush_last.map(|p| growth.translate(p));
        self.pointer = self.pointer.map(|p| growth.translate(p));
        if let Some(end) = &mut self.pending_stair {
            end.cell = growth.translate(end.cell);
        }
        self.route_unreachable = self.route_unreachable.map(|p| growth.translate(p));
        for pos in self.route.iter_mut().chain(&mut self.refused.0) {
            *pos = growth.translate(*pos);
        }
        for spell in self
            .spells
            .iter_mut()
            .chain(self.inactive_floor_spells.values_mut().flatten())
        {
            #[allow(clippy::cast_precision_loss)]
            {
                spell.from.x += shift_x as f32;
                spell.from.y += shift_y as f32;
            }
            for pos in &mut spell.cells {
                *pos = growth.translate(*pos);
            }
        }
        self.pan_after_growth(growth, 1);
    }

    #[allow(clippy::cast_precision_loss)]
    fn restore_inactive_spell_positions(&mut self, growth: Growth) {
        for spell in self.inactive_floor_spells.values_mut().flatten() {
            spell.from.x -= growth.shift_x as f32;
            spell.from.y -= growth.shift_y as f32;
            for pos in &mut spell.cells {
                *pos = growth.untranslate(*pos).unwrap_or(*pos);
            }
        }
    }

    fn pan_after_growth(&mut self, growth: Growth, direction: i32) {
        // A shift fits within the scene's maximum side.
        #[allow(clippy::cast_possible_wrap)]
        self.viewport.pan_by(
            direction * growth.shift_x as i32,
            direction * growth.shift_y as i32,
            self.scene.grid(),
        );
    }

    #[must_use]
    pub fn stroke_theme(&self) -> Option<ThemeId> {
        match self.tools.mode().spec().action {
            ModeAction::Wall(_) => self.room_wall_material().0,
            ModeAction::Terrain(_) => self.terrain_theme,
            _ => None,
        }
    }

    /// Commits the current edit and reports whether it changed the scene or spells.
    pub fn finish_edit(&mut self) -> bool {
        let Some((scene, spells)) = self.before_edit.take() else {
            return false;
        };
        let step = UndoStep {
            circle: None,
            scene: (scene != self.scene)
                .then(|| crate::scene::UndoEdit::between(scene, &self.scene)),
            spells: (spells != self.spells).then_some(spells),
            inactive: self
                .before_inactive
                .take()
                .filter(|old| old != &self.inactive_floor_spells),
            growth: std::mem::take(&mut self.edit_growth),
        };
        if step.scene.is_some() || step.spells.is_some() || step.inactive.is_some() {
            if self.history.len() == UNDO_LIMIT {
                self.history.pop_front();
            }
            self.history.push_back(step);
            return true;
        }
        false
    }

    #[must_use]
    pub fn has_expired_spells(&self, now: f64) -> bool {
        self.spells
            .iter()
            .chain(self.inactive_floor_spells.values().flatten())
            .any(|spell| spell.expired(now))
    }

    /// Timed expiration is not an edit.
    pub fn expire_spells(&mut self, now: f64) {
        self.spells.retain(|spell| !spell.expired(now));
        for spells in self.inactive_floor_spells.values_mut() {
            spells.retain(|spell| !spell.expired(now));
        }
        if let Some((_, spells)) = &mut self.before_edit {
            spells.retain(|spell| !spell.expired(now));
        }
    }

    pub fn scatter_props(&mut self, pack: &TexturePack, cell: CellPos) {
        let cells = crate::edit::drag_cells(self.scene.grid(), self.brush_last, cell, self.brush);
        for object in placement::undergrowth_at_density(
            &self.scene,
            pack,
            &cells,
            self.tools.vegetation_density,
        ) {
            let _ = self.scene.add_object(object);
        }
        self.brush_last = Some(cell);
    }

    #[must_use]
    pub fn unreachable_target(&self) -> Option<CellPos> {
        self.route_preview
            .as_ref()
            .map_or(self.route_unreachable, |(cell, leg)| {
                leg.is_none().then_some(*cell)
            })
    }

    pub fn preview_route(&mut self, pack: Option<&TexturePack>, cell: Option<CellPos>) {
        self.route_preview = cell
            .filter(|_| self.resumed_stair.is_some() || !self.route.is_empty())
            .map(|cell| (cell, self.route_leg(pack, cell)));
    }

    fn resumed_exits(&self) -> Option<[(crate::scene::Landing, u64); 2]> {
        let (index, name) = self.resumed_stair.as_ref()?;
        let stair = self.scene.stairs().get(*index)?;
        let pos = stair.positions.iter().find(|p| &p.name == name)?;
        let [low, high] = stair.ascending(&self.scene);
        Some([(low, pos.feet), (high, stair.feet(&self.scene) - pos.feet)])
    }

    fn route_leg(
        &self,
        pack: Option<&TexturePack>,
        cell: CellPos,
    ) -> Option<crate::route::RouteLeg> {
        let to = self.scene.landing(cell);
        if self.route.is_empty() && self.resumed_stair.is_some() {
            return self
                .resumed_exits()?
                .into_iter()
                .filter_map(|(end, feet)| {
                    let start = crate::route::Measure {
                        floor: end.floor,
                        feet,
                        expensive: false,
                    };
                    let tail = crate::route::find(&self.scene, pack, end, to, start)?;
                    let mut path = vec![(end.cell, start)];
                    path.extend(tail);
                    Some(path)
                })
                .min_by_key(|leg| leg.last().map(|p| p.1.feet));
        }
        let initial = self
            .measures
            .last()
            .copied()
            .unwrap_or(crate::route::Measure {
                floor: to.floor,
                ..Default::default()
            });
        let from = crate::scene::Landing {
            floor: initial.floor,
            cell: self.route.last().copied().unwrap_or(cell),
        };
        crate::route::find(&self.scene, pack, from, to, initial)
    }

    pub fn measured_points(&self) -> impl Iterator<Item = (CellPos, crate::route::Measure)> + '_ {
        self.route
            .iter()
            .copied()
            .zip(self.measures.iter().copied())
            .chain(
                self.route_preview
                    .iter()
                    .filter_map(|(_, leg)| leg.as_ref())
                    .flatten()
                    .copied(),
            )
    }

    fn record_waypoint(&mut self) {
        let end = self.route.len();
        if end > 0 && self.route_ends.last() != Some(&end) {
            self.route_ends.push(end);
        }
    }
    fn extend_route(&mut self, pack: Option<&TexturePack>, cell: CellPos) -> bool {
        let leg = self.route_leg(pack, cell);
        self.route_unreachable = leg.is_none().then_some(cell);
        let Some(leg) = leg else {
            return false;
        };
        if self.route.is_empty() && self.resumed_stair.is_none() {
            self.route.push(cell);
            self.measures.push(crate::route::Measure {
                floor: self.scene.active_floor(),
                ..Default::default()
            });
        }
        for (pos, m) in leg {
            self.route.push(pos);
            self.measures.push(m);
        }
        true
    }

    #[must_use]
    pub fn can_stop_on_stair(&self, stair: &crate::scene::Stair) -> bool {
        let Some((origin, _)) = &self.resumed_stair else {
            return true;
        };
        self.scene
            .stairs()
            .get(*origin)
            .is_some_and(|s| s.ends == stair.ends)
            || self.route.iter().zip(&self.measures).any(|(&cell, m)| {
                stair.ends.contains(&crate::scene::Landing {
                    floor: m.floor,
                    cell,
                })
            })
    }

    pub fn stop_on_stair(&mut self, cell: CellPos, name: &str, feet: u64) -> bool {
        let end = self.scene.landing(cell);
        let Some(i) = self
            .scene
            .stairs()
            .iter()
            .position(|s| s.ends.contains(&end))
        else {
            return false;
        };
        let name = name.trim();
        let length = self.scene.stairs()[i].feet(&self.scene);
        let origin = self.resumed_stair.as_ref().map_or(i, |(index, _)| *index);
        if name.is_empty()
            || feet > length
            || !feet.is_multiple_of(5)
            || !self.can_stop_on_stair(&self.scene.stairs()[i])
            || self
                .resumed_stair
                .as_ref()
                .is_some_and(|(_, character)| character != name)
            || self
                .scene
                .stairs()
                .iter()
                .enumerate()
                .any(|(index, s)| index != origin && s.positions.iter().any(|p| p.name == name))
        {
            return false;
        }
        let landing = self.scene.stairs()[i].ascending(&self.scene)[usize::from(feet == length)];
        self.begin_edit();
        if let Some((old, character)) = &self.resumed_stair
            && *old != i
            && let Some(stair) = self.scene.stairs.get_mut(*old)
        {
            stair.positions.retain(|p| &p.name != character);
        }
        let positions = &mut self.scene.stairs[i].positions;
        if feet == 0 || feet == length {
            positions.retain(|p| p.name != name);
        } else if let Some(p) = positions.iter_mut().find(|p| p.name == name) {
            p.feet = feet;
        } else {
            positions.push(crate::scene::StairPosition {
                name: name.to_owned(),
                feet,
            });
        }
        self.finish_edit();
        self.apply(None, Command::ClearRoute);
        if feet == 0 || feet == length {
            self.select_floor(landing.floor);
            self.view_wants.push(Command::CenterGmOn(landing.cell));
        }
        true
    }

    #[must_use]
    pub fn table_stair_positions(&self) -> Vec<(CellPos, String)> {
        if self.curtain.is_closed() {
            return Vec::new();
        }
        let scene = self.scene.at_floor(self.table_floor);
        scene
            .stairs()
            .iter()
            .filter_map(|stair| {
                let [low, high] = stair.ascending(&scene);
                let end = if low.floor == self.table_floor {
                    low
                } else {
                    high
                };
                if stair.positions.is_empty()
                    || end.floor != self.table_floor
                    || !scene.fog().is_revealed(scene.grid(), end.cell)
                {
                    return None;
                }
                let label = stair
                    .positions
                    .iter()
                    .map(|p| {
                        let name = &p.name;
                        if end == low {
                            let feet = p.feet;
                            crate::tr_format!("{name}, {feet} фт вверх", "{name}, {feet} ft up")
                        } else {
                            let feet = stair.feet(&scene) - p.feet;
                            crate::tr_format!("{name}, {feet} фт вниз", "{name}, {feet} ft down")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                Some((end.cell, label))
            })
            .collect()
    }

    /// GM labels on the viewed floor, including the projected entrance while editing.
    #[must_use]
    pub fn stair_labels(
        &self,
        points: &[(CellPos, crate::route::Measure)],
    ) -> Vec<(CellPos, String)> {
        let floor = self.scene.active_floor();
        let mut labels: Vec<_> = self
            .scene
            .stairs()
            .iter()
            .filter_map(|stair| {
                let end = stair.ends.iter().find(|end| end.floor == floor)?;
                let other = stair.other(*end)?;
                let dest = self.scene.floors().nth(other.floor)?;
                let arrow = if dest.elevation_ft > self.scene.floor().elevation_ft {
                    "↑"
                } else {
                    "↓"
                };
                let ft = stair.feet(&self.scene);
                let mut label = format!("{arrow} {} · {ft}", dest.name);
                if !stair.positions.is_empty() {
                    label.push_str(crate::tr!(" · На лестнице", " · On stairs"));
                }
                Some((end.cell, label))
            })
            .collect();
        if let Some(start) = self.pending_stair {
            labels.push((
                start.cell,
                if start.floor == floor {
                    crate::tr!("Вход в марш", "Flight start").to_owned()
                } else {
                    let name = self.scene.floors().nth(start.floor).map_or("", |f| &f.name);
                    crate::tr_format!("Проекция входа · {name}", "Projected entrance · {name}")
                },
            ));
        }
        for pair in points.windows(2).filter(|p| p[0].1.floor != p[1].1.floor) {
            for (cell, measure) in pair.iter().filter(|(_, m)| m.floor == floor) {
                let ft = measure.feet;
                if let Some((_, label)) = labels.iter_mut().find(|(p, _)| p == cell) {
                    label.push_str(&crate::tr_format!(" · путь {ft}", " · route {ft}"));
                }
            }
        }

        labels
    }

    /// Total to the hovered cell. The leg stores cumulative costs, including stairs.
    #[must_use]
    pub fn preview_feet(&self) -> u64 {
        self.route_preview
            .as_ref()
            .and_then(|(_, leg)| leg.as_ref()?.last())
            .map_or_else(|| self.route_feet(), |(_, measure)| measure.feet)
    }

    /// Distance walked on each floor and each flight, including the live hover leg.
    #[must_use]
    pub fn measure_summary(&self) -> String {
        let mut path = self.measured_points().map(|(_, m)| m);
        let Some(mut prev) = path.next() else {
            return self
                .resumed_stair
                .as_ref()
                .map_or_else(String::new, |(_, name)| {
                    crate::tr_format!("{name} · Маршрут 0 фт", "{name} · Route 0 ft")
                });
        };
        let mut parts = Vec::new();
        if prev.feet > 0 {
            let feet = prev.feet;
            parts.push(crate::tr_format!("лестница {feet}", "stairs {feet}"));
        }
        let mut floor_ft = 0;
        let mut partial = None;
        for step in path {
            let length = step.feet - prev.feet;
            if step.floor == prev.floor {
                floor_ft += length;
            } else {
                if floor_ft > 0 {
                    parts.push(format!(
                        "{} {floor_ft}",
                        self.scene.floors().nth(prev.floor).map_or("", |f| &f.name)
                    ));
                }
                parts.push(crate::tr_format!("лестница {length}", "stairs {length}"));
                if prev.feet < 30 && step.feet > 30 {
                    partial = Some((30 - prev.feet, length));
                }
                floor_ft = 0;
            }
            prev = step;
        }
        if floor_ft > 0 {
            parts.push(format!(
                "{} {floor_ft}",
                self.scene.floors().nth(prev.floor).map_or("", |f| &f.name)
            ));
        }
        let total = prev.feet;
        if parts.is_empty() {
            return crate::tr!("Маршрут 0 фт", "Route 0 ft").to_owned();
        }
        let sum = parts.join(" + ");
        let mut label = crate::tr_format!(
            "{sum} = {total} фт · ход 30",
            "{sum} = {total} ft · move 30"
        );
        if self.resumed_stair.is_some() {
            let remaining = 30_u64.saturating_sub(total);
            label.push_str(&crate::tr_format!(
                " · осталось {remaining} фт",
                " · {remaining} ft left"
            ));
        }
        if let Some((used, length)) = partial {
            label.push_str(&crate::tr_format!(
                " ({used} из {length} на лестнице)",
                " ({used} of {length} on stairs)"
            ));
        }
        label
    }

    /// Number of individual grid steps in the route.
    #[must_use]
    pub fn route_length(&self) -> u64 {
        self.route.len().saturating_sub(1) as u64
    }

    /// Total distance, with every second diagonal costing ten feet.
    #[must_use]
    pub fn route_feet(&self) -> u64 {
        self.measures.last().map_or(0, |m| m.feet)
    }

    #[must_use]
    pub fn ping_blocked(&self, cell: CellPos) -> Option<&'static str> {
        let grid = self.scene.grid();
        let shown = self.viewport.shown(grid);
        if self.curtain.is_closed() {
            Some(crate::tr!("Шторка закрыта", "Curtain closed"))
        } else if self.scene.active_floor() != self.table_floor {
            Some(crate::tr!(
                "На столе другой этаж",
                "Players are on another floor"
            ))
        } else if !(shown.first.x..shown.first.x + shown.cols).contains(&cell.x)
            || !(shown.first.y..shown.first.y + shown.rows).contains(&cell.y)
        {
            Some(crate::tr!(
                "За границей кадра стола",
                "Outside the player frame"
            ))
        } else if crate::render::TavernView::new(&self.scene, self.table_floor).cell(cell)
            == crate::render::FloorProjection::Hidden
        {
            Some(crate::tr!("Клетка скрыта туманом", "Cell hidden by fog"))
        } else {
            None
        }
    }

    #[must_use]
    pub fn visible_pointer(&self) -> Option<CellPos> {
        self.pointer
            .filter(|&cell| self.ping_blocked(cell).is_none())
    }

    /// Does one GM command.
    #[allow(clippy::too_many_lines)]
    pub fn apply(&mut self, pack: Option<&TexturePack>, command: Command) {
        self.route_preview = None;
        if self.apply_spell_command(command) {
            return;
        }
        let grid = self.scene.grid();
        let calibration = self.viewport.calibration();
        let props = pack.map_or(1, |p| p.props.len().max(1));
        match command {
            Command::Undo => {
                self.cancel_wall_gesture();
                self.finish_edit();
                if let Some(edit) = self.history.pop_back() {
                    if self.resumed_stair.is_some() {
                        self.apply(pack, Command::ClearRoute);
                    }
                    if let Some(scene) = edit.scene {
                        scene.restore(&mut self.scene);
                        self.pan_after_growth(edit.growth, -1);
                        self.restore_inactive_spell_positions(edit.growth);
                    }
                    if let Some(inactive) = edit.inactive {
                        self.inactive_floor_spells = inactive;
                    }
                    if let Some(spells) = edit.spells {
                        self.spells = spells;
                    }
                    let grid = self.scene.grid();
                    let restore = |pos| edit.growth.untranslate(pos).filter(|&p| grid.contains(p));
                    self.pending_stair = self.pending_stair.and_then(|mut end| {
                        end.cell = restore(end.cell)?;
                        Some(end)
                    });
                    let route_len = self.route.len();
                    self.route.retain_mut(|pos| {
                        if let Some(restored) = restore(*pos) {
                            *pos = restored;
                            true
                        } else {
                            false
                        }
                    });
                    self.pointer = self.pointer.and_then(restore);
                    self.refused.0.clear();
                    if self.route.len() == route_len {
                        self.route_unreachable = self.route_unreachable.and_then(restore);
                    } else {
                        self.resumed_stair = None;
                        self.route.clear();
                        self.route_ends.clear();
                        self.measures.clear();
                        self.route_preview = None;
                        self.route_unreachable = None;
                    }
                    self.carrying = None;
                    self.stroke_start = None;
                    self.brush_last = None;
                }
            }
            Command::PointAt(cell) => {
                self.pointer = self.ping_blocked(cell).is_none().then_some(cell);
                self.pointer_generation = self.pointer_generation.wrapping_add(1);
            }
            Command::RoutePoint(cell) => {
                if self.extend_route(pack, cell) {
                    self.record_waypoint();
                }
            }
            Command::LinkStair(cell, above) => {
                let Some(floor) = self.scene.adjacent_floor(above) else {
                    return;
                };
                let ends = [
                    self.scene.landing(cell),
                    crate::scene::Landing { floor, cell },
                ];
                if ends.iter().all(|&end| {
                    self.scene.stair_at(end).is_none()
                        && crate::route::accessible(&self.scene, pack, end)
                }) {
                    self.begin_edit();
                    self.scene.stairs.push(crate::scene::Stair {
                        ends,
                        open: true,
                        manual_ft: None,
                        positions: Vec::new(),
                    });
                    self.finish_edit();
                } else {
                    self.save_note = Some(
                        crate::tr!(
                            "Площадка лестницы занята или непроходима",
                            "The landing is occupied or blocked"
                        )
                        .to_owned(),
                    );
                    self.refused.0 = vec![cell];
                }
            }
            Command::StartStair(cell) => {
                let end = self.scene.landing(cell);
                if crate::route::accessible(&self.scene, pack, end)
                    && self.scene.stair_at(end).is_none()
                {
                    self.pending_stair = Some(end);
                } else {
                    self.refused.0 = vec![cell];
                }
            }
            Command::FinishStair(cell) => {
                let end = self.scene.landing(cell);
                if let Some(start) = self.pending_stair
                    && start.floor != end.floor
                    && [start, end].into_iter().all(|e| {
                        self.scene.stair_at(e).is_none()
                            && crate::route::accessible(&self.scene, pack, e)
                    })
                {
                    self.begin_edit();
                    self.scene.stairs.push(crate::scene::Stair {
                        ends: [start, end],
                        open: true,
                        manual_ft: None,
                        positions: Vec::new(),
                    });
                    self.pending_stair = None;
                    self.finish_edit();
                } else {
                    self.refused.0 = vec![cell];
                }
            }
            Command::InspectStair(cell) | Command::TraverseStair(cell) => {
                let end = self.scene.landing(cell);
                if let Some(stair) = self.scene.stair_at(end).cloned()
                    && let Some(other) = stair.other(end)
                {
                    if matches!(command, Command::TraverseStair(_)) {
                        if !crate::route::accessible(&self.scene, pack, other) {
                            self.route_unreachable = Some(cell);
                            return;
                        }
                        let mut arrival = if self.route.is_empty()
                            && let Some((_, feet)) = self
                                .resumed_exits()
                                .into_iter()
                                .flatten()
                                .find(|(exit, _)| *exit == other)
                        {
                            crate::route::Measure {
                                feet,
                                ..Default::default()
                            }
                        } else {
                            if !self.extend_route(pack, cell) {
                                return;
                            }
                            let mut measured = self.measures.last().copied().unwrap_or_default();
                            measured.feet += stair.feet(&self.scene);
                            measured
                        };
                        arrival.floor = other.floor;
                        self.record_waypoint();
                        self.route.push(other.cell);
                        self.measures.push(arrival);
                        self.record_waypoint();
                    }
                    self.select_floor(other.floor);
                    self.view_wants.push(Command::CenterGmOn(other.cell));
                }
            }
            Command::RemoveStair(cell)
            | Command::ToggleStair(cell)
            | Command::StairLength(cell, _) => {
                let end = self.scene.landing(cell);
                if let Some(i) = self.scene.stairs.iter().position(|s| s.ends.contains(&end)) {
                    self.begin_edit();
                    let stair = self.scene.stairs[i].clone();
                    match command {
                        Command::ToggleStair(_) => self.scene.stairs[i].open = !stair.open,
                        Command::StairLength(_, change) => {
                            let manual_ft = change.map(|up| {
                                if up {
                                    (stair.feet(&self.scene) + 5)
                                        .min(crate::scene::Stair::MAX_MANUAL_FT)
                                } else {
                                    stair.feet(&self.scene).saturating_sub(5).max(5)
                                }
                            });
                            let candidate = crate::scene::Stair { manual_ft, ..stair };
                            let new_length = candidate.feet(&self.scene);
                            if candidate.positions.iter().all(|p| p.feet < new_length) {
                                if new_length != self.scene.stairs[i].feet(&self.scene) {
                                    self.apply(pack, Command::ClearRoute);
                                }
                                self.scene.stairs[i] = candidate;
                            }
                        }
                        _ => {
                            self.apply(pack, Command::ClearRoute);
                            self.scene.stairs.remove(i);
                        }
                    }
                    self.finish_edit();
                }
            }
            Command::StopOnStair(cell, feet) => {
                if let Some((_, name)) = self.resumed_stair.clone() {
                    self.stop_on_stair(cell, &name, feet);
                } else {
                    self.wants = Some(command);
                }
            }
            Command::ResumeStair(cell, index) => {
                let end = self.scene.landing(cell);
                if let Some(i) = self
                    .scene
                    .stairs()
                    .iter()
                    .position(|s| s.ends.contains(&end))
                    && let Some(p) = self.scene.stairs()[i].positions.get(index)
                {
                    let name = p.name.clone();
                    self.apply(pack, Command::ClearRoute);
                    self.set_mode(Command::SetMode(Mode::Route));
                    self.resumed_stair = Some((i, name));
                }
            }
            Command::ConfirmStairExit => {
                if !self.route.is_empty()
                    && let Some((i, name)) = self.resumed_stair.clone()
                {
                    self.begin_edit();
                    if let Some(stair) = self.scene.stairs.get_mut(i) {
                        stair.positions.retain(|p| p.name != name);
                    }
                    self.finish_edit();
                    self.apply(pack, Command::ClearRoute);
                }
            }
            Command::ClearRoute => {
                self.resumed_stair = None;
                self.route.clear();
                self.route_ends.clear();
                self.measures.clear();
                self.route_preview = None;
                self.route_unreachable = None;
            }

            Command::ToggleCurtain => {
                self.pointer = None;
                self.curtain.toggle();
            }
            Command::ToggleImageBoard => {
                self.active_handout = None;
                self.showing_image = !self.showing_image;
                self.curtain.close();
                self.stroke_start = None;
                self.brush_last = None;
            }
            Command::TurnClockwise => self.viewport.turn_clockwise(grid),
            Command::TurnCounterclockwise => self.viewport.turn_counterclockwise(grid),
            Command::Pan { dx, dy } => self.viewport.pan_on_screen(dx, dy, grid),
            Command::CenterOn(cell) => self.viewport.center_on(cell, grid),
            Command::CellBigger => self.viewport.set_calibration(calibration.bigger(), grid),
            Command::CellSmaller => self.viewport.set_calibration(calibration.smaller(), grid),
            Command::RevealAt(cell) | Command::HideAt(cell) => {
                let reveal = matches!(command, Command::RevealAt(_));
                let brush = self.brush;
                self.scene.fog_mut().brush(grid, cell, brush, reveal);
            }
            Command::ToggleArea(id) => {
                let open = self.scene.fog().area_revealed(grid, id) == Some(true);
                self.scene.fog_mut().set_area(grid, id, !open);
            }
            Command::BrushBigger => {
                self.tools.brush_bigger();
                self.sync_tools();
            }
            Command::BrushSmaller => {
                self.tools.brush_smaller();
                self.sync_tools();
            }
            Command::SetBrush(size) => {
                self.tools.set_brush(size);
                self.sync_tools();
            }
            Command::SetVegetationDensity(density) => self.tools.vegetation_density = density,
            Command::RevealAll | Command::HideAll => {
                let reveal = matches!(command, Command::RevealAll);
                self.scene.fog_mut().set_all(grid, reveal);
            }
            Command::ToggleDoor(cell) => {
                // Anything but a door is left as it is.
                let _ = self.scene.toggle_door(cell);
            }
            Command::ToggleAutoExpand => {
                self.finish_edit();
                self.begin_edit();
                self.scene.auto_expand = !self.scene.auto_expand;
                self.finish_edit();
            }
            Command::NextLight => {
                self.scene.ambient = match self.scene.ambient {
                    LightLevel::Dark => LightLevel::Dim,
                    LightLevel::Dim => LightLevel::Bright,
                    LightLevel::Bright => LightLevel::Dark,
                };
            }
            Command::Game(action) => self.game_action(action),
            Command::Construction(action) => {
                self.wall_control(action);
                if self.room_kind() == crate::construction::RoomKind::Natural
                    && let Some(pack) = pack
                {
                    self.init_natural_materials(pack);
                }
            }
            Command::ChooseProp(i) => {
                self.prop = i.min(props - 1);
                self.set_mode(Command::ArmProp);
            }
            Command::NextProp => self.prop = (self.prop + 1) % props,
            Command::PrevProp => self.prop = (self.prop + props - 1) % props,
            Command::TurnProp => {
                if matches!(self.placing, Some(Placing::Effect(_))) {
                    let turns = if self.tools.tool() == ToolKind::Light {
                        &mut self.tools.source_turns
                    } else {
                        &mut self.tools.effect_turns
                    };
                    *turns = (*turns + 1) % 4;
                } else if self.carrying.is_some() {
                    self.turn_carried(true);
                } else if self.placing == Some(Placing::Prop) {
                    self.rotation = self.rotation.clockwise();
                }
            }
            Command::PlacePropAt(cell) => {
                if let Some(pack) = pack
                    && let Some(prop) = pack.props.get(self.prop)
                {
                    let new = prop.place(cell, self.rotation);
                    // A prop that would stick out of the scene, or stand where its kind cannot,
                    // is not placed.
                    if placement::fits(
                        &self.scene,
                        &pack.props,
                        &placement::ghost(&new),
                        prop.placement,
                    ) {
                        let _ = self.scene.add_object(new);
                    }
                }
            }
            Command::SetAmbient(level) => self.scene.ambient = level,
            Command::CenterGmOn(_)
            | Command::ToggleLayer(_)
            | Command::ToggleGrid
            | Command::ToggleTableFrame
            | Command::ZoomIn
            | Command::ZoomOut
            | Command::ZoomFit => self.view_wants.push(command),
            Command::ArmSelect
            | Command::ArmErase
            | Command::ArmProp
            | Command::ArmEffect(_)
            | Command::ArmSpell(_)
            | Command::SetTool(_)
            | Command::SetPaint(_)
            | Command::SetLook(_)
            | Command::SetMaterial(..)
            | Command::SetToolKind(_)
            | Command::SetMode(_) => self.set_mode(command),
            Command::PlaceEffectAt(cell, kind) => {
                // The cell came from the map, so it is inside the scene.
                if let Ok(id) = self.scene.add_effect(kind, cell)
                    && self.placing == Some(Placing::Effect(kind))
                {
                    for _ in 0..self.effect_turns() {
                        self.scene.turn_effect(id, true);
                    }
                }
            }
            Command::TurnPropAt { cell, clockwise } => {
                if let Some(id) = self.scene.object_at(cell).map(|o| o.id) {
                    self.apply(pack, Command::TurnObject(id, clockwise));
                }
            }
            Command::TurnObject(id, clockwise) => {
                // A prop that cannot stand turned here keeps its place.
                let before = self.scene.clone();
                let _ = self.scene.turn_object(id, clockwise);
                if let Some(pack) = pack
                    && breaks_rules(&self.scene, &pack.props, id)
                {
                    self.scene = before;
                }
            }
            Command::TurnEffectAt { cell, clockwise } => {
                if let Some(id) = self.scene.effect_at(cell).map(|e| e.id) {
                    self.scene.turn_effect(id, clockwise);
                }
            }
            Command::RemoveEffectAt(cell) => {
                if let Some(id) = self.scene.effect_at(cell).map(|e| e.id) {
                    self.scene.remove_effect(id);
                }
            }
            Command::RemoveObject(id) => {
                self.scene.remove_object(id);
                if self.carrying == Some(Carry::Object(id)) {
                    self.clear_selection();
                }
            }
            Command::RemovePropAt(cell) => {
                if let Some(id) = self.scene.object_at(cell).map(|o| o.id) {
                    self.scene.remove_object(id);
                }
            }
            // Saving, leaving and the note dialog need the registry: the autosave does them.
            Command::SaveScene
            | Command::FloorAction(_)
            | Command::SceneAudio
            | Command::CampaignHandouts
            | Command::PrepareHandouts
            | Command::ToRegistry
            | Command::AddNoteAt(_)
            | Command::EditNoteAt(_)
            | Command::FloorPosition(_) => self.wants = Some(command),
            Command::SelectFloor(floor) => {
                self.select_floor(floor);
            }
            Command::CycleFloorContours => {
                let below = self.scene.adjacent_floor(false).is_some();
                let above = self.scene.adjacent_floor(true).is_some();
                let modes = [(false, false), (true, false), (false, true), (true, true)];
                let current = usize::from(below && self.show_lower_floor)
                    + 2 * usize::from(above && self.show_upper_floor);
                if let Some(next) = (1..=4)
                    .map(|step| modes[(current + step) % 4])
                    .find(|&(low, high)| (!low || below) && (!high || above))
                {
                    (self.show_lower_floor, self.show_upper_floor) = next;
                }
            }
            Command::CycleFloor => {
                self.cycle_floor();
            }
            Command::ShowFloor => {
                self.show_selected_floor();
            }
            Command::EditRoof(floor, pos, edit) => {
                self.scene.edit_roof(floor, pos, edit);
            }
            Command::SetBalcony(cell, mark, enabled) => {
                self.scene.set_balcony_mark(cell, mark, enabled);
            }
            Command::RemoveNoteAt(cell) => {
                if let Some(id) = self.scene.note_at(cell).map(|n| n.id) {
                    self.scene.remove_note(id);
                }
            }
            // Spells are done by `spells::apply` before this match; the menu opens the chosen
            // thing's own list itself.
            Command::RemoveSpellAt(_)
            | Command::ClearSpells
            | Command::MenuFor(..)
            | Command::StairScale(_, _)
            | Command::StairMenu(_)
            | Command::BalconyMenu(_)
            | Command::BalconySide(..) => {}
            Command::SetLookAt(cell, look) => {
                if let Some(old) = self.scene.cell(cell) {
                    let _ = self.scene.set_cell(cell, Cell { look, ..old });
                }
            }
            Command::ToggleSecretDoor(cell) => {
                if let Some(old) = self.scene.cell(cell)
                    && let CellKind::Door { open, secret } = old.kind
                {
                    let kind = CellKind::Door {
                        open,
                        secret: !secret,
                    };
                    let _ = self.scene.set_cell(cell, Cell { kind, ..old });
                }
            }
            Command::RemoveLightAt(cell) => {
                if let Some(id) = self.scene.light_at(cell).map(|light| light.id) {
                    self.scene.remove_light(id);
                }
            }
            Command::SetZoneAt(cell, level) => {
                self.scene.set_light_zone(cell, level);
            }
            Command::BreachWallAt(cell) => {
                crate::edit::breach_wall(&mut self.scene, cell);
            }
            Command::EraseCellAt(cell) => {
                if let Some(old) = self.scene.cell(cell) {
                    let blank = Cell {
                        kind: CellKind::Void,
                        look: 0,
                        ..old
                    };
                    let _ = self.scene.set_cell(cell, blank);
                }
            }
        }
    }

    /// The same topmost movable item for selection, double-click, R and Delete.
    #[must_use]
    pub fn selectable_at(&self, cell: CellPos, layers: crate::layers::Layers) -> Option<Carry> {
        use crate::layers::Layer;
        if layers.shows(Layer::Props)
            && let Some(o) = self.scene.object_at(cell)
        {
            return Some(Carry::Object(o.id));
        }
        if layers.shows(Layer::Effects)
            && let Some(e) = self.scene.effect_at(cell)
        {
            return Some(Carry::Effect(e.id));
        }
        if layers.shows(Layer::Light) {
            return self.scene.light_at(cell).map(|l| Carry::Light(l.id));
        }
        None
    }

    pub fn clear_selection(&mut self) {
        self.carrying = None;
        self.carried_rotation = None;
    }

    pub fn pick(&mut self, target: Carry) -> bool {
        let valid = match target {
            Carry::Effect(id) => self.scene.effects().iter().any(|e| e.id == id),
            Carry::Light(id) => self.scene.lights().iter().any(|l| l.id == id),
            Carry::Object(id) => self.scene.objects().iter().any(|o| o.id == id),
        };
        if valid && self.carrying != Some(target) {
            self.set_mode(Command::SetMode(Mode::Select));
            self.carrying = Some(target);
        }
        valid
    }

    #[must_use]
    pub fn effect_preview(&self) -> Option<(EffectKind, u8)> {
        if let Some(Carry::Effect(id)) = self.carrying {
            let e = self.scene.effects().iter().find(|e| e.id == id)?;
            return Some((
                e.kind,
                self.carried_rotation.unwrap_or(e.rotation).quarter_turns(),
            ));
        }
        match self.placing {
            Some(Placing::Effect(kind)) => Some((kind, self.effect_turns())),
            _ => None,
        }
    }

    /// Preview rotation never changes a different object or a future prop selection.
    #[must_use]
    pub fn rotation_command(&self, hovered: Option<Carry>) -> Option<Command> {
        if self.carrying.is_some()
            || matches!(
                self.placing,
                Some(Placing::Prop | Placing::Effect(_) | Placing::Spell(_))
            )
        {
            return Some(Command::TurnProp);
        }
        match hovered? {
            Carry::Object(id) => Some(Command::TurnObject(id, true)),
            Carry::Effect(id) => Some(Command::Game(crate::game_tools::GameAction::Turn(id, true))),
            Carry::Light(_) => None,
        }
    }

    /// Picks an existing prop by id and switches to Select.
    pub fn pick_object(&mut self, id: ObjectId) -> bool {
        self.pick(Carry::Object(id))
    }

    #[must_use]
    pub fn carried_object(&self) -> Option<&MapObject> {
        let Some(Carry::Object(id)) = self.carrying else {
            return None;
        };
        self.scene.objects().iter().find(|object| object.id == id)
    }

    #[must_use]
    pub fn carried_object_at(&self, pos: CellPos) -> Option<MapObject> {
        let mut object = self.carried_object()?.clone();
        object.pos = pos;
        object.rotation = self.carried_rotation.unwrap_or(object.rotation);
        Some(object)
    }

    /// Rotates the carried preview. The scene changes only when the object is placed.
    pub fn turn_carried(&mut self, clockwise: bool) -> bool {
        let rotation = match self.carrying {
            Some(Carry::Effect(id)) => self
                .scene
                .effects()
                .iter()
                .find(|e| e.id == id)
                .map(|e| e.rotation),
            _ => self.carried_object().map(|object| object.rotation),
        };
        let Some(rotation) = self.carried_rotation.or(rotation) else {
            return false;
        };
        self.carried_rotation = Some(if clockwise {
            rotation.clockwise()
        } else {
            rotation.counterclockwise()
        });
        true
    }

    /// The select tool's click: picks up what stands in the cell, or puts down what it carries.
    pub fn select_at(&mut self, props: &[Prop], cell: CellPos) {
        self.select_visible_at(props, cell, crate::layers::Layers::default());
    }

    pub fn select_visible_at(
        &mut self,
        props: &[Prop],
        cell: CellPos,
        layers: crate::layers::Layers,
    ) {
        match self.carrying {
            Some(Carry::Object(id)) => {
                if let Some(preview) = self.carried_object_at(cell) {
                    let (rule, _) = placement::rule(props, &preview.prop);
                    if placement::fits(&self.scene, props, &preview, rule)
                        && self
                            .scene
                            .move_object_rotated(id, cell, Some(preview.rotation))
                            .is_ok()
                    {
                        self.carrying = None;
                        self.carried_rotation = None;
                    }
                }
            }
            Some(Carry::Light(id)) => {
                self.scene.move_light(id, cell);
                self.carrying = None;
            }
            Some(Carry::Effect(id)) => {
                if self
                    .scene
                    .move_effect_rotated(id, cell, self.carried_rotation)
                    .is_ok()
                {
                    self.carrying = None;
                    self.carried_rotation = None;
                }
            }
            None => {
                if let Some(target) = self.selectable_at(cell, layers) {
                    self.pick(target);
                }
            }
        }
    }

    /// The eraser: every prop and effect touching the brush's cells goes. Returns whether
    /// something went, so holding the button over bare floor costs nothing.
    pub fn erase_at(&mut self, cell: CellPos) -> bool {
        let grid = self.scene.grid();
        let cells = crate::edit::brush_cells(grid, cell, self.brush);
        let (props, effects, lights) = match self.tools.mode().spec().action {
            ModeAction::RemoveProps => (true, false, false),
            ModeAction::RemoveEffects => (false, true, false),
            ModeAction::RemoveLights => (false, false, true),
            _ => return false,
        };
        let gives_light = |kind: EffectKind| kind.light(CellPos::new(0, 0)).is_some();
        let scene = &self.scene;
        let effect_here = |c: CellPos| {
            scene
                .effects()
                .iter()
                .find(|e| e.pos == c && gives_light(e.kind) == lights)
                .map(|e| e.id)
        };
        let light_here = |c: CellPos| {
            scene
                .lights()
                .iter()
                .find(|l| l.source.pos == c)
                .map(|l| l.id)
        };
        let any = cells.iter().any(|&c| {
            (props && scene.object_at(c).is_some())
                || ((effects || lights) && effect_here(c).is_some())
                || (lights && (light_here(c).is_some() || scene.light_zone(c).is_some()))
        });
        if !any {
            return false;
        }
        for c in cells {
            while let Some(id) = props
                .then(|| self.scene.object_at(c).map(|o| o.id))
                .flatten()
            {
                self.scene.remove_object(id);
            }
            if effects || lights {
                while let Some(id) = self
                    .scene
                    .effects()
                    .iter()
                    .find(|e| e.pos == c && gives_light(e.kind) == lights)
                    .map(|e| e.id)
                {
                    self.scene.remove_effect(id);
                }
            }
            if lights {
                while let Some(id) = self
                    .scene
                    .lights()
                    .iter()
                    .find(|l| l.source.pos == c)
                    .map(|l| l.id)
                {
                    let _ = self.scene.remove_light(id);
                }
                self.scene.set_light_zone(c, None);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calibration::Calibration;
    use crate::grid::GridSize;
    use crate::scene::{Blocks, NewObject};
    use crate::viewport::ScreenSize;

    #[test]
    fn scene_menu_can_disable_and_restore_edge_growth() {
        let mut s = session();
        s.apply(None, Command::SetMode(Mode::TerrainBrush));
        let menus = crate::toolbar::menu_bar(&s.scene, &crate::menu::MenuInfo::default());
        let toggle = menus[2]
            .entries
            .iter()
            .find(|entry| entry.label.contains("Авторасширение"))
            .and_then(|entry| entry.command)
            .expect("scene menu must offer automatic expansion");
        let grid = s.scene.grid();
        s.apply(None, toggle);
        assert!(s.expand_for_edit((0, 0), None).is_none());
        assert_eq!(s.scene.grid(), grid);
        s.apply(None, Command::Undo);
        assert!(s.scene.auto_expand);
        s.apply(None, toggle);
        s.apply(None, toggle);
        assert!(s.expand_for_edit((0, 0), None).is_some());
    }

    #[test]
    fn a_brush_makes_room_at_the_edge_and_undo_restores_the_map() {
        let mut s = session();
        s.apply(None, Command::SetMode(Mode::TerrainBrush));
        let old = s.scene.grid();
        let edge = CellPos::new(0, 0);
        let mark = CellPos::new(2, 2);
        s.scene.add_note(mark, "Keep me").unwrap();
        s.scene.fog_mut().set_revealed(old, mark, true);
        s.stroke_start = Some(mark);
        s.brush_last = Some(mark);
        s.route = vec![mark];
        s.pointer = Some(mark);
        let before = s.scene.clone();
        assert!(s.expand_for_edit((5, 4), None).is_none());

        let growth = s.expand_for_edit((0, 0), None).unwrap();
        let shifted_mark = growth.translate(mark);
        assert!(growth.shift_x > 0 && growth.shift_y > 0);
        assert_eq!(s.scene.note_at(shifted_mark).unwrap().text, "Keep me");
        let grid = s.scene.grid();
        assert!(s.scene.fog().is_revealed(grid, shifted_mark));
        assert!(!s.scene.fog().is_revealed(grid, edge));
        assert_eq!(s.stroke_start, Some(shifted_mark));
        assert_eq!(s.brush_last, Some(shifted_mark));
        let edited = growth.translate(edge);
        crate::edit::paint_look(&mut s.scene, &[edited], Paint::Wall, 0);
        s.finish_edit();
        s.apply(None, Command::Undo);
        assert_eq!(s.scene, before);
        assert_eq!(s.route, [mark]);
        assert_eq!(s.pointer, Some(mark));
    }

    #[test]
    fn undoing_growth_clears_a_route_through_removed_cells() {
        let mut s = session();
        let grid = s.scene.grid();
        for y in 0..grid.rows() {
            s.scene
                .set_cell(
                    CellPos::new(1, y),
                    Cell {
                        kind: CellKind::Wall,
                        ..Cell::default()
                    },
                )
                .unwrap();
        }
        s.apply(None, Command::SetMode(Mode::TerrainBrush));
        let growth = s.expand_for_edit((0, 0), None).unwrap();
        s.finish_edit();
        let start = growth.translate(CellPos::new(0, 0));
        let end = growth.translate(CellPos::new(2, 0));
        s.apply(None, Command::RoutePoint(start));
        s.apply(None, Command::RoutePoint(end));
        assert_eq!(s.route.last(), Some(&end));
        assert!(s.route.iter().any(|pos| pos.y < growth.shift_y));

        s.apply(None, Command::Undo);
        assert_eq!(s.scene.grid(), grid);
        assert_eq!(s.route, []);
        assert_eq!(s.route_feet(), 0);
    }

    #[test]
    fn a_stroke_can_cross_an_edge_and_then_continue_along_it() {
        let mut s = session();
        s.apply(None, Command::SetMode(Mode::TerrainRect));
        let start = CellPos::new(4, 3);
        s.stroke_start = Some(start);
        let growth = s.expand_for_edit((5, -3), None).unwrap();
        assert!(growth.shift_y >= 3);
        assert_eq!(s.stroke_start, Some(growth.translate(start)));
        assert!(
            s.expand_for_edit((6, i64::from(growth.shift_y) - 3), None)
                .is_none()
        );
    }

    #[test]
    fn growth_respects_each_side_limit_and_requires_a_building_tool() {
        let mut s = session();
        let grid = GridSize::new(1000, 998).unwrap();
        s.scene = Scene::new("Large map", grid, ThemeId(0));
        let edge = (999, 997);
        s.apply(None, Command::SetMode(Mode::TerrainErase));
        assert!(s.expand_for_edit(edge, None).is_none());
        s.apply(None, Command::SetMode(Mode::WallLine));
        assert_eq!(s.expand_for_edit(edge, None), Some(Growth::default()));
        assert_eq!(s.scene.grid(), GridSize::new(1000, 1000).unwrap());
        assert!(s.expand_for_edit((999, 999), None).is_none());
        s.apply(None, Command::Undo);
        assert_eq!(s.scene.grid(), grid);
    }

    #[test]
    fn undo_keeps_thirty_completed_edits_and_skips_no_ops() {
        let mut s = session();
        for i in 0..32 {
            s.begin_edit();
            s.scene.name = i.to_string();
            s.finish_edit();
            s.begin_edit();
            s.finish_edit();
        }
        for _ in 0..31 {
            s.apply(None, Command::Undo);
        }
        assert_eq!(s.scene.name, "1");
    }

    #[test]
    fn route_counts_each_leg_and_ping_respects_fog() {
        let mut s = session();
        if s.curtain.is_closed() {
            s.curtain.toggle();
        }
        let cell = CellPos::new(2, 3);
        for pos in [CellPos::new(0, 0), CellPos::new(2, 0), cell] {
            s.apply(None, Command::RoutePoint(pos));
        }
        assert_eq!(s.route_length(), 5);
        s.apply(None, Command::PointAt(cell));
        assert_eq!(s.visible_pointer(), None);
        s.apply(None, Command::RevealAt(cell));
        s.apply(None, Command::PointAt(cell));
        assert_eq!(s.visible_pointer(), Some(cell));
    }

    #[test]
    fn dense_undo_restores_thirty_full_size_edits() {
        let mut s = session();
        let grid = GridSize::new(512, 512).unwrap();
        s.open_scene(Scene::new("large", grid, ThemeId(0)), s.viewport);
        let original = s.scene.clone();
        let cells: Vec<_> = (0..grid.rows())
            .flat_map(|y| (0..grid.cols()).map(move |x| CellPos::new(x, y)))
            .collect();
        for look in 0..30 {
            s.begin_edit();
            crate::edit::paint_look(&mut s.scene, &cells, Paint::Floor, look);
            s.finish_edit();
        }
        let start = std::time::Instant::now();
        for _ in 0..30 {
            s.apply(None, Command::Undo);
        }
        eprintln!(
            "30 dense undos: {:?}; terrain buffers: {} bytes",
            start.elapsed(),
            30 * cells.len() * size_of::<Cell>()
        );
        assert_eq!(s.scene, original);
    }

    fn session() -> Session {
        let grid = GridSize::new(10, 8).unwrap();
        let mut scene = Scene::new("проба", grid, ThemeId(0));
        for y in 0..grid.rows() {
            for x in 0..grid.cols() {
                let floor = Cell {
                    kind: CellKind::Floor,
                    theme: ThemeId(0),
                    look: 0,
                };
                scene.set_cell(CellPos::new(x, y), floor).unwrap();
            }
        }
        let screen = ScreenSize {
            width_px: 1920,
            height_px: 1080,
        };
        Session::new(scene, Viewport::new(screen, Calibration::default()))
    }

    fn barrel(x: u32, y: u32) -> NewObject {
        NewObject {
            prop: "barrel".to_owned(),
            pos: CellPos::new(x, y),
            width: 1,
            height: 1,
            rotation: Rotation::R0,
            blocks: Blocks::default(),
        }
    }

    #[test]
    fn every_mode_tells_the_drawing_code_what_the_left_button_does() {
        let mut s = session();
        let cases = [
            (Mode::Select, false, Some(Placing::Select)),
            (Mode::TerrainBrush, true, None),
            (Mode::WallRoom, true, None),
            (Mode::Door, true, None),
            (Mode::PropPlace, false, Some(Placing::Prop)),
            (Mode::PropRemove, false, Some(Placing::Erase)),
            (Mode::SpellRemove, true, None),
            (Mode::FogBrush, false, None),
            (Mode::FogRoom, false, None),
        ];
        for (mode, editing, placing) in cases {
            s.set_mode(Command::SetMode(mode));
            assert_eq!(s.tools.mode(), mode);
            assert_eq!((mode, s.editing), (mode, editing), "{mode:?}");
            assert_eq!(s.placing, placing, "{mode:?}");
        }
        s.set_mode(Command::SetMode(Mode::Door));
        assert_eq!(s.paint, Paint::Door);
        s.set_mode(Command::SetMode(Mode::WallLine));
        assert_eq!((s.tool, s.paint), (Tool::Line, Paint::Wall));
    }

    #[test]
    fn choosing_a_tool_or_a_paint_picks_the_matching_mode() {
        let mut s = session();
        s.apply(None, Command::SetToolKind(ToolKind::Walls));
        assert_eq!(s.tools.tool(), ToolKind::Walls);
        s.apply(None, Command::SetTool(Tool::Fill));
        assert_eq!(s.tools.mode(), Mode::TerrainFill);
        s.apply(None, Command::SetPaint(Paint::Door));
        assert_eq!(s.tools.mode(), Mode::Door);
        s.apply(None, Command::SetPaint(Paint::Void));
        assert_eq!(s.terrain, Paint::Void);
        assert_eq!(s.tools.tool(), ToolKind::Terrain);
        s.apply(None, Command::SetLook(3));
        assert_eq!(s.terrain_look, 3, "the look goes to the tool in hand");
        s.apply(None, Command::SetToolKind(ToolKind::Walls));
        s.apply(None, Command::SetLook(2));
        assert_eq!(s.wall_look, 2);
    }

    #[test]
    fn new_and_reopened_scenes_start_with_the_terrain_tool() {
        let mut s = session();
        assert_eq!(s.tools.tool(), ToolKind::Terrain);
        assert!(s.editing);
        s.apply(None, Command::SetToolKind(ToolKind::Fog));
        assert_eq!(s.tools.tool(), ToolKind::Fog);
        s.open_scene(s.scene.clone(), s.viewport);
        assert_eq!(s.tools.tool(), ToolKind::Terrain);
        assert!(s.editing);
    }

    #[test]
    fn a_lamp_goes_to_the_light_tool_and_smoke_to_the_effects_tool() {
        let mut s = session();
        s.apply(None, Command::ArmEffect(EffectKind::Campfire));
        assert_eq!(s.light_effect, EffectKind::Campfire);
        assert_eq!(s.tools.mode(), Mode::LightSource);
        s.apply(None, Command::ArmEffect(EffectKind::Smoke));
        assert_eq!(s.effect, EffectKind::Smoke);
        assert_eq!(s.tools.mode(), Mode::EffectPlace);
    }

    #[test]
    fn a_chosen_spell_is_armed_and_the_keys_resize_it() {
        let mut s = session();
        s.apply(None, Command::ArmSpell(0));
        assert_eq!(s.placing, Some(Placing::Spell(0)));
        let armed = s.armed_spell.unwrap();
        s.apply(None, Command::BrushBigger);
        let bigger = s.armed_spell.unwrap();
        assert_eq!(bigger.shape.size_ft(), armed.shape.size_ft() + 5);
        s.apply(None, Command::SetToolKind(ToolKind::Props));
        assert_eq!(s.armed_spell, None, "another tool drops the armed spell");
    }

    #[test]
    fn spells_can_be_taken_off_one_by_one_or_all_at_once() {
        let mut s = session();
        let spell = |cells: Vec<CellPos>| PlacedSpell {
            cast_id: None,
            spell: 0,
            cells,
            from: crate::spells::Point::new(0.0, 0.0),
            angle: 0.0,
            cast_at: 0.0,
        };
        s.spells.push(spell(vec![CellPos::new(1, 1)]));
        s.spells.push(spell(vec![CellPos::new(5, 5)]));
        s.apply(None, Command::RemoveSpellAt(CellPos::new(1, 1)));
        assert_eq!(s.spells.len(), 1);
        s.apply(None, Command::ClearSpells);
        assert_eq!(s.spells, []);
    }

    #[test]
    fn escape_ends_a_line_then_drops_what_is_carried_then_picks_select() {
        let mut s = session();
        s.apply(None, Command::SetToolKind(ToolKind::Walls));
        s.stroke_start = Some(CellPos::new(1, 1));
        s.carrying = Some(Carry::Object(ObjectId(1)));
        assert_eq!(s.escape(), None);
        assert_eq!(s.stroke_start, None);
        assert!(s.carrying.is_some());
        assert_eq!(s.escape(), None);
        assert_eq!(s.carrying, None);
        assert_eq!(s.escape(), Some(Command::SetToolKind(ToolKind::Select)));
        s.apply(None, Command::SetToolKind(ToolKind::Select));
        assert_eq!(s.escape(), None, "already on the select tool");
    }

    #[test]
    fn fog_commands_use_the_brush_and_the_areas() {
        let mut s = session();
        let grid = s.scene.grid();
        s.apply(None, Command::HideAll);
        assert!(!s.scene.fog().is_revealed(grid, CellPos::new(3, 3)));
        s.apply(None, Command::RevealAt(CellPos::new(3, 3)));
        assert!(s.scene.fog().is_revealed(grid, CellPos::new(3, 3)));
        s.apply(None, Command::HideAt(CellPos::new(3, 3)));
        assert!(!s.scene.fog().is_revealed(grid, CellPos::new(3, 3)));
        s.apply(None, Command::RevealAll);
        assert!(s.scene.fog().is_revealed(grid, CellPos::new(7, 6)));
    }

    #[test]
    fn the_light_of_the_map_goes_round_and_the_curtain_toggles() {
        let mut s = session();
        s.apply(None, Command::SetAmbient(LightLevel::Bright));
        s.apply(None, Command::NextLight);
        assert_eq!(s.scene.ambient, LightLevel::Dark);
        s.apply(None, Command::NextLight);
        assert_eq!(s.scene.ambient, LightLevel::Dim);
        let closed = s.curtain.is_closed();
        s.apply(None, Command::ToggleCurtain);
        assert_ne!(s.curtain.is_closed(), closed);
    }

    #[test]
    fn saving_and_leaving_are_left_to_the_registry() {
        let mut s = session();
        s.apply(None, Command::SaveScene);
        assert_eq!(s.wants, Some(Command::SaveScene));
        s.apply(None, Command::ToRegistry);
        assert_eq!(s.wants, Some(Command::ToRegistry));
    }

    #[test]
    fn the_select_tool_picks_up_and_puts_down_a_prop_and_an_effect() {
        let mut s = session();
        let props = [Prop {
            id: "barrel".into(),
            name: "Бочка".into(),
            name_en: None,
            category: "test".into(),
            file: "barrel.png".into(),
            width: 1,
            height: 1,
            blocks: Blocks::default(),
            placement: crate::placement::Placement::default(),
            surface: false,
        }];
        let id = s.scene.add_object(barrel(2, 2)).unwrap();
        s.select_at(&props, CellPos::new(2, 2));
        assert_eq!(s.carrying, Some(Carry::Object(id)));
        s.select_at(&props, CellPos::new(5, 4));
        assert_eq!(s.carrying, None);
        assert_eq!(
            s.scene.object_at(CellPos::new(5, 4)).map(|o| o.id),
            Some(id)
        );
        let fire = s
            .scene
            .add_effect(EffectKind::Smoke, CellPos::new(1, 1))
            .unwrap();
        s.select_at(&[], CellPos::new(1, 1));
        assert_eq!(s.carrying, Some(Carry::Effect(fire)));
        s.select_at(&[], CellPos::new(0, 0));
        assert_eq!(
            s.scene.effect_at(CellPos::new(0, 0)).map(|e| e.id),
            Some(fire)
        );
        s.select_at(&[], CellPos::new(9, 7));
        assert_eq!(s.carrying, None, "bare floor picks nothing up");
    }

    #[test]
    fn the_eraser_takes_props_and_effects_under_the_brush_and_says_if_anything_went() {
        let mut s = session();
        s.scene.add_object(barrel(2, 2)).unwrap();
        s.scene
            .add_effect(EffectKind::Smoke, CellPos::new(2, 2))
            .unwrap();
        s.apply(None, Command::SetMode(Mode::PropRemove));
        s.erase_at(CellPos::new(2, 2));
        assert!(s.scene.object_at(CellPos::new(2, 2)).is_none());
        assert!(
            s.scene.effect_at(CellPos::new(2, 2)).is_some(),
            "only props in this mode"
        );
        s.apply(None, Command::SetMode(Mode::EffectRemove));
        s.erase_at(CellPos::new(2, 2));
        assert!(s.scene.effect_at(CellPos::new(2, 2)).is_none());
    }

    #[test]
    fn opening_a_scene_resets_what_belonged_to_the_last_one() {
        let mut s = session();
        s.stroke_start = Some(CellPos::new(1, 1));
        s.save_note = Some("не вышло".to_owned());
        s.apply(None, Command::ArmSpell(0));
        s.spells.push(PlacedSpell {
            cast_id: None,
            spell: 0,
            cells: Vec::new(),
            from: crate::spells::Point::new(0.0, 0.0),
            angle: 0.0,
            cast_at: 0.0,
        });
        let grid = GridSize::new(4, 4).unwrap();
        let viewport = s.viewport;
        s.open_scene(Scene::new("другая", grid, ThemeId(0)), viewport);
        assert_eq!(s.scene.name, "другая");
        assert!(s.editing && s.placing.is_none() && s.stroke_start.is_none());
        assert!(s.save_note.is_none() && s.spells.is_empty() && s.armed_spell.is_none());
    }
}
