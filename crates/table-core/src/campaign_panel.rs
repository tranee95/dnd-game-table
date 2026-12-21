//! Geometry shared by hit testing and drawing of the campaign scene panel.

use crate::campaign::{Campaign, CampaignSceneId};
use crate::grid::GridSize;
use crate::registry::TileRect;
use crate::toolbar::Rect;
use crate::viewport::Viewport;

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
    BodyPage(usize),
}

/// Centered in the GM workspace between the toolbar and the right-hand list.
#[derive(Debug, Clone, Copy)]
pub struct PrivatePreviewLayout {
    pub frame: TileRect,
    pub close: TileRect,
    pub show: TileRect,
}

impl PrivatePreviewLayout {
    #[must_use]
    pub fn in_workspace(map: Rect, list_left: f32) -> Self {
        let right = (map.x + map.w).min(list_left);
        let w = (right - map.x - 12.0).clamp(1.0, 680.0);
        let control_h = ((map.h - 70.0) * 0.5).clamp(20.0, 32.0);
        let h = (map.h - 2.0 * (control_h + 3.0)).clamp(1.0, 440.0);
        let x = (right + map.x - w) * 0.5;
        let y = map.y + (map.h - h) * 0.5;
        let frame = TileRect { x, y, w, h };
        let close = TileRect {
            x: x + w - 30.0,
            y: y - control_h - 2.0,
            w: 30.0,
            h: control_h,
        };
        let show = TileRect {
            x,
            y: y + h + 3.0,
            w,
            h: control_h,
        };
        Self { frame, close, show }
    }
}

/// Fits the complete map in square cells, then projects the same entry viewport used by `open_scene`.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn map_and_player_frame(
    bounds: TileRect,
    grid: GridSize,
    viewport: Viewport,
) -> (TileRect, TileRect) {
    let cols = grid.cols() as f32;
    let rows = grid.rows() as f32;
    let cell = (bounds.w / cols).min(bounds.h / rows);
    let w = cols * cell;
    let h = rows * cell;
    let map = TileRect {
        x: bounds.x + (bounds.w - w) * 0.5,
        y: bounds.y + (bounds.h - h) * 0.5,
        w,
        h,
    };
    let shown = viewport.for_scene(grid).shown(grid);
    let players = TileRect {
        x: map.x + shown.first.x as f32 * cell,
        y: map.y + shown.first.y as f32 * cell,
        w: shown.cols as f32 * cell,
        h: shown.rows as f32 * cell,
    };
    (map, players)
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
    pub preview: PrivatePreviewLayout,
    pub search: TileRect,
    pub clear: TileRect,
    pub previous: TileRect,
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
    pub fn with_page(w: f32, h: f32, bars: Option<f32>, _preview: bool, page: usize) -> Self {
        use crate::layout::EditorLayout;
        let rect = |x, y, w, h| TileRect { x, y, w, h };
        let editor = bars.map(|top| EditorLayout::new(w, h, top));
        let right = w;
        let workspace = w - editor.and_then(|e| e.side).map_or(0.0, |s| s.w);
        let width = (workspace * 0.55).min(432.0);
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
        let map = editor.map_or(
            Rect {
                x: 0.0,
                y: top,
                w,
                h: bounds.h,
            },
            |e| e.map,
        );
        let preview = PrivatePreviewLayout::in_workspace(map, left);
        let list_top = body_top + 108.0;
        let list_end = bottom - 24.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let rows = ((list_end - list_top) / 31.0).max(0.0) as usize;
        let audio_width = (w - 800.0).clamp(90.0, 360.0);
        let button_height = 28.0;
        let button_y = h - crate::layout::STATUS_LINE_HEIGHT.midpoint(button_height);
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
            tab: rect(w - 110.0, button_y, 102.0, button_height),
            audio: rect(
                w - 118.0 - audio_width,
                button_y,
                audio_width,
                button_height,
            ),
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
            preview,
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
            return Some(if open.is_some() {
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
            x: self.preview.frame.x,
            y: self.preview.close.y,
            w: (self.preview.close.x - self.preview.frame.x).max(0.0),
            h: self.preview.close.h,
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
