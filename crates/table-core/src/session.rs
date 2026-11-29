//! The GM's session: the open scene and everything the editor remembers about what the left
//! button does. No windows and no pictures, so every rule here is tested. The app keeps one
//! of these inside its `Table` resource and only draws it.

use crate::edit::{Paint, Tool};
use crate::effects::{EffectId, EffectKind};
use crate::grid::CellPos;
use crate::light::LightLevel;
use crate::menu::{Command, Placing};
use crate::pack::{Prop, TexturePack};
use crate::placement::{self, breaks_rules};
use crate::scene::{Cell, CellKind, ObjectId, Rotation, Scene, ThemeId};
use crate::screens::Curtain;
use crate::spells::{Armed, PlacedSpell};
use crate::tools::{Mode, ToolKind, ToolState};
use crate::viewport::Viewport;

/// What the select tool picked up and carries to the next click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carry {
    Object(ObjectId),
    Effect(EffectId),
}

/// A drawing tool and the material and texture it draws with.
type Stroke = (Tool, (Paint, u8));

#[derive(Debug)]
pub struct Session {
    pub scene: Scene,
    /// The chosen tool, its mode and every tool's brush. The fields below up to `placing`
    /// follow from it (see [`Session::sync_tools`]); the drawing code reads them.
    pub tools: ToolState,
    /// What the terrain tool paints: floor inside or ground outside, and which texture.
    pub terrain: Paint,
    pub terrain_look: u8,
    /// Which of the theme's wall textures the walls tool draws.
    pub wall_look: u8,
    /// The effect the effects tool puts down, and the fire or lamp the light tool does.
    pub effect: EffectKind,
    pub light_effect: EffectKind,
    /// The spell the spells tool lays.
    pub spell: usize,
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
    /// The GM window's view commands, done where the window is known.
    pub view_wants: Vec<Command>,
    /// Spells on the map. They are not part of the scene and never saved.
    pub spells: Vec<PlacedSpell>,
    /// The spell the left button places while `placing` is a spell.
    pub armed_spell: Option<Armed>,
    /// The black cover over the table; closed when the program starts.
    pub curtain: Curtain,
    /// Cells where the last stroke could not put a wall, flashed red, and when.
    pub refused: (Vec<CellPos>, f64),
}

impl Session {
    #[must_use]
    pub fn new(scene: Scene, viewport: Viewport) -> Self {
        Self {
            scene,
            tools: ToolState::default(),
            terrain: Paint::Floor,
            terrain_look: 0,
            wall_look: 0,
            effect: EffectKind::Smoke,
            light_effect: EffectKind::Campfire,
            spell: 0,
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
            view_wants: Vec::new(),
            spells: Vec::new(),
            armed_spell: None,
            curtain: Curtain::default(),
            refused: (Vec::new(), 0.0),
        }
    }

    /// Puts a scene on the table: the view as given, the left button drawing it, spells
    /// gone (they dissipate when the GM leaves a scene).
    pub fn open_scene(&mut self, scene: Scene, viewport: Viewport) {
        self.viewport = viewport;
        self.scene = scene;
        self.editing = true;
        self.placing = None;
        self.stroke_start = None;
        self.brush_last = None;
        self.look = 0;
        self.wants = None;
        self.save_note = None;
        self.spells.clear();
        self.armed_spell = None;
    }

    /// The spell commands: taking spells off, and while a spell is chosen, [ and ] size it
    /// and R changes how walls stop it. True when the command was one of them.
    fn apply_spell_command(&mut self, command: Command) -> bool {
        let placing_spell = matches!(self.placing, Some(Placing::Spell(_)));
        match command {
            Command::RemoveSpellAt(cell) => self.spells.retain(|s| !s.cells.contains(&cell)),
            Command::ClearSpells => self.spells.clear(),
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
        if self.stroke_start.is_some() {
            self.stroke_start = None;
        } else if self.carrying.is_some() {
            self.carrying = None;
        } else if self.tools.tool() != ToolKind::Select {
            return Some(Command::SetToolKind(ToolKind::Select));
        }
        None
    }

    /// Fills the fields the drawing code reads (`editing`, `tool`, `paint`, `look`, `placing`,
    /// `brush`) from the chosen tool and mode.
    pub fn sync_tools(&mut self) {
        let mode = self.tools.mode();
        let (terrain, wall) = (
            (self.terrain, self.terrain_look),
            (Paint::Wall, self.wall_look),
        );
        // What the old drawing code does for each mode: a stroke, or placing something.
        let (stroke, placing): (Option<Stroke>, Option<Placing>) = match mode {
            Mode::Select => (None, Some(Placing::Select)),
            Mode::TerrainBrush => (Some((Tool::Brush, terrain)), None),
            Mode::TerrainRect => (Some((Tool::Rect, terrain)), None),
            Mode::TerrainFill => (Some((Tool::Fill, terrain)), None),
            Mode::TerrainErase => (Some((Tool::Brush, (Paint::Void, 0))), None),
            Mode::WallRect => (Some((Tool::Rect, wall)), None),
            Mode::WallRoom => (Some((Tool::Room, wall)), None),
            Mode::WallLine => (Some((Tool::Line, wall)), None),
            // Shown by the pointer as one door cell or a floor brush; done in `editor`.
            Mode::Door | Mode::SecretDoor => (Some((Tool::Brush, (Paint::Door, 0))), None),
            Mode::WallRemove | Mode::LightZone(_) => (Some((Tool::Brush, (Paint::Floor, 0))), None),
            Mode::PropPlace => (None, Some(Placing::Prop)),
            Mode::EffectPlace => (None, Some(Placing::Effect(self.effect))),
            Mode::LightSource => (None, Some(Placing::Effect(self.light_effect))),
            Mode::PropRemove | Mode::EffectRemove | Mode::LightRemove => {
                (None, Some(Placing::Erase))
            }
            Mode::SpellCast => (None, Some(Placing::Spell(self.spell))),
            Mode::SpellRemove | Mode::FogBrush | Mode::FogRoom => (None, None),
        };
        self.editing = stroke.is_some() || mode == Mode::SpellRemove;
        if let Some((tool, (paint, look))) = stroke {
            self.tool = tool;
            self.paint = paint;
            self.look = look;
        }
        if placing != self.placing {
            self.armed_spell = match placing {
                Some(Placing::Spell(i)) => Armed::new(i),
                _ => None,
            };
            self.stroke_start = None;
        }
        self.placing = placing;
        self.brush = self.tools.radius();
    }

    /// What the left button does from now on: which tool and mode, and what it draws with.
    pub fn set_mode(&mut self, command: Command) {
        // Whatever the select tool carried is dropped where it stood.
        self.carrying = None;
        let before = self.tools.mode();
        match command {
            Command::ToggleEditor => {
                let game = self.tools.in_game();
                self.tools.set_game(!game);
            }
            Command::FogMode | Command::DrawMode => {
                self.tools.set_game(matches!(command, Command::FogMode));
            }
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
                self.spell = i;
                self.tools.set_mode(Mode::SpellCast);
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
                    if matches!(mode, Mode::WallRect | Mode::WallRoom | Mode::WallLine) {
                        self.tools.set_tool(ToolKind::Walls);
                    } else {
                        self.tools.set_mode(Mode::WallRect);
                    }
                }
                Paint::Door => self.tools.set_mode(Mode::Door),
            },
            Command::SetLook(look) => {
                if self.tools.tool() == ToolKind::Walls {
                    self.wall_look = look;
                } else {
                    self.terrain_look = look;
                }
            }
            _ => {}
        }
        if self.tools.mode() != before {
            self.stroke_start = None;
        }
        self.sync_tools();
    }

    /// Does one GM command.
    #[allow(clippy::too_many_lines)]
    pub fn apply(&mut self, pack: Option<&TexturePack>, command: Command) {
        if self.apply_spell_command(command) {
            return;
        }
        let grid = self.scene.grid();
        let calibration = self.viewport.calibration();
        let props = pack.map_or(1, |p| p.props.len().max(1));
        match command {
            Command::ToggleCurtain => self.curtain.toggle(),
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
            Command::RevealAll | Command::HideAll => {
                let reveal = matches!(command, Command::RevealAll);
                self.scene.fog_mut().set_all(grid, reveal);
            }
            Command::ToggleDoor(cell) => {
                // Anything but a door is left as it is.
                let _ = self.scene.toggle_door(cell);
            }
            Command::NextLight => {
                self.scene.ambient = match self.scene.ambient {
                    LightLevel::Dark => LightLevel::Dim,
                    LightLevel::Dim => LightLevel::Bright,
                    LightLevel::Bright => LightLevel::Dark,
                };
            }
            Command::NextTheme => {
                if let Some(pack) = pack {
                    let themes = u16::try_from(pack.themes.len()).unwrap_or(1).max(1);
                    let current = self.scene.cell(CellPos::new(0, 0)).map_or(0, |c| c.theme.0);
                    self.scene.paint_theme(ThemeId((current + 1) % themes));
                }
            }
            Command::ChooseProp(i) => {
                self.prop = i.min(props - 1);
                self.set_mode(Command::ArmProp);
            }
            Command::NextProp => self.prop = (self.prop + 1) % props,
            Command::PrevProp => self.prop = (self.prop + props - 1) % props,
            Command::TurnProp => self.rotation = self.rotation.clockwise(),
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
            Command::ToggleLayer(_)
            | Command::ToggleGrid
            | Command::ToggleTableFrame
            | Command::ZoomIn
            | Command::ZoomOut
            | Command::ZoomFit => self.view_wants.push(command),
            Command::ToggleEditor
            | Command::FogMode
            | Command::DrawMode
            | Command::ArmSelect
            | Command::ArmErase
            | Command::ArmProp
            | Command::ArmEffect(_)
            | Command::ArmSpell(_)
            | Command::SetTool(_)
            | Command::SetPaint(_)
            | Command::SetLook(_)
            | Command::SetToolKind(_)
            | Command::SetMode(_) => self.set_mode(command),
            Command::PlaceEffectAt(cell, kind) => {
                // The cell came from the map, so it is inside the scene.
                let _ = self.scene.add_effect(kind, cell);
            }
            Command::TurnPropAt { cell, clockwise } => {
                if let Some(id) = self.scene.object_at(cell).map(|o| o.id) {
                    // A prop that cannot stand turned here keeps its place.
                    let before = self.scene.clone();
                    let _ = self.scene.turn_object(id, clockwise);
                    if let Some(pack) = pack
                        && breaks_rules(&self.scene, &pack.props, id)
                    {
                        self.scene = before;
                    }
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
            Command::RemovePropAt(cell) => {
                if let Some(id) = self.scene.object_at(cell).map(|o| o.id) {
                    self.scene.remove_object(id);
                }
            }
            // Saving, leaving and the note dialog need the registry: the autosave does them.
            Command::SaveScene
            | Command::ToRegistry
            | Command::AddNoteAt(_)
            | Command::EditNoteAt(_) => self.wants = Some(command),
            Command::RemoveNoteAt(cell) => {
                if let Some(id) = self.scene.note_at(cell).map(|n| n.id) {
                    self.scene.remove_note(id);
                }
            }
            // Spells are done by `spells::apply` before this match; the menu opens the chosen
            // thing's own list itself.
            Command::RemoveSpellAt(_) | Command::ClearSpells | Command::MenuFor(..) => {}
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
                let ids: Vec<_> = self
                    .scene
                    .lights()
                    .iter()
                    .filter(|l| l.source.pos == cell)
                    .map(|l| l.id)
                    .collect();
                for id in ids {
                    let _ = self.scene.remove_light(id);
                }
            }
            Command::SetZoneAt(cell, level) => {
                self.scene.set_light_zone(cell, level);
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

    /// The select tool's click: picks up what stands in the cell, or puts down what it carries.
    pub fn select_at(&mut self, props: &[Prop], cell: CellPos) {
        match self.carrying.take() {
            Some(Carry::Object(id)) => {
                // A prop that would stick out, or stand where its kind cannot, stays in hand.
                let before = self.scene.clone();
                if self.scene.move_object(id, cell).is_err() || breaks_rules(&self.scene, props, id)
                {
                    self.scene = before;
                    self.carrying = Some(Carry::Object(id));
                }
            }
            Some(Carry::Effect(id)) => {
                // The cell came from the map, so it is inside the scene.
                let _ = self.scene.move_effect(id, cell);
            }
            None => {
                self.carrying = self
                    .scene
                    .object_at(cell)
                    .map(|o| Carry::Object(o.id))
                    .or_else(|| self.scene.effect_at(cell).map(|e| Carry::Effect(e.id)));
            }
        }
    }

    /// The eraser: every prop and effect touching the brush's cells goes. Returns whether
    /// something went, so holding the button over bare floor costs nothing.
    pub fn erase_at(&mut self, cell: CellPos) -> bool {
        let grid = self.scene.grid();
        let cells = crate::edit::brush_cells(grid, cell, self.brush);
        let mode = self.tools.mode();
        let (props, effects, lights) = (
            mode == Mode::PropRemove,
            mode == Mode::EffectRemove,
            mode == Mode::LightRemove,
        );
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
    fn the_edit_and_play_switch_flips() {
        let mut s = session();
        assert!(
            s.tools.in_game(),
            "a session starts with the fog of war in hand"
        );
        s.apply(None, Command::ToggleEditor);
        assert!(!s.tools.in_game());
        s.apply(None, Command::ToggleEditor);
        assert!(s.tools.in_game());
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
        assert!(s.spells.is_empty());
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
