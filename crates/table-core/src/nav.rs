//! Where the GM is among the screens before the map, and how the buttons and Esc move them.
//! The program keeps one [`Nav`]; every move is decided here, so it is tested without a window.

use crate::screens::StartItem;

/// What the GM window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Screen {
    #[default]
    Start,
    Registry,
    Campaigns,
    Campaign,
    Edit,
}

impl Screen {
    #[must_use]
    pub const fn allows_update_restart(self, settings_open: bool) -> bool {
        matches!(self, Self::Start) && !settings_open
    }
}

/// The screen, and the two modes the registry screen can be in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Nav {
    pub screen: Screen,
    /// The registry shows the trash.
    pub in_trash: bool,
    /// The registry is shown to choose a scene for the campaign.
    pub picking: bool,
}

impl Nav {
    /// A big button of the start menu was pressed. Returns true when the file dialog for
    /// importing scenes should open as well.
    pub fn start(&mut self, item: StartItem) -> bool {
        self.picking = false;
        self.in_trash = false;
        match item {
            StartItem::Editor => self.screen = Screen::Registry,
            StartItem::Import => {
                self.screen = Screen::Registry;
                return true;
            }
            StartItem::Session => self.screen = Screen::Campaigns,
        }
        false
    }

    /// The trash button of the registry.
    pub const fn open_trash(&mut self) {
        self.in_trash = true;
    }

    /// «Add scene» of a campaign: choose from the registry.
    pub const fn start_picking(&mut self) {
        self.picking = true;
        self.in_trash = false;
        self.screen = Screen::Registry;
    }

    /// A tile of the registry or a campaign was opened into a screen.
    pub const fn open_campaign(&mut self) {
        self.screen = Screen::Campaign;
    }

    /// A scene was picked, or the picking ended another way.
    pub const fn stop_picking(&mut self) {
        self.picking = false;
    }

    /// The trash became empty or an import brought scenes: the plain registry again.
    pub const fn leave_trash(&mut self) {
        self.in_trash = false;
    }

    /// The way back, by the corner button or Esc: out of picking or the trash first, then one
    /// screen up. Returns true when the scroll should go back to the top.
    pub fn back(&mut self) -> bool {
        if self.picking {
            self.picking = false;
            self.screen = Screen::Campaign;
        } else if self.in_trash && self.screen == Screen::Registry {
            self.in_trash = false;
        } else {
            self.screen = match self.screen {
                Screen::Campaign => Screen::Campaigns,
                _ => Screen::Start,
            };
        }
        true
    }

    /// The registry's search field is shown.
    #[must_use]
    pub fn searching(self) -> bool {
        self.screen == Screen::Registry && !self.in_trash
    }

    /// A screen that belongs to the menus, not the map.
    #[must_use]
    pub fn is_menu(self) -> bool {
        matches!(
            self.screen,
            Screen::Registry | Screen::Campaigns | Screen::Campaign
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(screen: Screen) -> Nav {
        Nav {
            screen,
            ..Nav::default()
        }
    }

    #[test]
    fn starts_on_the_start_menu() {
        assert_eq!(Nav::default().screen, Screen::Start);
    }

    #[test]
    fn start_buttons_lead_to_the_registry_and_campaigns() {
        let mut nav = Nav::default();
        assert!(!nav.start(StartItem::Editor));
        assert_eq!(nav.screen, Screen::Registry);
        let mut nav = Nav::default();
        assert!(
            nav.start(StartItem::Import),
            "import also opens the file dialog"
        );
        assert_eq!(nav.screen, Screen::Registry);
        let mut nav = Nav::default();
        nav.start(StartItem::Session);
        assert_eq!(nav.screen, Screen::Campaigns);
    }

    #[test]
    fn the_registry_from_the_start_is_never_picking() {
        let mut nav = Nav {
            screen: Screen::Start,
            picking: true,
            in_trash: true,
        };
        nav.start(StartItem::Editor);
        assert!(!nav.picking);
    }

    #[test]
    fn back_leaves_picking_for_the_campaign() {
        let mut nav = Nav {
            screen: Screen::Registry,
            picking: true,
            in_trash: false,
        };
        assert!(nav.back());
        assert_eq!((nav.screen, nav.picking), (Screen::Campaign, false));
    }

    #[test]
    fn back_leaves_the_trash_for_the_registry() {
        let mut nav = Nav {
            screen: Screen::Registry,
            in_trash: true,
            picking: false,
        };
        nav.back();
        assert_eq!((nav.screen, nav.in_trash), (Screen::Registry, false));
    }

    #[test]
    fn back_goes_one_screen_up() {
        let mut nav = at(Screen::Campaign);
        nav.back();
        assert_eq!(nav.screen, Screen::Campaigns);
        nav.back();
        assert_eq!(nav.screen, Screen::Start);
        let mut nav = at(Screen::Registry);
        nav.back();
        assert_eq!(nav.screen, Screen::Start);
    }

    #[test]
    fn trash_and_picking_toggle() {
        let mut nav = at(Screen::Registry);
        nav.open_trash();
        assert!(nav.in_trash);
        nav.leave_trash();
        assert!(!nav.in_trash);
        let mut nav = at(Screen::Campaign);
        nav.in_trash = true;
        nav.start_picking();
        assert_eq!(
            (nav.screen, nav.picking, nav.in_trash),
            (Screen::Registry, true, false)
        );
        nav.stop_picking();
        assert!(!nav.picking);
    }

    #[test]
    fn opening_a_campaign_shows_its_screen() {
        let mut nav = at(Screen::Campaigns);
        nav.open_campaign();
        assert_eq!(nav.screen, Screen::Campaign);
    }

    #[test]
    fn search_shows_only_on_the_plain_registry() {
        assert!(at(Screen::Registry).searching());
        let trash = Nav {
            screen: Screen::Registry,
            in_trash: true,
            picking: false,
        };
        assert!(!trash.searching());
        assert!(!at(Screen::Start).searching());
    }

    #[test]
    fn menu_screens_are_all_but_start_and_edit() {
        assert!(at(Screen::Registry).is_menu());
        assert!(at(Screen::Campaigns).is_menu());
        assert!(at(Screen::Campaign).is_menu());
        assert!(!at(Screen::Start).is_menu());
        assert!(!at(Screen::Edit).is_menu());
    }
}

#[cfg(test)]
#[test]
fn update_commit_waits_for_home_after_navigation() {
    for screen in [
        Screen::Registry,
        Screen::Campaigns,
        Screen::Campaign,
        Screen::Edit,
    ] {
        assert!(!screen.allows_update_restart(false));
    }
    assert!(!Screen::Start.allows_update_restart(true));
    assert!(Screen::Start.allows_update_restart(false));
}
