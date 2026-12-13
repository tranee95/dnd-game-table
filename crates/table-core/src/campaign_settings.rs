//! Campaign settings dialog geometry and selection.
use crate::{campaign::Campaign, registry::TileRect};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Curtains,
    Players,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    pub tab: Tab,
    pub names: String,
    /// Zero represents the built-in logo.
    pub selected: usize,
    pub page: usize,
    pub confirming: bool,
}
const ROWS: usize = 4;
impl Settings {
    #[must_use]
    pub fn new(campaign: &Campaign) -> Self {
        let selected = campaign.active_curtain.map_or(0, |i| i + 1);
        Self {
            tab: Tab::Curtains,
            names: campaign.players.join(", "),
            selected,
            page: selected / ROWS,
            confirming: false,
        }
    }
    pub fn select(&mut self, row: usize) {
        self.selected = row;
        self.page = row / ROWS;
        self.confirming = false;
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Close,
    Tab(Tab),
    Row(usize),
    Previous,
    Next,
    Add,
    Delete,
    Apply,
    CancelDelete,
    ConfirmDelete,
}
#[derive(Debug)]
pub struct Layout {
    pub panel: TileRect,
    pub content: TileRect,
    pub preview: TileRect,
    pub controls: Vec<(Action, TileRect)>,
}
impl Layout {
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn new(width: f32, height: f32, state: &Settings, campaign: &Campaign) -> Self {
        let w = (width - 24.).clamp(1., 760.);
        let h = 390.;
        let x = (width - w) / 2.;
        let y = (height - h) / 2.;
        let rect = |dx, dy, w, h| TileRect {
            x: x + dx,
            y: y + dy,
            w,
            h,
        };
        let panel = rect(0., 0., w, h);
        let content = rect(16., 128., w - 32., 34.);
        let left = (w - 48.) * 0.42;
        let preview = rect(32. + left, 128., w - left - 48., 162.);
        let mut controls = Vec::new();
        if state.confirming {
            controls.push((Action::CancelDelete, rect(16., 336., 112., 36.)));
            controls.push((Action::ConfirmDelete, rect(w - 146., 336., 130., 36.)));
        } else {
            controls.extend([
                (Action::Close, rect(w - 52., 12., 36., 32.)),
                (Action::Tab(Tab::Curtains), rect(16., 54., 110., 30.)),
                (Action::Tab(Tab::Players), rect(134., 54., 110., 30.)),
            ]);
            if state.tab == Tab::Curtains {
                controls.push((Action::Add, rect(w - 186., 86., 170., 32.)));
                let first = state.page * ROWS;
                for (slot, row) in (first..=campaign.curtains.len()).take(ROWS).enumerate() {
                    controls.push((
                        Action::Row(row),
                        rect(16., 128. + slot as f32 * 39., left, 34.),
                    ));
                }
                if first > 0 {
                    controls.push((Action::Previous, rect(16., 287., 52., 30.)));
                }
                if first + ROWS <= campaign.curtains.len() {
                    controls.push((Action::Next, rect(78., 287., 52., 30.)));
                }
                if state.selected > 0 {
                    controls.push((Action::Delete, rect(16., 336., 126., 36.)));
                }
            }
            if state.tab == Tab::Players || state.selected.checked_sub(1) != campaign.active_curtain
            {
                controls.push((Action::Apply, rect(w - 198., 336., 182., 36.)));
            }
        }
        Self {
            panel,
            content,
            preview,
            controls,
        }
    }
}
