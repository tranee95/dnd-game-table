//! Navigation uses editor axes even when the physical display is rotated.
use super::{MINIMAP_HEIGHT, PAD, PanelHit, Rect};
use crate::{grid::CellPos, preview::Picture, scene::Scene};

#[derive(Default, Copy, Clone, Debug, PartialEq, Eq)]
pub struct MiniState {
    pub collapsed: bool,
}

/// Floating controls in the top right of the available map. The palette never reserves this space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MiniLayout {
    pub minimap: Rect,
    workspace: Rect,
}

impl MiniLayout {
    #[must_use]
    pub fn new(workspace: Rect) -> Self {
        let w = (workspace.w - 2. * PAD).min((workspace.w * 0.52).clamp(220., 320.));
        let h = (workspace.h * 0.36)
            .clamp(106., MINIMAP_HEIGHT)
            .min((workspace.h - 2. * PAD).max(0.));
        Self {
            minimap: Rect {
                x: workspace.x + workspace.w - w - PAD,
                y: workspace.y + PAD,
                w,
                h,
            },
            workspace,
        }
    }

    #[must_use]
    pub fn fold_label(collapsed: bool) -> &'static str {
        if collapsed {
            crate::tr!("Развернуть мини-карту", "Expand minimap")
        } else {
            crate::tr!("Свернуть", "Collapse")
        }
    }

    #[must_use]
    pub fn fold_button(&self, collapsed: bool) -> Rect {
        let m = self.minimap;
        if collapsed {
            let width = crate::toolbar::label_width(Self::fold_label(true), 12.).ceil();
            Rect {
                x: m.x + m.w - width,
                y: self.workspace.y - crate::layout::RULER,
                w: width,
                h: crate::layout::RULER,
            }
        } else {
            Rect {
                x: m.x + m.w - 70.,
                y: m.y,
                w: 70.,
                h: 27.,
            }
        }
    }

    #[must_use]
    pub fn at(&self, state: MiniState, x: f32, y: f32) -> Option<PanelHit> {
        if self.fold_button(state.collapsed).contains(x, y) {
            return Some(PanelHit::FoldMini);
        }
        if state.collapsed || !self.minimap.contains(x, y) {
            return None;
        }
        self.table_scale_buttons()
            .into_iter()
            .find(|(_, r)| r.contains(x, y))
            .map(|(hit, _)| hit)
            .or_else(|| self.overview().contains(x, y).then_some(PanelHit::Minimap))
    }

    #[must_use]
    pub fn covers(&self, state: MiniState, x: f32, y: f32) -> bool {
        self.fold_button(state.collapsed).contains(x, y)
            || (!state.collapsed && self.minimap.contains(x, y))
    }

    #[must_use]
    pub fn table_scale_buttons(&self) -> [(PanelHit, Rect); 2] {
        let fold = self.fold_button(false);
        let button = Rect {
            x: fold.x,
            y: fold.y + fold.h + 5.,
            w: 32.,
            h: 28.,
        };
        [
            (
                PanelHit::TableLarger,
                Rect {
                    x: fold.x + fold.w - button.w,
                    ..button
                },
            ),
            (PanelHit::TableSmaller, button),
        ]
    }

    #[must_use]
    pub fn overview(&self) -> Rect {
        let m = self.minimap;
        Rect {
            x: m.x + 5.,
            y: m.y + 5.,
            w: m.w - 80.,
            h: m.h - 10.,
        }
    }
}

/// Base of the marker on the edge nearest the physical top of the display.
#[must_use]
pub fn direction(frame: Rect, turn: u8) -> (f32, f32) {
    let mid = (frame.x + frame.w * 0.5, frame.y + frame.h * 0.5);
    match turn % 4 {
        0 => (mid.0, frame.y),
        1 => (frame.x, mid.1),
        2 => (mid.0, frame.y + frame.h),
        _ => (frame.x + frame.w, mid.1),
    }
}

/// Only the lightweight, transparent hatch changes when the GM paints fog.
#[must_use]
pub fn fog_mask(scene: &Scene) -> Picture {
    use crate::render::{FloorProjection, TavernView};
    let view = TavernView::new(scene, scene.active_floor());
    let grid = scene.grid();
    let longest = grid.cols().max(grid.rows());
    let width = (grid.cols() * 480 / longest).max(1);
    let height = (grid.rows() * 480 / longest).max(1);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    let mut visible = vec![false; width as usize];
    let mut last_row = None;
    for y in 0..height {
        let row = y * grid.rows() / height;
        if last_row != Some(row) {
            for x in 0..width {
                let p = CellPos::new(x * grid.cols() / width, row);
                visible[x as usize] = view.cell(p) != FloorProjection::Hidden;
            }
            last_row = Some(row);
        }
        for x in 0..width {
            let rgba = if visible[x as usize] {
                [0, 0, 0, 0]
            } else if (x + y) % 15 < 3 {
                [125, 137, 151, 165]
            } else {
                [11, 14, 20, 170]
            };
            pixels.extend(rgba);
        }
    }
    Picture {
        width,
        height,
        pixels,
    }
}
