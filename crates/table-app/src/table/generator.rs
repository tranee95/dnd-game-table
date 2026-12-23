//! GM-only generation dialog. Drafts become registry scenes only through Create.

use bevy::input::{ButtonState, keyboard::KeyboardInput};
use bevy::prelude::*;
use table_core::generation::{
    DUNGEON_THEME, Density, Dungeon, GenerationError, Options, SizeError, default_rooms,
};
use table_core::grid::GridSize;
use table_core::pack::generation::SceneTheme;
use table_core::registry::TileRect;
use table_core::scene::Scene;
use table_core::viewport::Viewport;

use super::Table;
use crate::textures::Pack;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Field {
    Width,
    Height,
    Rooms,
    Seed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Theme(usize),
    OwnSize,
    TableSize,
    Field(Field),
    Density(Density),
    Floor(usize),
    Preview,
    Alternate,
    Furnish,
    UseSuggestion,
    Create,
    Cancel,
}

pub(super) struct Draft {
    plan: Dungeon,
    pub scene: Scene,
    pub variant: u64,
    pub preview_floor: usize,
}

#[derive(Clone, Copy)]
pub(super) enum Problem {
    Input,
    Size(SizeError),
    Layout,
    NoAlternative,
    Save,
}

pub(super) struct Generator {
    pub selected: usize,
    available: Vec<usize>,
    pub table: Option<GridSize>,
    pub on_table: bool,
    pub density: Density,
    pub width: String,
    pub height: String,
    pub rooms: String,
    pub seed: String,
    pub focus: Option<Field>,
    replace_field: bool,
    pub sample: Scene,
    pub draft: Option<Draft>,
    pub problem: Option<Problem>,
}

pub(super) const THEMES: &[(&str, &str, &str)] = &[
    ("starter_forest", "Леса", "Forests"),
    ("tavern_house", "Дома и таверны", "Houses and taverns"),
    ("castle", "Замки", "Castles"),
    ("starter_marsh", "Болота", "Marshes"),
    ("starter_caves", "Пещеры", "Caves"),
    ("crypt_cave", "Склепы", "Crypts"),
    ("starter_coast", "Побережья", "Coasts"),
    ("starter_desert", "Пустыни", "Deserts"),
    ("starter_city", "Старый город", "Old city"),
    ("starter_frost", "Морозное нагорье", "Frost highlands"),
    ("starter_volcanic", "Вулканические земли", "Volcanic lands"),
    ("stone_dungeon", "Каменное подземелье", "Stone dungeon"),
    (
        "roads_crossings",
        "Дороги и переправы",
        "Roads and crossings",
    ),
];

pub(super) fn table_grid(viewport: Viewport) -> Option<GridSize> {
    GridSize::new(viewport.visible_cols(), viewport.visible_rows()).ok()
}

impl Generator {
    pub(super) fn new(table: Option<&Table>, pack: &Pack) -> Option<Self> {
        let table = table
            .filter(|table| {
                matches!(
                    table.monitor,
                    table_core::display::TableMonitor::Separate(_)
                )
            })
            .and_then(|table| table_grid(table.session.viewport));
        let sample_options = Options {
            grid: GridSize::new(13, 10).ok()?,
            rooms: 1,
            seed: 71,
        };
        let available: Vec<_> = (0..THEMES.len())
            .filter(|&i| pack.scene_themes.iter().any(|t| t.id == THEMES[i].0))
            .collect();
        let selected = available
            .iter()
            .copied()
            .find(|&i| THEMES[i].0 == DUNGEON_THEME)
            .or_else(|| available.first().copied())?;
        let theme = pack
            .scene_themes
            .iter()
            .find(|t| t.id == THEMES[selected].0)?;
        let sample = Dungeon::new(sample_options, theme, &pack.def)
            .ok()?
            .furnish(Density::Normal, 0, theme, &pack.def);
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |time| {
                time.as_secs().wrapping_mul(1_000_000_000) + u64::from(time.subsec_nanos())
            });
        Some(Self {
            selected,
            available,
            table,
            on_table: false,
            density: Density::Normal,
            width: "36".to_owned(),
            height: "24".to_owned(),
            rooms: String::new(),
            seed: seed.to_string(),
            focus: None,
            replace_field: false,
            sample,
            draft: None,
            problem: None,
        })
    }

    pub(super) fn grid(&self) -> Option<GridSize> {
        if self.on_table {
            self.table
        } else {
            GridSize::new(self.width.parse().ok()?, self.height.parse().ok()?).ok()
        }
    }

    fn options(&self) -> Option<Options> {
        let grid = self.grid()?;
        let rooms = if self.rooms.is_empty() {
            default_rooms(grid)
        } else {
            self.rooms.parse().ok()?
        };
        Some(Options {
            grid,
            rooms,
            seed: self.seed.parse().ok()?,
        })
    }

    fn invalidate(&mut self) {
        self.draft = None;
        self.problem = None;
    }

    pub(super) fn key(&mut self, key: &KeyboardInput, ctrl: bool) -> Option<Action> {
        if key.state != ButtonState::Pressed {
            return None;
        }
        match key.key_code {
            KeyCode::Escape => return Some(Action::Cancel),
            KeyCode::Enter | KeyCode::NumpadEnter => return Some(Action::Preview),
            _ => {}
        }
        let (value, limit): (_, usize) = match self.focus? {
            Field::Width => (&mut self.width, 4),
            Field::Height => (&mut self.height, 4),
            Field::Rooms => (&mut self.rooms, 5),
            Field::Seed => (&mut self.seed, 20),
        };
        let before = value.clone();
        match key.key_code {
            KeyCode::KeyA if ctrl => self.replace_field = true,
            KeyCode::Backspace if std::mem::take(&mut self.replace_field) => value.clear(),
            KeyCode::Backspace => {
                value.pop();
            }
            _ if !ctrl => {
                if let Some(typed) = key
                    .text
                    .as_deref()
                    .filter(|text| text.chars().any(|ch| ch.is_ascii_digit()))
                {
                    if std::mem::take(&mut self.replace_field) {
                        value.clear();
                    }
                    value.extend(
                        typed
                            .chars()
                            .filter(char::is_ascii_digit)
                            .take(limit.saturating_sub(value.len())),
                    );
                }
            }
            _ => {}
        }
        if *value != before {
            self.invalidate();
        }
        None
    }

    pub(super) fn action(&mut self, action: Action, pack: &Pack) {
        if let Action::Theme(i) = action
            && self.available.contains(&i)
        {
            self.selected = i;
        }
        let Some(theme) = pack
            .scene_themes
            .iter()
            .find(|t| t.id == THEMES[self.selected].0)
        else {
            return;
        };
        self.focus = None;
        match action {
            Action::OwnSize | Action::TableSize => {
                self.on_table = action == Action::TableSize && self.table.is_some();
                self.invalidate();
            }
            Action::Field(field) => {
                self.focus = Some(field);
                self.replace_field = false;
            }
            Action::Floor(index) => {
                if let Some(draft) = &mut self.draft
                    && index < draft.scene.floors().len()
                {
                    draft.preview_floor = index;
                }
            }
            Action::Density(density) => {
                self.density = density;
                if self.draft.is_some() {
                    self.refurnish(theme, pack, false);
                }
            }
            Action::Alternate if self.draft.is_some() => {
                if let Ok(seed) = self.seed.parse::<u64>() {
                    self.seed = seed.wrapping_add(1).to_string();
                }
                self.generate(theme, pack);
            }
            Action::Furnish => self.refurnish(theme, pack, true),
            Action::Theme(_) | Action::Preview => self.generate(theme, pack),
            Action::UseSuggestion => {
                if let Some(Problem::Size(size)) = self.problem {
                    self.on_table = false;
                    self.width = size.suggested.cols().to_string();
                    self.height = size.suggested.rows().to_string();
                    self.rooms = size.rooms.to_string();
                    self.generate(theme, pack);
                }
            }
            _ => {}
        }
    }

    fn generate(&mut self, theme: &SceneTheme, pack: &Pack) {
        self.invalidate();
        let Some(options) = self.options() else {
            self.problem = Some(Problem::Input);
            return;
        };
        match Dungeon::new(options, theme, &pack.def) {
            Ok(plan) => {
                let scene = plan.furnish(self.density, 0, theme, &pack.def);
                self.draft = Some(Draft {
                    plan,
                    scene,
                    variant: 0,
                    preview_floor: 0,
                });
            }
            Err(GenerationError::Size(error)) => self.problem = Some(Problem::Size(error)),
            Err(GenerationError::Disconnected) => self.problem = Some(Problem::Layout),
        }
    }

    fn refurnish(&mut self, theme: &SceneTheme, pack: &Pack, advance: bool) {
        self.problem = None;
        if let Some(draft) = &mut self.draft {
            if advance {
                if let Some((variant, scene)) = draft.plan.next_furnishing(
                    self.density,
                    draft.variant,
                    &draft.scene,
                    theme,
                    &pack.def,
                ) {
                    draft.variant = variant;
                    draft.scene = scene;
                } else {
                    self.problem = Some(Problem::NoAlternative);
                }
            } else {
                draft.scene = draft
                    .plan
                    .furnish(self.density, draft.variant, theme, &pack.def);
            }
        }
    }
}

pub(super) struct Layout {
    pub panel: TileRect,
    pub preview: TileRect,
    pub items: Vec<(Action, TileRect)>,
    pub scale: f32,
}

impl Layout {
    pub fn new(width: f32, height: f32, generator: &Generator) -> Self {
        use Action::{
            Alternate, Cancel, Create, Density, Field, Furnish, OwnSize, Preview, TableSize, Theme,
            UseSuggestion,
        };
        let scale = ((width - 24.0) / 1090.0)
            .min((height - 20.0) / 545.0)
            .clamp(0.15, 1.0);
        let (left, top) = (
            (width - 1090.0 * scale) / 2.0,
            (height - 545.0 * scale) / 2.0,
        );
        let rect = |x: f32, y: f32, w: f32, h: f32| TileRect {
            x: left + (x + 230.0) * scale,
            y: top + y * scale,
            w: w * scale,
            h: h * scale,
        };
        let mut items = vec![
            (OwnSize, rect(22.0, 185.0, 118.0, 34.0)),
            (
                Field(super::generator::Field::Rooms),
                rect(22.0, 289.0, 134.0, 35.0),
            ),
            (
                Density(table_core::generation::Density::Sparse),
                rect(22.0, 352.0, 87.0, 34.0),
            ),
            (
                Density(table_core::generation::Density::Normal),
                rect(118.0, 352.0, 92.0, 34.0),
            ),
            (
                Density(table_core::generation::Density::Dense),
                rect(219.0, 352.0, 91.0, 34.0),
            ),
            (
                Field(super::generator::Field::Seed),
                rect(22.0, 413.0, 288.0, 35.0),
            ),
            (Preview, rect(22.0, 486.0, 288.0, 36.0)),
            (Cancel, rect(735.0, 18.0, 103.0, 30.0)),
        ];
        for (row, &i) in generator.available.iter().enumerate() {
            let y = f32::from(u16::try_from(row).unwrap_or_default());
            items.push((Theme(i), rect(-217.0, 69.0 + y * 35.0, 216.0, 32.0)));
        }
        if generator.table.is_some() {
            items.push((TableSize, rect(149.0, 185.0, 161.0, 34.0)));
        }
        if !generator.on_table {
            items.extend([
                (
                    Field(super::generator::Field::Width),
                    rect(22.0, 244.0, 94.0, 34.0),
                ),
                (
                    Field(super::generator::Field::Height),
                    rect(124.0, 244.0, 94.0, 34.0),
                ),
            ]);
        }
        if let Some(draft) = &generator.draft {
            if draft.scene.floors().len() > 1 {
                items.extend([
                    (Action::Floor(0), rect(334.0, 18.0, 154.0, 30.0)),
                    (Action::Floor(1), rect(496.0, 18.0, 190.0, 30.0)),
                ]);
            }
            items.extend([
                (Alternate, rect(334.0, 448.0, 228.0, 34.0)),
                (Furnish, rect(573.0, 448.0, 265.0, 34.0)),
                (Create, rect(334.0, 486.0, 504.0, 36.0)),
            ]);
        }
        if matches!(generator.problem, Some(Problem::Size(_))) {
            items.push((UseSuggestion, rect(334.0, 448.0, 504.0, 34.0)));
        }
        Self {
            panel: rect(-230.0, 0.0, 1090.0, 545.0),
            preview: rect(334.0, 58.0, 504.0, 352.0),
            items,
            scale,
        }
    }

    pub fn action_at(&self, cursor: Vec2) -> Option<Action> {
        self.items
            .iter()
            .find_map(|&(action, rect)| rect.contains(cursor.x, cursor.y).then_some(action))
    }
}
