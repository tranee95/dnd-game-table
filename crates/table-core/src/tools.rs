//! The editor's tools and their modes. The GM picks a tool (walls, terrain, light, fog of
//! war…), and only that tool's modes show next to it; the first is chosen at once, so the
//! left button works straight away. A mode that paints with a brush shows the brush slider.
//! Each tool keeps its own last mode and brush size.

use crate::edit::Tool;
use crate::light::LightLevel;
use crate::placement::VegetationDensity;
use crate::ribbon::Icon;

/// A tool on the ribbon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ToolKind {
    /// Picks up a prop, an effect or a light and moves, turns or removes it.
    Select,
    /// Floors inside and ground outside.
    #[default]
    Terrain,
    /// Walls.
    Walls,
    Props,
    /// Smoke, flies, birds and wind.
    Effects,
    /// Light sources, lit and dark areas, the light of the whole map.
    Light,
    /// What the players see: revealed with the brush, by room or all at once.
    Fog,
    /// Spell areas laid over the map during a fight; never saved.
    Spells,
    Doors,
}

impl ToolKind {
    pub const ALL: [Self; 9] = [
        Self::Select,
        Self::Terrain,
        Self::Walls,
        Self::Props,
        Self::Effects,
        Self::Light,
        Self::Fog,
        Self::Spells,
        Self::Doors,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Select => "Выбор",
            Self::Terrain => "Местность",
            Self::Walls => "Стены",
            Self::Props => "Предметы",
            Self::Effects => "Эффекты",
            Self::Light => "Свет",
            Self::Fog => "Туман войны",
            Self::Spells => "Заклинания",
            Self::Doors => "Двери",
        }
    }

    /// The key that picks the tool.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Select => "S",
            Self::Terrain => "M",
            Self::Walls => "W",
            Self::Props => "P",
            Self::Effects => "E",
            Self::Light => "L",
            Self::Fog => "F",
            Self::Spells => "Z",
            Self::Doors => "O",
        }
    }

    const fn index(self) -> usize {
        self as usize
    }

    /// The tool's modes in ribbon order; the first is the one a fresh tool starts with.
    #[must_use]
    pub const fn modes(self) -> &'static [Mode] {
        match self {
            Self::Select => &[Mode::Select, Mode::Pointer, Mode::Hand, Mode::Route],
            Self::Terrain => &[
                Mode::TerrainBrush,
                Mode::TerrainRect,
                Mode::TerrainFill,
                Mode::TerrainErase,
            ],
            Self::Walls => &[
                Mode::WallRect,
                Mode::WallRoom,
                Mode::WallLine,
                Mode::WallRemove,
            ],
            Self::Props => &[Mode::PropPlace, Mode::PropScatter, Mode::PropRemove],
            Self::Effects => &[Mode::EffectPlace, Mode::EffectRemove],
            Self::Light => &[
                Mode::LightSource,
                Mode::LightZone(LightLevel::Bright),
                Mode::LightZone(LightLevel::Dim),
                Mode::LightZone(LightLevel::Dark),
                Mode::LightRemove,
            ],
            Self::Fog => &[Mode::FogBrush, Mode::FogRoom],
            Self::Spells => &[Mode::SpellCast, Mode::SpellRemove],
            Self::Doors => &[Mode::Door, Mode::SecretDoor, Mode::Gate, Mode::Window],
        }
    }
}

/// What the left button does with the chosen tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    Select,
    Hand,
    Pointer,
    Route,
    /// Paints the chosen floor or ground under a round brush.
    TerrainBrush,
    /// Paints a filled rectangle from press to release.
    TerrainRect,
    /// Paints the whole room under the click, up to its walls and doors.
    TerrainFill,
    /// Turns cells back into the default ground outside.
    TerrainErase,
    /// The edge of a rectangle, empty inside.
    WallRect,
    /// Walls on a rectangle's edge, floor inside.
    WallRoom,
    /// A wall through points clicked one after another.
    WallLine,
    /// A closed door, only into a wall.
    Door,
    /// A door the table shows as wall until it is opened.
    SecretDoor,
    Gate,
    Window,
    /// Walls and doors under the brush become floor.
    WallRemove,
    PropPlace,
    PropScatter,
    /// Props under the brush go.
    PropRemove,
    EffectPlace,
    /// Effects under the brush go.
    EffectRemove,
    /// A fire, a fireplace or a lamp, lighting round it as in 5e.
    LightSource,
    /// Cells under the brush take this light instead of the map's.
    LightZone(LightLevel),
    /// Light sources and lit areas under the brush go.
    LightRemove,
    /// Reveals under the brush; with Shift it hides.
    FogBrush,
    /// Reveals the whole room under the click; with Shift it hides it.
    FogRoom,
    /// Lays the spell chosen in the palette, aimed with the mouse.
    SpellCast,
    /// Takes the spell under the click off the map.
    SpellRemove,
}

/// Ribbon metadata and left-button behavior for an editor mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeSpec {
    pub tool: ToolKind,
    pub uses_brush: bool,
    pub name: &'static str,
    pub hint: &'static str,
    pub icon: Icon,
    pub action: ModeAction,
    pub(crate) preview: ModePreview,
}

/// The left-button action and any mode-specific parameters it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeAction {
    Select,
    PanCamera,
    Pointer,
    Route,
    Terrain(Tool),
    EraseTerrain,
    Wall(Tool),
    Door { secret: bool },
    Gate,
    Window,
    RemoveWalls,
    PlaceProp,
    ScatterProps,
    PlaceEffect,
    PlaceLight,
    RemoveProps,
    RemoveEffects,
    RemoveLights,
    LightZone(LightLevel),
    FogBrush,
    FogRoom,
    CastSpell,
    RemoveSpell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModePreview {
    Default,
    Hand,
    Pointer,
    Route,
    Scatter,
    TerrainRoom,
    FogRoom,
    HideCell,
    HideBrush,
    LightBrush,
    Door,
}

impl Mode {
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "Keep the exhaustive mode table together."
    )]
    pub const fn spec(self) -> ModeSpec {
        match self {
            Self::Select => ModeSpec {
                action: ModeAction::Select,
                tool: ToolKind::Select,
                uses_brush: false,
                name: "Выбор",
                hint: "Щёлкните предмет, эффект или свет, затем клетку, куда его перенести.",
                icon: Icon::Select,
                preview: ModePreview::Default,
            },
            Self::Hand => ModeSpec {
                action: ModeAction::PanCamera,
                tool: ToolKind::Select,
                uses_brush: false,
                name: "Рука",
                hint: "Зажмите левую кнопку и перетащите карту мастера.",
                icon: Icon::Hand,
                preview: ModePreview::Hand,
            },
            Self::Pointer => ModeSpec {
                action: ModeAction::Pointer,
                tool: ToolKind::Select,
                uses_brush: false,
                name: "Указатель",
                hint: "Щёлкните открытую клетку, чтобы показать её на столе.",
                icon: Icon::Stamp,
                preview: ModePreview::Pointer,
            },
            Self::Route => ModeSpec {
                action: ModeAction::Route,
                tool: ToolKind::Select,
                uses_brush: false,
                name: "Маршрут",
                hint: "Щёлкайте клетки по порядку. Esc очищает маршрут.",
                icon: Icon::Line,
                preview: ModePreview::Route,
            },
            Self::TerrainBrush => ModeSpec {
                action: ModeAction::Terrain(Tool::Brush),
                tool: ToolKind::Terrain,
                uses_brush: true,
                name: "Кисть",
                hint: "Рисует выбранный пол или землю под кистью.",
                icon: Icon::Brush,
                preview: ModePreview::Default,
            },
            Self::TerrainRect => ModeSpec {
                action: ModeAction::Terrain(Tool::Rect),
                tool: ToolKind::Terrain,
                uses_brush: false,
                name: "Прямоугольник",
                hint: "Заливает прямоугольник от нажатия до отпускания.",
                icon: Icon::Rect,
                preview: ModePreview::Default,
            },
            Self::TerrainFill => ModeSpec {
                action: ModeAction::Terrain(Tool::Fill),
                tool: ToolKind::Terrain,
                uses_brush: false,
                name: "Залить комнату",
                hint: "Заливает всю комнату под щелчком, до стен и дверей.",
                icon: Icon::Fill,
                preview: ModePreview::TerrainRoom,
            },
            Self::TerrainErase => ModeSpec {
                action: ModeAction::EraseTerrain,
                tool: ToolKind::Terrain,
                uses_brush: true,
                name: "Стереть",
                hint: "Возвращает клетки под кистью к земле снаружи.",
                icon: Icon::Erase,
                preview: ModePreview::Default,
            },
            Self::WallRect => ModeSpec {
                action: ModeAction::Wall(Tool::Rect),
                tool: ToolKind::Walls,
                uses_brush: false,
                name: "Прямоугольник",
                hint: "Стены по краю прямоугольника, внутри пусто.",
                icon: Icon::Rect,
                preview: ModePreview::Default,
            },
            Self::WallRoom => ModeSpec {
                action: ModeAction::Wall(Tool::Room),
                tool: ToolKind::Walls,
                uses_brush: false,
                name: "Комната",
                hint: "Комната: стены по краю, пол внутри.",
                icon: Icon::Room,
                preview: ModePreview::Default,
            },
            Self::WallLine => ModeSpec {
                action: ModeAction::Wall(Tool::Line),
                tool: ToolKind::Walls,
                uses_brush: false,
                name: "Линия по точкам",
                hint: "Стена по точкам: щёлкайте точки, правая кнопка или Esc — конец.",
                icon: Icon::Line,
                preview: ModePreview::Default,
            },
            Self::Door => ModeSpec {
                action: ModeAction::Door { secret: false },
                tool: ToolKind::Doors,
                uses_brush: false,
                name: "Дверь",
                hint: "Дверь ставится только в стену.",
                icon: Icon::Door,
                preview: ModePreview::Door,
            },
            Self::SecretDoor => ModeSpec {
                action: ModeAction::Door { secret: true },
                tool: ToolKind::Doors,
                uses_brush: false,
                name: "Тайная дверь",
                hint: "Тайная дверь: мастер видит дверь, стол — стену, пока её не откроют.",
                icon: Icon::SecretDoor,
                preview: ModePreview::Door,
            },
            Self::Gate => ModeSpec {
                action: ModeAction::Gate,
                tool: ToolKind::Doors,
                uses_brush: false,
                name: "Ворота",
                hint: "Поставить закрытые ворота в стену. ПКМ открывает меню ворот.",
                icon: Icon::Gate,
                preview: ModePreview::Door,
            },
            Self::Window => ModeSpec {
                action: ModeAction::Window,
                tool: ToolKind::Doors,
                uses_brush: false,
                name: "Окно",
                hint: "Заменить клетку стены окном, которое пропускает свет.",
                icon: Icon::Window,
                preview: ModePreview::Door,
            },
            Self::WallRemove => ModeSpec {
                action: ModeAction::RemoveWalls,
                tool: ToolKind::Walls,
                uses_brush: true,
                name: "Убрать стену",
                hint: "Стены и двери под кистью становятся полом.",
                icon: Icon::WallRemove,
                preview: ModePreview::HideBrush,
            },
            Self::PropPlace => ModeSpec {
                action: ModeAction::PlaceProp,
                tool: ToolKind::Props,
                uses_brush: false,
                name: "Поставить предмет",
                hint: "Ставит предмет, выбранный в палитре.",
                icon: Icon::Stamp,
                preview: ModePreview::Default,
            },
            Self::PropScatter => ModeSpec {
                action: ModeAction::ScatterProps,
                tool: ToolKind::Props,
                uses_brush: true,
                name: "Подлесок",
                hint: "Кисть для деревьев, кустов и пней. Полупрозрачные предметы показывают следующую расстановку.",
                icon: Icon::Stamp,
                preview: ModePreview::Scatter,
            },
            Self::PropRemove => ModeSpec {
                action: ModeAction::RemoveProps,
                tool: ToolKind::Props,
                uses_brush: true,
                name: "Убрать кистью",
                hint: "Убирает предметы под кистью.",
                icon: Icon::Erase,
                preview: ModePreview::Default,
            },
            Self::EffectPlace => ModeSpec {
                action: ModeAction::PlaceEffect,
                tool: ToolKind::Effects,
                uses_brush: false,
                name: "Поставить эффект",
                hint: "Ставит эффект, выбранный в палитре.",
                icon: Icon::Stamp,
                preview: ModePreview::Default,
            },
            Self::EffectRemove => ModeSpec {
                action: ModeAction::RemoveEffects,
                tool: ToolKind::Effects,
                uses_brush: true,
                name: "Убрать кистью",
                hint: "Убирает эффекты под кистью.",
                icon: Icon::Erase,
                preview: ModePreview::Default,
            },
            Self::LightSource => ModeSpec {
                action: ModeAction::PlaceLight,
                tool: ToolKind::Light,
                uses_brush: false,
                name: "Источник света",
                hint: "Ставит костёр, камин или лампу, выбранные в палитре.",
                icon: Icon::Flame,
                preview: ModePreview::Default,
            },
            Self::LightZone(LightLevel::Bright) => ModeSpec {
                action: ModeAction::LightZone(LightLevel::Bright),
                tool: ToolKind::Light,
                uses_brush: true,
                name: "Ярко освещено",
                hint: "Клетки под кистью ярко освещены.",
                icon: Icon::Sun,
                preview: ModePreview::LightBrush,
            },
            Self::LightZone(LightLevel::Dim) => ModeSpec {
                action: ModeAction::LightZone(LightLevel::Dim),
                tool: ToolKind::Light,
                uses_brush: true,
                name: "Слабо освещено",
                hint: "Клетки под кистью слабо освещены.",
                icon: Icon::Moon,
                preview: ModePreview::LightBrush,
            },
            Self::LightZone(LightLevel::Dark) => ModeSpec {
                action: ModeAction::LightZone(LightLevel::Dark),
                tool: ToolKind::Light,
                uses_brush: true,
                name: "Темнота",
                hint: "Клетки под кистью в темноте.",
                icon: Icon::Dark,
                preview: ModePreview::LightBrush,
            },
            Self::LightRemove => ModeSpec {
                action: ModeAction::RemoveLights,
                tool: ToolKind::Light,
                uses_brush: true,
                name: "Убрать свет",
                hint: "Убирает источники и зоны света под кистью.",
                icon: Icon::Erase,
                preview: ModePreview::Default,
            },
            Self::FogBrush => ModeSpec {
                action: ModeAction::FogBrush,
                tool: ToolKind::Fog,
                uses_brush: true,
                name: "Показать кистью",
                hint: "Открывает туман под кистью, с Shift скрывает.",
                icon: Icon::Brush,
                preview: ModePreview::Default,
            },
            Self::FogRoom => ModeSpec {
                action: ModeAction::FogRoom,
                tool: ToolKind::Fog,
                uses_brush: false,
                name: "Показать комнату",
                hint: "Отпустите над той же клеткой, чтобы открыть комнату. С Shift скрывает.",
                icon: Icon::Room,
                preview: ModePreview::FogRoom,
            },
            Self::SpellCast => ModeSpec {
                action: ModeAction::CastSpell,
                tool: ToolKind::Spells,
                uses_brush: false,
                name: "Наложить",
                hint: "Накладывает заклинание, выбранное в палитре.",
                icon: Icon::Spells,
                preview: ModePreview::Default,
            },
            Self::SpellRemove => ModeSpec {
                action: ModeAction::RemoveSpell,
                tool: ToolKind::Spells,
                uses_brush: false,
                name: "Убрать заклинание",
                hint: "Убирает заклинание под щелчком.",
                icon: Icon::Erase,
                preview: ModePreview::HideCell,
            },
        }
    }

    /// The tool this mode belongs to.
    #[must_use]
    pub const fn tool(self) -> ToolKind {
        self.spec().tool
    }

    /// The mode paints with the round brush, so the size slider shows.
    #[must_use]
    pub const fn uses_brush(self) -> bool {
        self.spec().uses_brush
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        self.spec().name
    }

    /// What the mode does, shown while the mouse rests on its button.
    #[must_use]
    pub const fn hint(self) -> &'static str {
        self.spec().hint
    }
}

/// The smallest and the largest brush, in cells across.
pub const MIN_BRUSH: u32 = 1;
pub const MAX_BRUSH: u32 = 15;

/// Brush radius in cells for a size in cells across: 1 → 0, 3 → 1, 15 → 7.
#[must_use]
pub const fn brush_radius(size: u32) -> u32 {
    size.saturating_sub(1) / 2
}

/// The chosen tool, the last mode of every tool and every tool's brush size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolState {
    tool: ToolKind,
    modes: [Mode; ToolKind::ALL.len()],
    brushes: [u32; ToolKind::ALL.len()],
    pub vegetation_density: VegetationDensity,
    /// The tool «Правка» goes back to after «Игра».
    last_edit: ToolKind,
}

impl Default for ToolState {
    fn default() -> Self {
        Self {
            tool: ToolKind::Fog,
            modes: ToolKind::ALL.map(|t| t.modes()[0]),
            brushes: [3; ToolKind::ALL.len()],
            vegetation_density: VegetationDensity::default(),
            last_edit: ToolKind::Terrain,
        }
    }
}

impl ToolState {
    #[must_use]
    pub const fn tool(&self) -> ToolKind {
        self.tool
    }

    /// The chosen tool's mode.
    #[must_use]
    pub const fn mode(&self) -> Mode {
        self.modes[self.tool.index()]
    }

    /// The last mode the tool had; its first mode if it was never used.
    #[must_use]
    pub const fn mode_of(&self, tool: ToolKind) -> Mode {
        self.modes[tool.index()]
    }

    pub const fn set_tool(&mut self, tool: ToolKind) {
        self.tool = tool;
        if !matches!(tool, ToolKind::Fog) {
            self.last_edit = tool;
        }
    }

    /// Chooses a mode and its tool.
    pub const fn set_mode(&mut self, mode: Mode) {
        self.set_tool(mode.tool());
        self.modes[mode.tool().index()] = mode;
    }

    /// The chosen tool's brush, in cells across.
    #[must_use]
    pub const fn brush(&self) -> u32 {
        self.brushes[self.tool.index()]
    }

    /// The chosen tool's brush radius in cells.
    #[must_use]
    pub const fn radius(&self) -> u32 {
        brush_radius(self.brush())
    }

    /// Sets the chosen tool's brush, kept odd (a round brush has a middle cell) and between
    /// [`MIN_BRUSH`] and [`MAX_BRUSH`].
    pub fn set_brush(&mut self, size: u32) {
        let size = size.clamp(MIN_BRUSH, MAX_BRUSH);
        self.brushes[self.tool.index()] = if size.is_multiple_of(2) {
            size + 1
        } else {
            size
        };
    }

    pub fn brush_bigger(&mut self) {
        self.set_brush(self.brush() + 2);
    }

    pub fn brush_smaller(&mut self) {
        self.set_brush(self.brush().saturating_sub(2));
    }

    /// «Игра»: the fog of war is in hand.
    #[must_use]
    pub const fn in_game(&self) -> bool {
        matches!(self.tool, ToolKind::Fog)
    }

    /// «Игра» takes the fog of war; «Правка» goes back to the last drawing tool.
    pub const fn set_game(&mut self, game: bool) {
        if game {
            self.tool = ToolKind::Fog;
        } else {
            self.tool = self.last_edit;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_modes_and_every_mode_belongs_to_its_tool() {
        for tool in ToolKind::ALL {
            assert!(!tool.modes().is_empty(), "{tool:?}");
            for mode in tool.modes() {
                assert_eq!(mode.tool(), tool, "{mode:?}");
            }
        }
    }

    #[test]
    fn the_tools_are_the_users_list() {
        let names: Vec<&str> = ToolKind::ALL.iter().map(|t| t.name()).collect();
        assert_eq!(
            names,
            [
                "Выбор",
                "Местность",
                "Стены",
                "Предметы",
                "Эффекты",
                "Свет",
                "Туман войны",
                "Заклинания",
                "Двери",
            ]
        );
    }

    #[test]
    fn walls_draw_rectangles_rooms_lines_and_remove() {
        let names: Vec<&str> = ToolKind::Walls.modes().iter().map(|m| m.name()).collect();
        assert_eq!(
            names,
            [
                "Прямоугольник",
                "Комната",
                "Линия по точкам",
                "Убрать стену"
            ]
        );
    }

    #[test]
    fn fog_shows_by_brush_and_by_room() {
        assert_eq!(ToolKind::Fog.modes(), [Mode::FogBrush, Mode::FogRoom]);
    }

    #[test]
    fn light_places_sources_and_three_kinds_of_area() {
        let modes = ToolKind::Light.modes();
        for level in [LightLevel::Bright, LightLevel::Dim, LightLevel::Dark] {
            assert!(modes.contains(&Mode::LightZone(level)), "{level:?}");
        }
        assert_eq!(modes[0], Mode::LightSource);
    }

    #[test]
    fn choosing_a_tool_takes_its_first_mode_at_once() {
        let mut s = ToolState::default();
        s.set_tool(ToolKind::Walls);
        assert_eq!(s.mode(), Mode::WallRect);
        s.set_tool(ToolKind::Terrain);
        assert_eq!(s.mode(), Mode::TerrainBrush);
    }

    #[test]
    fn a_tool_remembers_its_mode() {
        let mut s = ToolState::default();
        s.set_mode(Mode::WallLine);
        s.set_tool(ToolKind::Terrain);
        s.set_tool(ToolKind::Walls);
        assert_eq!(s.mode(), Mode::WallLine);
    }

    #[test]
    fn choosing_a_mode_chooses_its_tool() {
        let mut s = ToolState::default();
        s.set_mode(Mode::LightZone(LightLevel::Dim));
        assert_eq!(s.tool(), ToolKind::Light);
    }

    #[test]
    fn only_brush_modes_show_the_slider() {
        assert!(Mode::TerrainBrush.uses_brush());
        assert!(Mode::FogBrush.uses_brush());
        assert!(Mode::WallRemove.uses_brush());
        assert!(!Mode::WallRect.uses_brush());
        assert!(!Mode::Door.uses_brush());
        assert!(!Mode::FogRoom.uses_brush());
        assert!(!Mode::PropPlace.uses_brush());
    }

    #[test]
    fn brush_is_odd_kept_in_range_and_per_tool() {
        let mut s = ToolState::default();
        s.set_tool(ToolKind::Fog);
        s.set_brush(40);
        assert_eq!(s.brush(), MAX_BRUSH);
        s.set_brush(0);
        assert_eq!(s.brush(), MIN_BRUSH);
        s.set_brush(4);
        assert_eq!(s.brush(), 5);
        assert_eq!(s.radius(), 2);
        s.set_tool(ToolKind::Terrain);
        assert_eq!(s.brush(), 3, "terrain keeps its own size");
        s.brush_bigger();
        assert_eq!(s.brush(), 5);
        s.brush_smaller();
        s.brush_smaller();
        s.brush_smaller();
        assert_eq!(s.brush(), 1);
    }

    #[test]
    fn game_takes_fog_and_edit_goes_back_to_the_last_tool() {
        let mut s = ToolState::default();
        assert!(s.in_game(), "a session starts with the fog of war in hand");
        s.set_mode(Mode::WallRoom);
        assert!(!s.in_game());
        s.set_game(true);
        assert_eq!(s.tool(), ToolKind::Fog);
        s.set_game(false);
        assert_eq!(s.mode(), Mode::WallRoom);
    }

    #[test]
    fn radius_of_brush_sizes() {
        assert_eq!(brush_radius(1), 0);
        assert_eq!(brush_radius(3), 1);
        assert_eq!(brush_radius(15), 7);
    }
}
