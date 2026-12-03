//! Campaign audio library, scene preparation and live controls in the GM window.

mod layout;
mod live;
mod preview;

use std::sync::{Mutex, mpsc};

use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::prelude::*;
use table_core::audio::{
    AUDIO_EXTENSIONS, AudioGroup, SceneSound, SoundId, StagedAudio, TrackId, audio_path,
    delete_audio, stage_audio,
};
use table_core::campaign::{Campaign, CampaignSceneId};
use table_core::screens::edit_text;
use table_core::store::save_campaign;

use super::library::Library;
use super::library_draw::Pen;
use layout::{Action, WindowLayout};
pub(super) use live::{Playback, update as update_playback};
pub(super) use preview::Output;

pub(super) use preview::Preview;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Live,
    Library,
    Scene,
    PickTrack,
    Outputs,
    EditTrack(TrackId),
    EditSound(SoundId),
    Delete(TrackId),
    Report,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Search,
    Name,
    Volume,
}

pub(super) struct Panel {
    file: String,
    scene: Option<CampaignSceneId>,
    page: Page,
    return_to: Page,
    live: bool,
    group: AudioGroup,
    page_index: usize,
    selected_track: Option<TrackId>,
    selected_sound: Option<SoundId>,
    search: String,
    name: String,
    volume: String,
    repeat: bool,
    focus: Option<Field>,
    outputs: Vec<Output>,
    report: Vec<String>,
    notice: Option<String>,
    hovered: Option<Action>,
    pointer: Option<(Option<Vec2>, Vec2)>,
    picker: Option<Mutex<mpsc::Receiver<Option<StagedAudio>>>>,
}

impl Panel {
    pub(super) fn new(file: String, scene: Option<CampaignSceneId>) -> Self {
        let page = if scene.is_some() {
            Page::Scene
        } else {
            Page::Library
        };
        Self {
            file,
            scene,
            page,
            return_to: page,
            live: false,
            group: AudioGroup::Music,
            page_index: 0,
            selected_track: None,
            selected_sound: None,
            search: String::new(),
            name: String::new(),
            volume: String::new(),
            repeat: false,
            focus: None,
            outputs: Vec::new(),
            report: Vec::new(),
            notice: None,
            hovered: None,
            pointer: None,
            picker: None,
        }
    }

    pub(super) fn live(file: String, scene: CampaignSceneId) -> Self {
        let mut panel = Self::new(file, Some(scene));
        panel.live = true;
        panel.switch(Page::Live);
        panel
    }

    fn switch(&mut self, page: Page) {
        self.page = page;
        self.page_index = 0;
        self.focus = matches!(page, Page::Library | Page::PickTrack).then_some(Field::Search);
    }

    fn open_subpage(&mut self, page: Page) {
        self.return_to = self.page;
        self.switch(page);
    }

    fn campaign<'a>(&self, library: &'a Library) -> Option<&'a Campaign> {
        library
            .campaigns
            .iter()
            .find(|(file, _)| *file == self.file)
            .map(|(_, campaign)| campaign)
    }

    fn sound<'a>(&self, campaign: &'a Campaign, id: SoundId) -> Option<&'a SceneSound> {
        campaign
            .audio()
            .scene(self.scene?)?
            .sounds(self.group)
            .get(&id)
    }

    fn typed(&mut self, key: &KeyboardInput) {
        let Some(field) = self.focus else {
            return;
        };
        let text = key.text.as_deref().unwrap_or("");
        let target = match field {
            Field::Name => &mut self.name,
            Field::Volume => &mut self.volume,
            Field::Search => &mut self.search,
        };
        let before = target.clone();
        edit_text(target, text, key.key_code == KeyCode::Backspace);
        if field == Field::Search && *target != before {
            self.page_index = 0;
            self.selected_track = None;
        }
    }

    pub(super) fn update(
        library: &mut ResMut<Library>,
        preview: &mut Preview,
        window: &Window,
        mouse: &ButtonInput<MouseButton>,
        keys: Vec<KeyboardInput>,
    ) -> bool {
        if let Some(error) = preview.maintain()
            && let Some(panel) = &mut library.audio_panel
        {
            panel.notice = Some(crate::tr_format!(
                "Прослушивание остановлено. Проверьте выход и запустите снова. {error}",
                "Preview stopped. Check the output and try again. {error}"
            ));
        }
        if !keys.is_empty() || mouse.just_pressed(MouseButton::Left) {
            Self::input(library, preview, window, mouse, keys.into_iter());
        }
        let (hovered, changed) = Self::idle(library.bypass_change_detection(), window);
        if changed {
            library.set_changed();
        }
        hovered
    }

    fn input(
        library: &mut Library,
        preview: &mut Preview,
        window: &Window,
        mouse: &ButtonInput<MouseButton>,
        keys: impl Iterator<Item = KeyboardInput>,
    ) {
        let Some(mut panel) = library.audio_panel.take() else {
            return;
        };
        let mut stay = true;
        for key in keys.filter(|key| key.state == ButtonState::Pressed) {
            match (key.key_code, panel.page) {
                (KeyCode::Escape, _) => {
                    stay = panel.activate(Action::Back, library, preview);
                    break;
                }
                (
                    KeyCode::Enter | KeyCode::NumpadEnter,
                    Page::EditTrack(_) | Page::EditSound(_),
                ) => {
                    panel.activate(Action::Apply, library, preview);
                }
                _ => panel.typed(&key),
            }
        }
        if stay
            && mouse.just_pressed(MouseButton::Left)
            && let Some(cursor) = window.cursor_position()
            && let Some(campaign) = panel.campaign(library)
        {
            let ui = WindowLayout::new(&panel, campaign, library, window.width(), window.height());
            if let Some(action) = ui.hit(cursor) {
                stay = panel.activate(action, library, preview);
            }
        }
        if stay {
            panel.pointer = None;
            library.audio_panel = Some(panel);
        } else {
            preview.stop();
            library.audio_panel_closed = true;
        }
    }

    fn hit(&self, library: &Library, window: &Window) -> Option<Action> {
        let point = window.cursor_position()?;
        let campaign = self.campaign(library)?;
        WindowLayout::new(self, campaign, library, window.width(), window.height()).hit(point)
    }

    fn idle(library: &mut Library, window: &Window) -> (bool, bool) {
        let Some(mut panel) = library.audio_panel.take() else {
            return (false, false);
        };
        let position = (
            window.cursor_position(),
            Vec2::new(window.width(), window.height()),
        );
        let data_changed = panel.receive_import(library);
        let previous = panel.hovered;
        if data_changed || panel.pointer != Some(position) {
            panel.hovered = panel.hit(library, window);
            panel.pointer = Some(position);
        }
        let result = (
            panel.hovered.is_some(),
            data_changed || panel.hovered != previous,
        );
        library.audio_panel = Some(panel);
        result
    }

    pub(super) fn draw(&self, pen: &mut Pen, library: &Library, cursor: Option<Vec2>) {
        if let Some(campaign) = self.campaign(library) {
            WindowLayout::new(self, campaign, library, pen.width, pen.height).draw(pen, cursor);
        }
    }

    fn save_change(
        &mut self,
        library: &mut Library,
        change: impl FnOnce(&mut Campaign) -> bool,
    ) -> bool {
        let dir = library.campaigns_dir.clone();
        let Some(campaign) = library.campaign_mut(&self.file) else {
            return false;
        };
        let old = campaign.audio().clone();
        if !change(campaign) {
            self.notice = Some(
                crate::tr!(
                    "Проверьте название и громкость от 0 до 100",
                    "Enter a name and a volume from 0 to 100"
                )
                .into(),
            );
            return false;
        }
        match save_campaign(&dir, &self.file, campaign) {
            Ok(()) => {
                self.notice = Some(crate::tr!("Сохранено", "Saved").into());
                true
            }
            Err(error) => {
                *campaign.audio_mut() = old;
                self.error(&error);
                false
            }
        }
    }

    fn error(&mut self, error: &impl std::fmt::Display) {
        self.notice = Some(error.to_string());
    }

    fn start_picker(&mut self, library: &Library) {
        if self.picker.is_some() {
            return;
        }
        let dir = library.campaigns_dir.clone();
        let file = self.file.clone();
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            let files = rfd::FileDialog::new()
                .add_filter(
                    crate::tr!("Аудиозаписи", "Audio recordings"),
                    AUDIO_EXTENSIONS,
                )
                .pick_files()
                .unwrap_or_default();
            let _ = send.send((!files.is_empty()).then(|| stage_audio(&dir, &file, &files)));
        });
        self.picker = Some(Mutex::new(receive));
        self.notice =
            Some(crate::tr!("Выбор и импорт файлов…", "Selecting and importing files…").into());
    }

    fn receive_import(&mut self, library: &mut Library) -> bool {
        let Some(picker) = self.picker.as_mut() else {
            return false;
        };
        let staged = match picker.get_mut().ok().map(|receiver| receiver.try_recv()) {
            Some(Ok(staged)) => staged,
            Some(Err(mpsc::TryRecvError::Empty)) => return false,
            _ => None,
        };
        self.picker = None;
        let Some(staged) = staged else {
            self.notice = None;
            return true;
        };
        let dir = library.campaigns_dir.clone();
        let Some(campaign) = library.campaign_mut(&self.file) else {
            return false;
        };
        match staged.publish(&dir, &self.file, campaign) {
            Ok(report) => {
                let added = report.added.len();
                self.notice = Some(crate::tr_format!(
                    "Импортировано аудиозаписей — {added}",
                    "Imported recordings ({added})"
                ));
                self.report = report
                    .failed
                    .into_iter()
                    .map(|failure| {
                        let file = failure
                            .path
                            .file_name()
                            .unwrap_or(failure.path.as_os_str())
                            .to_string_lossy();
                        format!("{file} — {}", failure.reason)
                    })
                    .collect();
                if !self.report.is_empty() && self.page == Page::Library {
                    self.open_subpage(Page::Report);
                }
            }
            Err(error) => self.error(&error),
        }
        true
    }

    fn preview(&mut self, library: &Library, preview: &mut Preview, track: TrackId, volume: u8) {
        let Some(track) = self.campaign(library).and_then(|c| c.audio().track(track)) else {
            return;
        };
        let path = audio_path(&library.campaigns_dir, &self.file, track);
        match preview.play(
            library.audio_output.as_ref(),
            &path,
            volume,
            library.live_output.as_ref(),
            library.live_audio.silent(),
        ) {
            Ok(()) => {
                self.notice = Some(crate::tr_format!(
                    "Запущено прослушивание «{}»",
                    "Preview started for “{}”",
                    track.name()
                ));
            }
            Err(error) => self.error(&error),
        }
    }
}

impl Panel {
    fn trigger(
        &mut self,
        library: &mut Library,
        group: AudioGroup,
        sound: &SceneSound,
        assignment: Option<SoundId>,
    ) {
        self.notice = None;
        library.live_audio_error = None;
        library.live_audio.trigger(group, sound, assignment);
    }

    fn play_sound(&mut self, library: &mut Library, id: SoundId) {
        if let Some(sound) = self
            .campaign(library)
            .and_then(|c| self.sound(c, id))
            .cloned()
        {
            self.trigger(library, self.group, &sound, Some(id));
        }
    }

    fn play_track(&mut self, library: &mut Library, id: TrackId, group: AudioGroup) {
        if let Some(sound) = self
            .campaign(library)
            .and_then(|c| c.audio().track(id))
            .map(SceneSound::new)
        {
            self.trigger(library, group, &sound, None);
        }
    }

    /// Returns whether the panel should remain open.
    fn activate(&mut self, action: Action, library: &mut Library, preview: &mut Preview) -> bool {
        match action {
            Action::Back if matches!(self.page, Page::Live | Page::Library | Page::Scene) => {
                if self.picker.is_some() {
                    self.notice = Some(
                        crate::tr!(
                            "Дождитесь завершения импорта",
                            "Wait for the import to finish"
                        )
                        .into(),
                    );
                    return true;
                }
                return false;
            }
            Action::Back => self.switch(self.return_to),
            Action::Library => self.switch(Page::Library),
            Action::Scene => self.switch(Page::Scene),
            Action::Live => {
                preview.stop();
                self.switch(Page::Live);
            }
            Action::ToggleSilence => library.live_audio.toggle_silence(),
            Action::Volume(channel, delta) => library.live_audio.adjust_volume(channel, delta),
            Action::Fade(channel) => library.live_audio.stop(channel),
            Action::PlaySound(id) => self.play_sound(library, id),
            Action::PlayTrack(id, group) => self.play_track(library, id, group),
            Action::Group(group) => {
                self.group = group;
                self.selected_sound = None;
                self.page_index = 0;
            }
            Action::Page(index) => self.page_index = index,
            Action::Focus(field) => self.focus = Some(field),
            Action::SelectTrack(id) => self.selected_track = Some(id),
            Action::SelectSound(id) => self.selected_sound = Some(id),
            Action::Import => self.start_picker(library),
            Action::Report => self.open_subpage(Page::Report),
            Action::Outputs => {
                self.refresh_outputs(library);
                self.open_subpage(Page::Outputs);
            }
            Action::RefreshOutputs => self.refresh_outputs(library),
            Action::Output(index) => {
                preview.stop();
                library.audio_output = index.and_then(|index| self.outputs.get(index).cloned());
                self.notice = None;
                self.switch(self.return_to);
            }
            Action::Stop => {
                preview.stop();
                self.notice = None;
            }
            Action::PreviewTrack(id) => self.preview(library, preview, id, 100),
            Action::PreviewSound(id) => {
                if let Some((track, volume)) = self
                    .campaign(library)
                    .and_then(|c| self.sound(c, id))
                    .map(|sound| (sound.track, sound.volume))
                {
                    self.preview(library, preview, track, volume);
                }
            }
            Action::EditTrack(id) => {
                if let Some(track) = self.campaign(library).and_then(|c| c.audio().track(id)) {
                    self.name = track.name().to_owned();
                    self.open_subpage(Page::EditTrack(id));
                    self.focus = Some(Field::Name);
                }
            }
            Action::EditSound(id) => {
                if let Some(sound) = self.campaign(library).and_then(|c| self.sound(c, id)) {
                    self.name.clone_from(&sound.label);
                    self.volume = sound.volume.to_string();
                    self.repeat = sound.repeat_music;
                    self.open_subpage(Page::EditSound(id));
                    self.focus = Some(Field::Name);
                }
            }
            Action::ToggleRepeat => self.repeat = !self.repeat,
            Action::Apply => self.apply_fields(library),
            Action::Delete(id) => self.open_subpage(Page::Delete(id)),
            Action::ConfirmDelete(id) => self.delete(library, preview, id),
            Action::PickTrack => {
                self.selected_track = None;
                self.open_subpage(Page::PickTrack);
            }
            Action::Assign(id) => self.assign(library, id),
            Action::Remove(id) => {
                if let Some(scene) = self.scene
                    && self.save_change(library, |c| c.audio_mut().remove_sound(scene, id))
                {
                    self.selected_sound = None;
                }
            }
            Action::Transition(transition) => {
                if let Some(scene) = self.scene {
                    let group = self.group;
                    self.save_change(library, |c| {
                        c.set_audio_transition(scene, group, transition)
                    });
                }
            }
        }
        true
    }

    fn refresh_outputs(&mut self, library: &Library) {
        match Output::list(library.live_output.as_ref()) {
            Ok(outputs) => {
                self.outputs = outputs;
                self.notice = None;
            }
            Err(error) => {
                self.outputs.clear();
                self.error(&error);
            }
        }
    }

    fn apply_fields(&mut self, library: &mut Library) {
        let name = self.name.trim().to_owned();
        let changed = match self.page {
            Page::EditTrack(id) => self.save_change(library, |c| c.audio_mut().rename(id, &name)),
            Page::EditSound(id) => {
                let (Some(scene), Some(mut sound)) = (
                    self.scene,
                    self.campaign(library)
                        .and_then(|c| self.sound(c, id))
                        .cloned(),
                ) else {
                    return;
                };
                let Ok(volume) = self.volume.trim().parse() else {
                    self.notice = Some(
                        crate::tr!("Громкость от 0 до 100", "Enter a volume from 0 to 100").into(),
                    );
                    return;
                };
                sound.label = name;
                sound.volume = volume;
                sound.repeat_music = self.repeat;
                let group = self.group;
                self.save_change(library, |c| {
                    c.audio_mut().update_sound(scene, group, id, sound)
                })
            }
            _ => false,
        };
        if changed {
            self.switch(self.return_to);
        }
    }

    fn assign(&mut self, library: &mut Library, track: TrackId) {
        let (Some(scene), Some(sound)) = (
            self.scene,
            self.campaign(library)
                .and_then(|c| c.audio().track(track))
                .map(SceneSound::new),
        ) else {
            return;
        };
        let group = self.group;
        let mut added = None;
        if self.save_change(library, |c| {
            added = c.set_sound(scene, group, sound);
            added.is_some()
        }) {
            self.selected_sound = added;
            self.switch(Page::Scene);
            // New IDs are ordered at the end of the assignment list.
            self.page_index = usize::MAX;
        }
    }

    fn delete(&mut self, library: &mut Library, preview: &mut Preview, id: TrackId) {
        let dir = library.campaigns_dir.clone();
        let Some(campaign) = library.campaign_mut(&self.file) else {
            return;
        };
        preview.stop();
        match delete_audio(&dir, &self.file, campaign, id) {
            Ok(true) => {
                self.notice = Some(crate::tr!("Запись удалена", "Recording deleted").into());
            }
            Ok(false) => return,
            Err(error) => self.error(&error),
        }
        if campaign.audio().track(id).is_none() {
            self.selected_track = None;
            self.switch(Page::Library);
        }
    }
}

pub(super) fn live_label(library: &Library) -> (String, bool) {
    use table_core::audio::PlaybackChannel;

    let live = &library.live_audio;
    if live.silent() {
        return (
            crate::tr!("Звук · Тишина", "Audio · Silence").to_owned(),
            true,
        );
    }
    let label = |channel| {
        live.current(channel).map_or_else(
            || "—".to_owned(),
            |cue| {
                format!(
                    "{} {}%",
                    super::library_draw::clip(&cue.label, 9),
                    cue.volume
                )
            },
        )
    };
    let music = label(PlaybackChannel::Music);
    let ambience = label(PlaybackChannel::Ambience);
    (
        crate::tr_format!(
            "Звук · {music} / {ambience}",
            "Audio · {music} / {ambience}"
        ),
        false,
    )
}

#[cfg(test)]
mod import_tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn back_waits_for_pending_import() {
        let dir = tempfile::tempdir().unwrap();
        let mut library = Library::new(dir.path());
        let mut panel = Panel::new("campaign".to_owned(), None);
        let (send, receive) = mpsc::channel();
        panel.picker = Some(Mutex::new(receive));
        let mut preview = Preview::default();
        assert!(panel.activate(Action::Back, &mut library, &mut preview));
        send.send(None).unwrap();
        assert!(panel.receive_import(&mut library));
        assert!(!panel.activate(Action::Back, &mut library, &mut preview));
    }
}
