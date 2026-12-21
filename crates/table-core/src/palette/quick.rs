//! The four quick tools keep the minimap and the previous section's choices.
use super::{PAD, PaletteLayout, Rect, building::Field};
use crate::{
    game_tools::GameAction as A,
    grid::CellPos,
    layout::cell_name,
    menu::Command as C,
    pack::TexturePack,
    session::{Carry, Session},
    tools::Mode,
};

fn button(text: impl Into<String>, action: C) -> Field {
    let text = text.into();
    Field::label(&text).action(action, &text, false)
}

impl PaletteLayout {
    pub(super) fn quick(
        &mut self,
        s: &Session,
        panel: Rect,
        offset: usize,
        pack: Option<&TexturePack>,
    ) {
        let mode = s.tools.mode();
        let start = self.tabs[0].y;
        let step = self.tabs[0].h;
        let bottom = panel.y + panel.h - PAD;
        let back = s.tools.quick_action(C::SetMode(mode));
        let name = if let C::SetToolKind(section) = back {
            section.name()
        } else {
            ""
        };
        self.settings_row(
            start,
            vec![
                Field::label(mode.name()),
                button(format!("← {name}"), back).wide(1.6),
            ],
        );
        let y = start + step;
        match mode {
            Mode::Hand => {
                self.settings_row(
                    y,
                    vec![
                        button("−", C::ZoomOut),
                        button(crate::tr!("Вписать карту", "Fit map"), C::ZoomFit).wide(3.),
                        button("+", C::ZoomIn),
                    ],
                );
                self.settings_row(
                    y + step,
                    vec![Field::label(crate::tr!(
                        "ЛКМ — двигать · колесо — масштаб",
                        "Drag to pan · scroll to zoom"
                    ))],
                );
                self.settings_row(
                    y + step * 2.,
                    vec![
                        button(crate::tr!("Сетка · G", "Grid · G"), C::ToggleGrid),
                        button(
                            crate::tr!("Рамка стола", "Table frame"),
                            C::ToggleTableFrame,
                        ),
                    ],
                );
            }
            Mode::Pointer => {
                let status = if s.curtain.is_closed() {
                    crate::tr!("Шторка закрыта", "Curtain closed")
                } else if s.table_floor() != s.scene.active_floor() {
                    crate::tr!("На столе другой этаж", "Different player floor")
                } else {
                    crate::tr!(
                        "Только открытые клетки в кадре",
                        "Revealed cells in frame only"
                    )
                };
                self.settings_row(y, vec![Field::label(status)]);
                self.settings_row(
                    y + step,
                    vec![Field::label(crate::tr!(
                        "Голубое кольцо · 2 секунды",
                        "Blue ring · 2 seconds"
                    ))],
                );
                let floor = s
                    .scene
                    .floors()
                    .nth(s.table_floor())
                    .map_or("", |f| f.name.as_str());
                self.settings_row(
                    y + 2. * step,
                    vec![Field::label(crate::tr_format!(
                        "Стол · {floor}",
                        "Table · {floor}"
                    ))],
                );
            }
            Mode::Route => self.route_rows(s, y, bottom, offset),
            Mode::Select => self.pick(s, y, bottom, offset, pack),
            _ => (),
        }
    }

    fn route_rows(&mut self, s: &Session, y: f32, bottom: f32, offset: usize) {
        let step = self.tabs[0].h;
        let count = s.route_ends.len();
        let ft = s.route_feet();
        let undo = crate::tr!("Убрать точку", "Undo point");
        self.settings_row(
            y,
            vec![
                Field::label(crate::tr_format!(
                    "Точек {count} · {ft} фт",
                    "{count} points · {ft} ft"
                )),
                if count > 0 {
                    button(undo, C::Game(A::UndoPoint))
                } else {
                    Field::label(undo)
                },
            ],
        );
        if count == 0 {
            self.settings_row(
                y + step,
                vec![Field::label(crate::tr!(
                    "Укажите начало пути",
                    "Choose a starting point"
                ))],
            );
            self.settings_row(
                y + step * 2.,
                vec![Field::label(crate::tr!(
                    "ПКМ на лестнице — продолжить",
                    "Right click stairs to continue"
                ))],
            );
        } else {
            self.rows(y + step, bottom, offset, count, |i| {
                let index = s.route_ends[count - i - 1] - 1;
                let p = s.route[index];
                let measure = s.measures[index];
                let floor = s
                    .scene
                    .floors()
                    .nth(measure.floor)
                    .map_or("", |f| f.name.as_str());
                let title = format!("{} · {} · {floor}", count - i, cell_name(p));
                let target = if s.scene.active_floor() == measure.floor {
                    button(title, C::CenterGmOn(p))
                } else {
                    Field::label(title)
                };
                vec![
                    target.wide(2.3),
                    Field::label(crate::tr_format!("{} фт", "{} ft", measure.feet)),
                ]
            });
        }
    }
    fn pick(
        &mut self,
        s: &Session,
        y: f32,
        bottom: f32,
        offset: usize,
        pack: Option<&TexturePack>,
    ) {
        let prop_name = |id: &str| {
            pack.and_then(|p| p.prop(id))
                .map_or_else(|| id.to_owned(), |p| p.display_name().to_owned())
        };
        let step = self.tabs[0].h;
        let scene = &s.scene;
        if let Some(carry) = s.carrying {
            let cancel = button(
                crate::tr!("Отмена · Esc", "Cancel · Esc"),
                C::SetMode(Mode::Select),
            );
            if let Some(obj) = s.carried_object_at(CellPos::new(0, 0)) {
                let (w, h) = obj.footprint();
                let angle = u16::from(obj.rotation.quarter_turns()) * 90;
                self.settings_row(
                    y,
                    vec![Field::label(format!(
                        "{} · {w} × {h} · {angle}°",
                        prop_name(&obj.prop)
                    ))],
                );
                self.settings_row(
                    y + step,
                    vec![
                        button(crate::tr!("Влево", "Left"), C::Game(A::TurnSelectionLeft)),
                        button(crate::tr!("Вправо", "Right"), C::TurnProp),
                        cancel,
                    ],
                );
            } else if let Carry::Light(id) = carry {
                self.settings_row(
                    y,
                    vec![Field::label(crate::game_tools::light_name(id)), cancel],
                );
            } else if let Carry::Effect(id) = carry
                && let Some(e) = scene.effects().iter().find(|e| e.id == id)
            {
                self.settings_row(
                    y,
                    vec![
                        Field::label(format!("{} · {}", e.kind.name(), cell_name(e.pos))),
                        cancel,
                    ],
                );
            }
            self.settings_row(
                y + step * 2.,
                vec![Field::label(crate::tr!(
                    "Укажите новое место на карте",
                    "Click a new location on the map"
                ))],
            );
            return;
        }
        let objects = scene.objects();
        let effects = scene.effects();
        self.settings_row(
            y,
            vec![Field::label(crate::tr!(
                "Выберите, что перенести",
                "Select an item to move"
            ))],
        );
        self.rows(
            y + step,
            bottom,
            offset,
            objects.len() + effects.len() + scene.lights().len(),
            |i| {
                let (p, name, cmd) = if let Some(o) = objects.get(i) {
                    (o.pos, prop_name(&o.prop), C::Game(A::Pick(o.id)))
                } else if let Some(e) = effects.get(i - objects.len()) {
                    (e.pos, e.kind.name().into(), C::Game(A::Move(e.id)))
                } else {
                    let light = scene.lights()[i - objects.len() - effects.len()];
                    (
                        light.source.pos,
                        crate::game_tools::light_name(light.id),
                        C::Game(A::MoveLight(light.id)),
                    )
                };
                vec![
                    button(cell_name(p), C::CenterGmOn(p)),
                    button(name, cmd).wide(3.),
                ]
            },
        );
    }
}
