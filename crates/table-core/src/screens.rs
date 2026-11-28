//! The GM window's screens before the map: the start menu, the scene registry with its
//! buttons, tile menu and dialogs, and when an edited scene is saved. Positions are window
//! pixels with the origin at the top left, like [`TileRect`].

use std::path::PathBuf;

use crate::registry::{TileLayout, TileRect};

/// Height of the registry's top: the title and buttons, then the search field.
pub const HEADER_HEIGHT: f32 = 112.0;
/// Margin around the registry's parts.
pub const MARGIN: f32 = 16.0;
/// Seconds after the last change before an edited scene is saved.
pub const AUTOSAVE_DELAY: f64 = 2.0;
/// Longest scene name or tag line the GM can type.
pub const MAX_TYPED: usize = 80;

const START_BUTTON: (f32, f32) = (380.0, 70.0);
const START_GAP: f32 = 20.0;
const BUTTON_HEIGHT: f32 = 40.0;
const MENU_ITEM: (f32, f32) = (230.0, 32.0);
const DIALOG: (f32, f32) = (460.0, 200.0);

/// The big buttons of the start menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartItem {
    Editor,
    Import,
    Session,
}

impl StartItem {
    pub const ALL: [Self; 3] = [Self::Editor, Self::Import, Self::Session];

    #[must_use]
    pub fn label(self) -> &'static str {
        unimplemented!()
    }

    /// The small line under the label.
    #[must_use]
    pub fn note(self) -> &'static str {
        unimplemented!()
    }

    /// Loading a session comes with campaigns; until then its button is shown greyed.
    #[must_use]
    pub fn enabled(self) -> bool {
        unimplemented!()
    }
}

/// The start buttons in a column in the middle of the window.
#[must_use]
pub fn start_buttons(width: f32, height: f32) -> Vec<(StartItem, TileRect)> {
    let _ = (width, height, START_BUTTON, START_GAP);
    unimplemented!()
}

/// The item whose rectangle holds the point.
#[must_use]
pub fn hit<T: Copy>(items: &[(T, TileRect)], x: f32, y: f32) -> Option<T> {
    let _ = (items, x, y);
    unimplemented!()
}

/// The buttons at the top of the registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryButton {
    NewScene,
    Import,
    Trash,
    Back,
}

/// The registry's buttons, right-aligned on the first line, with their labels. In the trash
/// only the way back is shown.
#[must_use]
pub fn header_buttons(
    width: f32,
    in_trash: bool,
    trash_count: usize,
) -> Vec<(RegistryButton, String, TileRect)> {
    let _ = (width, in_trash, trash_count, BUTTON_HEIGHT);
    unimplemented!()
}

/// The search field under the buttons, across the window.
#[must_use]
pub fn search_rect(width: f32) -> TileRect {
    let _ = width;
    unimplemented!()
}

/// Where the tiles go: everything under the header.
#[must_use]
pub fn tiles_layout(width: f32, height: f32, count: usize, scroll: f32) -> TileLayout {
    let _ = (width, height, count, scroll);
    unimplemented!()
}

/// What the right button's menu on a tile offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileAction {
    Open,
    Rename,
    Tags,
    Delete,
    Restore,
}

impl TileAction {
    #[must_use]
    pub fn label(self) -> &'static str {
        unimplemented!()
    }
}

/// The tile menu: a scene in the registry, or one in the trash.
#[must_use]
pub fn tile_actions(in_trash: bool) -> Vec<TileAction> {
    let _ = in_trash;
    unimplemented!()
}

/// The menu's lines from the click down, moved left or up where it would leave the window.
#[must_use]
pub fn menu_rects(x: f32, y: f32, count: usize, width: f32, height: f32) -> Vec<TileRect> {
    let _ = (x, y, count, width, height, MENU_ITEM);
    unimplemented!()
}

/// The dialog box in the middle of the window, and its "yes" and "no" buttons.
#[must_use]
pub fn dialog_rects(width: f32, height: f32) -> (TileRect, [(bool, TileRect); 2]) {
    let _ = (width, height, DIALOG);
    unimplemented!()
}

/// Typing into a field: printable letters are added, Backspace takes the last one away, and
/// the text stays at most [`MAX_TYPED`] letters.
pub fn edit_text(text: &mut String, typed: &str, backspace: bool) {
    let _ = (text, typed, backspace);
    unimplemented!()
}

/// When to save an edited scene: a while after the last change, so a stroke of the brush is
/// one write and not hundreds.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Autosave {
    changed_at: Option<f64>,
}

impl Autosave {
    /// The scene changed at `now` seconds.
    pub fn changed(&mut self, now: f64) {
        let _ = now;
        unimplemented!()
    }

    /// Unsaved changes wait.
    #[must_use]
    pub fn pending(&self) -> bool {
        unimplemented!()
    }

    /// Time to save: changes wait and none came for [`AUTOSAVE_DELAY`] seconds.
    #[must_use]
    pub fn due(&self, now: f64) -> bool {
        let _ = now;
        unimplemented!()
    }

    /// The scene was written.
    pub fn saved(&mut self) {
        unimplemented!()
    }
}

/// Where the Documents folder may be, most likely first. Windows: the profile's `Documents`,
/// then the one `OneDrive` moves it to. Elsewhere: `XDG_DOCUMENTS_DIR`, then `~/Documents`.
#[must_use]
pub fn documents_candidates(windows: bool, var: impl Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let _ = (windows, var);
    unimplemented!()
}

/// The registry folder inside Documents.
#[must_use]
pub fn registry_dir(documents: PathBuf) -> PathBuf {
    let _ = documents;
    unimplemented!()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(r: TileRect, w: f32, h: f32) -> bool {
        r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= w && r.y + r.h <= h
    }

    #[test]
    fn the_start_menu_has_three_buttons_in_the_middle() {
        let buttons = start_buttons(1280.0, 720.0);
        let items: Vec<StartItem> = buttons.iter().map(|(i, _)| *i).collect();
        assert_eq!(items, StartItem::ALL);
        for (_, r) in &buttons {
            assert!(inside(*r, 1280.0, 720.0));
            assert!((r.x + r.w / 2.0 - 640.0).abs() < 1.0, "centered");
        }
        assert!(
            buttons[0].1.y + buttons[0].1.h <= buttons[1].1.y,
            "in a column"
        );
        let r = buttons[1].1;
        assert_eq!(hit(&buttons, r.x + 5.0, r.y + 5.0), Some(StartItem::Import));
        assert_eq!(hit(&buttons, 2.0, 2.0), None);
        assert_eq!(StartItem::Editor.label(), "Редактор сцен");
        assert!(StartItem::Editor.enabled() && StartItem::Import.enabled());
        assert!(!StartItem::Session.enabled(), "comes with campaigns");
        assert!(!StartItem::Session.note().is_empty());
    }

    #[test]
    fn the_registry_buttons_sit_right_and_the_trash_shows_its_count() {
        let buttons = header_buttons(1280.0, false, 3);
        let kinds: Vec<RegistryButton> = buttons.iter().map(|(b, _, _)| *b).collect();
        assert_eq!(
            kinds,
            [
                RegistryButton::NewScene,
                RegistryButton::Import,
                RegistryButton::Trash,
                RegistryButton::Back
            ]
        );
        assert!(buttons[2].1.contains('3'));
        let last = buttons[3].2;
        assert!((last.x + last.w - (1280.0 - MARGIN)).abs() < 1.0);
        for pair in buttons.windows(2) {
            assert!(pair[0].2.x + pair[0].2.w <= pair[1].2.x, "left to right");
        }
        for (_, label, r) in &buttons {
            assert!(r.w >= label.chars().count() as f32 * 7.0, "{label} fits");
            assert!(r.y + r.h <= search_rect(1280.0).y, "above the search");
        }
        let trash = header_buttons(1280.0, true, 3);
        assert_eq!(trash.len(), 1);
        assert_eq!(trash[0].0, RegistryButton::Back);
    }

    #[test]
    fn tiles_lie_under_the_header() {
        let layout = tiles_layout(1280.0, 720.0, 10, 0.0);
        assert!(layout.top >= HEADER_HEIGHT);
        assert!(layout.top + layout.height <= 720.0);
        assert!((layout.left - MARGIN).abs() < f32::EPSILON);
        assert!(layout.rect(0).y >= search_rect(1280.0).y + search_rect(1280.0).h);
        assert!((tiles_layout(1280.0, 720.0, 10, 50.0).scroll - 50.0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_tile_menu_offers_what_fits_where_the_scene_is() {
        assert_eq!(
            tile_actions(false),
            [
                TileAction::Open,
                TileAction::Rename,
                TileAction::Tags,
                TileAction::Delete
            ]
        );
        assert_eq!(tile_actions(true), [TileAction::Restore]);
        assert_eq!(TileAction::Delete.label(), "Удалить…");
    }

    #[test]
    fn menus_and_dialogs_stay_inside_the_window() {
        let rects = menu_rects(100.0, 100.0, 4, 1280.0, 720.0);
        assert_eq!(rects.len(), 4);
        assert!((rects[0].x - 100.0).abs() < f32::EPSILON && (rects[0].y - 100.0).abs() < 1.0);
        assert!(rects[0].y + rects[0].h <= rects[1].y);
        for r in menu_rects(1270.0, 710.0, 4, 1280.0, 720.0) {
            assert!(inside(r, 1280.0, 720.0), "{r:?}");
        }
        let (dialog, buttons) = dialog_rects(1280.0, 720.0);
        assert!(inside(dialog, 1280.0, 720.0));
        assert!(buttons[0].0 && !buttons[1].0);
        for (_, b) in buttons {
            assert!(b.x >= dialog.x && b.x + b.w <= dialog.x + dialog.w);
            assert!(b.y >= dialog.y && b.y + b.h <= dialog.y + dialog.h);
        }
        assert_eq!(
            hit(&buttons, buttons[1].1.x + 1.0, buttons[1].1.y + 1.0),
            Some(false)
        );
    }

    #[test]
    fn typing_adds_letters_and_backspace_takes_one_away() {
        let mut text = String::from("Таве");
        edit_text(&mut text, "рна", false);
        assert_eq!(text, "Таверна");
        edit_text(&mut text, "", true);
        assert_eq!(text, "Таверн");
        edit_text(&mut text, "\r\t\u{8}", false);
        assert_eq!(text, "Таверн", "control keys are not letters");
        let mut long = String::new();
        edit_text(&mut long, &"я".repeat(200), false);
        assert_eq!(long.chars().count(), MAX_TYPED);
        let mut empty = String::new();
        edit_text(&mut empty, "", true);
        assert_eq!(empty, "");
    }

    #[test]
    fn an_edited_scene_is_saved_a_while_after_the_last_change() {
        let mut save = Autosave::default();
        assert!(!save.pending() && !save.due(100.0));
        save.changed(10.0);
        assert!(save.pending());
        assert!(!save.due(11.0));
        save.changed(11.5);
        assert!(!save.due(13.0), "a new change waits again");
        assert!(save.due(13.5));
        save.saved();
        assert!(!save.pending() && !save.due(20.0));
    }

    #[test]
    fn documents_are_found_in_the_profile_or_onedrive() {
        let vars = |name: &str| match name {
            "USERPROFILE" => Some(r"C:\Users\gm".to_owned()),
            "OneDrive" => Some(r"C:\Users\gm\OneDrive".to_owned()),
            "HOME" => Some("/home/gm".to_owned()),
            _ => None,
        };
        assert_eq!(
            documents_candidates(true, vars),
            [
                PathBuf::from(r"C:\Users\gm").join("Documents"),
                PathBuf::from(r"C:\Users\gm\OneDrive").join("Documents")
            ]
        );
        assert_eq!(
            documents_candidates(false, vars),
            [PathBuf::from("/home/gm").join("Documents")]
        );
        let xdg = |name: &str| match name {
            "XDG_DOCUMENTS_DIR" => Some("/data/docs".to_owned()),
            "HOME" => Some("/home/gm".to_owned()),
            _ => None,
        };
        assert_eq!(
            documents_candidates(false, xdg)[0],
            PathBuf::from("/data/docs")
        );
        assert!(documents_candidates(true, |_| None).is_empty());
        assert_eq!(
            registry_dir(PathBuf::from("docs")),
            PathBuf::from("docs").join("DnD Table").join("Сцены")
        );
    }
}
