//! What the mouse pointer over the GM map shows: its shape, the cells the left button would
//! change and a short tag next to it, all from the chosen tool.

use crate::edit::{
    Paint, Tool, brush_cells, brush_radius, fill_cells_up_to, rect_edge, room_cells, stroke_cells,
};
use crate::grid::CellPos;
use crate::menu::{MenuInfo, Placing};
use crate::scene::Scene;
#[cfg(test)]
use crate::tools::Mode;
use crate::tools::ModePreview;

/// The fill shows the cells it would paint only up to this many; past it, just the cell
/// under the pointer, so a huge open area does not cost a frame.
pub const FILL_PREVIEW_MAX: usize = 4096;

/// Shape of the system mouse pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pointer {
    Arrow,
    Hand,
    /// Drawing and fog: aim at a cell.
    Crosshair,
    /// Fill: a whole region.
    Cell,
    /// Placing a prop or an effect.
    Copy,
    /// The prop would stick out of the scene.
    NotAllowed,
}

/// How the cells under the pointer are tinted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Reveal,
    Hide,
    Paint(Paint),
    Place,
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorLook {
    pub pointer: Pointer,
    pub mark: Mark,
    /// Cells the left button would change, inside the scene.
    pub cells: Vec<CellPos>,
    /// Shown next to the pointer: what the left button does.
    pub tag: String,
    /// A whole rectangle tinted at once, drawn as one piece however big it is.
    pub block: Option<Block>,
    /// Cells that refuse what the left button would put there, tinted red over the rest.
    pub blocked: Vec<CellPos>,
}

/// A rectangle of cells from `from` to `to` (both included), tinted with `mark`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    pub from: CellPos,
    pub to: CellPos,
    pub mark: Mark,
}

/// What the pointer shows over `cell` of the GM map (`None`: off the map).
/// `prop_size` is the chosen prop's width and height before turning; `shift` is held;
/// `from` is where a rectangle, room or line being drawn started.
#[must_use]
pub fn cursor_look(
    scene: &Scene,
    info: &MenuInfo,
    cell: Option<CellPos>,
    shift: bool,
    prop_size: Option<(u32, u32)>,
    from: Option<CellPos>,
) -> CursorLook {
    let Some(cell) = cell else {
        return look(Pointer::Arrow, Mark::Reveal, Vec::new(), String::new());
    };
    let grid = scene.grid();
    let shift = shift ^ (info.tools.tool() == crate::tools::ToolKind::Fog && info.tools.fog_hide);
    if let Some(look) = mode_look(scene, info, cell, shift) {
        return look;
    }
    match info.placing {
        Some(Placing::Prop) => prop_look(grid, info, cell, prop_size),
        Some(Placing::Effect(kind)) => look(
            Pointer::Copy,
            Mark::Place,
            vec![cell],
            crate::tr_format!("Ставить: {}", "Place: {}", kind.name()),
        ),
        Some(Placing::Select) => {
            if let Some(name) = &info.carrying {
                look(
                    Pointer::Copy,
                    Mark::Place,
                    vec![cell],
                    crate::tr_format!("Поставить сюда: {name}", "Place here: {name}"),
                )
            } else {
                let what = scene
                    .object_at(cell)
                    .map(|_| crate::tr!("Взять предмет", "Pick up prop"))
                    .or_else(|| {
                        scene
                            .effect_at(cell)
                            .map(|_| crate::tr!("Взять эффект", "Pick up effect"))
                    })
                    .or_else(|| {
                        scene
                            .light_at(cell)
                            .map(|_| crate::tr!("Взять источник света", "Pick up light"))
                    });
                look(
                    Pointer::Arrow,
                    Mark::Place,
                    vec![cell],
                    what.unwrap_or(crate::tr!(
                        "Выбор: щёлкните предмет",
                        "Select: click a prop"
                    ))
                    .to_owned(),
                )
            }
        }
        Some(Placing::Erase) => look(
            Pointer::Crosshair,
            Mark::Hide,
            brush_cells(grid, cell, info.brush),
            info.tools.mode().name().to_owned(),
        ),
        // The area itself is drawn by the spell preview, which knows its size and aim.
        Some(Placing::Spell(i)) => look(
            Pointer::Crosshair,
            Mark::Place,
            Vec::new(),
            crate::spells::SPELLS
                .get(i)
                .map(|s| crate::tr_format!("Заклинание: {}", "Spell: {}", s.display_name()))
                .unwrap_or_default(),
        ),
        None if !info.editing => {
            let cells = brush_cells(grid, cell, info.brush);
            if shift {
                look(
                    Pointer::Crosshair,
                    Mark::Hide,
                    cells,
                    crate::tr!("Скрыть от игроков", "Hide from players").to_owned(),
                )
            } else {
                look(
                    Pointer::Crosshair,
                    Mark::Reveal,
                    cells,
                    crate::tr!("Показать игрокам", "Reveal to players").to_owned(),
                )
            }
        }
        None => drawing_look(scene, info, cell, from),
    }
}

/// The modes whose click is not what the old fields (`tool`, `paint`, `placing`) suggest:
/// the pointer shows what the click really does.
fn mode_look(scene: &Scene, info: &MenuInfo, cell: CellPos, shift: bool) -> Option<CursorLook> {
    let grid = scene.grid();
    let mode = info.tools.mode();
    Some(match mode.spec().preview {
        ModePreview::Hand => look(Pointer::Hand, Mark::Place, Vec::new(), String::new()),
        ModePreview::Pointer if !scene.fog().is_revealed(grid, cell) => look(
            Pointer::NotAllowed,
            Mark::Blocked,
            vec![cell],
            crate::tr!("Клетка скрыта туманом", "Cell hidden by fog").to_owned(),
        ),
        ModePreview::Route => {
            let feet = info.route_feet;
            look(
                Pointer::Crosshair,
                Mark::Place,
                vec![cell],
                crate::tr_format!("Маршрут · {feet} фт", "Route · {feet} ft"),
            )
        }
        ModePreview::Pointer => look(
            Pointer::Crosshair,
            Mark::Place,
            vec![cell],
            mode.name().to_owned(),
        ),
        ModePreview::Scatter => look(
            Pointer::Copy,
            Mark::Place,
            Vec::new(),
            mode.name().to_owned(),
        ),
        ModePreview::TerrainRoom => {
            let region = room_cells(scene, cell, false);
            if region.len() > FILL_PREVIEW_MAX {
                look(
                    Pointer::Cell,
                    Mark::Paint(info.paint),
                    vec![cell],
                    crate::tr!("Заливка комнаты, большая область", "Fill room, large area")
                        .to_owned(),
                )
            } else {
                look(
                    Pointer::Cell,
                    Mark::Paint(info.paint),
                    region,
                    mode.name().to_owned(),
                )
            }
        }
        ModePreview::FogRoom => {
            let (mark, tag) = if shift {
                (Mark::Hide, crate::tr!("Скрыть комнату", "Hide room"))
            } else {
                (Mark::Reveal, mode.name())
            };
            look(
                Pointer::Cell,
                mark,
                room_cells(scene, cell, true),
                tag.to_owned(),
            )
        }
        ModePreview::HideCell => look(
            Pointer::Crosshair,
            Mark::Hide,
            vec![cell],
            mode.name().to_owned(),
        ),
        ModePreview::CutSurface => {
            let roof = crate::render::TavernView::new(scene, scene.active_floor()).roof_at(cell);
            look(
                Pointer::Crosshair,
                Mark::Paint(Paint::Floor),
                brush_cells(grid, cell, info.brush),
                if roof {
                    crate::tr!("Убрать крышу", "Cut roof")
                } else {
                    mode.name()
                }
                .to_owned(),
            )
        }
        ModePreview::LightBrush => look(
            Pointer::Crosshair,
            Mark::Place,
            brush_cells(grid, cell, info.brush),
            mode.name().to_owned(),
        ),
        ModePreview::HideBrush => look(
            Pointer::Crosshair,
            Mark::Hide,
            brush_cells(grid, cell, info.brush),
            mode.name().to_owned(),
        ),
        ModePreview::Door => look(
            Pointer::Crosshair,
            Mark::Paint(Paint::Door),
            vec![cell],
            mode.name().to_owned(),
        ),
        ModePreview::Default => return None,
    })
}

fn look(pointer: Pointer, mark: Mark, cells: Vec<CellPos>, tag: String) -> CursorLook {
    CursorLook {
        pointer,
        mark,
        cells,
        tag,
        block: None,
        blocked: Vec::new(),
    }
}

/// The chosen prop's cells, turned, or the one cell under the pointer if it sticks out.
fn prop_look(
    grid: crate::grid::GridSize,
    info: &MenuInfo,
    cell: CellPos,
    prop_size: Option<(u32, u32)>,
) -> CursorLook {
    let (w, h) = prop_size.unwrap_or((1, 1));
    let (w, h) = if info.prop_turn % 180 == 90 {
        (h, w)
    } else {
        (w, h)
    };
    let Some(name) = info.prop_name.clone() else {
        return look(
            Pointer::NotAllowed,
            Mark::Blocked,
            Vec::new(),
            crate::tr!("Нет набора предметов", "No prop pack").to_owned(),
        );
    };
    let cells: Vec<CellPos> = (cell.y..cell.y.saturating_add(h))
        .flat_map(|y| (cell.x..cell.x.saturating_add(w)).map(move |x| CellPos::new(x, y)))
        .collect();
    if cells.iter().all(|&c| grid.contains(c)) {
        look(
            Pointer::Copy,
            Mark::Place,
            cells,
            crate::tr_format!("Ставить: {name}", "Place: {name}"),
        )
    } else {
        look(
            Pointer::NotAllowed,
            Mark::Blocked,
            vec![cell],
            crate::tr_format!("«{name}» не помещается", "“{name}” does not fit"),
        )
    }
}

/// What the drawing tool would paint.
fn drawing_look(
    scene: &Scene,
    info: &MenuInfo,
    cell: CellPos,
    from: Option<CellPos>,
) -> CursorLook {
    let grid = scene.grid();
    let paint = match info.paint {
        Paint::Floor => crate::tr!("пол", "floor"),
        Paint::Wall => crate::tr!("стена", "wall"),
        Paint::Door => crate::tr!("дверь", "door"),
        Paint::Void => crate::tr!("пустота", "empty cell"),
    };
    let mark = Mark::Paint(info.paint);
    // A rectangle, room or line under way shows what it would paint; before it starts,
    // the cell it would start from.
    let stroke = |tool| {
        from.map_or_else(
            || vec![cell],
            |a| stroke_cells(grid, tool, info.paint, a, cell),
        )
    };
    match info.tool {
        Tool::Brush => {
            let cells = brush_cells(grid, cell, brush_radius(info.paint, info.brush));
            look(
                Pointer::Crosshair,
                mark,
                cells,
                crate::tr_format!("Кисть: {paint}", "Brush: {paint}"),
            )
        }
        Tool::Rect => {
            let tag = if info.paint == Paint::Wall {
                crate::tr!("Пустой прямоугольник: стена", "Hollow rectangle: wall").to_owned()
            } else {
                crate::tr_format!("Прямоугольник: {paint}", "Rectangle: {paint}")
            };
            match from {
                // A filled rectangle is one block, however big: no sprite per cell.
                Some(a) if !matches!(info.paint, Paint::Wall | Paint::Door) => CursorLook {
                    block: Some(Block {
                        from: a,
                        to: cell,
                        mark,
                    }),
                    ..look(Pointer::Crosshair, mark, Vec::new(), tag)
                },
                _ => look(Pointer::Crosshair, mark, stroke(Tool::Rect), tag),
            }
        }
        Tool::Room => {
            let tag = crate::tr!("Комната: стены и пол", "Room: walls and floor").to_owned();
            let wall = Mark::Paint(Paint::Wall);
            let Some(a) = from else {
                return look(Pointer::Crosshair, wall, vec![cell], tag);
            };
            // Walls on the edge, cell by cell; the floor inside as one block.
            let (x0, x1) = (a.x.min(cell.x), a.x.max(cell.x));
            let (y0, y1) = (a.y.min(cell.y), a.y.max(cell.y));
            let block = (x1 - x0 >= 2 && y1 - y0 >= 2).then(|| Block {
                from: CellPos::new(x0 + 1, y0 + 1),
                to: CellPos::new(x1 - 1, y1 - 1),
                mark: Mark::Paint(Paint::Floor),
            });
            CursorLook {
                block,
                ..look(Pointer::Crosshair, wall, rect_edge(grid, a, cell), tag)
            }
        }
        Tool::Line => look(
            Pointer::Crosshair,
            mark,
            stroke(Tool::Line),
            crate::tr_format!("По точкам: {paint}", "Connected points: {paint}"),
        ),
        Tool::Fill => match fill_cells_up_to(scene, cell, FILL_PREVIEW_MAX) {
            Some(cells) => look(
                Pointer::Cell,
                mark,
                cells,
                crate::tr_format!("Заливка: {paint}", "Fill: {paint}"),
            ),
            None => look(
                Pointer::Cell,
                mark,
                vec![cell],
                crate::tr_format!(
                    "Заливка: {paint}, большая область",
                    "Fill: {paint}, large area"
                ),
            ),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::fill_cells;
    use crate::effects::EffectKind;
    use crate::scene::{CellKind, Scene};

    fn scene() -> Scene {
        crate::demo::demo_tavern()
    }

    fn info() -> MenuInfo {
        MenuInfo {
            prop_name: Some("Бочка".to_owned()),
            brush: 1,
            ..MenuInfo::default()
        }
    }

    #[allow(clippy::unnecessary_wraps)]
    fn at(x: u32, y: u32) -> Option<CellPos> {
        Some(CellPos::new(x, y))
    }

    #[test]
    fn off_the_map_the_pointer_is_a_plain_arrow() {
        let look = cursor_look(&scene(), &info(), None, false, Some((1, 1)), None);
        assert_eq!(look.pointer, Pointer::Arrow);
        assert_eq!(look.cells, Vec::<CellPos>::new());
        assert_eq!(look.tag, "");
    }

    #[test]
    fn fog_shows_the_brush_and_shift_turns_it_to_hiding() {
        let s = scene();
        let open = cursor_look(&s, &info(), at(5, 5), false, None, None);
        assert_eq!(open.pointer, Pointer::Crosshair);
        assert_eq!(open.mark, Mark::Reveal);
        assert_eq!(open.cells, brush_cells(s.grid(), CellPos::new(5, 5), 1));
        assert!(open.tag.contains("Показать"), "{}", open.tag);
        let hide = cursor_look(&s, &info(), at(5, 5), true, None, None);
        assert_eq!(hide.mark, Mark::Hide);
        assert!(hide.tag.contains("Скрыть"), "{}", hide.tag);
        let mut inverse = in_mode(Mode::FogBrush);
        inverse.tools.fog_hide = true;
        assert_eq!(
            cursor_look(&s, &inverse, at(5, 5), false, None, None).mark,
            Mark::Hide
        );
        assert_eq!(
            cursor_look(&s, &inverse, at(5, 5), true, None, None).mark,
            Mark::Reveal
        );
    }

    #[test]
    fn the_drawing_brush_shows_its_size_and_material() {
        let s = scene();
        let mut i = info();
        i.editing = true;
        i.brush = 2;
        i.paint = Paint::Floor;
        let look = cursor_look(&s, &i, at(5, 5), false, None, None);
        assert_eq!(look.pointer, Pointer::Crosshair);
        assert_eq!(look.mark, Mark::Paint(Paint::Floor));
        assert_eq!(look.cells, brush_cells(s.grid(), CellPos::new(5, 5), 2));
        assert!(
            look.tag.contains("Кисть") && look.tag.contains("пол"),
            "{}",
            look.tag
        );
    }

    #[test]
    fn a_wall_brush_is_one_cell_whatever_its_size() {
        let mut i = info();
        i.editing = true;
        i.brush = 3;
        i.paint = Paint::Wall;
        let look = cursor_look(&scene(), &i, at(5, 5), false, None, None);
        assert_eq!(look.cells, vec![CellPos::new(5, 5)]);
        assert!(look.tag.contains("стена"), "{}", look.tag);
    }

    #[test]
    fn a_started_stroke_shows_what_it_would_paint() {
        let s = scene();
        let grid = s.grid();
        let (start, end) = (CellPos::new(2, 2), CellPos::new(6, 5));
        for (tool, paint) in [
            (Tool::Rect, Paint::Wall),
            (Tool::Rect, Paint::Floor),
            (Tool::Room, Paint::Floor),
            (Tool::Line, Paint::Wall),
        ] {
            let mut i = info();
            i.editing = true;
            i.tool = tool;
            i.paint = paint;
            let look = cursor_look(&s, &i, Some(end), false, None, Some(start));
            match (tool, paint) {
                (Tool::Rect, Paint::Floor) => {
                    assert_eq!(look.cells, Vec::<CellPos>::new(), "one block, not cells");
                    assert_eq!(
                        look.block,
                        Some(Block {
                            from: start,
                            to: end,
                            mark: Mark::Paint(Paint::Floor)
                        })
                    );
                }
                (Tool::Room, _) => {
                    assert_eq!(look.cells, rect_edge(grid, start, end), "walls on the edge");
                    assert_eq!(look.mark, Mark::Paint(Paint::Wall));
                    assert_eq!(
                        look.block,
                        Some(Block {
                            from: CellPos::new(3, 3),
                            to: CellPos::new(5, 4),
                            mark: Mark::Paint(Paint::Floor)
                        }),
                        "floor inside"
                    );
                }
                _ => {
                    assert_eq!(
                        look.cells,
                        stroke_cells(grid, tool, paint, start, end),
                        "{tool:?} {paint:?}"
                    );
                    assert_eq!(look.block, None);
                }
            }
        }
    }

    #[test]
    fn a_huge_fill_previews_one_cell_and_says_so() {
        let s = Scene::new(
            "big",
            crate::grid::GridSize::new(100, 100).unwrap(),
            crate::scene::ThemeId(0),
        );
        let mut i = info();
        i.editing = true;
        i.tool = Tool::Fill;
        let look = cursor_look(&s, &i, at(5, 5), false, None, None);
        assert_eq!(look.cells, vec![CellPos::new(5, 5)]);
        assert!(look.tag.contains("большая"), "{}", look.tag);
    }

    #[test]
    fn without_props_nothing_can_be_placed() {
        let mut i = info();
        i.prop_name = None;
        i.placing = Some(Placing::Prop);
        let look = cursor_look(&scene(), &i, at(3, 3), false, None, None);
        assert_eq!(look.pointer, Pointer::NotAllowed);
        assert_eq!(look.cells, Vec::<CellPos>::new());
    }

    #[test]
    fn walls_by_points_say_so_before_the_first_point() {
        let mut i = info();
        i.editing = true;
        i.tool = Tool::Line;
        i.paint = Paint::Wall;
        let look = cursor_look(&scene(), &i, at(4, 3), false, None, None);
        assert_eq!(look.pointer, Pointer::Crosshair);
        assert_eq!(look.cells, vec![CellPos::new(4, 3)]);
        assert!(look.tag.contains("точкам"), "{}", look.tag);
    }

    #[test]
    fn a_door_is_always_one_cell() {
        let mut i = info();
        i.editing = true;
        i.brush = 3;
        i.paint = Paint::Door;
        let look = cursor_look(&scene(), &i, at(5, 5), false, None, None);
        assert_eq!(look.cells, vec![CellPos::new(5, 5)]);
    }

    #[test]
    fn rectangle_and_room_aim_at_one_cell() {
        for (tool, word) in [(Tool::Rect, "Прямоугольник"), (Tool::Room, "Комната")]
        {
            let mut i = info();
            i.editing = true;
            i.tool = tool;
            let look = cursor_look(&scene(), &i, at(4, 3), false, None, None);
            assert_eq!(look.pointer, Pointer::Crosshair);
            assert_eq!(look.cells, vec![CellPos::new(4, 3)]);
            assert!(look.tag.contains(word), "{}", look.tag);
        }
    }

    #[test]
    fn the_fill_shows_the_region_it_would_paint() {
        let s = scene();
        let mut i = info();
        i.editing = true;
        i.tool = Tool::Fill;
        let start = (0..s.grid().rows())
            .flat_map(|y| (0..s.grid().cols()).map(move |x| CellPos::new(x, y)))
            .find(|&c| s.cell(c).is_some_and(|c| c.kind == CellKind::Floor))
            .expect("the demo has floor");
        let look = cursor_look(&s, &i, Some(start), false, None, None);
        assert_eq!(look.pointer, Pointer::Cell);
        assert_eq!(look.cells, fill_cells(&s, start));
        assert!(look.cells.len() > 1);
        assert!(look.tag.contains("Заливка"), "{}", look.tag);
    }

    #[test]
    fn a_prop_shows_its_turned_footprint_and_whether_it_fits() {
        let s = scene();
        let mut i = info();
        i.placing = Some(Placing::Prop);
        i.prop_turn = 90;
        // Three wide and one tall, turned: one wide and three tall.
        let look = cursor_look(&s, &i, at(2, 2), false, Some((3, 1)), None);
        assert_eq!(look.pointer, Pointer::Copy);
        assert_eq!(look.mark, Mark::Place);
        assert_eq!(
            look.cells,
            vec![CellPos::new(2, 2), CellPos::new(2, 3), CellPos::new(2, 4)]
        );
        assert!(look.tag.contains("Бочка"), "{}", look.tag);
        let bottom = s.grid().rows() - 1;
        let out = cursor_look(&s, &i, at(2, bottom), false, Some((3, 1)), None);
        assert_eq!(out.pointer, Pointer::NotAllowed);
        assert_eq!(out.mark, Mark::Blocked);
        assert_eq!(out.cells, vec![CellPos::new(2, bottom)]);
    }

    #[test]
    fn an_effect_marks_its_cell() {
        let mut i = info();
        i.placing = Some(Placing::Effect(EffectKind::Campfire));
        let look = cursor_look(&scene(), &i, at(3, 3), false, None, None);
        assert_eq!(look.pointer, Pointer::Copy);
        assert_eq!(look.cells, vec![CellPos::new(3, 3)]);
        assert!(
            look.tag.contains(EffectKind::Campfire.name()),
            "{}",
            look.tag
        );
    }

    /// A small scene: floor at (1,1) and (2,1), void everywhere else, no walls.
    fn open_scene() -> Scene {
        let mut s = Scene::new(
            "open",
            crate::grid::GridSize::new(6, 4).unwrap(),
            crate::scene::ThemeId(0),
        );
        for x in 1..=2 {
            let cell = crate::scene::Cell {
                kind: CellKind::Floor,
                theme: crate::scene::ThemeId(0),
                look: 0,
            };
            s.set_cell(CellPos::new(x, 1), cell).unwrap();
        }
        s
    }

    fn in_mode(mode: Mode) -> MenuInfo {
        let mut i = info();
        i.tools.set_mode(mode);
        i
    }

    #[test]
    fn cut_floor_uses_the_floor_brush_tint() {
        let preview = cursor_look(
            &open_scene(),
            &in_mode(Mode::CutFloor),
            at(1, 1),
            false,
            None,
            None,
        );
        assert_eq!(preview.mark, Mark::Paint(Paint::Floor));
    }

    #[test]
    fn new_tools_show_their_own_preview_instead_of_fog() {
        let mut scene = open_scene();
        let pos = CellPos::new(1, 1);
        let route = in_mode(Mode::Route);
        let preview = cursor_look(&scene, &route, Some(pos), false, None, None);
        assert_eq!(preview.mark, Mark::Place);
        assert_eq!(preview.cells, vec![pos]);
        assert_eq!(preview.tag, "Маршрут · 0 фт");

        let scatter = in_mode(Mode::PropScatter);
        let preview = cursor_look(&scene, &scatter, Some(pos), false, None, None);
        assert_eq!(preview.tag, "Подлесок");
        assert_eq!(preview.cells, [], "the object ghosts are the preview");

        let pointer = in_mode(Mode::Pointer);
        let hidden = cursor_look(&scene, &pointer, Some(pos), false, None, None);
        assert_eq!(hidden.pointer, Pointer::NotAllowed);
        let grid = scene.grid();
        scene.fog_mut().set_revealed(grid, pos, true);
        let visible = cursor_look(&scene, &pointer, Some(pos), false, None, None);
        assert_eq!(visible.tag, "Указатель");
        assert_eq!(visible.cells, vec![pos]);
    }

    #[test]
    fn the_terrain_fill_previews_the_room_it_paints() {
        let s = open_scene();
        let mut i = in_mode(Mode::TerrainFill);
        i.editing = true;
        i.tool = Tool::Fill;
        let look = cursor_look(&s, &i, at(1, 1), false, None, None);
        assert_eq!(
            look.cells,
            crate::edit::room_cells(&s, CellPos::new(1, 1), false),
            "what the click paints, not the same-kind region"
        );
    }

    #[test]
    fn the_fog_room_previews_the_room_and_its_walls() {
        let s = open_scene();
        let i = in_mode(Mode::FogRoom);
        let look = cursor_look(&s, &i, at(1, 1), false, None, None);
        assert_eq!(look.pointer, Pointer::Cell);
        assert_eq!(look.mark, Mark::Reveal);
        assert_eq!(
            look.cells,
            crate::edit::room_cells(&s, CellPos::new(1, 1), true)
        );
        assert!(look.tag.contains("комнату"), "{}", look.tag);
        let hide = cursor_look(&s, &i, at(1, 1), true, None, None);
        assert_eq!(hide.mark, Mark::Hide);
        assert!(hide.tag.contains("Скрыть"), "{}", hide.tag);
    }

    #[test]
    fn removing_a_spell_says_so_and_aims_at_one_cell() {
        let mut i = in_mode(Mode::SpellRemove);
        i.editing = true;
        let look = cursor_look(&scene(), &i, at(4, 4), false, None, None);
        assert_eq!(look.cells, vec![CellPos::new(4, 4)]);
        assert!(look.tag.contains("заклинание"), "{}", look.tag);
        assert_eq!(look.mark, Mark::Hide);
    }

    #[test]
    fn light_zones_and_wall_removal_show_what_they_are() {
        let mut zone = in_mode(Mode::LightZone(crate::light::LightLevel::Dim));
        zone.editing = true;
        zone.brush = 2;
        let look = cursor_look(&scene(), &zone, at(5, 5), false, None, None);
        assert_eq!(
            look.tag,
            Mode::LightZone(crate::light::LightLevel::Dim).name()
        );
        assert_eq!(look.mark, Mark::Place, "not a floor paint");
        assert_eq!(
            look.cells,
            brush_cells(scene().grid(), CellPos::new(5, 5), 2)
        );
        let mut gone = in_mode(Mode::WallRemove);
        gone.editing = true;
        let look = cursor_look(&scene(), &gone, at(5, 5), false, None, None);
        assert_eq!(look.tag, "Убрать стену");
        assert_eq!(look.mark, Mark::Hide);
    }

    #[test]
    fn doors_name_their_kind() {
        for mode in [Mode::Door, Mode::SecretDoor] {
            let mut i = in_mode(mode);
            i.editing = true;
            i.paint = Paint::Door;
            let look = cursor_look(&scene(), &i, at(5, 5), false, None, None);
            assert_eq!(look.cells, vec![CellPos::new(5, 5)]);
            assert_eq!(look.tag, mode.name());
        }
    }
}
