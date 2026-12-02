//! Shared output for music, ambience and one-shot sounds.

use bevy::prelude::*;
use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player};
use table_core::audio::{Cue, FADE_SECONDS, PlaybackChannel, audio_path, open_playback};

use super::{Library, Preview};
use crate::table::library::Opened;

#[derive(Default)]
pub(in crate::table) struct Playback {
    file: Option<String>,
    channels: [Option<Voice>; 2],
    fading: Vec<Voice>,
    effects: Vec<(Player, f32)>,
    sink: Option<MixerDeviceSink>,
}

struct Voice {
    id: u64,
    player: Player,
    fade: f32,
    gain: f32,
}

impl Voice {
    fn update(&mut self, fade: f32, silent: bool) {
        self.fade = fade.clamp(0.0, 1.0);
        self.player
            .set_volume(if silent { 0.0 } else { self.fade * self.gain });
    }
}

impl Playback {
    fn start(
        &mut self,
        library: &mut Library,
        preview: &mut Preview,
        file: &str,
        cue: &Cue,
        fade: f32,
    ) -> Result<Player, String> {
        let track = library
            .campaigns
            .iter()
            .find(|(name, _)| name == file)
            .and_then(|(_, campaign)| campaign.audio().track(cue.track))
            .ok_or_else(|| crate::tr!("Запись удалена", "Recording was removed").to_owned())?;
        let path = audio_path(&library.campaigns_dir, file, track);
        let source = open_playback(&path, cue.repeat).map_err(|error| error.to_string())?;
        let sink = match &mut self.sink {
            Some(sink) => sink,
            slot @ None => {
                let device = rodio::cpal::default_host()
                    .default_output_device()
                    .ok_or_else(|| {
                        crate::tr!("Общий выход не найден", "Shared output unavailable").to_owned()
                    })?;
                let id = device.id().map_err(|error| error.to_string())?;
                let sink = DeviceSinkBuilder::from_device(device)
                    .and_then(DeviceSinkBuilder::open_stream)
                    .map_err(|error| error.to_string())?;
                preview.stop_if_private_on(&id);
                library.live_output = Some(id);
                slot.insert(sink)
            }
        };
        let player = Player::connect_new(sink.mixer());
        player.set_volume(if library.live_audio.silent() {
            0.0
        } else {
            fade * volume(cue)
        });
        player.append(source);
        Ok(player)
    }

    fn update_channels(
        &mut self,
        library: &mut Library,
        preview: &mut Preview,
        file: &str,
        step: f32,
    ) -> bool {
        let silent = library.live_audio.silent();
        let mut changed = false;
        for channel in PlaybackChannel::ALL {
            let index = channel.index();
            if self.channels[index]
                .as_ref()
                .is_some_and(|voice| voice.player.empty())
                && let Some(voice) = self.channels[index].take()
            {
                library.live_audio.finished(channel, voice.id);
                changed = true;
            }
            let wanted = library.live_audio.current(channel);
            if let Some(voice) = &mut self.channels[index] {
                if let Some(cue) = wanted.filter(|cue| cue.id == voice.id) {
                    voice.gain = volume(cue);
                    voice.update(voice.fade + step, silent);
                    continue;
                }
                if let Some(voice) = self.channels[index].take() {
                    self.fading.push(voice);
                }
            }
            if let Some(cue) = wanted.cloned() {
                match self.start(library, preview, file, &cue, 0.0) {
                    Ok(player) => {
                        self.channels[index] = Some(Voice {
                            id: cue.id,
                            player,
                            fade: 0.0,
                            gain: volume(&cue),
                        });
                    }
                    Err(error) => {
                        library.live_audio.finished(channel, cue.id);
                        report(library, &cue, &error);
                        changed = true;
                    }
                }
            }
        }
        self.fading.retain_mut(|voice| {
            voice.update(voice.fade - step, silent);
            voice.fade > 0.0 && !voice.player.empty()
        });
        changed
    }

    fn update_effects(&mut self, library: &mut Library, preview: &mut Preview, file: &str) -> bool {
        let mut changed = false;
        for cue in library.live_audio.take_effects() {
            match self.start(library, preview, file, &cue, 1.0) {
                Ok(player) => self.effects.push((player, volume(&cue))),
                Err(error) => {
                    report(library, &cue, &error);
                    changed = true;
                }
            }
        }
        self.effects.retain(|(player, _)| !player.empty());
        changed
    }

    fn update(&mut self, library: &mut Library, preview: &mut Preview, delta: f32) -> bool {
        let Some(Opened::Campaign { file, .. }) = &library.open else {
            if self.file.is_some() {
                *self = Self::default();
                library.live_audio.stop_all();
                library.live_output = None;
                library.live_audio_error = None;
                return true;
            }
            return false;
        };
        let file = file.clone();
        if self.file.as_ref() != Some(&file) {
            *self = Self {
                file: Some(file.clone()),
                ..Self::default()
            };
            library.live_output = None;
        }
        let changed = self.update_channels(library, preview, &file, delta / FADE_SECONDS);
        let effects_changed = self.update_effects(library, preview, &file);
        if self.channels.iter().all(Option::is_none)
            && self.fading.is_empty()
            && self.effects.is_empty()
        {
            self.sink = None;
            library.live_output = None;
        }
        changed || effects_changed
    }
}

fn volume(cue: &Cue) -> f32 {
    f32::from(cue.volume) / 100.0
}

fn report(library: &mut Library, cue: &Cue, error: &str) {
    let name = &cue.label;
    library.live_audio_error = Some(crate::tr_format!(
        "Не удалось воспроизвести «{name}»: {error}",
        "Could not play “{name}”: {error}"
    ));
}

pub(in crate::table) fn update(
    time: Res<Time<Real>>,
    mut library: ResMut<Library>,
    mut playback: NonSendMut<Playback>,
    mut preview: NonSendMut<Preview>,
) {
    // Effects keep advancing when the master output is muted.
    let silent = library.live_audio.silent();
    preview.set_silence(silent);
    for (player, volume) in &playback.effects {
        player.set_volume(if silent { 0.0 } else { *volume });
    }
    if playback.update(
        library.bypass_change_detection(),
        &mut preview,
        time.delta_secs(),
    ) {
        library.set_changed();
    }
}
