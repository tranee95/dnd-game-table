//! Shared output for music, ambience and one-shot sounds.

use std::sync::mpsc::{self, Receiver};

use bevy::prelude::*;
use rodio::cpal::StreamError;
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
    sink: Option<SharedSink>,
}

struct SharedSink {
    device: MixerDeviceSink,
    errors: Receiver<StreamError>,
}

struct Voice {
    cue: Cue,
    player: Player,
    fade: f32,
}

impl Voice {
    fn update(&mut self, fade: f32, silent: bool) {
        self.fade = fade.clamp(0.0, 1.0);
        self.player.set_volume(if silent {
            0.0
        } else {
            self.fade * volume(&self.cue)
        });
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
                let (report_error, errors) = mpsc::channel();
                let device = DeviceSinkBuilder::from_device(device)
                    .map_err(|error| error.to_string())?
                    .with_error_callback(move |error| {
                        if error != StreamError::BufferUnderrun {
                            let _ = report_error.send(error);
                        }
                    })
                    .open_stream()
                    .map_err(|error| error.to_string())?;
                preview.stop_if_private_on(&id);
                library.live_output = Some(id);
                slot.insert(SharedSink { device, errors })
            }
        };
        let player = Player::connect_new(sink.device.mixer());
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
            if let Some(voice) = self.channels[index].take_if(|voice| voice.player.empty()) {
                library.live_audio.finished(channel, voice.cue.id);
                changed = true;
            }
            let wanted = library.live_audio.current(channel);
            if let Some(voice) = &mut self.channels[index]
                && let Some(cue) = wanted.filter(|cue| cue.id == voice.cue.id)
            {
                if *cue != voice.cue {
                    voice.cue.clone_from(cue);
                }
                voice.update(voice.fade + step, silent);
                continue;
            }
            let next = if let Some(cue) = wanted.cloned() {
                match self.start(library, preview, file, &cue, 0.0) {
                    Ok(player) => Some(Voice {
                        cue,
                        player,
                        fade: 0.0,
                    }),
                    Err(error) => {
                        let previous = self.channels[index].as_mut().map(|voice| {
                            voice.update(voice.fade + step, silent);
                            voice.cue.clone()
                        });
                        library
                            .live_audio
                            .restore_after_failed_start(channel, cue.id, previous);
                        report(library, &cue, &error);
                        changed = true;
                        continue;
                    }
                }
            } else {
                None
            };
            if let Some(voice) = std::mem::replace(&mut self.channels[index], next) {
                self.fading.push(voice);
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
        if let Some(error) = self
            .sink
            .as_ref()
            .and_then(|sink| sink.errors.try_recv().ok())
        {
            *self = Self::default();
            library.live_audio.stop_all();
            library.live_output = None;
            library.live_audio_error = Some(crate::tr_format!(
                "Общий выход прерван: {error}",
                "Shared output interrupted: {error}"
            ));
            return true;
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use rodio::{ChannelCount, SampleRate, mixer, source::SineWave};
    use table_core::audio::{AudioGroup, AudioTransition, SceneSound};
    use table_core::files::campaign_from_ron;

    #[test]
    fn same_rain_keeps_the_player_position_even_if_a_replacement_fails() {
        let fixture = include_str!("../../../../table-core/tests/fixtures/campaign_v7_audio.ron");
        let mut campaign = campaign_from_ron(fixture).unwrap();
        let tavern = campaign.scenes()[0].id;
        let street = campaign.scenes()[1].id;
        let sound = SceneSound::new(campaign.audio().search("").next().unwrap());
        let mut street_rain = sound.clone();
        street_rain.label = "Downpour".into();
        let group = AudioGroup::Ambience;
        for (scene, rain) in [(tavern, sound.clone()), (street, street_rain.clone())] {
            let id = campaign.set_sound(scene, group, rain).unwrap();
            assert!(campaign.set_audio_transition(scene, group, AudioTransition::Start(id)));
            assert!(campaign.set_audio_transition(
                scene,
                AudioGroup::Music,
                AudioTransition::Continue
            ));
        }

        let directory = tempfile::tempdir().unwrap();
        let mut library = Library::new(directory.path());
        let mut preview = Preview::default();
        library
            .live_audio
            .show_scene(campaign.audio().scene(tavern));

        // Drive the same Rodio player API as the device callback, without a hardware output.
        let rate = 48_000;
        let (mixer, mut samples) = mixer::mixer(ChannelCount::MIN, SampleRate::new(rate).unwrap());
        let player = Player::connect_new(&mixer);
        player.append(SineWave::new(440.0));
        assert_eq!(samples.by_ref().take(rate as usize).count(), rate as usize);
        let before = player.get_pos();
        assert!(!before.is_zero());
        let channel = PlaybackChannel::Ambience;
        let cue = library.live_audio.current(channel).unwrap().clone();
        let index = channel.index();
        let mut playback = Playback::default();
        playback.channels[index] = Some(Voice {
            cue,
            player,
            fade: 1.0,
        });

        library
            .live_audio
            .show_scene(campaign.audio().scene(street));
        library.campaigns.push(("test".into(), campaign));
        assert!(!playback.update_channels(&mut library, &mut preview, "test", 0.1));
        let continuing = playback.channels[index].as_ref().unwrap();
        assert_eq!(continuing.player.get_pos(), before);

        // The same recording can be picked explicitly, but the fixture has no backing file.
        library.live_audio.trigger(group, &street_rain, None);
        assert!(playback.update_channels(&mut library, &mut preview, "test", 0.1));
        let continuing = playback.channels[index].as_ref().unwrap();
        assert_eq!(continuing.player.get_pos(), before);
        assert_eq!(library.live_audio.current(channel), Some(&continuing.cue));
        assert!(library.live_audio_error.is_some());
    }
}
