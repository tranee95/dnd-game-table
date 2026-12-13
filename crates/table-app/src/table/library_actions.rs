//! What the buttons, tiles and dialogs of the menu screens do: open, make, rename and delete
//! scenes and campaigns, copy a scene into a campaign, play it, and save the open scene.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::TryRecvError;

use bevy::prelude::*;
use table_core::campaign::{Campaign, CampaignSceneId, date_of};
use table_core::files::{FileError, campaign_to_ron, scene_to_ron};
use table_core::grid::GridSize;
use table_core::light::LightLevel;
use table_core::registry::parse_tags;
use table_core::scene::{Scene, ThemeId};
use table_core::screens::{
    CampaignButton, FloorAction, RegistryButton, SceneField, TileAction, new_scene_size,
};
use table_core::store::{
    add_registry_campaign_entry, create_campaign, create_scene, free_file_name, read_scene,
    restore_scene, save_campaign, save_scene, trash_campaign, trash_scene,
};

use super::library::{Button, Ctx, Dialog, Library, Opened, Screen, navigate};
use super::{Table, open_scene};
use table_core::nav::Nav;

/// Opens the system's dialog for choosing scene files, without stopping the window.
pub(super) fn start_picker(library: &mut Library) {
    if library.picker.is_some() {
        return;
    }
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let files = rfd::FileDialog::new()
            .set_title(crate::tr!("Импорт сцен", "Import scenes"))
            .add_filter(crate::tr!("Сцена", "Scene"), &["ron"])
            .pick_files()
            .unwrap_or_default();
        let _ = send.send(files);
    });
    library.picker = Some(Mutex::new(receive));
}

/// Imports what the file dialog chose, once it is closed.
pub(super) fn poll_picker(library: &mut Library) -> bool {
    let got = match library
        .picker
        .as_ref()
        .map(|p| p.lock().map(|r| r.try_recv()))
    {
        Some(Ok(Ok(files))) => files,
        Some(Ok(Err(TryRecvError::Empty))) | None => return false,
        Some(Ok(Err(TryRecvError::Disconnected)) | Err(_)) => Vec::new(),
    };
    library.picker = None;
    import_files(library, &got)
}

use table_core::campaign::CampaignCurtain;
use table_core::campaign_settings::{Action as SettingAction, Settings as CampaignSettings, Tab};
type CurtainResult = Option<Result<CampaignCurtain, String>>;
pub(super) struct CurtainPicker {
    file: String,
    receiver: Mutex<std::sync::mpsc::Receiver<CurtainResult>>,
}

fn start_curtain_picker(library: &mut Library, file: String) {
    let (send, receive) = std::sync::mpsc::channel();
    library.curtain_picker = Some(CurtainPicker {
        file,
        receiver: Mutex::new(receive),
    });
    std::thread::spawn(move || {
        let result = rfd::FileDialog::new()
            .set_title(crate::tr!(
                "Выбрать изображение шторки",
                "Choose curtain image"
            ))
            .add_filter("PNG / JPEG", &["png", "jpg", "jpeg"])
            .pick_file()
            .map(|path| {
                super::image_board::load_handout(&path).map(|image| CampaignCurtain {
                    name: file_label(&path),
                    image,
                })
            });
        let _ = send.send(result);
    });
}

pub(super) fn poll_curtain(library: &mut Library) {
    let Some(picker) = &library.curtain_picker else {
        return;
    };
    let result = picker.receiver.lock().ok().map(|r| r.try_recv());
    if matches!(result, Some(Err(TryRecvError::Empty))) {
        return;
    }
    let file = picker.file.clone();
    library.curtain_picker = None;
    if let Some(Ok(Some(result))) = result {
        let imported = result.and_then(|curtain| {
            update_campaign(library, &file, |campaign| {
                campaign.curtains.push(curtain);
                campaign.curtains.len()
            })
        });
        match imported {
            Ok(row) => {
                if library.campaign.as_ref() == Some(&file)
                    && let Some(Dialog::CampaignSettings(state)) = &mut library.dialog
                {
                    state.select(row);
                }
                library.notice = None;
            }
            Err(error) => library.notice = Some(error),
        }
    }
}

/// Copies scene files into the registry after checking them, and says what came in.
pub(super) fn import_files(library: &mut Library, files: &[PathBuf]) -> bool {
    if files.is_empty() {
        return false;
    }
    let mut added = Vec::new();
    let mut refused = Vec::new();
    for path in files {
        let result = read_scene(path)
            .map_err(|e| e.to_string())
            .and_then(|scene| {
                let name = free_file_name(&library.dir, &scene.name);
                save_registry_entry(library, &name, &scene).map(|_| name)
            });
        match result {
            Ok(name) => added.push(name),
            Err(e) => refused.push(format!("{}: {e}", file_label(path))),
        }
    }
    library.reload();
    library.in_trash = false;
    let mut notice = Vec::new();
    if !added.is_empty() {
        notice.push(crate::tr_format!(
            "Добавлено: {}",
            "Imported: {}",
            added.join(", ")
        ));
    }
    if !refused.is_empty() {
        notice.push(crate::tr_format!(
            "Не подошли: {}",
            "Skipped: {}",
            refused.join("; ")
        ));
    }
    library.notice = Some(notice.join(". "));
    !added.is_empty()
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
            library.notice = Some(crate::tr_format!(
                "Кампания не сохранилась: {e}",
                "Could not save campaign: {e}"
            ));
            false
        }
    }
}

pub(super) fn floor_action(ctx: &mut Ctx, action: FloorAction) {
    let Some(table) = ctx.table.as_deref_mut() else {
        return;
    };
    let session = &mut table.session;
    let floor = session.scene.floor();
    let text = match action {
        FloorAction::Below | FloorAction::Above => {
            if let Some(next) = session.scene.adjacent_floor(action == FloorAction::Above) {
                session.select_floor(next);
            }
            ctx.library.dialog = None;
            return;
        }
        FloorAction::Preview => {
            ctx.library.dialog = Some(Dialog::FloorPreview);
            return;
        }
        FloorAction::ShowOnTable => {
            session.show_selected_floor();
            ctx.library.dialog = None;
            return;
        }
        FloorAction::ToggleContour => {
            session.show_lower_floor = !session.show_lower_floor;
            ctx.library.dialog = None;
            return;
        }
        FloorAction::Delete => {
            if session.scene.floors().len() > 1 {
                ctx.library.dialog = Some(Dialog::DeleteFloor {
                    index: session.scene.active_floor(),
                    name: floor.name.clone(),
                });
            }
            return;
        }
        FloorAction::Add | FloorAction::AddBelow => String::new(),
        FloorAction::Rename => floor.name.clone(),
    };
    ctx.library.dialog = Some(Dialog::FloorValue {
        action,
        text,
        error: None,
    });
}

fn apply_floor_value(ctx: &mut Ctx, action: FloorAction, text: String) {
    let Some(table) = ctx.table.as_deref_mut() else {
        return;
    };
    let session = &mut table.session;
    session.finish_edit();
    let result = if matches!(action, FloorAction::Add | FloorAction::AddBelow) {
        session.try_insert_floor(&text, action == FloorAction::Add, |scene| {
            check_floor_save(ctx.library, scene)
        })
    } else {
        session.begin_edit();
        let valid = session.scene.rename_floor(&text);
        session.finish_edit();
        Ok(valid)
    };
    let error = match result {
        Ok(true) => {
            ctx.library.dialog = None;
            return;
        }
        Ok(false) => crate::tr!("Введите имя этажа", "Enter a floor name").to_owned(),
        Err(FileError::TooLarge { .. }) => crate::tr!(
            "С новым этажом файл превысит предел 64 МиБ",
            "The new floor would exceed the 64 MiB file limit"
        )
        .to_owned(),
        Err(error) => crate::tr_format!(
            "Не удалось добавить этаж: {error}",
            "Could not add floor: {error}"
        ),
    };
    ctx.library.dialog = Some(Dialog::FloorValue {
        action,
        text,
        error: Some(error),
    });
}

fn check_floor_save(library: &Library, candidate: &Scene) -> Result<(), FileError> {
    let Some(Opened::Campaign { file, id }) = &library.open else {
        return scene_to_ron(candidate).map(drop);
    };
    let missing = || FileError::Invalid("campaign scene is missing".to_owned());
    let mut campaign = library
        .campaigns
        .iter()
        .find(|(key, _)| key == file)
        .map(|(_, campaign)| campaign.clone())
        .ok_or_else(missing)?;
    *campaign.scene_mut(*id).ok_or_else(missing)? = candidate.clone();
    campaign_to_ron(&campaign).map(drop)
}

/// Changes the open campaign and writes it.
fn change_campaign(library: &mut Library, change: impl FnOnce(&mut Campaign)) {
    let Some(file) = library.campaign.clone() else {
        return;
    };
    if let Err(error) = update_campaign(library, &file, change) {
        library.notice = Some(error);
    }
}

fn update_campaign<T>(
    library: &mut Library,
    file: &str,
    change: impl FnOnce(&mut Campaign) -> T,
) -> Result<T, String> {
    let dir = library.campaigns_dir.clone();
    let campaign = library
        .campaign_mut(file)
        .ok_or_else(|| crate::tr!("Кампания недоступна", "Campaign unavailable").to_owned())?;
    let mut updated = campaign.clone();
    let result = change(&mut updated);
    save_campaign(&dir, file, &updated).map_err(|e| {
        crate::tr_format!(
            "Кампания не сохранилась: {e}",
            "Could not save campaign: {e}"
        )
    })?;
    *campaign = updated;
    library.previews.clear();
    Ok(result)
}

pub(super) fn campaign_setting(library: &mut Library, action: SettingAction) {
    let Some(file) = library.campaign.clone() else {
        return;
    };
    let Some(Dialog::CampaignSettings(mut state)) = library.dialog.take() else {
        return;
    };
    library.notice = None;
    match action {
        SettingAction::Close => return,
        SettingAction::Tab(tab) => state.tab = tab,
        SettingAction::Row(row) => state.select(row),
        SettingAction::AddPlayer => state.add_player(),
        SettingAction::Player(row) => state.focused_player = row,
        SettingAction::RemovePlayer(row) => state.remove_player(row),
        SettingAction::Previous | SettingAction::Next if state.tab == Tab::Players => {
            state.player_page(action == SettingAction::Next);
        }
        SettingAction::Previous => state.page = state.page.saturating_sub(1),
        SettingAction::Next => state.page += 1,
        SettingAction::Add => start_curtain_picker(library, file),
        SettingAction::Delete => state.confirming = true,
        SettingAction::CancelDelete => state.confirming = false,
        SettingAction::ConfirmDelete => {
            if let Some(i) = state.selected.checked_sub(1) {
                match update_campaign(library, &file, |c| {
                    c.remove_curtain(i);
                    c.active_curtain.map_or(0, |i| i + 1)
                }) {
                    Ok(row) => state.select(row),
                    Err(e) => library.notice = Some(e),
                }
            }
        }
        SettingAction::Apply => {
            library.notice = update_campaign(library, &file, |c| match state.tab {
                Tab::Players => {
                    c.players =
                        table_core::registry::unique_names(state.names.iter().map(String::as_str));
                }
                Tab::Curtains => c.active_curtain = state.selected.checked_sub(1),
            })
            .err();
            if library.notice.is_none()
                && state.tab == Tab::Players
                && let Some((_, campaign)) = library.current_campaign()
            {
                state.load_players(&campaign.players);
                library.notice =
                    Some(crate::tr!("Список игроков сохранён", "Players saved").into());
            }
        }
    }
    library.dialog = Some(Dialog::CampaignSettings(state));
}

/// Does what the dialog asked, if the answer is yes, and closes it.
pub(super) fn answer_dialog(ctx: &mut Ctx, yes: bool) {
    if let Some(Dialog::CampaignSettings(state)) = &ctx.library.dialog {
        let action = match (state.confirming, yes) {
            (true, true) => SettingAction::ConfirmDelete,
            (true, false) => SettingAction::CancelDelete,
            (false, true) => SettingAction::Apply,
            (false, false) => SettingAction::Close,
        };
        campaign_setting(ctx.library, action);
        return;
    }
    let Some(dialog) = ctx.library.dialog.take() else {
        return;
    };
    if !yes {
        return;
    }
    let library = &mut *ctx.library;
    let screen = &mut *ctx.screen;
    match dialog {
        Dialog::NewFolder { text } => {
            if !library.organize(|state| state.add_folder(&text)) {
                library.dialog = Some(Dialog::NewFolder { text });
            } else {
                library.folder = Some(text.trim().to_owned());
                library.first_folder = 0;
                library.scroll = 0.0;
            }
        }
        Dialog::NewScene(mut draft) => {
            let name = draft.name.trim();
            if let Some(grid) = new_scene_size(&draft.width, &draft.height)
                && !name.is_empty()
            {
                new_scene(ctx, name, grid, draft.auto_expand);
            } else {
                if name.is_empty() {
                    draft.focus = SceneField::Name;
                }
                draft.invalid = true;
                library.dialog = Some(Dialog::NewScene(draft));
            }
        }
        Dialog::FloorPreview => {}
        Dialog::DeleteFloor { index, .. } => {
            if let Some(table) = ctx.table.as_deref_mut()
                && table.session.scene.active_floor() == index
            {
                table.session.delete_selected_floor();
            }
        }
        Dialog::FloorValue { action, text, .. } => {
            apply_floor_value(ctx, action, text);
        }
        Dialog::StairPosition { cell, feet, text } => {
            if let Some(table) = ctx.table.as_deref_mut() {
                table.session.stop_on_stair(cell, &text, feet);
            }
        }
        Dialog::FloorPosition { cell, text } => {
            if let Some(table) = ctx.table.as_deref_mut() {
                table.session.mark_floor_position(cell, &text);
            }
        }
        Dialog::Note { cell, text } => {
            if let Some(table) = ctx.table.as_deref_mut() {
                table.session.finish_edit();
                table.session.begin_edit();
                write_note(table, cell, &text);
                table.session.finish_edit();
            }
        }
        Dialog::NewCampaign { text } => new_campaign(library, text.trim(), screen),
        Dialog::CampaignSettings(_) => unreachable!(),
        Dialog::RenameCopy { id, text } => {
            let name = text.trim().to_owned();
            if !name.is_empty() {
                change_campaign(library, |c| {
                    c.rename_scene(id, name);
                });
            }
        }
        Dialog::RemoveCopy { id, .. } => change_campaign(library, |c| {
            c.trash_scene(id);
        }),
        Dialog::RenameCampaign { file, text } => {
            let name = text.trim().to_owned();
            if let (false, Some(c)) = (name.is_empty(), library.campaign_mut(&file)) {
                c.name = name;
                store_campaign(library, &file);
            }
        }
        Dialog::DeleteCampaign { file, name } => {
            library.notice = Some(match trash_campaign(&library.campaigns_dir, &file) {
                Ok(()) => crate::tr_format!(
                    "Кампания «{name}» в корзине папки «Кампании»",
                    "Campaign “{name}” moved to the trash"
                ),
                Err(e) => crate::tr_format!("Не вышло: {e}", "Operation failed: {e}"),
            });
            library.reload();
        }
        other => scene_dialog(library, other),
    }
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
        Dialog::DeleteScene { file, name } => trash_scene(&dir, &file).map(|()| {
            library.organize(|state| {
                state.forget(&file);
                Ok(())
            });
            crate::tr_format!(
                "«{name}» в корзине; вернуть можно оттуда",
                "“{name}” moved to the trash and can be restored"
            )
        }),
        Dialog::RenameScene { file, text } => {
            let name = text.trim().to_owned();
            match library.scene(&file).cloned() {
                Some(mut scene) if !name.is_empty() => {
                    scene.name.clone_from(&name);
                    save_scene(&dir, &file, &scene)
                        .map(|()| crate::tr_format!("Теперь «{name}»", "Renamed to “{name}”"))
                }
                _ => return,
            }
        }
        Dialog::Tags { file, text } => match library.scene(&file).cloned() {
            Some(mut scene) => {
                scene.tags = parse_tags(&text);
                save_scene(&dir, &file, &scene)
                    .map(|()| crate::tr!("Теги сохранены", "Tags saved").to_owned())
            }
            None => return,
        },
        _ => return,
    };
    library.reload();
    library.notice = Some(
        result.unwrap_or_else(|e| crate::tr_format!("Не вышло: {e}", "Operation failed: {e}")),
    );
}

fn new_campaign(library: &mut Library, name: &str, screen: &mut Screen) {
    let name = if name.is_empty() {
        crate::tr!("Кампания", "Campaign")
    } else {
        name
    };
    let file = free_file_name(&library.campaigns_dir, name);
    if let Err(e) = create_campaign(&library.campaigns_dir, &file, &Campaign::new(name)) {
        library.notice = Some(crate::tr_format!(
            "Кампания не создалась: {e}",
            "Could not create campaign: {e}"
        ));
        return;
    }
    library.reload();
    library.campaign = Some(file);
    *screen = Screen::Campaign;
}

/// Puts a scene on the map and remembers where it is saved.
fn show_on_map(ctx: &mut Ctx, scene: Scene, opened: Opened) {
    if let Some(reason) = ctx.library.unavailable.get(&opened) {
        ctx.library.notice = Some(reason.clone());
        return;
    }
    let Some(table) = ctx.table.as_deref_mut() else {
        return;
    };
    if let Opened::Registry(file) = &opened {
        ctx.library.organize(|state| {
            state.last = Some(file.clone());
            Ok(())
        });
    }
    ctx.library.open = Some(opened.clone());
    ctx.library.saved_copy = Some(scene.clone());
    ctx.library.autosave = table_core::screens::Autosave::default();
    ctx.library.menu = None;
    table.session.in_campaign = matches!(opened, Opened::Campaign { .. });
    open_scene(table, scene);
    // The table stays black until the GM opens the curtain (Space).
    table.session.curtain.close();
    *ctx.screen = Screen::Edit;
}

/// Opens a scene of the registry in the editor.
fn open_registry_scene(ctx: &mut Ctx, file: &str) {
    if let Some(scene) = ctx.library.scene(file).cloned() {
        show_on_map(ctx, scene, Opened::Registry(file.to_owned()));
    }
}

/// Shows a confirmed scene and records the visit in the same campaign write.
pub(super) fn show_campaign_scene(ctx: &mut Ctx, now: f64) -> bool {
    let Some(file) = ctx.library.campaign.clone() else {
        return false;
    };
    let Some(id) = ctx.library.scene_panel.selection.selected() else {
        return false;
    };
    let Some(table) = ctx.table.as_deref_mut() else {
        return false;
    };
    let opened = Opened::Campaign {
        file: file.clone(),
        id,
    };
    if let Some(reason) = ctx.library.unavailable.get(&opened) {
        ctx.library.scene_panel.error = Some(reason.clone());
        return false;
    }
    if ctx.library.open.is_some()
        && ctx
            .library
            .saved_copy
            .as_ref()
            .is_none_or(|scene| !scene.same_content(&table.session.scene))
        && !write_open_scene(ctx.library, table, now)
    {
        ctx.library
            .scene_panel
            .error
            .clone_from(&table.session.save_note);
        return false;
    }
    let today = date_of(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    );
    let Some(campaign) = ctx.library.campaign_mut(&file) else {
        return false;
    };
    let mut next = campaign.clone();
    let mut selection = ctx.library.scene_panel.selection;
    if !selection.show(&mut next, today) {
        return false;
    }
    let Some(scene) = next.scene(id).cloned() else {
        return false;
    };
    if let Err(error) = save_campaign(&ctx.library.campaigns_dir, &file, &next) {
        ctx.library.scene_panel.error = Some(error.to_string());
        return false;
    }
    if !matches!(&ctx.library.open, Some(Opened::Campaign { file: active, .. }) if active == &file)
    {
        ctx.library.live_audio.stop_all();
    }
    ctx.library.live_audio_error = None;
    ctx.library.live_audio.show_scene(next.audio().scene(id));
    if let Some(campaign) = ctx.library.campaign_mut(&file) {
        *campaign = next;
    }
    show_on_map(ctx, scene, opened);
    if let Some(table) = ctx.table.as_deref_mut() {
        table.session.curtain.toggle();
    }
    true
}

/// Makes an empty scene under a free name, saves it and opens it.
fn new_scene(ctx: &mut Ctx, name: &str, grid: GridSize, auto_expand: bool) {
    let mut scene = Scene::new(name, grid, ThemeId(0));
    scene.auto_expand = auto_expand;
    // A new scene is built in the open; the GM hides parts of it for the players later.
    scene.fog_mut().set_all(grid, true);
    scene.ambient = LightLevel::Bright;
    let file = free_file_name(&ctx.library.dir, name);
    save_new_scene(ctx, scene, &file);
}

/// Saves a newly prepared scene and opens it in the editor with the curtain closed.
pub(super) fn save_new_scene(ctx: &mut Ctx, scene: Scene, file: &str) -> bool {
    let opened = match save_registry_entry(ctx.library, file, &scene) {
        Ok(opened) => opened,
        Err(e) => {
            ctx.library.notice = Some(crate::tr_format!(
                "Не вышло создать сцену: {e}",
                "Could not create scene: {e}"
            ));
            return false;
        }
    };
    ctx.library.reload();
    navigate(ctx.library, ctx.screen, Nav::stop_picking);
    show_on_map(ctx, scene, opened);
    true
}

fn save_registry_entry(library: &mut Library, file: &str, scene: &Scene) -> Result<Opened, String> {
    if !library.picking {
        create_scene(&library.dir, file, scene).map_err(|e| e.to_string())?;
        return Ok(Opened::Registry(file.to_owned()));
    }
    let campaign_file = library
        .campaign
        .clone()
        .ok_or_else(|| crate::tr!("Кампания недоступна", "Campaign unavailable").to_owned())?;
    let dir = library.dir.clone();
    let campaigns_dir = library.campaigns_dir.clone();
    let campaign = library
        .campaign_mut(&campaign_file)
        .ok_or_else(|| crate::tr!("Кампания недоступна", "Campaign unavailable").to_owned())?;
    let id =
        add_registry_campaign_entry(&dir, &campaigns_dir, &campaign_file, campaign, file, scene)
            .map_err(|e| e.to_string())?;
    Ok(Opened::Campaign {
        file: campaign_file,
        id,
    })
}

/// Copies a registry scene into the open campaign and prepares its preview.
fn copy_into_campaign(ctx: &mut Ctx, file: &str) {
    let Some(scene) = ctx.library.scene(file).cloned() else {
        return;
    };
    let Some(campaign_file) = ctx.library.campaign.clone() else {
        return;
    };
    let id = match update_campaign(ctx.library, &campaign_file, |campaign| {
        campaign.add_scene_copy(&scene, Some(file.to_owned()))
    }) {
        Ok(id) => id,
        Err(error) => {
            ctx.library.notice = Some(error);
            return;
        }
    };
    navigate(ctx.library, ctx.screen, Nav::stop_picking);
    super::campaign_panel::select(ctx.library, id);
}

/// A button on top of a screen.
pub(super) fn button_pressed(ctx: &mut Ctx, button: Button) {
    let library = &mut *ctx.library;
    match button {
        Button::Registry(RegistryButton::NewScene) => {
            ctx.library.dialog = Some(Dialog::NewScene(super::library::NewScene::default()));
        }
        Button::Registry(RegistryButton::Generate) => (),
        Button::Registry(RegistryButton::Import) => start_picker(library),
        Button::Registry(RegistryButton::Trash) => {
            navigate(library, ctx.screen, Nav::open_trash);
            library.scroll = 0.0;
        }
        Button::Registry(RegistryButton::Back) | Button::Campaign(CampaignButton::Back) => {
            library.scroll = 0.0;
            navigate(library, ctx.screen, Nav::back);
        }
        Button::Campaign(CampaignButton::NewCampaign) => {
            library.dialog = Some(Dialog::NewCampaign {
                text: String::new(),
            });
        }
        Button::Campaign(CampaignButton::AddScene) => {
            navigate(library, ctx.screen, Nav::start_picking);
            library.scroll = 0.0;
        }
        Button::Campaign(CampaignButton::Settings) => {
            if let Some((_, campaign)) = library.current_campaign() {
                library.dialog = Some(Dialog::CampaignSettings(CampaignSettings::new(campaign)));
                library.notice = None;
            }
        }
        Button::Campaign(CampaignButton::Audio) => {
            if let Some(file) = library.campaign.clone() {
                library.menu = None;
                library.audio_panel = Some(super::audio::Panel::new(file, None));
            }
        }
        Button::Campaign(CampaignButton::Handouts) => {
            if let Some(file) = library.campaign.clone() {
                library.menu = None;
                library.handouts.panel = Some(super::handouts::Panel::new(
                    file,
                    super::handouts::Mode::Registry,
                ));
            }
        }
        Button::Campaign(CampaignButton::Continue) => {
            if let Some((file, campaign)) = library.current_campaign()
                && let Some((id, scene)) = campaign.resume_scene()
            {
                let opened = Opened::Campaign {
                    file: file.clone(),
                    id,
                };
                let scene = scene.clone();
                show_on_map(ctx, scene, opened);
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
        _ if ctx.library.picking && ctx.library.in_trash => {
            if action == TileAction::Restore
                && let Ok(id) = key.parse()
            {
                change_campaign(ctx.library, |c| {
                    c.restore_scene(CampaignSceneId(id));
                });
                ctx.library.reload();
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
        (TileAction::Move, Some(_)) => {
            library.move_file = Some(file);
            library.notice = Some(
                crate::tr!(
                    "Выберите папку слева или «Без папки». Esc — отмена",
                    "Choose a folder on the left or Unfiled. Esc to cancel"
                )
                .into(),
            );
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
                Ok(name) => crate::tr_format!(
                    "«{name}» снова в реестре",
                    "“{name}” restored to the library"
                ),
                Err(e) => {
                    crate::tr_format!("Не вышло вернуть: {e}", "Could not restore scene: {e}")
                }
            });
            library.reload();
            if library.trash.is_empty() {
                navigate(library, ctx.screen, Nav::leave_trash);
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
            navigate(library, ctx.screen, Nav::open_campaign);
        }
        TileAction::Rename => library.dialog = Some(Dialog::RenameCampaign { file, text: name }),
        TileAction::Delete => library.dialog = Some(Dialog::DeleteCampaign { file, name }),
        TileAction::Tags | TileAction::Move | TileAction::Restore => {}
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
        TileAction::Open => super::campaign_panel::select(ctx.library, id),
        TileAction::Rename => ctx.library.dialog = Some(Dialog::RenameCopy { id, text: name }),
        TileAction::Delete => ctx.library.dialog = Some(Dialog::RemoveCopy { id, name }),
        TileAction::Tags | TileAction::Move | TileAction::Restore => {}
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
                scene.select_floor(0);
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod campaign_entry_tests {
    use super::*;
    use table_core::store::scene_path;

    #[test]
    fn mixed_import_persists_each_good_entry_and_copy() {
        let root = tempfile::tempdir().unwrap();
        let mut library = Library::new(root.path());
        let campaign = Campaign::new("one");
        save_campaign(&library.campaigns_dir, "one", &campaign).unwrap();
        library.reload();
        library.campaign = Some("one".into());
        library.picking = true;
        let scene = Scene::new("room", GridSize::new(2, 2).unwrap(), ThemeId(0));
        save_scene(root.path(), "source", &scene).unwrap();
        let source = scene_path(root.path(), "source");
        assert!(!import_files(&mut library, &[]));
        assert!(import_files(
            &mut library,
            &[source.clone(), root.path().join("missing.ron"), source]
        ));
        let (_, campaign) = library.current_campaign().unwrap();
        assert_eq!(library.scenes.len(), 2);
        assert_eq!(campaign.scenes().len(), 2);
        for copy in campaign.scenes() {
            let file = copy.source.as_deref().unwrap();
            assert_eq!(library.scene(file), Some(&copy.scene));
        }
        assert!(library.notice.as_ref().unwrap().contains("missing.ron"));
    }

    #[test]
    fn failed_campaign_save_rolls_back_new_registry_entry_and_allows_retry() {
        let root = tempfile::tempdir().unwrap();
        let mut library = Library::new(root.path());
        library.campaigns.push(("one".into(), Campaign::new("one")));
        library.campaign = Some("one".into());
        library.picking = true;
        let scene = Scene::new("room", GridSize::new(2, 2).unwrap(), ThemeId(0));
        save_campaign(
            &library.campaigns_dir,
            "one",
            library.current_campaign().unwrap().1,
        )
        .unwrap();
        let blocked = library.campaigns_dir.join("one.ron.tmp");
        std::fs::create_dir(&blocked).unwrap();
        assert!(save_registry_entry(&mut library, "room", &scene).is_err());
        assert!(!scene_path(&library.dir, "room").exists());
        assert_eq!(library.current_campaign().unwrap().1.scenes(), []);
        std::fs::remove_dir(blocked).unwrap();
        assert!(matches!(
            save_registry_entry(&mut library, "room", &scene).unwrap(),
            Opened::Campaign { .. }
        ));
        assert!(save_registry_entry(&mut library, "room", &scene).is_err());
        library.reload();
        assert_eq!(library.current_campaign().unwrap().1.scenes().len(), 1);
        assert_eq!(library.scenes.len(), 1);
    }
}
