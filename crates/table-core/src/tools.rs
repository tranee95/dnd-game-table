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
    pub fn name(self) -> &'static str {
        match self {
            Self::Select => crate::tr!("Выбор", "Select"),
            Self::Terrain => crate::tr!("Местность", "Terrain"),
            Self::Walls => crate::tr!("Стены", "Walls"),
            Self::Props => crate::tr!("Предметы", "Props"),
            Self::Effects => crate::tr!("Эффекты", "Effects"),
            Self::Light => crate::tr!("Свет", "Light"),
            Self::Fog => crate::tr!("Туман войны", "Fog of war"),
            Self::Spells => crate::tr!("Заклинания", "Spells"),
            Self::Doors => crate::tr!("Двери", "Doors"),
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
                Mode::CutFloor,
            ],
            Self::Walls => &[
                Mode::WallFreehand,
                Mode::WallLine,
                Mode::WallRoom,
                Mode::WallCorridor,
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
    CutFloor,
    /// One wall cell wide, following the pointer until release.
    WallFreehand,
    /// Rectangular or circular perimeter with an optional floor.
    WallRoom,
    /// A wall through points clicked one after another.
    WallLine,
    /// Connected segments with a walkable centre and two side walls.
    WallCorridor,
    /// A closed door, only into a wall.
    Door,
    /// A door the table shows as wall until it is opened.
    SecretDoor,
    Gate,
    Window,
    /// Walls and doors under the brush become floor.
    WallRemove,
    WoodRail,
    IronRail,
    StoneRail,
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
    /// Lays the spell chosen in the ribbon, aimed with the mouse.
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
    english_name: &'static str,
    pub hint: &'static str,
    english_hint: &'static str,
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
    CutSurface,
    LightBrush,
    Door,
}

impl Mode {
    #[must_use]
    pub const fn rail(self, side: crate::scene::GateSide) -> Option<crate::scene::BalconyMark> {
        use crate::scene::BalconyMark;
        match self {
            Self::WoodRail => Some(BalconyMark::Railing(side)),
            Self::IronRail => Some(BalconyMark::IronRailing(side)),
            Self::StoneRail => Some(BalconyMark::StoneRailing(side)),
            _ => None,
        }
    }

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
                english_name: "Select",
                hint: "Щёлкните предмет, эффект или свет, затем клетку, куда его перенести.",
                english_hint: "Click a prop, effect or light, then click its destination.",
                icon: Icon::Select,
                preview: ModePreview::Default,
            },
            Self::Hand => ModeSpec {
                action: ModeAction::PanCamera,
                tool: ToolKind::Select,
                uses_brush: false,
                name: "Рука",
                english_name: "Hand",
                hint: "Зажмите левую кнопку и перетащите карту мастера.",
                english_hint: "Hold the left button and drag to pan the GM map.",
                icon: Icon::Hand,
                preview: ModePreview::Hand,
            },
            Self::Pointer => ModeSpec {
                action: ModeAction::Pointer,
                tool: ToolKind::Select,
                uses_brush: false,
                name: "Указатель",
                english_name: "Pointer",
                hint: "Щёлкните открытую клетку, чтобы показать её на столе.",
                english_hint: "Click a revealed cell to point it out to players.",
                icon: Icon::Stamp,
                preview: ModePreview::Pointer,
            },
            Self::Route => ModeSpec {
                action: ModeAction::Route,
                tool: ToolKind::Select,
                uses_brush: false,
                name: "Маршрут",
                english_name: "Route",
                hint: "Щёлкайте клетки по порядку. Esc очищает маршрут.",
                english_hint: "Click cells in order. Press Esc to clear the route.",
                icon: Icon::Line,
                preview: ModePreview::Route,
            },
            Self::TerrainBrush => ModeSpec {
                action: ModeAction::Terrain(Tool::Brush),
                tool: ToolKind::Terrain,
                uses_brush: true,
                name: "Кисть",
                english_name: "Brush",
                hint: "Рисует выбранный пол или землю под кистью.",
                english_hint: "Paint the selected floor or ground with the brush.",
                icon: Icon::Brush,
                preview: ModePreview::Default,
            },
            Self::TerrainRect => ModeSpec {
                action: ModeAction::Terrain(Tool::Rect),
                tool: ToolKind::Terrain,
                uses_brush: false,
                name: "Фигура",
                english_name: "Shape",
                hint: "Выберите форму области под лентой.",
                english_hint: "Choose the area shape below the ribbon.",
                icon: Icon::Rect,
                preview: ModePreview::Default,
            },
            Self::TerrainFill => ModeSpec {
                action: ModeAction::Terrain(Tool::Fill),
                tool: ToolKind::Terrain,
                uses_brush: false,
                name: "Залить комнату",
                english_name: "Fill room",
                hint: "Заливает всю комнату под щелчком, до стен и дверей.",
                english_hint: "Click to fill a room up to its walls and doors.",
                icon: Icon::Fill,
                preview: ModePreview::TerrainRoom,
            },
            Self::CutFloor => ModeSpec {
                name: "Убрать пол",
                english_name: "Cut floor",
                hint: "Вырезает проём в полу или видимой крыше.",
                english_hint: "Cut an opening in the floor or visible roof.",
                preview: ModePreview::CutSurface,
                ..Self::TerrainErase.spec()
            },
            Self::TerrainErase => ModeSpec {
                action: ModeAction::EraseTerrain,
                tool: ToolKind::Terrain,
                uses_brush: true,
                name: "Стереть",
                english_name: "Erase",
                hint: "Возвращает клетки под кистью к земле снаружи.",
                english_hint: "Restore cells under the brush to outdoor ground.",
                icon: Icon::Erase,
                preview: ModePreview::Default,
            },
            Self::WoodRail | Self::IronRail | Self::StoneRail => ModeSpec {
                name: match self {
                    Self::WoodRail => "Деревянные перила",
                    Self::IronRail => "Кованые перила",
                    _ => "Каменная балюстрада",
                },
                english_name: match self {
                    Self::WoodRail => "Wood railing",
                    Self::IronRail => "Iron railing",
                    _ => "Stone balustrade",
                },
                hint: "Выберите край настила у проёма.",
                english_hint: "Choose the deck edge beside the opening.",
                ..Self::WallLine.spec()
            },
            Self::WallFreehand => ModeSpec {
                action: ModeAction::Wall(Tool::Brush),
                tool: ToolKind::Walls,
                uses_brush: false,
                name: "Произвольная стена",
                english_name: "Freehand wall",
                hint: "Зажмите ЛКМ и ведите мышью. Отпустите, чтобы поставить стену.",
                english_hint: "Hold the left mouse button to draw. Release to place the wall.",
                icon: Icon::Brush,
                preview: ModePreview::Default,
            },
            Self::WallRoom => ModeSpec {
                action: ModeAction::Wall(Tool::Room),
                tool: ToolKind::Walls,
                uses_brush: false,
                name: "Комната",
                english_name: "Room",
                hint: "Растяните комнату мышью. Пол можно отключить.",
                english_hint: "Drag to draw a room with an optional floor.",
                icon: Icon::Room,
                preview: ModePreview::Default,
            },
            Self::WallCorridor => ModeSpec {
                name: "Коридор",
                english_name: "Corridor",
                hint: "Щёлкните начало и следующую точку. Esc завершает коридор.",
                english_hint: "Click the start and the next point. Esc ends the corridor.",
                ..Self::WallLine.spec()
            },
            Self::WallLine => ModeSpec {
                action: ModeAction::Wall(Tool::Line),
                tool: ToolKind::Walls,
                uses_brush: false,
                name: "Линия по точкам",
                english_name: "Connected points",
                hint: "Стена по точкам: щёлкайте точки, правая кнопка или Esc — конец.",
                english_hint: "Click points to draw walls. Right click or press Esc to finish.",
                icon: Icon::Line,
                preview: ModePreview::Default,
            },
            Self::Door => ModeSpec {
                action: ModeAction::Door { secret: false },
                tool: ToolKind::Doors,
                uses_brush: false,
                name: "Дверь",
                english_name: "Door",
                hint: "Дверь ставится только в стену.",
                english_hint: "Place a door in a wall.",
                icon: Icon::Door,
                preview: ModePreview::Door,
            },
            Self::SecretDoor => ModeSpec {
                action: ModeAction::Door { secret: true },
                tool: ToolKind::Doors,
                uses_brush: false,
                name: "Тайная дверь",
                english_name: "Secret door",
                hint: "Тайная дверь: мастер видит дверь, стол — стену, пока её не откроют.",
                english_hint: "Players see a wall until the secret door is opened.",
                icon: Icon::SecretDoor,
                preview: ModePreview::Door,
            },
            Self::Gate => ModeSpec {
                action: ModeAction::Gate,
                tool: ToolKind::Doors,
                uses_brush: false,
                name: "Ворота",
                english_name: "Gate",
                hint: "Поставить закрытые ворота в стену. ПКМ открывает меню ворот.",
                english_hint: "Place a closed gate in a wall. Right click to open the gate menu.",
                icon: Icon::Gate,
                preview: ModePreview::Door,
            },
            Self::Window => ModeSpec {
                action: ModeAction::Window,
                tool: ToolKind::Doors,
                uses_brush: false,
                name: "Окно",
                english_name: "Window",
                hint: "Заменить клетку стены окном, которое пропускает свет.",
                english_hint: "Replace a wall cell with a window that lets light through.",
                icon: Icon::Window,
                preview: ModePreview::Door,
            },
            Self::WallRemove => ModeSpec {
                action: ModeAction::RemoveWalls,
                tool: ToolKind::Walls,
                uses_brush: true,
                name: "Убрать стену",
                english_name: "Remove walls",
                hint: "Стены и двери под кистью становятся полом.",
                english_hint: "Replace walls and doors under the brush with floor.",
                icon: Icon::WallRemove,
                preview: ModePreview::HideBrush,
            },
            Self::PropPlace => ModeSpec {
                action: ModeAction::PlaceProp,
                tool: ToolKind::Props,
                uses_brush: false,
                name: "Поставить предмет",
                english_name: "Place prop",
                hint: "Ставит предмет, выбранный в палитре.",
                english_hint: "Place the prop selected in the palette.",
                icon: Icon::Stamp,
                preview: ModePreview::Default,
            },
            Self::PropScatter => ModeSpec {
                action: ModeAction::ScatterProps,
                tool: ToolKind::Props,
                uses_brush: true,
                name: "Подлесок",
                english_name: "Undergrowth",
                hint: "Кисть для деревьев, кустов и пней. Полупрозрачные предметы показывают следующую расстановку.",
                english_hint: "Brush in trees, bushes and stumps. The translucent props preview the next placement.",
                icon: Icon::Stamp,
                preview: ModePreview::Scatter,
            },
            Self::PropRemove => ModeSpec {
                action: ModeAction::RemoveProps,
                tool: ToolKind::Props,
                uses_brush: true,
                name: "Убрать кистью",
                english_name: "Remove with brush",
                hint: "Убирает предметы под кистью.",
                english_hint: "Remove props under the brush.",
                icon: Icon::Erase,
                preview: ModePreview::Default,
            },
            Self::EffectPlace => ModeSpec {
                action: ModeAction::PlaceEffect,
                tool: ToolKind::Effects,
                uses_brush: false,
                name: "Поставить эффект",
                english_name: "Place effect",
                hint: "Ставит эффект, выбранный в палитре.",
                english_hint: "Place the effect selected in the palette.",
                icon: Icon::Stamp,
                preview: ModePreview::Default,
            },
            Self::EffectRemove => ModeSpec {
                action: ModeAction::RemoveEffects,
                tool: ToolKind::Effects,
                uses_brush: true,
                name: "Убрать кистью",
                english_name: "Remove with brush",
                hint: "Убирает эффекты под кистью.",
                english_hint: "Remove effects under the brush.",
                icon: Icon::Erase,
                preview: ModePreview::Default,
            },
            Self::LightSource => ModeSpec {
                action: ModeAction::PlaceLight,
                tool: ToolKind::Light,
                uses_brush: false,
                name: "Источник света",
                english_name: "Light source",
                hint: "Ставит костёр, камин или лампу, выбранные в палитре.",
                english_hint: "Place the campfire, fireplace or lamp selected in the palette.",
                icon: Icon::Flame,
                preview: ModePreview::Default,
            },
            Self::LightZone(LightLevel::Bright) => ModeSpec {
                action: ModeAction::LightZone(LightLevel::Bright),
                tool: ToolKind::Light,
                uses_brush: true,
                name: "Ярко освещено",
                english_name: "Bright light",
                hint: "Клетки под кистью ярко освещены.",
                english_hint: "Apply bright light to cells under the brush.",
                icon: Icon::Sun,
                preview: ModePreview::LightBrush,
            },
            Self::LightZone(LightLevel::Dim) => ModeSpec {
                action: ModeAction::LightZone(LightLevel::Dim),
                tool: ToolKind::Light,
                uses_brush: true,
                name: "Слабо освещено",
                english_name: "Dim light",
                hint: "Клетки под кистью слабо освещены.",
                english_hint: "Apply dim light to cells under the brush.",
                icon: Icon::Moon,
                preview: ModePreview::LightBrush,
            },
            Self::LightZone(LightLevel::Dark) => ModeSpec {
                action: ModeAction::LightZone(LightLevel::Dark),
                tool: ToolKind::Light,
                uses_brush: true,
                name: "Темнота",
                english_name: "Darkness",
                hint: "Клетки под кистью в темноте.",
                english_hint: "Darken cells under the brush.",
                icon: Icon::Dark,
                preview: ModePreview::LightBrush,
            },
            Self::LightRemove => ModeSpec {
                action: ModeAction::RemoveLights,
                tool: ToolKind::Light,
                uses_brush: true,
                name: "Убрать свет",
                english_name: "Remove light",
                hint: "Убирает источники и зоны света под кистью.",
                english_hint: "Remove light sources and zones under the brush.",
                icon: Icon::Erase,
                preview: ModePreview::Default,
            },
            Self::FogBrush => ModeSpec {
                action: ModeAction::FogBrush,
                tool: ToolKind::Fog,
                uses_brush: true,
                name: "Показать кистью",
                english_name: "Reveal with brush",
                hint: "Shift временно меняет действие кисти на обратное.",
                english_hint: "Hold Shift to reverse the brush.",
                icon: Icon::Brush,
                preview: ModePreview::Default,
            },
            Self::FogRoom => ModeSpec {
                action: ModeAction::FogRoom,
                tool: ToolKind::Fog,
                uses_brush: false,
                name: "Показать комнату",
                english_name: "Reveal room",
                hint: "Отпустите над той же клеткой. Shift меняет действие на обратное.",
                english_hint: "Release over the same cell. Shift reverses the action.",
                icon: Icon::Room,
                preview: ModePreview::FogRoom,
            },
            Self::SpellCast => ModeSpec {
                action: ModeAction::CastSpell,
                tool: ToolKind::Spells,
                uses_brush: false,
                name: "Наложить",
                english_name: "Cast",
                hint: "Выберите заклинание из списка и укажите цель на карте.",
                english_hint: "Choose a spell from the list, then aim on the map.",
                icon: Icon::Spells,
                preview: ModePreview::Default,
            },
            Self::SpellRemove => ModeSpec {
                action: ModeAction::RemoveSpell,
                tool: ToolKind::Spells,
                uses_brush: false,
                name: "Убрать заклинание",
                english_name: "Remove spell",
                hint: "Убирает заклинание под щелчком.",
                english_hint: "Click to remove a spell.",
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
    pub fn name(self) -> &'static str {
        let spec = self.spec();
        crate::tr!(spec.name, spec.english_name)
    }

    /// What the mode does, shown while the mouse rests on its button.
    #[must_use]
    pub fn hint(self) -> &'static str {
        let spec = self.spec();
        crate::tr!(spec.hint, spec.english_hint)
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
    section: ToolKind,
    construction_group: ToolKind,
    suspended_list: Option<ToolKind>,
    pub(crate) last_wall: Mode,
    pub(crate) last_rail: Mode,
    modes: [Mode; ToolKind::ALL.len()],
    brushes: [u32; ToolKind::ALL.len()],
    pub vegetation_density: VegetationDensity,
    pub opening_axis: Option<crate::walls::WallAxis>,
    pub restore_opening: bool,
    pub fog_hide: bool,
    pub on_map: bool,
    pub(crate) source_turns: u8,
    pub(crate) effect_turns: u8,
}

impl Default for ToolState {
    fn default() -> Self {
        Self {
            tool: ToolKind::Terrain,
            section: ToolKind::Terrain,
            construction_group: ToolKind::Walls,
            suspended_list: None,
            last_wall: Mode::WallFreehand,
            last_rail: Mode::WoodRail,
            modes: ToolKind::ALL.map(|t| t.modes()[0]),
            brushes: [3; ToolKind::ALL.len()],
            vegetation_density: VegetationDensity::default(),
            opening_axis: None,
            restore_opening: false,
            fog_hide: false,
            on_map: false,
            source_turns: 0,
            effect_turns: 0,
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

    pub fn set_tool(&mut self, tool: ToolKind) {
        if tool == ToolKind::Select {
            if self.on_map {
                self.suspended_list = Some(self.tool);
            }
            self.on_map = false;
        } else {
            self.on_map = self.suspended_list.take() == Some(tool);
            self.section = tool;
            if matches!(tool, ToolKind::Walls | ToolKind::Doors) {
                self.construction_group = tool;
            }
        }
        self.tool = tool;
    }

    /// Only the combined ribbon tab and its search entry resume the last group.
    /// Keyboard shortcuts W and O address separate groups directly.
    #[must_use]
    pub fn ribbon_action(&self, command: crate::menu::Command) -> crate::menu::Command {
        use crate::menu::Command;
        if command == Command::SetToolKind(ToolKind::Walls) {
            Command::SetToolKind(self.construction_group)
        } else {
            self.quick_action(command)
        }
    }

    /// Repeating a quick tool returns to the most recent editing section.
    /// Explicit commands from the palette, context menu and Escape stay idempotent.
    #[must_use]
    pub fn quick_action(&self, command: crate::menu::Command) -> crate::menu::Command {
        use crate::menu::Command;
        let mode = match command {
            Command::SetToolKind(ToolKind::Select) => Mode::Select,
            Command::SetMode(m) if m.tool() == ToolKind::Select => m,
            _ => return command,
        };
        if self.mode() == mode {
            Command::SetToolKind(self.section)
        } else {
            Command::SetMode(mode)
        }
    }

    /// Chooses a mode and its tool.
    pub fn set_mode(&mut self, mode: Mode) {
        match mode {
            Mode::WoodRail | Mode::IronRail | Mode::StoneRail => self.last_rail = mode,
            _ if matches!(mode.tool(), ToolKind::Walls) => self.last_wall = mode,
            _ if matches!(mode.tool(), ToolKind::Doors) => self.restore_opening = false,
            _ => {}
        }
        self.set_tool(mode.tool());
        // Choosing a specific mode or item always leaves the active list.
        self.on_map = false;
        self.modes[mode.tool().index()] = mode;
    }

    #[must_use]
    pub const fn railing(&self) -> bool {
        matches!(
            self.mode(),
            Mode::WoodRail | Mode::IronRail | Mode::StoneRail
        )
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
    fn walls_draw_freehand_lines_rooms_corridors_and_remove() {
        let names: Vec<&str> = ToolKind::Walls.modes().iter().map(|m| m.name()).collect();
        assert_eq!(
            names,
            [
                "Произвольная стена",
                "Линия по точкам",
                "Комната",
                "Коридор",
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
        assert_eq!(s.mode(), Mode::WallFreehand);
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
        assert!(!Mode::WallFreehand.uses_brush());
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
    fn radius_of_brush_sizes() {
        assert_eq!(brush_radius(1), 0);
        assert_eq!(brush_radius(3), 1);
        assert_eq!(brush_radius(15), 7);
    }
}
