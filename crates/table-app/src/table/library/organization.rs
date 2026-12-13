use super::{
    Button, Ctx, Dialog, Hover, Library, Page, RegistryButton, TileAction, button_pressed,
    tile_pressed,
};
use bevy::prelude::*;
use table_core::{
    registry::{
        TileRect,
        organizer::{self, Control, Organizer},
    },
    screens::search_rect,
};

pub(in crate::table) fn controls(
    lib: &Library,
    page: &Page,
    w: f32,
    h: f32,
) -> Vec<(Control, TileRect)> {
    let mut search = search_rect(w);
    search.y += page.header_offset();
    let base = organizer::controls(
        w,
        h,
        search,
        lib.organization.folders.len(),
        lib.first_folder,
        page.resume,
    );
    if let Some(menu) = lib.sort_menu {
        let options = if menu == Control::Sort {
            [Control::ByName(false), Control::ByName(true)]
        } else {
            [Control::Ascending(false), Control::Ascending(true)]
        };
        let mut result = base;
        let r = *result
            .iter()
            .find(|(c, _)| *c == menu)
            .map_or(&search, |(_, r)| r);
        let mut y = r.y + r.h;
        for option in options {
            result.push((option, TileRect { y, ..r }));
            y += r.h;
        }
        return result;
    }
    base
}

impl Library {
    pub(in crate::table) fn create_folder(&mut self, text: String) {
        if self.organize(|state| state.add_folder(&text)) {
            self.folder = Some(text.trim().to_owned());
            self.first_folder = self.organization.folders.len().saturating_sub(1);
            self.scroll = 0.0;
        } else {
            self.dialog = Some(Dialog::NewFolder { text });
        }
    }

    pub(in crate::table) fn rename_folder(&mut self, original: String, text: String) {
        let selected_scroll = (self.folder.as_deref() == Some(&original)).then_some(self.scroll);
        if self.organize(|state| state.rename_folder(&original, &text)) {
            if let Some(scroll) = selected_scroll {
                self.folder = Some(text.trim().to_owned());
                self.scroll = scroll;
            }
            self.notice = None;
        } else {
            self.dialog = Some(Dialog::RenameFolder {
                name: original,
                text,
            });
        }
    }

    pub(in crate::table) fn delete_folder(&mut self, name: &str) {
        self.organize(|state| state.delete_folder(name));
    }

    pub(super) fn set_organization(&mut self, state: Organizer) {
        if let Some(selected) = &self.folder
            && !selected.is_empty()
            && !state.folders.contains(selected)
        {
            self.folder = Some(String::new());
            self.scroll = 0.0;
        }
        self.organization = state;
    }

    pub(in crate::table) fn organize(
        &mut self,
        f: impl FnOnce(&mut Organizer) -> std::io::Result<()>,
    ) -> bool {
        match Organizer::edit(&self.dir, f) {
            Ok(state) => {
                self.set_organization(state);
                true
            }
            Err(error) => {
                self.notice = Some(error.to_string());
                false
            }
        }
    }
}

fn destination(lib: &Library, c: Control) -> Option<String> {
    match c {
        Control::Unfiled => Some(String::new()),
        Control::Folder(i) => lib.organization.folders.get(i).cloned(),
        _ => None,
    }
}

fn move_scene(lib: &mut Library, file: &str, folder: &str) {
    if lib.organize(|state| state.move_to(file, (!folder.is_empty()).then_some(folder))) {
        lib.notice = None;
    }
}

pub(super) fn choose_folder(lib: &mut Library, choice: table_core::screens::FolderChoice) {
    use table_core::screens::FolderChoice;
    let Some(mut menu) = lib.menu.take() else {
        return;
    };
    match choice {
        FolderChoice::Previous(page) | FolderChoice::Next(page) => {
            menu.kind = super::MenuKind::Destinations(page);
            lib.menu = Some(menu);
        }
        FolderChoice::Unfiled => move_scene(lib, &menu.key, ""),
        FolderChoice::Folder(i) => {
            if let Some(folder) = lib.organization.folders.get(i).cloned() {
                move_scene(lib, &menu.key, &folder);
            }
        }
    }
}

pub(super) fn activate(ctx: &mut Ctx, c: Control) {
    let lib = &mut *ctx.library;
    if matches!(c, Control::Sort | Control::Direction) {
        lib.sort_menu = if lib.sort_menu == Some(c) {
            None
        } else {
            Some(c)
        };
        return;
    }
    lib.sort_menu = None;
    match c {
        Control::Sort | Control::Direction => (),
        Control::Create => {
            lib.dialog = Some(Dialog::NewFolder {
                text: String::new(),
            });
        }
        Control::Resume => {
            if let Some(file) = lib.organization.last.clone() {
                tile_pressed(ctx, TileAction::Open, &file);
            }
        }
        Control::Trash => button_pressed(ctx, Button::Registry(RegistryButton::Trash)),
        Control::ByName(_) | Control::Ascending(_) => {
            lib.organize(|state| {
                if let Control::ByName(by_name) = c
                    && by_name != state.by_name
                {
                    state.by_name = by_name;
                    state.ascending = by_name;
                }
                if let Control::Ascending(ascending) = c {
                    state.ascending = ascending;
                }
                Ok(())
            });
            lib.scroll = 0.0;
        }
        Control::All | Control::Unfiled | Control::Folder(_) => {
            lib.folder = destination(lib, c);
            lib.scroll = 0.0;
        }
    }
}

/// A press becomes a click only on release over the same card. Crossing the
/// drag threshold permanently disarms that click, even when returning to its origin.
pub(super) fn gesture(
    ctx: &mut Ctx,
    mouse: &ButtonInput<MouseButton>,
    hover: Option<Hover>,
    cursor: Vec2,
    keys: &[String],
) -> bool {
    let lib = &mut *ctx.library;
    if let Some((file, start)) = lib.tile_press.clone() {
        if (start.distance(cursor) > 5.0 || lib.drag_position.is_some())
            && lib.drag_position != Some(cursor)
        {
            lib.drag_position = Some(cursor);
        }
        if mouse.just_released(MouseButton::Left) || !mouse.pressed(MouseButton::Left) {
            lib.tile_press = None;
            if lib.drag_position.take().is_some() {
                if let Some(Hover::Organizer(c)) = hover
                    && let Some(folder) = destination(lib, c)
                {
                    move_scene(lib, &file, &folder);
                }
            } else if matches!(hover,Some(Hover::Tile(i)) if keys.get(i)==Some(&file)) {
                tile_pressed(ctx, TileAction::Open, &file);
            }
        }
        return true;
    }
    if mouse.just_pressed(MouseButton::Left)
        && let Some(Hover::Tile(i)) = hover
        && let Some(key) = keys.get(i)
    {
        lib.tile_press = Some((key.clone(), cursor));
        return true;
    }
    false
}
