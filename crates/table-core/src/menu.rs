//! The GM's right-click menu: every action the keys do, plus actions on the clicked cell.
//! Keys and the menu both produce a [`Command`], so they always do the same thing.

use crate::edit::{Paint, Tool};
use crate::effects::EffectKind;
use crate::fog::FogAreaId;
use crate::grid::CellPos;
use crate::layers::{Layer, Layers};
use crate::light::LightLevel;
use crate::scene::{CellKind, Scene, ThemeId};
use crate::tools::{Mode, ToolKind, ToolState};

/// One thing the GM can do to the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    TurnClockwise,
    TurnCounterclockwise,
    /// Moves the view in screen directions, in whole cells.
    Pan {
        dx: i32,
        dy: i32,
    },
    CenterOn(CellPos),
    CellBigger,
    CellSmaller,
    RevealAt(CellPos),
    HideAt(CellPos),
    ToggleArea(FogAreaId),
    BrushBigger,
    BrushSmaller,
    ToggleDoor(CellPos),
    NextLight,
    PlacePropAt(CellPos),
    RemovePropAt(CellPos),
    NextProp,
    PrevProp,
    TurnProp,
    /// Switches the left button between fog and drawing the scene.
    ToggleEditor,
    ToggleAutoExpand,
    /// The left button opens and hides fog.
    FogMode,
    /// The left button draws the scene.
    DrawMode,
    /// The left button places the chosen prop, one per click.
    ArmProp,
    /// Chooses the pack's prop with this index, and the left button places it.
    ChooseProp(usize),
    /// The left button picks up a prop or effect and puts it down at the next click.
    ArmSelect,
    /// The left button wipes props and effects off the cells under the brush.
    ArmErase,
    /// The chosen tool's brush size in cells across, from 1 to 15.
    SetBrush(u32),
    SetVegetationDensity(crate::placement::VegetationDensity),
    /// Takes a tool in hand with the mode it had last.
    SetToolKind(ToolKind),
    /// Chooses a mode, and with it its tool.
    SetMode(Mode),
    /// Reveals the whole map to the players.
    RevealAll,
    /// Hides the whole map under the fog of war.
    HideAll,
    /// Hides or shows a part of the map in the GM window.
    ToggleLayer(Layer),
    /// The grid over the GM's map.
    ToggleGrid,
    /// The frame on the GM's map round what the table shows.
    ToggleTableFrame,
    SetAmbient(LightLevel),
    /// The GM window looks closer at the map, farther, or at the whole scene.
    ZoomIn,
    ZoomOut,
    ZoomFit,
    /// The left button places this effect, one per click.
    ArmEffect(EffectKind),
    SetTool(Tool),
    SetPaint(Paint),
    /// Chooses which of the theme's textures the drawn cells show.
    SetLook(u8),
    SetMaterial(ThemeId, u8),
    PlaceEffectAt(CellPos, EffectKind),
    /// Turns the prop already standing in the cell.
    TurnPropAt {
        cell: CellPos,
        clockwise: bool,
    },
    /// Turns the effect in the cell: a fireplace to another wall.
    TurnEffectAt {
        cell: CellPos,
        clockwise: bool,
    },
    RemoveEffectAt(CellPos),
    /// Writes the scene to its file now.
    SaveScene,
    Undo,
    PointAt(CellPos),
    RoutePoint(CellPos),
    StairMenu(CellPos),
    LinkStair(CellPos, bool),
    StartStair(CellPos),
    FinishStair(CellPos),
    InspectStair(CellPos),
    TraverseStair(CellPos),
    ToggleStair(CellPos),
    StairLength(CellPos, Option<bool>),
    RemoveStair(CellPos),
    ClearRoute,
    StairScale(CellPos, u64),
    StopOnStair(CellPos, u64),
    ResumeStair(CellPos, usize),
    ConfirmStairExit,
    CenterGmOn(CellPos),
    /// Saves the scene and goes back to the registry of scenes, or to the campaign in play.
    ToRegistry,
    FloorAction(crate::screens::FloorAction),
    CycleFloor,
    CycleFloorContours,
    SelectFloor(usize),
    ShowFloor,
    FloorPosition(CellPos),
    BalconyMenu(CellPos),
    BalconySide(CellPos, crate::scene::GateSide),
    EditRoof(usize, CellPos, crate::scene::RoofEdit),
    SetBalcony(CellPos, crate::scene::BalconyMark, bool),
    /// Asks for the text of a new GM note in the cell.
    AddNoteAt(CellPos),
    /// Asks for a new text of the note in the cell.
    EditNoteAt(CellPos),
    RemoveNoteAt(CellPos),
    /// The left button places this spell from [`crate::spells::SPELLS`].
    ArmSpell(usize),
    /// Takes off the spells that cover the cell.
    RemoveSpellAt(CellPos),
    ClearSpells,
    /// Drops the black curtain over the table, or lifts it.
    ToggleCurtain,
    /// Switches between the battle map and the scene's player-facing image.
    ToggleImageBoard,
    SceneAudio,
    CampaignHandouts,
    PrepareHandouts,
    /// Opens the menu of one thing in the cell, chosen from a few.
    MenuFor(CellPos, crate::cell_menu::Thing),
    /// Shows another of its theme's textures in this one cell.
    SetLookAt(CellPos, u8),
    /// Makes the door secret (the table sees a wall) or plain again.
    ToggleSecretDoor(CellPos),
    /// Takes away the light source standing in the cell.
    RemoveLightAt(CellPos),
    /// Paints the cell's own light, or takes it off.
    SetZoneAt(CellPos, Option<LightLevel>),
    /// Wipes the cell back to emptiness.
    EraseCellAt(CellPos),
    BreachWallAt(CellPos),
}

/// A line of the menu: a section title (no command) or an action with its key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuEntry {
    pub label: String,
    /// The key that does the same, shown at the right edge; empty when there is none.
    pub key: &'static str,
    pub command: Option<Command>,
}

/// What the menu shows besides the scene: the GM's current tools.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct MenuInfo {
    /// Name of the prop the GM would place, if a texture pack is loaded.
    pub prop_name: Option<String>,
    pub brush: u32,
    /// Turn of the prop the GM would place, in degrees.
    pub prop_turn: u32,
    /// The left button draws the scene instead of painting fog.
    pub editing: bool,
    pub tool: Tool,
    pub paint: Paint,
    /// Names of the theme's textures for the chosen material, the default first.
    pub looks: Vec<String>,
    pub look: u8,
    /// What the left button places instead of painting fog or drawing, if anything.
    pub placing: Option<Placing>,
    /// The scene is a campaign's copy in play, not a registry scene.
    pub in_campaign: bool,
    /// The name of what the select tool picked up and carries to the next click.
    pub carrying: Option<String>,
    /// Which layers the GM window shows.
    pub layers: Layers,
    /// The grid shows over the GM's map.
    pub grid: bool,
    /// The frame round what the table shows is on the GM's map.
    pub table_frame: bool,
    /// How many spells are on the map.
    pub spells: usize,
    /// The table is closed by the curtain.
    pub curtain: bool,
    /// The chosen tool, its mode and its brush.
    pub tools: ToolState,
}

/// Something the left button puts on the map at every click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placing {
    Prop,
    Effect(EffectKind),
    /// Picks up a prop or effect, then puts it down where the next click lands.
    Select,
    /// Wipes props and effects off the cells under the brush.
    Erase,
    /// A spell from [`crate::spells::SPELLS`].
    Spell(usize),
}

/// Every section of the old right-click menu; the menu bar is built from it.
#[must_use]
pub fn full_menu(scene: &Scene, cell: Option<CellPos>, info: &MenuInfo) -> Vec<MenuEntry> {
    let here = cell.and_then(|c| scene.cell(c).map(|kind| (c, kind.kind)));
    let mut menu = Menu(Vec::new());
    menu.editor_section(info);
    menu.table_section(here.map(|(c, _)| c), info.curtain);
    menu.fog_section(scene, here.map(|(c, _)| c), info.brush);
    menu.scene_section(scene, here, info.in_campaign);
    menu.props_section(scene, here.map(|(c, _)| c), info);
    if let Some((c, _)) = here {
        menu.effects_section(scene, c);
        if info.spells > 0 {
            menu.title(crate::tr!("Заклинания", "Spells"));
            menu.item(
                crate::tr!("Убрать заклинание отсюда", "Remove spell from this cell"),
                "",
                Command::RemoveSpellAt(c),
            );
            menu.spells_off(info.spells);
        }
    }
    menu.0
}

/// Keys that open and close the first fog areas.
const AREA_KEYS: [&str; 3] = ["1", "2", "3"];

pub(crate) struct Menu(pub(crate) Vec<MenuEntry>);

impl Menu {
    fn title(&mut self, label: &str) {
        self.0.push(MenuEntry {
            label: label.to_owned(),
            key: "",
            command: None,
        });
    }

    fn item(&mut self, label: impl Into<String>, key: &'static str, command: Command) {
        self.0.push(MenuEntry {
            label: label.into(),
            key,
            command: Some(command),
        });
    }

    fn editor_section(&mut self, info: &MenuInfo) {
        self.title(crate::tr!("Редактор", "Editor"));
        self.item(crate::tr!("Отменить", "Undo"), "Ctrl+Z", Command::Undo);
        let toggle = if info.editing {
            crate::tr!(
                "Выключить рисование (ЛКМ снова открывает туман)",
                "Stop drawing (left click reveals fog)"
            )
        } else {
            crate::tr!(
                "Включить рисование левой кнопкой",
                "Draw with the left button"
            )
        };
        self.item(toggle, "Tab", Command::ToggleEditor);
        // The tools and their keys come from the tool list, so the menu cannot drift from it.
        for tool in ToolKind::ALL {
            self.item(
                format!("   {}", tool.name()),
                tool.key(),
                Command::SetToolKind(tool),
            );
        }
    }

    pub(crate) fn table_section(&mut self, cell: Option<CellPos>, curtain: bool) {
        self.title(crate::tr!("Карта на столе", "Table map"));
        let label = if curtain {
            crate::tr!("Открыть стол", "Show the table")
        } else {
            crate::tr!("Закрыть стол шторкой", "Close the curtain")
        };
        self.item(label, crate::tr!("Пробел", "Space"), Command::ToggleCurtain);
        self.item(
            crate::tr!("Повернуть по часовой", "Rotate clockwise"),
            ">",
            Command::TurnClockwise,
        );
        self.item(
            crate::tr!("Повернуть против часовой", "Rotate counterclockwise"),
            "<",
            Command::TurnCounterclockwise,
        );
        if let Some(c) = cell {
            self.item(
                crate::tr!(
                    "Показать эту клетку в центре стола",
                    "Center the table on this cell"
                ),
                "",
                Command::CenterOn(c),
            );
        }
        self.item(
            crate::tr!("Клетка крупнее", "Larger cells"),
            "+",
            Command::CellBigger,
        );
        self.item(
            crate::tr!("Клетка мельче", "Smaller cells"),
            "−",
            Command::CellSmaller,
        );
    }

    pub(crate) fn fog_section(&mut self, scene: &Scene, cell: Option<CellPos>, brush: u32) {
        self.title(crate::tr!("Туман войны", "Fog of war"));
        if let Some(c) = cell {
            self.item(
                crate::tr_format!(
                    "Открыть здесь (кисть {brush})",
                    "Reveal here (brush {brush})"
                ),
                crate::tr!("ЛКМ", "LMB"),
                Command::RevealAt(c),
            );
            self.item(
                crate::tr_format!("Скрыть здесь (кисть {brush})", "Hide here (brush {brush})"),
                crate::tr!("Shift+ЛКМ", "Shift+LMB"),
                Command::HideAt(c),
            );
        }
        let grid = scene.grid();
        for (i, area) in scene.fog().areas().iter().enumerate() {
            let open = scene.fog().area_revealed(grid, area.id) == Some(true);
            let verb = if open {
                crate::tr!("Закрыть", "Hide")
            } else {
                crate::tr!("Открыть", "Reveal")
            };
            self.item(
                crate::tr_format!("{verb} комнату «{}»", "{verb} room “{}”", area.name),
                AREA_KEYS.get(i).copied().unwrap_or(""),
                Command::ToggleArea(area.id),
            );
        }
        self.item(
            crate::tr!("Кисть больше", "Larger brush"),
            "]",
            Command::BrushBigger,
        );
        self.item(
            crate::tr!("Кисть меньше", "Smaller brush"),
            "[",
            Command::BrushSmaller,
        );
    }

    pub(crate) fn scene_section(
        &mut self,
        scene: &Scene,
        here: Option<(CellPos, CellKind)>,
        in_campaign: bool,
    ) {
        self.title(crate::tr!("Сцена", "Scene"));
        self.item(
            crate::tr!("Изображение для игроков", "Image for players"),
            "",
            Command::ToggleImageBoard,
        );
        if in_campaign {
            self.item(
                crate::tr!("Звук сцены", "Scene audio"),
                "",
                Command::SceneAudio,
            );
            self.item(
                crate::tr!("Материалы кампании", "Campaign handouts"),
                "",
                Command::CampaignHandouts,
            );
            self.item(
                crate::tr!("Материалы сцены", "Scene handouts"),
                "",
                Command::PrepareHandouts,
            );
        }
        if let Some((c, CellKind::Door { open, .. })) = here {
            let label = if open {
                crate::tr!("Закрыть дверь", "Close door")
            } else {
                crate::tr!("Открыть дверь", "Open door")
            };
            self.item(label, "D", Command::ToggleDoor(c));
        }
        let light = match scene.ambient {
            LightLevel::Dark => crate::tr!("темнота", "dark"),
            LightLevel::Dim => crate::tr!("сумерки", "twilight"),
            LightLevel::Bright => crate::tr!("день", "daylight"),
        };
        self.item(
            crate::tr_format!(
                "Сменить уличный свет (сейчас {light})",
                "Change outdoor light (now {light})"
            ),
            "N",
            Command::NextLight,
        );

        self.item(
            crate::tr!("Сохранить сцену", "Save scene"),
            "Ctrl+S",
            Command::SaveScene,
        );
        let back = if in_campaign {
            crate::tr!("← К кампании", "← Back to campaign")
        } else {
            crate::tr!("← К реестру сцен", "← Back to scene library")
        };
        self.item(back, "", Command::ToRegistry);
        if let Some((c, _)) = here {
            match scene.note_at(c) {
                Some(note) => {
                    let text: String = note.text.chars().take(30).collect();
                    self.item(
                        crate::tr_format!("Изменить заметку «{text}»…", "Edit note “{text}”…"),
                        "",
                        Command::EditNoteAt(c),
                    );
                    self.item(
                        crate::tr!("Удалить заметку", "Delete note"),
                        "",
                        Command::RemoveNoteAt(c),
                    );
                }
                None => self.item(
                    crate::tr!("Заметка мастера сюда…", "Add a GM note here…"),
                    "",
                    Command::AddNoteAt(c),
                ),
            }
        }
    }

    /// Takes every spell off the map at once.
    pub(crate) fn spells_off(&mut self, count: usize) {
        self.item(
            crate::tr_format!(
                "Убрать все заклинания ({count})",
                "Remove all spells ({count})"
            ),
            "",
            Command::ClearSpells,
        );
    }

    fn effects_section(&mut self, scene: &Scene, cell: CellPos) {
        self.title(crate::tr!("Эффекты", "Effects"));
        for kind in EffectKind::ALL {
            self.item(
                crate::tr_format!("Поставить «{}» сюда", "Place “{}” here", kind.name()),
                "",
                Command::PlaceEffectAt(cell, kind),
            );
        }
        if let Some(effect) = scene.effect_at(cell) {
            let name = effect.kind.name();
            for (clockwise, way) in [
                (true, crate::tr!("по часовой", "clockwise")),
                (false, crate::tr!("против часовой", "counterclockwise")),
            ] {
                self.item(
                    crate::tr_format!("Повернуть «{name}» {way}", "Rotate “{name}” {way}"),
                    "",
                    Command::TurnEffectAt { cell, clockwise },
                );
            }
            self.item(
                crate::tr!("Убрать эффект отсюда", "Remove effect from this cell"),
                "",
                Command::RemoveEffectAt(cell),
            );
        }
    }

    fn props_section(&mut self, scene: &Scene, cell: Option<CellPos>, info: &MenuInfo) {
        self.title(crate::tr!("Предметы", "Props"));
        if let Some(c) = cell {
            if let Some(name) = &info.prop_name {
                self.item(
                    crate::tr_format!("Поставить «{name}» сюда", "Place “{name}” here"),
                    "",
                    Command::PlacePropAt(c),
                );
            }
            if scene.object_at(c).is_some() {
                for (clockwise, way) in [
                    (true, crate::tr!("по часовой", "clockwise")),
                    (false, crate::tr!("против часовой", "counterclockwise")),
                ] {
                    self.item(
                        crate::tr_format!("Повернуть этот предмет {way}", "Rotate this prop {way}"),
                        "",
                        Command::TurnPropAt { cell: c, clockwise },
                    );
                }
                self.item(
                    crate::tr!("Убрать предмет отсюда", "Remove prop from this cell"),
                    crate::tr!("Shift+ПКМ", "Shift+RMB"),
                    Command::RemovePropAt(c),
                );
            }
        }
        self.item(
            crate::tr!("Следующий предмет", "Next prop"),
            "E",
            Command::NextProp,
        );
        self.item(
            crate::tr!("Предыдущий предмет", "Previous prop"),
            "Q",
            Command::PrevProp,
        );
        self.item(
            crate::tr_format!(
                "Повернуть предмет (сейчас {}°)",
                "Rotate prop (now {}°)",
                info.prop_turn
            ),
            "R",
            Command::TurnProp,
        );
    }
}

/// Height of one menu line and the menu's width, in logical pixels of the GM window.
pub const ROW_HEIGHT: f32 = 22.0;
pub const MENU_WIDTH: f32 = 460.0;

/// Where an open menu lies in the GM window (logical pixels, origin at the top-left).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuLayout {
    pub left: f32,
    pub column_width: f32,
    pub top: f32,
    pub rows: usize,
    /// Lines in one column: a menu taller than the window wraps into more columns.
    pub per_column: usize,
}

impl MenuLayout {
    /// Opens the menu with its corner at the click, moved so it stays inside the window.
    #[must_use]
    pub fn place(x: f32, y: f32, rows: usize, window_width: f32, window_height: f32) -> Self {
        Self::place_with_width(x, y, rows, window_width, window_height, MENU_WIDTH)
    }

    #[must_use]
    pub fn place_with_width(
        x: f32,
        y: f32,
        rows: usize,
        window_width: f32,
        window_height: f32,
        column_width: f32,
    ) -> Self {
        // A window too small for even one line still gets a one-line column.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let fit = (window_height / ROW_HEIGHT).max(1.0) as usize;
        let mut layout = Self {
            left: 0.0,
            top: 0.0,
            rows,
            column_width,
            per_column: rows.min(fit).max(1),
        };
        layout.left = x.min(window_width - layout.width()).max(0.0);
        layout.top = y.min(window_height - layout.height()).max(0.0);
        layout
    }

    #[must_use]
    pub fn columns(&self) -> usize {
        self.rows.div_ceil(self.per_column).max(1)
    }

    #[must_use]
    pub fn width(&self) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let width = self.columns() as f32 * self.column_width;
        width
    }

    /// Top-left corner of a line.
    #[must_use]
    pub fn row_corner(&self, row: usize) -> (f32, f32) {
        #[allow(clippy::cast_precision_loss)]
        let corner = (
            self.left + (row / self.per_column) as f32 * self.column_width,
            self.top + (row % self.per_column) as f32 * ROW_HEIGHT,
        );
        corner
    }

    #[must_use]
    pub fn height(&self) -> f32 {
        #[allow(clippy::cast_precision_loss)]
        let height = self.per_column as f32 * ROW_HEIGHT;
        height
    }

    /// The line under a point, if the point is on the menu.
    #[must_use]
    pub fn row_at(&self, x: f32, y: f32) -> Option<usize> {
        let inside = (self.left..self.left + self.width()).contains(&x)
            && (self.top..self.top + self.height()).contains(&y);
        if !inside {
            return None;
        }
        // Checked to be on the menu, so both are small and not negative.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (column, line) = (
            ((x - self.left) / self.column_width) as usize,
            ((y - self.top) / ROW_HEIGHT) as usize,
        );
        let row = column * self.per_column + line.min(self.per_column - 1);
        (row < self.rows).then_some(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::{DEMO_DOOR, demo_tavern};

    fn info() -> MenuInfo {
        MenuInfo {
            prop_name: Some("Бочка".into()),
            brush: 1,
            prop_turn: 0,
            editing: false,
            tool: Tool::Brush,
            paint: Paint::Floor,
            looks: vec!["Доски".into(), "Ковёр".into(), "Камень".into()],
            look: 1,
            placing: None,
            in_campaign: false,
            carrying: None,
            layers: crate::layers::Layers::default(),
            grid: false,
            table_frame: false,
            spells: 0,
            curtain: false,
            tools: crate::tools::ToolState::default(),
        }
    }

    #[test]
    fn a_cell_offers_a_note_or_the_note_it_has() {
        let mut scene = demo_tavern();
        let cell = CellPos::new(6, 6);
        let got = commands(&full_menu(&scene, Some(cell), &info()));
        assert!(got.contains(&Command::AddNoteAt(cell)));
        assert!(!got.contains(&Command::EditNoteAt(cell)));
        scene.add_note(cell, "Под половицей кошель").unwrap();
        let entries = full_menu(&scene, Some(cell), &info());
        let got = commands(&entries);
        assert!(!got.contains(&Command::AddNoteAt(cell)));
        assert!(got.contains(&Command::RemoveNoteAt(cell)));
        assert!(label_of(&entries, Command::EditNoteAt(cell)).contains("Под половицей"));
        let none = commands(&full_menu(&scene, None, &info()));
        assert!(!none.iter().any(|c| matches!(
            c,
            Command::AddNoteAt(_) | Command::EditNoteAt(_) | Command::RemoveNoteAt(_)
        )));
    }

    #[test]
    fn spells_on_the_map_can_be_taken_off_from_a_cell_or_all_at_once() {
        let cell = CellPos::new(6, 6);
        let got = commands(&full_menu(&demo_tavern(), Some(cell), &info()));
        assert!(
            !got.contains(&Command::RemoveSpellAt(cell)),
            "no spells yet"
        );
        let with = MenuInfo {
            spells: 2,
            ..info()
        };
        let entries = full_menu(&demo_tavern(), Some(cell), &with);
        let got = commands(&entries);
        assert!(got.contains(&Command::RemoveSpellAt(cell)));
        assert!(got.contains(&Command::ClearSpells));
        assert!(label_of(&entries, Command::ClearSpells).contains('2'));
    }

    #[test]
    fn in_a_campaign_the_way_back_leads_to_the_campaign() {
        let playing = MenuInfo {
            in_campaign: true,
            carrying: None,
            ..info()
        };
        let entries = full_menu(&demo_tavern(), None, &playing);
        assert!(label_of(&entries, Command::ToRegistry).contains("кампании"));
    }

    #[test]
    fn editor_section_switches_the_mode_and_picks_the_tools() {
        let entries = full_menu(&demo_tavern(), None, &info());
        assert!(label_of(&entries, Command::ToggleEditor).contains("Включить"));
        let got = commands(&entries);
        for tool in ToolKind::ALL {
            assert!(got.contains(&Command::SetToolKind(tool)), "{tool:?}");
        }
        let editing = MenuInfo {
            editing: true,
            ..info()
        };
        let entries = full_menu(&demo_tavern(), None, &editing);
        assert!(label_of(&entries, Command::ToggleEditor).contains("Выключить"));
    }

    fn commands(entries: &[MenuEntry]) -> Vec<Command> {
        entries.iter().filter_map(|e| e.command).collect()
    }

    fn label_of(entries: &[MenuEntry], command: Command) -> String {
        entries
            .iter()
            .find(|e| e.command == Some(command))
            .map_or_else(
                || panic!("no {command:?} in {entries:#?}"),
                |e| e.label.clone(),
            )
    }

    #[test]
    fn every_key_action_is_in_the_menu() {
        let scene = demo_tavern();
        for cell in [None, Some(CellPos::new(5, 5))] {
            let got = commands(&full_menu(&scene, cell, &info()));
            for want in [
                Command::TurnClockwise,
                Command::TurnCounterclockwise,
                Command::CellBigger,
                Command::CellSmaller,
                Command::BrushBigger,
                Command::BrushSmaller,
                Command::NextLight,
                Command::NextProp,
                Command::PrevProp,
                Command::TurnProp,
            ] {
                assert!(got.contains(&want), "{want:?} missing for {cell:?}");
            }
            for area in scene.fog().areas() {
                assert!(got.contains(&Command::ToggleArea(area.id)));
            }
        }
    }

    #[test]
    fn the_scene_menu_saves_and_goes_back_to_the_registry() {
        let entries = full_menu(&demo_tavern(), None, &info());
        assert!(label_of(&entries, Command::SaveScene).contains("Сохранить"));
        assert!(label_of(&entries, Command::ToRegistry).contains("реестр"));
        let save = entries
            .iter()
            .find(|e| e.command == Some(Command::SaveScene))
            .map(|e| e.key);
        assert_eq!(save, Some("Ctrl+S"));
    }

    #[test]
    fn click_outside_the_map_has_no_cell_actions() {
        let got = commands(&full_menu(&demo_tavern(), None, &info()));
        assert!(!got.iter().any(|c| matches!(
            c,
            Command::CenterOn(_)
                | Command::RevealAt(_)
                | Command::HideAt(_)
                | Command::ToggleDoor(_)
                | Command::PlacePropAt(_)
                | Command::RemovePropAt(_)
        )));
    }

    #[test]
    fn click_on_floor_offers_cell_actions() {
        let cell = CellPos::new(6, 6);
        let got = commands(&full_menu(&demo_tavern(), Some(cell), &info()));
        for want in [
            Command::CenterOn(cell),
            Command::RevealAt(cell),
            Command::HideAt(cell),
            Command::PlacePropAt(cell),
        ] {
            assert!(got.contains(&want), "{want:?}");
        }
        assert!(!got.contains(&Command::ToggleDoor(cell)));
        assert!(!got.contains(&Command::RemovePropAt(cell)));
    }

    #[test]
    fn place_names_the_chosen_prop() {
        let cell = CellPos::new(6, 6);
        let entries = full_menu(&demo_tavern(), Some(cell), &info());
        assert!(label_of(&entries, Command::PlacePropAt(cell)).contains("Бочка"));
        let none = MenuInfo {
            prop_name: None,
            ..info()
        };
        let got = commands(&full_menu(&demo_tavern(), Some(cell), &none));
        assert!(!got.contains(&Command::PlacePropAt(cell)));
    }

    #[test]
    fn click_on_a_door_opens_or_closes_it() {
        let mut scene = demo_tavern();
        let entries = full_menu(&scene, Some(DEMO_DOOR), &info());
        assert_eq!(
            label_of(&entries, Command::ToggleDoor(DEMO_DOOR)),
            "Открыть дверь"
        );
        scene.toggle_door(DEMO_DOOR).unwrap();
        let entries = full_menu(&scene, Some(DEMO_DOOR), &info());
        assert_eq!(
            label_of(&entries, Command::ToggleDoor(DEMO_DOOR)),
            "Закрыть дверь"
        );
    }

    #[test]
    fn click_on_a_prop_can_remove_it() {
        let scene = demo_tavern();
        let cell = scene.objects()[0].pos;
        let got = commands(&full_menu(&scene, Some(cell), &info()));
        assert!(got.contains(&Command::RemovePropAt(cell)));
    }

    #[test]
    fn rooms_say_whether_they_open_or_close() {
        let mut scene = demo_tavern();
        let area = scene.fog().areas()[0].clone();
        let entries = full_menu(&scene, None, &info());
        let label = label_of(&entries, Command::ToggleArea(area.id));
        assert!(
            label.contains("Открыть") && label.contains(&area.name),
            "{label}"
        );
        let grid = scene.grid();
        scene.fog_mut().set_area(grid, area.id, true);
        let entries = full_menu(&scene, None, &info());
        assert!(label_of(&entries, Command::ToggleArea(area.id)).contains("Закрыть"));
    }

    #[test]
    fn sections_have_titles() {
        let entries = full_menu(&demo_tavern(), Some(CellPos::new(6, 6)), &info());
        assert!(entries[0].command.is_none(), "starts with a title");
        assert!(entries.iter().filter(|e| e.command.is_none()).count() >= 3);
    }

    #[test]
    fn placed_props_and_effects_turn_both_ways_from_the_menu() {
        let mut scene = demo_tavern();
        let empty = CellPos::new(6, 6);
        let got = commands(&full_menu(&scene, Some(empty), &info()));
        assert!(
            !got.iter()
                .any(|c| matches!(c, Command::TurnPropAt { .. } | Command::TurnEffectAt { .. }))
        );
        let table = scene.objects()[0].pos;
        let got = commands(&full_menu(&scene, Some(table), &info()));
        for clockwise in [true, false] {
            assert!(got.contains(&Command::TurnPropAt {
                cell: table,
                clockwise
            }));
        }
        scene.add_effect(EffectKind::Fireplace, empty).unwrap();
        let entries = full_menu(&scene, Some(empty), &info());
        for clockwise in [true, false] {
            let label = label_of(
                &entries,
                Command::TurnEffectAt {
                    cell: empty,
                    clockwise,
                },
            );
            assert!(label.contains("Камин"), "{label}");
        }
    }

    #[test]
    fn effects_are_placed_and_removed_from_the_menu() {
        let mut scene = demo_tavern();
        let cell = CellPos::new(6, 6);
        let got = commands(&full_menu(&scene, Some(cell), &info()));
        for kind in EffectKind::ALL {
            assert!(
                got.contains(&Command::PlaceEffectAt(cell, kind)),
                "{kind:?}"
            );
        }
        assert!(!got.contains(&Command::RemoveEffectAt(cell)));
        let entries = full_menu(&scene, Some(cell), &info());
        assert!(
            label_of(&entries, Command::PlaceEffectAt(cell, EffectKind::Campfire))
                .contains("Костёр")
        );
        scene.add_effect(EffectKind::Flies, cell).unwrap();
        let got = commands(&full_menu(&scene, Some(cell), &info()));
        assert!(got.contains(&Command::RemoveEffectAt(cell)));
        let none = commands(&full_menu(&scene, None, &info()));
        assert!(
            !none
                .iter()
                .any(|c| matches!(c, Command::PlaceEffectAt(..) | Command::RemoveEffectAt(_)))
        );
    }

    #[test]
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    fn tall_menu_wraps_into_columns_that_fit_the_window() {
        let m = MenuLayout::place(100.0, 50.0, 40, 1280.0, 720.0);
        let per = (720.0 / ROW_HEIGHT) as usize;
        assert_eq!(m.per_column, per);
        assert!((m.width() - 2.0 * MENU_WIDTH).abs() < 1e-3);
        assert!(m.top + m.height() <= 720.0);
        assert!(m.left + m.width() <= 1280.0);
        assert_eq!(m.row_at(m.left + 5.0, m.top + 1.0), Some(0));
        assert_eq!(m.row_at(m.left + MENU_WIDTH + 5.0, m.top + 1.0), Some(per));
        assert_eq!(
            m.row_corner(per + 1),
            (m.left + MENU_WIDTH, m.top + ROW_HEIGHT)
        );
        // Past the last line of the second column there is nothing.
        let last = m.top + (40 - per) as f32 * ROW_HEIGHT + 1.0;
        assert_eq!(m.row_at(m.left + MENU_WIDTH + 5.0, last), None);
        // A short menu is one column.
        let short = MenuLayout::place(100.0, 50.0, 10, 1280.0, 720.0);
        assert_eq!(short.per_column, 10);
        assert_eq!(short.row_corner(3), (100.0, 50.0 + 3.0 * ROW_HEIGHT));
    }

    #[test]
    fn menu_opens_at_the_click() {
        let m = MenuLayout::place(100.0, 50.0, 10, 1280.0, 720.0);
        assert_eq!((m.left, m.top), (100.0, 50.0));
        assert!((m.height() - 10.0 * ROW_HEIGHT).abs() < 1e-3);
    }

    #[test]
    fn menu_stays_inside_the_window() {
        let m = MenuLayout::place(1250.0, 700.0, 10, 1280.0, 720.0);
        assert!(m.left + MENU_WIDTH <= 1280.0 && m.left >= 0.0);
        assert!(m.top + m.height() <= 720.0 && m.top >= 0.0);
        // Taller than the window: it wraps into columns and still fits.
        let tall = MenuLayout::place(10.0, 300.0, 100, 1280.0, 720.0);
        assert!(tall.top + tall.height() <= 720.0);
    }

    #[test]
    fn row_under_the_pointer() {
        let m = MenuLayout::place(100.0, 50.0, 10, 1280.0, 720.0);
        assert_eq!(m.row_at(110.0, 51.0), Some(0));
        assert_eq!(m.row_at(110.0, 50.0 + ROW_HEIGHT * 2.5), Some(2));
        assert_eq!(m.row_at(110.0, 50.0 + ROW_HEIGHT * 10.0 + 1.0), None);
        assert_eq!(m.row_at(99.0, 60.0), None);
        assert_eq!(m.row_at(100.0 + MENU_WIDTH + 1.0, 60.0), None);
    }

    #[test]
    fn the_curtain_closes_and_opens_from_the_table_menu() {
        let entries = full_menu(&demo_tavern(), None, &info());
        assert_eq!(
            label_of(&entries, Command::ToggleCurtain),
            "Закрыть стол шторкой"
        );
        let key = entries
            .iter()
            .find(|e| e.command == Some(Command::ToggleCurtain))
            .map(|e| e.key);
        assert_eq!(key, Some("Пробел"));
        let closed = MenuInfo {
            curtain: true,
            ..info()
        };
        let entries = full_menu(&demo_tavern(), Some(CellPos::new(6, 6)), &closed);
        assert_eq!(label_of(&entries, Command::ToggleCurtain), "Открыть стол");
    }
}
