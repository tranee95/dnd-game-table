//! Geometry shared by hit testing and drawing of the campaign scene panel.

use crate::registry::TileRect;

/// Centered in the GM workspace between the toolbar and the right-hand list.
#[derive(Debug, Clone, Copy)]
pub struct PrivatePreviewLayout {
    pub frame: TileRect,
    pub close: TileRect,
    pub show: TileRect,
}

impl PrivatePreviewLayout {
    #[must_use]
    pub fn new(right: f32, height: f32) -> Self {
        let w = (right - 24.0).clamp(1.0, 680.0);
        let h = (height - 182.0).clamp(1.0, 440.0);
        let x = (right - w) * 0.5;
        let y = (height - h) * 0.5;
        let frame = TileRect { x, y, w, h };
        let close = TileRect {
            x: x + w - 30.0,
            y: y - 32.0,
            w: 30.0,
            h: 30.0,
        };
        let show = TileRect {
            x,
            y: y + h + 3.0,
            w,
            h: 32.0,
        };
        Self { frame, close, show }
    }
}

#[derive(Debug)]
pub struct PanelLayout {
    pub tab: TileRect,
    pub audio: TileRect,
    pub bounds: TileRect,
    pub close: TileRect,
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
    pub fn new(w: f32, h: f32, _preview: bool) -> Self {
        let width = (w * 0.55).min(432.0);
        let left = w - width;
        let x = left + 14.0;
        let inner = width - 28.0;
        let preview = PrivatePreviewLayout::new(left, h);
        let list_top = 142.0;
        let list_end = h - 36.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let rows = ((list_end - list_top) / 31.0).max(0.0) as usize;
        let rect = |x, y, w, h| TileRect { x, y, w, h };
        let audio_width = (w - 128.0).clamp(1.0, 360.0);
        Self {
            tab: rect(w - 110.0, h - 34.0, 102.0, 28.0),
            audio: rect(w - 118.0 - audio_width, h - 34.0, audio_width, 28.0),
            bounds: rect(left, 0.0, width, h),
            close: rect(w - 44.0, 10.0, 30.0, 28.0),
            search: rect(x, 68.0, inner - 36.0, 30.0),
            clear: rect(w - 48.0, 68.0, 34.0, 30.0),
            previous: rect(x, 104.0, inner, 28.0),
            show: preview.show,
            cancel: preview.close,
            frame: preview.frame,
            rows,
            x,
            list_top,
            width: inner,
        }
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
