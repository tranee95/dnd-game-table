//! GM-only registry, scene selection and preparation for campaign handouts.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};

use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::window::CursorIcon;
use table_core::campaign::{Campaign, CampaignSceneId};
use table_core::campaign_panel::PrivatePreviewLayout;
use table_core::files::{FileError, add_handouts_within_save_limit};
use table_core::handouts::{Handout, HandoutId, HandoutKind, Handouts, PanelLayout};
use table_core::registry::TileRect;
use table_core::screens::edit_text;
use table_core::store::save_campaign;

use super::Table;
use super::image_board;
use super::library::{Library, Opened, set_cursor};
use super::library_draw::{BACK, DIM, Pen, TEXT, clip, fitted_label};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Registry,
    Show(CampaignSceneId),
    Prepare(CampaignSceneId),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Search,
    Name,
    Comment,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Back,
    ClosePanel,
    ClosePreview,
    ShowPreview,
    HideMenuPicture,
    Edit(HandoutId),
    Import,
    Search,
    Filter,
    List,
    Earlier,
    Later,
    Card(HandoutId),
    Move(HandoutId, isize),
    Detach(HandoutId),
    Field(Field),
    Kind,
    Save,
}

struct Metadata {
    id: HandoutId,
    name: String,
    comment: String,
    kind: HandoutKind,
}

#[derive(Default)]
struct Batch {
    handouts: Option<ImportedHandouts>,
    imported: usize,
    skipped: usize,
    error: Option<String>,
}

struct ImportedHandouts {
    before: Handouts,
    after: Handouts,
}

type BatchResult = Result<Batch, FileError>;

#[derive(Default)]
pub(super) struct HandoutUi {
    pub panel: Option<Panel>,
    pub preparing: Option<HandoutId>,
    pub closed_this_frame: bool,
    pub restart: bool,
    pub(super) menu_picture: Option<(String, HandoutId)>,
}

pub(super) struct Panel {
    file: String,
    mode: Mode,
    preview: Option<HandoutId>,
    query: String,
    kind: Option<HandoutKind>,
    linked_only: bool,
    top: usize,
    focus: Field,
    metadata: Option<Metadata>,
    picker: Option<Mutex<mpsc::Receiver<BatchResult>>>,
    hover: Option<Action>,
    notice: Option<String>,
}

pub(super) fn open_for_scene(library: &mut Library, prepare: bool) {
    let Some(Opened::Campaign { file, id }) = library.open.clone() else {
        return;
    };
    let mode = if prepare {
        Mode::Prepare(id)
    } else {
        Mode::Show(id)
    };
    library.handouts.panel = Some(Panel::new(file, mode));
}

pub(super) fn campaign<'a>(library: &'a Library, file: &str) -> Option<&'a Campaign> {
    library
        .campaigns
        .iter()
        .find(|(name, _)| name == file)
        .map(|(_, campaign)| campaign)
}

/// Publish all handout changes through the same atomic campaign save as scene preparation.
pub(super) fn change_campaign(
    library: &mut Library,
    file: &str,
    edit: impl FnOnce(&mut Campaign) -> bool,
) -> Result<bool, String> {
    let (_, campaign) = library
        .campaigns
        .iter_mut()
        .find(|(name, _)| name == file)
        .ok_or(crate::tr!("Кампания недоступна", "Campaign is unavailable"))?;
    let mut next = campaign.clone();
    if !edit(&mut next) {
        return Ok(false);
    }
    save_campaign(&library.campaigns_dir, file, &next).map_err(|error| error.to_string())?;
    *campaign = next;
    Ok(true)
}

impl Panel {
    pub(super) const fn preview_open(&self) -> bool {
        self.preview.is_some()
    }

    pub(super) fn new(file: String, mode: Mode) -> Self {
        Self {
            file,
            mode,
            preview: None,
            query: String::new(),
            kind: None,
            linked_only: matches!(mode, Mode::Prepare(_)),
            top: 0,
            focus: Field::Search,
            metadata: None,
            picker: None,
            hover: None,
            notice: None,
        }
    }

    fn edit_campaign(
        &mut self,
        library: &mut Library,
        edit: impl FnOnce(&mut Campaign) -> bool,
    ) -> bool {
        match change_campaign(library, &self.file, edit) {
            Ok(changed) => changed,
            Err(error) => {
                self.notice = Some(crate::tr_format!(
                    "Ошибка сохранения · {error}",
                    "Save failed · {error}"
                ));
                false
            }
        }
    }

    fn cards<'a>(&self, campaign: &'a Campaign) -> Vec<&'a Handout> {
        let library = campaign.handouts();
        let matches: Vec<_> = library.search(&self.query, self.kind).collect();
        let scene = match self.mode {
            Mode::Registry => return matches,
            Mode::Show(scene) | Mode::Prepare(scene) => scene,
        };
        let links = library.links(scene);
        let linked: Vec<_> = links
            .iter()
            .filter_map(|link| matches.iter().copied().find(|card| card.id() == link.id()))
            .collect();
        if self.linked_only {
            return linked;
        }
        let others = matches
            .into_iter()
            .filter(|card| !links.iter().any(|link| link.id() == card.id()));
        if matches!(self.mode, Mode::Prepare(_)) {
            return others.collect();
        }
        linked.into_iter().chain(others).collect()
    }

    pub(super) const fn importing(&self) -> bool {
        self.picker.is_some()
    }

    fn start_picker(&mut self, library: &Library) {
        if self.picker.is_some() {
            return;
        }
        let Some(snapshot) = campaign(library, &self.file).cloned() else {
            return;
        };
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            let paths = image_board::image_dialog().pick_files().unwrap_or_default();
            let _ = send.send(stage(snapshot, &paths));
        });
        self.notice = None;
        self.picker = Some(Mutex::new(receive));
    }

    fn publish_batch(&mut self, result: BatchResult, library: &mut Library) {
        let batch = match result {
            Ok(batch) => batch,
            Err(error) => {
                self.notice = Some(crate::tr_format!(
                    "Ошибка импорта · {error}",
                    "Import failed · {error}"
                ));
                return;
            }
        };
        let Batch {
            handouts,
            imported,
            mut skipped,
            mut error,
        } = batch;
        let mut committed = Ok(imported);
        if let Some(handouts) = handouts {
            let saved = self.edit_campaign(library, |campaign| {
                if campaign.handouts() == &handouts.before {
                    *campaign.handouts_mut() = handouts.after;
                    return true;
                }
                // The GM can edit a card while the worker reads the selected files.
                let cards = handouts
                    .after
                    .search("", None)
                    .filter(|card| handouts.before.card(card.id()).is_none())
                    .map(|card| (card.name().to_owned(), card.image().clone()));
                committed = add_handouts_within_save_limit(campaign, cards);
                committed.as_ref().is_ok_and(|&count| count > 0)
            });
            match committed {
                Ok(count) if count > 0 && !saved => return,
                Err(ref cause) => {
                    self.notice = Some(crate::tr_format!(
                        "Ошибка импорта · {cause}",
                        "Import failed · {cause}"
                    ));
                    return;
                }
                _ => {}
            }
        }
        let committed = committed.unwrap_or_default();
        if committed < imported {
            skipped += imported - committed;
            error = Some(save_limit_notice(error));
        }
        let imported = committed;
        if imported > 0 || skipped > 0 {
            let error = error.unwrap_or_default();
            self.notice = Some(crate::tr_format!(
                "Добавлено: {imported} · Пропущено: {skipped} · {error}",
                "Imported: {imported} · Skipped: {skipped} · {error}"
            ));
        }
    }

    fn hit(&self, library: &Library, window: &Window) -> Option<Action> {
        let point = window.cursor_position()?;
        let campaign = campaign(library, &self.file)?;
        self.layout(library, campaign, window.width(), window.height())
            .controls
            .into_iter()
            .find(|control| control.rect.contains(point.x, point.y))
            .map(|control| control.action)
    }

    fn type_key(&mut self, key: &KeyboardInput) {
        let text = key.text.as_deref().unwrap_or_default();
        let backspace = key.key_code == KeyCode::Backspace;
        match (self.focus, self.metadata.as_mut()) {
            (Field::Name, Some(card)) => edit_text(&mut card.name, text, backspace),
            (Field::Comment, Some(card)) => edit_text(&mut card.comment, text, backspace),
            (_, Some(_)) => {}
            (_, None) => {
                let original = self.query.clone();
                edit_text(&mut self.query, text, backspace);
                if self.query != original {
                    self.top = 0;
                }
            }
        }
    }

    fn select(&mut self, id: HandoutId, library: &mut Library) -> bool {
        match self.mode {
            Mode::Registry | Mode::Show(_) => {
                self.preview = Some(id);
                true
            }
            Mode::Prepare(_) if self.linked_only => {
                library.handouts.preparing = Some(id);
                false
            }
            Mode::Prepare(scene) => {
                if self.edit_campaign(library, |c| c.attach_handout(scene, id)) {
                    self.notice = Some(
                        crate::tr!("Добавлено в подборку сцены", "Added to this scene").into(),
                    );
                }
                true
            }
        }
    }

    fn activate(
        &mut self,
        action: Action,
        library: &mut Library,
        table: Option<&mut Table>,
        max_top: usize,
    ) -> bool {
        let mut stay = true;
        match action {
            Action::Back => {
                stay = self.preview.take().is_some()
                    || self.metadata.take().is_some()
                    || self.importing();
                self.focus = Field::Search;
            }
            Action::ClosePanel => {
                stay = self.metadata.take().is_some() || self.importing();
                self.focus = Field::Search;
            }
            Action::Import => self.start_picker(library),
            Action::Search => self.focus = Field::Search,
            Action::Filter => {
                self.kind = self.kind.map_or(Some(HandoutKind::Note), next_kind);
                self.top = 0;
            }
            Action::List => {
                self.linked_only = !self.linked_only;
                self.top = 0;
            }
            Action::Earlier => self.top = self.top.saturating_sub(1).min(max_top),
            Action::Later => self.top = (self.top + 1).min(max_top),
            Action::Edit(id) => {
                if let Some(card) =
                    campaign(library, &self.file).and_then(|c| c.handouts().card(id))
                {
                    self.metadata = Some(Metadata {
                        id,
                        name: card.name().into(),
                        comment: card.comment().into(),
                        kind: card.kind(),
                    });
                    self.focus = Field::Name;
                }
                self.preview = None;
            }
            Action::Card(id) => stay = self.select(id, library),
            Action::ClosePreview => self.preview = None,
            Action::HideMenuPicture => library.handouts.menu_picture = None,
            Action::ShowPreview => {
                if let Some(id) = self.preview {
                    if self.mode == Mode::Registry {
                        library.handouts.menu_picture = Some((self.file.clone(), id));
                    } else if let (Some(table), Some(campaign)) =
                        (table, campaign(library, &self.file))
                        && table.session.show_handout(campaign.handouts(), id)
                    {
                        library.handouts.restart = true;
                        stay = false;
                    }
                }
            }
            Action::Move(id, step) => {
                if let Mode::Prepare(scene) = self.mode {
                    self.edit_campaign(library, |c| c.handouts_mut().move_by(scene, id, step));
                }
            }
            Action::Detach(id) => {
                if let Mode::Prepare(scene) = self.mode {
                    self.edit_campaign(library, |c| c.handouts_mut().detach(scene, id));
                }
            }
            Action::Field(field) => self.focus = field,
            Action::Kind => {
                if let Some(card) = &mut self.metadata {
                    card.kind = next_kind(card.kind).unwrap_or(HandoutKind::Note);
                }
            }
            Action::Save => self.save_metadata(library),
        }
        stay
    }

    fn save_metadata(&mut self, library: &mut Library) {
        let Some(card) = self.metadata.take() else {
            return;
        };
        if card.name.trim().is_empty() {
            self.notice = Some(crate::tr!("Введите название", "Enter a name").into());
            self.metadata = Some(card);
        } else if self.edit_campaign(library, |c| {
            c.handouts_mut()
                .edit(card.id, &card.name, card.kind, &card.comment)
        }) {
            self.focus = Field::Search;
            self.notice = None;
        } else {
            self.metadata = Some(card);
        }
    }
}

fn next_kind(kind: HandoutKind) -> Option<HandoutKind> {
    let order = HandoutKind::ALL;
    let index = order.iter().position(|&item| item == kind)?;
    order.get(index + 1).copied()
}

fn stage(mut campaign: Campaign, paths: &[PathBuf]) -> BatchResult {
    let mut batch = Batch::default();
    if paths.is_empty() {
        return Ok(batch);
    }
    let before = campaign.handouts().clone();
    let mut decoded = 0;
    let items = paths.iter().filter_map(|path| {
        let name = path
            .file_stem()
            .and_then(|name| name.to_str())
            .filter(|name| !name.trim().is_empty())
            .unwrap_or(crate::tr!("Изображение", "Image"))
            .to_owned();
        match image_board::load_handout(path) {
            Ok(board) => {
                decoded += 1;
                Some((name, board))
            }
            Err(error) => {
                batch.skipped += 1;
                batch
                    .error
                    .get_or_insert_with(|| format!("{} · {error}", file_name(path)));
                None
            }
        }
    });
    let imported = add_handouts_within_save_limit(&mut campaign, items)?;
    if imported < decoded {
        batch.skipped += decoded - imported;
        batch.error = Some(save_limit_notice(batch.error));
    }
    batch.imported = imported;
    batch.handouts = (imported > 0).then(|| ImportedHandouts {
        before,
        after: campaign.handouts().clone(),
    });
    Ok(batch)
}

fn save_limit_notice(error: Option<String>) -> String {
    let limit = crate::tr!("Лимит сохранения 64 МиБ", "64 MiB save limit");
    error.map_or_else(|| limit.into(), |error| format!("{limit} · {error}"))
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn panel_input(
    library: &mut ResMut<Library>,
    table: Option<&mut Table>,
    (entity, window, icon): (Entity, &Window, Option<&CursorIcon>),
    mouse: &mut ButtonInput<MouseButton>,
    keys: &mut MessageReader<KeyboardInput>,
    wheel: &mut MessageReader<MouseWheel>,
    commands: &mut Commands,
) {
    let Some(mut panel) = library.bypass_change_detection().handouts.panel.take() else {
        return;
    };
    let batch = panel
        .picker
        .as_mut()
        .and_then(|picker| picker.get_mut().ok())
        .and_then(|receiver| match receiver.try_recv() {
            Ok(batch) => Some(batch),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Ok(Batch::default())),
        });
    let input: Vec<_> = keys
        .read()
        .filter(|key| window.focused && key.window == entity && key.state == ButtonState::Pressed)
        .collect();
    let viewport = library
        .scene_panel
        .layout(
            window.width(),
            window.height(),
            panel.mode != Mode::Registry,
            false,
        )
        .body;
    let over_panel = window
        .cursor_position()
        .is_some_and(|p| viewport.contains(p.x, p.y));
    let scroll: f32 = wheel
        .read()
        .filter(|event| over_panel && window.focused && event.window == entity)
        .map(|event| event.y)
        .sum();
    let hover = panel.hit(library, window);
    let click = (window.focused && mouse.just_pressed(MouseButton::Left))
        .then_some(hover)
        .flatten();
    let changed = batch.is_some() || !input.is_empty() || scroll != 0.0 || hover != panel.hover;
    let mut stay = true;
    if let Some(batch) = batch {
        panel.picker = None;
        panel.publish_batch(batch, library);
    }
    for key in input {
        match key.key_code {
            KeyCode::Escape => {
                stay = panel.activate(Action::Back, library, None, 0);
                break;
            }
            KeyCode::Enter | KeyCode::NumpadEnter if panel.metadata.is_some() => {
                panel.save_metadata(library);
            }
            _ => panel.type_key(key),
        }
    }
    if stay && let Some(campaign) = campaign(library, &panel.file) {
        let max_top = panel
            .layout(library, campaign, window.width(), window.height())
            .max_top;
        if let Some(action) = click {
            if matches!(action, Action::ClosePreview) {
                mouse.reset(MouseButton::Left);
            }
            stay = panel.activate(action, library, table, max_top);
        } else if scroll > 0.0 {
            panel.top = panel.top.saturating_sub(1).min(max_top);
        } else if scroll < 0.0 {
            panel.top = (panel.top + 1).min(max_top);
        }
    }
    panel.hover = panel.hit(library, window);
    set_cursor(commands, entity, icon, stay && panel.hover.is_some());
    if stay {
        library.bypass_change_detection().handouts.panel = Some(panel);
    } else {
        library.handouts.closed_this_frame = true;
    }
    if changed || click.is_some() {
        library.set_changed();
    }
}

struct Control {
    rect: TileRect,
    label: String,
    action: Action,
}

struct Layout<'a> {
    viewport: TileRect,
    position: PanelLayout,
    private: Option<PrivatePreviewLayout>,
    controls: Vec<Control>,
    cards: Vec<(&'a Handout, TileRect)>,
    max_top: usize,
}

impl Layout<'_> {
    fn button(&mut self, x: f32, y: f32, w: f32, label: impl Into<String>, action: Action) {
        let rect = TileRect {
            x: self.position.panel.x + x,
            y: self.position.panel.y + y,
            w,
            h: 32.0,
        };
        if !self.viewport.contains_rect(rect) {
            return;
        }
        self.controls.push(Control {
            rect,
            label: fitted_label(&label.into(), w, 15.0),
            action,
        });
    }
}

impl Panel {
    fn layout<'a>(
        &self,
        library: &Library,
        campaign: &'a Campaign,
        width: f32,
        height: f32,
    ) -> Layout<'a> {
        let dock = library.scene_panel.layout(
            width,
            height,
            self.mode != Mode::Registry,
            self.preview.is_some(),
        );
        let position = PanelLayout::within(TileRect {
            x: dock.bounds.x,
            w: dock.bounds.w,
            ..dock.content
        });
        let private = self.preview.map(|_| dock.preview);
        let w = position.panel.w;
        let mut layout = Layout {
            position,
            viewport: dock.body,
            private,
            controls: Vec::new(),
            cards: Vec::new(),
            max_top: 0,
        };
        layout.button(
            w - 92.0,
            8.0,
            80.0,
            crate::tr!("Закрыть", "Close"),
            Action::ClosePanel,
        );
        if let Some(card) = &self.metadata {
            self.metadata_controls(&mut layout, card, w);
            return layout;
        }
        let query = if self.query.is_empty() {
            crate::tr!("Поиск по названию или типу", "Search by name or type").into()
        } else {
            clip(&self.query, 29)
        };
        layout.button(12.0, 49.0, w - 160.0, query, Action::Search);
        let filter = self
            .kind
            .map_or(crate::tr!("Все типы", "All types"), HandoutKind::label);
        layout.button(w - 142.0, 49.0, 130.0, filter, Action::Filter);
        match self.mode {
            Mode::Registry => {
                let label = if self.picker.is_some() {
                    crate::tr!("Загрузка…", "Importing…")
                } else {
                    crate::tr!("Импорт PNG/JPEG", "Import PNG/JPEG")
                };
                layout.button(12.0, 91.0, (w - 110.0).min(165.0), label, Action::Import);
            }
            Mode::Prepare(_) | Mode::Show(_) => {
                let (first, second) = if matches!(self.mode, Mode::Prepare(_)) {
                    (
                        crate::tr!("Подборка сцены", "Scene selection"),
                        crate::tr!("Из кампании", "From campaign"),
                    )
                } else {
                    (
                        crate::tr!("Все материалы", "All handouts"),
                        crate::tr!("Подборка сцены", "Scene selection"),
                    )
                };
                let label = if self.linked_only == matches!(self.mode, Mode::Prepare(_)) {
                    second
                } else {
                    first
                };
                layout.button(12.0, 91.0, (w - 110.0).min(165.0), label, Action::List);
            }
        }
        self.preview_controls(&mut layout, library.handouts.menu_picture.is_some());
        self.card_rows(&mut layout, campaign);
        layout
    }

    fn card_rows<'a>(&self, layout: &mut Layout<'a>, campaign: &'a Campaign) {
        let position = layout.position;
        let w = position.panel.w;
        let cards = self.cards(campaign);
        layout.max_top = cards.len().saturating_sub(position.visible);
        let top = self.top.min(layout.max_top);
        if layout.max_top > 0 {
            layout.button(w - 94.0, 91.0, 38.0, "↑", Action::Earlier);
            layout.button(w - 50.0, 91.0, 38.0, "↓", Action::Later);
        }
        let editing = matches!(self.mode, Mode::Prepare(_)) && self.linked_only;
        for (index, card) in cards
            .into_iter()
            .skip(top)
            .take(position.visible)
            .enumerate()
        {
            let id = card.id();
            let row = position.row(index);
            let edit_metadata = self.mode == Mode::Registry && self.preview == Some(id);
            let reserve = if editing {
                120.0
            } else if edit_metadata {
                62.0
            } else {
                0.0
            };
            let rect = TileRect {
                w: row.w - reserve,
                ..row
            };
            if !layout.viewport.contains_rect(row) {
                continue;
            }
            layout.cards.push((card, rect));
            layout.controls.push(Control {
                rect,
                label: String::new(),
                action: Action::Card(id),
            });
            if edit_metadata {
                layout.button(
                    w - 70.0,
                    row.y - position.panel.y + 8.0,
                    58.0,
                    crate::tr!("Правка", "Edit"),
                    Action::Edit(id),
                );
            }
            if editing {
                let y = row.y - position.panel.y + 8.0;
                layout.button(w - 122.0, y, 32.0, "↑", Action::Move(id, -1));
                layout.button(w - 86.0, y, 32.0, "↓", Action::Move(id, 1));
                layout.button(w - 50.0, y, 38.0, "×", Action::Detach(id));
            }
        }
    }

    fn preview_controls(&self, layout: &mut Layout<'_>, menu_showing: bool) {
        let private = layout.private;
        if self.mode == Mode::Registry && menu_showing {
            let panel = layout.position.panel;
            layout.button(
                12.0,
                panel.h - 42.0,
                panel.w - 24.0,
                crate::tr!("Снять со стола", "Hide from players"),
                Action::HideMenuPicture,
            );
        }
        if let Some(private) = private {
            layout.controls.push(Control {
                rect: private.close,
                label: "×".into(),
                action: Action::ClosePreview,
            });
            layout.controls.push(Control {
                rect: private.show,
                label: crate::tr!("Показать на столе", "Show on the table").into(),
                action: Action::ShowPreview,
            });
        }
    }

    fn metadata_controls(&self, layout: &mut Layout<'_>, card: &Metadata, width: f32) {
        let status = |field| if self.focus == field { "▏" } else { "" };
        let name = clip(&card.name, 39);
        let comment = clip(&card.comment, 39);
        layout.button(
            12.0,
            52.0,
            width - 24.0,
            crate::tr_format!(
                "Название · {name}{}",
                "Name · {name}{}",
                status(Field::Name)
            ),
            Action::Field(Field::Name),
        );
        layout.button(
            12.0,
            94.0,
            width - 24.0,
            crate::tr_format!(
                "Комментарий мастера · {comment}{}",
                "GM comment · {comment}{}",
                status(Field::Comment)
            ),
            Action::Field(Field::Comment),
        );
        let kind_width = (width - 136.0).min(150.0);
        layout.button(12.0, 136.0, kind_width, card.kind.label(), Action::Kind);
        layout.button(
            24.0 + kind_width,
            136.0,
            100.0,
            crate::tr!("Сохранить", "Save"),
            Action::Save,
        );
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn draw(
        &self,
        pen: &mut Pen,
        library: &Library,
        images: &mut Assets<Image>,
        thumbnails: &mut Thumbnails,
        shared: &mut image_board::SharedPictures,
    ) {
        let Some(campaign) = campaign(library, &self.file) else {
            return;
        };
        thumbnails.for_campaign(&self.file);
        let layout = self.layout(library, campaign, pen.width, pen.height);
        let panel = layout.position.panel;
        pen.rect(layout.viewport, BACK, 38.0);
        pen.clip = Some(layout.viewport);
        let title = match (self.mode, self.linked_only) {
            (Mode::Registry, _) => crate::tr!("Раздаточные материалы", "Handouts"),
            (Mode::Show(_), false) => crate::tr!("Материалы кампании", "Campaign handouts"),
            (_, true) => crate::tr!("Подборка сцены", "Scene selection"),
            (Mode::Prepare(_), false) => crate::tr!("Из кампании", "From campaign"),
        };
        pen.text(
            &fitted_label(title, panel.w - 100.0, 17.0),
            panel.x + 12.0,
            panel.y + 24.0,
            17.0,
            TEXT,
            Anchor::CENTER_LEFT,
        );
        pen.clip = None;
        if let (Some(card), Some(private)) = (
            self.preview.and_then(|id| campaign.handouts().card(id)),
            layout.private,
        ) {
            let header = TileRect {
                y: private.close.y,
                h: private.close.h,
                ..private.frame
            };
            pen.rect(header, BACK, 38.0);
            pen.text(
                &fitted_label(card.name(), header.w - private.close.w - 8.0, 15.0),
                header.x + 6.0,
                header.y + header.h * 0.5,
                15.0,
                TEXT,
                Anchor::CENTER_LEFT,
            );
            pen.rect(private.frame, Color::BLACK, 38.0);
            if let Some((texture, size)) = thumbnails.preview.get(images, card, shared) {
                let (w, h) =
                    table_core::logo::fit((size.x, size.y), (private.frame.w, private.frame.h));
                pen.image(
                    texture,
                    TileRect {
                        x: private.frame.x + (private.frame.w - w) * 0.5,
                        y: private.frame.y + (private.frame.h - h) * 0.5,
                        w,
                        h,
                    },
                    39.5,
                );
            }
        } else {
            thumbnails.preview = FullPicture::default();
        }
        for control in layout.controls {
            pen.clip = if matches!(control.action, Action::ShowPreview | Action::ClosePreview) {
                None
            } else {
                Some(layout.viewport)
            };
            pen.button(
                control.rect,
                &control.label,
                self.hover == Some(control.action)
                    || matches!(control.action, Action::Card(id) if self.preview == Some(id)),
            );
        }
        pen.clip = Some(layout.viewport);
        if let Some(card) = self
            .metadata
            .as_ref()
            .and_then(|metadata| campaign.handouts().card(metadata.id))
        {
            thumbnails.draw(
                pen,
                images,
                card,
                TileRect {
                    x: panel.x + 12.0,
                    y: panel.y + 186.0,
                    w: panel.w - 24.0,
                    h: (panel.h - 246.0)
                        .clamp(1.0, 170.0)
                        .min(layout.viewport.h / 2.0),
                },
            );
        }
        for (card, rect) in layout.cards {
            thumbnails.draw(
                pen,
                images,
                card,
                TileRect {
                    x: rect.x + 4.0,
                    y: rect.y + 4.0,
                    w: 64.0,
                    h: 40.0,
                },
            );
            pen.text(
                &fitted_label(card.name(), rect.w - 78.0, 16.0),
                rect.x + 78.0,
                rect.y + 15.0,
                16.0,
                TEXT,
                Anchor::CENTER_LEFT,
            );
            pen.text(
                card.kind().label(),
                rect.x + 78.0,
                rect.y + 34.0,
                13.0,
                DIM,
                Anchor::CENTER_LEFT,
            );
        }
        if self.mode == Mode::Registry
            && library.handouts.menu_picture.is_some()
            && self.metadata.is_none()
        {
            return;
        }
        let hint = match (self.mode, self.linked_only) {
            (Mode::Registry | Mode::Show(_), _) => crate::tr!(
                "Выберите материал для предпросмотра",
                "Select a handout to preview"
            ),
            (Mode::Prepare(_), true) => crate::tr!(
                "Карточка открывает кадр и метки · × убирает привязку",
                "Click to edit frame and markers · × unlinks"
            ),
            (Mode::Prepare(_), false) => crate::tr!(
                "Нажмите карточку, чтобы добавить её к сцене",
                "Click a card to attach it to this scene"
            ),
        };
        pen.text(
            &fitted_label(self.notice.as_deref().unwrap_or(hint), panel.w - 24.0, 13.0),
            panel.x + 12.0,
            panel.y + panel.h - 25.0,
            13.0,
            DIM,
            Anchor::CENTER_LEFT,
        );
    }
}

struct Thumbnail {
    bytes: Arc<[u8]>,
    texture: Option<(Handle<Image>, Vec2)>,
}

#[derive(Default)]
pub(super) struct Thumbnails {
    file: String,
    images: BTreeMap<HandoutId, Thumbnail>,
    pub(super) preview: FullPicture,
}

impl Thumbnails {
    pub(super) fn preview_closed(&mut self) {
        self.preview = FullPicture::default();
    }

    fn for_campaign(&mut self, file: &str) {
        if self.file != file {
            self.file = file.into();
            self.images.clear();
        }
    }

    fn draw(
        &mut self,
        pen: &mut Pen,
        images: &mut Assets<Image>,
        card: &Handout,
        mut rect: TileRect,
    ) {
        let bytes = card.image().shared_bytes();
        let thumb = self
            .images
            .entry(card.id())
            .or_insert_with(|| Self::make(images, card.image()));
        if !Arc::ptr_eq(&thumb.bytes, &bytes) {
            *thumb = Self::make(images, card.image());
        }
        if let Some((image, size)) = &thumb.texture {
            let scale = (rect.w / size.x).min(rect.h / size.y);
            let target = *size * scale;
            rect.x += (rect.w - target.x) * 0.5;
            rect.y += (rect.h - target.y) * 0.5;
            rect.w = target.x;
            rect.h = target.y;
            pen.image(image.clone(), rect, 39.5);
        }
    }

    #[allow(clippy::cast_precision_loss)]
    fn make(images: &mut Assets<Image>, board: &table_core::image_board::ImageBoard) -> Thumbnail {
        let bytes = board.shared_bytes();
        let texture = image_board::thumbnail(board)
            .map(|(image, [w, h])| (images.add(image), Vec2::new(w as f32, h as f32)));
        Thumbnail { bytes, texture }
    }
}

#[derive(Default)]
pub(super) struct FullPicture(Option<Arc<image_board::Picture>>);

impl FullPicture {
    #[allow(clippy::cast_precision_loss)]
    fn get(
        &mut self,
        images: &mut Assets<Image>,
        card: &Handout,
        shared: &mut image_board::SharedPictures,
    ) -> Option<(Handle<Image>, Vec2)> {
        self.board(images, card.image(), shared)
    }

    #[allow(clippy::cast_precision_loss)]
    pub(super) fn board(
        &mut self,
        images: &mut Assets<Image>,
        board: &table_core::image_board::ImageBoard,
        shared: &mut image_board::SharedPictures,
    ) -> Option<(Handle<Image>, Vec2)> {
        if self.0.as_ref().is_none_or(|p| !p.matches(board)) {
            self.0 = Some(shared.get(images, board));
        }
        let picture = self.0.as_ref()?;
        let [w, h] = picture.size;
        Some((picture.texture.clone()?, Vec2::new(w as f32, h as f32)))
    }
}

/// The campaign menu presents the chosen image over its black table cover.
#[derive(Component)]
pub(super) struct MenuPicture;

#[allow(clippy::too_many_arguments)]
pub(super) fn menu_picture(
    screen: Res<super::library::Screen>,
    mut library: ResMut<Library>,
    table: Res<Table>,
    windows: Query<&Window>,
    cameras: Query<&Transform, Without<MenuPicture>>,
    mut parts: Query<(Entity, &mut Sprite, &mut Transform), With<MenuPicture>>,
    mut images: ResMut<Assets<Image>>,
    mut cached: Local<FullPicture>,
    mut shared: ResMut<image_board::SharedPictures>,
    mut commands: Commands,
) {
    let selection = library.handouts.menu_picture.as_ref().filter(|(file, _)| {
        *screen == super::library::Screen::Campaign && library.campaign.as_ref() == Some(file)
    });
    let surface = windows
        .get(table.window)
        .ok()
        .zip(cameras.get(table.camera).ok());
    let picture = selection
        .zip(surface)
        .and_then(|((file, id), (window, camera))| {
            let card = campaign(&library, file)?.handouts().card(*id)?;
            Some((cached.get(&mut images, card, &mut shared)?, window, camera))
        });
    let Some(((handle, size), window, camera)) = picture else {
        if selection.is_none() {
            if library.handouts.menu_picture.is_some() {
                library.handouts.menu_picture = None;
            }
            cached.0 = None;
        }
        for (entity, _, _) in &mut parts {
            commands.entity(entity).despawn();
        }
        return;
    };
    let (w, h) = table_core::logo::fit((size.x, size.y), (window.width(), window.height()));
    let mut transform = *camera;
    transform.translation.z = 52.0;
    if let Ok((_, mut sprite, mut current)) = parts.single_mut() {
        sprite.image = handle;
        sprite.custom_size = Some(Vec2::new(w, h));
        *current = transform;
    } else {
        commands.spawn((
            MenuPicture,
            Sprite {
                image: handle,
                custom_size: Some(Vec2::new(w, h)),
                ..default()
            },
            transform,
            bevy::camera::visibility::RenderLayers::layer(super::TABLE_LAYER),
        ));
    }
}
#[cfg(test)]
impl Panel {
    pub(super) fn accept_files(&mut self, snapshot: Campaign, paths: &[PathBuf]) {
        let (send, receive) = mpsc::channel();
        assert!(send.send(stage(snapshot, paths)).is_ok());
        self.picker = Some(Mutex::new(receive));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use table_core::image_board::ImageBoard;
    use table_core::store::load_campaigns;

    #[test]
    fn two_handout_viewers_share_one_full_texture() {
        let mut cards = Handouts::default();
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/packs/dndavid/effects/lantern.png");
        let original = image_board::load_handout(&path).unwrap();
        let thumb = original
            .thumbnail(|| panic!("import must prime the thumbnail"))
            .unwrap();
        assert!(thumb.width <= 192 && thumb.height <= 128);

        let id = cards.add("Map", HandoutKind::Map, original).unwrap();
        let card = cards.card(id).unwrap();
        let mut images = Assets::<Image>::default();
        let mut gm = FullPicture::default();
        let mut table = FullPicture::default();
        let mut shared = image_board::SharedPictures::default();
        let first = gm.get(&mut images, card, &mut shared).unwrap().0;
        let second = table.get(&mut images, card, &mut shared).unwrap().0;
        assert_eq!(first.id(), second.id());
    }

    #[test]
    fn only_visible_menu_controls_can_remove_a_public_handout() {
        let directory = tempfile::tempdir().unwrap();
        let mut library = Library::new(directory.path());
        let mut campaign = Campaign::new("Demo");
        let id = campaign
            .handouts_mut()
            .add(
                "Letter",
                HandoutKind::Note,
                ImageBoard::new(vec![42], [1, 1]).unwrap(),
            )
            .unwrap();
        library.handouts.menu_picture = Some(("demo".into(), id));
        let mut panel = Panel::new("demo".into(), Mode::Registry);
        panel.preview = Some(id);
        for (height, hide_visible) in [(510.0, false), (720.0, true)] {
            let layout = panel.layout(&library, &campaign, 780.0, height);
            let has = |action| {
                layout
                    .controls
                    .iter()
                    .any(|control| control.action == action)
            };
            assert_eq!(has(Action::HideMenuPicture), hide_visible);
            assert!(has(Action::ShowPreview) && has(Action::ClosePreview));
        }
    }

    #[test]
    fn import_preserves_metadata_edited_while_worker_was_running() {
        let directory = tempfile::tempdir().unwrap();
        let mut library = Library::new(directory.path());
        let mut campaign = Campaign::new("Demo");
        let image = ImageBoard::new(vec![42], [1, 1]).unwrap();
        let existing = campaign
            .handouts_mut()
            .add("Existing", HandoutKind::Note, image.clone())
            .unwrap();
        let before = campaign.handouts().clone();
        let mut after = before.clone();
        assert!(after.add("Imported", HandoutKind::Note, image).is_some());
        assert!(campaign.handouts_mut().edit(
            existing,
            "New title",
            HandoutKind::Artifact,
            "Private"
        ));
        library.campaigns.push(("demo".into(), campaign));
        Panel::new("demo".into(), Mode::Registry).publish_batch(
            Ok(Batch {
                handouts: Some(ImportedHandouts { before, after }),
                imported: 1,
                ..default()
            }),
            &mut library,
        );
        let (saved, errors) = load_campaigns(&library.campaigns_dir);
        assert!(errors.is_empty());
        let handouts = saved[0].1.handouts();
        assert_eq!(handouts.card(existing).unwrap().name(), "New title");
        assert_eq!(handouts.card(existing).unwrap().comment(), "Private");
        assert_eq!(handouts.search("Imported", None).count(), 1);
    }
}
