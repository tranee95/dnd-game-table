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
    pub fn new(w: f32, h: f32, preview: bool) -> Self {
        let width = w.min(432.0);
        let left = w - width;
        let x = left + 14.0;
        let inner = width - 28.0;
        let footer = h - 54.0;
        let frame_h = if preview {
            (h * 0.28).clamp(66.0, 208.0)
        } else {
            0.0
        };
        let list_top = 142.0;
        let frame_y = footer - frame_h - 28.0;
        let list_end = if preview { frame_y - 24.0 } else { h - 36.0 };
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
            show: rect(x, footer, inner * 0.63, 32.0),
            cancel: rect(x + inner * 0.63 + 6.0, footer, inner * 0.37 - 6.0, 32.0),
            frame: rect(x, frame_y, inner, frame_h),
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
