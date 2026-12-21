//! Navigation uses editor axes even when the physical display is rotated.
use super::{PaletteLayout, PanelHit, Rect};
use crate::{grid::CellPos, preview::Picture, scene::Scene};

#[derive(Default, Copy, Clone, Debug, PartialEq, Eq)]
pub enum MiniView {
    #[default]
    Overview,
    Players,
    Compare,
}

#[derive(Default, Copy, Clone, Debug, PartialEq, Eq)]
pub struct MiniState {
    pub view: MiniView,
    pub locked: bool,
}

impl MiniState {
    #[must_use]
    pub fn can_move_table(self) -> bool {
        !self.locked && self.view != MiniView::Players
    }
    pub fn toggle(&mut self, hit: PanelHit) {
        self.view = match (hit, self.view) {
            (PanelHit::Lock, _) => {
                self.locked = !self.locked;
                return;
            }
            (PanelHit::Players, MiniView::Players) | (PanelHit::Compare, MiniView::Compare) => {
                MiniView::Overview
            }
            (PanelHit::Players, _) => MiniView::Players,
            (PanelHit::Compare, _) => MiniView::Compare,
            _ => return,
        };
    }
}

impl PaletteLayout {
    #[must_use]
    pub fn mini_buttons(&self) -> [(PanelHit, Rect); 3] {
        let m = self.minimap;
        let step = (m.h / 3.).min(28.);
        let button = |row: f32| Rect {
            x: m.x + m.w - 70.,
            y: m.y + step * row,
            w: 70.,
            h: step - 1.,
        };
        [
            (PanelHit::Players, button(0.)),
            (PanelHit::Compare, button(1.)),
            (PanelHit::Lock, button(2.)),
        ]
    }

    #[must_use]
    pub fn overview(&self) -> Rect {
        let m = self.minimap;
        Rect {
            x: m.x + 36.,
            y: m.y + 5.,
            w: m.w - 111.,
            h: m.h - 10.,
        }
    }

    #[must_use]
    pub fn comparison(&self) -> Rect {
        let m = self.minimap;
        Rect {
            x: m.x + m.w + super::PAD + crate::layout::RULER,
            y: m.y,
            w: m.w + 2. * super::PAD,
            h: m.h.max(152.),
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
