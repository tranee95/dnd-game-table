//! Geometry shared by hit testing and drawing of the campaign scene panel.

use crate::registry::TileRect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Scenes,
    Handouts,
    Audio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelAction {
    Open(Tab),
    Close,
    LiveAudio,
    BodyPage(usize),
}

#[derive(Debug)]
pub struct PanelLayout {
    pub tab: TileRect,
    pub audio: TileRect,
    pub bounds: TileRect,
    pub close: TileRect,
    pub tabs: [TileRect; 3],
    /// Visible area and the page of controls currently positioned behind it.
    pub body: TileRect,
    pub content: TileRect,
    pub page: usize,
    pub last_page: usize,
    pub page_up: TileRect,
    pub page_down: TileRect,
    pub dismiss_preview: TileRect,
    pub search: TileRect,
    pub clear: TileRect,
    pub previous: TileRect,
    pub show: TileRect,
    pub cancel: TileRect,
    pub frame: TileRect,
    pub rows: usize,
    x: f32,
    list_top: f32,
    width: f32,
}

impl PanelLayout {
    #[must_use]
    pub fn new(w: f32, h: f32, bars: Option<f32>, preview: bool) -> Self {
        Self::with_page(w, h, bars, preview, 0)
    }

    #[must_use]
    pub fn with_page(w: f32, h: f32, bars: Option<f32>, preview: bool, page: usize) -> Self {
        use crate::layout::EditorLayout;
        let rect = |x, y, w, h| TileRect { x, y, w, h };
        let right = bars
            .and_then(|top| EditorLayout::new(w, h, top).side)
            .map_or(w, |side| side.x);
        let width = if bars.is_none() {
            (right * 0.55).min(432.0)
        } else {
            right.min(432.0)
        };
        let left = right - width;
        let top = bars.unwrap_or(108.0);
        let bottom = if bars.is_some() { h - 38.0 } else { h };
        let bounds = rect(left, top, width, (bottom - top).max(1.0));
        let body_top = if bars.is_some() { top + 76.0 } else { top };
        let body = if bars.is_some() {
            rect(left, body_top, width, (bottom - body_top).max(1.0))
        } else {
            rect(0.0, body_top, w, (bottom - body_top).max(1.0))
        };
        let (content, page, last_page) = content_page(body, page);
        let body_top = content.y;
        let bottom = body_top + content.h;
        let x = left + 14.0;
        let inner = width - 28.0;
        let footer = bottom - 48.0;
        let frame_h = if preview {
            (content.h * 0.25)
                .clamp(50.0, 208.0)
                .min((body.h / 2.0).max(1.0))
        } else {
            0.0
        };
        let list_top = body_top + 108.0;
        let frame_y = footer - frame_h - 8.0;
        let list_end = if preview {
            frame_y - 30.0
        } else {
            bottom - 24.0
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let rows = ((list_end - list_top) / 31.0).max(0.0) as usize;
        let audio_width = (w - 128.0).clamp(1.0, 360.0);
        let tabs_y = bars.map_or(68.0, |y| y + 39.0);
        let pager_width = if last_page > 0 { 76.0 } else { 0.0 };
        let tabs_width = if bars.is_some() {
            inner
        } else {
            (right - 28.0).min(432.0) - pager_width
        };
        let tabs_left = if bars.is_some() {
            x
        } else {
            right - 14.0 - tabs_width - pager_width
        };
        let short = (tabs_width - 12.0) * 0.25;
        let long = tabs_width - 12.0 - 2.0 * short;
        Self {
            tab: rect(w - 110.0, h - 34.0, 102.0, 28.0),
            audio: rect(w - 118.0 - audio_width, h - 34.0, audio_width, 28.0),
            tabs: [
                rect(tabs_left, tabs_y, short, 30.0),
                rect(tabs_left + short + 6.0, tabs_y, long, 30.0),
                rect(tabs_left + short + long + 12.0, tabs_y, short, 30.0),
            ],
            bounds,
            body,
            content,
            page,
            last_page,
            page_up: rect(
                bars.map_or(right - 84.0, |_| right - 126.0),
                bars.map_or(tabs_y, |y| y + 4.0),
                32.0,
                28.0,
            ),
            page_down: rect(
                bars.map_or(right - 46.0, |_| right - 88.0),
                bars.map_or(tabs_y, |y| y + 4.0),
                32.0,
                28.0,
            ),
            close: rect(right - 42.0, top + 4.0, 30.0, 28.0),
            search: rect(x, body_top + 32.0, inner - 36.0, 30.0),
            clear: rect(right - 48.0, body_top + 32.0, 34.0, 30.0),
            previous: rect(x, body_top + 70.0, inner, 28.0),
            show: rect(x, footer, inner * 0.63, 32.0),
            cancel: rect(x + inner * 0.63 + 6.0, footer, inner * 0.37 - 6.0, 32.0),
            dismiss_preview: rect(right - 44.0, frame_y - 29.0, 30.0, 26.0),
            frame: rect(x, frame_y, inner, frame_h),
            rows,
            x,
            list_top,
            width: inner,
        }
    }

    /// Header and footer navigation affects only the GM workspace.
    #[must_use]
    pub fn navigation(&self, live: bool, open: Option<Tab>, x: f32, y: f32) -> Option<PanelAction> {
        if live && self.tab.contains(x, y) {
            return Some(if open == Some(Tab::Scenes) {
                PanelAction::Close
            } else {
                PanelAction::Open(Tab::Scenes)
            });
        }
        if live && self.audio.contains(x, y) {
            return Some(PanelAction::LiveAudio);
        }
        if live && open.is_some() && self.close.contains(x, y) {
            return Some(PanelAction::Close);
        }
        if open.is_some() && self.page > 0 && self.page_up.contains(x, y) {
            return Some(PanelAction::BodyPage(self.page - 1));
        }
        if open.is_some() && self.page < self.last_page && self.page_down.contains(x, y) {
            return Some(PanelAction::BodyPage(self.page + 1));
        }
        if live && open.is_none() {
            return None;
        }
        self.tabs
            .iter()
            .zip([Tab::Scenes, Tab::Handouts, Tab::Audio])
            .find(|(rect, _)| rect.contains(x, y))
            .map(|(_, tab)| PanelAction::Open(tab))
    }

    #[must_use]
    pub fn preview_title(&self) -> TileRect {
        TileRect {
            x: self.frame.x,
            y: self.dismiss_preview.y,
            w: (self.dismiss_preview.x - self.frame.x).max(0.0),
            h: self.dismiss_preview.h,
        }
    }

    /// Name and optional preparation badge between the interactive row controls.
    #[must_use]
    pub fn row_labels(
        &self,
        index: usize,
        reorder: bool,
        today: bool,
    ) -> (TileRect, Option<TileRect>) {
        let (row, drag, action) = self.row(index);
        let x = if reorder { drag.x + drag.w } else { row.x };
        let marker = (today && !reorder).then_some(TileRect {
            x: action.x - 84.0,
            w: 84.0,
            ..row
        });
        let end = marker.map_or(action.x, |m| m.x);
        (
            TileRect {
                x,
                w: (end - x).max(0.0),
                ..row
            },
            marker,
        )
    }

    #[must_use]
    pub fn row(&self, index: usize) -> (TileRect, TileRect, TileRect) {
        #[allow(clippy::cast_precision_loss)]
        let y = self.list_top + index as f32 * 31.0;
        let rect = |x, w| TileRect { x, y, w, h: 28.0 };
        (
            rect(self.x, self.width),
            rect(self.x, 32.0),
            rect(self.x + self.width - 36.0, 36.0),
        )
    }
}

fn content_page(body: TileRect, page: usize) -> (TileRect, usize, usize) {
    // The smallest content page fits a row, paging and the two audio action rows.
    // Overlap successive screens so a control crossing a boundary remains reachable.
    let content_height = body.h.max(420.0);
    let step = (body.h - 64.0).max(body.h / 2.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let last_page = ((content_height - body.h) / step).ceil() as usize;
    let page = page.min(last_page);
    #[allow(clippy::cast_precision_loss)]
    let offset = (page as f32 * step).min(content_height - body.h);
    let content = TileRect {
        y: body.y - offset,
        h: content_height,
        ..body
    };
    (content, page, last_page)
}
