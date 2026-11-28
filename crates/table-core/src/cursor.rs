//! What the mouse pointer over the GM map shows: its shape, the cells the left button would
//! change and a short tag next to it, all from the chosen tool.

use crate::edit::{Paint, Tool, brush_cells, fill_cells};
use crate::grid::CellPos;
use crate::menu::{MenuInfo, Placing};
use crate::scene::Scene;

/// The fill shows the cells it would paint only up to this many; past it, just the cell
/// under the pointer, so a huge open area does not cost a frame.
pub const FILL_PREVIEW_MAX: usize = 4096;

/// Shape of the system mouse pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pointer {
    Arrow,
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
}

/// What the pointer shows over `cell` of the GM map (`None`: off the map).
/// `prop_size` is the chosen prop's width and height before turning; `shift` is held.
#[must_use]
pub fn cursor_look(
    scene: &Scene,
    info: &MenuInfo,
    cell: Option<CellPos>,
    shift: bool,
    prop_size: Option<(u32, u32)>,
) -> CursorLook {
    let _ = (scene, info, cell, shift, prop_size, brush_cells, fill_cells);
    let _ = (Tool::Brush, Placing::Prop);
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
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

    fn at(x: u32, y: u32) -> Option<CellPos> {
        Some(CellPos::new(x, y))
    }

    #[test]
    fn off_the_map_the_pointer_is_a_plain_arrow() {
        let look = cursor_look(&scene(), &info(), None, false, Some((1, 1)));
        assert_eq!(look.pointer, Pointer::Arrow);
        assert!(look.cells.is_empty());
        assert!(look.tag.is_empty());
    }

    #[test]
    fn fog_shows_the_brush_and_shift_turns_it_to_hiding() {
        let s = scene();
        let open = cursor_look(&s, &info(), at(5, 5), false, None);
        assert_eq!(open.pointer, Pointer::Crosshair);
        assert_eq!(open.mark, Mark::Reveal);
        assert_eq!(open.cells, brush_cells(s.grid(), CellPos::new(5, 5), 1));
        assert!(open.tag.contains("Открыть"), "{}", open.tag);
        let hide = cursor_look(&s, &info(), at(5, 5), true, None);
        assert_eq!(hide.mark, Mark::Hide);
        assert!(hide.tag.contains("Скрыть"), "{}", hide.tag);
    }

    #[test]
    fn the_drawing_brush_shows_its_size_and_material() {
        let s = scene();
        let mut i = info();
        i.editing = true;
        i.brush = 2;
        i.paint = Paint::Wall;
        let look = cursor_look(&s, &i, at(5, 5), false, None);
        assert_eq!(look.pointer, Pointer::Crosshair);
        assert_eq!(look.mark, Mark::Paint(Paint::Wall));
        assert_eq!(look.cells, brush_cells(s.grid(), CellPos::new(5, 5), 2));
        assert!(
            look.tag.contains("Кисть") && look.tag.contains("стена"),
            "{}",
            look.tag
        );
    }

    #[test]
    fn a_door_is_always_one_cell() {
        let mut i = info();
        i.editing = true;
        i.brush = 3;
        i.paint = Paint::Door;
        let look = cursor_look(&scene(), &i, at(5, 5), false, None);
        assert_eq!(look.cells, vec![CellPos::new(5, 5)]);
    }

    #[test]
    fn rectangle_and_room_aim_at_one_cell() {
        for (tool, word) in [(Tool::Rect, "Прямоугольник"), (Tool::Room, "Комната")]
        {
            let mut i = info();
            i.editing = true;
            i.tool = tool;
            let look = cursor_look(&scene(), &i, at(4, 3), false, None);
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
        let look = cursor_look(&s, &i, Some(start), false, None);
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
        let look = cursor_look(&s, &i, at(2, 2), false, Some((3, 1)));
        assert_eq!(look.pointer, Pointer::Copy);
        assert_eq!(look.mark, Mark::Place);
        assert_eq!(
            look.cells,
            vec![CellPos::new(2, 2), CellPos::new(2, 3), CellPos::new(2, 4)]
        );
        assert!(look.tag.contains("Бочка"), "{}", look.tag);
        let bottom = s.grid().rows() - 1;
        let out = cursor_look(&s, &i, at(2, bottom), false, Some((3, 1)));
        assert_eq!(out.pointer, Pointer::NotAllowed);
        assert_eq!(out.mark, Mark::Blocked);
        assert_eq!(out.cells, vec![CellPos::new(2, bottom)]);
    }

    #[test]
    fn an_effect_marks_its_cell() {
        let mut i = info();
        i.placing = Some(Placing::Effect(EffectKind::Campfire));
        let look = cursor_look(&scene(), &i, at(3, 3), false, None);
        assert_eq!(look.pointer, Pointer::Copy);
        assert_eq!(look.cells, vec![CellPos::new(3, 3)]);
        assert!(
            look.tag.contains(EffectKind::Campfire.name()),
            "{}",
            look.tag
        );
    }
}
