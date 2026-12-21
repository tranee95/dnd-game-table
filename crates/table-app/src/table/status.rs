//! The status line at the bottom of the GM window.

use table_core::edit::Tool;

// These files were cut from `table.rs` and share its imports and constants.
#[allow(clippy::wildcard_imports)]
use super::*;

#[derive(Component)]
pub(super) struct GmStatus;

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(super) fn update_gm_status(
    menu: Res<gm_menu::GmMenu>,
    gm_view: Res<GmView>,
    table: Res<Table>,
    screen: Res<Screen>,
    mut fresh: Local<u8>,
    mut last_cell: Local<Option<CellPos>>,
    mut last_width: Local<u32>,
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
        window.height() / 2.0 - (bar.y + table_core::layout::STATUS_LINE_HEIGHT / 2.0),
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
        .filter(|_| !menu.blocks_mouse())
        .and_then(|c| gm_map_view(window, &gm_view).cell_at(c.x, c.y, table.session.scene.grid()));
    if !table.is_changed() && *fresh == 0 && *last_cell == cell && *last_width == bar.w.to_bits() {
        return;
    }
    *last_cell = cell;
    *last_width = bar.w.to_bits();
    *fresh = fresh.saturating_sub(1);
    let v = &table.session.viewport;
    let screen = v.screen();
    let monitor = match table.monitor {
        TableMonitor::Separate(_) => crate::tr_format!(
            "стол: «{}» {}×{}",
            "Table: “{}” {}×{}",
            table.monitor_name,
            screen.width_px,
            screen.height_px
        ),
        TableMonitor::OnlyOne(_) => crate::tr!(
            "один монитор: Win+P → «Расширить»",
            "One display: Win+P → Extend"
        )
        .to_owned(),
        TableMonitor::NotFound => crate::tr!("мониторы не найдены", "No displays found").to_owned(),
    };
    let grid = table.session.scene.grid();
    let shown = v.shown(grid);
    let ambient = match table.session.scene.ambient {
        LightLevel::Dark => crate::tr!("темнота", "dark"),
        LightLevel::Dim => crate::tr!("сумерки", "twilight"),
        LightLevel::Bright => crate::tr!("день", "daylight"),
    };
    let left_button = if table.session.pending_stair.is_some() {
        crate::tr!(
            "Выберите другой этаж и соедините площадки через меню клетки",
            "Select another floor and connect the landing in its cell menu"
        )
        .to_owned()
    } else if let Some(target) = table.session.unreachable_target() {
        crate::tr_format!(
            "Нет пути к {} · {} фт · Esc — очистить",
            "No path to {} · {} ft · Esc to clear",
            cell_name(target),
            table.session.route_feet()
        )
    } else if table.session.route.is_empty() && table.session.resumed_stair.is_none() {
        table.session.save_note.as_ref().map_or_else(
            || {
                crate::tr_format!(
                    "Левая кнопка — {}",
                    "Left click: {}",
                    left_button(&table, pack.as_deref())
                )
            },
            |note| crate::tr_format!("Не удалось сохранить: {note}", "Could not save: {note}"),
        )
    } else if table.session.scene.floors().len() > 1 {
        table.session.measure_summary()
    } else {
        let cells = table.session.route_length();
        crate::tr_format!(
            "Маршрут: {cells} кл. · {} фт · Esc — очистить",
            "Route: {cells} cells · {} ft · Esc to clear",
            table.session.route_feet()
        )
    };
    // A narrow window drops the less needed parts instead of running past its edge.
    let right = table_core::layout::undo_button(window.width(), window.height()).x;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fits = ((right - 24.0) / (GM_STATUS_FONT * 0.65)).max(1.0) as usize;
    // Shown in this order; dropped in `drop_order` first.
    let parts = [
        cell.map_or_else(
            || "—".to_owned(),
            |c| crate::tr_format!("клетка {}", "Cell {}", cell_name(c)),
        ),
        left_button,
        table.session.scene.name.clone(),
        crate::tr_format!("свет: {ambient}", "Light: {ambient}"),
        crate::tr_format!(
            "стол {}×{} из {}×{}",
            "Table {}×{} of {}×{}",
            shown.cols,
            shown.rows,
            grid.cols(),
            grid.rows()
        ),
        crate::tr_format!("поворот {}°", "Rotation {}°", u32::from(v.turn()) * 90),
        crate::tr_format!("клетка {} px", "{} px per cell", v.calibration().cell_px()),
        monitor,
    ];
    // Notes on the curtain and a failed save come first, the rest fits after them.
    let mut notes: Vec<String> = Vec::new();
    if let Some(note) = table.session.curtain.note() {
        notes.push(note.to_owned());
    }
    if let Some(note) = &table.session.save_note {
        notes.push(crate::tr_format!(
            "Не удалось сохранить: {note}",
            "Could not save: {note}"
        ));
    }
    let lead: usize = notes.iter().map(|n| n.chars().count() + 3).sum();
    notes.push(fit_parts(
        &parts,
        &[6, 5, 4, 3, 7, 2],
        fits.saturating_sub(lead),
    ));
    text.0 = super::library_draw::clip(&notes.join(" · "), fits);
}

/// What the left button does now, for the status line.
pub(super) fn left_button(table: &Table, pack: Option<&Pack>) -> String {
    let prop_name = || {
        pack.and_then(|p| p.def.props.get(table.session.prop))
            .map_or_else(String::new, |p| p.display_name().to_owned())
    };
    let mode = table.session.tools.mode();
    if table.session.tools.railing() {
        return mode.name().to_owned();
    }
    if table.session.tools.tool() == table_core::tools::ToolKind::Doors
        && table.session.tools.restore_opening
    {
        return crate::tr!(
            "снять проём и восстановить стену",
            "remove opening and restore wall"
        )
        .into();
    }
    if mode == table_core::tools::Mode::TerrainBrush {
        return crate::tr_format!(
            "Поверхности · кисть {}",
            "Surfaces · brush {}",
            table.session.tools.brush()
        );
    }
    let size = if mode.uses_brush() {
        crate::tr_format!(", кисть {}", ", brush {}", table.session.tools.brush())
    } else {
        String::new()
    };
    let what = match mode.spec().action {
        ModeAction::ScatterProps => crate::tr_format!(
            "растительность · плотность {}",
            "Vegetation · density {}",
            table.session.tools.vegetation_density.name().to_lowercase()
        ),
        ModeAction::PlaceProp => crate::tr_format!("ставит «{}»", "Place “{}”", prop_name()),
        ModeAction::PlaceEffect | ModeAction::PlaceLight => match table.session.placing {
            Some(Placing::Effect(kind)) => {
                crate::tr_format!("ставит «{}»", "Place “{}”", kind.name())
            }
            _ => mode.name().to_lowercase(),
        },
        ModeAction::Select if table.session.carried_object().is_some() => crate::tr!(
            "ставит объект · R/колесо — поворот · Esc — отмена",
            "Place object · R/wheel to rotate · Esc to cancel"
        )
        .to_owned(),
        ModeAction::Select if table.session.carrying.is_some() => crate::tr!(
            "ставит взятое в клетку (Esc — оставить)",
            "Place in cell (Esc to cancel)"
        )
        .to_owned(),
        ModeAction::CastSpell => table
            .session
            .armed_spell
            .map(|a| a.status())
            .unwrap_or_default(),
        ModeAction::Wall(Tool::Line) if mode == table_core::tools::Mode::WallCorridor => {
            crate::tr!("коридор (Esc — закончить)", "Corridor (Esc to finish)").to_owned()
        }
        ModeAction::Wall(Tool::Line) => crate::tr!(
            "линия по точкам (правая кнопка или Esc — конец)",
            "Connect points (right click or Esc to finish)"
        )
        .to_owned(),
        ModeAction::FogBrush | ModeAction::FogRoom => {
            let action = if table.session.tools.fog_hide {
                crate::tr!("скрыть", "hide")
            } else {
                crate::tr!("показать", "reveal")
            };
            let target = if mode == table_core::tools::Mode::FogRoom {
                crate::tr!("комнату", "room")
            } else {
                crate::tr!("область", "area")
            };
            crate::tr_format!(
                "{action} {target} · Shift меняет действие",
                "{action} {target} · Shift reverses action"
            )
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
