//! Stable rows keep the map in place while the selected section changes.
use super::{Command, Face, MenuInfo, Mode, RibbonButton, ToolKind, button_width, ribbon};
use crate::screens::back_label;
use crate::toolbar::menu_titles;
use crate::toolbar::{BAR_HEIGHT, BAR_SPACING, BarLayout, Rect, label_width};

pub const ROW_STEP: f32 = 36.;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RibbonRow {
    Quick,
    Sections,
    Actions,
}

impl RibbonButton {
    #[must_use]
    pub fn row(&self) -> RibbonRow {
        match self.command {
            Some(Command::SetToolKind(ToolKind::Doors)) => RibbonRow::Actions,
            Some(Command::SetToolKind(_)) => RibbonRow::Sections,
            Some(
                Command::SetMode(Mode::Select | Mode::Hand | Mode::Pointer | Mode::Route)
                | Command::ToggleGrid
                | Command::ToggleTableFrame
                | Command::ToggleCurtain
                | Command::TurnClockwise
                | Command::TurnCounterclockwise,
            ) => RibbonRow::Quick,
            _ => RibbonRow::Actions,
        }
    }

    /// Visible name next to the icon. The full explanation stays in the tooltip.
    #[must_use]
    pub fn label(&self) -> Option<&'static str> {
        Self::command_label(self.command?)
    }

    pub(crate) fn command_label(command: Command) -> Option<&'static str> {
        match command {
            Command::SetToolKind(t) => Some(match t {
                ToolKind::Terrain => crate::tr!("Поверхности", "Surfaces"),
                ToolKind::Walls => crate::tr!("Стены и проёмы", "Walls and openings"),
                ToolKind::Props => crate::tr!("Объекты и растительность", "Objects and vegetation"),
                ToolKind::Effects => crate::tr!("Эффекты окружения", "Environment effects"),
                ToolKind::Doors => crate::tr!("Двери и окна", "Doors and windows"),
                _ => t.name(),
            }),
            Command::Construction(crate::construction::WallControl::Mode(
                Mode::WoodRail | Mode::IronRail | Mode::StoneRail,
            )) => Some(crate::tr!("Перила", "Railings")),
            Command::Construction(crate::construction::WallControl::Mode(_)) => {
                Some(crate::tr!("Стены", "Walls"))
            }
            Command::Construction(crate::construction::WallControl::Restore) => {
                Some(crate::tr!("Снять проём", "Remove opening"))
            }
            Command::SetMode(Mode::WallFreehand) => Some(crate::tr!("От руки", "Freehand")),
            Command::SetMode(Mode::WallLine) => Some(crate::tr!("По точкам", "Polyline")),
            Command::SetMode(Mode::WoodRail) => Some(crate::tr!("Деревянные", "Wood")),
            Command::SetMode(Mode::IronRail) => Some(crate::tr!("Кованые", "Iron")),
            Command::SetMode(Mode::StoneRail) => Some(crate::tr!("Каменные", "Stone")),
            Command::SetMode(Mode::CutFloor) => Some(crate::tr!("Вырезать проём", "Cut opening")),
            Command::SetMode(Mode::TerrainErase) => {
                Some(crate::tr!("Стереть покрытие", "Erase surface"))
            }
            Command::SetMode(Mode::PropPlace) => {
                Some(crate::tr!("Поставить объект", "Place object"))
            }

            Command::ToggleGrid => Some(crate::tr!("Сетка", "Grid")),
            Command::ClearRoute => Some(crate::tr!("Очистить маршрут", "Clear route")),
            Command::Game(crate::game_tools::GameAction::FogHide(false)) => {
                Some(crate::tr!("Показать", "Reveal"))
            }
            Command::Game(crate::game_tools::GameAction::FogHide(true)) => {
                Some(crate::tr!("Скрыть", "Hide"))
            }
            Command::SetMode(Mode::FogBrush) => Some(crate::tr!("Кисть", "Brush")),
            Command::SetMode(Mode::FogRoom) => Some(crate::tr!("Комната", "Room")),
            Command::SetMode(m) => Some(m.name()),
            Command::ClearSpells => Some(crate::tr!("Убрать все", "Clear all")),
            Command::RevealAll => Some(crate::tr!("Открыть всё", "Reveal all")),
            Command::HideAll => Some(crate::tr!("Скрыть всё", "Hide all")),
            _ => None,
        }
    }

    #[must_use]
    pub fn show_icon(&self, width: f32) -> bool {
        matches!(self.face, Face::Icon(_))
            && self
                .label()
                .is_none_or(|label| width >= label_width(label, 12.) + 15.)
    }
}

#[must_use]
pub fn ribbon_layout(buttons: &[RibbonButton], left: f32, top: f32, max_width: f32) -> BarLayout {
    let mut rects = vec![
        Rect {
            x: left,
            y: top,
            w: 0.,
            h: 0.
        };
        buttons.len()
    ];
    let mut y = top;
    for row in [RibbonRow::Quick, RibbonRow::Sections, RibbonRow::Actions] {
        let indices: Vec<_> = buttons
            .iter()
            .enumerate()
            .filter_map(|(i, b)| (b.row() == row).then_some(i))
            .collect();
        if indices.is_empty() {
            y += ROW_STEP;
            continue;
        }
        let mut widths: Vec<_> = indices
            .iter()
            .map(|&i| {
                let b = &buttons[i];
                if max_width < 560. && b.command == Some(Command::NextLight) {
                    return 112.;
                }
                let railing = matches!(
                    b.command,
                    Some(Command::SetMode(
                        Mode::WoodRail | Mode::IronRail | Mode::StoneRail
                    ))
                );
                let group = row == RibbonRow::Actions && b.group && max_width >= 580.;
                if max_width < 820. && matches!(b.face, Face::Icon(_)) && !railing && !group {
                    return 30.;
                }
                if max_width < 560.
                    && matches!(
                        b.command,
                        Some(Command::ToggleCurtain | Command::ToggleTableFrame)
                    )
                {
                    return 68.;
                }
                b.label().map_or_else(
                    || button_width(&b.face),
                    |label| label_width(label, 12.) - 6.,
                )
            })
            .collect();
        #[allow(clippy::cast_precision_loss)]
        let count = indices.len() as f32;
        let free = max_width - widths.iter().sum::<f32>() - BAR_SPACING * (count - 1.);
        let bonus = if max_width < 820. {
            0.
        } else if row == RibbonRow::Sections {
            ((free - 1.) / count).floor().clamp(0., 55.)
        } else if free >= count * 24. + 160. {
            24.
        } else {
            0.
        };
        for (width, &i) in widths.iter_mut().zip(&indices) {
            if buttons[i].label().is_some() {
                *width += bonus;
            }
        }
        let mut groups = vec![false; indices.len()];
        if row == RibbonRow::Actions && indices.len() > 3 && buttons[indices[0]].group {
            groups[3] = true;
        }
        let line = BarLayout::place(&widths, &groups, left, y, max_width);
        let mut shift = 0.;
        for (j, &i) in indices.iter().enumerate() {
            let mut r = line.rect(j);
            if buttons[i].command == Some(Command::ToggleGrid) && line.height() <= BAR_HEIGHT {
                let end = line.rect(indices.len() - 1);
                shift = (left + max_width - end.x - end.w).max(0.);
            }
            r.x += shift;
            rects[i] = r;
        }
        y += line.height().max(BAR_HEIGHT) + ROW_STEP - BAR_HEIGHT;
    }
    BarLayout::from_rects(rects, top)
}

pub const FONT: f32 = 15.;
pub const GM_MARGIN: f32 = 16.;
/// Space between the menu bar and the buttons, and under the buttons.
pub const ROW_GAP: f32 = 3.0;
pub const CONTEXT_HEIGHT: f32 = 32.0;

/// Where the menu titles and the buttons lie in a GM window this wide. The first place of
/// the menu row is the way back, the menu titles follow it.
#[must_use]
pub fn bars(window_width: f32, buttons: &[RibbonButton]) -> (BarLayout, BarLayout) {
    let max = (window_width - 2.0 * GM_MARGIN).max(1.0);
    let titles: Vec<f32> = std::iter::once(back_label())
        .chain(menu_titles())
        .map(|t| label_width(t, FONT))
        .collect();
    let menus = BarLayout::place(&titles, &[], GM_MARGIN, ROW_GAP, max);
    let tools = ribbon_layout(buttons, GM_MARGIN, 3. * ROW_GAP + menus.height(), max);
    (menus, tools)
}

/// The bottom of the ribbon: the rulers, the map and the panel start here. It is the same
/// whichever tool is in hand, so the map never jumps when the ribbon changes.
#[must_use]
pub fn bars_bottom(window_width: f32) -> f32 {
    use crate::preferences::{Language, language};
    thread_local! { static LAST: std::cell::Cell<Option<(u32,Language,f32)>> = const {std::cell::Cell::new(None)}; }
    let lang = language();
    if let Some((width, old_lang, bottom)) = LAST.get()
        && width == window_width.to_bits()
        && old_lang == lang
    {
        return bottom;
    }
    let mut highest = 0.0_f32;
    let mut menus_height = 0.0;
    for tool in ToolKind::ALL {
        for &mode in tool.modes() {
            let mut info = MenuInfo {
                ambient: match lang {
                    Language::Russian => crate::light::LightLevel::Dim,
                    Language::English => crate::light::LightLevel::Bright,
                },
                ..MenuInfo::default()
            };
            info.tools.set_mode(mode);
            let (menus, tools) = bars(window_width, &ribbon(&info));
            menus_height = menus.height();
            highest = highest.max(tools.height());
        }
    }
    let bottom = 4. * ROW_GAP + menus_height + highest;
    LAST.set(Some((window_width.to_bits(), lang, bottom)));
    bottom
}

/// Wall/terrain gestures share the action row with mode buttons.
#[must_use]
pub fn action_end(buttons: &[RibbonButton], tools: &BarLayout) -> f32 {
    buttons
        .iter()
        .enumerate()
        .filter(|(_, b)| b.row() == RibbonRow::Actions)
        .map(|(i, _)| {
            let r = tools.rect(i);
            r.x + r.w + 8.
        })
        .fold(GM_MARGIN, f32::max)
}

#[must_use]
pub fn wall_buttons(
    session: &crate::session::Session,
    width: f32,
    start: f32,
) -> Vec<crate::construction::WallButton> {
    if width >= crate::layout::SIDE_WIDTH + crate::layout::MIN_MAP_WIDTH
        || !(session.building_walls()
            || session.tools.tool() == ToolKind::Doors && !session.tools.restore_opening)
    {
        return Vec::new();
    }
    let mut controls = session.wall_controls(f32::MAX, bars_bottom(width) - CONTEXT_HEIGHT - 2.);
    controls.retain(|b| {
        !matches!(
            b.action,
            crate::construction::WallControl::Mode(_) | crate::construction::WallControl::Restore
        )
    });
    let total = controls.iter().map(|b| b.rect.w + 3.).sum::<f32>();
    let scale = ((width - start - GM_MARGIN).max(1.) / total.max(1.)).min(1.);
    let mut x = start;
    for b in &mut controls {
        b.rect.x = x;
        b.rect.w *= scale;
        x += b.rect.w + 3. * scale;
    }
    controls
}
