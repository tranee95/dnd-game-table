//! Where the parts of the GM editor lie in its window: the menu bar and the ribbon on top,
//! the palette panel on the left, rulers along the top and left of the map and the status
//! bar along the bottom. Logical pixels, origin at the window's top-left corner.

use crate::grid::CellPos;
use crate::toolbar::Rect;

/// Width of the palette panel on the left.
pub const SIDE_WIDTH: f32 = 340.0;
/// Thickness of the rulers along the map.
pub const RULER: f32 = 22.0;
/// Height of the status bar at the bottom.
pub const STATUS_HEIGHT: f32 = 64.0;
pub const STATUS_LINE_HEIGHT: f32 = 32.0;

/// The hint occupies the first row, floor controls share the second with the campaign dock.
#[must_use]
pub fn floor_buttons(width: f32, height: f32) -> [(crate::menu::Command, Rect); 3] {
    let button = |x, w| Rect {
        x,
        y: height - STATUS_LINE_HEIGHT + 3.0,
        w,
        h: 26.0,
    };
    if width < 820. {
        return [
            (crate::menu::Command::CycleFloor, button(8., 32.)),
            (crate::menu::Command::CycleFloorContours, button(44., 32.)),
            (crate::menu::Command::ShowFloor, button(80., 32.)),
        ];
    }
    [
        (crate::menu::Command::CycleFloor, button(8.0, 208.)),
        (
            crate::menu::Command::CycleFloorContours,
            button(220.0, 100.),
        ),
        (crate::menu::Command::ShowFloor, button(324.0, 110.)),
    ]
}

#[must_use]
pub fn floor_command_at(width: f32, height: f32, x: f32, y: f32) -> Option<crate::menu::Command> {
    floor_buttons(width, height)
        .into_iter()
        .find(|(_, button)| button.contains(x, y))
        .map(|(command, _)| command)
}

#[must_use]
pub fn undo_button(width: f32, height: f32) -> Rect {
    Rect {
        x: (width - 116.).max(0.),
        y: height - STATUS_HEIGHT + 3.,
        w: 108.,
        h: 26.,
    }
}

/// Opens global tool and catalog search, even when the current section has no tiles.
#[must_use]
pub fn palette_search(width: f32) -> Option<Rect> {
    (width >= SIDE_WIDTH + MIN_MAP_WIDTH).then_some(Rect {
        x: width - 206.,
        y: 4.,
        w: 190.,
        h: 28.,
    })
}

/// A window narrower than the panel and this much map hides the panel.
pub const MIN_MAP_WIDTH: f32 = 520.0;
/// Least space between two ruler labels, so they never run into each other.
pub const RULER_GAP: f32 = 22.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditorLayout {
    /// The palette panel, hidden in a narrow window.
    pub side: Option<Rect>,
    pub ruler_top: Rect,
    pub ruler_left: Rect,
    /// Where the map is fitted.
    pub map: Rect,
    pub status: Rect,
}

impl EditorLayout {
    /// Return focus to the editor for the ribbon, undo, search and whole-floor confirmation.
    /// The remaining palette controls use pointer input while the campaign dock stays open.
    #[must_use]
    pub fn takes_editor_focus(&self, x: f32, y: f32, tools: &crate::tools::ToolState) -> bool {
        if y < self.ruler_top.y
            || undo_button(self.status.w, self.status.y + self.status.h).contains(x, y)
        {
            return true;
        }
        let Some(side) = self.side.filter(|s| s.contains(x, y)) else {
            return false;
        };
        let palette = crate::palette::PaletteLayout::place(side, &[], 0, 0);
        if tools.tool() == crate::tools::ToolKind::Fog {
            return palette.fog_footer(side).contains(x, y);
        }
        crate::palette::building::shows_materials(tools) && palette.search.contains(x, y)
    }

    /// The parts of a window this big whose bars on top end at `bars_bottom`.
    #[must_use]
    pub fn new(width: f32, height: f32, bars_bottom: f32) -> Self {
        let width = width.max(1.0);
        let height = height.max(bars_bottom + 1.0);
        let status_top = (height - STATUS_HEIGHT).max(bars_bottom);
        let middle = (status_top - bars_bottom).max(0.0);
        let side = (width >= SIDE_WIDTH + MIN_MAP_WIDTH).then_some(Rect {
            x: 0.0,
            y: bars_bottom,
            w: SIDE_WIDTH,
            h: middle,
        });
        let left = side.map_or(0.0, |s| s.w);
        let workspace = width - left;
        let ruler = RULER.min(middle).min(workspace);
        Self {
            side,
            ruler_top: Rect {
                x: left + ruler,
                y: bars_bottom,
                w: (workspace - ruler).max(0.0),
                h: ruler,
            },
            ruler_left: Rect {
                x: left,
                y: bars_bottom + ruler,
                w: ruler,
                h: (middle - ruler).max(0.0),
            },
            map: Rect {
                x: left + ruler,
                y: bars_bottom + ruler,
                w: (workspace - ruler).max(1.0),
                h: (middle - ruler).max(1.0),
            },
            status: Rect {
                x: 0.0,
                y: status_top,
                w: width,
                h: height - status_top,
            },
        }
    }
}

/// The name of a column on the rulers: A to Z, then AA, AB and on.
#[must_use]
pub fn column_name(index: u32) -> String {
    let mut n = u64::from(index) + 1;
    let mut letters = Vec::new();
    while n > 0 {
        n -= 1;
        // Always below 26.
        #[allow(clippy::cast_possible_truncation)]
        letters.push(char::from(b'A' + (n % 26) as u8));
        n /= 26;
    }
    letters.iter().rev().collect()
}

/// The name of a row on the rulers: counted from 1.
#[must_use]
pub fn row_name(index: u32) -> String {
    (u64::from(index) + 1).to_string()
}

/// The name of a cell the GM can say aloud: column letters and row number, "I8".
#[must_use]
pub fn cell_name(pos: CellPos) -> String {
    format!("{}{}", column_name(pos.x), row_name(pos.y))
}

/// Every how many cells a ruler is labelled when cells are this big: 1, 2, 5, 10, 20, 50...
#[must_use]
pub fn label_step(cell: f32, min_gap: f32) -> u32 {
    if cell <= 0.0 {
        return 1;
    }
    let mut tens: u32 = 1;
    loop {
        for step in [tens, 2 * tens, 5 * tens] {
            #[allow(clippy::cast_precision_loss)]
            if step as f32 * cell >= min_gap || tens >= 100_000_000 {
                return step;
            }
        }
        tens *= 10;
    }
}

/// The labelled cells of a ruler: index and the center of the cell along the ruler, for
/// `count` cells of side `cell` starting at `start`.
#[must_use]
pub fn ruler_marks(count: u32, cell: f32, start: f32) -> Vec<(u32, f32)> {
    let step = label_step(cell, RULER_GAP);
    #[allow(clippy::cast_precision_loss)]
    (0..count)
        .filter(|i| i % step == 0)
        .map(|i| (i, start + (i as f32 + 0.5) * cell))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(inner: Rect, outer: Rect) -> bool {
        inner.x >= outer.x - 0.01
            && inner.y >= outer.y - 0.01
            && inner.x + inner.w <= outer.x + outer.w + 0.01
            && inner.y + inner.h <= outer.y + outer.h + 0.01
    }

    fn overlap(a: Rect, b: Rect) -> bool {
        a.x < b.x + b.w - 0.01
            && b.x < a.x + a.w - 0.01
            && a.y < b.y + b.h - 0.01
            && b.y < a.y + a.h - 0.01
    }

    #[test]
    fn the_panel_rulers_map_and_status_bar_share_the_window() {
        let l = EditorLayout::new(1600.0, 900.0, 90.0);
        let window = Rect {
            x: 0.0,
            y: 0.0,
            w: 1600.0,
            h: 900.0,
        };
        let side = l.side.expect("a wide window has the panel");
        let parts = [side, l.ruler_top, l.ruler_left, l.map, l.status];
        for (i, a) in parts.iter().enumerate() {
            assert!(inside(*a, window), "{a:?}");
            assert!(a.y >= 90.0 - 0.01, "under the bars: {a:?}");
            for b in &parts[i + 1..] {
                assert!(!overlap(*a, *b), "{a:?} and {b:?}");
            }
        }
        assert!(side.x.abs() < 0.01, "panel against the left edge");
        assert!((l.ruler_left.x - side.w).abs() < 0.01);
        assert!((l.ruler_top.x - l.map.x).abs() < 0.01);
        assert!((l.ruler_top.w - l.map.w).abs() < 0.01);
        assert!(
            (l.status.y + l.status.h - 900.0).abs() < 0.01,
            "status at the bottom"
        );
        assert!(
            (l.map.x - l.ruler_left.x - l.ruler_left.w).abs() < 0.01,
            "ruler left of the map"
        );
        assert!((l.map.y - (l.ruler_top.y + l.ruler_top.h)).abs() < 0.01);
        assert!(
            (l.map.x + l.map.w - window.w).abs() < 0.01,
            "map up to the right edge"
        );
        assert!(
            (l.map.y + l.map.h - l.status.y).abs() < 0.01,
            "map down to the status"
        );
        assert!(l.map.w > 1000.0 && l.map.h > 600.0, "{:?}", l.map);
    }

    #[test]
    fn a_narrow_window_gives_the_map_the_whole_width() {
        let l = EditorLayout::new(700.0, 500.0, 90.0);
        assert!(l.side.is_none());
        assert!(l.ruler_left.x.abs() < 0.01);
        assert!((l.map.x + l.map.w - 700.0).abs() < 0.01);
    }

    #[test]
    fn a_tiny_window_still_has_a_map_of_some_size() {
        for (w, h) in [(1.0, 1.0), (50.0, 95.0), (0.0, 0.0)] {
            let l = EditorLayout::new(w, h, 90.0);
            assert!(l.map.w >= 1.0 && l.map.h >= 1.0, "{l:?}");
            for r in [l.ruler_top, l.ruler_left, l.status] {
                assert!(r.w >= 0.0 && r.h >= 0.0, "{r:?}");
            }
        }
    }

    #[test]
    fn columns_are_letters_and_rows_are_numbers() {
        let names: Vec<String> = [0, 1, 8, 25, 26, 27, 51, 53, 701, 702]
            .into_iter()
            .map(column_name)
            .collect();
        assert_eq!(
            names,
            ["A", "B", "I", "Z", "AA", "AB", "AZ", "BB", "ZZ", "AAA"]
        );
        assert_eq!(row_name(0), "1");
        assert_eq!(row_name(13), "14");
        assert_eq!(cell_name(CellPos::new(8, 7)), "I8");
        assert_eq!(cell_name(CellPos::new(26, 0)), "AA1");
    }

    #[test]
    fn small_cells_label_every_few_cells() {
        assert_eq!(label_step(60.0, 22.0), 1);
        assert_eq!(label_step(22.0, 22.0), 1);
        assert_eq!(label_step(15.0, 22.0), 2);
        assert_eq!(label_step(8.0, 22.0), 5);
        assert_eq!(label_step(3.0, 22.0), 10);
        assert_eq!(label_step(2.0, 22.0), 20);
        assert_eq!(label_step(0.5, 22.0), 50);
        assert_eq!(label_step(0.0, 22.0), 1, "no cells, no loop");
    }

    #[test]
    fn ruler_marks_sit_at_cell_centers_and_never_crowd() {
        let marks = ruler_marks(20, 60.0, 100.0);
        assert_eq!(marks.len(), 20);
        assert_eq!(marks[0], (0, 130.0));
        assert_eq!(marks[3], (3, 310.0));
        let dense = ruler_marks(100, 9.0, 0.0);
        assert_eq!(dense[0].0, 0);
        for pair in dense.windows(2) {
            assert!(pair[1].1 - pair[0].1 >= RULER_GAP, "{pair:?}");
        }
        assert_eq!(ruler_marks(0, 60.0, 0.0), []);
    }
}
