//! The editor's tools and their modes. The GM picks a tool (walls, terrain, light, fog of
//! war…), and only that tool's modes show next to it; the first is chosen at once, so the
//! left button works straight away. A mode that paints with a brush shows the brush slider.
//! Each tool keeps its own last mode and brush size.

use crate::light::LightLevel;

/// A tool on the ribbon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ToolKind {
    /// Picks up a prop, an effect or a light and moves, turns or removes it.
    Select,
    /// Floors inside and ground outside.
    #[default]
    Terrain,
    /// Walls and doors.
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
}

impl ToolKind {
    pub const ALL: [Self; 8] = [
        Self::Select,
        Self::Terrain,
        Self::Walls,
        Self::Props,
        Self::Effects,
        Self::Light,
        Self::Fog,
        Self::Spells,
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
        }
    }

    const fn index(self) -> usize {
        self as usize
    }

    /// The tool's modes in ribbon order; the first is the one a fresh tool starts with.
    #[must_use]
    pub const fn modes(self) -> &'static [Mode] {
        match self {
            Self::Select => &[Mode::Select],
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
                Mode::Door,
                Mode::SecretDoor,
                Mode::WallRemove,
            ],
            Self::Props => &[Mode::PropPlace, Mode::PropRemove],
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
        }
    }
}

/// What the left button does with the chosen tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    Select,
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
    /// Walls and doors under the brush become floor.
    WallRemove,
    PropPlace,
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

impl Mode {
    /// The tool this mode belongs to.
    #[must_use]
    pub const fn tool(self) -> ToolKind {
        match self {
            Self::Select => ToolKind::Select,
            Self::TerrainBrush | Self::TerrainRect | Self::TerrainFill | Self::TerrainErase => {
                ToolKind::Terrain
            }
            Self::WallRect
            | Self::WallRoom
            | Self::WallLine
            | Self::Door
            | Self::SecretDoor
            | Self::WallRemove => ToolKind::Walls,
            Self::PropPlace | Self::PropRemove => ToolKind::Props,
            Self::EffectPlace | Self::EffectRemove => ToolKind::Effects,
            Self::LightSource | Self::LightZone(_) | Self::LightRemove => ToolKind::Light,
            Self::FogBrush | Self::FogRoom => ToolKind::Fog,
            Self::SpellCast | Self::SpellRemove => ToolKind::Spells,
        }
    }

    /// The mode paints with the round brush, so the size slider shows.
    #[must_use]
    pub const fn uses_brush(self) -> bool {
        matches!(
            self,
            Self::TerrainBrush
                | Self::TerrainErase
                | Self::WallRemove
                | Self::PropRemove
                | Self::EffectRemove
                | Self::LightZone(_)
                | Self::LightRemove
                | Self::FogBrush
        )
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Select => "Выбор",
            Self::TerrainBrush => "Кисть",
            Self::TerrainRect | Self::WallRect => "Прямоугольник",
            Self::TerrainFill => "Залить комнату",
            Self::TerrainErase => "Стереть",
            Self::WallRoom => "Комната",
            Self::WallLine => "Линия по точкам",
            Self::Door => "Дверь",
            Self::SecretDoor => "Тайная дверь",
            Self::WallRemove => "Убрать стену",
            Self::PropPlace => "Поставить предмет",
            Self::EffectPlace => "Поставить эффект",
            Self::PropRemove | Self::EffectRemove => "Убрать кистью",
            Self::LightSource => "Источник света",
            Self::LightZone(LightLevel::Bright) => "Ярко освещено",
            Self::LightZone(LightLevel::Dim) => "Слабо освещено",
            Self::LightZone(LightLevel::Dark) => "Темнота",
            Self::LightRemove => "Убрать свет",
            Self::FogBrush => "Показать кистью",
            Self::FogRoom => "Показать комнату",
            Self::SpellCast => "Наложить",
            Self::SpellRemove => "Убрать заклинание",
        }
    }

    /// What the mode does, shown while the mouse rests on its button.
    #[must_use]
    pub const fn hint(self) -> &'static str {
        match self {
            Self::Select => "Щёлкните предмет, эффект или свет, затем клетку, куда его перенести.",
            Self::TerrainBrush => "Рисует выбранный пол или землю под кистью.",
            Self::TerrainRect => "Заливает прямоугольник от нажатия до отпускания.",
            Self::TerrainFill => "Заливает всю комнату под щелчком, до стен и дверей.",
            Self::TerrainErase => "Возвращает клетки под кистью к земле снаружи.",
            Self::WallRect => "Стены по краю прямоугольника, внутри пусто.",
            Self::WallRoom => "Комната: стены по краю, пол внутри.",
            Self::WallLine => "Стена по точкам: щёлкайте точки, правая кнопка или Esc — конец.",
            Self::Door => "Дверь ставится только в стену.",
            Self::SecretDoor => {
                "Тайная дверь: мастер видит дверь, стол — стену, пока её не откроют."
            }
            Self::WallRemove => "Стены и двери под кистью становятся полом.",
            Self::PropPlace => "Ставит предмет, выбранный в палитре.",
            Self::PropRemove => "Убирает предметы под кистью.",
            Self::EffectPlace => "Ставит эффект, выбранный в палитре.",
            Self::EffectRemove => "Убирает эффекты под кистью.",
            Self::LightSource => "Ставит костёр, камин или лампу, выбранные в палитре.",
            Self::LightZone(LightLevel::Bright) => "Клетки под кистью ярко освещены.",
            Self::LightZone(LightLevel::Dim) => "Клетки под кистью слабо освещены.",
            Self::LightZone(LightLevel::Dark) => "Клетки под кистью в темноте.",
            Self::LightRemove => "Убирает источники и зоны света под кистью.",
            Self::FogBrush => "Открывает туман под кистью, с Shift скрывает.",
            Self::FogRoom => "Открывает всю комнату под щелчком, с Shift скрывает.",
            Self::SpellCast => "Накладывает заклинание, выбранное в палитре.",
            Self::SpellRemove => "Убирает заклинание под щелчком.",
        }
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
    modes: [Mode; 8],
    brushes: [u32; 8],
    /// The tool «Правка» goes back to after «Игра».
    last_edit: ToolKind,
}

impl Default for ToolState {
    fn default() -> Self {
        Self {
            tool: ToolKind::Fog,
            modes: ToolKind::ALL.map(|t| t.modes()[0]),
            brushes: [3; 8],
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
                "Заклинания"
            ]
        );
    }

    #[test]
    fn walls_draw_rectangles_rooms_lines_doors_and_remove() {
        let names: Vec<&str> = ToolKind::Walls.modes().iter().map(|m| m.name()).collect();
        assert_eq!(
            names,
            [
                "Прямоугольник",
                "Комната",
                "Линия по точкам",
                "Дверь",
                "Тайная дверь",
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
