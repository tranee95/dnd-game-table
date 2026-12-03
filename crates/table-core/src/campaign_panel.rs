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
        use crate::layout::EditorLayout;
        let rect = |x, y, w, h| TileRect { x, y, w, h };
        let right = bars
            .and_then(|top| EditorLayout::new(w, h, top).side)
            .map_or(w, |side| side.x);
        let width = right.min(432.0);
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
        let footer = bottom - 48.0;
        let frame_h = if preview {
            (body.h * 0.25).clamp(50.0, 208.0)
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
        let short = (inner - 12.0) * 0.25;
        let long = inner - 12.0 - 2.0 * short;
        Self {
            tab: rect(w - 110.0, h - 34.0, 102.0, 28.0),
            audio: rect(w - 118.0 - audio_width, h - 34.0, audio_width, 28.0),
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
