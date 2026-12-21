//! Navigation uses editor axes even when the physical display is rotated.
use super::{MINIMAP_HEIGHT, PAD, PanelHit, Rect};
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
    pub collapsed: bool,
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
                y: m.y + 3. * (m.h / 4.).min(28.),
                w: 70.,
                h: (m.h / 4.).min(28.) - 1.,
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
            .chain(self.mini_buttons())
            .find(|(_, r)| r.contains(x, y))
            .map(|(hit, _)| hit)
            .or(Some(PanelHit::Minimap))
    }

    #[must_use]
    pub fn covers(&self, state: MiniState, x: f32, y: f32) -> bool {
        self.at(state, x, y).is_some()
            || (!state.collapsed
                && state.view == MiniView::Compare
                && self.comparison().contains(x, y))
    }
    #[must_use]
    pub fn table_scale_buttons(&self) -> [(PanelHit, Rect); 2] {
        let button = Rect {
            x: self.minimap.x + 6.0,
            y: self.minimap.y + ((self.minimap.h - 56.) / 2.).clamp(0., 6.),
            w: 26.0,
            h: 26.0,
        };
        [
            (PanelHit::TableLarger, button),
            (
                PanelHit::TableSmaller,
                Rect {
                    y: button.y + 30.0,
                    ..button
                },
            ),
        ]
    }

    #[must_use]
    pub fn mini_buttons(&self) -> [(PanelHit, Rect); 3] {
        let m = self.minimap;
        let step = (m.h / 4.).min(28.);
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
        let available = m.x - self.workspace.x - 2. * PAD;
        if available >= 140. {
            let w = available.min(m.w);
            Rect {
                x: m.x - PAD - w,
                w,
                ..m
            }
        } else {
            let y = m.y + m.h + PAD;
            Rect {
                y,
                h: m.h.min((self.workspace.y + self.workspace.h - y).max(0.)),
                ..m
            }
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
