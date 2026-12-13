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
    pub names: Vec<String>,
    pub focused_player: usize,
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
        let mut state = Self {
            tab: Tab::Curtains,
            names: Vec::new(),
            focused_player: 0,
            selected,
            page: selected / ROWS,
            confirming: false,
        };
        state.load_players(&campaign.players);
        state
    }
    pub fn load_players(&mut self, players: &[String]) {
        if let Some(name) = self.names.get(self.focused_player) {
            let key = name.trim().to_lowercase();
            if let Some(index) = players
                .iter()
                .position(|player| player.to_lowercase() == key)
            {
                self.focused_player = index;
            }
        }
        players.clone_into(&mut self.names);
        self.ensure_player_field();
    }
    fn ensure_player_field(&mut self) {
        if self.names.is_empty() {
            self.names.push(String::new());
        }
        self.focused_player = self.focused_player.min(self.names.len() - 1);
    }
    pub fn add_player(&mut self) {
        if let Some(index) = self.names.iter().position(|name| name.trim().is_empty()) {
            self.focused_player = index;
        } else {
            self.focused_player = self.names.len();
            self.names.push(String::new());
        }
    }
    pub fn remove_player(&mut self, index: usize) {
        if index >= self.names.len() {
            return;
        }
        self.names.remove(index);
        if index < self.focused_player {
            self.focused_player -= 1;
        }
        self.ensure_player_field();
    }
    pub fn player_page(&mut self, next: bool) {
        let page = self.focused_player / ROWS;
        let page = if next {
            page + 1
        } else {
            page.saturating_sub(1)
        };
        self.focused_player = (page * ROWS).min(self.names.len() - 1);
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
    Player(usize),
    RemovePlayer(usize),
    AddPlayer,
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
            } else {
                controls.push((Action::AddPlayer, rect(w - 196., 88., 180., 32.)));
                let first = state.focused_player / ROWS * ROWS;
                for (slot, index) in (first..state.names.len()).take(ROWS).enumerate() {
                    let y = 128. + slot as f32 * 39.;
                    controls.push((Action::Player(index), rect(16., y, w - 144., 34.)));
                    controls.push((Action::RemovePlayer(index), rect(w - 120., y, 104., 34.)));
                }
                if first > 0 {
                    controls.push((Action::Previous, rect(16., 287., 52., 30.)));
                }
                if first + ROWS < state.names.len() {
                    controls.push((Action::Next, rect(78., 287., 52., 30.)));
                }
            }
            if state.tab == Tab::Players || state.selected.checked_sub(1) != campaign.active_curtain
            {
                controls.push((Action::Apply, rect(w - 198., 336., 182., 36.)));
            }
        }
        Self {
            panel,
            preview,
            controls,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_names_keep_focus_on_the_edited_player_after_removing_duplicates() {
        let mut state = Settings::new(&Campaign::new("Campaign"));
        state.names = ["Mira", "mira", "Bob", "Alice"].map(str::to_owned).to_vec();
        state.focused_player = 2;
        state.load_players(&["Mira", "Bob", "Alice"].map(str::to_owned));
        assert_eq!(state.names[state.focused_player], "Bob");
    }
    #[test]
    fn existing_players_stay_in_order_across_pages_and_removal() {
        let mut campaign = Campaign::new("Campaign");
        campaign.players = (1..=5).map(|n| format!("Player {n}")).collect();
        let mut settings = Settings::new(&campaign);
        settings.tab = Tab::Players;
        assert_eq!(settings.names, campaign.players);
        settings.player_page(true);
        let controls = Layout::new(420., 448., &settings, &campaign).controls;
        assert!(controls.iter().any(|(a, _)| *a == Action::Player(4)));
        settings.remove_player(4);
        assert_eq!(settings.focused_player, 3);
        settings.add_player();
        assert_eq!(settings.focused_player, 4);
        assert!(settings.names[4].is_empty());
        assert_eq!(campaign.players.len(), 5);
    }
}
