//! What the buttons, tiles and dialogs of the menu screens do: open, make, rename and delete
//! scenes and campaigns, copy a scene into a campaign, play it, and save the open scene.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::TryRecvError;

use bevy::prelude::*;
use table_core::campaign::{Campaign, CampaignSceneId, date_of};
use table_core::grid::GridSize;
use table_core::light::LightLevel;
use table_core::registry::parse_tags;
use table_core::scene::{Scene, ThemeId};
use table_core::screens::{CampaignButton, RegistryButton, TileAction};
use table_core::store::{
    free_file_name, import_scene, restore_scene, save_campaign, save_scene, trash_scene,
};

use super::library::{Button, Ctx, Dialog, Library, Opened, Screen};
use super::{Table, open_scene};

/// Size of a new scene in cells: a room of 150 by 100 feet.
const NEW_SCENE: (u32, u32) = (30, 20);

/// Opens the system's dialog for choosing scene files, without stopping the window.
pub(super) fn start_picker(library: &mut Library) {
    if library.picker.is_some() {
        return;
    }
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let files = rfd::FileDialog::new()
            .set_title("Импорт сцен")
            .add_filter("Сцена", &["ron"])
            .pick_files()
            .unwrap_or_default();
        let _ = send.send(files);
    });
    library.picker = Some(Mutex::new(receive));
}

/// Imports what the file dialog chose, once it is closed.
pub(super) fn poll_picker(library: &mut Library) {
    let got = match library
        .picker
        .as_ref()
        .map(|p| p.lock().map(|r| r.try_recv()))
    {
        Some(Ok(Ok(files))) => files,
        Some(Ok(Err(TryRecvError::Empty))) | None => return,
        Some(Ok(Err(TryRecvError::Disconnected)) | Err(_)) => Vec::new(),
    };
    library.picker = None;
    import_files(library, &got);
}

/// Copies scene files into the registry after checking them, and says what came in.
pub(super) fn import_files(library: &mut Library, files: &[PathBuf]) {
    if files.is_empty() {
        return;
    }
    let mut added = Vec::new();
    let mut refused = Vec::new();
    for path in files {
        match import_scene(&library.dir, path) {
            Ok(name) => added.push(name),
            Err(e) => refused.push(format!("{}: {e}", file_label(path))),
        }
    }
    library.reload();
    library.in_trash = false;
    let mut notice = Vec::new();
    if !added.is_empty() {
        notice.push(format!("Добавлено: {}", added.join(", ")));
    }
    if !refused.is_empty() {
        notice.push(format!("Не подошли: {}", refused.join("; ")));
    }
    library.notice = Some(notice.join(". "));
}

fn file_label(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Writes a campaign after a change, saying so when that fails.
fn store_campaign(library: &mut Library, file: &str) -> bool {
    let Some(campaign) = library
        .campaigns
        .iter()
        .find(|(f, _)| f == file)
        .map(|(_, c)| c)
    else {
        return false;
    };
    match save_campaign(&library.campaigns_dir, file, campaign) {
        Ok(()) => true,
        Err(e) => {
            library.notice = Some(format!("Кампания не сохранилась: {e}"));
            false
        }
    }
}

/// Changes the open campaign and writes it.
fn change_campaign(library: &mut Library, change: impl FnOnce(&mut Campaign)) {
    let Some(file) = library.campaign.clone() else {
        return;
    };
    if let Some(campaign) = library.campaign_mut(&file) {
        change(campaign);
        library.previews.clear();
        store_campaign(library, &file);
    }
}

/// Does what the dialog asked, if the answer is yes, and closes it.
pub(super) fn answer_dialog(
    library: &mut Library,
    yes: bool,
    table: Option<&mut Table>,
    images: &mut Assets<Image>,
    screen: &mut Screen,
) {
    let Some(dialog) = library.dialog.take() else {
        return;
    };
    if !yes {
        return;
    }
    match dialog {
        Dialog::Note { cell, text } => {
            if let Some(table) = table {
                write_note(table, cell, &text);
            }
        }
        Dialog::NewCampaign { text } => new_campaign(library, text.trim(), screen),
        Dialog::Players { text } => change_campaign(library, |c| c.players = parse_tags(&text)),
        Dialog::RenameCopy { id, text } => {
            let name = text.trim().to_owned();
            if !name.is_empty() {
                change_campaign(library, |c| {
                    c.rename_scene(id, name);
                });
            }
        }
        Dialog::RemoveCopy { id, .. } => change_campaign(library, |c| {
            c.remove_scene(id);
        }),
        Dialog::RenameCampaign { file, text } => {
            let name = text.trim().to_owned();
            if let (false, Some(c)) = (name.is_empty(), library.campaign_mut(&file)) {
                c.name = name;
                store_campaign(library, &file);
            }
        }
        Dialog::DeleteCampaign { file, name } => {
            library.notice = Some(match trash_scene(&library.campaigns_dir, &file) {
                Ok(()) => format!("Кампания «{name}» в корзине папки «Кампании»"),
                Err(e) => format!("Не вышло: {e}"),
            });
            library.reload();
        }
        other => scene_dialog(library, other),
    }
    let _ = images;
}

/// A note's text written into the cell; an empty text takes the note away.
fn write_note(table: &mut Table, cell: table_core::grid::CellPos, text: &str) {
    let text = text.trim();
    let old = table.session.scene.note_at(cell).map(|n| n.id);
    match (old, text.is_empty()) {
        (Some(id), true) => {
            table.session.scene.remove_note(id);
        }
        (Some(id), false) => {
            table.session.scene.edit_note(id, text);
        }
        (None, false) => {
            // The cell came from the map, so it is inside the scene.
            let _ = table.session.scene.add_note(cell, text);
        }
        (None, true) => {}
    }
}

/// The registry's dialogs: delete, rename, tags.
fn scene_dialog(library: &mut Library, dialog: Dialog) {
    let dir = library.dir.clone();
    let result = match dialog {
        Dialog::DeleteScene { file, name } => {
            trash_scene(&dir, &file).map(|()| format!("«{name}» в корзине; вернуть можно оттуда"))
        }
        Dialog::RenameScene { file, text } => {
            let name = text.trim().to_owned();
            match library.scene(&file).cloned() {
                Some(mut scene) if !name.is_empty() => {
                    scene.name.clone_from(&name);
                    save_scene(&dir, &file, &scene).map(|()| format!("Теперь «{name}»"))
                }
                _ => return,
            }
        }
        Dialog::Tags { file, text } => match library.scene(&file).cloned() {
            Some(mut scene) => {
                scene.tags = parse_tags(&text);
                save_scene(&dir, &file, &scene).map(|()| "Теги сохранены".to_owned())
            }
            None => return,
        },
        _ => return,
    };
    library.reload();
    library.notice = Some(result.unwrap_or_else(|e| format!("Не вышло: {e}")));
}

fn new_campaign(library: &mut Library, name: &str, screen: &mut Screen) {
    let name = if name.is_empty() {
        "Кампания"
    } else {
        name
    };
    let file = free_file_name(&library.campaigns_dir, name);
    if let Err(e) = save_campaign(&library.campaigns_dir, &file, &Campaign::new(name)) {
        library.notice = Some(format!("Кампания не создалась: {e}"));
        return;
    }
    library.reload();
    library.campaign = Some(file);
    *screen = Screen::Campaign;
}

/// Puts a scene on the map and remembers where it is saved.
fn show_on_map(ctx: &mut Ctx, scene: Scene, opened: Opened, editing: bool) {
    let Some(table) = ctx.table.as_deref_mut() else {
        return;
    };
    ctx.library.open = Some(opened.clone());
    ctx.library.saved_copy = Some(scene.clone());
    ctx.library.autosave = table_core::screens::Autosave::default();
    ctx.library.menu = None;
    table.session.in_campaign = matches!(opened, Opened::Campaign { .. });
    open_scene(table, ctx.images, scene);
    // The table stays black until the GM opens the curtain (Space).
    table.session.curtain.close();
    table.session.tools.set_game(!editing);
    super::sync_tools(table);
    *ctx.screen = Screen::Edit;
}

/// Opens a scene of the registry in the editor.
fn open_registry_scene(ctx: &mut Ctx, file: &str) {
    if let Some(scene) = ctx.library.scene(file).cloned() {
        show_on_map(ctx, scene, Opened::Registry(file.to_owned()), true);
    }
}

/// Plays a scene of the open campaign: today's evening starts or goes on, and the next one
/// starts from here.
fn play(ctx: &mut Ctx, id: CampaignSceneId) {
    let Some(file) = ctx.library.campaign.clone() else {
        return;
    };
    let today = date_of(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    );
    let Some(campaign) = ctx.library.campaign_mut(&file) else {
        return;
    };
    campaign.start_session(today);
    if !campaign.open_scene(id) {
        return;
    }
    let Some(scene) = campaign.scene(id).cloned() else {
        return;
    };
    store_campaign(ctx.library, &file);
    show_on_map(ctx, scene, Opened::Campaign { file, id }, false);
}

/// Makes an empty scene under a free name, saves it and opens it.
fn new_scene(ctx: &mut Ctx) {
    let Ok(grid) = GridSize::new(NEW_SCENE.0, NEW_SCENE.1) else {
        return;
    };
    let file = free_file_name(&ctx.library.dir, "Новая сцена");
    let mut scene = Scene::new(file.clone(), grid, ThemeId(0));
    // A new scene is built in the open; the GM hides parts of it for the players later.
    scene.fog_mut().set_all(grid, true);
    scene.ambient = LightLevel::Bright;
    if let Err(e) = save_scene(&ctx.library.dir, &file, &scene) {
        ctx.library.notice = Some(format!("Не вышло создать сцену: {e}"));
        return;
    }
    ctx.library.reload();
    open_registry_scene(ctx, &file);
}

/// Copies a registry scene into the open campaign and plays it.
fn copy_into_campaign(ctx: &mut Ctx, file: &str) {
    let Some(scene) = ctx.library.scene(file).cloned() else {
        return;
    };
    let Some(campaign_file) = ctx.library.campaign.clone() else {
        return;
    };
    let Some(campaign) = ctx.library.campaign_mut(&campaign_file) else {
        return;
    };
    let id = campaign.add_scene_copy(&scene, Some(file.to_owned()));
    ctx.library.picking = false;
    play(ctx, id);
}

/// The way back, by the button in the corner or by Esc: out of picking or the trash first,
/// then one screen up.
pub(super) fn go_back(library: &mut Library, screen: &mut Screen) {
    library.scroll = 0.0;
    if library.picking {
        library.picking = false;
        *screen = Screen::Campaign;
    } else if library.in_trash && *screen == Screen::Registry {
        library.in_trash = false;
    } else {
        *screen = match *screen {
            Screen::Campaign => Screen::Campaigns,
            _ => Screen::Start,
        };
    }
}

/// A button on top of a screen.
pub(super) fn button_pressed(ctx: &mut Ctx, button: Button) {
    let library = &mut *ctx.library;
    match button {
        Button::Registry(RegistryButton::NewScene) => new_scene(ctx),
        Button::Registry(RegistryButton::Import) => start_picker(library),
        Button::Registry(RegistryButton::Trash) => {
            library.in_trash = true;
            library.scroll = 0.0;
        }
        Button::Registry(RegistryButton::Back) | Button::Campaign(CampaignButton::Back) => {
            go_back(library, ctx.screen);
        }
        Button::Campaign(CampaignButton::NewCampaign) => {
            library.dialog = Some(Dialog::NewCampaign {
                text: String::new(),
            });
        }
        Button::Campaign(CampaignButton::AddScene) => {
            library.picking = true;
            library.in_trash = false;
            library.scroll = 0.0;
            *ctx.screen = Screen::Registry;
        }
        Button::Campaign(CampaignButton::Players) => {
            let text = library
                .current_campaign()
                .map(|(_, c)| c.players.join(", "))
                .unwrap_or_default();
            library.dialog = Some(Dialog::Players { text });
        }
        Button::Campaign(CampaignButton::Continue) => {
            if let Some(id) = library.current_campaign().and_then(|(_, c)| c.current()) {
                play(ctx, id);
            }
        }
    }
}

/// A tile's action on the screen it is on.
pub(super) fn tile_pressed(ctx: &mut Ctx, action: TileAction, key: &str) {
    match *ctx.screen {
        Screen::Campaigns => campaign_tile(ctx, action, key),
        Screen::Campaign => {
            if let Ok(n) = key.parse::<u32>() {
                copy_tile(ctx, action, CampaignSceneId(n));
            }
        }
        _ if ctx.library.picking => copy_into_campaign(ctx, key),
        _ => scene_tile(ctx, action, key),
    }
}

fn scene_tile(ctx: &mut Ctx, action: TileAction, file: &str) {
    let library = &mut *ctx.library;
    let file = file.to_owned();
    let scene = library.scene(&file).cloned();
    match (action, scene) {
        (TileAction::Open, Some(_)) => open_registry_scene(ctx, &file),
        (TileAction::Rename, Some(scene)) => {
            library.dialog = Some(Dialog::RenameScene {
                file,
                text: scene.name,
            });
        }
        (TileAction::Tags, Some(scene)) => {
            let text = scene.tags.join(", ");
            library.dialog = Some(Dialog::Tags { file, text });
        }
        (TileAction::Delete, Some(scene)) => {
            library.dialog = Some(Dialog::DeleteScene {
                file,
                name: scene.name,
            });
        }
        (TileAction::Restore, _) => {
            library.notice = Some(match restore_scene(&library.dir, &file) {
                Ok(name) => format!("«{name}» снова в реестре"),
                Err(e) => format!("Не вышло вернуть: {e}"),
            });
            library.reload();
            if library.trash.is_empty() {
                library.in_trash = false;
            }
        }
        _ => {}
    }
}

fn campaign_tile(ctx: &mut Ctx, action: TileAction, file: &str) {
    let library = &mut *ctx.library;
    let name = library
        .campaigns
        .iter()
        .find(|(f, _)| f == file)
        .map(|(_, c)| c.name.clone());
    let Some(name) = name else {
        return;
    };
    let file = file.to_owned();
    match action {
        TileAction::Open => {
            library.campaign = Some(file);
            library.scroll = 0.0;
            *ctx.screen = Screen::Campaign;
        }
        TileAction::Rename => library.dialog = Some(Dialog::RenameCampaign { file, text: name }),
        TileAction::Delete => library.dialog = Some(Dialog::DeleteCampaign { file, name }),
        TileAction::Tags | TileAction::Restore => {}
    }
}

fn copy_tile(ctx: &mut Ctx, action: TileAction, id: CampaignSceneId) {
    let name = ctx
        .library
        .current_campaign()
        .and_then(|(_, c)| c.scene(id))
        .map(|s| s.name.clone());
    let Some(name) = name else {
        return;
    };
    match action {
        TileAction::Open => play(ctx, id),
        TileAction::Rename => ctx.library.dialog = Some(Dialog::RenameCopy { id, text: name }),
        TileAction::Delete => ctx.library.dialog = Some(Dialog::RemoveCopy { id, name }),
        TileAction::Tags | TileAction::Restore => {}
    }
}

/// Writes the open scene where it came from; false when that failed.
pub(super) fn write_open_scene(library: &mut Library, table: &mut Table, now: f64) -> bool {
    let result = match library.open.clone() {
        Some(Opened::Registry(file)) => {
            library.previews.remove(&file);
            save_scene(&library.dir, &file, &table.session.scene)
        }
        Some(Opened::Campaign { file, id }) => {
            if let Some(scene) = library.campaign_mut(&file).and_then(|c| c.scene_mut(id)) {
                *scene = table.session.scene.clone();
            }
            library.previews.clear();
            match library.campaigns.iter().find(|(f, _)| *f == file) {
                Some((_, c)) => save_campaign(&library.campaigns_dir, &file, c),
                None => Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "the campaign of this scene is gone",
                )
                .into()),
            }
        }
        None => Ok(()),
    };
    match result {
        Ok(()) => {
            library.autosave.saved();
            library.saved_copy = Some(table.session.scene.clone());
            if table.session.save_note.is_some() {
                table.session.save_note = None;
            }
            true
        }
        Err(e) => {
            warn!("scene not saved: {e}");
            // The changes keep waiting: tried again in a moment, or at the next Ctrl+S.
            library.autosave.failed(now);
            table.session.save_note = Some(e.to_string());
            false
        }
    }
}
