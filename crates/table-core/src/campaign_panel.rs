//! Geometry shared by hit testing and drawing of the campaign scene panel.

use crate::campaign::{Campaign, CampaignSceneId};
use crate::registry::TileRect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row<'a> {
    Today,
    All,
    NoLocations,
    NoMatches,
    Scene {
        id: CampaignSceneId,
        name: &'a str,
        today: bool,
        reorder: bool,
    },
}

#[must_use]
pub fn rows<'a>(campaign: &'a Campaign, search: &str) -> Vec<Row<'a>> {
    let scene_row = |id, name, reorder| Row::Scene {
        id,
        name,
        today: campaign.today().contains(&id),
        reorder,
    };
    let filtering = !search.trim().is_empty();
    let mut list = Vec::new();
    if !filtering {
        list.push(Row::Today);
        list.extend(
            campaign
                .today()
                .iter()
                .filter_map(|&id| Some(scene_row(id, &campaign.scene(id)?.name, true))),
        );
    }
    list.push(Row::All);
    if campaign.scenes().is_empty() {
        list.push(Row::NoLocations);
    } else if filtering {
        let mut matches = campaign.search_scenes(search).peekable();
        if matches.peek().is_none() {
            list.push(Row::NoMatches);
        }
        list.extend(matches.map(|copy| scene_row(copy.id, &copy.scene.name, false)));
    } else {
        list.extend(
            campaign
                .scenes()
                .iter()
                .map(|copy| scene_row(copy.id, &copy.scene.name, false)),
        );
    }
    list
}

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
    SceneList,
}

/// Centered in the GM workspace between the toolbar and the right-hand list.
#[derive(Debug, Clone, Copy)]
struct PrivatePreviewLayout {
    pub frame: TileRect,
    pub close: TileRect,
    pub show: TileRect,
}

impl PrivatePreviewLayout {
    #[must_use]
    fn beside(list: TileRect) -> Self {
        let right = list.x;
        let height = list.h;
        let w = (right - 24.0).clamp(1.0, 680.0);
        let h = (height - 182.0).clamp(1.0, 440.0);
        let x = (right - w) * 0.5;
        let y = list.y + (height - h) * 0.5;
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
    pub tabs: [TileRect; 3],
    pub body: TileRect,
    pub dismiss_preview: TileRect,
    pub search: TileRect,
    pub clear: TileRect,
    pub previous: TileRect,
    pub show: TileRect,
    pub frame: TileRect,
    pub rows: usize,
    x: f32,
    list_top: f32,
    width: f32,
}

impl PanelLayout {
    #[must_use]
    pub fn new(w: f32, h: f32, bars: Option<f32>, _preview: bool) -> Self {
        use crate::layout::EditorLayout;
        let rect = |x, y, w, h| TileRect { x, y, w, h };
        let right = bars
            .and_then(|top| EditorLayout::new(w, h, top).side)
            .map_or(w, |side| side.x);
        let width = (right * 0.55).min(432.0);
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
        let x = left + 14.0;
        let inner = width - 28.0;
        let preview = PrivatePreviewLayout::beside(bounds);
        let list_top = body_top + 108.0;
        let list_end = bottom - 24.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let rows = ((list_end - list_top) / 31.0).max(0.0) as usize;
        let audio_width = (w - 320.0).clamp(76.0, 360.0);
        let button_height = 28.0;
        let button_y = h - (crate::layout::STATUS_LINE_HEIGHT + button_height) / 2.0;
        let tabs_y = bars.map_or(68.0, |y| y + 39.0);
        let short = (inner - 12.0) * 0.25;
        let long = inner - 12.0 - 2.0 * short;
        Self {
            tab: rect(w - 110.0, button_y, 102.0, button_height),
            audio: rect(
                w - 118.0 - audio_width,
                button_y,
                audio_width,
                button_height,
            ),
            tabs: [
                rect(x, tabs_y, short, 30.0),
                rect(x + short + 6.0, tabs_y, long, 30.0),
                rect(x + short + long + 12.0, tabs_y, short, 30.0),
            ],
            bounds,
            body,
            close: rect(right - 42.0, top + 4.0, 30.0, 28.0),
            search: rect(x, body_top + 32.0, inner - 36.0, 30.0),
            clear: rect(right - 48.0, body_top + 32.0, 34.0, 30.0),
            previous: rect(x, body_top + 70.0, inner, 28.0),
            show: preview.show,
            dismiss_preview: preview.close,
            frame: preview.frame,
            rows,
            x,
            list_top,
            width: inner,
        }
    }

    /// Header and footer navigation affects only the GM workspace.
    #[must_use]
    pub fn navigation(&self, live: bool, open: Option<Tab>, x: f32, y: f32) -> Option<PanelAction> {
        if self.tab.contains(x, y) {
            if live {
                return Some(if open == Some(Tab::Scenes) {
                    PanelAction::Close
                } else {
                    PanelAction::Open(Tab::Scenes)
                });
            }
            if open.is_none() {
                return Some(PanelAction::SceneList);
            }
        }
        if live && self.audio.contains(x, y) {
            return Some(PanelAction::LiveAudio);
        }
        if live && open.is_some() && self.close.contains(x, y) {
            return Some(PanelAction::Close);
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
