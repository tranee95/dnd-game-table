//! The status line at the bottom of the GM window.

use table_core::edit::Tool;

// These files were cut from `table.rs` and share its imports and constants.
#[allow(clippy::wildcard_imports)]
use super::*;

#[derive(Component)]
pub(super) struct GmStatus;

#[allow(clippy::too_many_arguments)]
pub(super) fn update_gm_status(
    gm_view: Res<GmView>,
    table: Res<Table>,
    screen: Res<Screen>,
    mut fresh: Local<u8>,
    mut last_cell: Local<Option<CellPos>>,
    pack: Option<Res<Pack>>,
    mut status: Query<(&mut Text2d, &mut Transform, &mut Anchor), With<GmStatus>>,
    gm_window: Query<&Window, With<PrimaryWindow>>,
) {
    let Ok(window) = gm_window.single() else {
        return;
    };
    let Ok((mut text, mut transform, mut anchor)) = status.single_mut() else {
        return;
    };
    let bar = editor_layout(window).status;
    let corner = Vec3::new(
        bar.x + 12.0 - window.width() / 2.0,
        window.height() / 2.0 - (bar.y + bar.h / 2.0),
        rulers::Z_RULERS + 0.2,
    );
    if transform.translation != corner {
        transform.translation = corner;
    }
    if *anchor != Anchor::CENTER_LEFT {
        *anchor = Anchor::CENTER_LEFT;
    }
    // Text drawn while the map was hidden may not show: write it again for a few frames
    // after the map comes back.
    if screen.is_changed() && *screen == Screen::Edit {
        *fresh = 3;
    }
    let cell = window
        .cursor_position()
        .and_then(|c| gm_map_view(window, &gm_view).cell_at(c.x, c.y, table.session.scene.grid()));
    if !table.is_changed() && *fresh == 0 && *last_cell == cell {
        return;
    }
    *last_cell = cell;
    *fresh = fresh.saturating_sub(1);
    let v = &table.session.viewport;
    let screen = v.screen();
    let monitor = match table.monitor {
        TableMonitor::Separate(_) => format!(
            "стол: «{}» {}×{}",
            table.monitor_name, screen.width_px, screen.height_px
        ),
        TableMonitor::OnlyOne(_) => "один монитор: Win+P → «Расширить»".to_owned(),
        TableMonitor::NotFound => "мониторы не найдены".to_owned(),
    };
    let grid = table.session.scene.grid();
    let shown = v.shown(grid);
    let ambient = match table.session.scene.ambient {
        LightLevel::Dark => "темнота",
        LightLevel::Dim => "сумерки",
        LightLevel::Bright => "день",
    };
    let left_button = if let Some(target) = table.session.route_unreachable {
        format!(
            "Нет пути к {} · {} фт · Esc — очистить",
            cell_name(target),
            table.session.route_feet()
        )
    } else if table.session.route.is_empty() {
        table.session.save_note.as_ref().map_or_else(
            || format!("Левая кнопка — {}", left_button(&table, pack.as_deref())),
            |note| format!("Не удалось сохранить: {note}"),
        )
    } else {
        let cells = table.session.route_length();
        format!(
            "Маршрут: {cells} кл. · {} фт · Esc — очистить",
            table.session.route_feet()
        )
    };
    // A narrow window drops the less needed parts instead of running past its edge.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fits = ((bar.w - 24.0) / (GM_STATUS_FONT * 0.6)).max(20.0) as usize;
    // Shown in this order; dropped in `drop_order` first.
    let parts = [
        cell.map_or_else(|| "—".to_owned(), |c| format!("клетка {}", cell_name(c))),
        left_button,
        table.session.scene.name.clone(),
        format!("свет: {ambient}"),
        format!(
            "стол {}×{} из {}×{}",
            shown.cols,
            shown.rows,
            grid.cols(),
            grid.rows()
        ),
        format!("поворот {}°", u32::from(v.turn()) * 90),
        format!("клетка {} px", v.calibration().cell_px()),
        monitor,
    ];
    // Notes on the curtain and a failed save come first, the rest fits after them.
    let mut notes: Vec<String> = Vec::new();
    if let Some(note) = table.session.curtain.note() {
        notes.push(note.to_owned());
    }
    if let Some(note) = &table.session.save_note {
        notes.push(format!("Не удалось сохранить: {note}"));
    }
    let lead: usize = notes.iter().map(|n| n.chars().count() + 3).sum();
    notes.push(fit_parts(
        &parts,
        &[6, 5, 4, 3, 7, 2],
        fits.saturating_sub(lead),
    ));
    text.0 = notes.join(" · ");
}

/// What the left button does now, for the status line.
pub(super) fn left_button(table: &Table, pack: Option<&Pack>) -> String {
    let prop_name = || {
        pack.and_then(|p| p.def.props.get(table.session.prop))
            .map_or_else(String::new, |p| p.name.clone())
    };
    let mode = table.session.tools.mode();
    let size = if mode.uses_brush() {
        format!(", кисть {}", table.session.tools.brush())
    } else {
        String::new()
    };
    let what = match mode.spec().action {
        ModeAction::ScatterProps => format!(
            "растительность · плотность {}",
            table.session.tools.vegetation_density.name().to_lowercase()
        ),
        ModeAction::PlaceProp => format!("ставит «{}»", prop_name()),
        ModeAction::PlaceEffect | ModeAction::PlaceLight => match table.session.placing {
            Some(Placing::Effect(kind)) => format!("ставит «{}»", kind.name()),
            _ => mode.name().to_lowercase(),
        },
        ModeAction::Select if table.session.carried_object().is_some() => {
            "ставит объект · R/колесо — поворот · Esc — отмена".to_owned()
        }
        ModeAction::Select if table.session.carrying.is_some() => {
            "ставит взятое в клетку (Esc — оставить)".to_owned()
        }
        ModeAction::CastSpell => table
            .session
            .armed_spell
            .map(|a| a.status())
            .unwrap_or_default(),
        ModeAction::Wall(Tool::Line) => {
            "линия по точкам (правая кнопка или Esc — конец)".to_owned()
        }
        ModeAction::FogBrush | ModeAction::FogRoom => {
            format!("{}, с Shift скрывает", mode.name().to_lowercase())
        }
        _ => mode.name().to_lowercase(),
    };
    format!("{}: {what}{size}", table.session.tools.tool().name())
}

/// The parts joined with dots, leaving out parts in `drop_order` until the line fits in
/// `fits` letters.
pub(super) fn fit_parts(parts: &[String], drop_order: &[usize], fits: usize) -> String {
    let mut keep = vec![true; parts.len()];
    let kept = |keep: &[bool]| -> Vec<&str> {
        parts
            .iter()
            .zip(keep)
            .filter(|(_, k)| **k)
            .map(|(p, _)| p.as_str())
            .collect()
    };
    for &drop in drop_order {
        if kept(&keep).join(" · ").chars().count() <= fits {
            break;
        }
        keep[drop] = false;
    }
    kept(&keep).join(" · ")
}
