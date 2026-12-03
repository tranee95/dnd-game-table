//! Geometry shared between the audio panel's drawing and hit testing.

use bevy::prelude::*;
use bevy::sprite::Anchor;
use table_core::audio::{
    AudioGroup, AudioTransition, LiveAudio, PlaybackChannel, SoundId, TrackId,
};
use table_core::campaign::Campaign;
use table_core::registry::TileRect;

use super::{Field, Library, Output, Page, Panel};
use crate::table::library_draw::{BACK, DIM, Pen, TEXT, clip};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Back,
    Library,
    Scene,
    Live,
    ToggleSilence,
    Fade(PlaybackChannel),
    Volume(PlaybackChannel, i8),
    PlaySound(SoundId),
    PlayTrack(TrackId, AudioGroup),
    Group(AudioGroup),
    Page(usize),
    Focus(Field),
    SelectTrack(TrackId),
    SelectSound(SoundId),
    Import,
    Report,
    Outputs,
    RefreshOutputs,
    Output(Option<usize>),
    Stop,
    PreviewTrack(TrackId),
    PreviewSound(SoundId),
    EditTrack(TrackId),
    EditSound(SoundId),
    ToggleRepeat,
    Apply,
    Delete(TrackId),
    ConfirmDelete(TrackId),
    PickTrack,
    Assign(TrackId),
    Remove(SoundId),
    Transition(AudioTransition),
}

struct Button {
    label: String,
    rect: TileRect,
    action: Action,
    active: bool,
}

struct Line {
    label: String,
    y: f32,
    size: f32,
}

pub(super) struct WindowLayout {
    body: TileRect,
    viewport: TileRect,
    width: f32,
    height: f32,
    buttons: Vec<Button>,
    lines: Vec<Line>,
}

impl WindowLayout {
    const LEFT: f32 = 20.0;
    const GAP: f32 = 8.0;
    const ROW: f32 = 32.0;
    const LIST_TOP: f32 = 208.0;

    pub(super) fn new(
        panel: &Panel,
        campaign: &Campaign,
        library: &Library,
        width: f32,
        height: f32,
    ) -> Self {
        let dock = library
            .scene_panel
            .layout(width, height, panel.scene.is_some(), false);
        let body = dock.content;
        let (width, height) = (body.w, body.h);
        let mut ui = Self {
            body,
            viewport: dock.body,
            width,
            height,
            buttons: Vec::new(),
            lines: Vec::new(),
        };
        let output = library.audio_output.as_ref();
        let title = match panel.page {
            Page::Live => crate::tr!("Звук на столе", "Live audio"),
            Page::Scene | Page::PickTrack | Page::EditSound(_) => {
                crate::tr!("Звук сцены", "Scene audio")
            }
            Page::Outputs => crate::tr!("Выход для прослушивания", "Preview output"),
            Page::Report => crate::tr!("Ошибки импорта", "Import issues"),
            _ => crate::tr!("Аудиобиблиотека", "Audio library"),
        };
        let scene_name = match panel.page {
            Page::Live | Page::Scene | Page::PickTrack | Page::EditSound(_) => panel
                .scene
                .and_then(|id| campaign.scene(id))
                .map(|scene| scene.name.as_str()),
            _ => None,
        };
        ui.line(
            scene_name.map_or_else(|| title.to_owned(), |name| format!("{title} · {name}")),
            36.0,
            24.0,
        );
        let back = if matches!(panel.page, Page::Live | Page::Library | Page::Scene) {
            crate::tr!("Закрыть", "Close")
        } else {
            crate::tr!("Назад", "Back")
        };
        ui.button(back, Action::Back, width - 108.0, 20.0, 88.0, false);
        let notice = if panel.page == Page::Live {
            library.live_audio_error.as_ref()
        } else {
            panel.notice.as_ref().or_else(|| {
                panel
                    .live
                    .then_some(library.live_audio_error.as_ref())
                    .flatten()
            })
        };
        if let Some(notice) = notice {
            ui.line(notice, height - 18.0, 14.0);
        }
        if panel.page != Page::Live {
            ui.preview_controls(output, matches!(panel.page, Page::Library | Page::Scene));
        }
        match panel.page {
            Page::Live => ui.live(panel, campaign, &library.live_audio),
            Page::Library | Page::PickTrack => ui.tracks(panel, campaign),
            Page::Scene => ui.scene(panel, campaign),
            Page::Outputs => ui.outputs(panel, output),
            Page::EditTrack(_) | Page::EditSound(_) => ui.edit(panel),
            Page::Delete(id) => ui.delete(panel, campaign, id),
            Page::Report => ui.report(panel),
        }
        for button in &mut ui.buttons {
            button.rect.x += body.x;
            button.rect.y += body.y;
        }
        ui.buttons
            .retain(|button| dock.body.contains_rect(button.rect));
        ui.lines.retain(|line| {
            let middle = body.y + line.y;
            middle - line.size * 0.5 >= dock.body.y
                && middle + line.size * 0.5 <= dock.body.y + dock.body.h
        });
        ui
    }

    fn wide(&self) -> f32 {
        self.width - 2.0 * Self::LEFT
    }

    fn footer_y(&self) -> f32 {
        self.height - 68.0
    }

    fn line(&mut self, label: impl Into<String>, y: f32, size: f32) {
        self.lines.push(Line {
            label: label.into(),
            y,
            size,
        });
    }

    fn button(
        &mut self,
        label: impl Into<String>,
        action: Action,
        x: f32,
        y: f32,
        w: f32,
        active: bool,
    ) {
        self.buttons.push(Button {
            label: label.into(),
            rect: TileRect {
                x,
                y,
                w,
                h: Self::ROW,
            },
            action,
            active,
        });
    }

    fn row<const N: usize>(&mut self, y: f32, buttons: [(&str, Action, bool); N]) {
        #[allow(clippy::cast_precision_loss)]
        let count = N as f32;
        let w = (self.wide() - Self::GAP * (count - 1.0)) / count;
        let mut x = Self::LEFT;
        for (label, action, active) in buttons {
            self.button(label, action, x, y, w, active);
            x += w + Self::GAP;
        }
    }

    fn preview_controls(&mut self, output: Option<&Output>, change_output: bool) {
        let label = output.map_or_else(
            || {
                crate::tr!(
                    "Общий выход · услышит стол",
                    "Shared output · audible at the table"
                )
                .into()
            },
            |output| crate::tr_format!("Приватно · {}", "Private · {}", output.name),
        );
        if change_output {
            self.button(
                label,
                Action::Outputs,
                Self::LEFT,
                60.0,
                self.wide() - 96.0,
                false,
            );
        } else {
            self.line(label, 76.0, 15.0);
        }
        self.button(
            crate::tr!("Стоп", "Stop"),
            Action::Stop,
            self.width - 108.0,
            60.0,
            88.0,
            false,
        );
    }

    fn tabs(&mut self, panel: &Panel, scene: bool) {
        if panel.live {
            self.row(
                100.0,
                [
                    (crate::tr!("На столе", "Live"), Action::Live, false),
                    (crate::tr!("Библиотека", "Library"), Action::Library, !scene),
                    (
                        crate::tr!("Звук сцены", "Scene audio"),
                        Action::Scene,
                        scene,
                    ),
                ],
            );
        } else if panel.scene.is_some() {
            self.row(
                100.0,
                [
                    (crate::tr!("Библиотека", "Library"), Action::Library, !scene),
                    (
                        crate::tr!("Звук сцены", "Scene audio"),
                        Action::Scene,
                        scene,
                    ),
                ],
            );
        }
    }

    fn tracks(&mut self, panel: &Panel, campaign: &Campaign) {
        let picking = panel.page == Page::PickTrack;
        if picking {
            self.line(
                crate::tr!(
                    "Выберите запись для сцены",
                    "Choose a recording for the scene"
                ),
                116.0,
                16.0,
            );
        } else {
            self.tabs(panel, false);
            if panel.report.is_empty() {
                self.line(
                    crate::tr!(
                        "Переносите файл кампании .ron вместе с одноимённой папкой .audio",
                        "Move the campaign .ron file together with its matching .audio folder"
                    ),
                    189.0,
                    14.0,
                );
            } else {
                self.button(
                    crate::tr!("Ошибки импорта…", "Import issues…"),
                    Action::Report,
                    Self::LEFT,
                    174.0,
                    170.0,
                    false,
                );
            }
        }
        let search = if panel.search.is_empty() {
            crate::tr!("Поиск по названию", "Search by name")
        } else {
            &panel.search
        };
        let search_label = field_label(search, panel.focus == Some(Field::Search));
        let search_width = if picking {
            self.wide()
        } else {
            self.wide() - 124.0
        };
        self.button(
            search_label,
            Action::Focus(Field::Search),
            Self::LEFT,
            142.0,
            search_width,
            false,
        );

        if !picking {
            self.button(
                crate::tr!("Добавить файлы", "Add files"),
                Action::Import,
                self.width - 136.0,
                142.0,
                116.0,
                false,
            );
        }
        let rows = campaign
            .audio()
            .search(&panel.search)
            .map(|track| {
                let id = track.id();
                let seconds = track.duration_ms() / 1_000;
                let millis = track.duration_ms() % 1_000;
                (
                    format!(
                        "{:02}:{:02}.{millis:03}  ·  {}",
                        seconds / 60,
                        seconds % 60,
                        track.name()
                    ),
                    Some(Action::SelectTrack(id)),
                    panel.selected_track == Some(id),
                )
            })
            .collect::<Vec<_>>();
        if rows.is_empty() {
            self.line(
                crate::tr!("Записей не найдено", "No recordings found"),
                222.0,
                15.0,
            );
        }
        let extra_footer = if panel.live && !picking {
            Self::ROW + 4.0
        } else {
            0.0
        };
        self.list_at(panel.page_index, rows, Self::LIST_TOP, extra_footer);
        if let Some(id) = panel.selected_track {
            if extra_footer > 0.0 {
                self.live_track_actions(id);
            }
            self.track_actions(id, picking);
        }
    }

    fn live_track_actions(&mut self, id: TrackId) {
        self.row(
            self.footer_y() - Self::ROW - 4.0,
            [
                (
                    crate::tr!("Музыка на стол", "Music to table"),
                    Action::PlayTrack(id, AudioGroup::Music),
                    false,
                ),
                (
                    crate::tr!("Фон на стол", "Ambience to table"),
                    Action::PlayTrack(id, AudioGroup::Ambience),
                    false,
                ),
                (
                    crate::tr!("Эффект на стол", "Effect to table"),
                    Action::PlayTrack(id, AudioGroup::Effects),
                    false,
                ),
            ],
        );
    }

    fn track_actions(&mut self, id: TrackId, picking: bool) {
        let preview = (
            crate::tr!("Слушать", "Preview"),
            Action::PreviewTrack(id),
            false,
        );
        if picking {
            self.row(
                self.footer_y(),
                [
                    preview,
                    (crate::tr!("Назначить", "Assign"), Action::Assign(id), true),
                ],
            );
        } else {
            self.row(
                self.footer_y(),
                [
                    preview,
                    (
                        crate::tr!("Переименовать", "Rename"),
                        Action::EditTrack(id),
                        false,
                    ),
                    (crate::tr!("Удалить…", "Delete…"), Action::Delete(id), false),
                ],
            );
        }
    }

    fn live(&mut self, panel: &Panel, campaign: &Campaign, live: &LiveAudio) {
        for (channel, y) in [
            (PlaybackChannel::Music, 58.0),
            (PlaybackChannel::Ambience, 98.0),
        ] {
            let cue = live.current(channel);
            let name = group_name(channel.group());
            let label = cue.map_or_else(
                || format!("{name} · —"),
                |cue| format!("{name} · {}% · {}", cue.volume, cue.label),
            );
            self.line(fit(&label, self.width - 202.0, 16.0), y + 16.0, 16.0);
            if cue.is_some() {
                for (label, action, offset, width) in [
                    ("−", Action::Volume(channel, -10), 172.0, 36.0),
                    ("+", Action::Volume(channel, 10), 130.0, 36.0),
                    (
                        crate::tr!("Стоп", "Stop"),
                        Action::Fade(channel),
                        88.0,
                        68.0,
                    ),
                ] {
                    self.button(label, action, self.width - offset, y, width, false);
                }
            }
        }
        self.row(
            140.0,
            [
                (crate::tr!("Библиотека", "Library"), Action::Library, false),
                (
                    if live.silent() {
                        crate::tr!("Вернуть звук", "Restore sound")
                    } else {
                        crate::tr!("Тишина", "Silence")
                    },
                    Action::ToggleSilence,
                    live.silent(),
                ),
            ],
        );
        self.row(
            176.0,
            AudioGroup::ALL.map(|group| {
                (
                    group_name(group),
                    Action::Group(group),
                    group == panel.group,
                )
            }),
        );
        let current = PlaybackChannel::ALL
            .into_iter()
            .find(|channel| channel.group() == panel.group)
            .and_then(|channel| live.current(channel));
        let rows = panel
            .scene
            .and_then(|id| campaign.audio().scene(id))
            .into_iter()
            .flat_map(|scene| scene.sounds(panel.group))
            .map(|(&id, sound)| {
                (
                    format!("{}  ·  {}%", sound.label, sound.volume),
                    Some(Action::PlaySound(id)),
                    current.is_some_and(|cue| cue.assignment == Some(id)),
                )
            })
            .collect::<Vec<_>>();
        if rows.is_empty() {
            self.line(
                crate::tr!(
                    "В этой группе пока нет назначений",
                    "No sounds assigned to this group"
                ),
                228.0,
                15.0,
            );
        }
        self.list_at(panel.page_index, rows, 216.0, 0.0);
    }

    fn scene(&mut self, panel: &Panel, campaign: &Campaign) {
        self.tabs(panel, true);
        self.row(
            136.0,
            AudioGroup::ALL.map(|group| {
                (
                    group_name(group),
                    Action::Group(group),
                    group == panel.group,
                )
            }),
        );
        let scene = panel.scene.and_then(|id| campaign.audio().scene(id));
        let transition = scene.map_or(AudioTransition::Continue, |audio| {
            audio.transition(panel.group)
        });
        if panel.group != AudioGroup::Effects {
            self.transitions(panel, transition);
        }
        let rows = scene
            .into_iter()
            .flat_map(|audio| audio.sounds(panel.group))
            .map(|(&id, sound)| {
                let prefix = if transition == AudioTransition::Start(id) {
                    "▶ "
                } else {
                    ""
                };
                (
                    format!("{prefix}{}  ·  {}%", sound.label, sound.volume),
                    Some(Action::SelectSound(id)),
                    panel.selected_sound == Some(id),
                )
            })
            .collect::<Vec<_>>();
        if rows.is_empty() {
            self.line(
                crate::tr!(
                    "В этой группе пока нет назначений",
                    "No sounds assigned to this group"
                ),
                222.0,
                15.0,
            );
        }
        self.list(panel.page_index, rows);
        if let Some(id) = panel.selected_sound {
            self.row(
                self.footer_y(),
                [
                    (
                        crate::tr!("Назначить…", "Assign…"),
                        Action::PickTrack,
                        false,
                    ),
                    (
                        crate::tr!("Слушать", "Preview"),
                        Action::PreviewSound(id),
                        false,
                    ),
                    (crate::tr!("Правка", "Edit"), Action::EditSound(id), false),
                    (crate::tr!("Убрать", "Remove"), Action::Remove(id), false),
                ],
            );
        } else {
            self.row(
                self.footer_y(),
                [(
                    crate::tr!("Назначить запись…", "Assign recording…"),
                    Action::PickTrack,
                    false,
                )],
            );
        }
    }

    fn transitions(&mut self, panel: &Panel, current: AudioTransition) {
        let continue_button = (
            crate::tr!("Продолжить текущее", "Continue current"),
            Action::Transition(AudioTransition::Continue),
            current == AudioTransition::Continue,
        );
        let fade_button = (
            crate::tr!("Плавно выключить", "Fade out"),
            Action::Transition(AudioTransition::FadeOut),
            current == AudioTransition::FadeOut,
        );
        if let Some(id) = panel.selected_sound {
            let start = (
                crate::tr!("Включить выбранное", "Start selected"),
                Action::Transition(AudioTransition::Start(id)),
                current == AudioTransition::Start(id),
            );
            self.row(172.0, [continue_button, fade_button, start]);
        } else {
            self.row(172.0, [continue_button, fade_button]);
        }
    }

    fn outputs(&mut self, panel: &Panel, current: Option<&Output>) {
        self.line(
            crate::tr!(
                "Выберите отдельные наушники или общий выход",
                "Choose separate headphones or the shared output"
            ),
            124.0,
            16.0,
        );
        self.row(
            154.0,
            [
                (
                    crate::tr!("Общий выход", "Shared output"),
                    Action::Output(None),
                    current.is_none(),
                ),
                (
                    crate::tr!("Обновить список", "Refresh outputs"),
                    Action::RefreshOutputs,
                    false,
                ),
            ],
        );
        self.list(
            panel.page_index,
            panel
                .outputs
                .iter()
                .enumerate()
                .map(|(index, output)| {
                    (
                        output.name.clone(),
                        Some(Action::Output(Some(index))),
                        current.is_some_and(|selected| selected.id == output.id),
                    )
                })
                .collect(),
        );
        if panel.outputs.is_empty() {
            self.line(
                crate::tr!("Отдельных выходов не найдено", "No separate outputs found"),
                222.0,
                15.0,
            );
        }
    }

    fn edit(&mut self, panel: &Panel) {
        let sound = matches!(panel.page, Page::EditSound(_));
        self.line(
            if sound {
                crate::tr!("Подпись кнопки", "Button label")
            } else {
                crate::tr!("Название записи", "Recording name")
            },
            124.0,
            16.0,
        );
        self.button(
            field_label(&panel.name, panel.focus == Some(Field::Name)),
            Action::Focus(Field::Name),
            Self::LEFT,
            140.0,
            self.wide(),
            false,
        );
        if sound {
            self.line(
                crate::tr!("Стартовая громкость (0–100%)", "Starting volume (0–100%)"),
                197.0,
                16.0,
            );
            self.button(
                field_label(&panel.volume, panel.focus == Some(Field::Volume)),
                Action::Focus(Field::Volume),
                Self::LEFT,
                214.0,
                self.wide(),
                false,
            );
            if panel.group == AudioGroup::Music {
                let label = if panel.repeat {
                    crate::tr!("Повтор включён", "Loop on")
                } else {
                    crate::tr!("Повтор выключен", "Loop off")
                };
                self.row(258.0, [(label, Action::ToggleRepeat, panel.repeat)]);
            }
        }
        self.row(
            self.footer_y(),
            [(crate::tr!("Сохранить", "Save"), Action::Apply, true)],
        );
    }

    fn delete(&mut self, panel: &Panel, campaign: &Campaign, id: TrackId) {
        let usages = campaign.audio_usage(id);
        if usages.is_empty() {
            if let Some(track) = campaign.audio().track(id) {
                self.line(
                    crate::tr_format!(
                        "Удалить запись «{}» и её копию?",
                        "Delete “{}” and its copy?",
                        track.name()
                    ),
                    144.0,
                    18.0,
                );
            }
            self.row(
                self.footer_y(),
                [(
                    crate::tr!("Удалить запись", "Delete recording"),
                    Action::ConfirmDelete(id),
                    false,
                )],
            );
        } else {
            self.line(
                crate::tr!(
                    "Сначала уберите назначения в этих сценах",
                    "Remove assignments from these scenes first"
                ),
                144.0,
                16.0,
            );
            self.list(
                panel.page_index,
                usages
                    .into_iter()
                    .map(|(_, name)| (name.to_owned(), None, false))
                    .collect(),
            );
        }
    }

    fn report(&mut self, panel: &Panel) {
        let width = text_capacity(self.wide(), 15.0).max(1);
        let rows = panel
            .report
            .iter()
            .flat_map(|error| {
                let chars: Vec<_> = error.chars().collect();
                chars
                    .chunks(width)
                    .map(|chunk| (chunk.iter().collect(), None, false))
                    .collect::<Vec<_>>()
            })
            .collect();
        self.list(panel.page_index, rows);
    }

    fn list(&mut self, requested_page: usize, rows: Vec<(String, Option<Action>, bool)>) {
        self.list_at(requested_page, rows, Self::LIST_TOP, 0.0);
    }

    fn list_at(
        &mut self,
        requested_page: usize,
        rows: Vec<(String, Option<Action>, bool)>,
        top: f32,
        extra_footer: f32,
    ) {
        #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
        let size = (((self.height - 108.0 - extra_footer - top) / (Self::ROW + 4.0)).floor()
            as usize)
            .max(1);
        let pages = rows.len().div_ceil(size).max(1);
        let page = requested_page.min(pages - 1);
        let mut y = top;
        for (label, action, active) in rows.into_iter().skip(page * size).take(size) {
            if let Some(action) = action {
                self.button(label, action, Self::LEFT, y, self.wide(), active);
            } else {
                self.line(label, y + Self::ROW / 2.0, 15.0);
            }
            y += Self::ROW + 4.0;
        }
        if pages > 1 {
            let y = self.height - 104.0 - extra_footer;
            if page > 0 {
                self.button("‹", Action::Page(page - 1), Self::LEFT, y, 44.0, false);
            }
            if page + 1 < pages {
                self.button(
                    "›",
                    Action::Page(page + 1),
                    Self::LEFT + 52.0,
                    y,
                    44.0,
                    false,
                );
            }
            self.button(
                format!("{} / {pages}", page + 1),
                Action::Page(page),
                Self::LEFT + 104.0,
                y,
                90.0,
                false,
            );
        }
    }

    pub(super) fn hit(&self, point: Vec2) -> Option<Action> {
        self.buttons
            .iter()
            .find(|button| button.rect.contains(point.x, point.y))
            .map(|button| button.action)
    }

    pub(super) fn draw(self, pen: &mut Pen, cursor: Option<Vec2>) {
        pen.rect(self.viewport, BACK, 38.0);
        for line in self.lines {
            let width = self.width
                - if line.size > 18.0 {
                    140.0
                } else {
                    2.0 * Self::LEFT
                };
            pen.text(
                &fit(&line.label, width, line.size),
                self.body.x + Self::LEFT,
                self.body.y + line.y,
                line.size,
                if line.size > 18.0 { TEXT } else { DIM },
                Anchor::CENTER_LEFT,
            );
        }
        for button in self.buttons {
            let hover = cursor.is_some_and(|p| button.rect.contains(p.x, p.y));
            pen.button(
                button.rect,
                &fit(&button.label, button.rect.w - 8.0, 15.0),
                hover || button.active,
            );
        }
    }
}

fn group_name(group: AudioGroup) -> &'static str {
    match group {
        AudioGroup::Music => crate::tr!("Музыка", "Music"),
        AudioGroup::Ambience => crate::tr!("Окружение", "Ambience"),
        AudioGroup::Effects => crate::tr!("Короткие звуки", "Short sounds"),
    }
}

fn field_label(value: &str, focused: bool) -> String {
    if focused {
        format!("{value}|")
    } else {
        value.to_owned()
    }
}

fn fit(label: &str, width: f32, size: f32) -> String {
    clip(label, text_capacity(width, size))
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn text_capacity(width: f32, size: f32) -> usize {
    (width / (size * 0.55)) as usize
}
