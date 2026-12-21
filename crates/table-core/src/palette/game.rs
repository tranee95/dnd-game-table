//! Game tool settings and scrollable floor lists share the minimap and hit targets.
use super::{PAD, PaletteItem, PaletteLayout, Picture, Rect, building::Field};
use crate::{
    game_tools::GameAction as A,
    grid::CellPos,
    layout::cell_name,
    menu::{Command as C, MenuInfo, Placing},
    particles::Look,
    session::Session,
    spells::{Burst, Reach, SPELLS, Shape},
    tools::ToolKind,
};

#[must_use]
pub fn spells(info: &MenuInfo) -> Vec<PaletteItem> {
    SPELLS
        .iter()
        .enumerate()
        .map(|(i, spell)| {
            let look = match spell.burst {
                Burst::Fire => Look::Flame,
                Burst::Frost => Look::Frost,
                Burst::Lightning => Look::Bolt,
                Burst::Radiant => Look::Spark,
                Burst::Wind => Look::Leaf,
                Burst::None => Look::Puff,
                Burst::Thunder | Burst::Force => Look::Ring,
            };
            PaletteItem {
                key: format!("spell:{i}"),
                name: spell.display_name().into(),
                group: spell.shape.name().into(),
                picture: Picture::Effect(look),
                cells: None,
                commands: vec![C::ArmSpell(i)],
                active: info.placing == Some(Placing::Spell(i)),
            }
        })
        .collect()
}

fn button(text: impl Into<String>, cmd: C) -> Field {
    let label = text.into();
    Field::label(&label).action(cmd, &label, false)
}

fn brush(s: &Session) -> Vec<Field> {
    let n = s.tools.brush();
    vec![
        button("−", C::BrushSmaller),
        Field::label(crate::tr_format!(
            "Кисть · {n} × {n} кл.",
            "Brush · {n} × {n} cells"
        ))
        .wide(4.),
        button("+", C::BrushBigger),
    ]
}

fn center(title: String, cell: CellPos) -> Field {
    let name = format!("{} · {title}", cell_name(cell));
    let hint = crate::tr_format!("Перейти к {name}", "Go to {name}");
    Field::label(name).action(C::CenterGmOn(cell), &hint, false)
}

fn effect_header(s: &Session, count: usize) -> Vec<Field> {
    let first = if s.tools.tool() == ToolKind::Light {
        Field::label(if s.tools.on_map || !s.tools.mode().uses_brush() {
            crate::tr!("Источники света", "Light sources")
        } else {
            s.tools.mode().name()
        })
    } else {
        Field::label(crate::tr!("Эффекты окружения", "Environment effects"))
    };
    let list = if s.tools.on_map {
        crate::tr!("К палитре", "Back to palette").into()
    } else {
        crate::tr_format!("На карте · {count}", "On map · {count}")
    };
    vec![
        first.wide(1.65),
        button(list, C::Game(A::List(!s.tools.on_map))),
    ]
}

fn spell_fields(s: &Session) -> (Vec<Field>, Vec<Field>) {
    let Some(armed) = s.armed_spell else {
        return (
            vec![Field::label(crate::tr!(
                "Снять одно заклинание",
                "Dismiss one spell"
            ))],
            vec![Field::label(crate::tr!(
                "Укажите клетку на карте",
                "Choose a cell on the map"
            ))],
        );
    };
    let spell = SPELLS[armed.spell].display_name();
    let ft = armed.shape.size_ft();
    let size = crate::tr_format!("{} {ft} фт", "{} {ft} ft", armed.shape.name());
    let mut top = vec![
        Field::label(spell).wide(4.3),
        button("−", C::BrushSmaller),
        Field::label(size).wide(4.3),
        button("+", C::BrushBigger),
    ];
    let reach = match armed.reach {
        Reach::Sight => crate::tr!("По прямой", "Line of sight"),
        _ => armed.reach.name(),
    };
    let mut bottom = vec![
        Field::label(format!("{reach} · R"))
            .action(C::TurnProp, armed.reach.name(), false)
            .wide(5.),
    ];
    if let Shape::Cylinder { height_ft, .. } = armed.shape {
        bottom.extend([
            button("−", C::Game(A::Height(false))),
            Field::label(crate::tr_format!("Выс. {height_ft:+}", "Ht. {height_ft:+}")).wide(2.35),
            button("+", C::Game(A::Height(true))),
        ]);
    } else {
        bottom.push(
            Field::label(if armed.shape.aimed() {
                crate::tr!("Начало → цель", "Origin → target")
            } else {
                crate::tr!("Укажите центр", "Choose center")
            })
            .wide(4.),
        );
    }
    top[2].hint = crate::spells::describe(armed.shape, armed.reach);
    (top, bottom)
}

impl PaletteLayout {
    /// A list replaces the catalog. Its own offset leaves the palette search and scroll untouched.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    pub(super) fn rows(
        &mut self,
        start: f32,
        end: f32,
        offset: usize,
        total: usize,
        mut row: impl FnMut(usize) -> Vec<Field>,
    ) {
        let step = self.tabs[0].h + 2.;
        let slots = ((end - start) / step).floor() as usize;
        if slots == 0 {
            return;
        }
        if total == 0 {
            self.settings_row(
                start,
                vec![Field::label(crate::tr!(
                    "На этом этаже список пуст",
                    "Nothing on this floor"
                ))],
            );
            return;
        }
        let page = if total > slots && slots > 1 {
            slots - 1
        } else {
            slots
        };
        let max = total.saturating_sub(page);
        self.list_max = max;
        let first = offset.min(max);
        for (n, i) in (first..total).take(page).enumerate() {
            self.settings_row(start + n as f32 * step, row(i));
        }
        if max > 0 && slots > 1 {
            self.settings_row(
                start + page as f32 * step,
                vec![
                    button("‹", C::Game(A::Scroll(first.saturating_sub(page)))),
                    Field::label(format!("{}–{} / {total}", first + 1, first + page)).wide(3.),
                    button("›", C::Game(A::Scroll((first + page).min(max)))),
                ],
            );
        }
    }

    pub(crate) fn fog_footer(&self, panel: Rect) -> Rect {
        let step = self.tabs[0].h;
        Rect {
            x: self.tiles_area.x,
            y: panel.y + panel.h - PAD - step,
            w: self.tiles_area.w,
            h: step - 2.,
        }
    }

    fn fog_rows(&mut self, s: &Session, panel: Rect, offset: usize) {
        let scene = &s.scene;
        let fog = scene.fog();
        let areas = fog.areas();
        let start = self.tabs[0].y;
        let step = self.tabs[0].h;
        let title = if s.curtain.is_closed() {
            crate::tr!("Под шторкой", "Curtain closed")
        } else {
            crate::tr!("Области этажа", "Floor areas")
        };
        self.settings_row(
            start,
            vec![
                Field::label(title).wide(2.15),
                Field::label(crate::tr!("Открыто", "Open")).wide(1.04),
                Field::label("").wide(1.12),
            ],
        );
        let footer = self.fog_footer(panel).y;
        self.rows(start + step, footer - 5., offset, areas.len(), |i| {
            let a = &areas[i];
            let count = a
                .cells
                .iter()
                .filter(|&&p| fog.is_revealed(scene.grid(), p))
                .count();
            let all = count == a.cells.len();
            let action = if all {
                crate::tr!("Скрыть", "Hide")
            } else {
                crate::tr!("Показать", "Reveal")
            };
            let name = if i < 3 {
                format!("{} · {}", i + 1, a.name)
            } else {
                a.name.clone()
            };
            vec![
                Field::label(name).wide(2.15),
                Field::label(format!("{count}/{}", a.cells.len())).wide(1.04),
                Field::label(action)
                    .action(C::ToggleArea(a.id), &a.name, all)
                    .wide(1.12),
            ]
        });
        self.settings_row(
            footer,
            vec![
                button(
                    crate::tr!("Открыть этаж…", "Reveal floor…"),
                    C::Game(A::AskFog(true)),
                ),
                button(
                    crate::tr!("Скрыть этаж…", "Hide floor…"),
                    C::Game(A::AskFog(false)),
                ),
            ],
        );
    }

    fn effect_rows(&mut self, s: &Session, bottom: f32, offset: usize) {
        let lights = s.tools.tool() == ToolKind::Light;
        let items: Vec<_> = s
            .scene
            .effects()
            .iter()
            .filter(|e| e.kind.light(e.pos).is_some() == lights)
            .collect();
        let start = self.tabs[0].y;
        let y = start + self.tabs[0].h;
        let sources = if lights { s.scene.lights() } else { &[] };
        let count = items.len() + sources.len();
        self.settings_row(start, effect_header(s, count));
        if s.tools.on_map {
            self.rows(y + 4., bottom, offset, count, |i| {
                let Some(e) = items.get(i) else {
                    let light = sources[i - items.len()];
                    return vec![
                        center(crate::game_tools::light_name(light.id), light.source.pos).wide(3.4),
                        button(
                            crate::tr!("Перенести", "Move"),
                            C::Game(A::MoveLight(light.id)),
                        )
                        .wide(1.85),
                        button(
                            crate::tr!("Убрать", "Remove"),
                            C::Game(A::RemoveLight(light.id)),
                        )
                        .wide(1.3),
                    ];
                };
                let angle = u16::from(e.rotation.quarter_turns()) * 90;
                vec![
                    center(e.kind.name().into(), e.pos).wide(2.4),
                    Field::label(format!("{angle}°")).action(
                        C::Game(A::Turn(e.id, true)),
                        crate::tr!("Повернуть", "Rotate"),
                        false,
                    ),
                    button(crate::tr!("Перенести", "Move"), C::Game(A::Move(e.id))).wide(1.85),
                    button(crate::tr!("Убрать", "Remove"), C::Game(A::Remove(e.id))).wide(1.3),
                ]
            });
        } else if s.tools.mode().uses_brush() {
            self.settings_row(y, brush(s));
        } else {
            let kind = if lights { s.light_effect } else { s.effect };
            let mut source = Field::label(kind.name());
            if let Some(l) = kind.light(CellPos::new(0, 0)) {
                let (b, d) = (l.bright_ft, l.bright_ft + l.dim_ft);
                source.hint = crate::tr_format!(
                    "Яркий свет до {b} фт, полутьма до {d} фт",
                    "Bright to {b} ft, dim to {d} ft"
                );
                source.text = crate::tr_format!(
                    "{} · свет {b} / {d} фт",
                    "{} · light {b} / {d} ft",
                    kind.name()
                );
            }
            let angle = u16::from(s.effect_turns()) * 90;
            self.settings_row(
                y,
                vec![
                    source.wide(2.25),
                    button(format!("↻ {angle}° · R"), C::TurnProp),
                ],
            );
        }
    }

    #[must_use]
    pub fn with_game(self, s: &Session, panel: Rect, offset: usize) -> Self {
        self.with_game_pack(s, panel, offset, None)
    }

    #[must_use]
    pub fn with_game_pack(
        mut self,
        s: &Session,
        panel: Rect,
        offset: usize,
        pack: Option<&crate::pack::TexturePack>,
    ) -> Self {
        let y = self.tabs[0].y;
        let bottom = panel.y + panel.h - PAD;
        self.hide_materials = !super::building::shows_materials(&s.tools);
        match s.tools.tool() {
            ToolKind::Select => self.quick(s, panel, offset, pack),
            ToolKind::Fog => self.fog_rows(s, panel, offset),
            ToolKind::Light | ToolKind::Effects => self.effect_rows(s, bottom, offset),
            ToolKind::Spells if s.tools.on_map => {
                self.settings_row(
                    y,
                    vec![
                        button(crate::tr!("К каталогу", "Catalog"), C::Game(A::List(false))),
                        Field::label(crate::tr!("Действующие заклинания", "Active spells"))
                            .wide(2.),
                    ],
                );
                self.rows(
                    y + self.tabs[0].h + 4.,
                    bottom,
                    offset,
                    s.spells.len(),
                    |i| {
                        let cast = &s.spells[i];
                        let name = SPELLS
                            .get(cast.spell)
                            .map_or("?", crate::spells::Spell::display_name);
                        let title = cast
                            .cells
                            .first()
                            .map_or_else(|| Field::label(name), |p| center(name.into(), *p));
                        vec![
                            title.wide(3.),
                            button(
                                crate::tr!("Снять", "Dismiss"),
                                C::Game(A::RemoveCast(cast.into())),
                            ),
                        ]
                    },
                );
            }
            ToolKind::Spells => {
                let (a, b) = spell_fields(s);
                self.settings_row(y, a);
                self.settings_row(y + self.tabs[0].h, b);
            }
            _ => (),
        }
        self
    }
}
