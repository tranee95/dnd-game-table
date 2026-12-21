//! The two rows above the palette belong to the current construction tool.
use super::{PaletteLayout, Rect};
use crate::{
    construction::{RoomKind, WallControl as Control},
    menu::Command,
    pack::Prop,
    placement::{Placement, VegetationDensity},
    session::Session,
    tools::{Mode, ToolKind, ToolState},
    walls::WallAxis,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub rect: Rect,
    pub command: Option<Command>,
    pub text: String,
    pub hint: String,
    pub active: bool,
}

#[must_use]
pub fn shows_materials(tools: &ToolState) -> bool {
    !(tools.on_map
        || matches!(tools.tool(), ToolKind::Fog | ToolKind::Select)
        || matches!(
            tools.mode(),
            Mode::TerrainErase
                | Mode::CutFloor
                | Mode::WallRemove
                | Mode::PropScatter
                | Mode::PropRemove
                | Mode::LightZone(_)
                | Mode::LightRemove
                | Mode::EffectRemove
                | Mode::SpellRemove
        )
        || tools.tool() == ToolKind::Doors && tools.restore_opening)
}

pub(super) struct Field {
    command: Option<Command>,
    pub(super) text: String,
    pub(super) hint: String,
    active: bool,
    weight: f32,
}

impl Field {
    pub(super) fn label(text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            hint: text.clone(),
            text,
            command: None,
            active: false,
            weight: 1.,
        }
    }

    pub(super) fn action(mut self, cmd: Command, hint: &str, active: bool) -> Self {
        self.command = Some(cmd);
        self.hint = hint.into();
        self.active = active;
        self
    }

    pub(super) fn wide(mut self, weight: f32) -> Self {
        self.weight = weight;
        self
    }
}

fn placement(rule: Placement) -> &'static str {
    match rule {
        Placement::Floor => crate::tr!("На свободном полу", "On clear floor"),
        Placement::Ground => crate::tr!("Пол или земля", "Floor or ground"),
        Placement::Rug => crate::tr!("Под мебелью", "Under furniture"),
        Placement::OnTop => crate::tr!("На предмете", "On a surface"),
        Placement::AgainstWall => crate::tr!("У стены", "Against a wall"),
        Placement::InWall => crate::tr!("В стене", "In a wall"),
        Placement::Crossing => crate::tr!("Через препятствие", "Across an obstacle"),
    }
}

fn geometry(s: &Session, top: &mut Vec<Field>, bottom: &mut Vec<Field>) {
    // Reuse the same set of available controls, hints and selection as the narrow ribbon.
    for b in s.wall_controls(f32::MAX, 0.) {
        let (row, text, weight) = match b.action {
            Control::Kind(RoomKind::Building) => {
                (&mut *top, crate::tr!("Строение", "Building"), 2.3)
            }
            Control::Kind(RoomKind::Natural) => (&mut *top, crate::tr!("Природа", "Natural"), 2.2),
            Control::Axis(None) => (&mut *bottom, crate::tr!("Авто", "Auto"), 0.65),
            Control::Axis(Some(WallAxis::Horizontal)) => {
                (&mut *bottom, crate::tr!("Горизонталь", "Horizontal"), 1.2)
            }
            Control::Axis(Some(WallAxis::Vertical)) => {
                (&mut *bottom, crate::tr!("Вертикаль", "Vertical"), 1.1)
            }
            Control::Width(_) | Control::Shape(_) | Control::Sides(_) | Control::Roughness(_) => {
                (&mut *bottom, b.symbol.unwrap_or(""), 1.)
            }
            Control::RemoveDividers => (
                &mut *top,
                if b.selected {
                    crate::tr!("✓ Слить", "✓ Merge")
                } else {
                    crate::tr!("Слить", "Merge")
                },
                2.,
            ),
            Control::Round | Control::Floor => (&mut *top, "", 1.),
            _ => continue,
        };
        row.push(Field::label(text).wide(weight).action(
            Command::Construction(b.action),
            b.label,
            b.selected,
        ));
    }
}

fn object_fields(s: &Session, prop: Option<&Prop>, top: &mut Vec<Field>, bottom: &mut Vec<Field>) {
    if let Some(p) = prop {
        let turns = s.rotation.quarter_turns();
        let (w, h) = if turns.is_multiple_of(2) {
            (p.width, p.height)
        } else {
            (p.height, p.width)
        };
        let angle = u16::from(turns) * 90;
        top.push(Field::label(p.display_name()));
        bottom.push(Field::label(format!("{w} × {h} · {}", placement(p.placement))).wide(2.));
        bottom.push(Field::label(format!("↻ {angle}°  R")).action(
            Command::TurnProp,
            crate::tr!("Повернуть предмет", "Rotate object"),
            false,
        ));
    } else {
        top.push(Field::label(Mode::PropPlace.name()));
    }
}

impl PaletteLayout {
    pub(super) fn settings_row(&mut self, y: f32, fields: Vec<Field>) {
        let mut x = self.tiles_area.x;
        let unit = (self.tiles_area.w + 3.) / fields.iter().map(|f| f.weight).sum::<f32>();
        for f in fields {
            let rect = Rect {
                x,
                y,
                w: unit * f.weight - 3.,
                h: self.tabs[0].h - 2.,
            };
            self.settings.push(Setting {
                rect,
                command: f.command,
                text: f.text,
                hint: f.hint,
                active: f.active,
            });
            x += rect.w + 3.;
        }
    }

    #[must_use]
    pub fn with_settings(mut self, s: &Session, prop: Option<&Prop>) -> Self {
        let tools = &s.tools;
        let mode = tools.mode();
        if !matches!(
            tools.tool(),
            ToolKind::Terrain | ToolKind::Walls | ToolKind::Doors | ToolKind::Props
        ) {
            return self;
        }
        self.hide_materials = !shows_materials(tools);
        let mut top = Vec::new();
        let mut bottom = Vec::new();
        if mode.uses_brush() {
            let size = tools.brush();
            bottom = vec![
                Field::label("−").action(
                    Command::BrushSmaller,
                    crate::tr!("Уменьшить кисть", "Smaller brush"),
                    false,
                ),
                Field::label(crate::tr_format!(
                    "{size} × {size} кл.",
                    "{size} × {size} cells"
                ))
                .wide(4.),
                Field::label("+").action(
                    Command::BrushBigger,
                    crate::tr!("Увеличить кисть", "Larger brush"),
                    false,
                ),
            ];
        }
        match mode {
            Mode::PropScatter => {
                for d in VegetationDensity::ALL {
                    top.push(
                        Field::label(d.name())
                            .wide(if d == VegetationDensity::VeryDense {
                                1.5
                            } else {
                                1.
                            })
                            .action(
                                Command::SetVegetationDensity(d),
                                crate::tr!("Плотность подлеска", "Undergrowth density"),
                                tools.vegetation_density == d,
                            ),
                    );
                }
            }
            Mode::PropPlace => {
                object_fields(s, prop, &mut top, &mut bottom);
            }
            _ if tools.tool() == ToolKind::Doors && tools.restore_opening => {
                top.push(Field::label(crate::tr!("Снять проём", "Remove opening")));
                bottom.push(Field::label(crate::tr!(
                    "Щелчок восстановит стену",
                    "Click to restore the wall"
                )));
            }
            _ if tools.tool() == ToolKind::Doors => {
                top.push(Field::label(crate::tr!(
                    "Направление проёма",
                    "Opening direction"
                )));
                geometry(s, &mut top, &mut bottom);
            }
            _ if s.building_walls() => {
                match mode {
                    Mode::WallCorridor => bottom
                        .push(Field::label(crate::tr!("Ширина, кл.", "Width, cells")).wide(2.6)),
                    Mode::WallRoom => (),
                    _ => top.push(Field::label(mode.name()).wide(5.)),
                }
                geometry(s, &mut top, &mut bottom);
            }
            Mode::TerrainBrush => top.push(Field::label(crate::tr!("Размер кисти", "Brush size"))),
            Mode::CutFloor => top.push(Field::label(crate::tr!("Вырезать проём", "Cut opening"))),
            _ => top.push(Field::label(mode.name())),
        }
        if bottom.is_empty() {
            bottom.push(Field::label(mode.hint()));
        }
        let y = self.tabs[0].y;
        self.settings_row(y, top);
        self.settings_row(y + self.tabs[0].h, bottom);
        self
    }
}
